//! The tests of card ld-session (sub ai): the account inventory channel, its packet handlers and its jobs. The
//! helpers are in `tests`.

use contract::service::{CloseReason, Origin};
use contract::testing::{Recorded, session};
use contract::{Address, CloseMode, Command, Cx, Event, ShardId, ShardInfo, WStr};
use proto::FragmentPacket;
use proto::account_inventory_lobby::*;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateFailReason as R, LobbyLobbyGateGetGoodsCountFail, LobbyLobbyGateGetGoodsCountOk,
    LobbyLobbyGateGetLobbyServiceItemInfoFail, LobbyLobbyGateListGoodsFail,
    LobbyLobbyGateListLobbyServiceItemInfoFail, LobbyLobbyGateLobbyServiceItem, LobbyLobbyGateTakeGoodsFail,
};

use crate::account_inventory::{Goods, GoodsItem};
use crate::account_inventory_channel::{
    ACCOUNT_INVENTORY_START_TIMER, ACCOUNT_INVENTORY_TICK_TIMER, AccountInventoryChannel,
    AccountInventorySend,
};
use crate::account_inventory_lobby_packet_handler::{
    AccountInventoryAck, AccountInventoryNotify, GoodsInventoryChangedNotifyParam,
};
use crate::get_goods_count_job::GetGoodsCountJob;
use crate::get_lobby_service_item_job::GetLobbyServiceItemJob;
use crate::list_goods_job::ListGoodsJob;
use crate::list_lobby_service_item_job::ListLobbyServiceItemJob;
use crate::lobby_job::{CliSessionJobKind, TaskParam};
use crate::lobby_predefine::CliState;
use crate::take_goods_job::TakeGoodsJob;
use crate::tests::{H, Rec, at_gate, config, daemon, feed_packet, gate, lgate, seed, send};
use crate::transaction_channel::LobbyJobTransaction;
use crate::{Config, Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

const WORLD_ID: i16 = 7;
/// The link of the channel in `tests::config`.
const ACCOUNT_INVENTORY_LINK: contract::LinkId = contract::LinkId(1);

fn ai() -> SessionId {
    session(9)
}

use contract::SessionId;

fn ai_config() -> Config {
    let mut c = config();
    c.character.use_account_inventory = true;
    c.world_id = WORLD_ID;
    c
}

/// A daemon with a gate and a connected account inventory channel that did its hello.
fn ai_daemon() -> H {
    let mut h = daemon(&ai_config());
    connect(&mut h);
    assert_eq!(
        h.packet(
            ai(),
            AccountInventoryLobbyMainPacketCommand::ACCOUNT_INVENTORY_LOBBY_HELLO_OK_CMD.0,
            &[]
        ),
        vec![Recorded::CancelTimer {
            token: ACCOUNT_INVENTORY_START_TIMER
        }]
    );
    h
}

fn connect(h: &mut H) -> Vec<Rec> {
    h.feed(Event::Connected {
        session: ai(),
        link: ACCOUNT_INVENTORY_LINK,
        first: true,
    })
}

fn channel(h: &H) -> &AccountInventoryChannel {
    h.service.acciv.as_ref().unwrap_or_else(|| unreachable!())
}

fn tran_count(h: &H) -> usize {
    channel(h).tran.mgr.as_ref().map_or(0, |m| m.len())
}

fn account(h: &H, clikey: u64) -> [u8; 16] {
    h.service
        .select_cli_session(clikey)
        .map_or([0; 16], |s| s.acb.id.0)
}

fn start(
    h: &mut H,
    clikey: u64,
    kind: CliSessionJobKind,
    task: i32,
    param: TaskParam<'_>,
) -> (u64, Vec<Rec>) {
    h.with_cx(|d, cx| d.start_job_with_param(cx, clikey, kind, task, param))
}

fn execute(h: &mut H, jobid: u64, task: i32, param: TaskParam<'_>) -> Vec<Rec> {
    h.with_cx(|d, cx| d.execute_job(cx, jobid, task, param)).1
}

/// The records of a gate send.
fn gate_out(h: &mut H, f: impl FnOnce(&mut Cx<'_, Msg, Job>) -> bool) -> Vec<Rec> {
    h.with_cx(|_, cx| f(cx)).1
}

fn waits(h: &H, jobid: u64) -> bool {
    h.service.job_mgr.find(jobid).is_some()
}

fn reason(v: u16) -> AccountInventoryLobbyFailReason {
    AccountInventoryLobbyFailReason(v)
}

/// The frames of a fragment packet, fed to the daemon one by one. Returns the records of each frame.
fn feed_fragment(h: &mut H, fp: &mut FragmentPacket) -> Vec<Vec<Rec>> {
    let cmd = fp.command();
    let frames: Vec<Vec<u8>> = fp
        .frames()
        .unwrap_or_else(|_| unreachable!())
        .map(|f| f.get(2..).unwrap_or_default().to_vec())
        .collect();
    frames.iter().map(|body| h.packet(ai(), cmd, body)).collect()
}

fn feed_fragment_last(h: &mut H, fp: &mut FragmentPacket) -> Vec<Rec> {
    feed_fragment(h, fp).pop().unwrap_or_default()
}

fn w(b: &[u8]) -> WStr<'_> {
    WStr::from_bytes(b).unwrap_or_else(|| unreachable!())
}

fn goods_record(goods_desc: &[u8]) -> AccountInventoryLobbyGoods<'_> {
    AccountInventoryLobbyGoods {
        goods_id: 1,
        goods_number: 2,
        is_refundable: 0,
        use_refund_expiration_date: 1,
        refund_expiration_date: 3,
        delivery_date: 4,
        sender_desc: w(b"a\0"),
        sender_message: w(b""),
        goods_icon_id: 5,
        goods_name: w(b"n\0"),
        goods_desc: w(goods_desc),
    }
}

fn goods_value(goods_desc: &[u8]) -> Goods {
    Goods {
        goods_id: 1,
        goods_number: 2,
        is_refundable: 0,
        use_refund_expiration_date: 1,
        refund_expiration_date: 3,
        delivery_date: 4,
        sender_desc: b"a\0".to_vec(),
        sender_message: Vec::new(),
        goods_icon_id: 5,
        goods_name: b"n\0".to_vec(),
        goods_desc: goods_desc.to_vec(),
        goods_restriction_condition: vec![0xB1],
        customized_goods_attribute: Vec::new(),
        goods_item_list: vec![GoodsItem {
            item_number: 6,
            item_amount: 7,
            item_data_id: 8,
            customized_item_attribute_1: Vec::new(),
            customized_item_attribute_2: vec![0xB2],
        }],
    }
}

/// How far a `ListGoodsOk` fragment goes before it stops.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cut {
    Goods,
    Restriction,
    Attribute,
    Item,
    Attribute1,
    Attribute2,
    Full,
}

fn list_goods_ok(tid: u64, goods: &[&[u8]], cut: Cut) -> FragmentPacket {
    let mut fp = FragmentPacket::new(AccountInventoryLobbyListGoodsOk::CMD);
    let ok = (|| -> Result<(), contract::EncodeError> {
        fp.compose(&AccountInventoryLobbyListGoodsOk { tid })?;
        fp.start_repeat()?;
        for desc in goods {
            fp.inc_repeat_count()?;
            if cut <= Cut::Goods {
                break;
            }
            fp.compose(&goods_record(desc))?;
            if cut <= Cut::Restriction {
                break;
            }
            fp.compose(&AccountInventoryLobbyBlob { data: &[0xB1] })?;
            if cut <= Cut::Attribute {
                break;
            }
            fp.compose(&AccountInventoryLobbyBlob { data: &[] })?;
            fp.start_repeat()?;
            fp.inc_repeat_count()?;
            if cut <= Cut::Item {
                fp.pop_repeat_count()?;
                break;
            }
            fp.compose(&AccountInventoryLobbyGoodsItem {
                item_number: 6,
                item_amount: 7,
                item_data_id: 8,
            })?;
            if cut <= Cut::Attribute1 {
                fp.pop_repeat_count()?;
                break;
            }
            fp.compose(&AccountInventoryLobbyBlob { data: &[] })?;
            if cut <= Cut::Attribute2 {
                fp.pop_repeat_count()?;
                break;
            }
            fp.compose(&AccountInventoryLobbyBlob { data: &[0xB2] })?;
            fp.pop_repeat_count()?;
        }
        fp.pop_repeat_count()?;
        Ok(())
    })();
    assert!(ok.is_ok());
    fp
}

fn service_item(n: u64) -> (AccountInventoryLobbyServiceItem, LobbyLobbyGateLobbyServiceItem) {
    (
        AccountInventoryLobbyServiceItem {
            owner_pc_id: n,
            instance_id: n + 1,
            label_id: n + 2,
            data_id: 0xFFFF_FFFE,
            state: 3,
        },
        LobbyLobbyGateLobbyServiceItem {
            owner_pc_id: n,
            instance_id: n + 1,
            label_id: n + 2,
            data_id: -2,
            state: 3,
        },
    )
}

/// A fragment packet: the head, a count of `count` and `items` service items.
fn item_list<P: Command + proto::Fields>(
    head: &P,
    count: u16,
    items: &[AccountInventoryLobbyServiceItem],
) -> FragmentPacket {
    let mut fp = FragmentPacket::new(P::CMD);
    let ok = (|| -> Result<(), contract::EncodeError> {
        fp.compose(head)?;
        fp.start_repeat()?;
        for _ in 0..count {
            fp.inc_repeat_count()?;
        }
        for item in items {
            fp.compose(item)?;
        }
        fp.pop_repeat_count()?;
        Ok(())
    })();
    assert!(ok.is_ok());
    fp
}

// ---- LobbyDaemon start, the timers and the session events of the channel ----

#[test]
fn on_start_account_inventory_off_makes_no_channel() {
    let h = daemon(&config());
    assert!(h.service.acciv.is_none());
}

#[test]
fn on_start_account_inventory_other_shard_makes_no_channel() {
    let mut h = H::with_shard(
        &ai_config(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    assert!(!h.feed(Event::Start).contains(&Recorded::Connect {
        link: ACCOUNT_INVENTORY_LINK
    }));
    assert!(h.service.acciv.is_none());
}

#[test]
fn on_start_account_inventory_connects_and_sets_timers() {
    let mut h = H::with_shard(
        &ai_config(),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    let rec = h.feed(Event::Start);
    assert!(rec.contains(&Recorded::Connect {
        link: ACCOUNT_INVENTORY_LINK
    }));
    assert!(
        rec.iter().any(
            |r| matches!(r, Recorded::SetTimer { token, .. } if *token == ACCOUNT_INVENTORY_START_TIMER)
        )
    );
    assert!(
        rec.iter()
            .any(|r| matches!(r, Recorded::SetTimer { token, .. } if *token == ACCOUNT_INVENTORY_TICK_TIMER))
    );
    assert!(channel(&h).start_wait);
    assert_eq!(channel(&h).tran.tran_lifetime, 30_000);
}

#[test]
fn start_timer_with_no_hello_shuts_down() {
    let mut h = daemon(&ai_config());
    h.advance(5_000);
    assert_eq!(
        h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_START_TIMER
        }),
        vec![Recorded::Shutdown]
    );
}

#[test]
fn start_timer_after_hello_does_nothing() {
    let mut h = ai_daemon();
    assert!(!channel(&h).start_wait);
    h.advance(5_000);
    assert!(
        h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_START_TIMER
        })
        .is_empty()
    );
}

#[test]
fn on_connect_sends_hello_req() {
    let mut h = daemon(&ai_config());
    assert_eq!(
        connect(&mut h),
        vec![send(
            ai(),
            &AccountInventoryLobbyHelloReq {
                packet_version: 9,
                version: 0,
                wid: WORLD_ID,
            }
        )]
    );
    assert!(channel(&h).channel.is_connected());
}

#[test]
fn on_connect_failed_keeps_channel() {
    let mut h = daemon(&ai_config());
    assert!(
        h.feed(Event::ConnectFailed {
            link: ACCOUNT_INVENTORY_LINK
        })
        .is_empty()
    );
    assert!(!channel(&h).channel.is_connected());
}

#[test]
fn on_close_drops_session_and_keeps_gate() {
    let mut h = ai_daemon();
    assert!(
        h.feed(Event::Closed {
            session: ai(),
            reason: CloseReason::Remote
        })
        .is_empty()
    );
    assert!(!channel(&h).channel.is_connected());
    assert!(h.service.lobby_gates().by_session(gate()).is_some());
}

#[test]
fn on_accept_refuses() {
    let peer = "127.0.0.1:9".parse().unwrap_or_else(|_| unreachable!());
    assert!(!LobbyDaemon::account_inventory_session_handler_on_accept(
        ai(),
        peer
    ));
}

// ---- AccountInventorySessionHandler::PacketHandler ----

#[test]
fn packet_handler_invalid_command_closes_session() {
    for cmd in [0, 0x25] {
        let mut h = ai_daemon();
        assert_eq!(
            h.packet(ai(), cmd, &[]),
            vec![Recorded::Close {
                session: ai(),
                mode: CloseMode::Abort
            }]
        );
    }
}

#[test]
fn packet_handler_handler_not_exists_closes_session() {
    let mut h = ai_daemon();
    let cmd = AccountInventoryLobbyHelloReq::CMD;
    assert_eq!(
        h.packet(ai(), cmd, &[]),
        vec![Recorded::Close {
            session: ai(),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn hello_fail_closes_session() {
    for body in [vec![], 4_i16.to_le_bytes().to_vec()] {
        let mut h = daemon(&ai_config());
        connect(&mut h);
        assert_eq!(
            h.packet(ai(), AccountInventoryLobbyHelloFail::CMD, &body),
            vec![Recorded::Close {
                session: ai(),
                mode: CloseMode::Abort
            }]
        );
        assert!(channel(&h).start_wait);
    }
}

#[test]
fn fragment_concatenate_fail_keeps_session() {
    let mut h = ai_daemon();
    assert!(
        h.packet(ai(), AccountInventoryLobbyListGoodsOk::CMD, &[0, 0])
            .is_empty()
    );
}

// ---- the plain handlers: decompose fail and execute fail ----

#[test]
fn handlers_decompose_fail_keep_session() {
    use AccountInventoryLobbyMainPacketCommand as C;
    let cmds = [
        C::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_FAIL_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_FAIL_CMD,
    ];
    let mut h = ai_daemon();
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let kind = CliSessionJobKind::GetGoodsCount(GetGoodsCountJob::new(lgate()));
    let (jobid, _) = start(&mut h, clikey, kind, GetGoodsCountJob::TASK_INIT, TaskParam::None);
    let tid_only = [
        C::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_OK_CMD,
    ];
    for cmd in cmds {
        assert!(h.packet(ai(), cmd.0, &[]).is_empty(), "cmd {}", cmd.0);
        if !tid_only.contains(&cmd) {
            // A tid and no more: the read of the next field fails.
            assert!(
                h.packet(ai(), cmd.0, &jobid.to_le_bytes()).is_empty(),
                "cmd {}",
                cmd.0
            );
        }
        assert!(waits(&h, jobid), "cmd {}", cmd.0);
    }
}

#[test]
fn handlers_execute_fail_keep_session() {
    let mut h = ai_daemon();
    let tid = 0x77;
    let reason = reason(3);
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyGetGoodsCountOk { tid, count: 1 }
        )
        .is_empty()
    );
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyGetGoodsCountFail { tid, reason }
        )
        .is_empty()
    );
    assert!(feed_packet(&mut h, ai(), &AccountInventoryLobbyListGoodsFail { tid, reason }).is_empty());
    assert!(feed_packet(&mut h, ai(), &AccountInventoryLobbyTakeGoodsFail { tid, reason }).is_empty());
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyRetrieveLobbyServiceItemListFail { tid, reason }
        )
        .is_empty()
    );
    let ok = AccountInventoryLobbyRetrieveSingleWarehouseItemOk {
        tid,
        owner_pc_id: 1,
        instance_id: 2,
        label_id: 3,
        data_id: 4,
        state: 5,
    };
    assert!(feed_packet(&mut h, ai(), &ok).is_empty());
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyRetrieveSingleWarehouseItemFail { tid, reason }
        )
        .is_empty()
    );
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyTryWarehouseItemConsumptionOk { tid }
        )
        .is_empty()
    );
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyTryWarehouseItemConsumptionFail { tid, reason }
        )
        .is_empty()
    );
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyFinishWarehouseItemConsumptionOk { tid }
        )
        .is_empty()
    );
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyFinishWarehouseItemConsumptionFail { tid, reason }
        )
        .is_empty()
    );
    assert!(feed_packet(&mut h, ai(), &AccountInventoryLobbyConsumeWarehouseItemOk { tid }).is_empty());
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyConsumeWarehouseItemFail { tid, reason }
        )
        .is_empty()
    );
    let ok = AccountInventoryLobbyRetrieveCharacterGoodsCountOk {
        tid,
        goods_count: 1,
        taked_goods_count: 2,
    };
    assert!(feed_packet(&mut h, ai(), &ok).is_empty());
    assert!(
        feed_packet(
            &mut h,
            ai(),
            &AccountInventoryLobbyRetrieveCharacterGoodsCountFail { tid, reason }
        )
        .is_empty()
    );
    assert!(feed_fragment_last(&mut h, &mut list_goods_ok(tid, &[], Cut::Full)).is_empty());
    let head = AccountInventoryLobbyTakeGoodsOk { tid };
    assert!(feed_fragment_last(&mut h, &mut item_list(&head, 0, &[])).is_empty());
    let head = AccountInventoryLobbyRetrieveLobbyServiceItemListOk { tid, search_count: 0 };
    assert!(feed_fragment_last(&mut h, &mut item_list(&head, 0, &[])).is_empty());
}

#[test]
fn cancel_warehouse_item_consumption_handlers_do_nothing() {
    use AccountInventoryLobbyMainPacketCommand as C;
    let mut h = ai_daemon();
    for cmd in [
        C::ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD,
        C::ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD,
    ] {
        assert!(h.packet(ai(), cmd.0, &[1, 2, 3]).is_empty());
    }
}

// ---- GetGoodsCountJob ----

fn get_goods_count(h: &mut H, state: CliState) -> (u64, u64, Vec<Rec>) {
    let clikey = seed(h, state, at_gate());
    let kind = CliSessionJobKind::GetGoodsCount(GetGoodsCountJob::new(lgate()));
    let (jobid, rec) = start(h, clikey, kind, GetGoodsCountJob::TASK_INIT, TaskParam::None);
    (clikey, jobid, rec)
}

fn goods_count_fail(cli_key: u64, reason: R) -> Rec {
    send(gate(), &LobbyLobbyGateGetGoodsCountFail { cli_key, reason })
}

#[test]
fn get_goods_count_job_init_invalid_state() {
    let mut h = ai_daemon();
    let (clikey, jobid, rec) = get_goods_count(&mut h, CliState::S5_2);
    assert_eq!(
        rec,
        vec![goods_count_fail(clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
    assert!(!waits(&h, jobid));
}

#[test]
fn get_goods_count_job_init_no_account_inventory() {
    let mut h = daemon(&config());
    let (clikey, jobid, rec) = get_goods_count(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![goods_count_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
    assert!(!waits(&h, jobid));
}

#[test]
fn get_goods_count_job_req_unsent() {
    // The channel exists, but it has no session.
    let mut h = daemon(&ai_config());
    let (clikey, jobid, rec) = get_goods_count(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![goods_count_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
    assert!(!waits(&h, jobid));
    assert_eq!(tran_count(&h), 0);
}

#[test]
fn get_goods_count_job_ok() {
    for state in [CliState::S2_0, CliState::S1_3] {
        let mut h = ai_daemon();
        let (clikey, jobid, rec) = get_goods_count(&mut h, state);
        let req = AccountInventoryLobbyGetGoodsCountReq {
            tid: jobid,
            account: account(&h, clikey),
        };
        assert_eq!(rec, vec![send(ai(), &req)]);
        assert!(waits(&h, jobid));
        assert_eq!(tran_count(&h), 1);
        let ok = AccountInventoryLobbyGetGoodsCountOk { tid: jobid, count: 4 };
        assert_eq!(
            feed_packet(&mut h, ai(), &ok),
            vec![send(
                gate(),
                &LobbyLobbyGateGetGoodsCountOk {
                    cli_key: clikey,
                    count: 4
                }
            )]
        );
        assert!(!waits(&h, jobid));
        assert_eq!(tran_count(&h), 0);
    }
}

#[test]
fn get_goods_count_job_fail_maps_reason() {
    for (from, to) in [
        (3, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (5, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (9, R::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = get_goods_count(&mut h, CliState::S2_0);
        let fail = AccountInventoryLobbyGetGoodsCountFail {
            tid: jobid,
            reason: reason(from),
        };
        assert_eq!(
            feed_packet(&mut h, ai(), &fail),
            vec![goods_count_fail(clikey, to)]
        );
        assert!(!waits(&h, jobid));
        assert_eq!(tran_count(&h), 0);
    }
}

#[test]
fn get_goods_count_job_invalid_param() {
    for task in [GetGoodsCountJob::TASK_OK, GetGoodsCountJob::TASK_FAIL] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = get_goods_count(&mut h, CliState::S2_0);
        assert_eq!(
            execute(&mut h, jobid, task, TaskParam::None),
            vec![goods_count_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert!(!waits(&h, jobid));
        assert_eq!(tran_count(&h), 0);
    }
}

#[test]
fn get_goods_count_job_timeout() {
    let mut h = ai_daemon();
    let (clikey, jobid, _) = get_goods_count(&mut h, CliState::S2_0);
    h.advance(29_999);
    let rec = h.feed(Event::Timer {
        token: ACCOUNT_INVENTORY_TICK_TIMER,
    });
    assert!(!rec.contains(&goods_count_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)));
    h.advance(1);
    let rec = h.feed(Event::Timer {
        token: ACCOUNT_INVENTORY_TICK_TIMER,
    });
    assert!(rec.contains(&goods_count_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)));
    assert!(
        rec.iter()
            .any(|r| matches!(r, Recorded::SetTimer { token, .. } if *token == ACCOUNT_INVENTORY_TICK_TIMER))
    );
    assert!(!waits(&h, jobid));
    assert_eq!(tran_count(&h), 0);
}

// ---- ListGoodsJob and HandleAccountInventoryLobby_ListGoodsOk ----

fn list_goods(h: &mut H, state: CliState, language_code: u8) -> (u64, u64, Vec<Rec>) {
    let clikey = seed(h, state, at_gate());
    let kind = CliSessionJobKind::ListGoods(ListGoodsJob::new(lgate()));
    let (jobid, rec) = start(
        h,
        clikey,
        kind,
        ListGoodsJob::TASK_INIT,
        TaskParam::Char(language_code),
    );
    (clikey, jobid, rec)
}

fn list_goods_fail(cli_key: u64, reason: R) -> Rec {
    send(gate(), &LobbyLobbyGateListGoodsFail { cli_key, reason })
}

#[test]
fn list_goods_job_init_invalid_state() {
    let mut h = ai_daemon();
    let (clikey, _, rec) = list_goods(&mut h, CliState::S1_3, 2);
    assert_eq!(
        rec,
        vec![list_goods_fail(clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
}

#[test]
fn list_goods_job_init_no_account_inventory() {
    let mut h = daemon(&config());
    let (clikey, _, rec) = list_goods(&mut h, CliState::S2_0, 2);
    assert_eq!(
        rec,
        vec![list_goods_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
}

#[test]
fn list_goods_job_req_unsent() {
    let mut h = daemon(&ai_config());
    let (clikey, _, rec) = list_goods(&mut h, CliState::S2_0, 2);
    assert_eq!(
        rec,
        vec![list_goods_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
}

#[test]
fn list_goods_job_ok_in_two_frames() {
    let mut h = ai_daemon();
    let (clikey, jobid, rec) = list_goods(&mut h, CliState::S2_0, 2);
    let req = AccountInventoryLobbyListGoodsReq {
        tid: jobid,
        account: account(&h, clikey),
        language_code: 2,
    };
    assert_eq!(rec, vec![send(ai(), &req)]);
    let desc = [0x41_u8, 0].repeat(200);
    let goods: Vec<&[u8]> = vec![&desc; 12];
    let mut fp = list_goods_ok(jobid, &goods, Cut::Full);
    let recs = feed_fragment(&mut h, &mut fp);
    assert!(recs.len() >= 2);
    assert!(recs.iter().rev().skip(1).all(Vec::is_empty));
    let list = vec![goods_value(&desc); 12];
    let expect = gate_out(&mut h, |cx| lgate().send_list_goods_ok(cx, clikey, &list));
    assert_eq!(recs.last(), Some(&expect));
    assert!(!waits(&h, jobid));
}

#[test]
fn list_goods_ok_decompose_fail_keeps_job() {
    let mut h = ai_daemon();
    let (_, jobid, _) = list_goods(&mut h, CliState::S2_0, 2);
    for cut in [
        Cut::Goods,
        Cut::Restriction,
        Cut::Attribute,
        Cut::Item,
        Cut::Attribute1,
        Cut::Attribute2,
    ] {
        assert!(feed_fragment_last(&mut h, &mut list_goods_ok(jobid, &[b""], cut)).is_empty());
    }
    // An empty payload: the tid read fails.
    let mut fp = FragmentPacket::new(AccountInventoryLobbyListGoodsOk::CMD);
    assert!(feed_fragment_last(&mut h, &mut fp).is_empty());
    assert!(waits(&h, jobid));
}

#[test]
fn list_goods_job_fail_maps_reason() {
    for (from, to) in [
        (3, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (5, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (4, R::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = list_goods(&mut h, CliState::S2_0, 2);
        let fail = AccountInventoryLobbyListGoodsFail {
            tid: jobid,
            reason: reason(from),
        };
        assert_eq!(
            feed_packet(&mut h, ai(), &fail),
            vec![list_goods_fail(clikey, to)]
        );
    }
}

#[test]
fn list_goods_job_invalid_param_and_timeout() {
    for task in [
        ListGoodsJob::TASK_OK,
        ListGoodsJob::TASK_FAIL,
        ListGoodsJob::TASK_TIMEOUT,
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = list_goods(&mut h, CliState::S2_0, 2);
        assert_eq!(
            execute(&mut h, jobid, task, TaskParam::Int(1)),
            vec![list_goods_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert!(!waits(&h, jobid));
    }
}

// ---- TakeGoodsJob and HandleAccountInventoryLobby_TakeGoodsOk ----

fn take_goods(h: &mut H, state: CliState, goods_id: u64) -> (u64, u64, Vec<Rec>) {
    let clikey = seed(h, state, at_gate());
    let kind = CliSessionJobKind::TakeGoods(TakeGoodsJob::new(lgate(), goods_id));
    let (jobid, rec) = start(h, clikey, kind, TakeGoodsJob::TASK_INIT, TaskParam::None);
    (clikey, jobid, rec)
}

fn take_goods_fail(cli_key: u64, reason: R) -> Rec {
    send(gate(), &LobbyLobbyGateTakeGoodsFail { cli_key, reason })
}

#[test]
fn take_goods_job_init_fails() {
    let mut h = ai_daemon();
    let (clikey, _, rec) = take_goods(&mut h, CliState::S5_2, 0);
    assert_eq!(
        rec,
        vec![take_goods_fail(clikey, R::LOBBYLOBBYGATE_INVALID_PARAMETER)]
    );
    let mut h = ai_daemon();
    let (clikey, _, rec) = take_goods(&mut h, CliState::S1_3, 5);
    assert_eq!(
        rec,
        vec![take_goods_fail(clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
    let mut h = daemon(&config());
    let (clikey, _, rec) = take_goods(&mut h, CliState::S2_0, 5);
    assert_eq!(
        rec,
        vec![take_goods_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
    let mut h = daemon(&ai_config());
    let (clikey, _, rec) = take_goods(&mut h, CliState::S2_0, 5);
    assert_eq!(
        rec,
        vec![take_goods_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
}

#[test]
fn take_goods_job_ok() {
    let mut h = ai_daemon();
    let (clikey, jobid, rec) = take_goods(&mut h, CliState::S2_0, 5);
    let req = AccountInventoryLobbyTakeGoodsReq {
        tid: jobid,
        account: account(&h, clikey),
        goods_id: 5,
    };
    assert_eq!(rec, vec![send(ai(), &req)]);
    let (a, b) = service_item(0x10);
    let mut fp = item_list(&AccountInventoryLobbyTakeGoodsOk { tid: jobid }, 1, &[a]);
    let rec = feed_fragment_last(&mut h, &mut fp);
    let expect = gate_out(&mut h, |cx| lgate().send_take_goods_ok(cx, clikey, 5, &[b]));
    assert_eq!(rec, expect);
    assert!(!waits(&h, jobid));
}

#[test]
fn take_goods_ok_decompose_fail_keeps_job() {
    let mut h = ai_daemon();
    let (_, jobid, _) = take_goods(&mut h, CliState::S2_0, 5);
    let mut fp = item_list(&AccountInventoryLobbyTakeGoodsOk { tid: jobid }, 1, &[]);
    assert!(feed_fragment_last(&mut h, &mut fp).is_empty());
    let mut fp = FragmentPacket::new(AccountInventoryLobbyTakeGoodsOk::CMD);
    assert!(feed_fragment_last(&mut h, &mut fp).is_empty());
    assert!(waits(&h, jobid));
}

#[test]
fn take_goods_job_fail_maps_reason() {
    for (from, to) in [
        (3, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (5, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (15, R(166)),
        (19, R(170)),
        (20, R::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = take_goods(&mut h, CliState::S2_0, 5);
        let fail = AccountInventoryLobbyTakeGoodsFail {
            tid: jobid,
            reason: reason(from),
        };
        assert_eq!(
            feed_packet(&mut h, ai(), &fail),
            vec![take_goods_fail(clikey, to)]
        );
    }
}

#[test]
fn take_goods_job_invalid_param_and_timeout() {
    for task in [
        TakeGoodsJob::TASK_OK,
        TakeGoodsJob::TASK_FAIL,
        TakeGoodsJob::TASK_TIMEOUT,
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = take_goods(&mut h, CliState::S2_0, 5);
        assert_eq!(
            execute(&mut h, jobid, task, TaskParam::None),
            vec![take_goods_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
    }
}

// ---- ListLobbyServiceItemJob and HandleAccountInventoryLobby_RetrieveLobbyServiceItemListOk ----

fn list_items(h: &mut H, state: CliState) -> (u64, u64, Vec<Rec>) {
    let clikey = seed(h, state, at_gate());
    let kind = CliSessionJobKind::ListLobbyServiceItem(ListLobbyServiceItemJob::new(lgate(), 4, -9));
    let (jobid, rec) = start(
        h,
        clikey,
        kind,
        ListLobbyServiceItemJob::TASK_INIT,
        TaskParam::None,
    );
    (clikey, jobid, rec)
}

fn list_items_fail(cli_key: u64, reason: R) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateListLobbyServiceItemInfoFail {
            cli_key,
            search_type: 4,
            reason,
        },
    )
}

#[test]
fn list_lobby_service_item_job_init_fails() {
    let mut h = ai_daemon();
    let (clikey, _, rec) = list_items(&mut h, CliState::S5_2);
    assert_eq!(
        rec,
        vec![list_items_fail(clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
    let mut h = daemon(&config());
    let (clikey, _, rec) = list_items(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![list_items_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
    let mut h = daemon(&ai_config());
    let (clikey, _, rec) = list_items(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![list_items_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
}

#[test]
fn list_lobby_service_item_job_ok() {
    for state in [CliState::S2_0, CliState::S1_3] {
        let mut h = ai_daemon();
        let (clikey, jobid, rec) = list_items(&mut h, state);
        let req = AccountInventoryLobbyRetrieveLobbyServiceItemListReq {
            tid: jobid,
            account: account(&h, clikey),
            search_type: 4,
            search_key: -9,
        };
        assert_eq!(rec, vec![send(ai(), &req)]);
        let (a1, b1) = service_item(0x10);
        let (a2, b2) = service_item(0x20);
        let head = AccountInventoryLobbyRetrieveLobbyServiceItemListOk {
            tid: jobid,
            search_count: 8,
        };
        let rec = feed_fragment_last(&mut h, &mut item_list(&head, 2, &[a1, a2]));
        let expect = gate_out(&mut h, |cx| {
            lgate().send_list_lobby_service_item_info_ok(cx, clikey, 4, 8, &[b1, b2])
        });
        assert_eq!(rec, expect);
        assert!(!waits(&h, jobid));
    }
}

#[test]
fn retrieve_lobby_service_item_list_ok_decompose_fail() {
    let mut h = ai_daemon();
    let (_, jobid, _) = list_items(&mut h, CliState::S2_0);
    let head = AccountInventoryLobbyRetrieveLobbyServiceItemListOk {
        tid: jobid,
        search_count: 8,
    };
    assert!(feed_fragment_last(&mut h, &mut item_list(&head, 1, &[])).is_empty());
    assert!(waits(&h, jobid));
    // BUG kept: an empty payload is not checked. The tid is 0, so no job takes it.
    let mut fp = FragmentPacket::new(AccountInventoryLobbyRetrieveLobbyServiceItemListOk::CMD);
    assert!(feed_fragment_last(&mut h, &mut fp).is_empty());
    assert!(waits(&h, jobid));
}

#[test]
fn list_lobby_service_item_job_fail_maps_reason() {
    for (from, to) in [
        (3, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (5, R::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = list_items(&mut h, CliState::S2_0);
        let fail = AccountInventoryLobbyRetrieveLobbyServiceItemListFail {
            tid: jobid,
            reason: reason(from),
        };
        assert_eq!(
            feed_packet(&mut h, ai(), &fail),
            vec![list_items_fail(clikey, to)]
        );
    }
}

#[test]
fn list_lobby_service_item_job_invalid_param_and_timeout() {
    for task in [
        ListLobbyServiceItemJob::TASK_OK,
        ListLobbyServiceItemJob::TASK_FAIL,
        ListLobbyServiceItemJob::TASK_TIMEOUT,
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = list_items(&mut h, CliState::S2_0);
        assert_eq!(
            execute(&mut h, jobid, task, TaskParam::None),
            vec![list_items_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
    }
}

// ---- GetLobbyServiceItemJob and HandleAccountInventoryLobby_RetrieveSingleWarehouseItemOk ----

fn get_item(h: &mut H, state: CliState) -> (u64, u64, Vec<Rec>) {
    let clikey = seed(h, state, at_gate());
    let kind = CliSessionJobKind::GetLobbyServiceItem(GetLobbyServiceItemJob::new(lgate(), 0x55));
    let (jobid, rec) = start(
        h,
        clikey,
        kind,
        GetLobbyServiceItemJob::TASK_INIT,
        TaskParam::None,
    );
    (clikey, jobid, rec)
}

fn get_item_fail(cli_key: u64, reason: R) -> Rec {
    send(
        gate(),
        &LobbyLobbyGateGetLobbyServiceItemInfoFail {
            cli_key,
            item_instance_id: 0x55,
            reason,
        },
    )
}

#[test]
fn get_lobby_service_item_job_init_fails() {
    let mut h = ai_daemon();
    let (clikey, _, rec) = get_item(&mut h, CliState::S1_3);
    assert_eq!(
        rec,
        vec![get_item_fail(clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
    );
    let mut h = daemon(&config());
    let (clikey, _, rec) = get_item(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![get_item_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
    let mut h = daemon(&ai_config());
    let (clikey, _, rec) = get_item(&mut h, CliState::S2_0);
    assert_eq!(
        rec,
        vec![get_item_fail(clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
    );
}

#[test]
fn get_lobby_service_item_job_ok() {
    let mut h = ai_daemon();
    let (clikey, jobid, rec) = get_item(&mut h, CliState::S2_0);
    let req = AccountInventoryLobbyRetrieveSingleWarehouseItemReq {
        tid: jobid,
        item_instance_id: 0x55,
        account: account(&h, clikey),
        owner_pc_id: 0,
    };
    assert_eq!(rec, vec![send(ai(), &req)]);
    let (_, item) = service_item(0x30);
    let ok = AccountInventoryLobbyRetrieveSingleWarehouseItemOk {
        tid: jobid,
        owner_pc_id: 0x30,
        instance_id: 0x31,
        label_id: 0x32,
        data_id: 0xFFFF_FFFE,
        state: 3,
    };
    let rec = feed_packet(&mut h, ai(), &ok);
    let expect = gate_out(&mut h, |cx| {
        lgate().send_get_lobby_service_item_info_ok(cx, clikey, &item)
    });
    assert_eq!(rec, expect);
    assert!(!waits(&h, jobid));
}

#[test]
fn get_lobby_service_item_job_null_item() {
    let mut h = ai_daemon();
    let (clikey, jobid, _) = get_item(&mut h, CliState::S2_0);
    assert_eq!(
        execute(
            &mut h,
            jobid,
            GetLobbyServiceItemJob::TASK_OK,
            TaskParam::Item(None)
        ),
        vec![get_item_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
    );
}

#[test]
fn get_lobby_service_item_job_fail_maps_reason() {
    for (from, to) in [
        (3, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
        (20, R(171)),
        (5, R::LOBBYLOBBYGATE_SYSTEM_ERROR),
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = get_item(&mut h, CliState::S2_0);
        let fail = AccountInventoryLobbyRetrieveSingleWarehouseItemFail {
            tid: jobid,
            reason: reason(from),
        };
        assert_eq!(feed_packet(&mut h, ai(), &fail), vec![get_item_fail(clikey, to)]);
    }
}

#[test]
fn get_lobby_service_item_job_invalid_param_and_timeout() {
    for task in [
        GetLobbyServiceItemJob::TASK_OK,
        GetLobbyServiceItemJob::TASK_FAIL,
        GetLobbyServiceItemJob::TASK_TIMEOUT,
    ] {
        let mut h = ai_daemon();
        let (clikey, jobid, _) = get_item(&mut h, CliState::S2_0);
        assert_eq!(
            execute(&mut h, jobid, task, TaskParam::None),
            vec![get_item_fail(clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
    }
}

// ---- HandleAccountInventoryLobby_GoodsInventoryChangedNotify ----

fn notify(
    account: [u8; 16],
    items: &[AccountInventoryLobbyChangedItem],
    count: u16,
    tail: bool,
) -> FragmentPacket {
    let mut fp = FragmentPacket::new(AccountInventoryLobbyGoodsInventoryChangedNotify::CMD);
    let ok = (|| -> Result<(), contract::EncodeError> {
        fp.compose(&AccountInventoryLobbyGoodsInventoryChangedNotify {
            game_account_id: account,
            changed_action_type: 2,
        })?;
        fp.start_repeat()?;
        for _ in 0..count {
            fp.inc_repeat_count()?;
        }
        for item in items {
            fp.compose(item)?;
        }
        fp.pop_repeat_count()?;
        if tail {
            fp.compose(&AccountInventoryLobbyGoodsInventoryChangedTail {
                item_remain: 1,
                goods_label_id_min: 2,
                goods_item_ins_id_min: 3,
            })?;
        }
        Ok(())
    })();
    assert!(ok.is_ok());
    fp
}

#[test]
fn goods_inventory_changed_notify_paths_keep_session() {
    let mut h = ai_daemon();
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let item = AccountInventoryLobbyChangedItem {
        instance_id: 1,
        label_id: 2,
        data_id: 3,
    };
    // An unknown account.
    assert!(feed_fragment_last(&mut h, &mut notify([0xEE; 16], &[item], 1, true)).is_empty());
    // A known account. The presence notify is a stub (❓), so nothing goes out.
    let acc = account(&h, clikey);
    assert!(feed_fragment_last(&mut h, &mut notify(acc, &[item], 1, true)).is_empty());
    // An item read fail.
    assert!(feed_fragment_last(&mut h, &mut notify(acc, &[], 1, true)).is_empty());
    // BUG kept: no tail.
    assert!(feed_fragment_last(&mut h, &mut notify(acc, &[], 0, false)).is_empty());
}

#[test]
fn goods_inventory_changed_notify_goes_to_owner_shard() {
    let shard = ShardInfo {
        id: ShardId(0),
        count: 2,
    };
    let mut h = H::with_shard(&ai_config(), shard);
    let _ = h.feed(Event::Start);
    connect(&mut h);
    let other = (1u64..)
        .map(|n| Id128::from_halves(n, 0xACC1))
        .find(|id| LobbyDaemon::owner_shard(shard, id) == ShardId(1))
        .unwrap_or(Id128::ZERO);
    let item = AccountInventoryLobbyChangedItem {
        instance_id: 1,
        label_id: 2,
        data_id: 3,
    };
    let rec = feed_fragment_last(&mut h, &mut notify(other.0, &[item], 1, true));
    let param = GoodsInventoryChangedNotifyParam {
        changed_action_type: 2,
        items: vec![
            crate::account_inventory_lobby_packet_handler::CharacterInventoryItem {
                instance_id: 1,
                label_id: 2,
                data_id: 3,
            },
        ],
        item_remain: 1,
        goods_label_id_min: 2,
        goods_item_ins_id_min: 3,
    };
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: Msg::AccountInventoryNotify(Box::new(AccountInventoryNotify {
                account: other,
                param
            })),
        }]
    );
}

// ---- a job of shard 1: the send, the response and the send fail go through shard 0 ----

#[test]
fn remote_job_goes_through_shard_0() {
    let c = ai_config();
    let mut h0 = H::with_shard(
        &c,
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h0.feed(Event::Start);
    connect(&mut h0);
    let mut h1 = H::with_shard(
        &c,
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    let (clikey, jobid, rec) = get_goods_count(&mut h1, CliState::S2_0);
    let req = AccountInventoryLobbyGetGoodsCountReq {
        tid: jobid,
        account: account(&h1, clikey),
    };
    let [Recorded::Post { to, msg }] = rec.as_slice() else {
        unreachable!("{rec:?}");
    };
    assert_eq!(*to, Address::Shard(ShardId(0)));
    let Msg::AccountInventorySend(send_msg) = msg else {
        unreachable!();
    };
    assert_eq!(send_msg.tran.map(|t| t.get_tid()), Some(jobid));
    // Shard 0 sends the frame and keeps the transaction.
    let rec = h0.feed(Event::Message {
        from: Origin::Shard(ShardId(1)),
        msg: msg.clone(),
    });
    assert_eq!(rec, vec![send(ai(), &req)]);
    assert_eq!(tran_count(&h0), 1);
    // Shard 0 takes the response and gives it to shard 1.
    let rec = feed_packet(
        &mut h0,
        ai(),
        &AccountInventoryLobbyGetGoodsCountOk { tid: jobid, count: 6 },
    );
    assert_eq!(tran_count(&h0), 0);
    let expect = Msg::AccountInventoryExecute {
        tid: jobid,
        task: GetGoodsCountJob::TASK_OK,
        ack: Box::new(AccountInventoryAck::Int(6)),
    };
    assert_eq!(
        rec,
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: expect.clone()
        }]
    );
    let rec = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: expect,
    });
    let ok = gate_out(&mut h1, |cx| lgate().send_get_goods_count_ok(cx, clikey, 6));
    assert_eq!(rec, ok);
    assert!(!waits(&h1, jobid));
}

#[test]
fn remote_send_fail_expires_on_owner_shard() {
    let c = ai_config();
    // Shard 0 has no session.
    let mut h0 = H::with_shard(
        &c,
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h0.feed(Event::Start);
    let t = LobbyJobTransaction {
        jobid: crate::lobby_job::shard_key(ShardId(1), 5),
        task: GetGoodsCountJob::TASK_TIMEOUT,
        ..LobbyJobTransaction::default()
    };
    let msg = Msg::AccountInventorySend(Box::new(AccountInventorySend {
        frame: vec![1, 0],
        tran: Some(t),
    }));
    let rec = h0.feed(Event::Message {
        from: Origin::Shard(ShardId(1)),
        msg,
    });
    assert_eq!(rec.len(), 1);
    assert!(matches!(
        &rec[0],
        Recorded::Post { to: Address::Shard(ShardId(1)), msg: Msg::AccountInventoryExpire(x) } if x.jobid == t.jobid
    ));
    assert_eq!(tran_count(&h0), 0);
}

#[test]
fn remote_send_fail_gives_timeout_on_job_shard() {
    let c = ai_config();
    // Shard 0 has no session.
    let mut h0 = H::with_shard(
        &c,
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    let _ = h0.feed(Event::Start);
    let mut h1 = H::with_shard(
        &c,
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    let (clikey, jobid, rec) = get_goods_count(&mut h1, CliState::S2_0);
    let [Recorded::Post { msg, .. }] = rec.as_slice() else {
        unreachable!("{rec:?}");
    };
    let rec = h0.feed(Event::Message {
        from: Origin::Shard(ShardId(1)),
        msg: msg.clone(),
    });
    let [Recorded::Post { msg, .. }] = rec.as_slice() else {
        unreachable!("{rec:?}");
    };
    // PARITY: shard 1 already sent the request, so the fail comes as the timeout task.
    let rec = h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: msg.clone(),
    });
    let fail = gate_out(&mut h1, |cx| {
        lgate().send_get_goods_count_fail(cx, clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR)
    });
    assert_eq!(rec, fail);
    assert!(!waits(&h1, jobid));
}

#[test]
fn remote_notify_runs_on_owner_shard() {
    let mut h = ai_daemon();
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let param = GoodsInventoryChangedNotifyParam {
        changed_action_type: 2,
        items: Vec::new(),
        item_remain: 0,
        goods_label_id_min: 0,
        goods_item_ins_id_min: 0,
    };
    let account = Id128(account(&h, clikey));
    for account in [account, Id128([0xEE; 16])] {
        let msg = Msg::AccountInventoryNotify(Box::new(AccountInventoryNotify {
            account,
            param: param.clone(),
        }));
        // The presence notify is a stub (❓), so nothing goes out.
        assert!(
            h.feed(Event::Message {
                from: Origin::Shard(ShardId(0)),
                msg,
            })
            .is_empty()
        );
    }
}

#[test]
fn remote_execute_with_no_job_does_nothing() {
    let mut h = ai_daemon();
    assert!(
        h.feed(Event::Message {
            from: Origin::Shard(ShardId(0)),
            msg: Msg::AccountInventoryExecute {
                tid: 0x99,
                task: 144,
                ack: Box::new(AccountInventoryAck::Short(1)),
            },
        })
        .is_empty()
    );
}

#[test]
fn ack_param_views() {
    let goods = vec![goods_value(b"")];
    let (_, item) = service_item(1);
    let cases = [
        (AccountInventoryAck::None, TaskParam::None),
        (AccountInventoryAck::Int(4), TaskParam::Int(4)),
        (AccountInventoryAck::Short(-4), TaskParam::Short(-4)),
    ];
    for (ack, param) in cases {
        assert_eq!(ack.param(), param);
    }
    let ack = AccountInventoryAck::Goods(goods.clone());
    assert_eq!(ack.param(), TaskParam::Goods(&goods));
    let ack = AccountInventoryAck::TakeGoods(vec![item]);
    assert_eq!(ack.param(), TaskParam::TakeGoods(&[item]));
    let ack = AccountInventoryAck::ServiceItemList {
        search_count: 2,
        items: vec![item],
    };
    assert_eq!(
        ack.param(),
        TaskParam::ServiceItemList {
            search_count: 2,
            items: &[item]
        }
    );
    let ack = AccountInventoryAck::Item(item);
    assert_eq!(ack.param(), TaskParam::Item(Some(&item)));
    let ack = AccountInventoryAck::CharacterGoodsCount {
        goods_count: 1,
        taked_goods_count: 2,
    };
    assert_eq!(
        ack.param(),
        TaskParam::CharacterGoodsCount {
            goods_count: 1,
            taked_goods_count: 2
        }
    );
}

// ---- TransactionChannel::TSend (0x7b2b0) ----

fn tran(jobid: u64) -> LobbyJobTransaction {
    LobbyJobTransaction {
        jobid,
        state: 1,
        task: 2,
        ..LobbyJobTransaction::EMPTY
    }
}

#[test]
fn t_send_adds_transaction_and_sends() {
    let mut h = ai_daemon();
    let now = i64::try_from(h.now.0).unwrap_or(i64::MAX);
    let (ok, rec) = h.with_cx(|d, cx| {
        let ch = d.acciv.as_mut().unwrap_or_else(|| unreachable!());
        ch.t_send(cx, tran(5), &[1, 0, 9])
    });
    assert!(ok);
    assert_eq!(
        rec,
        vec![Recorded::Send {
            session: ai(),
            cmd: 1,
            body: vec![9],
        }]
    );
    assert_eq!(tran_count(&h), 1);
    let mut expired = Vec::new();
    // The transaction expires after the life time of `tests::config` (30000 ms).
    let ch = h.service.acciv.as_mut().unwrap_or_else(|| unreachable!());
    ch.tran.tick(now + 29_999, |t| expired.push(t));
    assert!(expired.is_empty());
    ch.tran.tick(now + 30_000, |t| expired.push(t));
    assert_eq!(expired.iter().map(|t| t.jobid).collect::<Vec<_>>(), vec![5]);
}

#[test]
fn t_send_no_manager_fails() {
    let mut h = daemon(&config());
    let mut ch = AccountInventoryChannel::default();
    let (ok, rec) = h.with_cx(|_, cx| ch.t_send(cx, tran(5), &[1, 0, 9]));
    assert!(!ok);
    assert_eq!(rec, vec![]);
}

#[test]
fn t_send_send_fail_removes_transaction() {
    let mut h = daemon(&config());
    let mut ch = AccountInventoryChannel::default();
    assert!(ch.tran.initialize_transaction_channel(30_000));
    // No session: the send fails.
    let (ok, rec) = h.with_cx(|_, cx| ch.t_send(cx, tran(5), &[1, 0, 9]));
    assert!(!ok);
    assert_eq!(rec, vec![]);
    assert_eq!(ch.tran.mgr.as_ref().map_or(99, |m| m.len()), 0);
}
