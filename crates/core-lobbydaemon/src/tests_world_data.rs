//! Tests of card ld-world-2: the gamed handlers that call `LobbyDB` and then reply (`lobby_game_data_handler`).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions.

use contract::service::{JobRunner, Origin};
use contract::testing::Recorded;
use contract::{Address, Event, ShardId};
use proto::lobby_game::LobbyGameMainPacketCommand as C;
use proto::lobby_game::{
    LobbyGameFailReason as G, LobbyGameTryRegisterGuildFail, LobbyGameTryRegisterGuildOk,
    LobbyGameTryRenameGuildFail, LobbyGameTryRenameGuildOk, LobbyGameUpdateCharacterDataFail,
    LobbyGameUpdateCharacterDataOk,
};

use crate::character_seam::BannedWordFilter;
use crate::game_world::GameWorldRows;
use crate::gamed_channel::GamedChannel;
use crate::lobby_db::{LobbyDbRunner, MemoryLobbyStore};
use crate::lobby_db_call::{DbOut, DbOutcome, GameWorldClusterDb, GameWorldDb, LobbyDbCall};
use crate::lobby_game_data_handler::{
    GUILD_NAME_MAX, GamedDbReply, TryRegisterGuildReq, TryRenameGuildReq, UpdateCharacterDataReq,
    register_check_name_fail_reason, register_db_fail_reason, rename_check_name_fail_reason,
    rename_db_fail_reason,
};
use crate::lobby_game_packet_handler::LOBBYGAME_PACKET_VERSION;
use crate::lobby_game_packet_handler::tests::{WID, accept, daemon, gamed, gconfig, hello_req, peer};
use crate::lobby_game_pcid_handler::GamedPcidReq;
use crate::lobby_game_world_handler::WorldPcidReq;
use crate::lobby_locale::{LanguageType, LobbyLocale};
use crate::lobby_predefine::CliState;
use crate::rule_set::CheckNameResult;
use crate::tests::{H, Rec, feed_packet, in_world, seed, send};
use crate::{Job, LobbyDaemon, Msg};

const TID: u64 = 0x7A;
const PCID: u64 = 0x100;
const GUILD: u64 = 0x5_0000;

fn channel() -> GamedChannel {
    GamedChannel {
        session: gamed(),
        wid: WID,
    }
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Format `s`: the length in units, then the units.
fn wstr(out: &mut Vec<u8>, units: &[u16]) {
    out.extend_from_slice(&i16::try_from(units.len()).unwrap().to_le_bytes());
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
}

fn packet(h: &mut H, cmd: C, body: &[u8]) -> Vec<Rec> {
    h.packet(gamed(), cmd.0, body)
}

/// A Korean locale and an empty word filter: a name of letters passes the check.
fn korean(h: &mut H) {
    let seam = &mut h.service.gamed_seam;
    seam.localeset
        .locales
        .push(LobbyLocale::create_locale(LanguageType::LANGUAGE_KOREAN));
    seam.localeset.languages[usize::try_from(LanguageType::LANGUAGE_KOREAN.0).unwrap()] = true;
    seam.banned_word_filter = Some(BannedWordFilter::default());
}

/// Feeds the result of a gamed database job.
fn done(h: &mut H, reply: GamedDbReply, outcome: DbOutcome) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::GamedDbDone {
            reply: Box::new(reply),
            outcome,
        },
    })
}

fn job(call: LobbyDbCall, reply: GamedDbReply) -> Rec {
    Recorded::Job {
        job: Job::GamedDbReply {
            call,
            reply: Box::new(reply),
        },
    }
}

// ---- the fail code maps ----

#[test]
fn check_name_fail_reasons() {
    let cases = [
        (3, G::LOBBYGAME_INVALID_PARAMETER, G::LOBBYGAME_INVALID_PARAMETER),
        (
            4,
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NOT_ALLOWED_NAME,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_NOT_ALLOWED_GUILD_NAME,
        ),
        (
            11,
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NOT_ALLOWED_NAME,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_NOT_ALLOWED_GUILD_NAME,
        ),
        (
            12,
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_FORBIDDEN_NAME,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_FORBIDDEN_GUILD_NAME,
        ),
        (2, G::LOBBYGAME_SYSTEM_ERROR, G::LOBBYGAME_SYSTEM_ERROR),
        (13, G::LOBBYGAME_SYSTEM_ERROR, G::LOBBYGAME_SYSTEM_ERROR),
    ];
    for (result, register, rename) in cases {
        assert_eq!(
            register_check_name_fail_reason(CheckNameResult(result)),
            register,
            "{result}"
        );
        assert_eq!(
            rename_check_name_fail_reason(CheckNameResult(result)),
            rename,
            "{result}"
        );
    }
}

#[test]
fn db_fail_reasons() {
    let cases = [
        (1, G::LOBBYGAME_DB_ERROR, G::LOBBYGAME_DB_ERROR),
        (
            2,
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NAME_IN_USE,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_USED_GUILD_NAME,
        ),
        (
            3,
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NAME_IN_USE,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_USED_GUILD_NAME,
        ),
        (
            4,
            G::LOBBYGAME_SYSTEM_ERROR,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_IN_TRY_STATE,
        ),
        (0, G::LOBBYGAME_SYSTEM_ERROR, G::LOBBYGAME_SYSTEM_ERROR),
        (5, G::LOBBYGAME_SYSTEM_ERROR, G::LOBBYGAME_SYSTEM_ERROR),
    ];
    for (dbrtn, register, rename) in cases {
        assert_eq!(register_db_fail_reason(dbrtn), register, "{dbrtn}");
        assert_eq!(rename_db_fail_reason(dbrtn), rename, "{dbrtn}");
    }
}

#[test]
fn gamed_db_reply_job_gives_the_result_back() {
    let mut runner = LobbyDbRunner {
        store: MemoryLobbyStore::default(),
    };
    let call = LobbyDbCall::TryRenameGuild {
        guildid: GUILD,
        rename_guild_type: 1,
        new_guildname: w("abc"),
        reuse_limit_duration: 604_800,
    };
    let reply = GamedDbReply::TryRenameGuild(rename_req(1, w("abc")));
    let outcome = call.run(&mut MemoryLobbyStore::default());
    assert_eq!(
        runner.run(Job::GamedDbReply {
            call,
            reply: Box::new(reply.clone()),
        }),
        Some(Msg::GamedDbDone {
            reply: Box::new(reply),
            outcome,
        })
    );
}

// ---- HandleLobbyGame_TryRegisterGuildReq ----

fn register_body(tid: u64, guildtype: i8, name: &[u16]) -> Vec<u8> {
    let mut b = tid.to_le_bytes().to_vec();
    b.extend_from_slice(&guildtype.to_le_bytes());
    wstr(&mut b, name);
    b
}

fn register(h: &mut H, name: &str) -> Vec<Rec> {
    packet(
        h,
        C::LOBBY_GAME_TRY_REGISTER_GUILD_REQ_CMD,
        &register_body(TID, 1, &w(name)),
    )
}

fn register_fail(reason: G) -> Rec {
    send(gamed(), &LobbyGameTryRegisterGuildFail { tid: TID, reason })
}

fn register_req(name: Vec<u16>) -> TryRegisterGuildReq {
    TryRegisterGuildReq {
        channel: channel(),
        gametid: TID,
        guildtype: 1,
        guildname: name,
    }
}

#[test]
fn try_register_guild_req_decompose_fail_does_nothing() {
    let mut h = daemon();
    let cmd = C::LOBBY_GAME_TRY_REGISTER_GUILD_REQ_CMD;
    let body = register_body(TID, 1, &w("abc"));
    assert_eq!(packet(&mut h, cmd, &body[..body.len() - 1]), vec![]);
    // A name of 33 units does not fit the buffer.
    let long = vec![u16::from(b'a'); GUILD_NAME_MAX + 1];
    assert_eq!(packet(&mut h, cmd, &register_body(TID, 1, &long)), vec![]);
}

#[test]
fn try_register_guild_req_not_registered_world_sends_system_error() {
    let mut h = daemon();
    let ch = GamedChannel {
        session: gamed(),
        wid: 1104,
    };
    let body = register_body(TID, 1, &w("abc"));
    let (keep, rec) = h.with_cx(|d, cx| d.handle_lobby_game_try_register_guild_req(cx, ch, &body));
    assert!(keep);
    assert_eq!(rec, vec![register_fail(G::LOBBYGAME_SYSTEM_ERROR)]);
}

#[test]
fn try_register_guild_req_check_name_fails() {
    let mut h = daemon();
    // No locale (production): no language allows the name.
    assert_eq!(
        register(&mut h, "abc"),
        vec![register_fail(
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NOT_ALLOWED_NAME
        )]
    );
    korean(&mut h);
    // No word filter: the check gives a system error.
    h.service.gamed_seam.banned_word_filter = None;
    assert_eq!(
        register(&mut h, "abc"),
        vec![register_fail(G::LOBBYGAME_SYSTEM_ERROR)]
    );
    h.service.gamed_seam.banned_word_filter = Some(BannedWordFilter::default());
    assert_eq!(
        register(&mut h, "ab1"),
        vec![register_fail(
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NOT_ALLOWED_NAME
        )]
    );
    h.service.gamed_seam.banned_word_filter = Some(BannedWordFilter {
        words: vec![w("abc")],
    });
    assert_eq!(
        register(&mut h, "abc"),
        vec![register_fail(
            G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_FORBIDDEN_NAME
        )]
    );
}

#[test]
fn try_register_guild_req_cluster_zero_sends_system_error() {
    let mut c = gconfig();
    c.game_worlds = Some(GameWorldRows {
        clusters: Ok(vec![GameWorldClusterDb {
            cluster_id: 0,
            max_player_count: 10,
            max_waiting_count: 10,
            ..GameWorldClusterDb::default()
        }]),
        worlds: Ok(vec![GameWorldDb {
            wid: WID,
            cluster_id: 0,
            r#use: true,
            ..GameWorldDb::default()
        }]),
    });
    let mut h = H::new(&c);
    korean(&mut h);
    let body = register_body(TID, 1, &w("abc"));
    let (_, rec) = h.with_cx(|d, cx| d.handle_lobby_game_try_register_guild_req(cx, channel(), &body));
    assert_eq!(rec, vec![register_fail(G::LOBBYGAME_SYSTEM_ERROR)]);
}

#[test]
fn try_register_guild_req_calls_the_database() {
    let mut h = daemon();
    korean(&mut h);
    // The name ends at the first zero.
    let mut name = w("abc");
    name.extend_from_slice(&[0, u16::from(b'x')]);
    let body = register_body(TID, 1, &name);
    let call = LobbyDbCall::TryGuildRegistration {
        cluster_id: 1,
        wid: WID,
        guild_type: 1,
        guildname: w("abc"),
    };
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_TRY_REGISTER_GUILD_REQ_CMD, &body),
        vec![job(call, GamedDbReply::TryRegisterGuild(register_req(w("abc"))))]
    );
}

#[test]
fn try_register_guild_done_sends_the_reply() {
    let mut h = daemon();
    let reply = || GamedDbReply::TryRegisterGuild(register_req(w("abc")));
    assert_eq!(
        done(&mut h, reply(), Ok(DbOut::Id(GUILD))),
        vec![send(
            gamed(),
            &LobbyGameTryRegisterGuildOk {
                tid: TID,
                guildid: GUILD
            }
        )]
    );
    // Another value gives the start value 0.
    assert_eq!(
        done(&mut h, reply(), Ok(DbOut::None)),
        vec![send(
            gamed(),
            &LobbyGameTryRegisterGuildOk { tid: TID, guildid: 0 }
        )]
    );
    assert_eq!(
        done(&mut h, reply(), Err(2)),
        vec![register_fail(G::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NAME_IN_USE)]
    );
}

// ---- HandleLobbyGame_TryRenameGuildReq ----

fn rename_body(tid: u64, guild_id: u64, kind: i8, name: &[u16]) -> Vec<u8> {
    let mut b = tid.to_le_bytes().to_vec();
    b.extend_from_slice(&guild_id.to_le_bytes());
    b.extend_from_slice(&kind.to_le_bytes());
    wstr(&mut b, name);
    b
}

fn rename(h: &mut H, guild_id: u64, name: &str) -> Vec<Rec> {
    packet(
        h,
        C::LOBBY_GAME_TRY_RENAME_GUILD_REQ_CMD,
        &rename_body(TID, guild_id, 2, &w(name)),
    )
}

fn rename_fail(guild_id: u64, fail_reason: G) -> Rec {
    send(
        gamed(),
        &LobbyGameTryRenameGuildFail {
            tid: TID,
            guild_id,
            rename_guild_type: 2,
            fail_reason,
        },
    )
}

fn rename_req(guild_id: u64, name: Vec<u16>) -> TryRenameGuildReq {
    TryRenameGuildReq {
        channel: channel(),
        tid: TID,
        guild_id,
        rename_guild_type: 2,
        new_guild_name: name,
    }
}

#[test]
fn try_rename_guild_req_fails() {
    let mut h = daemon();
    let body = rename_body(TID, GUILD, 2, &w("abc"));
    assert_eq!(
        packet(
            &mut h,
            C::LOBBY_GAME_TRY_RENAME_GUILD_REQ_CMD,
            &body[..body.len() - 1]
        ),
        vec![]
    );
    // Check name fail: no word filter.
    korean(&mut h);
    h.service.gamed_seam.banned_word_filter = None;
    assert_eq!(
        rename(&mut h, GUILD, "abc"),
        vec![rename_fail(GUILD, G::LOBBYGAME_SYSTEM_ERROR)]
    );
    h.service.gamed_seam.banned_word_filter = Some(BannedWordFilter::default());
    assert_eq!(
        rename(&mut h, GUILD, "ab1"),
        vec![rename_fail(
            GUILD,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_NOT_ALLOWED_GUILD_NAME
        )]
    );
    // The inlined parameter check: guild id 0.
    assert_eq!(
        rename(&mut h, 0, "abc"),
        vec![rename_fail(0, G::LOBBYGAME_SYSTEM_ERROR)]
    );
}

#[test]
fn try_rename_guild_req_calls_the_database() {
    let mut h = daemon();
    korean(&mut h);
    let call = LobbyDbCall::TryRenameGuild {
        guildid: GUILD,
        rename_guild_type: 2,
        new_guildname: w("abc"),
        reuse_limit_duration: 604_800,
    };
    assert_eq!(
        rename(&mut h, GUILD, "abc"),
        vec![job(
            call,
            GamedDbReply::TryRenameGuild(rename_req(GUILD, w("abc")))
        )]
    );
}

#[test]
fn try_rename_guild_done_sends_the_reply() {
    let mut h = daemon();
    let reply = || GamedDbReply::TryRenameGuild(rename_req(GUILD, w("abc")));
    assert_eq!(
        done(&mut h, reply(), Ok(DbOut::Id(0x99))),
        vec![send(
            gamed(),
            &LobbyGameTryRenameGuildOk {
                tid: TID,
                guild_id: GUILD,
                rename_guild_type: 2,
                renamekey: 0x99,
            }
        )]
    );
    assert_eq!(
        done(&mut h, reply(), Err(4)),
        vec![rename_fail(
            GUILD,
            G::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_IN_TRY_STATE
        )]
    );
}

// ---- HandleLobbyGame_UpdateCharacterDataReq ----

fn data_body(pcid: u64, clikey: u64, level: i16, showcase: &[u8]) -> Vec<u8> {
    let mut b: Vec<u8> = [TID, pcid, clikey].iter().flat_map(|v| v.to_le_bytes()).collect();
    b.extend_from_slice(&level.to_le_bytes());
    b.extend_from_slice(&i16::try_from(showcase.len()).unwrap().to_le_bytes());
    b.extend_from_slice(showcase);
    b
}

fn update(h: &mut H, pcid: u64, clikey: u64, level: i16) -> Vec<Rec> {
    packet(
        h,
        C::LOBBY_GAME_UPDATE_CHARACTER_DATA_REQ_CMD,
        &data_body(pcid, clikey, level, &[7, 8]),
    )
}

fn data_fail(reason: G) -> Rec {
    send(gamed(), &LobbyGameUpdateCharacterDataFail { tid: TID, reason })
}

fn data_req(clikey: u64, level: i16) -> UpdateCharacterDataReq {
    UpdateCharacterDataReq {
        channel: channel(),
        gametid: TID,
        pcid: PCID,
        clikey,
        level,
        showcase: vec![7, 8],
    }
}

fn data_reply(clikey: u64) -> GamedDbReply {
    GamedDbReply::UpdateCharacterData {
        found: clikey,
        req: data_req(clikey, 30),
    }
}

#[test]
fn update_character_data_req_fails() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let cmd = C::LOBBY_GAME_UPDATE_CHARACTER_DATA_REQ_CMD;
    let body = data_body(PCID, clikey, 30, &[7, 8]);
    assert_eq!(packet(&mut h, cmd, &body[..body.len() - 1]), vec![]);
    assert_eq!(
        packet(&mut h, cmd, &data_body(PCID, clikey, 30, &[0; 513])),
        vec![]
    );
    // No such cli session: another pc-id.
    assert_eq!(
        update(&mut h, 0x200, clikey, 30),
        vec![data_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    assert_eq!(
        update(&mut h, PCID, clikey + 1, 30),
        vec![data_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Update fail: invalid parameter gives a system error.
    assert_eq!(
        update(&mut h, PCID, clikey, 0),
        vec![data_fail(G::LOBBYGAME_SYSTEM_ERROR)]
    );
    // Update fail: no such character.
    h.service
        .clisessions
        .sessions
        .get_mut(&clikey)
        .unwrap()
        .characters
        .clear();
    assert_eq!(
        update(&mut h, PCID, clikey, 30),
        vec![data_fail(
            G::LOBBYGAME_UPDATECHARACTERDATAFAILREASON_NO_SUCH_CHARACTER
        )]
    );
}

#[test]
fn update_character_data_req_calls_the_database() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let job_id = h.service.select_cli_session(clikey).unwrap().characters[0].db.job;
    let call = LobbyDbCall::UpdateCharacterData {
        pcid: PCID,
        job: job_id,
        level: 30,
        showcase: vec![7, 8],
    };
    assert_eq!(
        update(&mut h, PCID, clikey, 30),
        vec![job(call, data_reply(clikey))]
    );
}

#[test]
fn update_character_data_done_sends_the_reply() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(
        done(&mut h, data_reply(clikey), Ok(DbOut::None)),
        vec![send(gamed(), &LobbyGameUpdateCharacterDataOk { tid: TID })]
    );
    let pc = &h.service.select_cli_session(clikey).unwrap().characters[0];
    assert_eq!(pc.db.level, 30);
    // A db fail gives LOBERR_DB_FAIL, then a system error.
    assert_eq!(
        done(&mut h, data_reply(clikey), Err(5)),
        vec![data_fail(G::LOBBYGAME_SYSTEM_ERROR)]
    );
    // The character went during the call.
    h.service
        .clisessions
        .sessions
        .get_mut(&clikey)
        .unwrap()
        .characters
        .clear();
    assert_eq!(
        done(&mut h, data_reply(clikey), Ok(DbOut::None)),
        vec![data_fail(
            G::LOBBYGAME_UPDATECHARACTERDATAFAILREASON_NO_SUCH_CHARACTER
        )]
    );
    // The session went during the call.
    assert_eq!(
        done(&mut h, data_reply(0x999), Ok(DbOut::None)),
        vec![data_fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
}

#[test]
fn update_character_data_req_goes_to_the_next_shard() {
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
    let req = GamedPcidReq::World(WorldPcidReq::UpdateCharacterData(data_req(0x77, 30)));
    assert_eq!(
        update(&mut h0, PCID, 0x77, 30),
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
fn update_character_data_index_entry_with_no_session_sends_no_such_session() {
    let mut h = daemon();
    let req = WorldPcidReq::UpdateCharacterData(data_req(0x999, 30));
    let ((), rec) = h.with_cx(|d: &mut LobbyDaemon, cx| d.world_pcid_run(cx, 0x999, WID, PCID, req));
    assert_eq!(rec, vec![data_fail(G::LOBBYGAME_NO_SUCH_SESSION)]);
}
