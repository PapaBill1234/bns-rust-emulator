//! Tests of the NP part: the channel start, the handlers, the transactions and the send functions.

use std::cell::RefCell;
use std::collections::VecDeque;

use contract::testing::{Harness, Recorded, session};
use contract::{Address, Event, LinkId, ShardId, ShardInfo, TimerToken};
use shared::np_channel2::{ECommand, EMessageType, EStsMsgError, IStsMsg, StsBody, StsParse, StsRequest};

use crate::cli_session::CliSession;
use crate::game_world::GAME_WORLD_REPORTER_TIMER;
use crate::kick_job::KickJob;
use crate::lobby_daemon_np::{NP_PING_TIMER, NP_START_TIMER, NP_START_WAIT_MS, locale_hour_to_utc_time};
use crate::lobby_job::{CliSessionJobKind, shard_key};
use crate::lobby_predefine::CliState;
use crate::np_lobby_message_handler::{self as h, dispatch_np_lobby_message_handler};
use crate::np_service_channel::{
    self as np, NpConfig, NpLink, NpLobbyJobTransaction, NpMessage, NpMessageBody, NpRequestBody, NpSend,
    StsCodec, StsFactory,
};
use crate::tests::{H, Rec, at_gate, config};
use crate::{Config, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// One built request: command, transaction id, message type and body.
pub(crate) type Sent = (ECommand, u32, EMessageType, Option<NpRequestBody>);

thread_local! {
    /// The messages that the fake codec gives, one for each packet.
    static INBOX: RefCell<VecDeque<NpMessage>> = const { RefCell::new(VecDeque::new()) };
    /// The next account number for `waiting_job`.
    static NEXT_ACCOUNT: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
    /// The requests that the fake codec built: command, transaction id, message type and body.
    static SENT: RefCell<Vec<Sent>> =
        const { RefCell::new(Vec::new()) };
}

/// The test codec. `build` writes `[cmd: u32][txn: u32]` and keeps the request in `SENT`. Each received packet
/// gives the next message of `INBOX`.
struct FakeSts {
    pending: usize,
}

impl IStsMsg for FakeSts {
    type Body = NpRequestBody;
    type Message = NpMessage;

    fn initialize(&mut self, _program_id: u32, _game_code: &str) -> bool {
        true
    }

    fn build(&mut self, request: &StsRequest<'_, NpRequestBody>, buffer: &mut Vec<u8>) -> EStsMsgError {
        buffer.extend(request.command.0.to_le_bytes());
        buffer.extend(request.txn_id.to_le_bytes());
        let body = match &request.body {
            StsBody::Service(b) => Some(b.clone()),
            _ => None,
        };
        SENT.with(|s| {
            s.borrow_mut()
                .push((request.command, request.txn_id, request.message_type, body))
        });
        EStsMsgError::SUCCESS
    }

    fn write_receive_data(&mut self, _data: &[u8]) {
        self.pending += 1;
    }

    fn parse(&mut self, _cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpMessage> {
        if self.pending == 0 {
            return StsParse::None;
        }
        self.pending -= 1;
        INBOX
            .with(|i| i.borrow_mut().pop_front())
            .map_or(StsParse::None, StsParse::Message)
    }
}

fn fake_sts() -> StsCodec {
    Box::new(FakeSts { pending: 0 })
}

pub(crate) const NP_LINK: LinkId = LinkId(3);

pub(crate) fn np_config(escrow: bool) -> Config {
    Config {
        np: Some(NpConfig {
            sts: StsFactory(fake_sts),
            program_id: 302,
            game_code: "bns".to_owned(),
            local_ip: "10.0.0.1".to_owned(),
            enable_auction_escrow_service: escrow,
        }),
        ..config()
    }
}

pub(crate) fn sent() -> Vec<Sent> {
    SENT.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// A daemon on shard 0 with a connected NP channel.
fn connected(escrow: bool) -> H {
    let mut h = H::new(&np_config(escrow));
    let rec = h.feed(Event::Connected {
        session: session(50),
        link: NP_LINK,
        first: true,
    });
    assert!(rec.iter().all(|r| !matches!(r, Recorded::Close { .. })));
    let _ = sent();
    h
}

/// Gives one NP message to the daemon as one packet of the NP session.
pub(crate) fn receive(h: &mut H, msg: NpMessage) -> Vec<Rec> {
    INBOX.with(|i| i.borrow_mut().push_back(msg));
    h.packet(session(50), 6, &[0, 0, 0, 0])
}

pub(crate) fn response(command: ECommand) -> NpMessage {
    NpMessage {
        command,
        message_type: EMessageType::Response,
        txn_id: 1,
        complete: true,
        status_code: 200,
        ..NpMessage::default()
    }
}

fn tran(jobid: u64) -> Option<NpLobbyJobTransaction> {
    Some(NpLobbyJobTransaction {
        jobid,
        state: 1,
        task: 9,
    })
}

/// Runs one handler with a context.
fn call(
    h: &mut H,
    handler: h::NpHandler,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> (bool, Vec<Rec>) {
    h.with_cx(|d, cx| handler(d, cx, msg, t))
}

/// A daemon on shard 0 of 2.
pub(crate) fn two_shards(config: &Config) -> H {
    let mut h = Harness::with_shard(
        config,
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h.feed(Event::Start);
    h
}

/// A kick job that waits on a session. A task that the job does not know ends it.
pub(crate) fn waiting_job(h: &mut H) -> u64 {
    // Each session needs its own account on shard 0.
    let account = NEXT_ACCOUNT.with(|n| {
        let shard = h.shard;
        let id = (n.get()..)
            .map(|k| Id128::from_halves(k, 0x4E50))
            .find(|id| LobbyDaemon::owner_shard(shard, id) == shard.id)
            .unwrap_or(Id128::ZERO);
        n.set(id.id()[0] + 1);
        id
    });
    let clikey = h.service.generate_clikey();
    let mut s = CliSession::new(clikey);
    s.state = CliState::S2_0;
    s.acb.id = account;
    s.login = true;
    s.np_login = true;
    s.presence = at_gate();
    assert!(h.service.insert_cli_session(s));
    let waiting = h.service.waiting_jobs();
    let kind = CliSessionJobKind::Kick(KickJob::new(1, None));
    let (jobid, _) = h.with_cx(|d, cx| d.start_job(cx, clikey, kind, KickJob::TASK_INIT));
    assert_eq!(h.service.waiting_jobs(), waiting + 1);
    jobid
}

#[test]
fn locale_hour_to_utc_time_same_local_day() {
    // 2019-01-01 15:00 UTC = 2019-01-02 00:00 KST (+9 h). 6 o'clock KST on that day = 2019-01-01 21:00 UTC.
    let utc = 1_546_354_800;
    assert_eq!(locale_hour_to_utc_time(6, utc, 9 * 3600), utc + 6 * 3600);
    // The same time in UTC: the local day is 2019-01-01.
    assert_eq!(locale_hour_to_utc_time(6, utc, 0), 1_546_322_400);
    // A west zone (-5 h): 10:00 local on 2019-01-01 = 15:00 UTC.
    assert_eq!(locale_hour_to_utc_time(10, utc, -5 * 3600), utc);
    // `_mkgmtime64` moves an hour of 24 to the next day.
    assert_eq!(locale_hour_to_utc_time(24, utc, 0), 1_546_387_200);
}

#[test]
fn start_with_no_np_config_does_nothing() {
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    // Only the world reporter starts.
    assert_eq!(
        h.feed(Event::Start),
        vec![Recorded::SetTimer {
            token: GAME_WORLD_REPORTER_TIMER,
            at: h.now + 5_000
        }]
    );
}

#[test]
fn start_on_other_shard_does_nothing() {
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &np_config(false),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    assert_eq!(h.feed(Event::Start), vec![]);
}

#[test]
fn start_np_channel_connects_and_waits() {
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &np_config(false),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    assert_eq!(
        h.feed(Event::Start),
        vec![
            Recorded::Connect { link: NP_LINK },
            Recorded::SetTimer {
                token: NP_START_TIMER,
                at: h.now + NP_START_WAIT_MS
            }
        ]
    );
    let rec = h.feed(Event::Connected {
        session: session(50),
        link: NP_LINK,
        first: true,
    });
    assert!(matches!(rec[0], Recorded::Send { .. }));
    assert!(matches!(rec[1], Recorded::SetTimer { token, .. } if token == NP_PING_TIMER));
    assert_eq!(
        rec[2],
        Recorded::CancelTimer {
            token: NP_START_TIMER
        }
    );
    // `on_start_after_np` starts the world reporter.
    assert!(rec.contains(&Recorded::SetTimer {
        token: GAME_WORLD_REPORTER_TIMER,
        at: h.now + 5_000
    }));
    assert_eq!(rec.len(), 4);
    // The initial connect message is not a service message.
    assert_eq!(
        sent().iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![ECommand::INITIAL_CONNECT]
    );
    // The start timer after the connect does nothing.
    assert_eq!(
        h.feed(Event::Timer {
            token: NP_START_TIMER
        }),
        vec![]
    );
}

#[test]
fn start_np_channel_wait_initial_connect_fail_shuts_down() {
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &np_config(false),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    let _ = h.feed(Event::Start);
    h.advance(NP_START_WAIT_MS);
    assert_eq!(
        h.feed(Event::Timer {
            token: NP_START_TIMER
        }),
        vec![Recorded::Shutdown]
    );
}

#[test]
fn start_np_channel_bad_setup_shuts_down() {
    let mut cfg = np_config(false);
    if let Some(np) = cfg.np.as_mut() {
        np.program_id = 0;
    }
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &cfg,
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    assert_eq!(h.feed(Event::Start), vec![Recorded::Shutdown]);
}

#[test]
fn np_connect_with_escrow_registers_auction_service() {
    let mut h = H::new(&np_config(true));
    let _ = sent();
    let _ = h.feed(Event::Connected {
        session: session(50),
        link: NP_LINK,
        first: true,
    });
    let s = sent();
    assert_eq!(s.len(), 2);
    assert_eq!(s[1].0, np::SRV_GATE_REGISTER_SERVICE);
    assert_eq!(
        s[1].3,
        Some(NpRequestBody::RegisterService {
            protocol_name: "Srv2GameAuction".to_owned(),
            world_code: None,
            group_owner: None,
        })
    );
}

#[test]
fn np_reconnect_sends_initial_connect() {
    let mut h = connected(false);
    // A new session after a reconnect: no new ping timer.
    let rec = h.feed(Event::Connected {
        session: session(51),
        link: NP_LINK,
        first: false,
    });
    assert!(matches!(rec[..], [Recorded::Send { session: s, .. }] if s == session(51)));
    assert_eq!(
        sent().iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![ECommand::INITIAL_CONNECT]
    );
}

#[test]
fn np_ping_timer_sends_ping() {
    let mut h = connected(false);
    let rec = h.feed(Event::Timer { token: NP_PING_TIMER });
    assert!(matches!(rec[0], Recorded::Send { .. }));
    assert_eq!(sent()[0].0, ECommand::PING);
}

#[test]
fn unknown_timer_does_nothing() {
    let mut h = connected(false);
    assert_eq!(
        h.feed(Event::Timer {
            token: TimerToken(77)
        }),
        vec![]
    );
}

#[test]
fn dispatch_knows_the_lobby_commands() {
    assert!(dispatch_np_lobby_message_handler(np::SRV_PRES_LOGIN).is_some());
    assert!(dispatch_np_lobby_message_handler(np::SRV_AUCTION_DELIVER).is_some());
    assert!(dispatch_np_lobby_message_handler(ECommand(1)).is_none());
}

#[test]
fn packet_with_unknown_command_is_dropped() {
    let mut h = connected(false);
    let msg = NpMessage {
        command: ECommand(1),
        ..response(ECommand(1))
    };
    assert_eq!(receive(&mut h, msg), vec![]);
}

#[test]
fn packet_response_goes_to_waiting_job() {
    let mut h = connected(false);
    let jobid = waiting_job(&mut h);
    let t = NpLobbyJobTransaction {
        jobid,
        state: KickJob::KICK,
        task: 0,
    };
    // A request with the transaction, then the response.
    let (ok, _) = h.with_cx(|d, cx| {
        let mut link = NpLink::new(&mut d.npservchmgr, true, ShardId(0));
        link.send_request_profile_get_user_profile(cx, Some(t), Id128::from_halves(1, 2))
    });
    assert!(ok);
    let txn = sent()[0].1;
    let msg = NpMessage {
        txn_id: txn,
        ..response(np::SRV_PROFILE_GET_USER_PROFILE)
    };
    let _ = receive(&mut h, msg);
    // The kick job does not know task 93, so the job ends.
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn template_handler_branches() {
    let mut h = connected(false);
    let resp = response(np::SRV_CHARGE_GET_INFO);
    let notify = NpMessage {
        message_type: EMessageType::Notify,
        ..resp.clone()
    };
    // Not a response.
    assert!(!call(&mut h, h::handle_srv_charge_get_info, &notify, tran(1)).0);
    // No transaction.
    assert!(!call(&mut h, h::handle_srv_charge_get_info, &resp, None).0);
    // No such job: the execute fails.
    assert!(
        !call(
            &mut h,
            h::handle_srv_charge_get_info,
            &resp,
            tran(shard_key(ShardId(0), 99))
        )
        .0
    );
    // A waiting job.
    let jobid = waiting_job(&mut h);
    assert!(call(&mut h, h::handle_srv_charge_get_info, &resp, tran(jobid)).0);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn template_handler_job_on_other_shard_posts_execute() {
    let mut h = two_shards(&config());
    let resp = response(np::SRV_PRES_LOGIN);
    let jobid = shard_key(ShardId(1), 5);
    let (ok, rec) = call(&mut h, h::handle_srv_pres_login, &resp, tran(jobid));
    assert!(ok);
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::NpExecute {
                jobid,
                task: 45,
                msg: Box::new(resp),
                what: "srv-presence login",
            }
        }]
    );
}

#[test]
fn np_execute_message_runs_job() {
    let mut h = connected(false);
    let jobid = waiting_job(&mut h);
    let msg = Msg::NpExecute {
        jobid,
        task: 45,
        msg: Box::new(response(np::SRV_PRES_LOGIN)),
        what: "srv-presence login",
    };
    let _ = h.feed(Event::Message {
        from: contract::service::Origin::Shard(ShardId(1)),
        msg,
    });
    assert_eq!(h.service.waiting_jobs(), 0);
    // No such job: only the fail log.
    let msg = Msg::NpExecute {
        jobid,
        task: 45,
        msg: Box::new(response(np::SRV_PRES_LOGIN)),
        what: "srv-presence login",
    };
    assert_eq!(
        h.feed(Event::Message {
            from: contract::service::Origin::Shard(ShardId(1)),
            msg
        }),
        vec![]
    );
}

#[test]
fn all_template_handlers_need_a_response_and_a_job() {
    let mut h = connected(false);
    let handlers: [(h::NpHandler, ECommand); 27] = [
        (
            h::handle_srv_profile_get_user_profile,
            np::SRV_PROFILE_GET_USER_PROFILE,
        ),
        (
            h::handle_srv_game_time_get_game_time,
            np::SRV_GAMETIME_GET_GAME_TIME,
        ),
        (
            h::handle_srv_auth_consume_game_token,
            np::SRV_AUTH_CONSUME_GAME_TOKEN,
        ),
        (
            h::handle_srv_auth_is_user_name_changeable_incomplete,
            np::SRV_AUTH_IS_USER_NAME_CHANGEABLE_INCOMPLETE,
        ),
        (
            h::handle_srv_auth_get_user_name_changeable_incomplete,
            np::SRV_AUTH_GET_USER_NAME_CHANGEABLE_INCOMPLETE,
        ),
        (
            h::handle_srv_auth_change_my_user_name_incomplete,
            np::SRV_AUTH_CHANGE_MY_USER_NAME_INCOMPLETE,
        ),
        (h::handle_common_slot_get_slot, np::COMMON_SLOT_GET_SLOT),
        (h::handle_common_slot_list_slots, np::COMMON_SLOT_LIST_SLOTS),
        (h::handle_srv_slot_create_slots, np::SRV_SLOT_CREATE_SLOTS),
        (h::handle_srv_slot_set_data, np::SRV_SLOT_SET_DATA),
        (h::handle_srv_pres_login, np::SRV_PRES_LOGIN),
        (h::handle_srv_charge_get_info, np::SRV_CHARGE_GET_INFO),
        (h::handle_srv_charge_start, np::SRV_CHARGE_START),
        (h::handle_srv_charge_abandon, np::SRV_CHARGE_ABANDON),
        (
            h::handle_srv_game_account_list_user_last_presences,
            np::SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES,
        ),
        (h::handle_common_grade_list_grades, np::COMMON_GRADE_LIST_GRADES),
        (
            h::handle_common_grade_list_all_grades,
            np::COMMON_GRADE_LIST_ALL_GRADES,
        ),
        (h::handle_common_grade_get_level, np::COMMON_GRADE_GET_LEVEL),
        (h::handle_srv_grade_activate_grade, np::SRV_GRADE_ACTIVATE_GRADE),
        (
            h::handle_srv_content_ban_list_user_bans,
            np::SRV_CONTENTBAN_LIST_USER_BANS,
        ),
        (h::handle_srv_rms_inquiry, np::SRV_RMS_INQUIRY),
        (
            h::handle_srv_virtual_currency_deposit,
            np::SRV_VIRTUALCURRENCY_DEPOSIT,
        ),
        (
            h::handle_srv_promotion_stamp_list_current_promotions,
            np::SRV_PROMOTIONSTAMP_LIST_CURRENT_PROMOTIONS,
        ),
        (
            h::handle_srv_promotion_stamp_get_promotion_policy,
            np::SRV_PROMOTIONSTAMP_GET_PROMOTION_POLICY,
        ),
        (
            h::handle_srv_promotion_stamp_get_user_promotion_status,
            np::SRV_PROMOTIONSTAMP_GET_USER_PROMOTION_STATUS,
        ),
        (
            h::handle_srv_promotion_stamp_attend_promotion_secured,
            np::SRV_PROMOTIONSTAMP_ATTEND_PROMOTION_SECURED,
        ),
        (h::handle_srv_auction_bid, np::SRV_AUCTION_BID),
    ];
    for (handler, cmd) in handlers {
        let resp = response(cmd);
        let request = NpMessage {
            message_type: EMessageType::Request,
            ..resp.clone()
        };
        assert!(!call(&mut h, handler, &request, None).0, "{}", cmd.0);
        assert!(!call(&mut h, handler, &resp, None).0, "{}", cmd.0);
        let jobid = waiting_job(&mut h);
        assert!(call(&mut h, handler, &resp, tran(jobid)).0, "{}", cmd.0);
        assert!(!call(&mut h, handler, &resp, tran(jobid)).0, "{}", cmd.0);
        assert!(dispatch_np_lobby_message_handler(cmd).is_some_and(|d| std::ptr::fn_addr_eq(d, handler)));
    }
}

#[test]
fn ok_handlers_take_a_response_with_no_job() {
    let mut h = connected(false);
    let handlers: [(h::NpHandler, ECommand); 5] = [
        (h::handle_srv_pres_set_app_data, np::SRV_PRES_SET_APP_DATA),
        (h::handle_srv_charge_stop, np::SRV_CHARGE_STOP),
        (h::handle_srv_friend_send_message, np::SRV_FRIEND_SEND_MESSAGE),
        (
            h::handle_common_second_password_get_status,
            np::COMMON_SECONDPWD_GET_STATUS,
        ),
        (
            h::handle_srv_second_password_is_verified,
            np::SRV_SECONDPWD_IS_VERIFIED,
        ),
    ];
    for (handler, cmd) in handlers {
        let resp = response(cmd);
        let notify = NpMessage {
            message_type: EMessageType::Notify,
            ..resp.clone()
        };
        assert!(!call(&mut h, handler, &notify, None).0, "{}", cmd.0);
        assert!(call(&mut h, handler, &resp, None).0, "{}", cmd.0);
        assert!(
            !call(&mut h, handler, &resp, tran(shard_key(ShardId(0), 99))).0,
            "{}",
            cmd.0
        );
        let jobid = waiting_job(&mut h);
        assert!(call(&mut h, handler, &resp, tran(jobid)).0, "{}", cmd.0);
        assert!(dispatch_np_lobby_message_handler(cmd).is_some_and(|d| std::ptr::fn_addr_eq(d, handler)));
    }
}

#[test]
fn pres_logout_with_no_job_gives_false() {
    let mut h = connected(false);
    let resp = response(np::SRV_PRES_LOGOUT);
    let notify = NpMessage {
        message_type: EMessageType::Notify,
        ..resp.clone()
    };
    assert!(!call(&mut h, h::handle_srv_pres_logout, &notify, None).0);
    assert!(!call(&mut h, h::handle_srv_pres_logout, &resp, None).0);
    let jobid = waiting_job(&mut h);
    assert!(call(&mut h, h::handle_srv_pres_logout, &resp, tran(jobid)).0);
}

#[test]
fn pres_get_user_info_has_no_type_check() {
    let mut h = connected(false);
    let notify = NpMessage {
        message_type: EMessageType::Notify,
        ..response(np::SRV_PRES_GET_USER_INFO)
    };
    assert!(!call(&mut h, h::handle_srv_pres_get_user_info, &notify, None).0);
    let jobid = waiting_job(&mut h);
    assert!(call(&mut h, h::handle_srv_pres_get_user_info, &notify, tran(jobid)).0);
}

#[test]
fn register_service_branches() {
    let mut h = connected(false);
    let ok = response(np::SRV_GATE_REGISTER_SERVICE);
    assert!(call(&mut h, h::handle_srv_gate_register_service, &ok, None).0);
    let success_400 = NpMessage {
        status_code: 400,
        reason: Some("SUCCESS".to_owned()),
        ..ok.clone()
    };
    assert!(call(&mut h, h::handle_srv_gate_register_service, &success_400, None).0);
    let fail = NpMessage {
        status_code: 400,
        reason: Some("ErrBadData".to_owned()),
        ..ok.clone()
    };
    assert!(!call(&mut h, h::handle_srv_gate_register_service, &fail, None).0);
    let request = NpMessage {
        message_type: EMessageType::Request,
        ..ok
    };
    assert!(!call(&mut h, h::handle_srv_gate_register_service, &request, None).0);
}

#[test]
fn common_pres_user_info_needs_notify() {
    let mut h = connected(false);
    let mut msg = NpMessage {
        message_type: EMessageType::Notify,
        body: NpMessageBody::PresenceUserInfo {
            portal_account_id: Id128::from_halves(1, 2),
            data_center: 1,
            user_name: None,
            user_status: 2,
            alias: Some("a".to_owned()),
        },
        ..response(np::COMMON_PRES_USER_INFO)
    };
    assert!(call(&mut h, h::handle_common_pres_user_info, &msg, None).0);
    msg.body = NpMessageBody::None;
    assert!(call(&mut h, h::handle_common_pres_user_info, &msg, None).0);
    msg.message_type = EMessageType::Response;
    assert!(!call(&mut h, h::handle_common_pres_user_info, &msg, None).0);
}

#[test]
fn pres_message_and_kick_always_give_false() {
    let mut h = connected(false);
    for (handler, cmd) in [
        (h::handle_srv_pres_message as h::NpHandler, np::SRV_PRES_MESSAGE),
        (h::handle_srv_pres_kick, np::SRV_PRES_KICK),
    ] {
        let ok = response(cmd);
        let fail = NpMessage {
            status_code: 500,
            ..ok.clone()
        };
        let notify = NpMessage {
            message_type: EMessageType::Notify,
            ..ok.clone()
        };
        for m in [ok, fail, notify] {
            assert!(!call(&mut h, handler, &m, None).0);
        }
    }
}

#[test]
fn not_lifted_handlers_give_false() {
    let mut h = connected(false);
    for cmd in [
        np::SRV_PRES_LOGOUT_USER,
        np::SRV_AUCTION_ESCROW,
        np::SRV_AUCTION_ROLLBACK_ESCROW,
        np::SRV_AUCTION_DELIVER,
    ] {
        let handler = dispatch_np_lobby_message_handler(cmd).unwrap_or_else(|| unreachable!());
        assert!(!call(&mut h, handler, &response(cmd), None).0);
    }
}

#[test]
fn np_close_expires_open_transactions() {
    let mut h = connected(false);
    let jobid = waiting_job(&mut h);
    let t = NpLobbyJobTransaction {
        jobid,
        state: KickJob::KICK,
        task: 0,
    };
    let (ok, _) = h.with_cx(|d, cx| {
        let mut link = NpLink::new(&mut d.npservchmgr, true, ShardId(0));
        link.send_request_charge_get_info(cx, Some(t), Id128::from_halves(1, 2), 0x0100_007F)
    });
    assert!(ok);
    let _ = h.feed(Event::Closed {
        session: session(50),
        reason: contract::service::CloseReason::Remote,
    });
    // The resume with task 0 ends the kick job.
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn expire_routes_by_job_shard() {
    let mut h = two_shards(&config());
    let t = NpLobbyJobTransaction {
        jobid: shard_key(ShardId(1), 3),
        state: 1,
        task: 2,
    };
    let ((), rec) = h.with_cx(|d, cx| d.np_lobby_job_transaction_expire(cx, t));
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::NpExpire(t)
        }]
    );
    // A local job that does not exist: only the fail log.
    let t = NpLobbyJobTransaction {
        jobid: shard_key(ShardId(0), 3),
        ..t
    };
    let ((), rec) = h.with_cx(|d, cx| d.np_lobby_job_transaction_expire(cx, t));
    assert_eq!(rec, vec![]);
}

#[test]
fn remote_link_posts_send_to_shard_0() {
    let mut h = Harness::<LobbyDaemon>::with_shard(
        &np_config(false),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let t = tran(shard_key(ShardId(1), 4));
    let (ok, rec) = h.with_cx(|d, cx| {
        let mut link = NpLink::new(&mut d.npservchmgr, true, ShardId(1));
        link.send_request_list_user_last_presences(cx, t, Id128::from_halves(1, 2))
    });
    assert!(ok);
    let expected = NpSend::request(
        np::SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES,
        NpRequestBody::GameAccountListUserLastPresences {
            user_id: Id128::from_halves(1, 2),
        },
        t,
    );
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::NpSend(Box::new(expected))
        }]
    );
}

#[test]
fn np_send_message_on_shard_0() {
    // Connected: the message goes out with a transaction id.
    let mut h = connected(false);
    let send = NpSend::request(
        np::SRV_PROFILE_GET_USER_PROFILE,
        NpRequestBody::ProfileGetUserProfile {
            user_id: Id128::from_halves(1, 2),
        },
        tran(shard_key(ShardId(1), 4)),
    );
    let rec = h.feed(Event::Message {
        from: contract::service::Origin::Shard(ShardId(1)),
        msg: Msg::NpSend(Box::new(send.clone())),
    });
    assert!(matches!(rec[..], [Recorded::Send { .. }]));
    assert_eq!(sent()[0].0, np::SRV_PROFILE_GET_USER_PROFILE);

    // Not connected: the transaction expires on the shard of the job.
    let mut h = two_shards(&np_config(false));
    let rec = h.feed(Event::Message {
        from: contract::service::Origin::Shard(ShardId(1)),
        msg: Msg::NpSend(Box::new(send)),
    });
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::NpExpire(NpLobbyJobTransaction {
                jobid: shard_key(ShardId(1), 4),
                state: 1,
                task: 9
            })
        }]
    );
}

#[test]
fn no_np_link_send_fails() {
    let mut h = H::new(&config());
    let (ok, rec) = h.with_cx(|d, cx| {
        let mut link = NpLink::new(&mut d.npservchmgr, false, ShardId(0));
        assert!(!link.is_available());
        link.send_request_presence_logout(cx, Id128::from_halves(1, 2))
    });
    assert!(!ok);
    assert_eq!(rec, vec![]);
}

#[test]
fn np_handle_message_calls_handler_with_no_transaction() {
    let mut h = connected(false);
    let msg = response(np::SRV_PRES_SET_APP_DATA);
    let rec = h.feed(Event::Message {
        from: contract::service::Origin::Shard(ShardId(1)),
        msg: Msg::NpHandle(Box::new(msg)),
    });
    assert_eq!(rec, vec![]);
}

#[test]
fn route_to_account_posts_to_owner_shard() {
    let mut h = two_shards(&config());
    let msg = response(np::SRV_CHARGE_NOTIFY_REMAIN_TIME);
    let shard = h.shard;
    let mine = (1u64..)
        .map(|n| Id128::from_halves(n, 7))
        .find(|id| LobbyDaemon::owner_shard(shard, id) == ShardId(0))
        .unwrap_or(Id128::ZERO);
    let other = (1u64..)
        .map(|n| Id128::from_halves(n, 7))
        .find(|id| LobbyDaemon::owner_shard(shard, id) == ShardId(1))
        .unwrap_or(Id128::ZERO);
    let (here, rec) = h.with_cx(|d, cx| d.np_route_to_account(cx, &mine, &msg));
    assert!(here);
    assert_eq!(rec, vec![]);
    let (here, rec) = h.with_cx(|d, cx| d.np_route_to_account(cx, &other, &msg));
    assert!(!here);
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::NpHandle(Box::new(msg))
        }]
    );
}

#[test]
fn send_functions_check_the_transaction() {
    let mut h = connected(false);
    let user = Id128::from_halves(1, 2);
    let (results, _) = h.with_cx(|d, cx| {
        let mut l = NpLink::new(&mut d.npservchmgr, true, ShardId(0));
        [
            l.send_request_consume_game_token(cx, None, user, user, 0),
            l.send_request_slot_list_slots(cx, None, user, "activity"),
            l.send_request_slot_get_slot(cx, None, user, user),
            l.send_request_slot_create_activity_slots(cx, None, user, 1, "k"),
            l.send_request_slot_set_activity_slot_data(cx, None, user, user, 1),
            l.send_request_presence_login(cx, None, "a", "b", user, 0),
            l.send_request_charge_get_info(cx, None, user, 0),
            l.send_request_charge_start(cx, None, user, 0, 1),
            l.send_request_charge_abandon(cx, None, user, "k"),
            l.send_request_list_user_last_presences(cx, None, user),
            l.send_request_profile_get_user_profile(cx, None, user),
        ]
    });
    assert_eq!(results, [false; 11]);
    assert!(sent().is_empty());
}

#[test]
fn send_functions_build_the_bodies() {
    let mut h = connected(false);
    let user = Id128::from_halves(1, 2);
    let t = tran(shard_key(ShardId(0), 1));
    let long_name = "n".repeat(70);
    let long_key = "k".repeat(70);
    let (results, _) = h.with_cx(|d, cx| {
        let mut l = NpLink::new(&mut d.npservchmgr, true, ShardId(0));
        [
            l.send_request_consume_game_token(cx, t, user, user, 0x0100_007F),
            l.send_request_slot_list_slots(cx, t, user, "activity"),
            l.send_request_slot_get_slot(cx, t, user, user),
            l.send_request_slot_create_activity_slots(cx, t, user, 0xAB, "key"),
            l.send_request_slot_set_activity_slot_data(cx, t, user, user, 0xAB),
            l.send_request_presence_login(cx, t, &long_name, "user", user, 0x0100_007F),
            l.send_request_presence_logout(cx, user),
            l.send_request_presence_kick(cx, user, user, true),
            l.send_request_friend_send_message(cx, None, user, &[user], None, None, Some("m"), &[]),
            l.send_request_charge_get_info(cx, t, user, 0x0100_007F),
            l.send_request_charge_start(cx, t, user, 0x0100_007F, -1),
            l.send_request_charge_stop(cx, None, user, 0x0100_007F, &long_key),
            l.send_request_charge_abandon(cx, t, user, &long_key),
            l.send_response_charge_request_stop_fail(cx, 77, Some("ErrBadData"), 4),
            l.send_request_list_user_last_presences(cx, t, user),
            l.send_request_grade_list_all_grades(cx, t, user, "bns"),
            l.send_request_grade_list_all_grades(cx, t, user, "bns-too-long"),
            l.send_request_profile_get_user_profile(cx, t, user),
            l.send_request_second_password_get_status(cx, t, user, 1),
            l.send_request_second_password_is_verified(cx, t, user, 1, 2),
        ]
    });
    let mut expected = [true; 20];
    expected[16] = false;
    assert_eq!(results, expected);
    let s = sent();
    assert_eq!(s.len(), 19);
    let body = |i: usize| s[i].3.clone();
    assert_eq!(
        body(0),
        Some(NpRequestBody::ConsumeGameToken {
            user_id: user,
            game_token: user,
            client_net_address: "127.0.0.1".to_owned(),
        })
    );
    assert_eq!(
        body(3),
        Some(NpRequestBody::SlotCreateSlots {
            user_id: user,
            slot_type: "activity".to_owned(),
            service_id: 0,
            slot_data: "0x00000000000000AB".to_owned(),
            count: 1,
            transaction_key: "key".to_owned(),
        })
    );
    assert!(
        matches!(&body(5), Some(NpRequestBody::PresenceLogIn { login_name, .. }) if login_name.len() == 64)
    );
    // `SendMsg(&msg, true, nullptr)`: the request has a transaction id with no context.
    assert_ne!(s[6].1, 0);
    assert!(matches!(
        body(10),
        Some(NpRequestBody::ChargeStart {
            world_code: 0xFFFF_FFFF,
            client_instance_count: 1,
            ..
        })
    ));
    assert!(
        matches!(&body(11), Some(NpRequestBody::ChargeStop { charge_key, .. }) if charge_key.len() == 64)
    );
    assert!(
        matches!(&body(12), Some(NpRequestBody::ChargeAbandon { charge_key, .. }) if charge_key.len() == 64)
    );
    assert_eq!(
        (s[13].0, s[13].1, s[13].2),
        (np::SRV_CHARGE_REQUEST_STOP, 77, EMessageType::Response)
    );
    assert_eq!(
        body(13),
        Some(NpRequestBody::ResponseChargeRequestStop {
            status_code: 400,
            reason: Some("ErrBadData".to_owned()),
            error_code: 4,
        })
    );
}

#[test]
fn transaction_set_takes_job_state() {
    let mut h = connected(false);
    let jobid = waiting_job(&mut h);
    let job = h
        .service
        .job_mgr
        .find(jobid)
        .map(|j| NpLobbyJobTransaction::set(&j.base, 7));
    assert_eq!(
        job,
        Some(NpLobbyJobTransaction {
            jobid,
            state: KickJob::KICK,
            task: 7
        })
    );
    let _ = CliSession::new(1);
}
