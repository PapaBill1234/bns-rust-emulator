//! Tests of the NP token login jobs and the NP grade steps of `StartCliSessionWlobbyTokenJob`.

use contract::Event;
use contract::testing::{Recorded, session};
use shared::np_channel2::{ECommand, EMessageType};

use crate::Config;
use crate::init_cli_session_wnp_token_job::InitCliSessionWnpTokenJob;
use crate::lobby_job::{CliSessionJob, CliSessionJobKind, JobCx, TaskParam};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{self as np, NpLink, NpMessage, NpRequestBody};
use crate::start_cli_session_wlobby_token_job::StartCliSessionWlobbyTokenJob as Wlobby;
use crate::start_cli_session_wnp_token_job::StartCliSessionWnpTokenJob as Wnp;
use crate::tests::{
    H, Rec, anonymous, config, daemon, feed_packet, gate, lgate, logout_job, seed, send, start_fail,
    start_session_ok, state_of,
};
use crate::tests_np::{NP_LINK, np_config, receive, response, sent};
use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAccountExpInfo, LobbyLobbyGateFailReason, LobbyLobbyGateStartSessionWithLobbyTokenReq,
    LobbyLobbyGateStartSessionWithNPTokenFail,
};

fn user() -> Id128 {
    Id128::from_halves(0x5553_4552, 0x0001)
}

fn account() -> Id128 {
    Id128::from_halves(0x4143_4354, 0x0002)
}

fn slot() -> Id128 {
    Id128::from_halves(0x534C_4F54, 0x0003)
}

/// A daemon with one gate. `np`: 0 = no NP config, 1 = NP config with no connection, 2 = a connected NP channel.
fn np_daemon(cfg: Config, np: u8) -> H {
    let cfg = if np == 0 {
        cfg
    } else {
        Config {
            np: np_config(false).np,
            ..cfg
        }
    };
    let mut h = daemon(&cfg);
    if np == 2 {
        let rec = h.feed(Event::Connected {
            session: session(50),
            link: NP_LINK,
            first: true,
        });
        assert!(rec.iter().all(|r| !matches!(r, Recorded::Close { .. })));
    }
    let _ = sent();
    h
}

fn np_fail(clikey: u64, reason: LobbyLobbyGateFailReason) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateStartSessionWithNPTokenFail {
            cli_key: clikey,
            reason,
        },
    )
}

fn wnp() -> Wnp {
    let mut j = Wnp::new(lgate());
    j.user_id = user();
    j.game_account_id = account();
    j.portal_account_id = user();
    j.nptoken = Id128::from_halves(7, 7);
    j.game_account_name = "account".to_owned();
    j.user_name = "user".to_owned();
    j.activity_status = 1;
    j.activity_slot_id = slot();
    j
}

/// Starts a job in the given state with one task. Returns the actions.
fn start_at(
    h: &mut H,
    clikey: u64,
    kind: CliSessionJobKind,
    state: i32,
    task: i32,
    param: TaskParam<'_>,
) -> Vec<Rec> {
    let mut job = CliSessionJob::new(clikey, kind);
    if state != 0 {
        assert!(job.base.transit(state));
    }
    h.with_cx(|d, cx| {
        let mut jc = JobCx {
            acciv: crate::account_inventory_channel::AccountInventoryLink::None,
            cx,
            config: &d.config,
            table: &mut d.clisessions,
            gates: &d.lgatechmgr,
            world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
            np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
        };
        d.job_mgr.start(job, &mut jc, task, param)
    })
    .1
}

fn wnp_at(h: &mut H, clikey: u64, job: Wnp, state: i32, task: i32, param: TaskParam<'_>) -> Vec<Rec> {
    start_at(
        h,
        clikey,
        CliSessionJobKind::StartCliSessionWnpToken(Box::new(job)),
        state,
        task,
        param,
    )
}

fn job_state(h: &H) -> Option<i32> {
    // Only one job waits in these tests. Its id is the first id of shard 0.
    h.service
        .job_mgr
        .find(crate::lobby_job::shard_key(h.shard.id, 1))
        .map(|j| j.base.state)
}

/// One request step: state, command, and a check of the body.
type RequestStep = (i32, ECommand, fn(&NpRequestBody) -> bool);

/// The request steps of the NP token job: state, command, and a check of the body.
fn request_steps() -> Vec<RequestStep> {
    vec![
        (Wnp::CONSUME_TOKEN, np::SRV_AUTH_CONSUME_GAME_TOKEN, |b| {
            matches!(b, NpRequestBody::ConsumeGameToken { user_id, game_token, .. }
                if *user_id == user() && *game_token == Id128::from_halves(7, 7))
        }),
        (
            Wnp::CHECK_ACTIVITY_LIST_USER_LAST_PRESENCES,
            np::SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES,
            |b| matches!(b, NpRequestBody::GameAccountListUserLastPresences { user_id } if *user_id == user()),
        ),
        (Wnp::CHECK_ACTIVITY_LIST_SLOTS, np::COMMON_SLOT_LIST_SLOTS, |b| {
            matches!(b, NpRequestBody::SlotListSlots { user_id, slot_type }
                if *user_id == user() && slot_type == "activity")
        }),
        (Wnp::CHECK_ACTIVITY_CREATE_SLOTS, np::SRV_SLOT_CREATE_SLOTS, |b| {
            matches!(b, NpRequestBody::SlotCreateSlots { user_id, slot_data, transaction_key, .. }
                if *user_id == user()
                    && slot_data == "0x0000000000000001"
                    && *transaction_key == format!("/bns/bns/lobby/{}", user()))
        }),
        (Wnp::CHECK_ACTIVITY_SET_SLOT_DATA, np::SRV_SLOT_SET_DATA, |b| {
            matches!(b, NpRequestBody::SlotSetData { user_id, slot_id, slot_data, .. }
                if *user_id == user() && *slot_id == slot() && slot_data == "0x0000000000000001")
        }),
        (Wnp::PRESENCE_LOGIN, np::SRV_PRES_LOGIN, |b| {
            matches!(b, NpRequestBody::PresenceLogIn { login_name, user_name, game_account_id, .. }
                if login_name == "account" && user_name == "user" && *game_account_id == account())
        }),
        (
            Wnp::GET_USER_PROFILE,
            np::SRV_PROFILE_GET_USER_PROFILE,
            |b| matches!(b, NpRequestBody::ProfileGetUserProfile { user_id } if *user_id == account()),
        ),
    ]
}

// ---- InitCliSessionWnpTokenJob ----

#[test]
fn init_cli_session_wnp_token_job_get_definition() {
    assert_eq!(
        (
            InitCliSessionWnpTokenJob::DEF.r#type,
            InitCliSessionWnpTokenJob::DEF.fin
        ),
        (1, InitCliSessionWnpTokenJob::FIN)
    );
    assert_eq!(InitCliSessionWnpTokenJob::DEF.desc, "InitCliSessionWnpTokenJob");
}

#[test]
fn init_cli_session_wnp_token_job_work_init_not_lifted_ends_job() {
    // The init task and an other task: both end the job with no packet.
    for task in [InitCliSessionWnpTokenJob::TASK_INIT, 0] {
        let mut h = np_daemon(config(), 0);
        let clikey = seed(&mut h, CliState::S1_1, anonymous());
        let kind = CliSessionJobKind::InitCliSessionWnpToken(InitCliSessionWnpTokenJob::new(lgate()));
        assert_eq!(start_at(&mut h, clikey, kind, 0, task, TaskParam::None), vec![]);
        assert_eq!(h.service.waiting_jobs(), 0);
        assert_eq!(state_of(&h, clikey), Some(CliState::S1_1));
    }
}

// ---- StartCliSessionWnpTokenJob ----

#[test]
fn start_cli_session_wnp_token_job_get_definition_and_constructor() {
    assert_eq!(
        (Wnp::DEF.r#type, Wnp::DEF.fin, Wnp::DEF.desc),
        (2, 16, "StartCliSessionWnpTokenJob")
    );
    let j = Wnp::new(lgate());
    assert_eq!(j.lgate, lgate());
    assert_eq!((j.clikey, j.activity_status), (0, 0));
    assert_eq!(
        [
            j.nptoken,
            j.portal_account_id,
            j.game_account_id,
            j.user_id,
            j.activity_slot_id
        ],
        [Id128::ZERO; 5]
    );
    assert!(j.game_account_name.is_empty() && j.user_name.is_empty());
    assert_eq!(
        (
            j.last_get_user_promotion_status_target_type,
            j.last_get_user_promotion_status_promotion_id,
            j.time_based_promotion_ids
        ),
        (0, 0, [0, 0])
    );
}

#[test]
fn start_cli_session_wnp_token_job_work_init_and_login_account_not_lifted() {
    for (state, task) in [(Wnp::INIT, Wnp::TASK_INIT), (Wnp::LOGIN_ACCOUNT, 0)] {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(&mut h, clikey, wnp(), state, task, TaskParam::None),
            vec![]
        );
        assert_eq!(h.service.waiting_jobs(), 0);
        assert_eq!(state_of(&h, clikey), Some(CliState::S1_2));
    }
}

#[test]
fn start_cli_session_wnp_token_job_work_stub_steps_end_job() {
    let msg = response(np::COMMON_SLOT_LIST_SLOTS);
    for (state, task) in [
        (Wnp::CONSUME_TOKEN, Wnp::TASK_CONSUME_TOKEN_RESPONSE),
        (Wnp::GET_USER_PROFILE, Wnp::TASK_GET_USER_PROFILE_EXPIRE),
        (Wnp::GET_GAME_TIME, 0),
        (Wnp::GET_GRADE_LEVEL, Wnp::TASK_GET_GRADE_LEVEL_RESPONSE),
        (Wnp::LIST_ALL_GRADES, Wnp::TASK_LIST_ALL_GRADES_EXPIRE),
        (Wnp::GET_CONTENT_BAN, 0),
        (Wnp::GET_RMS_INQUIRY, Wnp::TASK_GET_RMS_INQUIRY_RESPONSE),
        (
            Wnp::GET_GET_USER_PROMOTION_STATUS,
            Wnp::TASK_GET_USER_PROMOTION_STATUS_EXPIRE,
        ),
    ] {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(&mut h, clikey, wnp(), state, task, TaskParam::Np(&msg)),
            vec![]
        );
        assert_eq!(h.service.waiting_jobs(), 0);
        assert!(sent().is_empty());
    }
}

#[test]
fn start_cli_session_wnp_token_job_work_unknown_task_ends_job() {
    let mut h = np_daemon(config(), 2);
    let clikey = seed(&mut h, CliState::S1_2, anonymous());
    assert_eq!(
        wnp_at(
            &mut h,
            clikey,
            wnp(),
            Wnp::CHECK_ACTIVITY_LIST_SLOTS,
            999,
            TaskParam::None
        ),
        vec![]
    );
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_cli_session_wnp_token_job_requests_no_np_channel() {
    for (state, _, _) in request_steps() {
        let mut h = np_daemon(config(), 0);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(&mut h, clikey, wnp(), state, 0, TaskParam::None),
            vec![
                np_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ],
            "state {state}"
        );
        assert_eq!(state_of(&h, clikey), None);
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn start_cli_session_wnp_token_job_requests_unsent() {
    // The NP channel exists but has no connection, so `SendMsg` fails.
    for (state, _, _) in request_steps() {
        let mut h = np_daemon(config(), 1);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(&mut h, clikey, wnp(), state, 0, TaskParam::None),
            vec![
                np_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ],
            "state {state}"
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn start_cli_session_wnp_token_job_requests_sent() {
    for (state, cmd, check) in request_steps() {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        let rec = wnp_at(&mut h, clikey, wnp(), state, 0, TaskParam::None);
        assert!(
            matches!(rec.as_slice(), [Recorded::Send { session: s, cmd: 10, .. }] if *s == session(50)),
            "state {state}: {rec:?}"
        );
        let s = sent();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].0, s[0].2), (cmd, EMessageType::Request), "state {state}");
        assert_ne!(s[0].1, 0);
        assert!(s[0].3.as_ref().is_some_and(check), "state {state}: {:?}", s[0].3);
        assert_eq!(h.service.waiting_jobs(), 1);
        assert_eq!(job_state(&h), Some(state));
        assert_eq!(state_of(&h, clikey), Some(CliState::S1_2));
    }
}

#[test]
fn start_cli_session_wnp_token_job_activity_status_normal() {
    for state in [
        Wnp::CHECK_ACTIVITY_CREATE_SLOTS,
        Wnp::CHECK_ACTIVITY_SET_SLOT_DATA,
    ] {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        let mut job = wnp();
        job.activity_status = 0;
        assert_eq!(
            wnp_at(&mut h, clikey, job, state, 0, TaskParam::None),
            vec![
                np_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ]
        );
        assert!(sent().is_empty());
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn start_cli_session_wnp_token_job_expire() {
    for (state, task) in [
        (Wnp::CONSUME_TOKEN, Wnp::TASK_CONSUME_TOKEN_EXPIRE),
        (
            Wnp::CHECK_ACTIVITY_LIST_USER_LAST_PRESENCES,
            Wnp::TASK_LIST_USER_LAST_PRESENCES_EXPIRE,
        ),
        (Wnp::CHECK_ACTIVITY_LIST_SLOTS, Wnp::TASK_LIST_SLOTS_EXPIRE),
        (Wnp::CHECK_ACTIVITY_CREATE_SLOTS, Wnp::TASK_CREATE_SLOTS_EXPIRE),
        (Wnp::CHECK_ACTIVITY_SET_SLOT_DATA, Wnp::TASK_SET_SLOT_DATA_EXPIRE),
        (Wnp::PRESENCE_LOGIN, Wnp::TASK_PRESENCE_LOGIN_EXPIRE),
    ] {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(&mut h, clikey, wnp(), state, task, TaskParam::None),
            vec![
                np_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ],
            "state {state}"
        );
        assert_eq!(state_of(&h, clikey), None);
        assert_eq!(h.service.waiting_jobs(), 0);
        assert!(sent().is_empty());
    }
}

#[test]
fn start_cli_session_wnp_token_job_set_slot_data_response_ok_goes_to_presence_login() {
    let mut h = np_daemon(config(), 2);
    let clikey = seed(&mut h, CliState::S1_2, anonymous());
    let _ = wnp_at(
        &mut h,
        clikey,
        wnp(),
        Wnp::CHECK_ACTIVITY_SET_SLOT_DATA,
        0,
        TaskParam::None,
    );
    let txn = sent()[0].1;
    let rec = receive(
        &mut h,
        NpMessage {
            txn_id: txn,
            ..response(np::SRV_SLOT_SET_DATA)
        },
    );
    // The job goes on to the next step in the same call: the presence login request.
    assert!(
        matches!(rec.as_slice(), [Recorded::Send { cmd: 10, .. }]),
        "{rec:?}"
    );
    let s = sent();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].0, np::SRV_PRES_LOGIN);
    assert_eq!(job_state(&h), Some(Wnp::PRESENCE_LOGIN));
    assert_eq!(state_of(&h, clikey), Some(CliState::S1_2));
}

#[test]
fn start_cli_session_wnp_token_job_set_slot_data_response_400_success_is_ok() {
    let mut h = np_daemon(config(), 2);
    let clikey = seed(&mut h, CliState::S1_2, anonymous());
    let msg = NpMessage {
        status_code: 400,
        reason: Some("SUCCESS".to_owned()),
        ..response(np::SRV_SLOT_SET_DATA)
    };
    let rec = wnp_at(
        &mut h,
        clikey,
        wnp(),
        Wnp::CHECK_ACTIVITY_SET_SLOT_DATA,
        Wnp::TASK_SET_SLOT_DATA_RESPONSE,
        TaskParam::Np(&msg),
    );
    assert!(
        matches!(rec.as_slice(), [Recorded::Send { cmd: 10, .. }]),
        "{rec:?}"
    );
    assert_eq!(job_state(&h), Some(Wnp::PRESENCE_LOGIN));
}

#[test]
fn start_cli_session_wnp_token_job_set_slot_data_response_not_init_verify() {
    let mut h = np_daemon(config(), 2);
    let clikey = seed(&mut h, CliState::S1_3, anonymous());
    let msg = response(np::SRV_SLOT_SET_DATA);
    assert_eq!(
        wnp_at(
            &mut h,
            clikey,
            wnp(),
            Wnp::CHECK_ACTIVITY_SET_SLOT_DATA,
            Wnp::TASK_SET_SLOT_DATA_RESPONSE,
            TaskParam::Np(&msg),
        ),
        vec![np_fail(
            clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        )]
    );
    // No finalize: the session stays.
    assert_eq!(state_of(&h, clikey), Some(CliState::S1_3));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_cli_session_wnp_token_job_set_slot_data_response_fail() {
    let fail = NpMessage {
        status_code: 500,
        ..response(np::SRV_SLOT_SET_DATA)
    };
    for param in [TaskParam::Np(&fail), TaskParam::None] {
        let mut h = np_daemon(config(), 2);
        let clikey = seed(&mut h, CliState::S1_2, anonymous());
        assert_eq!(
            wnp_at(
                &mut h,
                clikey,
                wnp(),
                Wnp::CHECK_ACTIVITY_SET_SLOT_DATA,
                Wnp::TASK_SET_SLOT_DATA_RESPONSE,
                param,
            ),
            vec![
                np_fail(
                    clikey,
                    LobbyLobbyGateFailReason::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED
                ),
                logout_job(&h)
            ]
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

// ---- StartCliSessionWlobbyTokenJob: the NP grade steps ----

fn grade_config(group: i32, key: i32, reload: bool) -> Config {
    Config {
        use_grade: true,
        use_grade_level: true,
        enable_reload_grade_while_return_to_lobby: reload,
        grade_level_group_id: group,
        game_grade_key_for_get_level: key,
        ..config()
    }
}

fn start_req(h: &mut H, clikey: u64) -> Vec<Rec> {
    feed_packet(
        h,
        gate(),
        &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey },
    )
}

fn ok_packet(clikey: u64) -> Rec {
    start_session_ok(
        gate(),
        clikey,
        3,
        LobbyLobbyGateAccountExpInfo {
            exp: 1234,
            exp_quota_per_day: 50,
            last_update_time: 99,
        },
    )
}

#[test]
fn start_cli_session_wlobby_token_job_get_grade_level_req_sent_with_group_or_key() {
    for (group, key) in [(7, 5), (0, 5)] {
        let mut h = np_daemon(grade_config(group, key, false), 2);
        let clikey = seed(&mut h, CliState::S5_2, anonymous());
        let rec = start_req(&mut h, clikey);
        assert!(
            matches!(rec.as_slice(), [Recorded::Send { cmd: 10, .. }]),
            "{rec:?}"
        );
        let s = sent();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].0, np::COMMON_GRADE_GET_LEVEL);
        let want = if group > 0 { (7, 0) } else { (0, 5) };
        assert_eq!(
            s[0].3,
            Some(NpRequestBody::GradeGetLevel {
                user_id: Id128::ZERO,
                level_group_id: want.0,
                grade_id: 0,
                game_grade_key: want.1,
            })
        );
        assert_eq!(h.service.waiting_jobs(), 1);
    }
}

#[test]
fn start_cli_session_wlobby_token_job_get_grade_level_req_unsent() {
    // No group and no key: nothing to send. And a channel with no connection: the send fails.
    for (group, np) in [(0, 2), (7, 1)] {
        let mut h = np_daemon(grade_config(group, 0, false), np);
        let clikey = seed(&mut h, CliState::S5_2, anonymous());
        assert_eq!(
            start_req(&mut h, clikey),
            vec![
                start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ]
        );
        assert!(sent().is_empty());
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn start_cli_session_wlobby_token_job_get_grade_level_response_ok_goes_to_start() {
    let mut h = np_daemon(grade_config(7, 0, false), 2);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let _ = start_req(&mut h, clikey);
    let txn = sent()[0].1;
    let rec = receive(
        &mut h,
        NpMessage {
            txn_id: txn,
            ..response(np::COMMON_GRADE_GET_LEVEL)
        },
    );
    assert_eq!(rec, vec![ok_packet(clikey)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_cli_session_wlobby_token_job_grade_level_then_list_all_grades_then_start() {
    let mut h = np_daemon(grade_config(7, 0, true), 2);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let _ = start_req(&mut h, clikey);
    let txn = sent()[0].1;
    let rec = receive(
        &mut h,
        NpMessage {
            txn_id: txn,
            ..response(np::COMMON_GRADE_GET_LEVEL)
        },
    );
    assert!(
        matches!(rec.as_slice(), [Recorded::Send { cmd: 10, .. }]),
        "{rec:?}"
    );
    let s = sent();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].0, np::COMMON_GRADE_LIST_ALL_GRADES);
    assert_eq!(
        s[0].3,
        Some(NpRequestBody::GradeListAllGrades {
            user_id: Id128::ZERO,
            daily_reward_info: 0,
            app_group_code: "bns".to_owned(),
        })
    );
    let rec = receive(
        &mut h,
        NpMessage {
            txn_id: s[0].1,
            ..response(np::COMMON_GRADE_LIST_ALL_GRADES)
        },
    );
    assert_eq!(rec, vec![ok_packet(clikey)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn start_cli_session_wlobby_token_job_list_all_grades_req_unsent() {
    let cfg = Config {
        use_grade: true,
        enable_reload_grade_while_return_to_lobby: true,
        ..config()
    };
    let mut h = np_daemon(cfg, 1);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    assert_eq!(
        start_req(&mut h, clikey),
        vec![
            start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            logout_job(&h)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn start_cli_session_wlobby_token_job_grade_responses_fail() {
    let fail_level = NpMessage {
        status_code: 500,
        ..response(np::COMMON_GRADE_GET_LEVEL)
    };
    let fail_list = NpMessage {
        status_code: 500,
        ..response(np::COMMON_GRADE_LIST_ALL_GRADES)
    };
    for (state, task, param) in [
        (
            Wlobby::GET_GRADE_LEVEL,
            Wlobby::TASK_GET_GRADE_LEVEL_RESPONSE,
            TaskParam::Np(&fail_level),
        ),
        (
            Wlobby::GET_GRADE_LEVEL,
            Wlobby::TASK_GET_GRADE_LEVEL_RESPONSE,
            TaskParam::None,
        ),
        (
            Wlobby::LIST_ALL_GRADES,
            Wlobby::TASK_LIST_ALL_GRADES_RESPONSE,
            TaskParam::Np(&fail_list),
        ),
        (
            Wlobby::LIST_ALL_GRADES,
            Wlobby::TASK_LIST_ALL_GRADES_RESPONSE,
            TaskParam::None,
        ),
    ] {
        let mut h = np_daemon(grade_config(7, 0, true), 2);
        let clikey = seed(&mut h, CliState::S5_2, anonymous());
        let kind = CliSessionJobKind::StartCliSessionWlobbyToken(Wlobby::initialize(lgate()));
        assert_eq!(
            start_at(&mut h, clikey, kind, state, task, param),
            vec![
                start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ],
            "state {state}"
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn start_cli_session_wlobby_token_job_list_all_grades_req_uses_task_75() {
    // ❓ The transaction of "list all grades" holds task 75, not the expiry task 77 of `work`.
    let mut h = np_daemon(grade_config(0, 0, true), 2);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let kind = CliSessionJobKind::StartCliSessionWlobbyToken(Wlobby::initialize(lgate()));
    let _ = start_at(&mut h, clikey, kind, Wlobby::LIST_ALL_GRADES, 0, TaskParam::None);
    let s = sent();
    assert_eq!(s.len(), 1);
    let t = h
        .service
        .npservchmgr
        .game_serv_channel
        .as_ref()
        .and_then(|ch| ch.base.tran_registry().find(s[0].1))
        .and_then(|item| item.context);
    assert_eq!(t.map(|t| t.task), Some(Wlobby::TASK_LIST_ALL_GRADES_SET));
}
