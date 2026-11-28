//! Tests of card ld-world-2: the game world jobs (logout in world, give-up wait, end wait, leave, enter).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions.

use contract::ShardId;
use contract::testing::{Recorded, session};
use proto::lobby_game::{
    LobbyGameEnterWorldFail, LobbyGameFailReason as G, LobbyGameLeaveWorldFail, LobbyGameLeaveWorldOk,
};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateEndWaitNotify, LobbyLobbyGateFailReason as L, LobbyLobbyGateGiveupWaitFail,
    LobbyLobbyGateGiveupWaitOk,
};

use crate::cli_session::{CliSession, Presence, ServiceLocation};
use crate::end_wait_game_world_job::EndWaitGameWorldJob;
use crate::enter_game_world_job::EnterGameWorldJob;
use crate::gamed_channel::GamedChannel;
use crate::giveup_wait_game_world_job::GiveupWaitGameWorldJob;
use crate::leave_game_world_job::LeaveGameWorldJob;
use crate::lobby_job::{CliSessionJob, CliSessionJobKind, LobbyJob, shard_key};
use crate::lobby_predefine::CliState;
use crate::lobby_token::Kind;
use crate::logout_in_game_world_job::LogoutInGameWorldJob;
use crate::tests::{
    H, Rec, at_gate, config, daemon, gate, in_world, lgate, logout_job, seed, send, state_of,
};
use crate::{Env, Job};

const WORLD: i16 = 1101;
const PCID: u64 = 0x100;
const TID: u64 = 0x7A;

fn h() -> H {
    daemon(&config())
}

fn sess(h: &mut H, clikey: u64) -> &mut CliSession {
    h.service.clisessions.sessions.get_mut(&clikey).unwrap()
}

/// Sets the first character in play, as `StartGameWorldPlay` does.
fn playing(h: &mut H, clikey: u64) {
    sess(h, clikey).characters[0].status.in_playing = true;
}

const fn location(kind: i32) -> ServiceLocation {
    ServiceLocation {
        kind,
        wid: WORLD,
        pcid: PCID,
        reserved_stop_play: None,
    }
}

fn gamed(wid: i16) -> GamedChannel {
    GamedChannel {
        session: session(5),
        wid,
    }
}

fn start(h: &mut H, clikey: u64, kind: CliSessionJobKind, task: i32) -> Vec<Rec> {
    let (_, rec) = h.with_cx(|d, cx| d.start_job(cx, clikey, kind, task));
    rec
}

/// Runs `f` on one session with an `Env`, as a job step does.
fn with_session<R>(
    h: &mut H,
    clikey: u64,
    f: impl FnOnce(&mut CliSession, &mut Env<'_, '_>) -> R,
) -> (R, Vec<Rec>) {
    h.with_cx(|d, cx| {
        let s = d.clisessions.sessions.get_mut(&clikey).unwrap();
        let mut env = Env {
            acciv: crate::account_inventory_channel::AccountInventoryLink::None,
            cx,
            config: &d.config,
            index: &mut d.clisessions.index,
            gates: &d.lgatechmgr,
            world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
            np: crate::np_service_channel::NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
        };
        f(s, &mut env)
    })
}

/// A job base in the given state, for a step that a start cannot reach.
fn base_of(kind: CliSessionJobKind, state: i32) -> (LobbyJob, CliSessionJobKind) {
    let mut job = CliSessionJob::new(0, kind);
    job.base.state = state;
    (job.base, job.kind)
}

const fn play_end() -> Rec {
    Recorded::Job {
        job: Job::UpdateLastPlayEnd { pcid: PCID },
    }
}

/// The first token key of a desk on shard 0.
fn first_token() -> u64 {
    shard_key(ShardId(0), 1)
}

// ---- LogoutInGameWorldJob ----

fn logout(wid: i16) -> CliSessionJobKind {
    CliSessionJobKind::LogoutInGameWorld(LogoutInGameWorldJob::initialize(wid).unwrap())
}

#[test]
fn logout_in_game_world_job_initialize_needs_a_wid() {
    assert_eq!(LogoutInGameWorldJob::initialize(0), None);
    assert!(LogoutInGameWorldJob::initialize(WORLD).is_some());
}

#[test]
fn logout_in_game_world_job_invalid_state_does_nothing() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    assert_eq!(
        start(&mut h, clikey, logout(WORLD), LogoutInGameWorldJob::TASK_INIT),
        vec![]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn logout_in_game_world_job_no_playing_pc_does_nothing() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, at_gate());
    assert_eq!(
        start(&mut h, clikey, logout(WORLD), LogoutInGameWorldJob::TASK_INIT),
        vec![]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S4_0));
}

#[test]
fn logout_in_game_world_job_not_belonging_world_does_nothing() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(
        start(&mut h, clikey, logout(7), LogoutInGameWorldJob::TASK_INIT),
        vec![]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S4_0));
}

#[test]
fn logout_in_game_world_job_ok_ends_the_play_and_the_session() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    let rec = start(&mut h, clikey, logout(WORLD), LogoutInGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![play_end(), logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn logout_in_game_world_job_pc_disappear_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S6_0, at_gate());
    let (mut base, kind) = base_of(logout(WORLD), LogoutInGameWorldJob::LOGOUT);
    let CliSessionJobKind::LogoutInGameWorld(mut job) = kind else {
        unreachable!()
    };
    let (done, rec) = with_session(&mut h, clikey, |s, env| job.work(&mut base, s, env, 0));
    assert!(!done);
    assert_eq!(rec, vec![logout_job(&h)]);
    assert_eq!(base.state, LogoutInGameWorldJob::LOGOUT);
}

// ---- GiveupWaitGameWorldJob ----

fn giveup() -> CliSessionJobKind {
    CliSessionJobKind::GiveupWaitGameWorld(GiveupWaitGameWorldJob::initialize(Some(lgate())).unwrap())
}

fn giveup_fail(clikey: u64, reason: L) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateGiveupWaitFail {
            cli_key: clikey,
            reason,
        },
    )
}

#[test]
fn giveup_wait_game_world_job_initialize_needs_a_gate() {
    assert_eq!(GiveupWaitGameWorldJob::initialize(None), None);
}

#[test]
fn giveup_wait_game_world_job_not_in_wait_sends_invalid_state() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let rec = start(&mut h, clikey, giveup(), GiveupWaitGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![giveup_fail(clikey, L::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn giveup_wait_game_world_job_null_residence_sends_system_error() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    let rec = start(&mut h, clikey, giveup(), GiveupWaitGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![giveup_fail(clikey, L::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_2));
}

#[test]
fn giveup_wait_game_world_job_invalid_residence_sends_system_error() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    sess(&mut h, clikey).srvloc = Some(location(1));
    let rec = start(&mut h, clikey, giveup(), GiveupWaitGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![giveup_fail(clikey, L::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
    assert_eq!(sess(&mut h, clikey).srvloc, Some(location(1)));
}

#[test]
fn giveup_wait_game_world_job_ok_goes_back_to_the_lobby() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    sess(&mut h, clikey).srvloc = Some(location(0));
    let rec = start(&mut h, clikey, giveup(), GiveupWaitGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![send(gate(), &LobbyLobbyGateGiveupWaitOk { cli_key: clikey })]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
    assert_eq!(sess(&mut h, clikey).srvloc, None);
}

// ---- EndWaitGameWorldJob ----

fn end_wait(h: &mut H, clikey: u64) -> Vec<Rec> {
    start(
        h,
        clikey,
        CliSessionJobKind::EndWaitGameWorld(EndWaitGameWorldJob::new()),
        EndWaitGameWorldJob::TASK_INIT,
    )
}

#[test]
fn end_wait_game_world_job_not_in_wait_ends_the_job_only() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    assert_eq!(end_wait(&mut h, clikey), vec![]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn end_wait_game_world_job_null_presence_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, None);
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_unexpected_presence_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, in_world());
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_no_lobby_gate_finalizes() {
    let mut h = h();
    let clikey = seed(
        &mut h,
        CliState::S3_2,
        Some(Presence::LobbyGate {
            gatewid: 12,
            node: false,
        }),
    );
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_no_location_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_not_game_location_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    sess(&mut h, clikey).srvloc = Some(location(1));
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_issue_token_fail_finalizes() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    sess(&mut h, clikey).srvloc = Some(location(0));
    let now = h.now;
    assert!(
        h.service
            .token_desk
            .issue(Kind::TOKEN_LEAVE_GAME_WORLD, 1, now)
            .is_some()
    );
    h.service.token_desk.rewind();
    assert_eq!(end_wait(&mut h, clikey), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn end_wait_game_world_job_ok_sends_the_enter_token() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    sess(&mut h, clikey).srvloc = Some(location(0));
    let token = first_token();
    assert_eq!(
        end_wait(&mut h, clikey),
        vec![send(
            gate(),
            &LobbyLobbyGateEndWaitNotify {
                cli_key: clikey,
                token
            }
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_3));
    let now = h.now;
    let t = h
        .service
        .token_desk
        .verify_token(Kind::TOKEN_ENTER_GAME_WORLD, token, clikey, now)
        .unwrap();
    assert_eq!((t.target_game_world, t.target_pcid), (WORLD, PCID));
}

// ---- LeaveGameWorldJob ----

fn leave(wid: i16, pcid: u64) -> CliSessionJobKind {
    CliSessionJobKind::LeaveGameWorld(LeaveGameWorldJob::initialize(gamed(wid), TID, pcid).unwrap())
}

fn leave_fail(reason: G) -> Rec {
    send(session(5), &LobbyGameLeaveWorldFail { tid: TID, reason })
}

#[test]
fn leave_game_world_job_initialize_needs_tid_and_pcid() {
    assert_eq!(LeaveGameWorldJob::initialize(gamed(WORLD), 0, PCID), None);
    assert_eq!(LeaveGameWorldJob::initialize(gamed(WORLD), TID, 0), None);
}

#[test]
fn leave_game_world_job_invalid_state_sends_fail() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    let rec = start(&mut h, clikey, leave(WORLD, PCID), LeaveGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![leave_fail(G::LOBBYGAME_INVALID_SESSION_STATE)]);
}

#[test]
fn leave_game_world_job_no_pc_sends_fail() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, at_gate());
    let rec = start(&mut h, clikey, leave(WORLD, PCID), LeaveGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![leave_fail(G::LOBBYGAME_LEAVEWORLDFAILREASON_NO_SUCH_CHARACTER)]
    );
}

#[test]
fn leave_game_world_job_not_playing_pc_sends_fail() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let rec = start(&mut h, clikey, leave(WORLD, 0x200), LeaveGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![leave_fail(
            G::LOBBYGAME_LEAVEWORLDFAILREASON_NOT_PLAYING_CHARACTER
        )]
    );
}

#[test]
fn leave_game_world_job_not_belonging_world_sends_fail() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let rec = start(&mut h, clikey, leave(1102, PCID), LeaveGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![leave_fail(G::LOBBYGAME_LEAVEWORLDFAILREASON_NOT_BELONGING_WORLD)]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S4_0));
}

#[test]
fn leave_game_world_job_ok_sends_the_leave_token() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    let rec = start(&mut h, clikey, leave(WORLD, PCID), LeaveGameWorldJob::TASK_INIT);
    let ok = send(
        session(5),
        &LobbyGameLeaveWorldOk {
            tid: TID,
            token: first_token(),
        },
    );
    assert_eq!(rec, vec![play_end(), ok]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
    assert_eq!(h.service.waiting_jobs(), 0);
    let now = h.now;
    assert!(
        h.service
            .token_desk
            .verify(Kind::TOKEN_LEAVE_GAME_WORLD, first_token(), clikey, now)
    );
}

#[test]
fn leave_game_world_job_pc_disappear_still_sends_the_token() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let (mut base, kind) = base_of(leave(WORLD, 0x300), LeaveGameWorldJob::LEAVE_GAME_WORLD);
    let CliSessionJobKind::LeaveGameWorld(mut job) = kind else {
        unreachable!()
    };
    let (done, rec) = with_session(&mut h, clikey, |s, env| job.work(&mut base, s, env, 0));
    assert!(done);
    let ok = send(
        session(5),
        &LobbyGameLeaveWorldOk {
            tid: TID,
            token: first_token(),
        },
    );
    assert_eq!(rec, vec![ok]);
    assert_eq!(base.state, LeaveGameWorldJob::FIN);
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
}

#[test]
fn leave_game_world_job_issue_token_fail_kicks_the_session() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    let now = h.now;
    assert!(
        h.service
            .token_desk
            .issue(Kind::TOKEN_LEAVE_GAME_WORLD, 1, now)
            .is_some()
    );
    h.service.token_desk.rewind();
    let rec = start(&mut h, clikey, leave(WORLD, PCID), LeaveGameWorldJob::TASK_INIT);
    assert_eq!(
        rec,
        vec![play_end(), leave_fail(G::LOBBYGAME_SYSTEM_ERROR), logout_job(&h)]
    );
    assert_eq!(state_of(&h, clikey), None);
}

// ---- EnterGameWorldJob ----

fn enter() -> CliSessionJobKind {
    CliSessionJobKind::EnterGameWorld(EnterGameWorldJob::initialize(gamed(WORLD), TID, PCID).unwrap())
}

fn enter_fail(reason: G) -> Rec {
    send(session(5), &LobbyGameEnterWorldFail { tid: TID, reason })
}

#[test]
fn enter_game_world_job_initialize_needs_tid_and_pcid() {
    assert_eq!(EnterGameWorldJob::initialize(gamed(WORLD), 0, PCID), None);
    assert_eq!(EnterGameWorldJob::initialize(gamed(WORLD), TID, 0), None);
}

#[test]
fn enter_game_world_job_invalid_state_sends_fail() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_2, at_gate());
    let rec = start(&mut h, clikey, enter(), EnterGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![enter_fail(G::LOBBYGAME_INVALID_SESSION_STATE)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_2));
}

#[test]
fn enter_game_world_job_not_lifted_step_sends_system_error() {
    let mut h = h();
    let clikey = seed(&mut h, CliState::S3_3, at_gate());
    let rec = start(&mut h, clikey, enter(), EnterGameWorldJob::TASK_INIT);
    assert_eq!(rec, vec![enter_fail(G::LOBBYGAME_SYSTEM_ERROR)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_3));
    assert_eq!(h.service.waiting_jobs(), 0);
}
