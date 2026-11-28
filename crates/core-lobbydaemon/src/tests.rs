//! Tests of the daemon through its events. The helpers are for the tests of this crate only.

use contract::service::{CloseReason, Origin};
use contract::testing::{Harness, Recorded, session};
use contract::wire::MAX_BODY;
use contract::{
    Action, ActionRef, Address, CloseMode, Command, Cx, Decode, Encode, Event, Frame, LinkId, ListenerId,
    Millis, Outbox, SessionId, ShardId, ShardInfo, UnixTime, Writer,
};
use proto::FragmentPacket;
use proto::lobby_lobby_gate::*;

use crate::character::CharacterState;
use crate::character::tests::character;
use crate::cli_session::{CliSession, Presence};
use crate::kick_job::{Demander, KickJob, KickResult};
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{CliSessionJobKind, TaskParam, shard_key};
use crate::lobby_lobby_gate_packet_handler::GateRequest;
use crate::lobby_lobby_gate_packet_handler::LOBBYLOBBYGATE_PACKET_VERSION;
use crate::lobby_predefine::CliState;
use crate::logout_job::LogoutJob;
use crate::start_cli_session_wlobby_token_job::StartCliSessionWlobbyTokenJob;
use crate::{Config, Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

pub(crate) type Rec = Recorded<Msg, Job>;
pub(crate) type H = Harness<LobbyDaemon>;

const GATE_WID: i16 = 11;
const GATE_KEY: u64 = 0x6A7E;
const WORLD_WID: i16 = 1101;

pub(crate) fn config() -> Config {
    Config {
        lobby_gate_listener: ListenerId(1),
        gamed_listener: ListenerId(2),
        lobby_info_gate_listener: ListenerId(3),
        use_info_gate: true,
        reserved_min_info_gate_wid_range: 30,
        reserved_max_info_gate_wid_range: 39,
        daemon_info_table: crate::bl_daemon_info::BLDaemonInfoTable::default(),
        manage_listener: ListenerId(4),
        account_inventory_link: LinkId(1),
        post_office_link: LinkId(2),
        enable_auction_escrow_service: false,
        np_game_service_link: LinkId(3),
        reserved_min_lobby_gate_wid_range: 10,
        reserved_max_lobby_gate_wid_range: 19,
        reserved_min_game_world_wid_range: 1101,
        reserved_max_game_world_wid_range: 1110,
        time_zone_bias: -540,
        use_grade: false,
        use_grade_level: false,
        enable_reload_grade_while_return_to_lobby: false,
        grade_level_group_id: 0,
        game_grade_key_for_get_level: 0,
        lobby_token_life_time: 60_000,
        np: None,
        lobby_job_transaction_life_time: 30_000,
        world_id: 0,
        timer_interval: 500,
        game_worlds: None,
        world_info_list_update_period: 5_000,
        game_mileage_effective_duration_in_days: 0,
        ..Config::default()
    }
}

pub(crate) fn body<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    assert!(p.encode(&mut Writer::new(&mut buf, MAX_BODY)).is_ok());
    buf
}

pub(crate) fn send<P: Command + Encode>(to: SessionId, p: &P) -> Rec {
    Recorded::Send {
        session: to,
        cmd: P::CMD,
        body: body(p),
    }
}

/// The sends of one fragment packet.
pub(crate) fn fragment(to: SessionId, fp: &mut FragmentPacket) -> Vec<Rec> {
    let cmd = fp.command();
    fp.frames()
        .unwrap()
        .map(|frame| Recorded::Send {
            session: to,
            cmd,
            body: frame.get(2..).unwrap().to_vec(),
        })
        .collect()
}

/// The `HelloOk` of the daemon: no world, no mileage, no schedule.
fn hello_ok(to: SessionId) -> Rec {
    let mut fp = FragmentPacket::new(LobbyLobbyGateHelloOk::CMD);
    fp.compose(&LobbyLobbyGateHelloOk {}).unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.compose(&LobbyLobbyGateHelloOkPcCafeMileage {
        enable_pc_cafe_mileage: 0,
        enable_pc_cafe_mileage_deposit: 0,
        pc_cafe_mileage_season_expire_time: 0,
    })
    .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fragment(to, &mut fp).remove(0)
}

/// The `GetServiceEntryListOk` of the daemon: an empty list.
fn service_entry_list_ok(to: SessionId, cli_key: u64) -> Rec {
    let mut fp = FragmentPacket::new(LobbyLobbyGateGetServiceEntryListOk::CMD);
    fp.compose(&LobbyLobbyGateGetServiceEntryListOk { cli_key })
        .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fragment(to, &mut fp).remove(0)
}

/// The `StartSessionWithLobbyTokenOk` of the daemon: no grade data.
pub(crate) fn start_session_ok(
    to: SessionId,
    cli_key: u64,
    quota: i32,
    exp: LobbyLobbyGateAccountExpInfo,
) -> Rec {
    let mut fp = FragmentPacket::new(LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD);
    fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOk { cli_key })
        .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
        remain_jumping_character_creation_quota: quota,
    })
    .unwrap();
    fp.compose(&exp).unwrap();
    fragment(to, &mut fp).remove(0)
}

pub(crate) fn feed_packet<P: Command + Encode>(h: &mut H, from: SessionId, p: &P) -> Vec<Rec> {
    h.packet(from, P::CMD, &body(p))
}

pub(crate) fn gate() -> SessionId {
    session(1)
}

pub(crate) fn lgate() -> LobbyGateChannel {
    LobbyGateChannel {
        session: gate(),
        wid: GATE_WID,
    }
}

fn hello(h: &mut H, from: SessionId, gate_wid: i16) -> Vec<Rec> {
    let req = LobbyLobbyGateHelloReq {
        predefined_world_id: gate_wid,
        packet_version: LOBBYLOBBYGATE_PACKET_VERSION,
        internal_port: 10_100,
    };
    feed_packet(h, from, &req)
}

/// A daemon with one gate that did its hello.
pub(crate) fn daemon(config: &Config) -> H {
    let mut h = H::new(config);
    assert_eq!(hello(&mut h, gate(), GATE_WID).len(), 2);
    h
}

fn account(shard: ShardInfo) -> Id128 {
    // Finds an account id of this shard.
    (1u64..)
        .map(|n| Id128::from_halves(n, 0xACC0))
        .find(|id| LobbyDaemon::owner_shard(shard, id) == shard.id)
        .unwrap_or(Id128::ZERO)
}

/// Adds a session that has a login, 2 characters and the given state and presence.
pub(crate) fn seed(h: &mut H, state: CliState, presence: Option<Presence>) -> u64 {
    let clikey = h.service.generate_clikey();
    let mut s = CliSession::new(clikey);
    s.state = state;
    s.acb.id = account(h.shard);
    s.acb.bot_score = 3;
    s.acb.account_exp.exp = 1234;
    s.acb.account_exp.exp_quota_per_day = 50;
    s.acb.account_exp.last_update_time = 99;
    s.jumping_character_creation_quota.creation_quota = 5;
    s.jumping_character_creation_quota.creation_count = 2;
    s.login = true;
    s.np_login = true;
    s.characters = vec![
        character(0x100, CharacterState::IN_NORMAL),
        character(0x200, CharacterState::IN_DELETED),
    ];
    s.presence = presence;
    assert!(h.service.insert_cli_session(s));
    clikey
}

pub(crate) fn in_world() -> Option<Presence> {
    Some(Presence::GameWorld {
        wid: WORLD_WID,
        pcid: 0x100,
        gamekey: 0x9A,
    })
}

pub(crate) fn at_gate() -> Option<Presence> {
    Some(Presence::LobbyGate {
        gatewid: GATE_WID,
        node: false,
    })
}

pub(crate) fn anonymous() -> Option<Presence> {
    Some(Presence::AnonymousLobbyGate {
        lgate: lgate(),
        gatekey: GATE_KEY,
    })
}

pub(crate) fn logout_job(h: &H) -> Rec {
    Recorded::Job {
        job: Job::UpdateLastLogout {
            game_account_id: account(h.shard),
            bot_score: 3,
        },
    }
}

pub(crate) fn state_of(h: &H, clikey: u64) -> Option<CliState> {
    h.service.select_cli_session(clikey).map(|s| s.state)
}

/// Runs code that needs a `Cx`, and returns the actions.
pub(crate) fn drive<R>(
    h: &mut H,
    f: impl FnOnce(&mut LobbyDaemon, &mut Cx<'_, Msg, Job>) -> R,
) -> (R, Vec<Rec>) {
    let mut out = Outbox::new();
    let mut cx = Cx {
        now: h.now,
        wall: UnixTime::after(h.start_wall, h.now),
        shard: h.shard,
        entropy: &mut h.entropy,
        out: &mut out,
    };
    let result = f(&mut h.service, &mut cx);
    let mut rec = Vec::new();
    out.drain_with(|a| match a {
        ActionRef::Send { session, frame } => {
            if let Some(f) = Frame::parse(frame) {
                rec.push(Recorded::Send {
                    session,
                    cmd: f.cmd,
                    body: f.body.to_vec(),
                });
            }
        }
        ActionRef::Other(Action::Post { to, msg }) => rec.push(Recorded::Post { to, msg }),
        ActionRef::Other(Action::Job { job }) => rec.push(Recorded::Job { job }),
        ActionRef::Other(Action::Close { session, mode }) => rec.push(Recorded::Close { session, mode }),
        ActionRef::Other(_) => {}
    });
    (result, rec)
}

// ---- LobbyGateChannelManager::OnAccept / OnClose and the links ----

#[test]
fn on_accept_lobby_gate_listener_keeps_session() {
    let mut h = H::new(&config());
    let peer = "10.0.0.5:4000".parse().unwrap_or_else(|_| unreachable!());
    assert_eq!(
        h.feed(Event::Accepted {
            session: gate(),
            listener: ListenerId(1),
            peer
        }),
        vec![]
    );
}

#[test]
fn on_accept_other_listener_closes_session() {
    let mut h = H::new(&config());
    let peer = "10.0.0.5:4000".parse().unwrap_or_else(|_| unreachable!());
    assert_eq!(
        h.feed(Event::Accepted {
            session: session(9),
            listener: ListenerId(77),
            peer
        }),
        vec![Recorded::Close {
            session: session(9),
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn on_connect_link_not_ported_closes_session() {
    let mut h = H::new(&config());
    assert_eq!(
        h.feed(Event::Connected {
            session: session(9),
            link: LinkId(3),
            first: true
        }),
        vec![Recorded::Close {
            session: session(9),
            mode: CloseMode::Graceful
        }]
    );
    assert_eq!(h.feed(Event::ConnectFailed { link: LinkId(3) }), vec![]);
}

#[test]
fn on_close_gate_removes_channel_and_tells_all_shards() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    assert_eq!(
        h.feed(Event::Closed {
            session: gate(),
            reason: CloseReason::Remote
        }),
        vec![Recorded::Post {
            to: Address::AllShards,
            msg: Msg::LobbyGateDown {
                wid: GATE_WID,
                session: gate()
            }
        }]
    );
    assert_eq!(h.service.lobby_gates().acquire(GATE_WID), None);
    // The sessions of the gate stay (`OnCloseLobbyGateChannel` is not lifted).
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn on_close_session_with_no_hello_does_nothing() {
    let mut h = daemon(&config());
    assert_eq!(
        h.feed(Event::Closed {
            session: session(5),
            reason: CloseReason::Remote
        }),
        vec![]
    );
    assert_eq!(h.service.lobby_gates().acquire(GATE_WID), Some(lgate()));
}

// ---- LobbyGateChannelManager::PacketHandler ----

#[test]
fn packet_handler_invalid_command_closes_session() {
    let mut h = daemon(&config());
    for cmd in [0, 0x6F, 0xFFFF] {
        assert_eq!(
            h.packet(gate(), cmd, &[]),
            vec![Recorded::Close {
                session: gate(),
                mode: CloseMode::Abort
            }]
        );
    }
}

#[test]
fn packet_handler_handler_not_exists_closes_session() {
    let mut h = daemon(&config());
    for cmd in [2, 3, 0x24, 0x6E] {
        assert_eq!(
            h.packet(gate(), cmd, &[]),
            vec![Recorded::Close {
                session: gate(),
                mode: CloseMode::Abort
            }]
        );
    }
}

#[test]
fn packet_handler_no_hello_closes_session() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let rec = feed_packet(
        &mut h,
        session(2),
        &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey },
    );
    assert_eq!(
        rec,
        vec![Recorded::Close {
            session: session(2),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn packet_handler_handler_not_ported_keeps_session() {
    let mut h = daemon(&config());
    for cmd in [6, 9, 18, 23, 44, 47, 106] {
        assert_eq!(h.packet(gate(), cmd, &[0; 32]), vec![]);
    }
}

#[test]
fn packet_handler_decompose_fail_keeps_session() {
    let mut h = daemon(&config());
    for cmd in [12, 15, 19, 24, 35, 38, 79] {
        assert_eq!(h.packet(gate(), cmd, &[1, 2, 3]), vec![]);
    }
}

#[test]
fn handle_lobby_lobby_gate_check_character_name_req_sends_nothing() {
    let mut h = daemon(&config());
    assert_eq!(h.packet(gate(), 41, &[0; 16]), vec![]);
}

// ---- HandleLobbyLobbyGate_HelloReq ----

#[test]
fn handle_lobby_lobby_gate_hello_req_ok() {
    let mut h = H::new(&config());
    assert_eq!(
        hello(&mut h, gate(), GATE_WID),
        vec![
            Recorded::Post {
                to: Address::AllShards,
                msg: Msg::LobbyGateUp { channel: lgate() }
            },
            hello_ok(gate()),
        ]
    );
    assert_eq!(h.service.lobby_gates().acquire(GATE_WID), Some(lgate()));
}

#[test]
fn handle_lobby_lobby_gate_hello_req_invalid_packet_version() {
    let mut h = H::new(&config());
    let req = LobbyLobbyGateHelloReq {
        predefined_world_id: GATE_WID,
        packet_version: 57,
        internal_port: 1,
    };
    let fail = LobbyLobbyGateHelloFail {
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_INVALID_PACKET_VERSION,
    };
    assert_eq!(feed_packet(&mut h, gate(), &req), vec![send(gate(), &fail)]);
    assert_eq!(h.service.lobby_gates().acquire(GATE_WID), None);
}

#[test]
fn handle_lobby_lobby_gate_hello_req_no_such_lobby_gate() {
    let mut h = H::new(&config());
    let fail = LobbyLobbyGateHelloFail {
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_NO_SUCH_LOBBY_GATE,
    };
    for wid in [0, -1, 9, 20] {
        assert_eq!(hello(&mut h, gate(), wid), vec![send(gate(), &fail)]);
    }
}

#[test]
fn handle_lobby_lobby_gate_hello_req_already_exists() {
    let mut h = daemon(&config());
    let fail = LobbyLobbyGateHelloFail {
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_ALREADY_EXISTS,
    };
    // The same wid from a second session.
    assert_eq!(hello(&mut h, session(2), GATE_WID), vec![send(session(2), &fail)]);
    // A second hello from the same session.
    assert_eq!(hello(&mut h, gate(), 12), vec![send(gate(), &fail)]);
    assert_eq!(h.service.lobby_gates().acquire(GATE_WID), Some(lgate()));
    assert_eq!(h.service.lobby_gates().acquire(12), None);
}

#[test]
fn handle_lobby_lobby_gate_hello_req_decompose_fail_closes_session() {
    let mut h = H::new(&config());
    assert_eq!(
        h.packet(gate(), 1, &[1]),
        vec![Recorded::Close {
            session: gate(),
            mode: CloseMode::Abort
        }]
    );
}

// ---- HandleLobbyLobbyGate_InitSessionWithLobbyTokenReq and InitCliSessionWlobbyTokenJob ----

fn init_req(clikey: u64, lobby_token: u64) -> LobbyLobbyGateInitSessionWithLobbyTokenReq {
    LobbyLobbyGateInitSessionWithLobbyTokenReq {
        gate_key: GATE_KEY,
        cli_key: clikey,
        lobby_token,
        ip_address: 0x0A00_0005,
    }
}

fn init_fail(reason: LobbyLobbyGateFailReason) -> Vec<Rec> {
    vec![send(
        gate(),
        &LobbyLobbyGateInitSessionWithLobbyTokenFail {
            gate_key: GATE_KEY,
            reason,
        },
    )]
}

fn token(h: &mut H, clikey: u64) -> u64 {
    let now = h.now;
    h.service.issue_leave_game_world_token(clikey, now).unwrap_or(0)
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_req_no_such_session() {
    let mut h = daemon(&config());
    assert_eq!(
        feed_packet(&mut h, gate(), &init_req(77, 1)),
        init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_req_invalid_token() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    // A second session with no login, so that the account index has no conflict.
    let other = h.service.generate_clikey();
    let mut s = CliSession::new(other);
    s.state = CliState::S5_1;
    s.acb.id = account(h.shard);
    assert!(h.service.insert_cli_session(s));
    let other_token = token(&mut h, other);
    for bad in [0, 999, other_token] {
        assert_eq!(
            feed_packet(&mut h, gate(), &init_req(clikey, bad)),
            init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER)
        );
    }
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
    assert_eq!(
        h.service.select_cli_session(clikey).and_then(|s| s.presence),
        in_world()
    );
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_req_expired_token() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    let t = token(&mut h, clikey);
    h.advance(60_000);
    assert_eq!(
        feed_packet(&mut h, gate(), &init_req(clikey, t)),
        init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER)
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_req_zero_gatekey() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    let t = token(&mut h, clikey);
    let req = LobbyLobbyGateInitSessionWithLobbyTokenReq {
        gate_key: 0,
        ..init_req(clikey, t)
    };
    let fail = LobbyLobbyGateInitSessionWithLobbyTokenFail {
        gate_key: 0,
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER,
    };
    assert_eq!(feed_packet(&mut h, gate(), &req), vec![send(gate(), &fail)]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
}

#[test]
fn init_cli_session_wlobby_token_job_init_invalid_state() {
    let mut h = daemon(&config());
    for state in [CliState::S2_0, CliState::S5_2, CliState::S4_0, CliState::S6_0] {
        let clikey = seed(&mut h, state, None);
        let t = token(&mut h, clikey);
        assert_eq!(
            feed_packet(&mut h, gate(), &init_req(clikey, t)),
            init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE)
        );
        assert_eq!(state_of(&h, clikey), Some(state));
        // The session keeps its account index, so the next seed needs a new account: remove the session.
        h.service
            .clisessions
            .index
            .delete_index_account(&account(h.shard));
        h.service.clisessions.delete(clikey);
    }
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn init_cli_session_wlobby_token_job_init_ok_respawns_session() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    let t = token(&mut h, clikey);
    assert_eq!(
        feed_packet(&mut h, gate(), &init_req(clikey, t)),
        vec![send(
            gate(),
            &LobbyLobbyGateInitSessionWithLobbyTokenOk {
                gate_key: GATE_KEY,
                cli_key: clikey
            }
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_2));
    assert_eq!(
        h.service.select_cli_session(clikey).and_then(|s| s.presence),
        anonymous()
    );
    let index = &h.service.clisessions.index;
    assert_eq!(index.select_index_gatekey(GATE_WID, GATE_KEY), Some(clikey));
    assert_eq!(index.select_index_pcid(WORLD_WID, 0x100), None);
    assert_eq!(h.service.waiting_jobs(), 0);
    // The token works one time only.
    assert_eq!(
        feed_packet(&mut h, gate(), &init_req(clikey, t)),
        init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER)
    );
}

#[test]
fn init_cli_session_wlobby_token_job_init_ok_set_presence_fail_finalizes_session() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    let t = token(&mut h, clikey);
    // Another session has the same gate key at this gate.
    assert!(
        h.service
            .clisessions
            .index
            .insert_index_gatekey(GATE_WID, GATE_KEY, 0xDEAD)
    );
    let mut expect = vec![logout_job(&h)];
    expect.extend(init_fail(LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR));
    assert_eq!(feed_packet(&mut h, gate(), &init_req(clikey, t)), expect);
    assert_eq!(state_of(&h, clikey), None);
    assert_eq!(
        h.service
            .clisessions
            .index
            .select_index_account(&account(h.shard)),
        None
    );
}

// ---- HandleLobbyLobbyGate_StartSessionWithLobbyTokenReq and StartCliSessionWlobbyTokenJob ----

pub(crate) fn start_fail(clikey: u64, reason: LobbyLobbyGateFailReason) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateStartSessionWithLobbyTokenFail {
            cli_key: clikey,
            reason,
        },
    )
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_lobby_token_req_no_such_session() {
    let mut h = daemon(&config());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: 77 }
        ),
        vec![start_fail(
            77,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION
        )]
    );
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_lobby_token_req_not_at_this_gate() {
    let mut h = daemon(&config());
    assert_eq!(hello(&mut h, session(2), 12).len(), 2);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    // Gate 12 did not do the init step.
    assert_eq!(
        feed_packet(
            &mut h,
            session(2),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey }
        ),
        vec![send(
            session(2),
            &LobbyLobbyGateStartSessionWithLobbyTokenFail {
                cli_key: clikey,
                reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            }
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_2));
}

#[test]
fn start_cli_session_wlobby_token_job_init_invalid_state() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S1_1, anonymous());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey }
        ),
        vec![start_fail(
            clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S1_1));
}

#[test]
fn start_cli_session_wlobby_token_job_start_ok() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let ok = start_session_ok(
        gate(),
        clikey,
        3,
        LobbyLobbyGateAccountExpInfo {
            exp: 1234,
            exp_quota_per_day: 50,
            last_update_time: 99,
        },
    );
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey }
        ),
        vec![ok]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
    assert_eq!(
        h.service.select_cli_session(clikey).and_then(|s| s.presence),
        Some(Presence::LobbyGate {
            gatewid: GATE_WID,
            node: true
        })
    );
    let index = &h.service.clisessions.index;
    assert_eq!(index.select_index_gatekey(GATE_WID, GATE_KEY), None);
    assert_eq!(
        index.select_all_index_gate(GATE_WID).collect::<Vec<_>>(),
        vec![clikey]
    );
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_cli_session_wlobby_token_job_get_grade_level_req_no_np_channel() {
    let mut h = daemon(&Config {
        use_grade_level: true,
        ..config()
    });
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey }
        ),
        vec![
            start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            logout_job(&h)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
    assert_eq!(
        h.service
            .clisessions
            .index
            .select_index_gatekey(GATE_WID, GATE_KEY),
        None
    );
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn start_cli_session_wlobby_token_job_list_all_grades_req_no_np_channel() {
    let cfg = Config {
        use_grade: true,
        enable_reload_grade_while_return_to_lobby: true,
        ..config()
    };
    let mut h = daemon(&cfg);
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey }
        ),
        vec![
            start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            logout_job(&h)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn start_cli_session_wlobby_token_job_use_grade_only_goes_to_start() {
    let mut h = daemon(&Config {
        use_grade: true,
        ..config()
    });
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey },
    );
    assert!(matches!(rec.as_slice(), [Recorded::Send { cmd: 0x10, .. }]));
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn start_cli_session_wlobby_token_job_start_set_presence_fail_finalizes_session() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    // A gate with a wid that the gate index does not have.
    let bad = LobbyGateChannel {
        session: gate(),
        wid: 99,
    };
    let kind = CliSessionJobKind::StartCliSessionWlobbyToken(StartCliSessionWlobbyTokenJob::initialize(bad));
    let (_, rec) = drive(&mut h, |d, cx| {
        d.start_job(cx, clikey, kind, StartCliSessionWlobbyTokenJob::TASK_INIT)
    });
    assert_eq!(
        rec,
        vec![
            logout_job(&h),
            start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn start_cli_session_wlobby_token_job_get_grade_level_expire_finalizes_session() {
    // The test puts the job in the wait state by hand.
    for (state, task) in [
        (
            StartCliSessionWlobbyTokenJob::GET_GRADE_LEVEL,
            StartCliSessionWlobbyTokenJob::TASK_GET_GRADE_LEVEL_EXPIRE,
        ),
        (
            StartCliSessionWlobbyTokenJob::LIST_ALL_GRADES,
            StartCliSessionWlobbyTokenJob::TASK_LIST_ALL_GRADES_EXPIRE,
        ),
    ] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S5_2, anonymous());
        let mut job = crate::lobby_job::CliSessionJob::new(
            clikey,
            CliSessionJobKind::StartCliSessionWlobbyToken(StartCliSessionWlobbyTokenJob::initialize(lgate())),
        );
        job.base.id = 1;
        assert!(job.base.transit(state));
        let (result, rec) = drive(&mut h, |d, cx| {
            let crate::cli_session_table::CliSessionTable { sessions, index } = &mut d.clisessions;
            let mut env = crate::Env {
                cx,
                config: &d.config,
                index,
                gates: &d.lgatechmgr,
                world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
                np: crate::np_service_channel::NpLink::None,
                acciv: crate::account_inventory_channel::AccountInventoryLink::None,
            };
            let owner = sessions.get_mut(&clikey).unwrap_or_else(|| unreachable!());
            let result = job.execute(owner, &mut env, task, TaskParam::None);
            (result, owner.deleted, owner.state)
        });
        assert_eq!(result, (crate::lobby_job::Result::JobFin, true, CliState::S6_0));
        assert_eq!(
            rec,
            vec![
                start_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR),
                logout_job(&h)
            ]
        );
    }
}

// ---- HandleLobbyLobbyGate_LostConnectionNotify and LogoutJob ----

#[test]
fn handle_lobby_lobby_gate_lost_connection_notify_no_such_session() {
    let mut h = daemon(&config());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateLostConnectionNotify { cli_key: 77 }
        ),
        vec![]
    );
}

#[test]
fn handle_lobby_lobby_gate_lost_connection_notify_not_at_this_gate() {
    let mut h = daemon(&config());
    assert_eq!(hello(&mut h, session(2), 12).len(), 2);
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    assert_eq!(
        feed_packet(
            &mut h,
            session(2),
            &LobbyLobbyGateLostConnectionNotify { cli_key: clikey }
        ),
        vec![]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));
}

#[test]
fn handle_lobby_lobby_gate_lost_connection_notify_logs_out_session() {
    for (state, presence) in [
        (CliState::S2_0, at_gate()),
        (CliState::S5_2, anonymous()),
        (CliState::S3_2, at_gate()),
    ] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, presence);
        // `close` is false: the gate gets no packet.
        assert_eq!(
            feed_packet(
                &mut h,
                gate(),
                &LobbyLobbyGateLostConnectionNotify { cli_key: clikey }
            ),
            vec![logout_job(&h)]
        );
        assert_eq!(state_of(&h, clikey), None);
        let index = &h.service.clisessions.index;
        assert_eq!(index.select_all_index_gate(GATE_WID).count(), 0);
        assert_eq!(index.select_index_gatekey(GATE_WID, GATE_KEY), None);
        assert_eq!(index.select_index_account(&account(h.shard)), None);
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

fn run_logout(h: &mut H, clikey: u64, close: bool) -> Vec<Rec> {
    let kind = CliSessionJobKind::Logout(LogoutJob::new(Some(lgate()), close));
    drive(h, |d, cx| d.start_job(cx, clikey, kind, LogoutJob::TASK_INIT)).1
}

#[test]
fn logout_job_logout_anonymous_states_close_presence() {
    for state in [CliState::S1_1, CliState::S5_2] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, anonymous());
        assert_eq!(
            run_logout(&mut h, clikey, true),
            vec![
                send(
                    gate(),
                    &LobbyLobbyGateCloseAnonymousSessionNotify { gate_key: GATE_KEY }
                ),
                logout_job(&h)
            ]
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn logout_job_logout_lobby_states_send_close_session_notify() {
    for state in [
        CliState::S1_2,
        CliState::S1_3,
        CliState::S2_0,
        CliState::S3_1,
        CliState::S3_2,
        CliState::S5_3,
    ] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, at_gate());
        assert_eq!(
            run_logout(&mut h, clikey, true),
            vec![
                logout_job(&h),
                send(gate(), &LobbyLobbyGateCloseSessionNotify { cli_key: clikey })
            ]
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn logout_job_logout_invalid_states_keep_session() {
    for state in [CliState::S4_0, CliState::S5_1, CliState(0x70000)] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, in_world());
        assert_eq!(run_logout(&mut h, clikey, true), vec![]);
        assert_eq!(state_of(&h, clikey), Some(state));
    }
}

#[test]
fn logout_job_logout_l2w_ok_state_absorbs_logout() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S3_3, at_gate());
    assert_eq!(
        run_logout(&mut h, clikey, true),
        vec![send(
            gate(),
            &LobbyLobbyGateCloseSessionNotify { cli_key: clikey }
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_3));
    assert_eq!(run_logout(&mut h, clikey, false), vec![]);
}

#[test]
fn logout_job_init_already_fin() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S6_0, None);
    assert_eq!(run_logout(&mut h, clikey, true), vec![]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S6_0));
    assert_eq!(h.service.waiting_jobs(), 0);
}

// ---- KickJob ----

fn kick(h: &mut H, clikey: u64, kick_reason: i32) -> Vec<Rec> {
    let msg = Msg::Kick {
        clikey,
        kick_reason,
        demander: Some(Demander::Manage),
    };
    h.feed(Event::Message {
        from: Origin::Host,
        msg,
    })
}

#[test]
fn kick_job_kick_lobby_states_send_kick_notify() {
    for state in [
        CliState::S1_2,
        CliState::S1_3,
        CliState::S2_0,
        CliState::S3_1,
        CliState::S3_2,
        CliState::S5_3,
    ] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, at_gate());
        // Kick reason 10 is reason 9 for a LobbyGate.
        assert_eq!(
            kick(&mut h, clikey, 10),
            vec![
                send(
                    gate(),
                    &LobbyLobbyGateKickNotify {
                        cli_key: clikey,
                        reason: 9
                    }
                ),
                logout_job(&h)
            ]
        );
        assert_eq!(state_of(&h, clikey), None);
        assert_eq!(h.service.waiting_jobs(), 0);
    }
}

#[test]
fn kick_job_kick_anonymous_states_close_presence() {
    for state in [CliState::S1_1, CliState::S5_2] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, anonymous());
        assert_eq!(
            kick(&mut h, clikey, 1),
            vec![
                send(
                    gate(),
                    &LobbyLobbyGateCloseAnonymousSessionNotify { gate_key: GATE_KEY }
                ),
                logout_job(&h)
            ]
        );
        assert_eq!(state_of(&h, clikey), None);
    }
}

#[test]
fn kick_job_kick_l2w_ok_state_closes_presence() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S3_3, at_gate());
    assert_eq!(
        kick(&mut h, clikey, 1),
        vec![
            send(gate(), &LobbyLobbyGateCloseSessionNotify { cli_key: clikey }),
            logout_job(&h)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn kick_job_kick_wrong_presence_still_does_the_action() {
    let mut h = daemon(&config());
    // State 2.0 must have a LobbyGate presence. This session has the anonymous one.
    let clikey = seed(&mut h, CliState::S2_0, anonymous());
    // The kick of an anonymous presence is forbidden: no packet.
    assert_eq!(kick(&mut h, clikey, 1), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn kick_job_kick_w2l_state_closes_world_presence() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    assert_eq!(kick(&mut h, clikey, 1), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
    assert_eq!(
        h.service.clisessions.index.select_index_pcid(WORLD_WID, 0x100),
        None
    );
}

#[test]
fn kick_job_kick_world_state_ends_play_and_world_not_available() {
    let mut h = daemon(&config());
    let clikey = h.service.generate_clikey();
    let mut s = CliSession::new(clikey);
    s.state = CliState::S4_0;
    s.acb.id = account(h.shard);
    s.acb.bot_score = 3;
    s.login = true;
    let mut pc = character(0x100, CharacterState::IN_NORMAL);
    pc.status.in_playing = true;
    s.characters = vec![pc];
    s.presence = in_world();
    assert!(h.service.insert_cli_session(s));
    h.advance(5_000);
    assert_eq!(
        kick(&mut h, clikey, 1),
        vec![
            Recorded::Job {
                job: Job::UpdateLastPlayEnd { pcid: 0x100 }
            },
            logout_job(&h)
        ]
    );
    assert_eq!(state_of(&h, clikey), None);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn kick_job_kick_unknown_state_finalizes_session() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState(0x70000), at_gate());
    assert_eq!(kick(&mut h, clikey, 1), vec![logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn kick_job_init_already_fin_does_nothing() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S6_0, at_gate());
    assert_eq!(kick(&mut h, clikey, 1), vec![]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S6_0));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn kick_job_no_such_session_does_nothing() {
    let mut h = daemon(&config());
    assert_eq!(kick(&mut h, 77, 1), vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn kick_job_work_task_init_only_waits_in_kick_state() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let kind = CliSessionJobKind::Kick(KickJob::new(1, None));
    let (jobid, rec) = drive(&mut h, |d, cx| d.start_job(cx, clikey, kind, KickJob::TASK_INIT));
    assert_eq!(rec, vec![]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S6_0));
    assert_eq!(
        h.service.job_mgr.find(jobid).map(|j| j.base.state),
        Some(KickJob::KICK)
    );
    // A task that the state does not know ends the job (`LobbyJob::execute`).
    let (ok, rec) = drive(&mut h, |d, cx| {
        d.execute_job(cx, jobid, KickJob::TASK_WORLD_KICK_OK, TaskParam::None)
    });
    assert!(ok);
    assert_eq!(rec, vec![]);
    assert_eq!(h.service.waiting_jobs(), 0);
    let (ok, _) = drive(&mut h, |d, cx| d.execute_job(cx, jobid, 0, TaskParam::None));
    assert!(!ok);
}

#[test]
fn kick_job_world_kick_results() {
    // The gamed link is not ported, so the test puts the job in the wait state by hand.
    let cases = [
        (KickJob::TASK_WORLD_KICK_OK, TaskParam::None, KickResult::KR_OK),
        (
            KickJob::TASK_WORLD_KICK_FAIL,
            TaskParam::Short(24),
            KickResult::KR_OK,
        ),
        (
            KickJob::TASK_WORLD_KICK_FAIL,
            TaskParam::Short(2),
            KickResult::KR_SYSTEM_ERROR,
        ),
        (
            KickJob::TASK_WORLD_KICK_EXPIRE,
            TaskParam::None,
            KickResult::KR_SYSTEM_ERROR,
        ),
    ];
    for (task, param, expect) in cases {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S6_0, in_world());
        let mut job =
            crate::lobby_job::CliSessionJob::new(clikey, CliSessionJobKind::Kick(KickJob::new(1, None)));
        job.base.id = 1;
        assert!(job.base.transit(KickJob::WORLD_KICK));
        let ((first, second), rec) = drive(&mut h, |d, cx| {
            let crate::cli_session_table::CliSessionTable { sessions, index } = &mut d.clisessions;
            let mut env = crate::Env {
                cx,
                config: &d.config,
                index,
                gates: &d.lgatechmgr,
                world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
                np: crate::np_service_channel::NpLink::None,
                acciv: crate::account_inventory_channel::AccountInventoryLink::None,
            };
            let owner = sessions.get_mut(&clikey).unwrap_or_else(|| unreachable!());
            // PARITY: the result task does not go on. Task 0 then finalizes the session.
            let first = job.execute(owner, &mut env, task, param);
            let second = job.execute(owner, &mut env, 0, TaskParam::None);
            (first, second)
        });
        assert_eq!(
            (first, second),
            (
                crate::lobby_job::Result::JobDone,
                crate::lobby_job::Result::JobFin
            )
        );
        assert_eq!(job.base.state, KickJob::FIN);
        let CliSessionJobKind::Kick(kick) = &job.kind else {
            unreachable!()
        };
        assert_eq!(kick.result(), expect);
        assert_eq!(rec, vec![logout_job(&h)]);
    }
}

#[test]
fn kick_goes_to_owner_shard() {
    let mut h = H::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(0),
            count: 4,
        },
    );
    let clikey = shard_key(ShardId(2), 9);
    let msg = Msg::Kick {
        clikey,
        kick_reason: 1,
        demander: None,
    };
    assert_eq!(
        h.feed(Event::Message {
            from: Origin::Host,
            msg: msg.clone()
        }),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(2)),
            msg
        }]
    );
}

// ---- HandleLobbyLobbyGate_GetCharacterInfoListReq ----

fn list_fail(clikey: u64, reason: LobbyLobbyGateFailReason) -> Vec<Rec> {
    vec![send(
        gate(),
        &LobbyLobbyGateGetCharacterInfoListFail {
            cli_key: clikey,
            reason,
        },
    )]
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_req_no_such_session() {
    let mut h = daemon(&config());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetCharacterInfoListReq { cli_key: 77 }
        ),
        list_fail(77, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_req_invalid_state() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey }
        ),
        list_fail(
            clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        )
    );
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_req_ok() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    h.advance(7_000);
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey },
    );
    let [
        Recorded::Send {
            session,
            cmd: 0x24,
            body,
        },
    ] = rec.as_slice()
    else {
        unreachable!("one send, got {rec:?}");
    };
    assert_eq!(*session, gate());
    // Payload: clikey, now, bias, count 1 (the deleted character is not in the list), then one character.
    let payload_len = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    assert_eq!(payload_len, body.len() - 4);
    assert_eq!(&body[4..12], &clikey.to_le_bytes());
    assert_eq!(&body[12..20], &(UnixTime::TEST_START.0 + 7).to_le_bytes());
    assert_eq!(&body[20..22], &(-540i16).to_le_bytes());
    assert_eq!(&body[22..24], &1u16.to_le_bytes());
    assert_eq!(&body[24..32], &0x100u64.to_le_bytes());
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_req_large_list_gives_more_frames() {
    // C++: `FragmentPacketSplitter` splits a large list (`BloodLib/source/Packet/FragmentPacket.cpp`).
    let mut h = daemon(&config());
    let clikey = h.service.generate_clikey();
    let mut s = CliSession::new(clikey);
    s.state = CliState::S2_0;
    s.acb.id = account(h.shard);
    s.characters = (0..6)
        .map(|n| {
            let mut pc = character(0x100 + n, CharacterState::IN_NORMAL);
            pc.db.showcase = vec![0x5A; 1000];
            pc
        })
        .collect();
    assert!(h.service.insert_cli_session(s));
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey },
    );
    assert!(rec.len() > 1, "{}", rec.len());
    let mut concatenater = proto::FragmentPacketConcatenater::new();
    let mut whole = None;
    for r in &rec {
        let Recorded::Send {
            session,
            cmd: 0x24,
            body,
        } = r
        else {
            unreachable!("a send of command 0x24, got {r:?}");
        };
        assert_eq!(*session, gate());
        assert!(whole.is_none());
        if let proto::FragmentAdd::Completed(payload) = concatenater.add(0x24, body).unwrap() {
            whole = Some(payload.to_vec());
        }
    }
    let whole = whole.unwrap();
    let mut r = contract::Reader::new(&whole);
    let head = LobbyLobbyGateGetCharacterInfoListOk::decode(&mut r).unwrap();
    assert_eq!(
        head,
        LobbyLobbyGateGetCharacterInfoListOk {
            cli_key: clikey,
            now: UnixTime::TEST_START.0,
            time_zone_bias: -540,
        }
    );
    assert_eq!(proto::fragment::repeat_count(&mut r).unwrap(), 6);
    for n in 0..6 {
        let item = LobbyLobbyGateGetCharacterInfoListOkItem::decode(&mut r).unwrap();
        assert_eq!((item.pcid, item.showcase.len()), (0x100 + n, 1000));
    }
    assert!(r.rest().is_empty());
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_req_compose_fail_is_system_error() {
    // LIFT: a name with an odd byte count cannot go into the packet. This is the compose failure of the port.
    let mut h = daemon(&config());
    let clikey = h.service.generate_clikey();
    let mut s = CliSession::new(clikey);
    s.state = CliState::S2_0;
    s.acb.id = account(h.shard);
    let mut pc = character(0x100, CharacterState::IN_NORMAL);
    pc.db.name = vec![0x4A, 0x00, 0x69];
    s.characters = vec![pc];
    assert!(h.service.insert_cli_session(s));
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey }
        ),
        list_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    );
}

// ---- HandleLobbyLobbyGate_GetCharacterInfoReq ----

fn info_req(h: &mut H, clikey: u64, slotid: Id128) -> Vec<Rec> {
    feed_packet(
        h,
        gate(),
        &LobbyLobbyGateGetCharacterInfoReq {
            cli_key: clikey,
            slotid: slotid.0,
        },
    )
}

fn info_fail(clikey: u64, slotid: Id128, reason: LobbyLobbyGateFailReason) -> Vec<Rec> {
    vec![send(
        gate(),
        &LobbyLobbyGateGetCharacterInfoFail {
            cli_key: clikey,
            slot: slotid.0,
            reason,
        },
    )]
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_req_no_such_session() {
    let mut h = daemon(&config());
    let slot = Id128::from_halves(0x100, 0x51);
    assert_eq!(
        info_req(&mut h, 77, slot),
        info_fail(77, slot, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_req_invalid_state() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let slot = Id128::from_halves(0x100, 0x51);
    assert_eq!(
        info_req(&mut h, clikey, slot),
        info_fail(
            clikey,
            slot,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        )
    );
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_req_no_such_character() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    for slot in [Id128::ZERO, Id128::from_halves(0x999, 0x51)] {
        assert_eq!(
            info_req(&mut h, clikey, slot),
            info_fail(
                clikey,
                slot,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER
            )
        );
    }
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_req_ok() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let slot = Id128::from_halves(0x100, 0x51);
    let pc = character(0x100, CharacterState::IN_NORMAL);
    let c = pc.fetch_character_info(UnixTime::TEST_START.0).unwrap();
    let ok = LobbyLobbyGateGetCharacterInfoOk {
        cli_key: clikey,
        pcid: c.pcid,
        slotid: c.slotid,
        belonging_world: c.belonging_world,
        name: c.name,
        showcase: c.showcase,
        last_play_end_time: c.last_play_end_time,
        state: c.state,
        jumping_character_state: c.jumping_character_state,
        delete_remain_time: c.delete_remain_time,
    };
    assert_eq!(info_req(&mut h, clikey, slot), vec![send(gate(), &ok)]);
}

// ---- HandleLobbyLobbyGate_GetServiceEntryListReq ----

#[test]
fn handle_lobby_lobby_gate_get_service_entry_list_req_no_such_session() {
    let mut h = daemon(&config());
    let fail = LobbyLobbyGateGetServiceEntryListFail {
        cli_key: 77,
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
    };
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetServiceEntryListReq { cli_key: 77 }
        ),
        vec![send(gate(), &fail)]
    );
}

#[test]
fn handle_lobby_lobby_gate_get_service_entry_list_req_invalid_state() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S5_2, anonymous());
    let fail = LobbyLobbyGateGetServiceEntryListFail {
        cli_key: clikey,
        reason: LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
    };
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetServiceEntryListReq { cli_key: clikey }
        ),
        vec![send(gate(), &fail)]
    );
}

#[test]
fn handle_lobby_lobby_gate_get_service_entry_list_req_ok() {
    for state in [CliState::S2_0, CliState::S1_3] {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, state, at_gate());
        assert_eq!(
            feed_packet(
                &mut h,
                gate(),
                &LobbyLobbyGateGetServiceEntryListReq { cli_key: clikey }
            ),
            vec![service_entry_list_ok(gate(), clikey)]
        );
    }
}

// ---- The session entry and the keys ----

#[test]
fn generate_clikey_holds_shard() {
    let mut h = H::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(3),
            count: 4,
        },
    );
    assert_eq!(h.service.generate_clikey(), shard_key(ShardId(3), 1));
    assert_eq!(h.service.generate_clikey(), shard_key(ShardId(3), 2));
}

#[test]
fn insert_cli_session_rejects_wrong_shard_and_second_login() {
    let mut h = H::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let mut wrong_key = CliSession::new(shard_key(ShardId(0), 1));
    wrong_key.acb.id = account(h.shard);
    assert!(!h.service.insert_cli_session(wrong_key));
    let mut wrong_account = CliSession::new(h.service.generate_clikey());
    wrong_account.acb.id = account(ShardInfo {
        id: ShardId(0),
        count: 2,
    });
    assert!(!h.service.insert_cli_session(wrong_account));
    let first = seed(&mut h, CliState::S2_0, None);
    let mut second = CliSession::new(h.service.generate_clikey());
    second.acb.id = account(h.shard);
    second.login = true;
    assert!(!h.service.insert_cli_session(second));
    assert_eq!(
        h.service
            .clisessions
            .index
            .select_index_account(&account(h.shard)),
        Some(first)
    );
}

// ---- Flows ----

/// The return of a client from a game world to the lobby, then its work in the lobby, then the loss of its
/// connection. One shard; the store is in memory.
#[test]
fn login_flow_with_lobby_token() {
    use crate::lobby_db::{LobbyDbRunner, MemoryLobbyStore};
    use contract::service::JobRunner;

    let mut h = H::new(&config());
    let mut runner = LobbyDbRunner {
        store: MemoryLobbyStore::default(),
    };
    assert_eq!(hello(&mut h, gate(), GATE_WID).len(), 2);

    // The client plays in a game world. It leaves; the game world side gives it a token.
    let clikey = seed(&mut h, CliState::S5_1, in_world());
    let t = token(&mut h, clikey);

    // The gate brings the client back.
    assert_eq!(
        feed_packet(&mut h, gate(), &init_req(clikey, t)),
        vec![send(
            gate(),
            &LobbyLobbyGateInitSessionWithLobbyTokenOk {
                gate_key: GATE_KEY,
                cli_key: clikey
            }
        )]
    );
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey },
    );
    assert!(matches!(rec.as_slice(), [Recorded::Send { cmd: 0x10, .. }]));
    assert_eq!(state_of(&h, clikey), Some(CliState::S2_0));

    // The lobby work.
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateGetServiceEntryListReq { cli_key: clikey },
    );
    assert!(matches!(rec.as_slice(), [Recorded::Send { cmd: 0x50, .. }]));
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey },
    );
    assert!(matches!(rec.as_slice(), [Recorded::Send { cmd: 0x24, .. }]));
    let rec = info_req(&mut h, clikey, Id128::from_halves(0x100, 0x51));
    assert!(matches!(rec.as_slice(), [Recorded::Send { cmd: 0x27, .. }]));

    // The client goes away. The job pool runs the database job.
    let rec = feed_packet(
        &mut h,
        gate(),
        &LobbyLobbyGateLostConnectionNotify { cli_key: clikey },
    );
    for r in rec {
        let Recorded::Job { job } = r else {
            unreachable!("only jobs, got {r:?}")
        };
        assert_eq!(runner.run(job), None);
    }
    assert_eq!(runner.store.last_logout, vec![(account(h.shard), 3)]);
    assert_eq!(state_of(&h, clikey), None);

    // The session is gone for each later request.
    assert_eq!(
        feed_packet(
            &mut h,
            gate(),
            &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey }
        ),
        list_fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

/// Sends each `Post` of `rec` to its shard, again and again, and returns all other actions with their shard.
fn route(shards: &mut [H], from: usize, rec: Vec<Rec>) -> Vec<(usize, Rec)> {
    let mut queue: Vec<(usize, Rec)> = rec.into_iter().map(|r| (from, r)).collect();
    let mut done = Vec::new();
    while !queue.is_empty() {
        let (at, r) = queue.remove(0);
        let Recorded::Post { to, msg } = r else {
            done.push((at, r));
            continue;
        };
        let targets: Vec<usize> = match to {
            Address::Shard(id) => vec![usize::from(id.0)],
            Address::SessionOwner(s) => vec![usize::from(s.shard().0)],
            Address::AllShards => (0..shards.len()).collect(),
        };
        let origin = Origin::Shard(shards[at].shard.id);
        for t in targets {
            let rec = shards[t].feed(Event::Message {
                from: origin,
                msg: msg.clone(),
            });
            queue.extend(rec.into_iter().map(|r| (t, r)));
        }
    }
    done
}

/// The gate session is on shard 0. The cli-session is on shard 1. The request goes to shard 1 as a message and
/// the reply comes back to shard 0 as a frame.
#[test]
fn two_shards_request_goes_to_owner_and_reply_comes_back() {
    let cfg = config();
    let mut shards: Vec<H> = (0..2)
        .map(|id| {
            H::with_shard(
                &cfg,
                ShardInfo {
                    id: ShardId(id),
                    count: 2,
                },
            )
        })
        .collect();
    let rec = hello(&mut shards[0], gate(), GATE_WID);
    let done = route(&mut shards, 0, rec);
    assert_eq!(done, vec![(0, hello_ok(gate()))]);
    assert_eq!(shards[1].service.lobby_gates().acquire(GATE_WID), Some(lgate()));

    let clikey = seed(&mut shards[1], CliState::S5_1, in_world());
    assert_eq!(crate::lobby_job::shard_of_key(clikey), ShardId(1));
    let t = token(&mut shards[1], clikey);

    let rec = feed_packet(&mut shards[0], gate(), &init_req(clikey, t));
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::LobbyGate {
                lgate: lgate(),
                req: GateRequest::InitSessionWithLobbyToken(init_req(clikey, t))
            }
        }]
    );
    let done = route(&mut shards, 0, rec);
    assert_eq!(
        done,
        vec![(
            0,
            send(
                gate(),
                &LobbyLobbyGateInitSessionWithLobbyTokenOk {
                    gate_key: GATE_KEY,
                    cli_key: clikey
                }
            )
        )]
    );

    let rec = feed_packet(
        &mut shards[0],
        gate(),
        &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: clikey },
    );
    let done = route(&mut shards, 0, rec);
    assert!(matches!(done.as_slice(), [(0, Recorded::Send { cmd: 0x10, .. })]));
    assert_eq!(state_of(&shards[1], clikey), Some(CliState::S2_0));
    assert_eq!(state_of(&shards[0], clikey), None);

    let rec = feed_packet(
        &mut shards[0],
        gate(),
        &LobbyLobbyGateGetCharacterInfoListReq { cli_key: clikey },
    );
    let done = route(&mut shards, 0, rec);
    assert!(matches!(done.as_slice(), [(0, Recorded::Send { cmd: 0x24, .. })]));

    // The gate closes. Each shard forgets it.
    let rec = shards[0].feed(Event::Closed {
        session: gate(),
        reason: CloseReason::Remote,
    });
    assert_eq!(route(&mut shards, 0, rec), vec![]);
    assert_eq!(shards[1].service.lobby_gates().acquire(GATE_WID), None);
}

#[test]
fn on_lobby_gate_up_conflict_keeps_smaller_session_id() {
    let cfg = config();
    let mut shards: Vec<H> = (0..2)
        .map(|id| {
            H::with_shard(
                &cfg,
                ShardInfo {
                    id: ShardId(id),
                    count: 2,
                },
            )
        })
        .collect();
    let on_shard_1 = SessionId::new(ShardId(1), 1, 1).unwrap_or_else(|| unreachable!());
    assert!(gate().raw() < on_shard_1.raw());
    // The two gates do their hello at the same time: each shard accepts its gate.
    let rec0 = hello(&mut shards[0], gate(), GATE_WID);
    let rec1 = hello(&mut shards[1], on_shard_1, GATE_WID);
    let done0 = route(&mut shards, 0, rec0);
    let done1 = route(&mut shards, 1, rec1);
    assert_eq!(done0.len(), 2);
    assert!(done0.contains(&(
        1,
        Recorded::Close {
            session: on_shard_1,
            mode: CloseMode::Graceful
        }
    )));
    assert_eq!(done1, vec![(1, hello_ok(on_shard_1))]);
    for h in &shards {
        assert_eq!(h.service.lobby_gates().acquire(GATE_WID), Some(lgate()));
    }
    // The close of the later gate does not remove the gate that stays.
    let rec = shards[1].feed(Event::Closed {
        session: on_shard_1,
        reason: CloseReason::Local,
    });
    assert_eq!(route(&mut shards, 1, rec), vec![]);
    for h in &shards {
        assert_eq!(h.service.lobby_gates().acquire(GATE_WID), Some(lgate()));
    }
}

#[test]
fn gate_frame_too_large_is_dropped() {
    let mut h = daemon(&config());
    let msg = Msg::GateFrame {
        session: gate(),
        frame: vec![0; MAX_BODY + 3],
    };
    assert_eq!(
        h.feed(Event::Message {
            from: Origin::Shard(ShardId(0)),
            msg
        }),
        vec![]
    );
    let _ = Millis(0);
}
