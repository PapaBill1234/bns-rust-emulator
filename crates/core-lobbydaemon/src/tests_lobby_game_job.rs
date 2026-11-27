//! The tests of card ld-world: the gamed handlers that give a response to a waiting job
//! (`lobby_game_job_handler`).

use contract::service::Origin;
use contract::testing::Recorded;
use contract::{Address, Event, ShardId, ShardInfo};
use proto::lobby_game::LobbyGameMainPacketCommand as C;

use crate::Msg;
use crate::create_character_job::CreateCharacterOkParam;
use crate::delete_character_job::DeleteCharacterOkParam;
use crate::lobby_game_job_handler::{GamedAck, TASK_CHANGE_SEX_FAIL, job_handler};
use crate::lobby_game_packet_handler::LOBBYGAME_PACKET_VERSION;
use crate::lobby_game_packet_handler::tests::{WID, accept, daemon, gamed, gconfig, hello_req, peer};
use crate::lobby_job::{TaskParam, shard_key};
use crate::tests::{H, Rec, feed_packet};
use crate::tests_np::waiting_job;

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
