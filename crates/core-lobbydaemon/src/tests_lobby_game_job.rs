//! The tests of card ld-world: the gamed handlers that give a response to a waiting job
//! (`lobby_game_job_handler`).

use contract::service::Origin;
use contract::testing::Recorded;
use contract::{Address, Event, ShardId, ShardInfo};
use proto::lobby_game::LobbyGameMainPacketCommand as C;
use proto::lobby_game::{LobbyGameFailReason, LobbyGameStartChargeFail, LobbyGameStopChargeFail};

use crate::create_character_job::CreateCharacterOkParam;
use crate::delete_character_job::DeleteCharacterOkParam;
use crate::gamed_channel_stub::take_sent;
use crate::lobby_db::{LobbyDbRunner, MemoryLobbyStore};
use crate::lobby_db_call::LobbyDbCall;
use crate::lobby_game_guild_handler::GamedDbLog;
use crate::lobby_game_job_handler::{GamedAck, TASK_CHANGE_SEX_FAIL, job_handler};
use crate::lobby_game_packet_handler::LOBBYGAME_PACKET_VERSION;
use crate::lobby_game_packet_handler::tests::{WID, accept, daemon, gamed, gconfig, hello_req, peer};
use crate::lobby_game_pcid_handler::GamedPcidReq;
use crate::lobby_job::{TaskParam, shard_key};
use crate::lobby_predefine::CliState;
use crate::tests::{H, Rec, feed_packet, in_world, seed, send};
use crate::tests_np::waiting_job;
use crate::{Job, Msg};

const TID: u64 = 0x55;

fn body(tid: u64, rest: &[u8]) -> Vec<u8> {
    let mut b = tid.to_le_bytes().to_vec();
    b.extend_from_slice(rest);
    b
}

fn blob(data: &[u8]) -> Vec<u8> {
    let mut b = u16::try_from(data.len()).unwrap_or(0).to_le_bytes().to_vec();
    b.extend_from_slice(data);
    b
}

fn packet(h: &mut H, cmd: C, body: &[u8]) -> Vec<Rec> {
    h.packet(gamed(), cmd.0, body)
}

/// The 16 commands of the module, with a valid body for each.
fn commands() -> Vec<(C, Vec<u8>)> {
    let reason = 3i16.to_le_bytes();
    let showcase = blob(&[1, 2, 3]);
    let mut create = Vec::new();
    create.extend_from_slice(&4i16.to_le_bytes());
    create.extend_from_slice(&5i16.to_le_bytes());
    create.extend_from_slice(&blob(&[6, 7]));
    vec![
        (C::LOBBY_GAME_KICK_OK_CMD, vec![]),
        (C::LOBBY_GAME_KICK_FAIL_CMD, reason.to_vec()),
        (C::LOBBY_GAME_CREATE_CHARACTER_OK_CMD, create),
        (C::LOBBY_GAME_CREATE_CHARACTER_FAIL_CMD, reason.to_vec()),
        (C::LOBBY_GAME_DELETE_CHARACTER_OK_CMD, 9i16.to_le_bytes().to_vec()),
        (C::LOBBY_GAME_DELETE_CHARACTER_FAIL_CMD, reason.to_vec()),
        (C::LOBBY_GAME_RESTORE_CHARACTER_OK_CMD, vec![]),
        (C::LOBBY_GAME_RESTORE_CHARACTER_FAIL_CMD, reason.to_vec()),
        (C::LOBBY_GAME_CHANGE_CHARACTER_APPEARANCE_OK_CMD, showcase.clone()),
        (
            C::LOBBY_GAME_CHANGE_CHARACTER_APPEARANCE_FAIL_CMD,
            reason.to_vec(),
        ),
        (C::LOBBY_GAME_CHANGE_CHARACTER_SEX_OK_CMD, showcase.clone()),
        (C::LOBBY_GAME_CHANGE_CHARACTER_SEX_FAIL_CMD, reason.to_vec()),
        (C::LOBBY_GAME_CHANGE_CHARACTER_RACE_OK_CMD, showcase),
        (C::LOBBY_GAME_CHANGE_CHARACTER_RACE_FAIL_CMD, reason.to_vec()),
        (
            C::LOBBY_GAME_RENAME_CHARACTER_OK_CMD,
            0x77u64.to_le_bytes().to_vec(),
        ),
        (C::LOBBY_GAME_RENAME_CHARACTER_FAIL_CMD, reason.to_vec()),
    ]
}

#[test]
fn job_handler_knows_the_16_commands() {
    for (cmd, _) in commands() {
        assert!(job_handler(cmd.0).is_some(), "{cmd:?}");
    }
    assert!(job_handler(C::LOBBY_GAME_HELLO_REQ_CMD.0).is_none());
    assert!(job_handler(C::LOBBY_GAME_KICK_REQ_CMD.0).is_none());
}

#[test]
fn no_job_keeps_the_session() {
    for (cmd, rest) in commands() {
        let mut h = daemon();
        assert!(packet(&mut h, cmd, &body(TID, &rest)).is_empty(), "{cmd:?}");
        assert!(h.service.is_gamed_session(gamed()));
    }
}

#[test]
fn decompose_fail_keeps_the_session() {
    for (cmd, rest) in commands() {
        let mut h = daemon();
        // A short tid.
        assert!(packet(&mut h, cmd, &[1, 2, 3]).is_empty(), "{cmd:?}");
        // A short field after the tid.
        if !rest.is_empty() {
            assert!(packet(&mut h, cmd, &body(TID, &rest[..1])).is_empty(), "{cmd:?}");
        }
        assert!(h.service.is_gamed_session(gamed()));
    }
}

#[test]
fn each_handler_reaches_the_waiting_job() {
    for (cmd, rest) in commands() {
        let mut h = daemon();
        let jobid = waiting_job(&mut h);
        let waiting = h.service.waiting_jobs();
        let _ = packet(&mut h, cmd, &body(jobid, &rest));
        if cmd == C::LOBBY_GAME_KICK_OK_CMD || cmd == C::LOBBY_GAME_KICK_FAIL_CMD {
            // The kick job knows tasks 114 and 115.
            continue;
        }
        // The kick job does not know the task: it ends.
        assert_eq!(h.service.waiting_jobs(), waiting - 1, "{cmd:?}");
    }
}

#[test]
fn create_character_ok_showcase_over_512_is_a_decompose_fail() {
    let mut h = daemon();
    let jobid = waiting_job(&mut h);
    let waiting = h.service.waiting_jobs();
    let mut rest = vec![4, 0, 5, 0];
    rest.extend_from_slice(&blob(&[0; 513]));
    assert!(packet(&mut h, C::LOBBY_GAME_CREATE_CHARACTER_OK_CMD, &body(jobid, &rest)).is_empty());
    assert_eq!(h.service.waiting_jobs(), waiting);
    let mut rest = vec![4, 0, 5, 0];
    rest.extend_from_slice(&blob(&[0; 512]));
    let _ = packet(&mut h, C::LOBBY_GAME_CREATE_CHARACTER_OK_CMD, &body(jobid, &rest));
    assert_eq!(h.service.waiting_jobs(), waiting - 1);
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
    assert!(h.service.is_gamed_session(gamed()));
    h
}

#[test]
fn response_goes_to_the_owner_shard() {
    let mut h0 = shard0();
    let tid = shard_key(ShardId(1), 9);
    let expect = Msg::GamedExecute {
        tid,
        task: TASK_CHANGE_SEX_FAIL,
        ack: GamedAck::Short(-2),
    };
    assert_eq!(
        packet(
            &mut h0,
            C::LOBBY_GAME_CHANGE_CHARACTER_SEX_FAIL_CMD,
            &body(tid, &(-2i16).to_le_bytes())
        ),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: expect.clone()
        }]
    );

    // Shard 1 runs the job.
    let mut h1 = H::with_shard(
        &gconfig(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    let jobid = waiting_job(&mut h1);
    let waiting = h1.service.waiting_jobs();
    let msg = Msg::GamedExecute {
        tid: jobid,
        task: TASK_CHANGE_SEX_FAIL,
        ack: GamedAck::Short(-2),
    };
    let _ = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg,
    });
    assert_eq!(h1.service.waiting_jobs(), waiting - 1);
    // No such job: only a log.
    assert!(
        h1.feed(Event::Message {
            from: Origin::Shard(ShardId(0)),
            msg: expect,
        })
        .is_empty()
    );
}

#[test]
fn ack_param_views() {
    let ok = CreateCharacterOkParam {
        job: 1,
        level: 2,
        showcase_data: vec![3],
    };
    let cases = [
        (GamedAck::None, TaskParam::None),
        (GamedAck::Short(-1), TaskParam::Short(-1)),
        (
            GamedAck::CreateCharacterOk(Box::new(ok.clone())),
            TaskParam::CreateCharacterOk(Box::new(ok)),
        ),
        (
            GamedAck::DeleteCharacterOk(DeleteCharacterOkParam { level: 4 }),
            TaskParam::DeleteCharacterOk(DeleteCharacterOkParam { level: 4 }),
        ),
        (GamedAck::Showcase(vec![5, 6]), TaskParam::Showcase(&[5, 6])),
        (
            GamedAck::RenameCharacterOk(7),
            TaskParam::RenameCharacterOk { pcid: 7 },
        ),
    ];
    for (ack, param) in &cases {
        assert_eq!(&ack.param(), param);
    }
}

// ---- HandleLobbyGame_UpdateBotScoreNotify ----

fn bot_score_body(pcid: u64, clikey: u64, score: i32) -> Vec<u8> {
    let mut b = body(pcid, &clikey.to_le_bytes());
    b.extend_from_slice(&score.to_le_bytes());
    b
}

fn bot_score(h: &H, clikey: u64) -> i32 {
    h.service.clisessions.sessions[&clikey].acb.bot_score
}

#[test]
fn update_bot_score_ok() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    assert!(
        packet(
            &mut h,
            C::LOBBY_GAME_UPDATE_BOT_SCORE_NOTIFY_CMD,
            &bot_score_body(0x100, clikey, 77)
        )
        .is_empty()
    );
    assert_eq!(bot_score(&h, clikey), 77);
    assert!(h.service.is_gamed_session(gamed()));
}

#[test]
fn update_bot_score_fails_keep_the_score() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S2_0, in_world());
    let cmd = C::LOBBY_GAME_UPDATE_BOT_SCORE_NOTIFY_CMD;
    // Decompose fail: the score is short.
    let short = bot_score_body(0x100, clikey, 77);
    assert!(packet(&mut h, cmd, &short[..short.len() - 1]).is_empty());
    // No such cli session: another pc-id.
    assert!(packet(&mut h, cmd, &bot_score_body(0x200, clikey, 77)).is_empty());
    // Cli key mismatch.
    assert!(packet(&mut h, cmd, &bot_score_body(0x100, clikey + 1, 77)).is_empty());
    // Update fail: a negative score.
    assert!(packet(&mut h, cmd, &bot_score_body(0x100, clikey, -1)).is_empty());
    assert_eq!(bot_score(&h, clikey), 3);
    assert!(h.service.is_gamed_session(gamed()));
}

#[test]
fn update_bot_score_goes_to_the_next_shard() {
    let mut h0 = shard0();
    let req = GamedPcidReq::UpdateBotScore {
        clikey: 0x77,
        bot_score: 9,
    };
    assert_eq!(
        packet(
            &mut h0,
            C::LOBBY_GAME_UPDATE_BOT_SCORE_NOTIFY_CMD,
            &bot_score_body(0x100, 0x77, 9)
        ),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::GamedPcid {
                wid: WID,
                pcid: 0x100,
                hops: 2,
                req: req.clone(),
            }
        }]
    );

    let mut h1 = H::with_shard(
        &gconfig(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    // The last shard has no such pc-id: only a log.
    assert!(
        h1.feed(Event::Message {
            from: Origin::Shard(ShardId(0)),
            msg: Msg::GamedPcid {
                wid: WID,
                pcid: 0x100,
                hops: 2,
                req,
            },
        })
        .is_empty()
    );
    let clikey = seed(&mut h1, CliState::S2_0, in_world());
    let _ = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::GamedPcid {
            wid: WID,
            pcid: 0x100,
            hops: 2,
            req: GamedPcidReq::UpdateBotScore { clikey, bot_score: 9 },
        },
    });
    assert_eq!(bot_score(&h1, clikey), 9);
}

// ---- HandleLobbyGame_StartChargeReq, StopChargeReq and AbandonChargeNotify ----

/// The body "qqq[s]" after the command: tid (or pc id), pc id (or cli key), ... and an optional charge key.
fn charge_body(values: &[u64], key: Option<&str>) -> Vec<u8> {
    let mut b = qs(values);
    if let Some(key) = key {
        let units: Vec<u16> = key.encode_utf16().collect();
        b.extend_from_slice(&u16::try_from(units.len()).unwrap_or(0).to_le_bytes());
        b.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    }
    b
}

/// True when the handler started a job: the job waits, or it sent a reply through the job stub.
fn job_ran(h: &H, waiting: usize) -> bool {
    h.service.waiting_jobs() > waiting || !take_sent().is_empty()
}

fn start_fail(reason: LobbyGameFailReason) -> Rec {
    send(gamed(), &LobbyGameStartChargeFail { tid: TID, reason })
}

fn stop_fail(reason: LobbyGameFailReason) -> Rec {
    send(gamed(), &LobbyGameStopChargeFail { tid: TID, reason })
}

#[test]
fn start_charge_fails() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let cmd = C::LOBBY_GAME_START_CHARGE_REQ_CMD;
    let waiting = h.service.waiting_jobs();
    // Decompose fail: only a log.
    let short = charge_body(&[TID, 0x100, clikey], None);
    assert!(packet(&mut h, cmd, &short[..short.len() - 1]).is_empty());
    // No such cli session.
    assert_eq!(
        packet(&mut h, cmd, &charge_body(&[TID, 0x200, clikey], None)),
        vec![start_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Cli key mismatch.
    assert_eq!(
        packet(&mut h, cmd, &charge_body(&[TID, 0x100, clikey + 1], None)),
        vec![start_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)]
    );
    assert_eq!(h.service.waiting_jobs(), waiting);
}

#[test]
fn start_charge_starts_the_job() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let _ = take_sent();
    let waiting = h.service.waiting_jobs();
    let out = packet(
        &mut h,
        C::LOBBY_GAME_START_CHARGE_REQ_CMD,
        &charge_body(&[TID, 0x100, clikey], None),
    );
    assert!(!out.contains(&start_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)));
    assert!(!out.contains(&start_fail(LobbyGameFailReason::LOBBYGAME_SYSTEM_ERROR)));
    assert!(job_ran(&h, waiting));
}

#[test]
fn stop_charge_fails() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let cmd = C::LOBBY_GAME_STOP_CHARGE_REQ_CMD;
    let waiting = h.service.waiting_jobs();
    // Decompose fail: no charge key.
    assert!(packet(&mut h, cmd, &charge_body(&[TID, 0x100, clikey], None)).is_empty());
    // Decompose fail: the key has 65 characters.
    let long = "k".repeat(65);
    assert!(packet(&mut h, cmd, &charge_body(&[TID, 0x100, clikey], Some(&long))).is_empty());
    // No such cli session.
    assert_eq!(
        packet(&mut h, cmd, &charge_body(&[TID, 0x200, clikey], Some("key"))),
        vec![stop_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Cli key mismatch.
    assert_eq!(
        packet(&mut h, cmd, &charge_body(&[TID, 0x100, clikey + 1], Some("key"))),
        vec![stop_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)]
    );
    // Init job fail: an empty charge key.
    assert_eq!(
        packet(&mut h, cmd, &charge_body(&[TID, 0x100, clikey], Some(""))),
        vec![stop_fail(LobbyGameFailReason::LOBBYGAME_SYSTEM_ERROR)]
    );
    assert_eq!(h.service.waiting_jobs(), waiting);
}

#[test]
fn stop_charge_starts_the_job() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let key = "k".repeat(64);
    let _ = take_sent();
    let waiting = h.service.waiting_jobs();
    let out = packet(
        &mut h,
        C::LOBBY_GAME_STOP_CHARGE_REQ_CMD,
        &charge_body(&[TID, 0x100, clikey], Some(&key)),
    );
    assert!(!out.contains(&stop_fail(LobbyGameFailReason::LOBBYGAME_NO_SUCH_SESSION)));
    assert!(!out.contains(&stop_fail(LobbyGameFailReason::LOBBYGAME_SYSTEM_ERROR)));
    assert!(job_ran(&h, waiting));
}

#[test]
fn abandon_charge_fails_and_starts_the_job() {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    let cmd = C::LOBBY_GAME_ABANDON_CHARGE_NOTIFY_CMD;
    // The four fail paths give only a log: decompose fail, no such cli session, cli key mismatch and init job
    // fail (an empty key).
    assert!(packet(&mut h, cmd, &charge_body(&[0x100, clikey], None)).is_empty());
    assert!(packet(&mut h, cmd, &charge_body(&[0x200, clikey], Some("key"))).is_empty());
    assert!(packet(&mut h, cmd, &charge_body(&[0x100, clikey + 1], Some("key"))).is_empty());
    assert!(packet(&mut h, cmd, &charge_body(&[0x100, clikey], Some(""))).is_empty());
    // The ok path starts the job. The job does not reply to the gamed.
    let _ = packet(&mut h, cmd, &charge_body(&[0x100, clikey], Some("key")));
    assert!(h.service.is_gamed_session(gamed()));
}

#[test]
fn charge_requests_go_to_the_next_shard() {
    let mut h0 = shard0();
    let Some(channel) = h0.service.gamedchmgr.acquire(WID) else {
        panic!("no gamed channel");
    };
    let req = GamedPcidReq::StopCharge {
        channel,
        tid: TID,
        clikey: 0x77,
        charge_key: "key".into(),
    };
    let route = |req: GamedPcidReq| Recorded::Post {
        to: Address::Shard(ShardId(1)),
        msg: Msg::GamedPcid {
            wid: WID,
            pcid: 0x100,
            hops: 2,
            req,
        },
    };
    assert_eq!(
        packet(
            &mut h0,
            C::LOBBY_GAME_STOP_CHARGE_REQ_CMD,
            &charge_body(&[TID, 0x100, 0x77], Some("key"))
        ),
        vec![route(req.clone())]
    );
    let start = GamedPcidReq::StartCharge {
        channel,
        tid: TID,
        clikey: 0x77,
    };
    assert_eq!(
        packet(
            &mut h0,
            C::LOBBY_GAME_START_CHARGE_REQ_CMD,
            &charge_body(&[TID, 0x100, 0x77], None)
        ),
        vec![route(start)]
    );

    // The last shard has no such pc-id: the fail goes to the gamed session.
    let mut h1 = H::with_shard(
        &gconfig(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    let out = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::GamedPcid {
            wid: WID,
            pcid: 0x100,
            hops: 2,
            req,
        },
    });
    assert_eq!(out.len(), 1);
}

// ---- The guild notify handlers ----

fn qs(values: &[u64]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn db_job(call: LobbyDbCall, log: GamedDbLog) -> Vec<Rec> {
    vec![Recorded::Job {
        job: Job::GamedDb { call, log },
    }]
}

#[test]
fn guild_notify_gives_the_db_call_to_the_job_pool() {
    let mut h = daemon();
    assert_eq!(
        packet(
            &mut h,
            C::LOBBY_GAME_FINISH_REGISTER_GUILD_NOTIFY_CMD,
            &qs(&[1, 2])
        ),
        db_job(
            LobbyDbCall::FinishGuildRegistration { guildid: 2 },
            GamedDbLog::FinishRegisterGuild {
                channel_id: WID,
                gametid: 1,
                guildid: 2
            }
        )
    );
    assert_eq!(
        packet(
            &mut h,
            C::LOBBY_GAME_CANCEL_REGISTER_GUILD_NOTIFY_CMD,
            &qs(&[1, 2])
        ),
        db_job(
            LobbyDbCall::CancelGuildRegistration { guildid: 2 },
            GamedDbLog::CancelRegisterGuild {
                channel_id: WID,
                gametid: 1,
                guildid: 2
            }
        )
    );
    assert_eq!(
        packet(
            &mut h,
            C::LOBBY_GAME_FINISH_RENAME_GUILD_NOTIFY_CMD,
            &qs(&[1, 2, 3])
        ),
        db_job(
            LobbyDbCall::FinishRenameGuild {
                guild_id: 2,
                renamekey: 3
            },
            GamedDbLog::FinishRenameGuild {
                channel_id: WID,
                tid: 1,
                guild_id: 2,
                rename_key: 3
            }
        )
    );
    // The handler does not test the key. `LobbyDB::CancelRenameGuild` tests it.
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_CANCEL_RENAME_GUILD_NOTIFY_CMD, &qs(&[0])),
        db_job(
            LobbyDbCall::CancelRenameGuild { rename_key: 0 },
            GamedDbLog::CancelRenameGuild {
                channel_id: WID,
                rename_key: 0
            }
        )
    );
    assert_eq!(
        packet(&mut h, C::LOBBY_GAME_DELETE_GUILD_NOTIFY_CMD, &qs(&[1, 2])),
        db_job(
            LobbyDbCall::DeleteGuild {
                guildid: 2,
                reuse_limit_duration: 604_800
            },
            GamedDbLog::DeleteGuild {
                channel_id: WID,
                gametid: 1,
                guildid: 2
            }
        )
    );
    assert!(h.service.is_gamed_session(gamed()));
}

#[test]
fn guild_notify_zero_id_and_decompose_fail_give_no_job() {
    let mut h = daemon();
    for cmd in [
        C::LOBBY_GAME_FINISH_REGISTER_GUILD_NOTIFY_CMD,
        C::LOBBY_GAME_CANCEL_REGISTER_GUILD_NOTIFY_CMD,
        C::LOBBY_GAME_DELETE_GUILD_NOTIFY_CMD,
    ] {
        assert!(packet(&mut h, cmd, &qs(&[1, 0])).is_empty(), "{cmd:?}");
        assert!(packet(&mut h, cmd, &qs(&[1])).is_empty(), "{cmd:?}");
    }
    // The finish rename handler tests the rename key, not the guild id.
    let cmd = C::LOBBY_GAME_FINISH_RENAME_GUILD_NOTIFY_CMD;
    assert!(packet(&mut h, cmd, &qs(&[1, 2, 0])).is_empty());
    assert!(packet(&mut h, cmd, &qs(&[1, 2])).is_empty());
    assert_eq!(packet(&mut h, cmd, &qs(&[1, 0, 3])).len(), 1);
    assert!(packet(&mut h, C::LOBBY_GAME_CANCEL_RENAME_GUILD_NOTIFY_CMD, &[1, 2]).is_empty());
    assert!(h.service.is_gamed_session(gamed()));
}

#[test]
fn guild_db_job_gives_no_message() {
    use contract::service::JobRunner;
    let mut runner = LobbyDbRunner {
        store: MemoryLobbyStore::default(),
    };
    let job = Job::GamedDb {
        call: LobbyDbCall::DeleteGuild {
            guildid: 2,
            reuse_limit_duration: 1,
        },
        log: GamedDbLog::DeleteGuild {
            channel_id: WID,
            gametid: 1,
            guildid: 2,
        },
    };
    assert_eq!(runner.run(job), None);
    // The log of each kind, for a fail and an ok.
    for log in [
        GamedDbLog::FinishRegisterGuild {
            channel_id: 1,
            gametid: 2,
            guildid: 3,
        },
        GamedDbLog::CancelRegisterGuild {
            channel_id: 1,
            gametid: 2,
            guildid: 3,
        },
        GamedDbLog::FinishRenameGuild {
            channel_id: 1,
            tid: 2,
            guild_id: 3,
            rename_key: 4,
        },
        GamedDbLog::CancelRenameGuild {
            channel_id: 1,
            rename_key: 4,
        },
        GamedDbLog::DeleteGuild {
            channel_id: 1,
            gametid: 2,
            guildid: 3,
        },
    ] {
        log.done(&Err(5));
        log.done(&Ok(crate::lobby_db_call::DbOut::None));
    }
}
