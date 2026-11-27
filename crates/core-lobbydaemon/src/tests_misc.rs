//! The tests of card ld-session for the daemon class parts (`cool_down`, `transaction_channel`,
//! `bl_daemon_info`). The helpers are in `tests`.

use contract::service::Origin;
use contract::testing::Recorded;
use contract::{Address, Event, Millis, ShardId, ShardInfo, TimerToken};

use crate::cool_down::{CoolDownMsg, KIND_COOL_DOWN};
use crate::kick_job::KickJob;
use crate::lobby_job::CliSessionJobKind;
use crate::lobby_predefine::CliState;
use crate::tests::{H, Rec, config, in_world, seed};
use crate::transaction_channel::LobbyJobTransaction;
use crate::{LobbyDaemon, Msg};

// ---- CoolDown ----

fn cool_down_timer(at: u64) -> Rec {
    Recorded::SetTimer {
        token: TimerToken(KIND_COOL_DOWN),
        at: Millis(at),
    }
}

fn fire(h: &mut H) -> Vec<Rec> {
    h.feed(Event::Timer {
        token: TimerToken(KIND_COOL_DOWN),
    })
}

fn msg(h: &mut H, from: u16, m: CoolDownMsg) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Shard(ShardId(from)),
        msg: Msg::CoolDown(m),
    })
}

fn shard(id: u16, count: u16) -> ShardInfo {
    ShardInfo {
        id: ShardId(id),
        count,
    }
}

/// The token life time of the test config is 60 s. So the duration is 120 s and the half end is at 60 s.
fn started(h: &mut H) {
    let (failed, rec) = h.with_cx(LobbyDaemon::cooldown);
    assert!(!failed);
    assert_eq!(rec, vec![cool_down_timer(h.now.0 + 5000)]);
}

#[test]
fn cool_down_start_invalid_duration_fails() {
    let mut h = H::new(&config());
    let (ok, rec) = h.with_cx(|d, cx| d.cool_down_start(cx, 5000, 0));
    assert!(!ok);
    assert_eq!(rec, vec![]);
    assert!(!h.service.cool_down.run);
}

#[test]
fn cool_down_start_already_running_fails() {
    let mut h = H::new(&config());
    started(&mut h);
    let (ok, rec) = h.with_cx(|d, cx| d.cool_down_start(cx, 5000, 1000));
    assert!(!ok);
    assert_eq!(rec, vec![]);
}

#[test]
fn cooldown_start_ok_sets_end_and_timer() {
    let mut h = H::new(&config());
    h.advance(700);
    started(&mut h);
    let cd = &h.service.cool_down;
    assert!(cd.run);
    assert_eq!((cd.period, cd.duration, cd.end), (5000, 120_000, 120_700));
}

#[test]
fn cooldown_start_fail_returns_true() {
    let mut cfg = config();
    cfg.lobby_token_life_time = 0;
    let mut h = H::new(&cfg);
    let (failed, rec) = h.with_cx(LobbyDaemon::cooldown);
    assert!(failed);
    assert_eq!(rec, vec![]);
}

#[test]
fn cooldown_on_other_shard_goes_to_home_shard() {
    let mut h = H::with_shard(&config(), shard(1, 2));
    let (failed, rec) = h.with_cx(LobbyDaemon::cooldown);
    assert!(!failed);
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::CoolDown(CoolDownMsg::Start),
        }]
    );
    assert!(!h.service.cool_down.run);
    let mut home = H::with_shard(&config(), shard(0, 2));
    assert_eq!(msg(&mut home, 1, CoolDownMsg::Start), vec![cool_down_timer(5000)]);
    assert!(home.service.cool_down.run);
}

#[test]
fn cool_down_handle_event_not_started_does_nothing() {
    let mut h = H::new(&config());
    assert_eq!(fire(&mut h), vec![]);
    assert!(!h.service.cool_down.cooldowned);
}

#[test]
fn cool_down_no_session_before_half_end_waits() {
    let mut h = H::new(&config());
    started(&mut h);
    h.advance(5000);
    assert_eq!(fire(&mut h), vec![cool_down_timer(10_000)]);
    assert!(h.service.cool_down.run);
}

#[test]
fn cool_down_no_session_after_half_end_succeeds() {
    let mut h = H::new(&config());
    started(&mut h);
    h.advance(60_000);
    assert_eq!(fire(&mut h), vec![]);
    let cd = &h.service.cool_down;
    assert!(!cd.run);
    assert!(cd.cooldowned);
}

#[test]
fn cool_down_session_before_end_waits() {
    let mut h = H::new(&config());
    seed(&mut h, CliState::S2_0, in_world());
    started(&mut h);
    h.advance(119_999);
    assert_eq!(fire(&mut h), vec![cool_down_timer(124_999)]);
    assert!(!h.service.cool_down.cooldowned);
}

#[test]
fn cool_down_session_at_end_fails_and_sets_state() {
    let mut h = H::new(&config());
    seed(&mut h, CliState::S2_0, in_world());
    started(&mut h);
    h.advance(120_000);
    assert_eq!(fire(&mut h), vec![]);
    let cd = &h.service.cool_down;
    assert!(!cd.run);
    assert!(cd.cooldowned);
    // The operator can retry the cooldown.
    started(&mut h);
}

#[test]
fn cool_down_home_shard_waits_for_reports() {
    let mut h = H::with_shard(&config(), shard(0, 3));
    started(&mut h);
    h.advance(60_000);
    let query = |id| Recorded::Post {
        to: Address::Shard(ShardId(id)),
        msg: Msg::CoolDown(CoolDownMsg::Query { seq: 1 }),
    };
    assert_eq!(fire(&mut h), vec![query(1), query(2)]);
    // A report of an old round has no effect.
    let old = CoolDownMsg::Report {
        seq: 0,
        remain: vec![],
    };
    assert_eq!(msg(&mut h, 1, old), vec![]);
    let empty = || CoolDownMsg::Report {
        seq: 1,
        remain: vec![],
    };
    assert_eq!(msg(&mut h, 1, empty()), vec![]);
    assert!(h.service.cool_down.run);
    // The last report: a session remains on shard 2, and the half end is past. So the timer starts again.
    let busy = CoolDownMsg::Report {
        seq: 1,
        remain: vec![(0x2_0000_0001, CliState::S2_0)],
    };
    assert_eq!(msg(&mut h, 2, busy), vec![cool_down_timer(65_000)]);
    assert!(h.service.cool_down.run);
    // A late report of a closed round has no effect.
    assert_eq!(msg(&mut h, 1, empty()), vec![]);
}

#[test]
fn cool_down_query_reports_sessions_to_home_shard() {
    let mut h = H::with_shard(&config(), shard(1, 2));
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    assert_eq!(
        msg(&mut h, 0, CoolDownMsg::Query { seq: 4 }),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::CoolDown(CoolDownMsg::Report {
                seq: 4,
                remain: vec![(clikey, CliState::S2_0)],
            }),
        }]
    );
}

// ---- TransactionChannel ----

/// A daemon with one kick job that waits in the state `KickJob::KICK`.
fn waiting_kick_job() -> (H, u64) {
    let mut h = crate::tests::daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, crate::tests::at_gate());
    let kind = CliSessionJobKind::Kick(KickJob::new(1, None));
    let (jobid, _) = h.with_cx(|d, cx| d.start_job(cx, clikey, kind, KickJob::TASK_INIT));
    assert_eq!(h.service.waiting_jobs(), 1);
    (h, jobid)
}

fn transaction_of(h: &H, jobid: u64, task: i32) -> LobbyJobTransaction {
    let job = h.service.job_mgr.find(jobid).map(|j| &j.base);
    let mut t = LobbyJobTransaction::default();
    if let Some(job) = job {
        t.set(job, task);
    }
    t
}

#[test]
fn lobby_job_transaction_set_keeps_job_state_and_task() {
    let (h, jobid) = waiting_kick_job();
    let t = transaction_of(&h, jobid, KickJob::TASK_WORLD_KICK_EXPIRE);
    assert_eq!(t.get_tid(), jobid);
    assert_eq!(
        (t.state, t.task),
        (KickJob::KICK, KickJob::TASK_WORLD_KICK_EXPIRE)
    );
}

#[test]
fn lobby_job_transaction_expire_resumes_job_and_resets() {
    let (mut h, jobid) = waiting_kick_job();
    // The kick state does not know the task, so the resume ends the job (`LobbyJob::resume`).
    let mut t = transaction_of(&h, jobid, KickJob::TASK_WORLD_KICK_OK);
    let ((), _) = h.with_cx(|d, cx| t.expire(d, cx));
    assert_eq!(h.service.waiting_jobs(), 0);
    assert_eq!((t.get_tid(), t.state, t.task), (0, -1, 0));
}

#[test]
fn lobby_job_transaction_expire_in_other_state_keeps_job() {
    let (mut h, jobid) = waiting_kick_job();
    let mut t = transaction_of(&h, jobid, KickJob::TASK_WORLD_KICK_OK);
    t.state = KickJob::WORLD_KICK;
    let ((), _) = h.with_cx(|d, cx| d.expire_transactions(cx, vec![t]));
    assert_eq!(h.service.waiting_jobs(), 1);
}
