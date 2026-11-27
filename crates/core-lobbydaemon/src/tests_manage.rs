//! The tests of card ld-session for the manage side (`manage_channel`). The helpers are in `tests`.

use contract::service::CloseReason;
use contract::testing::{Recorded, session};
use contract::{Address, CloseMode, Command, Event, ListenerId, SessionId, ShardId, ShardInfo};
use proto::lobby_manage::*;

use crate::lobby_predefine::CliState;
use crate::manage_channel::{ManageChannel, ManageMsg};
use crate::tests::{H, Rec, body, config, feed_packet, in_world, seed, send};
use crate::{LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

const TID: u64 = 0x7100;
const MANAGE_WID: i16 = 21;

fn manager() -> SessionId {
    session(5)
}

fn accept(h: &mut H, s: SessionId) -> Vec<Rec> {
    let peer = "10.0.0.9:5000".parse().unwrap_or_else(|_| unreachable!());
    h.feed(Event::Accepted {
        session: s,
        listener: ListenerId(4),
        peer,
    })
}

fn hello_req(packet_version: i16) -> LobbyManageHelloReq {
    LobbyManageHelloReq {
        manage_wid: MANAGE_WID,
        packet_version,
    }
}

/// A daemon on the given shard with one manage session that did its hello.
fn authed(shard: ShardInfo) -> H {
    let mut h = H::with_shard(&config(), shard);
    assert_eq!(accept(&mut h, manager()), vec![]);
    assert_eq!(
        feed_packet(&mut h, manager(), &hello_req(LOBBYMANAGE_PACKET_VERSION)),
        vec![send(manager(), &LobbyManageHelloOk {})]
    );
    h
}

const ONE: ShardInfo = ShardInfo {
    id: ShardId(0),
    count: 1,
};

const LOBBYMANAGE_PACKET_VERSION: i16 = crate::manage_channel::LOBBYMANAGE_PACKET_VERSION;

fn abort(s: SessionId) -> Rec {
    Recorded::Close {
        session: s,
        mode: CloseMode::Abort,
    }
}

fn account_of(h: &H, clikey: u64) -> Id128 {
    h.service
        .select_cli_session(clikey)
        .map(|s| s.acb.id)
        .unwrap_or(Id128::ZERO)
}

fn ga_req(account: Id128) -> LobbyManageCleanupGameAccountIdIndexReq {
    LobbyManageCleanupGameAccountIdIndexReq {
        tid: TID,
        account: account.0,
    }
}

fn pcid_req(pcid: u64) -> LobbyManageCleanupPcidIndexReq {
    LobbyManageCleanupPcidIndexReq {
        tid: TID,
        pcid,
        wid: 1101,
    }
}

fn frame<P: Command + contract::Encode>(p: &P) -> Vec<u8> {
    let mut f = P::CMD.to_le_bytes().to_vec();
    f.extend_from_slice(&body(p));
    f
}

// ---- ManageChannel::GetId, ManageSessionHandler::OnAccept / OnClose ----

#[test]
fn manage_channel_get_id_is_manage_wid() {
    assert_eq!(ManageChannel { manage_wid: 0xFFFE }.get_id(), 0xFFFE);
}

#[test]
fn manage_session_handler_on_accept_keeps_session() {
    let mut h = H::new(&config());
    assert_eq!(accept(&mut h, manager()), vec![]);
    assert!(h.service.manage.contains(manager()));
    assert_eq!(h.service.manage.channel(manager()), None);
}

#[test]
fn manage_session_handler_on_close_authed_session() {
    let mut h = authed(ONE);
    let closed = Event::Closed {
        session: manager(),
        reason: CloseReason::Remote,
    };
    assert_eq!(h.feed(closed), vec![]);
    assert!(!h.service.manage.contains(manager()));
}

#[test]
fn manage_session_handler_on_close_not_authed_session() {
    let mut h = H::new(&config());
    accept(&mut h, manager());
    let closed = Event::Closed {
        session: manager(),
        reason: CloseReason::Remote,
    };
    assert_eq!(h.feed(closed), vec![]);
    assert!(!h.service.manage.contains(manager()));
}

// ---- ManageSessionHandler::PacketHandler ----

#[test]
fn manage_session_handler_packet_handler_command_out_of_range_closes() {
    for cmd in [0, LobbyManageMainPacketCommand::LOBBYMANAGE_CMD_MAX.0] {
        let mut h = authed(ONE);
        assert_eq!(h.packet(manager(), cmd, &[]), vec![abort(manager())], "{cmd}");
    }
}

#[test]
fn manage_session_handler_packet_handler_handler_not_exists_closes() {
    let mut h = authed(ONE);
    assert_eq!(
        h.packet(manager(), LobbyManageHelloOk::CMD, &[]),
        vec![abort(manager())]
    );
}

#[test]
fn manage_session_handler_packet_handler_auth_handler_without_hello_closes() {
    let mut h = H::new(&config());
    accept(&mut h, manager());
    assert_eq!(
        feed_packet(&mut h, manager(), &ga_req(Id128::ZERO)),
        vec![abort(manager())]
    );
}

#[test]
fn manage_session_handler_packet_handler_stub_handler_keeps_session() {
    for cmd in [4, 5, 14] {
        let mut h = authed(ONE);
        assert_eq!(h.packet(manager(), cmd, &[1, 2]), vec![], "{cmd}");
    }
}

// ---- HandleLobbyManage_HelloReq ----

#[test]
fn handle_lobby_manage_hello_req_ok_sets_channel() {
    let h = authed(ONE);
    assert_eq!(
        h.service.manage.channel(manager()),
        Some(ManageChannel {
            manage_wid: MANAGE_WID.cast_unsigned()
        })
    );
}

#[test]
fn handle_lobby_manage_hello_req_decompose_fail() {
    let mut h = H::new(&config());
    accept(&mut h, manager());
    assert_eq!(
        h.packet(manager(), LobbyManageHelloReq::CMD, &[1]),
        vec![
            send(
                manager(),
                &LobbyManageHelloFail {
                    fail_reason: LobbyManageFailReason::LOBBYMANAGE_UNKNOWN_ERROR
                }
            ),
            abort(manager())
        ]
    );
    assert_eq!(h.service.manage.channel(manager()), None);
}

#[test]
fn handle_lobby_manage_hello_req_packet_version_mismatch() {
    let mut h = H::new(&config());
    accept(&mut h, manager());
    assert_eq!(
        feed_packet(&mut h, manager(), &hello_req(6)),
        vec![
            send(
                manager(),
                &LobbyManageHelloFail {
                    fail_reason: LobbyManageFailReason::LOBBYMANAGE_HELLOFAILREASON_INVALID_PACKET_VERSION
                }
            ),
            abort(manager())
        ]
    );
    assert_eq!(h.service.manage.channel(manager()), None);
}

// ---- HandleLobbyManage_CleanupGameAccountIdIndexReq ----

#[test]
fn handle_lobby_manage_cleanup_game_account_id_index_req_ok() {
    let mut h = authed(ONE);
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    let account = account_of(&h, clikey);
    assert_eq!(
        feed_packet(&mut h, manager(), &ga_req(account)),
        vec![send(
            manager(),
            &LobbyManageCleanupGameAccountIdIndexOk { tid: TID }
        )]
    );
    assert_eq!(h.service.clisessions.index.select_index_account(&account), None);
    assert!(h.service.select_cli_session(clikey).is_some());
}

#[test]
fn handle_lobby_manage_cleanup_game_account_id_index_req_no_such_index() {
    let mut h = authed(ONE);
    assert_eq!(
        feed_packet(&mut h, manager(), &ga_req(Id128::from_halves(9, 9))),
        vec![send(
            manager(),
            &LobbyManageCleanupGameAccountIdIndexFail {
                tid: TID,
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION
            }
        )]
    );
}

#[test]
fn handle_lobby_manage_cleanup_game_account_id_index_req_decompose_fail_sends_nothing() {
    let mut h = authed(ONE);
    let cmd = LobbyManageCleanupGameAccountIdIndexReq::CMD;
    assert_eq!(h.packet(manager(), cmd, &[1, 2, 3]), vec![]);
}

#[test]
fn handle_lobby_manage_cleanup_game_account_id_index_req_routes_to_owner_shard() {
    let shard = ShardInfo {
        id: ShardId(0),
        count: 2,
    };
    let mut h = authed(shard);
    let other = ShardInfo {
        id: ShardId(1),
        count: 2,
    };
    let account = (1u64..)
        .map(|n| Id128::from_halves(n, 0xBEEF))
        .find(|id| LobbyDaemon::owner_shard(other, id) == ShardId(1))
        .unwrap_or(Id128::ZERO);
    assert_eq!(
        feed_packet(&mut h, manager(), &ga_req(account)),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::Manage(ManageMsg::CleanupGameAccountIdIndex {
                session: manager(),
                tid: TID,
                account
            })
        }]
    );
}

#[test]
fn cleanup_game_account_id_index_on_owner_shard_replies_to_session_shard() {
    let other = ShardInfo {
        id: ShardId(1),
        count: 2,
    };
    let mut h = H::with_shard(&config(), other);
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    let account = account_of(&h, clikey);
    let msg = Msg::Manage(ManageMsg::CleanupGameAccountIdIndex {
        session: manager(),
        tid: TID,
        account,
    });
    assert_eq!(
        h.feed(Event::Message {
            from: contract::service::Origin::Shard(ShardId(0)),
            msg
        }),
        vec![Recorded::Post {
            to: Address::SessionOwner(manager()),
            msg: Msg::Manage(ManageMsg::Frame {
                session: manager(),
                frame: frame(&LobbyManageCleanupGameAccountIdIndexOk { tid: TID })
            })
        }]
    );
    assert_eq!(h.service.clisessions.index.select_index_account(&account), None);
}

#[test]
fn on_manage_message_frame_sends_to_session() {
    let mut h = authed(ONE);
    let msg = Msg::Manage(ManageMsg::Frame {
        session: manager(),
        frame: frame(&LobbyManageCleanupPcidIndexOk { tid: TID }),
    });
    assert_eq!(
        h.feed(Event::Message {
            from: contract::service::Origin::Shard(ShardId(0)),
            msg
        }),
        vec![send(manager(), &LobbyManageCleanupPcidIndexOk { tid: TID })]
    );
}

// ---- HandleLobbyManage_CleanupPcidIndexReq ----

#[test]
fn handle_lobby_manage_cleanup_pcid_index_req_ok() {
    let mut h = authed(ONE);
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    assert_eq!(
        h.service.clisessions.index.select_index_pcid(1101, 0x100),
        Some(clikey)
    );
    assert_eq!(
        feed_packet(&mut h, manager(), &pcid_req(0x100)),
        vec![send(manager(), &LobbyManageCleanupPcidIndexOk { tid: TID })]
    );
    assert_eq!(h.service.clisessions.index.select_index_pcid(1101, 0x100), None);
}

#[test]
fn handle_lobby_manage_cleanup_pcid_index_req_no_such_index() {
    let mut h = authed(ONE);
    assert_eq!(
        feed_packet(&mut h, manager(), &pcid_req(0x999)),
        vec![send(
            manager(),
            &LobbyManageCleanupPcidIndexFail {
                tid: TID,
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION
            }
        )]
    );
}

#[test]
fn handle_lobby_manage_cleanup_pcid_index_req_decompose_fail_keeps_session() {
    let mut h = authed(ONE);
    let cmd = LobbyManageCleanupPcidIndexReq::CMD;
    assert_eq!(h.packet(manager(), cmd, &[1, 2, 3]), vec![]);
    assert!(h.service.manage.contains(manager()));
}

#[test]
fn handle_lobby_manage_cleanup_pcid_index_req_asks_next_shard() {
    let shard = ShardInfo {
        id: ShardId(0),
        count: 2,
    };
    let mut h = authed(shard);
    assert_eq!(
        feed_packet(&mut h, manager(), &pcid_req(0x999)),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::Manage(ManageMsg::CleanupPcidIndex {
                session: manager(),
                tid: TID,
                pcid: 0x999,
                wid: 1101,
                hops: 2
            })
        }]
    );
}

#[test]
fn cleanup_pcid_index_last_shard_sends_fail_to_session_shard() {
    let other = ShardInfo {
        id: ShardId(1),
        count: 2,
    };
    let mut h = H::with_shard(&config(), other);
    let msg = Msg::Manage(ManageMsg::CleanupPcidIndex {
        session: manager(),
        tid: TID,
        pcid: 0x999,
        wid: 1101,
        hops: 2,
    });
    let fail = LobbyManageCleanupPcidIndexFail {
        tid: TID,
        fail_reason: LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION,
    };
    assert_eq!(
        h.feed(Event::Message {
            from: contract::service::Origin::Shard(ShardId(0)),
            msg
        }),
        vec![Recorded::Post {
            to: Address::SessionOwner(manager()),
            msg: Msg::Manage(ManageMsg::Frame {
                session: manager(),
                frame: frame(&fail)
            })
        }]
    );
}
