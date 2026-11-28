//! Tests of the charge part of card ld-session: the charge, stop-play, pc-cafe and grade functions of
//! `CliSession`, the charge jobs, the second password jobs and the NP charge and grade handlers.
//!
//! The daemon of most tests is shard 1 of 2 with an NP config. So the NP link is `Remote`, and each NP send is a
//! post of [`Msg::NpSend`] to shard 0. The tests with no NP use [`config`] (the link is `None`).

use contract::testing::{Harness, Recorded};
use contract::{Address, Command, Event, ShardId, ShardInfo, UnixTime};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateChangedGradeLevelNotify, LobbyLobbyGateChangedGradeNotify, LobbyLobbyGateGetChargeInfoFail,
    LobbyLobbyGateHelloReq,
};
use shared::np_channel2::{ECommand, EMessageType, EStsMsgError, IStsMsg, StsParse, StsRequest};

use crate::abandon_charge_job::AbandonChargeJob;
use crate::cli_session::{CliSession, LobbyError, ServiceLocation};
use crate::cli_session_charge::{GradeService, PcCafe, StopPlayTimerEvent, wtoi};
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend, short, take_sent};
use crate::get_charge_info_job::GetChargeInfoJob;
use crate::lobby_job::{CliSessionJobKind, TaskParam};
use crate::lobby_lobby_gate_packet_handler::LOBBYLOBBYGATE_PACKET_VERSION;
use crate::lobby_predefine::CliState;
use crate::np_lobby_charge_handler as charge;
use crate::np_service_channel::NpLobbyJobTransaction;
use crate::np_service_channel::{
    self as np, GradeNotifyGradeChanged, GradeNotifyScoreChanged, NpConfig, NpLink, NpMessage, NpMessageBody,
    NpRequestBody, NpSend, ResponseChargeStart, ResponseSecondPasswordGetStatus, StsCodec, StsFactory,
};
use crate::second_password_get_status_job::{
    GameSecondPasswordGetStatusReqParam, SecondPasswordGetStatusJob,
};
use crate::second_password_is_verified_job::{
    GameSecondPasswordIsVerifiedReqParam, SecondPasswordIsVerifiedJob,
};
use crate::start_charge_job::StartChargeJob;
use crate::stop_charge_job::StopChargeJob;
use crate::tests::{H, Rec, anonymous, at_gate, config, feed_packet, gate, in_world, lgate, seed};
use crate::{Config, Env, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

const WORLD: i16 = 1101;
const PCID: u64 = 0x100;
const TID: u64 = 0x7A;

/// A codec that the shard 1 daemon never uses: only shard 0 has the NP channel.
struct NullSts;

impl IStsMsg for NullSts {
    type Body = NpRequestBody;
    type Message = NpMessage;

    fn initialize(&mut self, _program_id: u32, _game_code: &str) -> bool {
        true
    }

    fn build(&mut self, _request: &StsRequest<'_, NpRequestBody>, _buffer: &mut Vec<u8>) -> EStsMsgError {
        EStsMsgError::SUCCESS
    }

    fn write_receive_data(&mut self, _data: &[u8]) {}

    fn parse(&mut self, _cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpMessage> {
        StsParse::None
    }
}

fn null_sts() -> StsCodec {
    Box::new(NullSts)
}

fn np_config(use_grade: bool) -> Config {
    Config {
        use_grade,
        use_grade_level: use_grade,
        np: Some(NpConfig {
            sts: StsFactory(null_sts),
            program_id: 302,
            game_code: "bns".to_owned(),
            local_ip: "10.0.0.1".to_owned(),
            enable_auction_escrow_service: false,
        }),
        ..config()
    }
}

/// A daemon on shard 1 of 2 with one gate that did its hello.
fn remote_with(config: &Config) -> H {
    let mut h = Harness::with_shard(
        config,
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h.feed(Event::Start);
    let req = LobbyLobbyGateHelloReq {
        predefined_world_id: lgate().wid,
        packet_version: LOBBYLOBBYGATE_PACKET_VERSION,
        internal_port: 10_100,
    };
    let _ = feed_packet(&mut h, gate(), &req);
    let _ = take_sent();
    h
}

fn remote() -> H {
    remote_with(&np_config(false))
}

/// A daemon on shard 0 of 1 with no NP config, and one gate.
fn no_np() -> H {
    let h = crate::tests::daemon(&config());
    let _ = take_sent();
    h
}

/// The account id of the seeded session.
fn account_of(h: &H, clikey: u64) -> Id128 {
    h.service
        .select_cli_session(clikey)
        .map_or(Id128::ZERO, |s| s.acb.id)
}

/// An account of this shard with no session.
fn free_account(h: &H) -> Id128 {
    let shard = h.shard;
    (1000u64..)
        .map(|n| Id128::from_halves(n, 0xF4EE))
        .find(|id| LobbyDaemon::owner_shard(shard, id) == shard.id)
        .unwrap_or(Id128::ZERO)
}

/// An account of the other shard.
fn foreign_account(h: &H) -> Id128 {
    let shard = h.shard;
    (1000u64..)
        .map(|n| Id128::from_halves(n, 0xF0E1))
        .find(|id| LobbyDaemon::owner_shard(shard, id) != shard.id)
        .unwrap_or(Id128::ZERO)
}

fn sess(h: &mut H, clikey: u64) -> &mut CliSession {
    h.service.clisessions.sessions.get_mut(&clikey).unwrap()
}

/// A session in a game world, with its user id and a game world location.
fn seed_world(h: &mut H) -> u64 {
    let clikey = seed(h, CliState::S4_0, in_world());
    let s = sess(h, clikey);
    s.acb.userid = s.acb.id;
    s.ipv4 = 0x0100_007F;
    s.srvloc = Some(location());
    clikey
}

const fn location() -> ServiceLocation {
    ServiceLocation {
        kind: 0,
        wid: WORLD,
        pcid: PCID,
        reserved_stop_play: None,
    }
}

/// Runs `f` on one session with an `Env`, as a job or a handler does.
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
            np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
        };
        f(s, &mut env)
    })
}

/// The NP sends that went to shard 0.
fn np_sends(rec: &[Rec]) -> Vec<NpSend> {
    rec.iter()
        .filter_map(|r| match r {
            Recorded::Post {
                to: Address::Shard(ShardId(0)),
                msg: Msg::NpSend(send),
            } => Some((**send).clone()),
            _ => None,
        })
        .collect()
}

/// The commands that went to the gate. The gate session is on shard 0, so shard 1 posts each frame to it.
fn gate_cmds(rec: &[Rec]) -> Vec<u16> {
    rec.iter()
        .filter_map(|r| match r {
            Recorded::Send { session, cmd, .. } if *session == gate() => Some(*cmd),
            Recorded::Post {
                to: Address::SessionOwner(to),
                msg: Msg::GateFrame { session, frame },
            } if *to == gate() && *session == gate() => {
                frame.get(..2).map(|b| u16::from_le_bytes([b[0], b[1]]))
            }
            _ => None,
        })
        .collect()
}

fn start(h: &mut H, clikey: u64, kind: CliSessionJobKind, task: i32) -> (u64, Vec<Rec>) {
    h.with_cx(|d, cx| d.start_job(cx, clikey, kind, task))
}

fn exec(h: &mut H, jobid: u64, task: i32, msg: Option<&NpMessage>) -> (bool, Vec<Rec>) {
    h.with_cx(|d, cx| {
        let param = msg.map_or(TaskParam::None, TaskParam::Np);
        d.execute_job(cx, jobid, task, param)
    })
}

fn response(command: ECommand, status_code: u32, error_code: i32, body: NpMessageBody) -> NpMessage {
    NpMessage {
        command,
        message_type: EMessageType::Response,
        txn_id: 1,
        complete: true,
        status_code,
        error_code,
        body,
        ..NpMessage::default()
    }
}

fn notify(command: ECommand, body: NpMessageBody) -> NpMessage {
    NpMessage {
        command,
        message_type: EMessageType::Notify,
        txn_id: 0,
        complete: true,
        body,
        ..NpMessage::default()
    }
}

fn tran(jobid: u64, state: i32, task: i32) -> Option<NpLobbyJobTransaction> {
    Some(NpLobbyJobTransaction { jobid, state, task })
}

fn gamed() -> GamedChannelStub {
    GamedChannelStub::acquire(WORLD)
}

// ---- gamed stub ----

#[test]
fn short_keeps_low_16_bits() {
    assert_eq!(short(5), 5);
    assert_eq!(short(-1), -1);
    assert_eq!(short(0x1_0002), 2);
    assert_eq!(short(0x8000), i16::MIN);
}

#[test]
fn wtoi_reads_like_crt() {
    assert_eq!(wtoi("123"), 123);
    assert_eq!(wtoi("  -45x"), -45);
    assert_eq!(wtoi("+7"), 7);
    assert_eq!(wtoi("abc"), 0);
    assert_eq!(wtoi(""), 0);
    assert_eq!(wtoi("99999999999"), i32::MAX);
    assert_eq!(wtoi("-99999999999"), i32::MIN);
}

// ---- CliSession: charge key ----

#[test]
fn set_charge_key_keeps_64_characters() {
    let mut s = CliSession::new(1);
    let long = "k".repeat(70);
    s.set_charge_key(Some(&long));
    assert_eq!(s.charge_key.as_deref().map(str::len), Some(64));
    s.set_charge_key(None);
    assert_eq!(s.charge_key, None);
}

#[test]
fn complete_request_charge_stop_with_no_request_does_nothing() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let ((), rec) = with_session(&mut h, k, |s, env| s.complete_request_charge_stop(env, true));
    assert_eq!(np_sends(&rec), vec![]);
}

#[test]
fn complete_request_charge_stop_ok_sends_response() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).charge_stop_request_txn_id = 77;
    let ((), rec) = with_session(&mut h, k, |s, env| s.complete_request_charge_stop(env, true));
    assert_eq!(
        np_sends(&rec),
        vec![NpSend {
            command: np::SRV_CHARGE_REQUEST_STOP,
            message_type: EMessageType::Response,
            txn_id: 77,
            body: NpRequestBody::ResponseChargeRequestStop {
                status_code: 0,
                reason: None,
                error_code: 0,
            },
            response: false,
            tran: None,
        }]
    );
    assert_eq!(sess(&mut h, k).charge_stop_request_txn_id, 0);
}

#[test]
fn complete_request_charge_stop_fail_sends_bad_data() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).charge_stop_request_txn_id = 78;
    let ((), rec) = with_session(&mut h, k, |s, env| s.complete_request_charge_stop(env, false));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].txn_id, 78);
    assert_eq!(
        sends[0].body,
        NpRequestBody::ResponseChargeRequestStop {
            status_code: 400,
            reason: Some("ErrBadData".to_owned()),
            error_code: 4,
        }
    );
    assert_eq!(sess(&mut h, k).charge_stop_request_txn_id, 0);
}

#[test]
fn complete_request_charge_stop_with_no_np_clears_request() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    sess(&mut h, k).charge_stop_request_txn_id = 79;
    let ((), rec) = with_session(&mut h, k, |s, env| s.complete_request_charge_stop(env, true));
    assert_eq!(rec, vec![]);
    assert_eq!(sess(&mut h, k).charge_stop_request_txn_id, 0);
}

#[test]
fn cleanup_charge_with_key_forces_stop() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    sess(&mut h, k).on_pc_cafe_charge_start();
    let ((), rec) = with_session(&mut h, k, |s, env| s.cleanup_charge(env));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_STOP);
    assert_eq!(sends[0].tran, None);
    assert!(matches!(&sends[0].body, NpRequestBody::ChargeStop { charge_key, .. } if charge_key == "ck"));
    let s = sess(&mut h, k);
    assert_eq!(s.charge_key, None);
    assert!(!s.pc_cafe_charged);
}

#[test]
fn cleanup_charge_with_key_and_no_np_clears_key() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    let ((), rec) = with_session(&mut h, k, |s, env| s.cleanup_charge(env));
    assert_eq!(rec, vec![]);
    assert_eq!(sess(&mut h, k).charge_key, None);
}

#[test]
fn cleanup_charge_with_no_key_completes_request() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).charge_stop_request_txn_id = 5;
    let ((), rec) = with_session(&mut h, k, |s, env| s.cleanup_charge(env));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_REQUEST_STOP);
    assert_eq!(sends[0].txn_id, 5);
}

#[test]
fn on_charge_stop_requested_branches() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).state = CliState::S2_0;
    assert_eq!(
        sess(&mut h, k).on_charge_stop_requested(3),
        Err(LobbyError::LOBERR_INVALID_SESSION_STATE)
    );
    sess(&mut h, k).state = CliState::S4_0;
    assert_eq!(
        sess(&mut h, k).on_charge_stop_requested(3),
        Err(LobbyError::LOBERR_CHARGE_NOT_STARTED)
    );
    sess(&mut h, k).set_charge_key(Some("ck"));
    assert_eq!(sess(&mut h, k).on_charge_stop_requested(3), Ok(()));
    assert_eq!(sess(&mut h, k).charge_stop_request_txn_id, 3);
}

#[test]
fn apply_new_charge_item_not_charged_does_nothing() {
    let mut h = remote();
    let k = seed_world(&mut h);
    assert!(sess(&mut h, k).apply_new_charge_item("new", 60, 9, 2));
    assert_eq!(sess(&mut h, k).charge_key, None);
    sess(&mut h, k).state = CliState::S2_0;
    sess(&mut h, k).set_charge_key(Some("old"));
    assert!(sess(&mut h, k).apply_new_charge_item("new", 60, 9, 2));
    assert_eq!(sess(&mut h, k).charge_key.as_deref(), Some("old"));
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn apply_new_charge_item_sets_key_and_notifies_world() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("old"));
    assert!(sess(&mut h, k).apply_new_charge_item("new", 60, 9, 2));
    assert_eq!(sess(&mut h, k).charge_key.as_deref(), Some("new"));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::ApplyNewChargeItemNotify {
                pcid: PCID,
                charge_key: "new".to_owned(),
                remain_play_time: 60,
                item_id: 9,
                reservations: 2,
            }
        )]
    );
}

#[test]
fn apply_new_charge_item_with_no_world_location_sends_nothing() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("old"));
    sess(&mut h, k).srvloc = Some(ServiceLocation {
        kind: 1,
        ..location()
    });
    assert!(sess(&mut h, k).apply_new_charge_item("new", 60, 9, 2));
    assert_eq!(sess(&mut h, k).charge_key.as_deref(), Some("new"));
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn notify_charge_remain_time_branches() {
    let mut h = remote();
    let k = seed_world(&mut h);
    assert!(sess(&mut h, k).notify_charge_remain_time(30, 1, 4));
    assert_eq!(take_sent(), vec![]);
    sess(&mut h, k).set_charge_key(Some("ck"));
    assert!(sess(&mut h, k).notify_charge_remain_time(30, 1, 4));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::UpdateChargeRemainTimeNotify {
                pcid: PCID,
                remain_play_time: 30,
                reservations: 1,
                item_id: 4,
            }
        )]
    );
    sess(&mut h, k).srvloc = None;
    assert!(sess(&mut h, k).notify_charge_remain_time(30, 1, 4));
    assert_eq!(take_sent(), vec![]);
}

// ---- CliSession: pc-cafe ----

#[test]
fn set_pc_cafe_code_keeps_code() {
    let mut s = CliSession::new(1);
    assert!(s.set_pc_cafe_code(Some("pc")));
    assert_eq!(s.pc_cafe_code.as_deref(), Some("pc"));
    assert!(s.set_pc_cafe_code(None));
    assert_eq!(s.pc_cafe_code, None);
}

#[test]
fn set_pc_cafe_sets_and_unsets() {
    let mut s = CliSession::new(1);
    let bar = PcCafe::TencentNetBar {
        sig_type: 1,
        level: 2,
    };
    s.set_pc_cafe(Some(bar));
    assert_eq!(s.pc_cafe, Some(bar));
    s.set_pc_cafe(None);
    assert_eq!(s.pc_cafe, None);
}

#[test]
fn on_pc_cafe_charge_start_and_stop() {
    let mut s = CliSession::new(1);
    s.on_pc_cafe_charge_start();
    assert!(s.pc_cafe_charged);
    s.on_pc_cafe_charge_stop();
    assert!(!s.pc_cafe_charged);
}

// ---- CliSession: stop play ----

#[test]
fn reserve_stop_play_already_reserved() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).reserved_stop_play = Some(StopPlayTimerEvent {
        clikey: k,
        kick_reason: 1,
        seq: 1,
    });
    assert_eq!(
        sess(&mut h, k).reserve_stop_play(true, 2, 9),
        Err(LobbyError::LOBERR_STOP_PLAY_ALREADY_RESERVED)
    );
}

#[test]
fn reserve_stop_play_not_in_world() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    assert_eq!(
        sess(&mut h, k).reserve_stop_play(true, 2, 9),
        Err(LobbyError::LOBERR_INVALID_STATE)
    );
}

#[test]
fn reserve_stop_play_with_no_location() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).srvloc = None;
    assert_eq!(
        sess(&mut h, k).reserve_stop_play(true, 2, 9),
        Err(LobbyError::LOBERR_SYSTEM)
    );
}

#[test]
fn reserve_stop_play_logout_reserves_on_session() {
    let mut h = remote();
    let k = seed_world(&mut h);
    assert_eq!(sess(&mut h, k).reserve_stop_play(true, 2, 9), Ok(()));
    let event = StopPlayTimerEvent {
        clikey: k,
        kick_reason: 9,
        seq: 1,
    };
    assert_eq!(sess(&mut h, k).reserved_stop_play, Some(event));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::StopPlayNotify {
                pcid: PCID,
                reason: 2
            }
        )]
    );
    assert!(sess(&mut h, k).timeout_stop_play(event));
    assert_eq!(sess(&mut h, k).reserved_stop_play, None);
}

#[test]
fn reserve_stop_play_reserves_on_location() {
    let mut h = remote();
    let k = seed_world(&mut h);
    assert_eq!(sess(&mut h, k).reserve_stop_play(false, 3, 9), Ok(()));
    let event = StopPlayTimerEvent {
        clikey: k,
        kick_reason: 9,
        seq: 1,
    };
    assert_eq!(sess(&mut h, k).reserved_stop_play, None);
    assert_eq!(
        sess(&mut h, k).srvloc.and_then(|l| l.reserved_stop_play),
        Some(event)
    );
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::StopPlayNotify {
                pcid: PCID,
                reason: 3
            }
        )]
    );
    // A second reserve on the location fails.
    assert_eq!(
        sess(&mut h, k).reserve_stop_play(false, 3, 9),
        Err(LobbyError::LOBERR_STOP_PLAY_ALREADY_RESERVED)
    );
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn timeout_stop_play_on_location() {
    let mut h = remote();
    let k = seed_world(&mut h);
    assert_eq!(sess(&mut h, k).reserve_stop_play(false, 3, 9), Ok(()));
    let event = StopPlayTimerEvent {
        clikey: k,
        kick_reason: 9,
        seq: 1,
    };
    let other = StopPlayTimerEvent { seq: 2, ..event };
    assert!(!sess(&mut h, k).timeout_stop_play(other));
    assert!(sess(&mut h, k).timeout_stop_play(event));
    assert_eq!(sess(&mut h, k).srvloc.and_then(|l| l.reserved_stop_play), None);
}

#[test]
fn timeout_stop_play_with_no_location() {
    let mut s = CliSession::new(1);
    let event = StopPlayTimerEvent {
        clikey: 1,
        kick_reason: 9,
        seq: 1,
    };
    assert!(!s.timeout_stop_play(event));
}

// ---- CliSession and presence: grade ----

fn grade_changed(user_id: Id128) -> GradeNotifyGradeChanged {
    GradeNotifyGradeChanged {
        user_id,
        grade_id: 7,
        game_grade_key: "42".to_owned(),
        activation: true,
        grade_count: 2,
        total_effective_from: 100,
        total_effective_to: 200,
        reason: Some("why".to_owned()),
        ..GradeNotifyGradeChanged::default()
    }
}

fn score_changed(user_id: Id128, level_id: i32, score: i32) -> GradeNotifyScoreChanged {
    GradeNotifyScoreChanged {
        user_id,
        level_changed: true,
        level_id,
        accumulate_grade_score: score,
        minimum_level_score: 10,
        maximum_level_score: 90,
        maximum_grade_score: 100,
        ..GradeNotifyScoreChanged::default()
    }
}

fn grade_ready(h: &mut H, clikey: u64) {
    sess(h, clikey).grade_service = GradeService {
        init_grade_level: true,
        init_grade_list: true,
        ..GradeService::default()
    };
}

#[test]
fn notify_changed_grade_with_no_grade_list_does_nothing() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let changed = grade_changed(Id128::ZERO);
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(rec, vec![]);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn notify_changed_grade_in_world_sends_to_gamed() {
    let mut h = remote();
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let changed = grade_changed(Id128::ZERO);
    let (r, _) = with_session(&mut h, k, |s, env| s.notify_changed_grade(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::ChangedGradeNotify {
                pcid: PCID,
                revision: 0,
                game_grade_key: 42,
                grade_id: 7,
                activation: true,
                grade_count: 2,
                total_effective_from: 100,
                total_effective_to: 200,
                reason: "why".to_owned(),
            }
        )]
    );
}

#[test]
fn notify_changed_grade_at_gate_sends_to_gate() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    grade_ready(&mut h, k);
    let changed = grade_changed(Id128::ZERO);
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(gate_cmds(&rec), vec![LobbyLobbyGateChangedGradeNotify::CMD]);
}

#[test]
fn notify_changed_grade_anonymous_or_wrong_state_sends_nothing() {
    let mut h = remote();
    let changed = grade_changed(Id128::ZERO);
    let k = seed(&mut h, CliState::S2_0, anonymous());
    grade_ready(&mut h, k);
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(gate_cmds(&rec), vec![]);
    sess(&mut h, k).state = CliState::S1_1;
    sess(&mut h, k).presence = at_gate();
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(gate_cmds(&rec), vec![]);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn notify_changed_grade_level_with_no_level_does_nothing() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let changed = score_changed(Id128::ZERO, 3, 50);
    let (r, _) = with_session(&mut h, k, |s, env| s.notify_changed_grade_level(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(sess(&mut h, k).grade_service.revision, 0);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn notify_changed_grade_level_bad_values_fail() {
    let mut h = remote();
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    for (level, score) in [(-1, 50), (3, -1), (0, 0)] {
        let changed = score_changed(Id128::ZERO, level, score);
        let (r, _) = with_session(&mut h, k, |s, env| s.notify_changed_grade_level(env, &changed));
        assert_eq!(r, Err(LobbyError::LOBERR_INVALID_PARAMETER));
    }
    assert_eq!(sess(&mut h, k).grade_service.revision, 0);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn notify_changed_grade_level_in_world_sends_to_gamed() {
    let mut h = remote();
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let changed = score_changed(Id128::ZERO, 3, 50);
    let (r, _) = with_session(&mut h, k, |s, env| s.notify_changed_grade_level(env, &changed));
    assert_eq!(r, Ok(()));
    let gs = sess(&mut h, k).grade_service;
    assert_eq!(gs.revision, 1);
    assert_eq!(gs.grade_level.level, 3);
    assert_eq!(gs.grade_level.score, 50);
    assert_eq!(gs.grade_level.max_score, 100);
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::ChangedGradeLevelNotify {
                pcid: PCID,
                revision: 1,
                level_id: 3,
                accumulate_grade_score: 50,
                minimum_level_score: 10,
                maximum_level_score: 90,
                maximum_grade_score: 100,
            }
        )]
    );
}

#[test]
fn notify_changed_grade_level_at_gate_sends_to_gate() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    grade_ready(&mut h, k);
    let changed = score_changed(Id128::ZERO, 3, 50);
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade_level(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(gate_cmds(&rec), vec![LobbyLobbyGateChangedGradeLevelNotify::CMD]);
    // A presence with no gate session sends nothing.
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, anonymous());
    grade_ready(&mut h, k);
    let (r, rec) = with_session(&mut h, k, |s, env| s.notify_changed_grade_level(env, &changed));
    assert_eq!(r, Ok(()));
    assert_eq!(gate_cmds(&rec), vec![]);
}

// ---- StartChargeJob ----

fn start_charge(h: &mut H, clikey: u64) -> (u64, Vec<Rec>) {
    let job = StartChargeJob::initialize(
        h.service.select_cli_session(clikey).unwrap(),
        Some(gamed()),
        TID,
        PCID,
    );
    start(
        h,
        clikey,
        CliSessionJobKind::StartCharge(job.unwrap()),
        StartChargeJob::TASK_INIT,
    )
}

fn start_fail(error: i16) -> Vec<(i16, GamedSend)> {
    vec![(WORLD, GamedSend::StartChargeFail { tid: TID, error })]
}

#[test]
fn start_charge_initialize_with_no_gamed_fails() {
    let h = remote();
    let s = CliSession::new(1);
    assert_eq!(StartChargeJob::initialize(&s, None, TID, PCID), None);
    drop(h);
}

#[test]
fn start_charge_init_not_in_world_fails() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (_, rec) = start_charge(&mut h, k);
    assert_eq!(np_sends(&rec), vec![]);
    assert_eq!(take_sent(), start_fail(6));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_charge_request_sends_to_np() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, rec) = start_charge(&mut h, k);
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_START);
    assert_eq!(
        sends[0].tran,
        tran(jobid, StartChargeJob::START_CHARGE, StartChargeJob::TASK_EXPIRE)
    );
    assert!(matches!(
        sends[0].body,
        NpRequestBody::ChargeStart {
            world_code: 1101,
            client_instance_count: 1,
            ..
        }
    ));
    assert_eq!(h.service.waiting_jobs(), 1);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn start_charge_request_with_no_np_fails() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    let _ = start_charge(&mut h, k);
    assert_eq!(take_sent(), start_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

fn charge_start_ok(base_type: i32) -> NpMessage {
    response(
        np::SRV_CHARGE_START,
        200,
        0,
        NpMessageBody::ChargeStart(Box::new(ResponseChargeStart {
            charge_key: "ck".to_owned(),
            remain_play_time: 600,
            charge_base_type: base_type,
            item_id: 5,
            reservations: 0x1_0003,
            ..ResponseChargeStart::default()
        })),
    )
}

#[test]
fn start_charge_response_ok_sets_key() {
    for (base_type, sent_type, pc_cafe) in [(1, 1, false), (2, 2, true)] {
        let mut h = remote();
        let k = seed_world(&mut h);
        let (jobid, _) = start_charge(&mut h, k);
        let (_, rec) = exec(
            &mut h,
            jobid,
            StartChargeJob::TASK_RESPONSE,
            Some(&charge_start_ok(base_type)),
        );
        assert_eq!(np_sends(&rec), vec![]);
        assert_eq!(
            take_sent(),
            vec![(
                WORLD,
                GamedSend::StartChargeOk {
                    tid: TID,
                    charge_key: "ck".to_owned(),
                    remain_play_time: 600,
                    base_type: sent_type,
                    item_id: 5,
                    reservations: 3,
                }
            )]
        );
        let s = sess(&mut h, k);
        assert_eq!(s.charge_key.as_deref(), Some("ck"));
        assert_eq!(s.pc_cafe_charged, pc_cafe);
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn start_charge_response_ok_not_in_world_stops_charge() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = start_charge(&mut h, k);
    sess(&mut h, k).state = CliState::S2_0;
    let (_, rec) = exec(
        &mut h,
        jobid,
        StartChargeJob::TASK_RESPONSE,
        Some(&charge_start_ok(1)),
    );
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_STOP);
    assert_eq!(take_sent(), start_fail(6));
    assert_eq!(sess(&mut h, k).charge_key, None);
}

#[test]
fn start_charge_response_ok_with_no_body_reads_zero() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = start_charge(&mut h, k);
    let msg = response(np::SRV_CHARGE_START, 200, 0, NpMessageBody::None);
    let _ = exec(&mut h, jobid, StartChargeJob::TASK_RESPONSE, Some(&msg));
    assert!(matches!(
        take_sent().as_slice(),
        [(
            WORLD,
            GamedSend::StartChargeOk {
                base_type: 2,
                remain_play_time: 0,
                ..
            }
        )]
    ));
}

#[test]
fn start_charge_response_fail_maps_error() {
    for (code, error) in [
        (0x1004, 36),
        (0x1005, 37),
        (0x1006, 38),
        (0x1007, 39),
        (0x100B, 40),
        (0x100D, 41),
        (0x1001, 1),
    ] {
        let mut h = remote();
        let k = seed_world(&mut h);
        let (jobid, _) = start_charge(&mut h, k);
        let msg = response(np::SRV_CHARGE_START, 500, code, NpMessageBody::None);
        let _ = exec(&mut h, jobid, StartChargeJob::TASK_RESPONSE, Some(&msg));
        assert_eq!(take_sent(), start_fail(error));
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn start_charge_response_with_no_param_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = start_charge(&mut h, k);
    let _ = exec(&mut h, jobid, StartChargeJob::TASK_RESPONSE, None);
    assert_eq!(take_sent(), start_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_charge_expire_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = start_charge(&mut h, k);
    let (_, _) = h.with_cx(|d, cx| {
        d.resume_job(
            cx,
            jobid,
            StartChargeJob::START_CHARGE,
            StartChargeJob::TASK_EXPIRE,
        )
    });
    assert_eq!(take_sent(), start_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- StopChargeJob ----

fn stop_charge(h: &mut H, clikey: u64, key: &str) -> (u64, Vec<Rec>) {
    let owner = h.service.select_cli_session(clikey).unwrap();
    let job = StopChargeJob::initialize(owner, Some(gamed()), TID, PCID, Some(key));
    start(
        h,
        clikey,
        CliSessionJobKind::StopCharge(job.unwrap()),
        StopChargeJob::TASK_INIT,
    )
}

fn stop_fail(error: i16) -> Vec<(i16, GamedSend)> {
    vec![(WORLD, GamedSend::StopChargeFail { tid: TID, error })]
}

#[test]
fn stop_charge_initialize_bad_parameter_fails() {
    let s = CliSession::new(1);
    assert_eq!(StopChargeJob::initialize(&s, None, TID, PCID, Some("ck")), None);
    assert_eq!(
        StopChargeJob::initialize(&s, Some(gamed()), TID, PCID, None),
        None
    );
    assert_eq!(
        StopChargeJob::initialize(&s, Some(gamed()), TID, PCID, Some("")),
        None
    );
}

#[test]
fn stop_charge_init_not_charged_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (_, rec) = stop_charge(&mut h, k, "ck");
    assert_eq!(np_sends(&rec), vec![]);
    assert_eq!(take_sent(), stop_fail(42));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn stop_charge_request_sends_owner_key() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("owner"));
    sess(&mut h, k).on_pc_cafe_charge_start();
    let (jobid, rec) = stop_charge(&mut h, k, "asked");
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_STOP);
    assert_eq!(
        sends[0].tran,
        tran(jobid, StopChargeJob::STOP_CHARGE, StopChargeJob::TASK_EXPIRE)
    );
    assert!(matches!(&sends[0].body, NpRequestBody::ChargeStop { charge_key, .. } if charge_key == "owner"));
    let s = sess(&mut h, k);
    assert_eq!(s.charge_key, None);
    assert!(!s.pc_cafe_charged);
    assert_eq!(h.service.waiting_jobs(), 1);
}

#[test]
fn stop_charge_initialize_keeps_64_characters() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let long = "k".repeat(70);
    sess(&mut h, k).set_charge_key(Some(&long));
    let (_, rec) = stop_charge(&mut h, k, &long);
    let sends = np_sends(&rec);
    assert!(matches!(&sends[0].body, NpRequestBody::ChargeStop { charge_key, .. } if charge_key.len() == 64));
}

#[test]
fn stop_charge_request_with_no_np_fails() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    let _ = stop_charge(&mut h, k, "ck");
    assert_eq!(take_sent(), stop_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn stop_charge_response_ok_completes_request() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    sess(&mut h, k).charge_stop_request_txn_id = 12;
    let (jobid, _) = stop_charge(&mut h, k, "ck");
    let msg = response(np::SRV_CHARGE_STOP, 200, 0, NpMessageBody::None);
    let (_, rec) = exec(&mut h, jobid, StopChargeJob::TASK_RESPONSE, Some(&msg));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].txn_id, 12);
    assert!(matches!(
        sends[0].body,
        NpRequestBody::ResponseChargeRequestStop { status_code: 0, .. }
    ));
    assert_eq!(take_sent(), vec![(WORLD, GamedSend::StopChargeOk { tid: TID })]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn stop_charge_response_fail_maps_error() {
    for (code, error) in [(4100, 43), (4104, 44), (4101, 1)] {
        let mut h = remote();
        let k = seed_world(&mut h);
        sess(&mut h, k).set_charge_key(Some("ck"));
        sess(&mut h, k).charge_stop_request_txn_id = 12;
        let (jobid, _) = stop_charge(&mut h, k, "ck");
        let msg = response(np::SRV_CHARGE_STOP, 500, code, NpMessageBody::None);
        let (_, rec) = exec(&mut h, jobid, StopChargeJob::TASK_RESPONSE, Some(&msg));
        let sends = np_sends(&rec);
        assert!(matches!(
            sends[0].body,
            NpRequestBody::ResponseChargeRequestStop {
                status_code: 400,
                error_code: 4,
                ..
            }
        ));
        assert_eq!(take_sent(), stop_fail(error));
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn stop_charge_response_with_no_param_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    let (jobid, _) = stop_charge(&mut h, k, "ck");
    let _ = exec(&mut h, jobid, StopChargeJob::TASK_RESPONSE, None);
    assert_eq!(take_sent(), stop_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn stop_charge_expire_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    sess(&mut h, k).charge_stop_request_txn_id = 12;
    let (jobid, _) = stop_charge(&mut h, k, "ck");
    let (_, rec) = exec(&mut h, jobid, StopChargeJob::TASK_EXPIRE, None);
    assert!(matches!(
        np_sends(&rec)[0].body,
        NpRequestBody::ResponseChargeRequestStop { status_code: 400, .. }
    ));
    assert_eq!(take_sent(), stop_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- AbandonChargeJob ----

fn abandon(h: &mut H, clikey: u64) -> (u64, Vec<Rec>) {
    let owner = h.service.select_cli_session(clikey).unwrap();
    let job = AbandonChargeJob::initialize(owner, PCID, Some("ck"));
    start(
        h,
        clikey,
        CliSessionJobKind::AbandonCharge(job.unwrap()),
        AbandonChargeJob::TASK_INIT,
    )
}

#[test]
fn abandon_charge_initialize_bad_parameter_fails() {
    let s = CliSession::new(1);
    assert_eq!(AbandonChargeJob::initialize(&s, PCID, None), None);
    assert_eq!(AbandonChargeJob::initialize(&s, PCID, Some("")), None);
}

#[test]
fn abandon_charge_init_not_in_world_ends() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (_, rec) = abandon(&mut h, k);
    assert_eq!(np_sends(&rec), vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn abandon_charge_request_sends_to_np() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, rec) = abandon(&mut h, k);
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_ABANDON);
    assert_eq!(
        sends[0].tran,
        tran(
            jobid,
            AbandonChargeJob::ABANDON_CHARGE,
            AbandonChargeJob::TASK_TRANSACTION
        )
    );
    assert!(matches!(&sends[0].body, NpRequestBody::ChargeAbandon { charge_key, .. } if charge_key == "ck"));
    assert_eq!(h.service.waiting_jobs(), 1);
}

#[test]
fn abandon_charge_request_with_no_np_ends() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    let _ = abandon(&mut h, k);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn abandon_charge_response_and_expire_end_job() {
    for task in [AbandonChargeJob::TASK_RESPONSE, AbandonChargeJob::TASK_EXPIRE] {
        let mut h = remote();
        let k = seed_world(&mut h);
        let (jobid, _) = abandon(&mut h, k);
        let _ = exec(&mut h, jobid, task, None);
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn abandon_charge_transaction_expiry_ends_job() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = abandon(&mut h, k);
    let (_, _) = h.with_cx(|d, cx| {
        d.resume_job(
            cx,
            jobid,
            AbandonChargeJob::ABANDON_CHARGE,
            AbandonChargeJob::TASK_TRANSACTION,
        )
    });
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- GetChargeInfoJob ----

fn get_charge_info(h: &mut H, clikey: u64, with_gate: bool) -> (u64, Vec<Rec>) {
    let job = GetChargeInfoJob::new(with_gate.then(lgate));
    start(
        h,
        clikey,
        CliSessionJobKind::GetChargeInfo(job),
        GetChargeInfoJob::TASK_INIT,
    )
}

#[test]
fn get_charge_info_init_not_in_lobby_ends() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (_, rec) = get_charge_info(&mut h, k, true);
    assert_eq!(np_sends(&rec), vec![]);
    assert_eq!(gate_cmds(&rec), vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn get_charge_info_init_with_no_gate_ends() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (_, rec) = get_charge_info(&mut h, k, false);
    assert_eq!(np_sends(&rec), vec![]);
    assert_eq!(gate_cmds(&rec), vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn get_charge_info_request_sends_to_np() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (jobid, rec) = get_charge_info(&mut h, k, true);
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_CHARGE_GET_INFO);
    assert_eq!(
        sends[0].tran,
        tran(
            jobid,
            GetChargeInfoJob::GET_CHARGE_INFO,
            GetChargeInfoJob::TASK_EXPIRE
        )
    );
    assert_eq!(gate_cmds(&rec), vec![]);
    assert_eq!(h.service.waiting_jobs(), 1);
}

#[test]
fn get_charge_info_request_with_no_np_fails() {
    let mut h = no_np();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (_, rec) = get_charge_info(&mut h, k, true);
    assert_eq!(gate_cmds(&rec), vec![LobbyLobbyGateGetChargeInfoFail::CMD]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn get_charge_info_response_ends_job() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (jobid, _) = get_charge_info(&mut h, k, true);
    let msg = response(np::SRV_CHARGE_GET_INFO, 200, 0, NpMessageBody::None);
    let (_, rec) = exec(&mut h, jobid, GetChargeInfoJob::TASK_RESPONSE, Some(&msg));
    assert_eq!(gate_cmds(&rec), vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn get_charge_info_expire_fails() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let (jobid, _) = get_charge_info(&mut h, k, true);
    let (_, rec) = exec(&mut h, jobid, GetChargeInfoJob::TASK_EXPIRE, None);
    assert_eq!(gate_cmds(&rec), vec![LobbyLobbyGateGetChargeInfoFail::CMD]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- SecondPasswordGetStatusJob ----

fn get_status_param(gamed: Option<GamedChannelStub>) -> GameSecondPasswordGetStatusReqParam {
    GameSecondPasswordGetStatusReqParam {
        gamed,
        gametid: TID,
        pcid: PCID,
        r#type: 2,
    }
}

fn get_status(h: &mut H, clikey: u64, param: Option<GameSecondPasswordGetStatusReqParam>) -> (u64, Vec<Rec>) {
    let job = SecondPasswordGetStatusJob::new(param);
    start(
        h,
        clikey,
        CliSessionJobKind::SecondPasswordGetStatus(job),
        SecondPasswordGetStatusJob::TASK_INIT,
    )
}

fn get_status_fail(error: i16) -> Vec<(i16, GamedSend)> {
    vec![(
        WORLD,
        GamedSend::SecondPasswordGetStatusFail {
            tid: TID,
            pcid: PCID,
            error,
        },
    )]
}

#[test]
fn second_password_get_status_init_bad_parameter_ends() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let _ = get_status(&mut h, k, None);
    assert_eq!(h.service.waiting_jobs(), 0);
    let _ = get_status(&mut h, k, Some(get_status_param(None)));
    assert_eq!(h.service.waiting_jobs(), 0);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn second_password_get_status_init_not_in_world_fails() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let _ = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    assert_eq!(take_sent(), get_status_fail(6));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_get_status_request_sends_to_np() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, rec) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::COMMON_SECONDPWD_GET_STATUS);
    assert_eq!(
        sends[0].tran,
        tran(
            jobid,
            SecondPasswordGetStatusJob::GET_STATUS,
            SecondPasswordGetStatusJob::TASK_EXPIRE
        )
    );
    assert!(matches!(
        sends[0].body,
        NpRequestBody::SecondPasswordGetStatus { r#type: 2, .. }
    ));
    assert_eq!(h.service.waiting_jobs(), 1);
}

#[test]
fn second_password_get_status_request_with_no_np_fails() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    let _ = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    assert_eq!(take_sent(), get_status_fail(7));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_get_status_response_ok_sends_status() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    let body = NpMessageBody::SecondPasswordGetStatus(ResponseSecondPasswordGetStatus {
        block_status: 1,
        auth_fail_limit_count: 5,
        auth_fail_count: 2,
        blocked_until: 300,
        delete_at: 400,
        action_mask: 0xF0,
    });
    let msg = response(np::COMMON_SECONDPWD_GET_STATUS, 200, 0, body);
    let _ = exec(
        &mut h,
        jobid,
        SecondPasswordGetStatusJob::TASK_RESPONSE,
        Some(&msg),
    );
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::SecondPasswordGetStatusOk {
                tid: TID,
                pcid: PCID,
                blocked: 1,
                auth_fail_limit_count: 5,
                auth_fail_count: 2,
                blocked_until: 300,
                delete_at: 400,
                action_mask: 0xF0,
            }
        )]
    );
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_get_status_response_ok_with_no_body_reads_zero() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    let msg = response(np::COMMON_SECONDPWD_GET_STATUS, 200, 0, NpMessageBody::None);
    let _ = exec(
        &mut h,
        jobid,
        SecondPasswordGetStatusJob::TASK_RESPONSE,
        Some(&msg),
    );
    assert!(matches!(
        take_sent().as_slice(),
        [(
            WORLD,
            GamedSend::SecondPasswordGetStatusOk {
                blocked: 0,
                action_mask: 0,
                ..
            }
        )]
    ));
}

#[test]
fn second_password_get_status_response_fail_maps_error() {
    for (code, error) in [(3333, 67), (3334, 1)] {
        let mut h = remote();
        let k = seed_world(&mut h);
        let (jobid, _) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
        let msg = response(np::COMMON_SECONDPWD_GET_STATUS, 500, code, NpMessageBody::None);
        let _ = exec(
            &mut h,
            jobid,
            SecondPasswordGetStatusJob::TASK_RESPONSE,
            Some(&msg),
        );
        assert_eq!(take_sent(), get_status_fail(error));
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn second_password_get_status_response_with_no_param_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    let _ = exec(&mut h, jobid, SecondPasswordGetStatusJob::TASK_RESPONSE, None);
    assert_eq!(take_sent(), get_status_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_get_status_expire_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = get_status(&mut h, k, Some(get_status_param(Some(gamed()))));
    let _ = exec(&mut h, jobid, SecondPasswordGetStatusJob::TASK_EXPIRE, None);
    assert_eq!(take_sent(), get_status_fail(7));
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- SecondPasswordIsVerifiedJob ----

fn is_verified_param(gamed: Option<GamedChannelStub>) -> GameSecondPasswordIsVerifiedReqParam {
    GameSecondPasswordIsVerifiedReqParam {
        gamed,
        gametid: TID,
        pcid: PCID,
        r#type: 2,
        action_index: -1,
    }
}

fn is_verified(
    h: &mut H,
    clikey: u64,
    param: Option<GameSecondPasswordIsVerifiedReqParam>,
) -> (u64, Vec<Rec>) {
    let job = SecondPasswordIsVerifiedJob::new(param);
    start(
        h,
        clikey,
        CliSessionJobKind::SecondPasswordIsVerified(job),
        SecondPasswordIsVerifiedJob::TASK_INIT,
    )
}

fn is_verified_fail(error: i16) -> Vec<(i16, GamedSend)> {
    vec![(
        WORLD,
        GamedSend::SecondPasswordIsVerifiedFail {
            tid: TID,
            pcid: PCID,
            error,
        },
    )]
}

#[test]
fn second_password_is_verified_init_bad_parameter_ends() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let _ = is_verified(&mut h, k, None);
    assert_eq!(h.service.waiting_jobs(), 0);
    let _ = is_verified(&mut h, k, Some(is_verified_param(None)));
    assert_eq!(h.service.waiting_jobs(), 0);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn second_password_is_verified_init_not_in_world_sends_get_status_fail() {
    let mut h = remote();
    let k = seed(&mut h, CliState::S2_0, at_gate());
    let _ = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    assert_eq!(take_sent(), get_status_fail(6));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_is_verified_request_sends_to_np() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, rec) = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].command, np::SRV_SECONDPWD_IS_VERIFIED);
    assert_eq!(
        sends[0].tran,
        tran(
            jobid,
            SecondPasswordIsVerifiedJob::IS_VERIFIED,
            SecondPasswordIsVerifiedJob::TASK_EXPIRE
        )
    );
    assert!(matches!(
        sends[0].body,
        NpRequestBody::SecondPasswordIsVerified {
            r#type: 2,
            action_index: u32::MAX,
            ..
        }
    ));
    assert_eq!(h.service.waiting_jobs(), 1);
}

#[test]
fn second_password_is_verified_request_with_no_np_fails() {
    let mut h = no_np();
    let k = seed_world(&mut h);
    let _ = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    assert_eq!(take_sent(), is_verified_fail(7));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_is_verified_response_ok() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    let msg = response(np::SRV_SECONDPWD_IS_VERIFIED, 200, 0, NpMessageBody::None);
    let _ = exec(
        &mut h,
        jobid,
        SecondPasswordIsVerifiedJob::TASK_RESPONSE,
        Some(&msg),
    );
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::SecondPasswordIsVerifiedOk { tid: TID, pcid: PCID }
        )]
    );
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_is_verified_response_fail_maps_error() {
    for (code, error) in [(0xD05, 68), (0xD06, 69), (0xD11, 70), (0xD12, 71), (0xD13, 1)] {
        let mut h = remote();
        let k = seed_world(&mut h);
        let (jobid, _) = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
        let msg = response(np::SRV_SECONDPWD_IS_VERIFIED, 500, code, NpMessageBody::None);
        let _ = exec(
            &mut h,
            jobid,
            SecondPasswordIsVerifiedJob::TASK_RESPONSE,
            Some(&msg),
        );
        assert_eq!(take_sent(), is_verified_fail(error));
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn second_password_is_verified_response_with_no_param_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    let _ = exec(&mut h, jobid, SecondPasswordIsVerifiedJob::TASK_RESPONSE, None);
    assert_eq!(take_sent(), is_verified_fail(2));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn second_password_is_verified_expire_fails() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let (jobid, _) = is_verified(&mut h, k, Some(is_verified_param(Some(gamed()))));
    let _ = exec(&mut h, jobid, SecondPasswordIsVerifiedJob::TASK_EXPIRE, None);
    assert_eq!(take_sent(), is_verified_fail(7));
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- NP handlers ----

type Handler = crate::np_lobby_message_handler::NpHandler;

fn call(h: &mut H, handler: Handler, msg: &NpMessage) -> (bool, Vec<Rec>) {
    h.with_cx(|d, cx| handler(d, cx, msg, None))
}

fn request_stop(user_id: Id128, reason: Option<&str>) -> NpMessage {
    NpMessage {
        command: np::SRV_CHARGE_REQUEST_STOP,
        message_type: EMessageType::Request,
        txn_id: 31,
        complete: true,
        body: NpMessageBody::ChargeRequestStop {
            user_id,
            reason: reason.map(str::to_owned),
        },
        ..NpMessage::default()
    }
}

fn apply_new_item(user_id: Id128) -> NpMessage {
    notify(
        np::SRV_CHARGE_NOTIFY_APPLY_NEW_CHARGE_ITEM,
        NpMessageBody::ChargeNotifyApplyNewItem {
            user_id,
            remain_play_time: 90,
            reservations: 0x1_0004,
            item_id: 8,
            computation_basis: 1,
            charge_key: "new".to_owned(),
        },
    )
}

fn remain_time(user_id: Id128) -> NpMessage {
    notify(
        np::SRV_CHARGE_NOTIFY_REMAIN_TIME,
        NpMessageBody::ChargeNotifyRemainTime {
            user_id,
            remain_play_time: 45,
            reservations: 1,
            item_id: 8,
            computation_basis: 1,
        },
    )
}

fn grade_notify(user_id: Id128) -> NpMessage {
    notify(
        np::SRV_GRADE_NOTIFY_GRADE_CHANGED,
        NpMessageBody::GradeNotifyGradeChanged(Box::new(grade_changed(user_id))),
    )
}

fn score_notify(user_id: Id128, level_id: i32) -> NpMessage {
    notify(
        np::SRV_GRADE_NOTIFY_SCORE_CHANGED,
        NpMessageBody::GradeNotifyScoreChanged(Box::new(score_changed(user_id, level_id, 50))),
    )
}

#[test]
fn np_charge_handlers_need_type_and_body() {
    let mut h = remote();
    let handlers: [(Handler, NpMessage); 5] = [
        (
            charge::handle_srv_charge_request_stop,
            request_stop(Id128::ZERO, None),
        ),
        (
            charge::handle_srv_charge_notify_apply_new_charge_item,
            apply_new_item(Id128::ZERO),
        ),
        (
            charge::handle_srv_charge_notify_remain_time,
            remain_time(Id128::ZERO),
        ),
        (
            charge::handle_srv_grade_notify_grade_changed,
            grade_notify(Id128::ZERO),
        ),
        (
            charge::handle_srv_grade_notify_score_changed,
            score_notify(Id128::ZERO, 3),
        ),
    ];
    for (handler, msg) in handlers {
        // The wrong message type.
        let wrong_type = NpMessage {
            message_type: EMessageType::Response,
            ..msg.clone()
        };
        assert_eq!(call(&mut h, handler, &wrong_type), (false, vec![]));
        // The right type with no body.
        let no_body = NpMessage {
            body: NpMessageBody::None,
            ..msg
        };
        assert_eq!(call(&mut h, handler, &no_body), (false, vec![]));
    }
}

#[test]
fn np_charge_handlers_route_to_account_shard() {
    let mut h = remote();
    let other = foreign_account(&h);
    let handlers: [(Handler, NpMessage); 5] = [
        (charge::handle_srv_charge_request_stop, request_stop(other, None)),
        (
            charge::handle_srv_charge_notify_apply_new_charge_item,
            apply_new_item(other),
        ),
        (charge::handle_srv_charge_notify_remain_time, remain_time(other)),
        (charge::handle_srv_grade_notify_grade_changed, grade_notify(other)),
        (
            charge::handle_srv_grade_notify_score_changed,
            score_notify(other, 3),
        ),
    ];
    for (handler, msg) in handlers {
        let (handled, rec) = call(&mut h, handler, &msg);
        assert!(handled);
        assert_eq!(
            rec,
            vec![Recorded::Post {
                to: Address::Shard(ShardId(0)),
                msg: Msg::NpHandle(Box::new(msg)),
            }]
        );
    }
}

#[test]
fn handle_srv_charge_request_stop_with_no_session_sends_not_online() {
    let mut h = remote();
    let user = free_account(&h);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_charge_request_stop,
        &request_stop(user, None),
    );
    assert!(handled);
    assert_eq!(
        np_sends(&rec),
        vec![NpSend {
            command: np::SRV_CHARGE_REQUEST_STOP,
            message_type: EMessageType::Response,
            txn_id: 31,
            body: NpRequestBody::ResponseChargeRequestStop {
                status_code: 400,
                reason: Some("ErrUserNotOnline".to_owned()),
                error_code: 3007,
            },
            response: false,
            tran: None,
        }]
    );
}

#[test]
fn handle_srv_charge_request_stop_denied_sends_bad_data() {
    let mut h = remote();
    let k = seed_world(&mut h);
    let user = account_of(&h, k);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_charge_request_stop,
        &request_stop(user, None),
    );
    assert!(handled);
    let sends = np_sends(&rec);
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].txn_id, 31);
    assert_eq!(
        sends[0].body,
        NpRequestBody::ResponseChargeRequestStop {
            status_code: 400,
            reason: Some("ErrBadData".to_owned()),
            error_code: 4,
        }
    );
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn handle_srv_charge_request_stop_reserves_stop_play() {
    for (reason, stop_play_reason) in [
        (None, 0),
        (Some("Already Charge"), 1),
        (Some("Terminate"), 2),
        (Some("Suspend"), 3),
        (Some("Abandon"), 4),
        (Some("IPKick"), 5),
        (Some("Other"), 0),
    ] {
        let mut h = remote();
        let k = seed_world(&mut h);
        sess(&mut h, k).set_charge_key(Some("ck"));
        let user = account_of(&h, k);
        let (handled, rec) = call(
            &mut h,
            charge::handle_srv_charge_request_stop,
            &request_stop(user, reason),
        );
        assert!(handled);
        assert_eq!(np_sends(&rec), vec![]);
        assert_eq!(sess(&mut h, k).charge_stop_request_txn_id, 31);
        assert_eq!(
            take_sent(),
            vec![(
                WORLD,
                GamedSend::StopPlayNotify {
                    pcid: PCID,
                    reason: stop_play_reason,
                }
            )]
        );
        assert_eq!(
            sess(&mut h, k)
                .srvloc
                .and_then(|l| l.reserved_stop_play)
                .map(|e| e.kick_reason),
            Some(9)
        );
    }
}

#[test]
fn handle_srv_charge_notify_apply_new_charge_item_branches() {
    let mut h = remote();
    let user = free_account(&h);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_charge_notify_apply_new_charge_item,
        &apply_new_item(user),
    );
    assert!(handled);
    assert_eq!(rec, vec![]);
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("old"));
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_charge_notify_apply_new_charge_item,
        &apply_new_item(user),
    );
    assert!(handled);
    assert_eq!(sess(&mut h, k).charge_key.as_deref(), Some("new"));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::ApplyNewChargeItemNotify {
                pcid: PCID,
                charge_key: "new".to_owned(),
                remain_play_time: 90,
                item_id: 8,
                reservations: 4,
            }
        )]
    );
}

#[test]
fn handle_srv_charge_notify_remain_time_branches() {
    let mut h = remote();
    let user = free_account(&h);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_charge_notify_remain_time,
        &remain_time(user),
    );
    assert!(handled);
    assert_eq!(rec, vec![]);
    let k = seed_world(&mut h);
    sess(&mut h, k).set_charge_key(Some("ck"));
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_charge_notify_remain_time,
        &remain_time(user),
    );
    assert!(handled);
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::UpdateChargeRemainTimeNotify {
                pcid: PCID,
                remain_play_time: 45,
                reservations: 1,
                item_id: 8,
            }
        )]
    );
}

#[test]
fn handle_srv_grade_notify_grade_changed_branches() {
    // No session.
    let mut h = remote_with(&np_config(true));
    let user = free_account(&h);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_grade_notify_grade_changed,
        &grade_notify(user),
    );
    assert!(handled);
    assert_eq!(rec, vec![]);
    // The grade is in use: the session sends the change.
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_grade_notify_grade_changed,
        &grade_notify(user),
    );
    assert!(handled);
    assert_eq!(take_sent().len(), 1);
    // The grade is not in use: the session does nothing.
    let mut h = remote();
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_grade_notify_grade_changed,
        &grade_notify(user),
    );
    assert!(handled);
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn handle_srv_grade_notify_score_changed_branches() {
    // No session.
    let mut h = remote_with(&np_config(true));
    let user = free_account(&h);
    let (handled, rec) = call(
        &mut h,
        charge::handle_srv_grade_notify_score_changed,
        &score_notify(user, 3),
    );
    assert!(handled);
    assert_eq!(rec, vec![]);
    // The level is in use: a bad level is a handle fail, a good level goes to the world.
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_grade_notify_score_changed,
        &score_notify(user, -1),
    );
    assert!(handled);
    assert_eq!(take_sent(), vec![]);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_grade_notify_score_changed,
        &score_notify(user, 3),
    );
    assert!(handled);
    assert_eq!(take_sent().len(), 1);
    assert_eq!(sess(&mut h, k).grade_service.revision, 1);
    // The level is not in use: the session does nothing.
    let mut h = remote();
    let k = seed_world(&mut h);
    grade_ready(&mut h, k);
    let user = account_of(&h, k);
    let (handled, _) = call(
        &mut h,
        charge::handle_srv_grade_notify_score_changed,
        &score_notify(user, 3),
    );
    assert!(handled);
    assert_eq!(take_sent(), vec![]);
    assert_eq!(sess(&mut h, k).grade_service.revision, 0);
}

#[test]
fn np_dispatch_knows_charge_commands() {
    use crate::np_lobby_message_handler::dispatch_np_lobby_message_handler;
    for cmd in [
        np::SRV_CHARGE_REQUEST_STOP,
        np::SRV_CHARGE_NOTIFY_REMAIN_TIME,
        np::SRV_CHARGE_NOTIFY_APPLY_NEW_CHARGE_ITEM,
        np::SRV_GRADE_NOTIFY_GRADE_CHANGED,
        np::SRV_GRADE_NOTIFY_SCORE_CHANGED,
    ] {
        assert!(dispatch_np_lobby_message_handler(cmd).is_some());
    }
}

// ---- GameTimeQueue / GameTimeScheduler ----

/// A daemon with a scheduler. Queue `index` holds `keys`.
fn with_scheduler(h: &mut H, index: usize, keys: &[u64]) {
    let mut s = crate::game_time_schedule::GameTimeScheduler::new();
    assert!(s.initialize());
    s.queues[index].queue.extend_from_slice(keys);
    h.service.game_time_scheduler = Some(s);
}

fn scheduler(h: &H) -> &crate::game_time_schedule::GameTimeScheduler {
    h.service.game_time_scheduler.as_ref().unwrap()
}

#[test]
fn game_time_queue_block_stops_play() {
    let mut h = remote();
    let key = seed_world(&mut h);
    let _ = take_sent();
    with_scheduler(&mut h, 5, &[key, 0xDEAD]);
    let ((), rec) = h.with_cx(|d, cx| d.game_time_queue_block(cx, 5));
    assert_eq!(rec, vec![]);
    let q = &scheduler(&h).queues[5];
    assert!(q.block);
    assert!(q.queue.is_empty());
    assert_eq!(q.index, 5);
    // The session in the world gets the stop play with logout, stop reason 6 and kick reason 12.
    let reserved = StopPlayTimerEvent {
        clikey: key,
        kick_reason: 12,
        seq: 1,
    };
    assert_eq!(sess(&mut h, key).reserved_stop_play, Some(reserved));
    assert_eq!(
        take_sent(),
        vec![(
            WORLD,
            GamedSend::StopPlayNotify {
                pcid: PCID,
                reason: 6
            }
        )]
    );
    // A second block of the queue, with the stop play reserved: the session does not change.
    let s = h.service.game_time_scheduler.as_mut().unwrap();
    s.queues[5].release();
    s.queues[5].queue.push(key);
    let ((), rec) = h.with_cx(|d, cx| d.game_time_queue_block(cx, 5));
    assert_eq!(rec, vec![]);
    assert_eq!(sess(&mut h, key).reserved_stop_play, Some(reserved));
    assert_eq!(take_sent(), vec![]);
}

#[test]
fn game_time_queue_block_kicks_on_other_error() {
    let mut a = remote();
    let key = seed(&mut a, CliState::S2_0, at_gate());
    let mut b = remote();
    assert_eq!(seed(&mut b, CliState::S2_0, at_gate()), key);
    with_scheduler(&mut a, 0, &[key]);
    let ((), got) = a.with_cx(|d, cx| d.game_time_queue_block(cx, 0));
    let ((), want) = b.with_cx(|d, cx| d.kick(cx, key, 12, None));
    assert_eq!(got, want);
    assert_eq!(a.service.job_mgr.len(), b.service.job_mgr.len());
    assert!(scheduler(&a).queues[0].block);
}

#[test]
fn game_time_queue_block_twice_and_release() {
    let mut q = crate::game_time_schedule::GameTimeQueue::new();
    assert_eq!(q.index, -1);
    q.queue.push(7);
    assert_eq!(q.block(), vec![7]);
    q.queue.push(8);
    // Already blocked: the C++ logs a crash and leaves the queue.
    assert_eq!(q.block(), Vec::<u64>::new());
    assert_eq!(q.queue, vec![8]);
    q.release();
    assert!(!q.block);
    // Not blocked: the C++ logs a crash.
    q.release();
    assert!(!q.block);
}

#[test]
fn game_time_scheduler_handle_event_moves_to_next_hour() {
    let mut h = remote();
    with_scheduler(&mut h, 0, &[]);
    let wall = UnixTime::after(h.start_wall, h.now).0;
    {
        let s = h.service.game_time_scheduler.as_mut().unwrap();
        s.run = true;
        s.current_queue = 167;
        s.current_queue_time = wall - 600;
        s.queues[167].block = true;
    }
    let rec = h.feed(Event::Timer {
        token: crate::game_time_schedule::GAME_TIME_SCHEDULER_TIMER,
    });
    // The next hour starts at wall + 3000 s. The timer is at the end of that hour.
    assert_eq!(
        rec,
        vec![Recorded::SetTimer {
            token: crate::game_time_schedule::GAME_TIME_SCHEDULER_TIMER,
            at: h.now + 6_600_000,
        }]
    );
    let s = scheduler(&h);
    assert!(!s.queues[167].block);
    assert!(s.queues[0].block);
    assert_eq!(s.current_queue, 0);
    assert_eq!(s.current_queue_time, wall + 3000);
}

#[test]
fn game_time_scheduler_handle_event_not_run() {
    let mut h = remote();
    assert_eq!(
        h.feed(Event::Timer {
            token: crate::game_time_schedule::GAME_TIME_SCHEDULER_TIMER,
        }),
        vec![]
    );
    with_scheduler(&mut h, 0, &[]);
    assert_eq!(
        h.feed(Event::Timer {
            token: crate::game_time_schedule::GAME_TIME_SCHEDULER_TIMER,
        }),
        vec![]
    );
    assert_eq!(scheduler(&h).current_queue, 0);
    assert!(!scheduler(&h).queues[0].block);
}

#[test]
fn logout_releases_scheduled_end_time() {
    let mut h = remote();
    let key = seed(&mut h, CliState::S2_0, at_gate());
    with_scheduler(&mut h, 5, &[7, key]);
    let node = crate::game_time_schedule::GameTimeScheduleNode {
        clikey: key,
        queue_index: 5,
    };
    sess(&mut h, key).scheduled_end_time = Some(node);
    let ((), _) = with_session(&mut h, key, |s, env| s.logout(env));
    assert_eq!(sess(&mut h, key).scheduled_end_time, None);
    assert_eq!(scheduler(&h).queues[5].queue, vec![7]);
    // No scheduler: the session drops the node.
    h.service.game_time_scheduler = None;
    sess(&mut h, key).scheduled_end_time = Some(node);
    let ((), _) = with_session(&mut h, key, |s, env| s.logout(env));
    assert_eq!(sess(&mut h, key).scheduled_end_time, None);
}
