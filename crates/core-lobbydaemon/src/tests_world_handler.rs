//! Tests of card ld-world-2: the gamed handlers that start the game world jobs (`lobby_game_world_handler`).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions.

use contract::service::Origin;
use contract::testing::Recorded;
use contract::{Address, Event, ShardId, ShardInfo};
use proto::lobby_game::LobbyGameMainPacketCommand as C;
use proto::lobby_game::{
    LobbyGameEnterWorldFail, LobbyGameFailReason as G, LobbyGameLeaveWorldFail, LobbyGameLeaveWorldOk,
};

use crate::gamed_channel::GamedChannel;
use crate::lobby_game_packet_handler::LOBBYGAME_PACKET_VERSION;
use crate::lobby_game_packet_handler::tests::{WID, accept, daemon, gamed, gconfig, hello_req, peer};
use crate::lobby_game_pcid_handler::GamedPcidReq;
use crate::lobby_game_world_handler::{EnterWorldReq, WorldPcidReq};
use crate::lobby_job::shard_key;
use crate::lobby_predefine::CliState;
use crate::tests::{H, Rec, feed_packet, in_world, logout_job, seed, send, state_of};
use crate::{Job, Msg};

const TID: u64 = 0x7A;
const PCID: u64 = 0x100;
const ADDR: u32 = 0x0100_000A;

fn qs(values: &[u64]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn channel() -> GamedChannel {
    GamedChannel {
        session: gamed(),
        wid: WID,
    }
}

fn packet(h: &mut H, cmd: C, body: &[u8]) -> Vec<Rec> {
    h.packet(gamed(), cmd.0, body)
}

/// A daemon on shard 0 of 2 with one gamed that did its hello.
fn shard0() -> H {
    let mut h = H::with_shard(
        &gconfig(),
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h.feed(Event::Start);
    let _ = accept(&mut h, gamed(), peer());
    let _ = feed_packet(&mut h, gamed(), &hello_req(1, WID, LOBBYGAME_PACKET_VERSION));
    h
}

/// Shard 1 of 2, with no gamed session.
fn shard1() -> H {
    let mut h = H::with_shard(
        &gconfig(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h.feed(Event::Start);
    h
}

/// Sets the first character in play, as `StartGameWorldPlay` does.
fn playing(h: &mut H, clikey: u64) {
    h.service
        .clisessions
        .sessions
        .get_mut(&clikey)
        .unwrap()
        .characters[0]
        .status
        .in_playing = true;
}

const fn play_end() -> Rec {
    Recorded::Job {
        job: Job::UpdateLastPlayEnd { pcid: PCID },
    }
}

// ---- HandleLobbyGame_EnterWorldReq ----

fn enter_body(clikey: u64, tokenkey: u64) -> Vec<u8> {
    let mut b = qs(&[TID, clikey, tokenkey]);
    b.extend_from_slice(&ADDR.to_le_bytes());
    b
}

fn enter_fail(reason: G) -> Rec {
    send(gamed(), &LobbyGameEnterWorldFail { tid: TID, reason })
}

/// Issues an enter token for the session and returns the token key.
fn token(h: &mut H, clikey: u64, wid: i16, pcid: u64) -> u64 {
    let now = h.now;
    h.service
        .token_desk
        .issue_enter_game_world(clikey, wid, pcid, now)
        .unwrap()
}

fn enter(h: &mut H, clikey: u64, tokenkey: u64) -> Vec<Rec> {
    packet(
        h,
        C::LOBBY_GAME_ENTER_WORLD_REQ_CMD,
        &enter_body(clikey, tokenkey),
    )
}

#[test]
fn enter_world_req_decompose_fail_does_nothing() {
    let mut h = daemon();
    let body = enter_body(1, 2);
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_ENTER_WORLD_REQ_CMD, &body[..body.len() - 1]),
        vec![]
    );
}

#[test]
fn enter_world_req_unknown_token_sends_verification_fail() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S3_3, in_world());
    let fail = || enter_fail(G::LOBBYGAME_ENTERWORLDFAILREASON_TOKEN_VERIFICATION_FAIL);
    assert_eq!(enter(&mut h, clikey, shard_key(ShardId(0), 9)), vec![fail()]);
    // A token key with a shard that does not exist stays on this shard.
    assert_eq!(enter(&mut h, clikey, u64::MAX), vec![fail()]);
}

#[test]
fn enter_world_req_expired_token_sends_token_expired() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S3_3, in_world());
    let key = token(&mut h, clikey, WID, PCID);
    let _ = h.advance(60_000);
    assert_eq!(
        enter(&mut h, clikey, key),
        vec![enter_fail(G::LOBBYGAME_ENTERWORLDFAILREASON_TOKEN_EXPIRED)]
    );
    assert!(h.service.token_desk.is_empty());
}

#[test]
fn enter_world_req_token_with_no_session_sends_system_error() {
    let mut h = daemon();
    let key = token(&mut h, 0x999, WID, PCID);
    assert_eq!(
        enter(&mut h, 0x999, key),
        vec![enter_fail(G::LOBBYGAME_SYSTEM_ERROR)]
    );
}

#[test]
fn enter_world_req_other_world_sends_not_target_world() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S3_3, in_world());
    let key = token(&mut h, clikey, WID + 1, PCID);
    assert_eq!(
        enter(&mut h, clikey, key),
        vec![enter_fail(G::LOBBYGAME_ENTERWORLDFAILREASON_NOT_TARGET_WORLD)]
    );
    assert!(h.service.token_desk.is_empty());
}

#[test]
fn enter_world_req_initialize_fail_sends_invalid_parameter() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S3_3, in_world());
    let key = token(&mut h, clikey, WID, 0);
    assert_eq!(
        enter(&mut h, clikey, key),
        vec![enter_fail(G::LOBBYGAME_INVALID_PARAMETER)]
    );
}

#[test]
fn enter_world_req_starts_the_job() {
    let mut h = daemon();
    // The job runs: its init refuses a session that is not in `CSS_L2W_ok`.
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    let key = token(&mut h, clikey, WID, PCID);
    assert_eq!(
        enter(&mut h, clikey, key),
        vec![enter_fail(G::LOBBYGAME_INVALID_SESSION_STATE)]
    );
    // In `CSS_L2W_ok`, the job goes to its step that is not lifted.
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S3_3, in_world());
    let key = token(&mut h, clikey, WID, PCID);
    assert_eq!(
        enter(&mut h, clikey, key),
        vec![enter_fail(G::LOBBYGAME_SYSTEM_ERROR)]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S3_3));
    assert_eq!(h.service.waiting_jobs(), 0);
}

#[test]
fn enter_world_req_goes_to_the_shard_of_the_token() {
    let mut h0 = shard0();
    let key = shard_key(ShardId(1), 1);
    let req = EnterWorldReq {
        channel: channel(),
        gametid: TID,
        clikey: 0x77,
        tokenkey: key,
        addr: ADDR,
    };
    assert_eq!(
        enter(&mut h0, 0x77, key),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::GamedEnterWorld(req),
        }]
    );
    // Shard 1 has no such token. The fail goes back to the shard of the gamed session.
    let mut h1 = shard1();
    let out = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::GamedEnterWorld(req),
    });
    let mut frame = C::LOBBY_GAME_ENTER_WORLD_FAIL_CMD.0.to_le_bytes().to_vec();
    frame.extend_from_slice(&TID.to_le_bytes());
    frame.extend_from_slice(&15i16.to_le_bytes());
    assert_eq!(
        out,
        vec![Recorded::Post {
            to: Address::SessionOwner(gamed()),
            msg: Msg::GateFrame {
                session: gamed(),
                frame,
            },
        }]
    );
}

// ---- HandleLobbyGame_LeaveWorldReq ----

fn leave_fail(tid: u64, reason: G) -> Rec {
    send(gamed(), &LobbyGameLeaveWorldFail { tid, reason })
}

fn leave(h: &mut H, tid: u64, pcid: u64, clikey: u64) -> Vec<Rec> {
    packet(h, C::LOBBY_GAME_LEAVE_WORLD_REQ_CMD, &qs(&[tid, pcid, clikey]))
}

#[test]
fn leave_world_req_fails() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    // Decompose fail: only a log.
    let body = qs(&[TID, PCID, clikey]);
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_LEAVE_WORLD_REQ_CMD, &body[..body.len() - 1]),
        vec![]
    );
    // No such cli session: another pc-id.
    assert_eq!(
        leave(&mut h, TID, 0x200, clikey),
        vec![leave_fail(TID, G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Cli key mismatch.
    assert_eq!(
        leave(&mut h, TID, PCID, clikey + 1),
        vec![leave_fail(TID, G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Initialize job fail: no tid. The original sends an enter world fail.
    assert_eq!(
        leave(&mut h, 0, PCID, clikey),
        vec![send(
            gamed(),
            &LobbyGameEnterWorldFail {
                tid: 0,
                reason: G::LOBBYGAME_INVALID_PARAMETER
            }
        )]
    );
    assert_eq!(state_of(&h, clikey), Some(CliState::S4_0));
}

#[test]
fn leave_world_req_index_entry_with_no_session_sends_no_such_session() {
    let mut h = daemon();
    let req = WorldPcidReq::LeaveWorld {
        channel: channel(),
        gametid: TID,
        clikey: 0x999,
    };
    let ((), rec) = h.with_cx(|d, cx| d.world_pcid_run(cx, 0x999, WID, PCID, req));
    assert_eq!(rec, vec![leave_fail(TID, G::LOBBYGAME_NO_SUCH_SESSION)]);
}

#[test]
fn leave_world_req_starts_the_job() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    let ok = send(
        gamed(),
        &LobbyGameLeaveWorldOk {
            tid: TID,
            token: shard_key(ShardId(0), 1),
        },
    );
    assert_eq!(leave(&mut h, TID, PCID, clikey), vec![play_end(), ok]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S5_1));
}

#[test]
fn leave_world_req_goes_to_the_next_shard() {
    let mut h0 = shard0();
    let req = GamedPcidReq::World(WorldPcidReq::LeaveWorld {
        channel: channel(),
        gametid: TID,
        clikey: 0x77,
    });
    assert_eq!(
        leave(&mut h0, TID, PCID, 0x77),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::GamedPcid {
                wid: WID,
                pcid: PCID,
                hops: 2,
                req,
            },
        }]
    );
}

// ---- HandleLobbyGame_LogoutNotify ----

fn logout(h: &mut H, pcid: u64, clikey: u64) -> Vec<Rec> {
    packet(h, C::LOBBY_GAME_LOGOUT_NOTIFY_CMD, &qs(&[pcid, clikey]))
}

#[test]
fn logout_notify_fails_do_nothing() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    // Decompose fail.
    let body = qs(&[PCID, clikey]);
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_LOGOUT_NOTIFY_CMD, &body[..body.len() - 1]),
        vec![]
    );
    // No such cli session.
    assert_eq!(logout(&mut h, 0x200, clikey), vec![]);
    // Cli key mismatch.
    assert_eq!(logout(&mut h, PCID, clikey + 1), vec![]);
    // Init job fail: wid 0.
    let req = WorldPcidReq::Logout { clikey };
    let ((), rec) = h.with_cx(|d, cx| d.world_pcid_run(cx, clikey, 0, PCID, req));
    assert_eq!(rec, vec![]);
    assert_eq!(state_of(&h, clikey), Some(CliState::S4_0));
}

#[test]
fn logout_notify_starts_the_job() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    playing(&mut h, clikey);
    let rec = logout(&mut h, PCID, clikey);
    assert_eq!(rec, vec![play_end(), logout_job(&h)]);
    assert_eq!(state_of(&h, clikey), None);
}

#[test]
fn logout_notify_last_shard_with_no_session_does_nothing() {
    let mut h1 = shard1();
    let out = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::GamedPcid {
            wid: WID,
            pcid: PCID,
            hops: 2,
            req: WorldPcidReq::Logout { clikey: 0x77 }.into(),
        },
    });
    assert_eq!(out, vec![]);
}
