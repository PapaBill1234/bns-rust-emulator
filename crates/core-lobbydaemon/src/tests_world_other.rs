//! Tests of card ld-world-2: the gamed handlers that end with an NP request, a log or a job that has no Rust body
//! (`lobby_game_other_handler`).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions. The NP frame bytes come from
//! the fake STS codec, so the tests compare the NP request bodies ([`sent`]) and the count of NP frames.

use bloodlib::string_util::Id128;
use contract::service::Origin;
use contract::testing::{Recorded, session};
use contract::{Address, Event, ShardId};
use proto::lobby_game::LobbyGameMainPacketCommand as C;
use proto::lobby_game::{
    LobbyGameFailReason as G, LobbyGameNpPresenceKickNotify, LobbyGameUpdateJumpingCharacterStateFail,
    LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail,
};
use shared::np_channel2::ECommand;

use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::{DbOut, DbOutcome, LobbyDbCall};
use crate::lobby_game_data_handler::GamedDbReply;
use crate::lobby_game_other_handler::{JumpingReq, OtherPcidReq, UpdateLevelReq, var_str, wtoi};
use crate::lobby_game_packet_handler::LOBBYGAME_PACKET_VERSION;
use crate::lobby_game_packet_handler::tests::{WID, accept, daemon, gamed, gconfig, hello_req, peer};
use crate::lobby_game_pcid_handler::GamedPcidReq;
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{self as np, FriendMessageField, NpRequestBody};
use crate::tests::{H, Rec, feed_packet, in_world, seed, send};
use crate::tests_np::{NP_LINK, np_config, sent};
use crate::{Config, Job, LobbyDaemon, Msg};
use contract::Reader;

const TID: u64 = 0x7A;
const PCID: u64 = 0x100;

fn app() -> Id128 {
    Id128::from_halves(0xA, 1)
}

fn client_app() -> Id128 {
    Id128::from_halves(0xC, 1)
}

fn channel() -> GamedChannel {
    GamedChannel {
        session: gamed(),
        wid: WID,
    }
}

/// A daemon with a connected NP channel and one gamed that did its hello. The seam has two app ids, the friend
/// message flag and one recipient.
fn np_daemon() -> H {
    let cfg = Config {
        np: np_config(false).np,
        ..gconfig()
    };
    let mut h = H::new(&cfg);
    let _ = h.feed(Event::Connected {
        session: session(50),
        link: NP_LINK,
        first: true,
    });
    let _ = accept(&mut h, gamed(), peer());
    let _ = feed_packet(&mut h, gamed(), &hello_req(1, WID, LOBBYGAME_PACKET_VERSION));
    let _ = sent();
    let seam = &mut h.service.gamed_seam;
    seam.np_app_id = app();
    seam.np_client_app_id = client_app();
    seam.enable_friend_message_notification = true;
    seam.friend_message_recipient_app_ids = vec![app()];
    h
}

fn user(h: &H, clikey: u64) -> Id128 {
    h.service.select_cli_session(clikey).unwrap().acb.id
}

/// Removes the NP frames from `rec`. Gives the count of NP frames and the other actions.
fn split_np(rec: Vec<Rec>) -> (usize, Vec<Rec>) {
    let (np, rest): (Vec<Rec>, Vec<Rec>) = rec
        .into_iter()
        .partition(|r| matches!(r, Recorded::Send { session: s, .. } if *s == session(50)));
    (np.len(), rest)
}

/// The NP request bodies with their command.
fn np_bodies() -> Vec<(ECommand, Option<NpRequestBody>)> {
    sent().into_iter().map(|s| (s.0, s.3)).collect()
}

fn packet(h: &mut H, cmd: C, body: &[u8]) -> Vec<Rec> {
    h.packet(gamed(), cmd.0, body)
}

/// Format `s` with the length field `len`.
fn var(out: &mut Vec<u8>, len: i16, s: &str) {
    out.extend_from_slice(&len.to_le_bytes());
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
}

/// Format `s` with its length.
fn wstr(out: &mut Vec<u8>, s: &str) {
    var(out, i16::try_from(s.encode_utf16().count()).unwrap(), s);
}

fn field(key: &str, value: &str) -> FriendMessageField {
    FriendMessageField {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

/// Format `hqCss;`: the pc-id, the count and the pairs.
fn app_data_body(pcid: u64, pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut b = pcid.to_le_bytes().to_vec();
    b.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (k, v) in pairs {
        wstr(&mut b, k);
        wstr(&mut b, v);
    }
    b
}

/// Format `hqsCss;`: the pc-id, the message name, the count and the pairs.
fn friend_body(pcid: u64, name: &str, pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut b = pcid.to_le_bytes().to_vec();
    wstr(&mut b, name);
    b.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (k, v) in pairs {
        wstr(&mut b, k);
        wstr(&mut b, v);
    }
    b
}

fn kick_body(pcid: u64, target: i8, force: i8) -> Vec<u8> {
    let mut b = pcid.to_le_bytes().to_vec();
    b.extend_from_slice(&target.to_le_bytes());
    b.extend_from_slice(&force.to_le_bytes());
    b
}

fn jumping_body(pcid: u64, clikey: u64) -> Vec<u8> {
    [TID, pcid, clikey].iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn var_str_follows_the_cpp_byte_size() {
    let mut b = Vec::new();
    var(&mut b, 2, "ab");
    assert_eq!(var_str(&mut Reader::new(&b)), Some((2, vec![0x61, 0x62])));
    // Too short.
    assert_eq!(var_str(&mut Reader::new(&b[..4])), None);
    assert_eq!(var_str(&mut Reader::new(&[1])), None);
    // -1 gives the byte size -2: refused.
    assert_eq!(var_str(&mut Reader::new(&(-1i16).to_le_bytes())), None);
    // -32768 gives the byte size 0: accepted.
    assert_eq!(
        var_str(&mut Reader::new(&i16::MIN.to_le_bytes())),
        Some((i16::MIN, vec![]))
    );
    // -32767 gives the byte size 2.
    let mut b = (-32767i16).to_le_bytes().to_vec();
    b.extend_from_slice(&[0x41, 0]);
    assert_eq!(var_str(&mut Reader::new(&b)), Some((-32767, vec![0x41])));
}

#[test]
fn wtoi_reads_a_decimal_prefix() {
    assert_eq!(wtoi("42"), 42);
    assert_eq!(wtoi("  -7x"), -7);
    assert_eq!(wtoi("+9"), 9);
    assert_eq!(wtoi("x1"), 0);
    assert_eq!(wtoi(""), 0);
    assert_eq!(wtoi("99999999999"), i32::MAX);
    assert_eq!(wtoi("-99999999999"), i32::MIN);
}

#[test]
fn np_presence_kick_req_fails() {
    let mut h = np_daemon();
    let cmd = C::LOBBY_GAME_NP_PRESENCE_KICK_REQ_CMD;
    // Decompose fail.
    assert_eq!(packet(&mut h, cmd, &kick_body(PCID, 0, 0)[..9]), vec![]);
    // No session.
    assert_eq!(packet(&mut h, cmd, &kick_body(PCID, 0, 0)), vec![]);
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    // Unknown target app.
    assert_eq!(packet(&mut h, cmd, &kick_body(PCID, 2, 0)), vec![]);
    assert_eq!(np_bodies(), vec![]);
    // NP not available.
    let mut h = daemon();
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(packet(&mut h, cmd, &kick_body(PCID, 0, 0)), vec![]);
    assert_eq!(np_bodies(), vec![]);
}

#[test]
fn np_presence_kick_req_sends_the_kick_and_the_notify() {
    let mut h = np_daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let user_id = user(&h, clikey);
    let cmd = C::LOBBY_GAME_NP_PRESENCE_KICK_REQ_CMD;
    for (target, force, app_id, forced) in [
        (0, 1, client_app(), true),
        (1, 0, app(), false),
        (1, 2, app(), false),
    ] {
        let (frames, rest) = split_np(packet(&mut h, cmd, &kick_body(PCID, target, force)));
        assert_eq!(frames, 1);
        assert_eq!(
            rest,
            vec![send(
                gamed(),
                &LobbyGameNpPresenceKickNotify {
                    pcdbid: PCID,
                    target_app: target,
                    force,
                }
            )]
        );
        assert_eq!(
            np_bodies(),
            vec![(
                np::SRV_PRES_KICK,
                Some(NpRequestBody::PresenceKick {
                    user_id,
                    app_id,
                    force: forced,
                })
            )]
        );
    }
}

fn upgrade_fail(reason: G) -> Rec {
    send(
        gamed(),
        &LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail { tid: TID, reason },
    )
}

fn update_fail(reason: G) -> Rec {
    send(
        gamed(),
        &LobbyGameUpdateJumpingCharacterStateFail { tid: TID, reason },
    )
}

#[test]
fn jumping_character_state_reqs() {
    let mut h = daemon();
    let upgrade = C::LOBBY_GAME_UPGRADE_JUMPING_CHARACTER_STATE_WITH_CREATION_QUOTA_REQ_CMD;
    let update = C::LOBBY_GAME_UPDATE_JUMPING_CHARACTER_STATE_REQ_CMD;
    // Decompose fail.
    assert_eq!(packet(&mut h, upgrade, &jumping_body(PCID, 1)[..23]), vec![]);
    assert_eq!(packet(&mut h, update, &jumping_body(PCID, 1)[..23]), vec![]);
    // No such cli session.
    assert_eq!(
        packet(&mut h, upgrade, &jumping_body(PCID, 1)),
        vec![upgrade_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    assert_eq!(
        packet(&mut h, update, &jumping_body(PCID, 1)),
        vec![update_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    // Cli key mismatch.
    assert_eq!(
        packet(&mut h, upgrade, &jumping_body(PCID, clikey + 1)),
        vec![upgrade_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    assert_eq!(
        packet(&mut h, update, &jumping_body(PCID, clikey + 1)),
        vec![update_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Ok: the job is a stub in the lift, so no action.
    assert_eq!(packet(&mut h, upgrade, &jumping_body(PCID, clikey)), vec![]);
    assert_eq!(packet(&mut h, update, &jumping_body(PCID, clikey)), vec![]);
}

#[test]
fn jumping_req_goes_to_the_shard_of_the_pcid() {
    let mut h0 = H::with_shard(
        &gconfig(),
        contract::ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h0.feed(Event::Start);
    let _ = accept(&mut h0, gamed(), peer());
    let _ = feed_packet(&mut h0, gamed(), &hello_req(1, WID, LOBBYGAME_PACKET_VERSION));
    let req = GamedPcidReq::Other(OtherPcidReq::Jumping(JumpingReq {
        channel: channel(),
        gamed_tid: TID,
        pcid: PCID,
        clikey: 5,
        consume_creation_quota: false,
    }));
    assert_eq!(
        packet(
            &mut h0,
            C::LOBBY_GAME_UPDATE_JUMPING_CHARACTER_STATE_REQ_CMD,
            &jumping_body(PCID, 5)
        ),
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

#[test]
fn index_entry_with_no_session() {
    let mut h = np_daemon();
    let jumping = |consume| {
        OtherPcidReq::Jumping(JumpingReq {
            channel: channel(),
            gamed_tid: TID,
            pcid: PCID,
            clikey: 5,
            consume_creation_quota: consume,
        })
    };
    let cases = [
        (jumping(true), vec![upgrade_fail(G::LOBBYGAME_NO_SUCH_SESSION)]),
        (jumping(false), vec![update_fail(G::LOBBYGAME_NO_SUCH_SESSION)]),
        (
            OtherPcidReq::NpPresenceKick {
                channel: channel(),
                target_app: 0,
                force: 0,
            },
            vec![],
        ),
        (OtherPcidReq::SetAppData { fields: vec![] }, vec![]),
        (
            OtherPcidReq::FriendMessage {
                message_name: "m".to_owned(),
                contents: vec![],
            },
            vec![],
        ),
    ];
    for (req, expected) in cases {
        let ((), rec) = h.with_cx(|d: &mut LobbyDaemon, cx| d.other_pcid_run(cx, 0x999, WID, PCID, req));
        assert_eq!(rec, expected);
    }
    assert_eq!(np_bodies(), vec![]);
}

#[test]
fn set_app_data_notify_fails() {
    let mut h = np_daemon();
    let cmd = C::LOBBY_GAME_SET_APP_DATA_NOTIFY_CMD;
    // Decompose pc-id fail.
    assert_eq!(packet(&mut h, cmd, &[1, 2, 3]), vec![]);
    // Field fails: no key, no value, key length 0, value length -1.
    let mut b = PCID.to_le_bytes().to_vec();
    b.extend_from_slice(&1u16.to_le_bytes());
    assert_eq!(packet(&mut h, cmd, &b), vec![]);
    let mut nv = b.clone();
    wstr(&mut nv, "k");
    assert_eq!(packet(&mut h, cmd, &nv), vec![]);
    let mut k0 = b.clone();
    var(&mut k0, 0, "");
    wstr(&mut k0, "v");
    assert_eq!(packet(&mut h, cmd, &k0), vec![]);
    let mut v_neg = b.clone();
    wstr(&mut v_neg, "k");
    var(&mut v_neg, i16::MIN, "");
    assert_eq!(packet(&mut h, cmd, &v_neg), vec![]);
    // No session.
    assert_eq!(packet(&mut h, cmd, &app_data_body(PCID, &[("k", "v")])), vec![]);
    assert_eq!(np_bodies(), vec![]);
    // Configuration disabled.
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    h.service.gamed_seam.enable_friend_message_notification = false;
    assert_eq!(packet(&mut h, cmd, &app_data_body(PCID, &[("k", "v")])), vec![]);
    assert_eq!(np_bodies(), vec![]);
    // NP not available.
    let mut h = daemon();
    h.service.gamed_seam.enable_friend_message_notification = true;
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(packet(&mut h, cmd, &app_data_body(PCID, &[("k", "v")])), vec![]);
    assert_eq!(np_bodies(), vec![]);
}

#[test]
fn set_app_data_notify_sends_the_app_data() {
    let mut h = np_daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let user_id = user(&h, clikey);
    let cmd = C::LOBBY_GAME_SET_APP_DATA_NOTIFY_CMD;
    // The key is multibyte: a character that is not ASCII is '?'. The value stops at the first zero.
    let (frames, rest) = split_np(packet(
        &mut h,
        cmd,
        &app_data_body(PCID, &[("k\u{AC00}", "v\0w"), ("a", "")]),
    ));
    assert_eq!((frames, rest), (1, vec![]));
    assert_eq!(
        np_bodies(),
        vec![(
            np::SRV_PRES_SET_APP_DATA,
            Some(NpRequestBody::PresenceSetAppData {
                user_id,
                app_id: app(),
                fields: vec![field("k?", "v"), field("a", "")],
            })
        )]
    );
    // No field.
    let (frames, rest) = split_np(packet(&mut h, cmd, &app_data_body(PCID, &[])));
    assert_eq!((frames, rest), (1, vec![]));
    assert_eq!(
        np_bodies(),
        vec![(
            np::SRV_PRES_SET_APP_DATA,
            Some(NpRequestBody::PresenceSetAppData {
                user_id,
                app_id: app(),
                fields: vec![],
            })
        )]
    );
}

#[test]
fn friend_message_notify_fails() {
    let mut h = np_daemon();
    let cmd = C::LOBBY_GAME_FRIEND_MESSAGE_NOTIFY_CMD;
    // Decompose pc-id fail.
    assert_eq!(packet(&mut h, cmd, &[1]), vec![]);
    let pc = PCID.to_le_bytes().to_vec();
    // Message name fails: no name, length 0.
    assert_eq!(packet(&mut h, cmd, &pc), vec![]);
    let mut n0 = pc.clone();
    var(&mut n0, 0, "");
    assert_eq!(packet(&mut h, cmd, &n0), vec![]);
    // Field fails: no key, no value, key length 0, value length below 0.
    let mut b = pc.clone();
    wstr(&mut b, "m");
    b.extend_from_slice(&1u16.to_le_bytes());
    assert_eq!(packet(&mut h, cmd, &b), vec![]);
    let mut nv = b.clone();
    wstr(&mut nv, "k");
    assert_eq!(packet(&mut h, cmd, &nv), vec![]);
    let mut k0 = b.clone();
    var(&mut k0, 0, "");
    wstr(&mut k0, "v");
    assert_eq!(packet(&mut h, cmd, &k0), vec![]);
    let mut v_neg = b;
    wstr(&mut v_neg, "k");
    var(&mut v_neg, i16::MIN, "");
    assert_eq!(packet(&mut h, cmd, &v_neg), vec![]);
    // No session.
    assert_eq!(packet(&mut h, cmd, &friend_body(PCID, "m", &[])), vec![]);
    assert_eq!(np_bodies(), vec![]);
    // Configuration disabled.
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    h.service.gamed_seam.enable_friend_message_notification = false;
    assert_eq!(packet(&mut h, cmd, &friend_body(PCID, "m", &[])), vec![]);
    assert_eq!(np_bodies(), vec![]);
    // NP not available.
    let mut h = daemon();
    h.service.gamed_seam.enable_friend_message_notification = true;
    let _clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(packet(&mut h, cmd, &friend_body(PCID, "m", &[])), vec![]);
    assert_eq!(np_bodies(), vec![]);
}

fn friend_np(
    user_id: Id128,
    name: &str,
    contents: Vec<FriendMessageField>,
) -> (ECommand, Option<NpRequestBody>) {
    (
        np::SRV_FRIEND_SEND_MESSAGE,
        Some(NpRequestBody::FriendSendMessage {
            user_id,
            app_ids: vec![app()],
            scope: Some("all".to_owned()),
            scope_id: None,
            message_name: Some(name.to_owned()),
            contents,
        }),
    )
}

fn level_job(clikey: u64, level: i16, value: &str) -> Rec {
    Recorded::Job {
        job: Job::GamedDbReply {
            call: LobbyDbCall::UpdateCharacterLevel { pcid: PCID, level },
            reply: Box::new(GamedDbReply::UpdateCharacterLevel {
                found: clikey,
                req: level_req(level, value),
            }),
        },
    }
}

fn level_req(level: i16, value: &str) -> UpdateLevelReq {
    UpdateLevelReq {
        channel_id: WID,
        pcid: PCID,
        level,
        value: value.to_owned(),
        message_name: "levelup".to_owned(),
    }
}

#[test]
fn friend_message_notify_sends_the_message() {
    let mut h = np_daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let user_id = user(&h, clikey);
    let cmd = C::LOBBY_GAME_FRIEND_MESSAGE_NOTIFY_CMD;
    let (frames, rest) = split_np(packet(
        &mut h,
        cmd,
        &friend_body(PCID, "m\0x", &[("level", "1.20")]),
    ));
    assert_eq!((frames, rest), (1, vec![]));
    assert_eq!(
        np_bodies(),
        vec![friend_np(user_id, "m", vec![field("level", "1.20")])]
    );
}

#[test]
fn friend_message_levelup_updates_the_level() {
    let mut h = np_daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let user_id = user(&h, clikey);
    let cmd = C::LOBBY_GAME_FRIEND_MESSAGE_NOTIFY_CMD;
    let pairs = [
        ("level", "12"),        // Too short.
        ("level", "123"),       // No dot.
        ("level", "12."),       // No digit after the dot.
        ("other", "1.5"),       // Not the level key.
        ("level", "1.0"),       // Level 0: invalid parameter, no job.
        ("level", "1.2.70000"), // The last dot. 70000 as a short is 4464.
        ("level", "a.33"),
    ];
    let (frames, rest) = split_np(packet(&mut h, cmd, &friend_body(PCID, "levelup", &pairs)));
    assert_eq!(frames, 1);
    assert_eq!(
        rest,
        vec![
            level_job(clikey, 4464, "1.2.70000"),
            level_job(clikey, 33, "a.33")
        ]
    );
    let contents = pairs.iter().map(|(k, v)| field(k, v)).collect();
    assert_eq!(np_bodies(), vec![friend_np(user_id, "levelup", contents)]);
    // No character: no job, the NP message goes.
    h.service
        .clisessions
        .sessions
        .get_mut(&clikey)
        .unwrap()
        .characters
        .clear();
    let (frames, rest) = split_np(packet(
        &mut h,
        cmd,
        &friend_body(PCID, "levelup", &[("level", "a.33")]),
    ));
    assert_eq!((frames, rest), (1, vec![]));
    assert_eq!(
        np_bodies(),
        vec![friend_np(user_id, "levelup", vec![field("level", "a.33")])]
    );
}

fn level_done(h: &mut H, found: u64, outcome: DbOutcome) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::GamedDbDone {
            reply: Box::new(GamedDbReply::UpdateCharacterLevel {
                found,
                req: level_req(33, "a.33"),
            }),
            outcome,
        },
    })
}

#[test]
fn update_character_level_done_sets_the_level() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(level_done(&mut h, clikey, Ok(DbOut::None)), vec![]);
    let pc = &h.service.select_cli_session(clikey).unwrap().characters[0];
    assert_eq!(pc.db.level, 33);
    // A db fail and a missing session give only a log.
    assert_eq!(level_done(&mut h, clikey, Err(5)), vec![]);
    assert_eq!(level_done(&mut h, 0x999, Ok(DbOut::None)), vec![]);
}
