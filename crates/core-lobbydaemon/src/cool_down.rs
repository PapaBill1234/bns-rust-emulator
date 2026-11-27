//! `LobbyDaemon.cpp`: the `CoolDown` timer and the `cooldown` console command.
//!
//! The C++ has one timer for the process. It reads the size of the one cli-session table. Here each shard has its
//! own table. So the home shard (shard 0) keeps the timer. At each timer event it asks the other shards for their
//! sessions ([`CoolDownMsg::Query`]) and makes the decision when all shards replied ([`CoolDownMsg::Report`]).

use contract::{Address, Cx, ShardId, TimerToken};

use crate::lobby_predefine::CliState;
use crate::{Job, LobbyDaemon, Msg};

/// The timer kind of the cooldown (bits 63..56 of the token). PDB: `CoolDown::TimerClass` gives 0.
// LIFT: no PDB value. The C++ timer has no token; STYLE.md R7 needs a kind.
pub(crate) const KIND_COOL_DOWN: u64 = 0x0C << 56;

// LIFT: no PDB name. The literal 5000 is the first argument of `CoolDown::Start` in `LobbyDaemon::cooldown`
// (LobbyDaemon 0x9ef40).
const COOL_DOWN_PERIOD_MS: u64 = 5000;

/// The home shard. It keeps the cooldown timer.
// LIFT: no PDB name. The C++ has one process.
const HOME_SHARD: ShardId = ShardId(0);

/// PDB: `CoolDown`. Only the home shard uses it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CoolDown {
    /// PDB: `CoolDown::_run`.
    pub(crate) run: bool,
    /// PDB: `CoolDown::_period`, in ms.
    pub(crate) period: u64,
    /// PDB: `CoolDown::_end`: the end time in ms since the host start.
    pub(crate) end: i64,
    /// PDB: `CoolDown::_duration`, in ms.
    pub(crate) duration: i64,
    /// PDB: `Daemon::State == STATE_COOLDOWNED` (8). `CoolDown::HandleEvent` sets it.
    // LIFT: the state is a `Daemon` field in C++. Only the cooldown writes the value 8 in the lifted code.
    // ❓ The C++ code that reads the state is in BloodLib (`Daemon`, `PipeConsole`). The port only keeps the value.
    pub(crate) cooldowned: bool,
    /// The open query round. `None` when no round waits for a report.
    round: Option<Round>,
    /// The id of the last round.
    round_seq: u32,
}

/// LIFT: one timer event of the home shard that waits for the reports of the other shards.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Round {
    /// The id of the round.
    seq: u32,
    /// The time of the timer event, in ms since the host start.
    elapsed: i64,
    /// The number of shards that did not reply yet.
    waiting: u16,
    /// The sessions of all shards that replied: the cli-key and the cli-state.
    remain: Vec<(u64, CliState)>,
}

/// LIFT: the cooldown messages between the host and the shards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoolDownMsg {
    /// The host to any shard. PDB: `LobbyDaemon::cooldown` (the console command).
    Start,
    /// The home shard to each other shard: give your sessions.
    Query {
        /// The id of the round.
        seq: u32,
    },
    /// A shard to the home shard: the sessions of the shard.
    Report {
        /// The id of the round.
        seq: u32,
        /// The cli-key and the cli-state of each session of the shard.
        remain: Vec<(u64, CliState)>,
    },
}

impl LobbyDaemon {
    /// PDB: `LobbyDaemon::cooldown` (LobbyDaemon 0x9ef40).
    ///
    /// Gives true when the start fails. The return value is as in the exe (0x9efdc).
    pub(crate) fn cooldown(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if self.shard.id != HOME_SHARD {
            // LIFT: the home shard keeps the timer.
            cx.post(Address::Shard(HOME_SHARD), Msg::CoolDown(CoolDownMsg::Start));
            return false;
        }
        let duration = self.config.lobby_token_life_time.saturating_mul(2);
        if self.cool_down_start(
            cx,
            COOL_DOWN_PERIOD_MS,
            i64::try_from(duration).unwrap_or(i64::MAX),
        ) {
            return false;
        }
        tracing::error!("[lobby], start cooldown fail");
        true
    }

    /// PDB: `CoolDown::Start` (LobbyDaemon 0x99880).
    pub(crate) fn cool_down_start(&mut self, cx: &mut Cx<'_, Msg, Job>, period: u64, duration: i64) -> bool {
        if duration <= 0 {
            tracing::error!("[cooldown], start fail; invalid parameter");
            return false;
        }
        let cd = &mut self.cool_down;
        if cd.run {
            tracing::error!("[cooldown], start fail; already running");
            return false;
        }
        cd.period = period;
        cd.duration = duration;
        cd.run = true;
        cd.end = duration.saturating_add(cx.now.as_i64());
        // LIFT: the "[cooldown], start fail; add timer fail" branch cannot occur. A core timer cannot fail.
        cx.set_timer_in(TimerToken(KIND_COOL_DOWN), period);
        tracing::info!(
            period_msec = period,
            duration_msec = duration,
            "[cooldown], start"
        );
        true
    }

    /// PDB: `CoolDown::HandleEvent` (LobbyDaemon 0x995c0), part 1: the timer event.
    ///
    /// The home shard takes its own sessions and asks the other shards for theirs.
    pub(crate) fn cool_down_handle_event(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if !self.cool_down.run {
            tracing::error!("[cooldown], not started");
            return;
        }
        // LIFT: the "[cooldown], cli-session manager not found" branch cannot occur. Each shard has a table.
        let seq = self.cool_down.round_seq.wrapping_add(1);
        self.cool_down.round_seq = seq;
        self.cool_down.round = Some(Round {
            seq,
            elapsed: cx.now.as_i64(),
            waiting: cx.shard.count.saturating_sub(1),
            remain: self.cool_down_remain(),
        });
        // PARITY: with more than one shard the decision comes when the last report arrives, not at the timer event.
        for id in 0..cx.shard.count {
            if ShardId(id) != self.shard.id {
                cx.post(
                    Address::Shard(ShardId(id)),
                    Msg::CoolDown(CoolDownMsg::Query { seq }),
                );
            }
        }
        self.cool_down_try_decide(cx);
    }

    /// LIFT: the cli-key and the cli-state of each session of this shard.
    fn cool_down_remain(&self) -> Vec<(u64, CliState)> {
        self.clisessions
            .sessions
            .values()
            .map(|s| (s.clikey, s.state))
            .collect()
    }

    /// LIFT: the cooldown messages. See [`CoolDownMsg`].
    pub(crate) fn on_cool_down_message(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: CoolDownMsg) {
        match msg {
            CoolDownMsg::Start => {
                let _ = self.cooldown(cx);
            }
            CoolDownMsg::Query { seq } => {
                let remain = self.cool_down_remain();
                cx.post(
                    Address::Shard(HOME_SHARD),
                    Msg::CoolDown(CoolDownMsg::Report { seq, remain }),
                );
            }
            CoolDownMsg::Report { seq, remain } => {
                let Some(round) = self.cool_down.round.as_mut().filter(|r| r.seq == seq) else {
                    return;
                };
                round.waiting = round.waiting.saturating_sub(1);
                round.remain.extend(remain);
                self.cool_down_try_decide(cx);
            }
        }
    }

    /// PDB: `CoolDown::HandleEvent` (LobbyDaemon 0x995c0), part 2: the decision, when all shards replied.
    fn cool_down_try_decide(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if self.cool_down.round.as_ref().is_none_or(|r| r.waiting > 0) {
            return;
        }
        let Some(mut round) = self.cool_down.round.take() else {
            return;
        };
        round.remain.sort_unstable_by_key(|&(clikey, _)| clikey);
        let cd = &mut self.cool_down;
        let elapsed = round.elapsed;
        let half_end = cd.end - cd.duration / 2;
        let size = round.remain.len();
        let remain_time = ((cd.end - elapsed) / 1000).max(0);
        tracing::info!(
            remain_cli_session_count = size,
            remain_time_sec = remain_time,
            "[cooldown], report status"
        );
        if (size > 0 || elapsed < half_end) && elapsed < cd.end {
            // LIFT: the "[cooldown], fail; add timer fail" branch cannot occur. A core timer cannot fail.
            cx.set_timer_in(TimerToken(KIND_COOL_DOWN), cd.period);
            return;
        }
        if size == 0 {
            tracing::info!("[cooldown], success. u can SHUTDOWN SAFELY");
        } else {
            for (clikey, state) in &round.remain {
                tracing::error!(
                    cli_key = format_args!("0x{clikey:X}"),
                    cli_state = %state,
                    "[cooldown], cli-session not finished"
                );
            }
            tracing::error!(
                remain_cli_session_count = size,
                "[cooldown], fail; some jobs remains; u may try SHUTDOWN UNSAFELY or retry COOLDOWN"
            );
        }
        cd.cooldowned = true;
        cd.run = false;
    }
}
