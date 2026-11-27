//! Tests of card ld-world-2: `HandleLobbyGame_UpdateAccountDataReq` and its `CliSession` updates
//! (`lobby_game_account_data_handler`).
//!
//! Each test compares the full action list (STYLE.md R17). The logs are not actions.

use bloodlib::string_util::Id128;
use contract::Event;
use contract::service::Origin;
use contract::testing::Recorded;
use proto::lobby_game::LobbyGameMainPacketCommand as C;
use proto::lobby_game::{
    LobbyGameFailReason as G, LobbyGameUpdateAccountDataFail, LobbyGameUpdateAccountDataOk,
};

use crate::cli_session::{ExpInfo, LobbyError};
use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::{
    AccountContentQuota, DbOut, DbOutcome, LobbyDbCall, TimeBasedPlayInfo, TimeBasedPlayInfoList,
};
use crate::lobby_game_account_data_handler::{
    AccountDataReq, AccountDataRun, AccountDataStep, AccountRecycleTime, update_fail_code,
};
use crate::lobby_game_data_handler::GamedDbReply;
use crate::lobby_game_packet_handler::tests::{WID, daemon, gamed};
use crate::lobby_predefine::CliState;
use crate::tests::{H, Rec, in_world, seed, send};
use crate::{Job, LobbyDaemon, Msg};
use contract::Reader;

const TID: u64 = 0x7B;
const PCID: u64 = 0x100;
const CMD: C = C::LOBBY_GAME_UPDATE_ACCOUNT_DATA_REQ_CMD;

fn userid() -> Id128 {
    Id128::from_halves(0x55, 2)
}

fn channel() -> GamedChannel {
    GamedChannel {
        session: gamed(),
        wid: WID,
    }
}

fn play(schedule_number: i32, last_update_time_utc: i64) -> TimeBasedPlayInfo {
    TimeBasedPlayInfo {
        schedule_number,
        duration: 60,
        expire_time_utc: 900,
        last_update_time_utc,
        reward_list: [1, 2, 3, 4],
        acknowledged_play_time: 7,
    }
}

fn quota() -> AccountContentQuota {
    AccountContentQuota {
        data_id: 9,
        version: 2,
        quantity: 30,
        last_update_time: 40,
    }
}

fn exp(exp: i64) -> ExpInfo {
    ExpInfo {
        exp,
        exp_quota_per_day: 100,
        last_update_time: 50,
    }
}

/// The request that [`body`] formats.
fn req(clikey: u64, bot_score: i32, exp_value: i64) -> AccountDataReq {
    let mut play_info = TimeBasedPlayInfoList::default();
    play_info.time_based_play_info[1] = play(3, 80);
    AccountDataReq {
        channel: channel(),
        gametid: TID,
        pcid: PCID,
        clikey,
        bot_score,
        play_info,
        exp: exp(exp_value),
        quota_list: vec![quota()],
        recycle_time_list: vec![AccountRecycleTime {
            group_id: 4,
            time: 70,
        }],
    }
}

/// Format `hqqqiCQiqqihcccc;qiqCihqq;Chq;` from `req`. `target_type` is the target type of the one play info entry.
fn body(req: &AccountDataReq, target_type: i8) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [req.gametid, req.pcid, req.clikey] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&req.bot_score.to_le_bytes());
    let p = req.play_info.time_based_play_info[1];
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&target_type.to_le_bytes());
    b.extend_from_slice(&p.schedule_number.to_le_bytes());
    b.extend_from_slice(&p.expire_time_utc.to_le_bytes());
    b.extend_from_slice(&p.last_update_time_utc.to_le_bytes());
    b.extend_from_slice(&p.duration.to_le_bytes());
    b.extend_from_slice(&p.acknowledged_play_time.to_le_bytes());
    b.extend_from_slice(&p.reward_list);
    b.extend_from_slice(&req.exp.exp.to_le_bytes());
    b.extend_from_slice(&req.exp.exp_quota_per_day.to_le_bytes());
    b.extend_from_slice(&req.exp.last_update_time.to_le_bytes());
    b.extend_from_slice(&u16::try_from(req.quota_list.len()).unwrap().to_le_bytes());
    for q in &req.quota_list {
        b.extend_from_slice(&q.data_id.to_le_bytes());
        b.extend_from_slice(&q.version.to_le_bytes());
        b.extend_from_slice(&q.quantity.to_le_bytes());
        b.extend_from_slice(&q.last_update_time.to_le_bytes());
    }
    b.extend_from_slice(&u16::try_from(req.recycle_time_list.len()).unwrap().to_le_bytes());
    for r in &req.recycle_time_list {
        b.extend_from_slice(&r.group_id.to_le_bytes());
        b.extend_from_slice(&r.time.to_le_bytes());
    }
    b
}

fn packet(h: &mut H, body: &[u8]) -> Vec<Rec> {
    h.packet(gamed(), CMD.0, body)
}

fn ok() -> Rec {
    send(gamed(), &LobbyGameUpdateAccountDataOk { tid: TID })
}

fn fail(reason: G) -> Rec {
    send(gamed(), &LobbyGameUpdateAccountDataFail { tid: TID, reason })
}

fn run(
    clikey: u64,
    req: AccountDataReq,
    step: AccountDataStep,
    data_code: G,
    other_fail: bool,
) -> AccountDataRun {
    AccountDataRun {
        found: clikey,
        req,
        step,
        data_code,
        other_fail,
    }
}

fn job(call: LobbyDbCall, run: AccountDataRun) -> Rec {
    Recorded::Job {
        job: Job::GamedDbReply {
            call,
            reply: Box::new(GamedDbReply::AccountData(Box::new(run))),
        },
    }
}

fn quota_call() -> LobbyDbCall {
    LobbyDbCall::UpdateGameAccountContentQuota {
        game_account_id: userid(),
        quota_list: vec![quota()],
    }
}

fn done(h: &mut H, run: AccountDataRun, outcome: DbOutcome) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::GamedDbDone {
            reply: Box::new(GamedDbReply::AccountData(Box::new(run))),
            outcome,
        },
    })
}

/// A daemon with one in-world session. The session has the game account id [`userid`].
fn seeded() -> (H, u64) {
    let mut h = daemon();
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    h.service
        .clisessions
        .sessions
        .get_mut(&clikey)
        .unwrap()
        .acb
        .userid = userid();
    (h, clikey)
}

#[test]
fn decompose_fails() {
    let (mut h, clikey) = seeded();
    let old = h.service.select_cli_session(clikey).unwrap().acb;
    let b = body(&req(clikey, 5, 10), 1);
    // The header, the play info, the exp info, the quota list and the recycle time list.
    for len in [27, 40, 70, 85, b.len() - 1] {
        assert_eq!(packet(&mut h, &b[..len]), vec![], "len {len}");
    }
    // A target type that is not 0 or 1.
    assert_eq!(packet(&mut h, &body(&req(clikey, 5, 10), 2)), vec![]);
    assert_eq!(packet(&mut h, &body(&req(clikey, 5, 10), -1)), vec![]);
    assert_eq!(h.service.select_cli_session(clikey).unwrap().acb, old);
}

#[test]
fn no_session_and_cli_key_mismatch() {
    let mut h = daemon();
    assert_eq!(
        packet(&mut h, &body(&req(5, 5, 10), 1)),
        vec![fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
    let clikey = seed(&mut h, CliState::S4_0, in_world());
    assert_eq!(
        packet(&mut h, &body(&req(clikey + 1, 5, 10), 1)),
        vec![fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
}

#[test]
fn flags_off_gives_only_the_quota_call() {
    let (mut h, clikey) = seeded();
    let old = h.service.select_cli_session(clikey).unwrap().acb;
    let r = req(clikey, 5, 10);
    assert_eq!(
        packet(&mut h, &body(&r, 1)),
        vec![job(
            quota_call(),
            run(
                clikey,
                r.clone(),
                AccountDataStep::Quota,
                G::LOBBYGAME_NO_ERROR,
                false
            )
        )]
    );
    let acb = &h.service.select_cli_session(clikey).unwrap().acb;
    assert_eq!(acb.bot_score, 5);
    assert_eq!(acb.time_based_play_info_list, old.time_based_play_info_list);
    assert_eq!(acb.account_exp, old.account_exp);
    let quota_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Quota,
        G::LOBBYGAME_NO_ERROR,
        false,
    );
    assert_eq!(done(&mut h, quota_run, Ok(DbOut::None)), vec![ok()]);
    // Bot score -1 keeps the old bot score.
    let r = req(clikey, -1, 10);
    let _ = packet(&mut h, &body(&r, 1));
    assert_eq!(h.service.select_cli_session(clikey).unwrap().acb.bot_score, 5);
}

#[test]
fn flags_on_gives_three_calls_then_ok() {
    let (mut h, clikey) = seeded();
    h.service.gamed_seam.use_time_based_play_schedule = true;
    h.service.gamed_seam.enable_account_contents = true;
    let r = req(clikey, 5, 10);
    let data_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Data,
        G::LOBBYGAME_NO_ERROR,
        false,
    );
    let exp_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Exp,
        G::LOBBYGAME_NO_ERROR,
        false,
    );
    let quota_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Quota,
        G::LOBBYGAME_NO_ERROR,
        false,
    );
    assert_eq!(
        packet(&mut h, &body(&r, 1)),
        vec![job(
            LobbyDbCall::UpdateGameAccountTimeBasedPlayInfo {
                game_account_id: userid(),
                info: r.play_info,
            },
            data_run.clone()
        )]
    );
    let acb = &h.service.select_cli_session(clikey).unwrap().acb;
    assert_eq!((acb.bot_score, acb.time_based_play_info_list), (5, r.play_info));
    assert_eq!(
        done(&mut h, data_run, Ok(DbOut::None)),
        vec![job(
            LobbyDbCall::UpdateGameAccountExpInfo {
                game_account_id: userid(),
                info: exp(10),
            },
            exp_run.clone()
        )]
    );
    assert_eq!(
        h.service.select_cli_session(clikey).unwrap().acb.account_exp,
        exp(10)
    );
    assert_eq!(
        done(&mut h, exp_run, Ok(DbOut::None)),
        vec![job(quota_call(), quota_run.clone())]
    );
    assert_eq!(done(&mut h, quota_run, Ok(DbOut::None)), vec![ok()]);
}

#[test]
fn exp_minus_one_gives_no_exp_call() {
    let (mut h, clikey) = seeded();
    let old = h.service.select_cli_session(clikey).unwrap().acb.account_exp;
    h.service.gamed_seam.enable_account_contents = true;
    let r = req(clikey, 5, -1);
    assert_eq!(
        packet(&mut h, &body(&r, 1)),
        vec![job(
            quota_call(),
            run(clikey, r, AccountDataStep::Quota, G::LOBBYGAME_NO_ERROR, false)
        )]
    );
    assert_eq!(h.service.select_cli_session(clikey).unwrap().acb.account_exp, old);
}

#[test]
fn invalid_bot_score_gives_invalid_parameter() {
    let (mut h, clikey) = seeded();
    let old = h.service.select_cli_session(clikey).unwrap().acb.bot_score;
    let r = req(clikey, -2, 10);
    let fail_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Quota,
        G::LOBBYGAME_INVALID_PARAMETER,
        false,
    );
    assert_eq!(
        packet(&mut h, &body(&r, 1)),
        vec![job(quota_call(), fail_run.clone())]
    );
    assert_eq!(h.service.select_cli_session(clikey).unwrap().acb.bot_score, old);
    assert_eq!(
        done(&mut h, fail_run, Ok(DbOut::None)),
        vec![fail(G::LOBBYGAME_INVALID_PARAMETER)]
    );
}

#[test]
fn a_later_fail_sends_no_error() {
    // BUG: the C++ sends only the `UpdateAccountData` code.
    let (mut h, clikey) = seeded();
    h.service.gamed_seam.enable_account_contents = true;
    let r = req(clikey, 5, -2);
    let fail_run = run(
        clikey,
        r.clone(),
        AccountDataStep::Quota,
        G::LOBBYGAME_NO_ERROR,
        true,
    );
    assert_eq!(
        packet(&mut h, &body(&r, 1)),
        vec![job(quota_call(), fail_run.clone())]
    );
    assert_eq!(
        done(&mut h, fail_run, Ok(DbOut::None)),
        vec![fail(G::LOBBYGAME_NO_ERROR)]
    );
    // A quota db fail also sends no error.
    let quota_run = run(clikey, r, AccountDataStep::Quota, G::LOBBYGAME_NO_ERROR, false);
    assert_eq!(done(&mut h, quota_run, Err(5)), vec![fail(G::LOBBYGAME_NO_ERROR)]);
}

#[test]
fn data_db_fail_codes() {
    let (mut h, clikey) = seeded();
    let r = req(clikey, 5, 10);
    for (outcome, code) in [
        (Err(5), G::LOBBYGAME_DB_ERROR),
        (Err(0), G::LOBBYGAME_SYSTEM_ERROR),
    ] {
        let data_run = run(
            clikey,
            r.clone(),
            AccountDataStep::Data,
            G::LOBBYGAME_NO_ERROR,
            false,
        );
        let quota_run = run(clikey, r.clone(), AccountDataStep::Quota, code, false);
        assert_eq!(
            done(&mut h, data_run, outcome),
            vec![job(quota_call(), quota_run.clone())]
        );
        assert_eq!(done(&mut h, quota_run, Ok(DbOut::None)), vec![fail(code)]);
    }
}

#[test]
fn update_fail_code_maps_the_error() {
    let cases = [
        (LobbyError::LOBERR_SYSTEM, G::LOBBYGAME_SYSTEM_ERROR),
        (LobbyError::LOBERR_DB_FAIL, G::LOBBYGAME_DB_ERROR),
        (
            LobbyError::LOBERR_INVALID_PARAMETER,
            G::LOBBYGAME_INVALID_PARAMETER,
        ),
        (LobbyError(0), G::LOBBYGAME_SYSTEM_ERROR),
    ];
    for (error, code) in cases {
        assert_eq!(update_fail_code(error), code);
    }
}

#[test]
fn session_gone_at_done_gives_no_such_session() {
    let (mut h, clikey) = seeded();
    let r = req(clikey, 5, 10);
    let quota_run = run(
        clikey + 1,
        r,
        AccountDataStep::Quota,
        G::LOBBYGAME_NO_ERROR,
        false,
    );
    assert_eq!(
        done(&mut h, quota_run, Ok(DbOut::None)),
        vec![fail(G::LOBBYGAME_NO_SUCH_SESSION)]
    );
}

#[test]
fn route_reaches_the_run() {
    let (mut h, clikey) = seeded();
    let r = req(clikey, 5, 10);
    let ((), rec) = h.with_cx(|d: &mut LobbyDaemon, cx| d.account_data_run(cx, clikey + 1, r));
    assert_eq!(rec, vec![fail(G::LOBBYGAME_NO_SUCH_SESSION)]);
}

#[test]
fn set_play_info_from_game() {
    let mut list = TimeBasedPlayInfoList {
        time_based_play_info: [play(1, 11), play(2, 22)],
    };
    // Entry 0: a set schedule with no update time keeps the old update time. Entry 1: schedule 0 copies it.
    let src = TimeBasedPlayInfoList {
        time_based_play_info: [play(5, 0), play(0, 0)],
    };
    list.set_play_info_from_game(&src);
    assert_eq!(list.time_based_play_info, [play(5, 11), play(0, 0)]);
    let src = TimeBasedPlayInfoList {
        time_based_play_info: [play(6, 33), play(7, 44)],
    };
    list.set_play_info_from_game(&src);
    assert_eq!(list, src);
}

#[test]
fn decompose_play_info_list() {
    let r = req(1, 5, 10);
    let b = body(&r, 1);
    let mut reader = Reader::new(&b[28..]);
    assert_eq!(TimeBasedPlayInfoList::decompose(&mut reader), Some(r.play_info));
    // A truncated entry fails.
    let mut reader = Reader::new(&b[28..40]);
    assert_eq!(TimeBasedPlayInfoList::decompose(&mut reader), None);
}
