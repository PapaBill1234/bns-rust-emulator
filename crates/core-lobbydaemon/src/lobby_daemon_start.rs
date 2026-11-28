//! `LobbyDaemon::onStart`: the start steps of the daemon.
//!
//! The C++ runs all steps in one call and waits for the first NP connect in `startNPChannel`. The core does not
//! wait. It sets a timer and goes on after the first connect. Thus the steps are in two parts:
//!
//! | Part | Steps |
//! | --- | --- |
//! | [`LobbyDaemon::on_start`] | `ObjPoolTimer::Start`, `_tick->Start`, game-time scheduler, `startNPChannel` |
//! | [`LobbyDaemon::on_start_after_np`] | time based play schedule, account inventory, post office, the ports, world reporter, character deletion scheduler, mileage batch retry, stats, perf monitor, `"[lobby], ready"` |

use contract::{Action, Cx, ShardId};

use crate::{Job, LobbyDaemon, Msg};

impl LobbyDaemon {
    /// PDB: `LobbyDaemon::onStart` (LobbyDaemon 0x9dca0). The first part, up to `startNPChannel`.
    ///
    /// Returns false when a step fails. Then `Action::Shutdown` is in the actions (the C++ caller stops the
    /// daemon when `onStart` gives false): `on_start_np` pushes it, or this function pushes it when
    /// [`Self::on_start_after_np`] fails. Returns true when the start goes on: then
    /// [`Self::on_start_after_np`] runs now, or after the first NP connect.
    ///
    /// LIFT: only shard 0 runs the start steps. The other shards have no channel to start. Each shard starts
    /// its own game-time scheduler.
    pub(crate) fn on_start(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if self.shard.id != ShardId(0) {
            return self.on_start_game_time_scheduler(cx);
        }
        // LIFT: `LobbyDaemon::init` gives false before `onStart` when the world registry or the world reporter
        // fails (see `setup_game_worlds`). The core has no init step, so the daemon stops here.
        if !self.init_ok {
            cx.out.push(Action::Shutdown);
            return false;
        }
        // PARITY: `ObjPoolTimer::Start(1000)` and `_tick->Start()` are the host clock. The core has no pool timer.
        if !self.on_start_game_time_scheduler(cx) {
            return false;
        }
        if !self.on_start_np(cx) {
            return false;
        }
        if self.npservchmgr.start_wait {
            // `on_np_initial_connect` calls `on_start_after_np`.
            return true;
        }
        if !self.on_start_after_np(cx) {
            cx.out.push(Action::Shutdown);
            return false;
        }
        true
    }

    /// The game-time step of `LobbyDaemon::onStart` (LobbyDaemon 0x9dca0):
    /// `_gameTimeScheduler != nullptr && !_gameTimeScheduler->Start()`.
    ///
    /// Returns false (and pushes `Action::Shutdown`) when the start fails.
    fn on_start_game_time_scheduler(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if !self.game_time_scheduler_start(cx) {
            tracing::error!("[lobby], start game-time-scheduler fail");
            cx.out.push(Action::Shutdown);
            return false;
        }
        true
    }

    /// LIFT: the second part of `LobbyDaemon::onStart` (LobbyDaemon 0x9dca0), after `startNPChannel`. The core
    /// calls it when the first NP connect is done, or at once when the NP channel is off.
    ///
    /// Returns false when a step fails, true at `"[lobby], ready"`.
    pub(crate) fn on_start_after_np(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        // PDB: `ContentsRuleConfig::GetUseTimeBasedPlaySchedule() && !setupNpScheduleInfo()`. The C++ logs
        // `"[lobby], request time based play season schedule to np fail"` and stops when the step fails.
        // ❓ `LobbyDaemon::setupNpScheduleInfo` (0x9f130) is `LIFT_STUB` in the oracle. The port has no body, so it
        // logs a warning and goes on.
        if self.config.contents_rule.use_time_based_play_schedule {
            tracing::warn!(
                "[lobby], setupNpScheduleInfo has no port: the time based play schedule is not requested"
            );
        }
        //
        // The account inventory step (`_useAccountInventory`).
        if !self.on_start_account_inventory(cx) {
            return false;
        }
        //
        // The post-office step (`_enableAuctionEscrowService`, port 7).
        if !self.on_start_post_office(cx) {
            return false;
        }
        //
        // PARITY: `Network::OpenPort` 5 (gamed), 4 (lobby gate), 6 (info gate, if `_useInfoGate`) and 1 (manage)
        // are the host listeners. A fail there stops the host before the core starts.
        //
        if !self.game_world_reporter.start(cx) {
            tracing::error!("[lobby], start world repoter fail");
            return false;
        }
        // ❓ `_charaterDeletionScheduler->Start`, `MileageBatchRetryDeposit` (`_enableMileageBatchRetryOnStartup`),
        // `_stats->Start` and `_systemPerfMon->Start` are not ported.
        tracing::info!("[lobby], ready");
        true
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::{Harness, Recorded};
    use contract::{Event, ShardId, ShardInfo};

    use crate::LobbyDaemon;
    use crate::game_time_schedule::GAME_TIME_SCHEDULER_TIMER;
    use crate::game_world::GAME_WORLD_REPORTER_TIMER;
    use crate::lobby_daemon_np::{NP_START_TIMER, NP_START_WAIT_MS};
    use crate::tests::config;
    use crate::tests_np::np_config;

    fn shard(id: u16, count: u16) -> ShardInfo {
        ShardInfo {
            id: ShardId(id),
            count,
        }
    }

    #[test]
    fn on_start_other_shard_does_nothing() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&np_config(false), shard(1, 2));
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(ok);
        assert_eq!(rec, vec![]);
    }

    #[test]
    fn on_start_np_off_goes_to_ready() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&config(), shard(0, 1));
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(ok);
        assert_eq!(
            rec,
            vec![Recorded::SetTimer {
                token: GAME_WORLD_REPORTER_TIMER,
                at: h.now + 5_000,
            }]
        );
    }

    #[test]
    fn on_start_init_fail_stops() {
        let mut cfg = config();
        cfg.world_info_list_update_period = 0;
        let mut h = Harness::<LobbyDaemon>::with_shard(&cfg, shard(0, 1));
        assert!(!h.service.init_ok);
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(!ok);
        assert_eq!(rec, vec![Recorded::Shutdown]);
    }

    #[test]
    fn on_start_np_waits_for_first_connect() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&np_config(false), shard(0, 1));
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(ok);
        assert!(h.service.npservchmgr.start_wait);
        assert!(rec.contains(&Recorded::SetTimer {
            token: NP_START_TIMER,
            at: h.now + NP_START_WAIT_MS,
        }));
    }

    #[test]
    fn on_start_np_fail_gives_false() {
        let mut cfg = np_config(false);
        if let Some(np) = cfg.np.as_mut() {
            np.program_id = 0;
        }
        let mut h = Harness::<LobbyDaemon>::with_shard(&cfg, shard(0, 1));
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(!ok);
        assert_eq!(rec, vec![Recorded::Shutdown]);
    }

    #[test]
    fn on_start_after_np_is_ready() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&config(), shard(0, 1));
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start_after_np);
        assert!(ok);
        assert_eq!(
            rec,
            vec![Recorded::SetTimer {
                token: GAME_WORLD_REPORTER_TIMER,
                at: h.now + 5_000,
            }]
        );
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start_after_np);
        assert!(!ok);
        assert_eq!(rec, vec![]);
    }

    /// The game-time timer and the current queue of `Start` at the wall time of `h`, with no time zone bias.
    fn game_time_start(h: &Harness<LobbyDaemon>) -> (Recorded<crate::Msg, crate::Job>, usize) {
        let wall = contract::UnixTime::after(h.start_wall, h.now).0;
        let hour_start = wall - wall.rem_euclid(3600);
        let delay = u64::try_from((hour_start - wall + 3600) * 1000).unwrap();
        // `TEST_START` is a Tuesday: weekday 1.
        let hour = usize::try_from(wall.rem_euclid(86_400) / 3600).unwrap();
        (
            Recorded::SetTimer {
                token: GAME_TIME_SCHEDULER_TIMER,
                at: h.now + delay,
            },
            24 + hour,
        )
    }

    fn game_time_config() -> crate::Config {
        let mut cfg = config();
        cfg.enable_game_time_schedule = true;
        // `local_queue_time` has the tests of the bias.
        cfg.time_zone_bias = 0;
        cfg
    }

    #[test]
    fn on_start_starts_game_time_scheduler() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&game_time_config(), shard(0, 1));
        let (timer, index) = game_time_start(&h);
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(ok);
        assert_eq!(
            rec,
            vec![
                timer,
                Recorded::SetTimer {
                    token: GAME_WORLD_REPORTER_TIMER,
                    at: h.now + 5_000,
                }
            ]
        );
        let s = h.service.game_time_scheduler.as_ref().unwrap();
        assert!(s.run);
        assert_eq!(s.current_queue, index);
        assert!(s.queues[index].block);
        assert_eq!(s.queues[index].index, i32::try_from(index).unwrap());
    }

    #[test]
    fn on_start_other_shard_starts_game_time_scheduler() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&game_time_config(), shard(1, 2));
        let (timer, _) = game_time_start(&h);
        let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
        assert!(ok);
        assert_eq!(rec, vec![timer]);
    }

    #[test]
    fn on_start_game_time_scheduler_fail_stops() {
        for id in [0, 1] {
            let mut h = Harness::<LobbyDaemon>::with_shard(&game_time_config(), shard(id, 2));
            h.service.game_time_scheduler.as_mut().unwrap().run = true;
            let (ok, rec) = h.with_cx(LobbyDaemon::on_start);
            assert!(!ok);
            assert_eq!(rec, vec![Recorded::Shutdown]);
        }
    }

    #[test]
    fn new_makes_no_game_time_scheduler_when_off() {
        let h = Harness::<LobbyDaemon>::with_shard(&config(), shard(0, 1));
        assert!(h.service.game_time_scheduler.is_none());
    }

    #[test]
    fn start_event_runs_on_start() {
        let mut h = Harness::<LobbyDaemon>::with_shard(&np_config(false), shard(0, 1));
        let rec = h.feed(Event::Start);
        assert!(rec.contains(&Recorded::SetTimer {
            token: NP_START_TIMER,
            at: h.now + NP_START_WAIT_MS,
        }));
    }
}
