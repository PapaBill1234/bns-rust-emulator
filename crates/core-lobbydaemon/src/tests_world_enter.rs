//! Tests of card ld-world-2: `TryEnterGameWorldJob` (`try_enter_game_world_job`).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions.
//!
//! Branches that the tests cannot reach:
//! - `init`, "in service entry": `CliSession::queryLobbyService` gives `None` in the port (❓ in the job).
//! - `restorePcReq`, "send req fail": the restore req has a fixed size, so its send does not fail.

use bloodlib::string_util::Id128;
use contract::Command as _;
use proto::lobby_game::LobbyGameRestoreCharacterReq;
use proto::lobby_lobby_gate::{LobbyLobbyGateFailReason as Reason, LobbyLobbyGateGetEnterWorldTokenFail};

use crate::Env;
use crate::account_inventory_channel::AccountInventoryLink;
use crate::character::{Character, CharacterState};
use crate::character_seam::testing::{
    assert_gamed_sent, db, exec, gamed_channel, np_daemon, np_request, owner, start,
};
use crate::cli_session::CliSession;
use crate::cli_session_table::CliSessionTable;
use crate::lobby_db_call::{DbOut, LobbyDbCall};
use crate::lobby_job::{CliSessionJobKind, LobbyJob, TaskParam};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{
    self as np, NpLink, NpLobbyJobTransaction, NpMessage, NpMessageBody, NpRequestBody,
    ResponseSecondPasswordGetStatus, ResponseSlotGetSlot,
};
use crate::tests::{H, Rec, at_gate, config, daemon, drive, gate, lgate, seed, send};
use crate::tests_np::response;
use crate::try_enter_game_world_job::{TryEnterGameWorldJob as J, TryEnterGameWorldSeam};

const PCID: u64 = 0x100;
const RUN_ID: u64 = 0x77;

fn slot() -> Id128 {
    Id128::from_halves(PCID, 0x51)
}

/// The `_acb._userid` of the session.
fn user() -> Id128 {
    Id128::from_halves(0x55, 2)
}

fn seam() -> TryEnterGameWorldSeam {
    TryEnterGameWorldSeam::DEFAULT
}

fn pwd_seam() -> TryEnterGameWorldSeam {
    TryEnterGameWorldSeam {
        enable_second_password: true,
        ..seam()
    }
}

fn charge_seam() -> TryEnterGameWorldSeam {
    TryEnterGameWorldSeam {
        apply_charge: true,
        ..seam()
    }
}

/// Adds the gamed channel of world 1101 to the daemon.
fn with_gamed(mut h: H) -> H {
    let _ = h.service.gamedchmgr.initialize(1, i16::MAX);
    assert!(h.service.gamedchmgr.add(gamed_channel()));
    h
}

fn fail(clikey: u64, reason: Reason) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateGetEnterWorldTokenFail {
            cli_key: clikey,
            reason,
        },
    )
}

/// A job after `Initialize`.
fn ready(s: TryEnterGameWorldSeam, slotid: Id128) -> J {
    let mut job = J::new(s);
    assert!(job.initialize(Some(lgate()), slotid));
    job
}

fn waits(h: &H, jobid: u64) -> Option<i32> {
    h.service.job_mgr.find(jobid).map(|j| j.base.state)
}

fn cli_state(h: &mut H, clikey: u64) -> CliState {
    owner(h, clikey).state
}

/// The character 0x100 of the session.
fn pc(s: &mut CliSession) -> &mut Character {
    s.characters
        .iter_mut()
        .find(|c| c.db.pcid == PCID)
        .unwrap_or_else(|| unreachable!("the seed has the character"))
}

/// A session in `cli` on `h`, changed by `f`, with the user id and the address set.
fn session_on(h: &mut H, cli: CliState, f: impl FnOnce(&mut CliSession)) -> u64 {
    let clikey = seed(h, cli, at_gate());
    let s = owner(h, clikey);
    s.acb.userid = user();
    s.ipv4 = 0x0100_007F;
    f(s);
    clikey
}

/// Starts the job for `slotid` on `h`. Returns the daemon, the session, the job id and the actions.
fn begin_on(
    mut h: H,
    s: TryEnterGameWorldSeam,
    cli: CliState,
    slotid: Id128,
    f: impl FnOnce(&mut CliSession),
) -> (H, u64, u64, Vec<Rec>) {
    let clikey = session_on(&mut h, cli, f);
    let kind = CliSessionJobKind::TryEnterGameWorld(Box::new(ready(s, slotid)));
    let (jobid, rec) = start(&mut h, clikey, kind, J::TASK_INIT, TaskParam::None);
    (h, clikey, jobid, rec)
}

/// Starts the job on a daemon with a connected NP link and the gamed of world 1101.
fn begin(s: TryEnterGameWorldSeam, f: impl FnOnce(&mut CliSession)) -> (H, u64, u64, Vec<Rec>) {
    begin_on(with_gamed(np_daemon(true)), s, CliState::S2_0, slot(), f)
}

/// Runs `work` with `task` on `job` in `state`, out of the job manager. Returns the result, the new state and the
/// actions.
fn run_work(
    h: &mut H,
    clikey: u64,
    job: &mut J,
    state: i32,
    task: i32,
    param: TaskParam<'_>,
) -> (bool, i32, Vec<Rec>) {
    let ((result, state), rec) = drive(h, |d, cx| {
        let CliSessionTable { sessions, index } = &mut d.clisessions;
        let mut env = Env {
            acciv: AccountInventoryLink::new(
                &mut d.acciv,
                d.config.character.use_account_inventory,
                d.shard.id,
            ),
            cx,
            config: &d.config,
            index,
            gates: &d.lgatechmgr,
            world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
            np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
        };
        let owner = sessions
            .get_mut(&clikey)
            .unwrap_or_else(|| unreachable!("the session exists"));
        let mut base = LobbyJob {
            id: RUN_ID,
            state,
            last_state: 0,
            def: &J::DEF,
        };
        let result = job.work(&mut base, owner, &mut env, task, param);
        (result, base.state)
    });
    (result, state, rec)
}

/// Checks the get slot request in `rec`.
fn slot_request(h: &H, rec: &[Rec], jobid: u64) {
    let (request, tran) = np_request(h, rec, np::COMMON_SLOT_GET_SLOT);
    assert_eq!(
        request.3,
        Some(NpRequestBody::SlotGetSlot {
            user_id: user(),
            slot_id: slot(),
        })
    );
    assert_eq!(
        tran,
        Some(NpLobbyJobTransaction {
            jobid,
            state: J::GET_SLOT,
            task: J::TASK_GET_SLOT_EXPIRE,
        })
    );
}

/// Checks the second password status request in `rec`.
fn status_request(h: &H, rec: &[Rec], jobid: u64) {
    let (request, tran) = np_request(h, rec, np::COMMON_SECONDPWD_GET_STATUS);
    assert_eq!(
        request.3,
        Some(NpRequestBody::SecondPasswordGetStatus {
            user_id: user(),
            r#type: 3,
        })
    );
    assert_eq!(
        tran,
        Some(NpLobbyJobTransaction {
            jobid,
            state: J::CHECK_SECOND_PASSWORD_STATUS,
            task: J::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
        })
    );
}

/// Checks the second password verified request in `rec`.
fn verified_request(h: &H, rec: &[Rec], jobid: u64) {
    let (request, tran) = np_request(h, rec, np::SRV_SECONDPWD_IS_VERIFIED);
    assert_eq!(
        request.3,
        Some(NpRequestBody::SecondPasswordIsVerified {
            user_id: user(),
            r#type: 3,
            action_index: 0,
        })
    );
    assert_eq!(
        tran,
        Some(NpLobbyJobTransaction {
            jobid,
            state: J::CHECK_SECOND_PASSWORD_VERIFIED,
            task: J::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
        })
    );
}

/// Checks the charge info request in `rec`.
fn charge_request(h: &H, rec: &[Rec], jobid: u64) {
    let (request, tran) = np_request(h, rec, np::SRV_CHARGE_GET_INFO);
    assert_eq!(
        request.3,
        Some(NpRequestBody::ChargeGetInfo {
            user_id: user(),
            client_net_address: "127.0.0.1".to_owned(),
        })
    );
    assert_eq!(
        tran,
        Some(NpLobbyJobTransaction {
            jobid,
            state: J::GET_CHARGE_INFO,
            task: J::TASK_CHARGE_INFO_EXPIRE,
        })
    );
}

/// Checks that the job ended with one fail send and the session state `cli`.
fn assert_end(h: &mut H, clikey: u64, jobid: u64, rec: &[Rec], reason: Reason, cli: CliState) {
    assert_eq!(rec, [fail(clikey, reason)]);
    assert_eq!(waits(h, jobid), None);
    assert_eq!(cli_state(h, clikey), cli);
}

fn slot_res() -> NpMessage {
    NpMessage {
        body: NpMessageBody::SlotGetSlot(ResponseSlotGetSlot {
            slot_id: slot(),
            slot_type: Some("char".to_owned()),
            ..ResponseSlotGetSlot::default()
        }),
        ..response(np::COMMON_SLOT_GET_SLOT)
    }
}

fn status_res(status_code: u32, error_code: i32, block_status: i32, action_mask: u64) -> NpMessage {
    NpMessage {
        status_code,
        error_code,
        body: NpMessageBody::SecondPasswordGetStatus(ResponseSecondPasswordGetStatus {
            block_status,
            blocked_until: 99,
            action_mask,
            ..ResponseSecondPasswordGetStatus::default()
        }),
        ..response(np::COMMON_SECONDPWD_GET_STATUS)
    }
}

fn verified_res(status_code: u32, error_code: i32) -> NpMessage {
    NpMessage {
        status_code,
        error_code,
        ..response(np::SRV_SECONDPWD_IS_VERIFIED)
    }
}

/// A job that waits for the get slot response.
fn at_slot(s: TryEnterGameWorldSeam) -> (H, u64, u64) {
    let (mut h, clikey, jobid, rec) = begin(s, |_| {});
    slot_request(&h, &rec, jobid);
    assert_eq!(waits(&h, jobid), Some(J::GET_SLOT));
    assert_eq!(cli_state(&mut h, clikey), CliState::S3_1);
    (h, clikey, jobid)
}

/// A job that waits for the second password status response.
fn at_status() -> (H, u64, u64) {
    let (mut h, clikey, jobid, rec) = begin(pwd_seam(), |_| {});
    status_request(&h, &rec, jobid);
    assert_eq!(waits(&h, jobid), Some(J::CHECK_SECOND_PASSWORD_STATUS));
    assert_eq!(cli_state(&mut h, clikey), CliState::S3_1);
    (h, clikey, jobid)
}

/// A job that waits for the second password verified response.
fn at_verified() -> (H, u64, u64) {
    let (mut h, clikey, jobid) = at_status();
    let msg = status_res(200, 0, 0, 1);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
        TaskParam::Np(&msg),
    );
    verified_request(&h, &rec, jobid);
    assert_eq!(waits(&h, jobid), Some(J::CHECK_SECOND_PASSWORD_VERIFIED));
    (h, clikey, jobid)
}

/// A job that waits for the charge info response.
fn at_charge() -> (H, u64, u64) {
    let (mut h, clikey, jobid) = at_slot(charge_seam());
    let msg = slot_res();
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_RESPONSE, TaskParam::Np(&msg));
    charge_request(&h, &rec, jobid);
    assert_eq!(waits(&h, jobid), Some(J::GET_CHARGE_INFO));
    (h, clikey, jobid)
}

/// A job that sent the restore req for a character in `IN_TRY_RESTORE`.
fn at_restore(s: TryEnterGameWorldSeam, mobile: bool) -> (H, u64, u64) {
    let (mut h, clikey, jobid, rec) = begin(s, |o| {
        o.is_mobile = mobile;
        pc(o).db.state = CharacterState::IN_TRY_RESTORE;
    });
    assert_gamed_sent(&rec, LobbyGameRestoreCharacterReq::CMD);
    assert_eq!(waits(&h, jobid), Some(J::RESTORE_PC));
    assert_eq!(cli_state(&mut h, clikey), CliState::S3_1);
    (h, clikey, jobid)
}

fn finish_call(clikey: u64, jobid: u64) -> Rec {
    db(
        clikey,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        LobbyDbCall::FinishCharacterRestoration { pcid: PCID },
    )
}

/// A job that waits for `FinishCharacterRestoration`. `task` and `param` are the gamed reply.
fn at_finish(s: TryEnterGameWorldSeam, mobile: bool, task: i32, param: TaskParam<'_>) -> (H, u64, u64) {
    let (mut h, clikey, jobid) = at_restore(s, mobile);
    let rec = exec(&mut h, jobid, task, param);
    assert_eq!(rec, vec![finish_call(clikey, jobid)]);
    assert_eq!(waits(&h, jobid), Some(J::RESTORE_PC));
    (h, clikey, jobid)
}

// Initialize

#[test]
fn initialize_needs_gate_and_slot() {
    let mut job = J::new(seam());
    assert!(!job.initialize(None, slot()));
    assert!(!job.initialize(Some(lgate()), Id128::ZERO));
    assert_eq!(job, J::new(seam()));
    assert!(job.initialize(Some(lgate()), slot()));
}

// init

#[test]
fn init_not_in_lobby_sends_invalid_session_state() {
    let (mut h, clikey, jobid, rec) = begin_on(
        with_gamed(np_daemon(true)),
        seam(),
        CliState::S3_1,
        slot(),
        |_| {},
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S3_1,
    );
}

#[test]
fn init_no_character_sends_no_such_character() {
    let other = Id128::from_halves(0x999, 0x51);
    let (mut h, clikey, jobid, rec) =
        begin_on(with_gamed(np_daemon(true)), seam(), CliState::S2_0, other, |_| {});
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER,
        CliState::S2_0,
    );
}

#[test]
fn init_warrior_needs_enable_play_warrior() {
    let off = TryEnterGameWorldSeam {
        enable_play_warrior: false,
        ..seam()
    };
    let (mut h, clikey, jobid, rec) = begin(off, |o| pc(o).db.job = 11);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NOT_PLAYABLE_JOB,
        CliState::S2_0,
    );
    // The C++ default of `enable-play-warrior` is true.
    let (h, _, jobid, rec) = begin(seam(), |o| pc(o).db.job = 11);
    slot_request(&h, &rec, jobid);
}

/// A change of the character 0x100.
type PcChange = fn(&mut Character);

#[test]
fn init_not_playable_maps_the_error() {
    let cases: [(PcChange, Reason); 3] = [
        (
            |c| c.db.block = true,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_BLOCKED,
        ),
        (
            |c| c.db.state = CharacterState::IN_TRY_DELETE,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_STUCK,
        ),
        (
            |c| c.status.in_playing = true,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NOT_PLAYABLE_CHARACTER,
        ),
    ];
    for (change, reason) in cases {
        let (mut h, clikey, jobid, rec) = begin(seam(), |o| change(pc(o)));
        assert_end(&mut h, clikey, jobid, &rec, reason, CliState::S2_0);
    }
}

#[test]
fn init_no_gamed_sends_world_not_available() {
    let (mut h, clikey, jobid, rec) = begin_on(np_daemon(true), seam(), CliState::S2_0, slot(), |_| {});
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_WORLD_NOT_AVAILABLE,
        CliState::S2_0,
    );
}

#[test]
fn init_ok_goes_to_get_slot_or_status() {
    let _ = at_slot(seam());
    let _ = at_status();
}

#[test]
fn init_mobile_sets_role_and_goes_to_try_enter() {
    // The try enter stand-in ends the job.
    let (mut h, clikey, jobid, rec) = begin(pwd_seam(), |o| {
        o.is_mobile = true;
        o.acb.roles.roles = 0b1;
    });
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
    assert_eq!(owner(&mut h, clikey).acb.roles.roles, 0b110);
}

#[test]
fn init_mobile_restore_goes_to_restore_pc() {
    let _ = at_restore(seam(), true);
}

// restorePcOk, restorePcFail, restorePcExpired

#[test]
fn restore_ok_finishes_restore_then_goes_on() {
    let (mut h, clikey, jobid) = at_finish(seam(), false, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    slot_request(&h, &rec, jobid);
    assert_eq!(pc(owner(&mut h, clikey)).db.state, CharacterState::IN_NORMAL);

    let (mut h, _, jobid) = at_finish(pwd_seam(), false, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    status_request(&h, &rec, jobid);

    let (mut h, clikey, jobid) = at_finish(pwd_seam(), true, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
}

#[test]
fn restore_ok_db_fail_sends_system_error() {
    let (mut h, clikey, jobid) = at_finish(seam(), false, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    let rec = exec(&mut h, jobid, J::TASK_FINISH_RESTORE_DONE, TaskParam::Db(Err(-1)));
    // The C++ does not set the session back to the lobby.
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S3_1,
    );
}

#[test]
fn restore_ok_pc_gone_sends_no_such_character() {
    let (mut h, clikey, jobid) = at_restore(seam(), false);
    owner(&mut h, clikey).characters.retain(|c| c.db.pcid != PCID);
    let rec = exec(&mut h, jobid, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER,
        CliState::S3_1,
    );
}

#[test]
fn restore_done_pc_gone_sends_no_such_character() {
    let (mut h, clikey, jobid) = at_finish(seam(), false, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    owner(&mut h, clikey).characters.retain(|c| c.db.pcid != PCID);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER,
        CliState::S3_1,
    );
}

#[test]
fn restore_ok_wrong_pc_state_sends_system_error() {
    let (mut h, clikey, jobid) = at_restore(seam(), false);
    pc(owner(&mut h, clikey)).db.state = CharacterState::IN_NORMAL;
    let rec = exec(&mut h, jobid, J::TASK_RESTORE_CHARACTER_OK, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S3_1,
    );
}

#[test]
fn restore_fail_maps_the_reason() {
    let cases = [
        (TaskParam::None, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        (
            TaskParam::Short(33),
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_STUCK,
        ),
        (
            TaskParam::Short(34),
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_STUCK,
        ),
        (TaskParam::Short(32), Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR),
        (TaskParam::Short(36), Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR),
    ];
    for (param, reason) in cases {
        let (mut h, clikey, jobid) = at_restore(seam(), false);
        let rec = exec(&mut h, jobid, J::TASK_RESTORE_CHARACTER_FAIL, param);
        assert_end(&mut h, clikey, jobid, &rec, reason, CliState::S3_1);
    }
}

#[test]
fn restore_fail_already_restored_finishes_restore() {
    let (mut h, clikey, jobid) = at_finish(
        seam(),
        false,
        J::TASK_RESTORE_CHARACTER_FAIL,
        TaskParam::Short(35),
    );
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    slot_request(&h, &rec, jobid);
    assert_eq!(pc(owner(&mut h, clikey)).db.state, CharacterState::IN_NORMAL);
}

#[test]
fn restore_expired_sends_world_not_available() {
    let (mut h, clikey, jobid) = at_restore(seam(), false);
    let rec = exec(&mut h, jobid, J::TASK_RESTORE_CHARACTER_EXPIRE, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_WORLD_NOT_AVAILABLE,
        CliState::S3_1,
    );
}

#[test]
fn restore_done_without_pending_call_ends_the_job() {
    // The LIFT task with no pending call is an unknown task: `work` gives false, so the job ends with no action.
    let (mut h, _, jobid) = at_restore(seam(), false);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_FINISH_RESTORE_DONE,
        TaskParam::Db(Ok(DbOut::None)),
    );
    assert_eq!(rec, vec![]);
    assert_eq!(waits(&h, jobid), None);
}

// checkSecondPasswordStatus

#[test]
fn status_no_channel_or_send_fail_sends_service_not_available() {
    for h in [with_gamed(daemon(&config())), with_gamed(np_daemon(false))] {
        let (mut h, clikey, jobid, rec) = begin_on(h, pwd_seam(), CliState::S2_0, slot(), |_| {});
        assert_end(
            &mut h,
            clikey,
            jobid,
            &rec,
            Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            CliState::S2_0,
        );
    }
}

// checkSecondPasswordStatusResponse

#[test]
fn status_response_wrong_session_state_sends_invalid_session_state() {
    let (mut h, clikey, jobid) = at_status();
    owner(&mut h, clikey).state = CliState::S2_0;
    let msg = status_res(200, 0, 0, 0);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
        TaskParam::Np(&msg),
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S2_0,
    );
}

#[test]
fn status_response_no_message_sends_system_error() {
    // BUG(fixed) 0x7d400: the C++ reads a null pointer here.
    let (mut h, clikey, jobid) = at_status();
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
}

#[test]
fn status_response_lock_disabled_or_not_used_goes_to_get_slot() {
    for msg in [status_res(200, 0, 1, 0), status_res(500, 3333, 0, 0)] {
        let (mut h, _, jobid) = at_status();
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&msg),
        );
        slot_request(&h, &rec, jobid);
        assert_eq!(waits(&h, jobid), Some(J::GET_SLOT));
    }
}

#[test]
fn status_response_not_blocked_goes_to_verified() {
    let _ = at_verified();
}

#[test]
fn status_response_fail_paths() {
    let cases = [
        (
            status_res(200, 0, 1, 1),
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_BLOCKED,
        ),
        (status_res(500, 7, 0, 0), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ];
    for (msg, reason) in cases {
        let (mut h, clikey, jobid) = at_status();
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&msg),
        );
        assert_end(&mut h, clikey, jobid, &rec, reason, CliState::S2_0);
    }
}

// checkSecondPasswordStatusExpire

#[test]
fn status_expire_checks_session_state() {
    let (mut h, clikey, jobid) = at_status();
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
        CliState::S2_0,
    );

    let (mut h, clikey, jobid) = at_status();
    owner(&mut h, clikey).state = CliState::S6_0;
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S6_0,
    );
}

// checkSecondPasswordVerified

#[test]
fn verified_no_channel_or_send_fail_sends_service_not_available() {
    for mut h in [daemon(&config()), np_daemon(false)] {
        let clikey = session_on(&mut h, CliState::S3_1, |_| {});
        let mut job = ready(pwd_seam(), slot());
        let (result, _, rec) = run_work(
            &mut h,
            clikey,
            &mut job,
            J::CHECK_SECOND_PASSWORD_VERIFIED,
            0,
            TaskParam::None,
        );
        assert!(!result);
        assert_eq!(
            rec,
            vec![fail(clikey, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
        );
        assert_eq!(cli_state(&mut h, clikey), CliState::S2_0);
    }
}

// checkSecondPasswordVerifiedResponse

#[test]
fn verified_response_wrong_session_state_sends_invalid_session_state() {
    let (mut h, clikey, jobid) = at_verified();
    owner(&mut h, clikey).state = CliState::S2_0;
    let msg = verified_res(200, 0);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
        TaskParam::Np(&msg),
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S2_0,
    );
}

#[test]
fn verified_response_no_message_sends_system_error() {
    let (mut h, clikey, jobid) = at_verified();
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
}

#[test]
fn verified_response_fail_maps_the_error_code() {
    let cases = [
        (
            0xD05,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_NOT_FOUND,
        ),
        (
            0xD06,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_BLOCKED,
        ),
        (
            0xD11,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_ACTION_DISABLED,
        ),
        (
            0xD12,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_NOT_VERIFIED,
        ),
        (0xD07, Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR),
    ];
    for (error_code, reason) in cases {
        let (mut h, clikey, jobid) = at_verified();
        let msg = verified_res(500, error_code);
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
            TaskParam::Np(&msg),
        );
        assert_end(&mut h, clikey, jobid, &rec, reason, CliState::S2_0);
    }
}

#[test]
fn verified_response_ok_goes_to_get_slot() {
    let (mut h, _, jobid) = at_verified();
    let msg = verified_res(200, 0);
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
        TaskParam::Np(&msg),
    );
    slot_request(&h, &rec, jobid);
    assert_eq!(waits(&h, jobid), Some(J::GET_SLOT));
}

// checkSecondPasswordVerifiedExpire

#[test]
fn verified_expire_checks_session_state() {
    let (mut h, clikey, jobid) = at_verified();
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
        CliState::S2_0,
    );

    let (mut h, clikey, jobid) = at_verified();
    owner(&mut h, clikey).state = CliState::S6_0;
    let rec = exec(
        &mut h,
        jobid,
        J::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
        TaskParam::None,
    );
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S6_0,
    );
}

// requestGetSlot

#[test]
fn get_slot_no_channel_or_send_fail_sends_system_error() {
    for h in [with_gamed(daemon(&config())), with_gamed(np_daemon(false))] {
        let (mut h, clikey, jobid, rec) = begin_on(h, seam(), CliState::S2_0, slot(), |_| {});
        assert_end(
            &mut h,
            clikey,
            jobid,
            &rec,
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            CliState::S2_0,
        );
    }
}

// responseGetSlot

#[test]
fn get_slot_response_wrong_session_state_sends_invalid_session_state() {
    let (mut h, clikey, jobid) = at_slot(seam());
    owner(&mut h, clikey).state = CliState::S2_0;
    let msg = slot_res();
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_RESPONSE, TaskParam::Np(&msg));
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S2_0,
    );
}

#[test]
fn get_slot_response_fail_paths_send_system_error() {
    let mut fail_status = slot_res();
    fail_status.status_code = 500;
    let mut mismatch = slot_res();
    let mut not_char = slot_res();
    let mut no_type = slot_res();
    if let (NpMessageBody::SlotGetSlot(m), NpMessageBody::SlotGetSlot(c), NpMessageBody::SlotGetSlot(t)) =
        (&mut mismatch.body, &mut not_char.body, &mut no_type.body)
    {
        m.slot_id = Id128::from_halves(0x999, 0x51);
        c.slot_type = Some("acc".to_owned());
        t.slot_type = None;
    }
    let no_body = response(np::COMMON_SLOT_GET_SLOT);
    for msg in [fail_status, mismatch, not_char, no_type, no_body] {
        let (mut h, clikey, jobid) = at_slot(seam());
        let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_RESPONSE, TaskParam::Np(&msg));
        assert_end(
            &mut h,
            clikey,
            jobid,
            &rec,
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            CliState::S2_0,
        );
    }
    let (mut h, clikey, jobid) = at_slot(seam());
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_RESPONSE, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
}

#[test]
fn get_slot_response_ok_goes_to_try_enter_or_charge() {
    // The try enter stand-in ends the job.
    let (mut h, clikey, jobid) = at_slot(seam());
    let msg = slot_res();
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_RESPONSE, TaskParam::Np(&msg));
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );
    let _ = at_charge();
}

// expireGetSlot

#[test]
fn get_slot_expire_checks_session_state() {
    let (mut h, clikey, jobid) = at_slot(seam());
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_EXPIRE, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        CliState::S2_0,
    );

    let (mut h, clikey, jobid) = at_slot(seam());
    owner(&mut h, clikey).state = CliState::S6_0;
    let rec = exec(&mut h, jobid, J::TASK_GET_SLOT_EXPIRE, TaskParam::None);
    assert_end(
        &mut h,
        clikey,
        jobid,
        &rec,
        Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        CliState::S6_0,
    );
}

// requestChargeGetInfo

#[test]
fn charge_no_channel_or_send_fail_sends_system_error() {
    for mut h in [daemon(&config()), np_daemon(false)] {
        let clikey = session_on(&mut h, CliState::S3_1, |_| {});
        let mut job = ready(charge_seam(), slot());
        let (result, _, rec) = run_work(&mut h, clikey, &mut job, J::GET_CHARGE_INFO, 0, TaskParam::None);
        assert!(!result);
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(cli_state(&mut h, clikey), CliState::S2_0);
    }
}

// Stand-ins: responseChargeGetInfo, expireChargeGetInfo, issueGameWorldToken

#[test]
fn charge_response_and_expire_stand_ins_send_system_error() {
    for task in [J::TASK_CHARGE_INFO_RESPONSE, J::TASK_CHARGE_INFO_EXPIRE] {
        let (mut h, clikey, jobid) = at_charge();
        let rec = exec(&mut h, jobid, task, TaskParam::None);
        assert_end(
            &mut h,
            clikey,
            jobid,
            &rec,
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            CliState::S2_0,
        );
    }
}

#[test]
fn issue_token_stand_in_sends_system_error() {
    let mut h = daemon(&config());
    let clikey = session_on(&mut h, CliState::S3_1, |_| {});
    let mut job = ready(seam(), slot());
    let (result, state, rec) = run_work(
        &mut h,
        clikey,
        &mut job,
        J::ISSUE_GAME_WORLD_TOKEN,
        0,
        TaskParam::None,
    );
    assert!(!result);
    assert_eq!(state, J::ISSUE_GAME_WORLD_TOKEN);
    assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
    assert_eq!(cli_state(&mut h, clikey), CliState::S2_0);
}

#[test]
fn work_ignores_unknown_task() {
    let mut h = daemon(&config());
    let clikey = session_on(&mut h, CliState::S2_0, |_| {});
    let mut job = ready(seam(), slot());
    let (result, state, rec) = run_work(&mut h, clikey, &mut job, J::INIT, 99, TaskParam::None);
    assert!(!result);
    assert_eq!(state, J::INIT);
    assert_eq!(rec, vec![]);
}
