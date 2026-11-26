//! Harness tests of the sale jobs (`sale_jobs.rs`).

use contract::WStr;

use super::*;
use crate::market_db::DbCall;
use crate::market_dealer_define::MarketDealerFailReason as Reason;
use crate::sale_jobs::SaleDbCall;

const TID: u64 = 9;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn wstr(bytes: &[u8]) -> WStr<'_> {
    WStr::from_bytes(bytes).unwrap()
}

/// A valid reserve request. The names borrow from the two buffers.
fn reserve_req<'a>(sale_type: i8, world: &'a [u8], name: &'a [u8]) -> MarketDealerReserveSaleReq<'a> {
    MarketDealerReserveSaleReq {
        tid: TID,
        sale_type,
        seller_wid: 1,
        seller_pc_id: SELLER,
        seller_account_id: [7; 16],
        seller_world_name: wstr(world),
        seller_name: wstr(name),
        sale_price: 1000,
        concurrent_sale_count_bonus: 2,
        accumulated_sale_count_bonus: 3,
    }
}

/// A valid register request for a default item (item type 2).
fn register_req(sale_id: i64, xml: &[u8]) -> MarketDealerRegisterSaleReq<'_> {
    MarketDealerRegisterSaleReq {
        tid: TID,
        sale_id,
        seller_pc_id: SELLER,
        pawn_id: 500,
        sale_duration: 3600,
        item_common_category: 2,
        item_first_category: 1,
        item_second_category: 1,
        item_third_category: 1,
        item_type: 2,
        item_instance_id: 77,
        item_data_id: 8,
        item_level: 1,
        item_exp: 0,
        item_amount: 4,
        item_grade: 1,
        item_equip_level: 1,
        item_xml_data: wstr(xml),
    }
}

/// The fragment frame of a register request: `[i32 total][payload]`.
fn register_frame(req: &MarketDealerRegisterSaleReq<'_>) -> Vec<u8> {
    let mut payload = Vec::new();
    proto::Fields::fields(req, &mut Writer::new(&mut payload, MAX_BODY)).unwrap();
    let mut frame = i32::try_from(payload.len()).unwrap().to_le_bytes().to_vec();
    frame.extend_from_slice(&payload);
    frame
}

fn register(world: &mut World, s: SessionId, req: &MarketDealerRegisterSaleReq<'_>) -> Vec<Rec> {
    world.raw(s, MarketDealerRegisterSaleReq::CMD, &register_frame(req))
}

/// Reserves one instant sale of the seller. Gives the sale id.
fn reserve(world: &mut World, s: SessionId, sale_type: i8) -> i64 {
    let (w, n) = (utf16("world"), utf16("seller"));
    let recs = world.send(s, &reserve_req(sale_type, &w, &n));
    only::<MarketDealerReserveSaleOk>(&recs, s).sale_id
}

fn ids(sale_id: i64, seller_pc_id: i64) -> (u64, i64, i64) {
    (TID, sale_id, seller_pc_id)
}

macro_rules! fail_reason {
    ($fail:ident, $recs:expr, $s:expr) => {{
        let fail: $fail = only(&$recs, $s);
        assert_eq!(fail.tid, TID);
        fail.fail_reason
    }};
}

#[test]
fn reserve_sale_checks_the_parameters() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 2);
    // `Initialize` fails: a log line only.
    assert!(
        world
            .raw(s, MarketDealerReserveSaleReq::CMD, &[1, 2, 3])
            .is_empty()
    );
    let (w, n, empty) = (utf16("world"), utf16("seller"), Vec::new());
    let good = reserve_req(2, &w, &n);
    let bad = [
        MarketDealerReserveSaleReq { sale_type: 0, ..good },
        MarketDealerReserveSaleReq { sale_type: 3, ..good },
        MarketDealerReserveSaleReq {
            seller_wid: 0,
            ..good
        },
        MarketDealerReserveSaleReq {
            seller_pc_id: 0,
            ..good
        },
        MarketDealerReserveSaleReq {
            seller_account_id: [0; 16],
            ..good
        },
        MarketDealerReserveSaleReq {
            seller_world_name: wstr(&empty),
            ..good
        },
        MarketDealerReserveSaleReq {
            seller_name: wstr(&empty),
            ..good
        },
        MarketDealerReserveSaleReq {
            sale_price: 0,
            ..good
        },
    ];
    for req in bad {
        let recs = world.send(s, &req);
        assert_eq!(
            fail_reason!(MarketDealerReserveSaleFail, recs, s),
            Reason::MARKETDEALER_RESERVESALEFAIL_INVALID_PARAMETER,
            "{req:?}"
        );
    }
    assert!(world.store().calls.iter().all(|name| *name != "ReserveSale"));
    // A name of 33 units does not fit: `Initialize` fails.
    let long = utf16(&"x".repeat(33));
    let req = MarketDealerReserveSaleReq {
        seller_name: wstr(&long),
        ..good
    };
    assert!(world.send(s, &req).is_empty());
}

#[test]
fn reserve_sale_ok_adds_a_reserving_context() {
    let mut world = World::new(InMemoryMarketDb::default());
    world.svc().config.bid_price_unit_ratio = 5;
    world.svc().config.concurrent_sale_count = 10;
    world.svc().config.accumulated_sale_count = 20;
    let s = world.agent(1, 2);
    let (w, n) = (utf16("world"), utf16("seller"));
    // The job has the config counts plus the bonus values.
    let recs = world
        .h
        .packet(s, MarketDealerReserveSaleReq::CMD, &body(&reserve_req(2, &w, &n)));
    let [
        Recorded::Job {
            job: Job::Db(DbCall::Sale(SaleDbCall::ReserveSale(to, job))),
        },
    ] = &recs[..]
    else {
        panic!("{recs:?}");
    };
    assert_eq!(*to, s);
    assert_eq!(
        (
            job.concurrent_sale_count,
            job.accumulated_sale_count,
            job.rule_reset_time
        ),
        (12, 23, 6)
    );
    let recs = world.run(recs);
    let ok: MarketDealerReserveSaleOk = only(&recs, s);
    assert_eq!((ok.tid, ok.sale_id), (TID, 1));
    let context = world.svc().sale_context_manager.get_context(1).unwrap().clone();
    let info = &context.sale_info;
    assert_eq!(info.sale_status, SaleStatus::SALESTATUS_RESERVING);
    assert_eq!(
        (info.sale_price, info.unit_price, info.bid_unit_price),
        (1000, 1000, 0)
    );
    assert_eq!(info.seller.participant_name, "seller");
    assert_eq!(info.seller.participant_world_name, "world");
    assert_eq!(info.seller.participant_account_id, [7; 16]);
    assert!(!context.busy);
    // An auction has a bid unit price: 5 % of the sale price.
    let auction = reserve(&mut world, s, 1);
    let info = &world
        .svc()
        .sale_context_manager
        .get_context(auction)
        .unwrap()
        .sale_info;
    assert_eq!((info.sale_type, info.bid_unit_price), (1, 50));
    // A sale with no time context: the reservation has no expiration.
    assert_eq!(world.svc().sale_time_context_manager.context_count(), 0);
}

#[test]
fn reserve_sale_db_errors() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 2);
    let (w, n) = (utf16("world"), utf16("seller"));
    for (error, reason) in [
        (
            DbError::Return(2),
            Reason::MARKETDEALER_RESERVESALEFAIL_EXCEEDED_CONCURRENT_SALE_COUNT,
        ),
        (
            DbError::Return(3),
            Reason::MARKETDEALER_RESERVESALEFAIL_EXCEEDED_ACCUMULATED_SALE_COUNT,
        ),
        (DbError::Return(4), Reason::MARKETDEALER_DB_ERROR),
        (DbError::Failed, Reason::MARKETDEALER_DB_ERROR),
    ] {
        world.store().fail_next = Some(error);
        let recs = world.send(s, &reserve_req(2, &w, &n));
        assert_eq!(fail_reason!(MarketDealerReserveSaleFail, recs, s), reason);
    }
    assert_eq!(world.svc().sale_context_manager.context_count(), 0);
}

#[test]
fn cancel_sale_reservation_branches() {
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(40, 2, 100)],
        ..InMemoryMarketDb::default()
    });
    let s = world.agent(1, 2);
    let sale_id = reserve(&mut world, s, 2);
    let req = |(tid, sale_id, seller_pc_id)| MarketDealerCancelSaleReservationReq {
        tid,
        sale_id,
        seller_pc_id,
    };
    assert!(
        world
            .raw(s, MarketDealerCancelSaleReservationReq::CMD, &[0; 23])
            .is_empty()
    );
    let invalid = Reason::MARKETDEALER_CANCELSALERESERVATIONFAIL_INVALID_PARAMETER;
    let no_such_sale = Reason::MARKETDEALER_CANCELSALERESERVATIONFAIL_NO_SUCH_SALE;
    for (ids, reason) in [
        (ids(0, SELLER), invalid),
        (ids(sale_id, 0), invalid),
        (ids(999, SELLER), no_such_sale),
        // A sale with the status SELLING.
        (ids(40, SELLER), no_such_sale),
        // An other seller.
        (ids(sale_id, SELLER + 1), no_such_sale),
    ] {
        let recs = world.send(s, &req(ids));
        assert_eq!(
            fail_reason!(MarketDealerCancelSaleReservationFail, recs, s),
            reason
        );
    }
    // A DB error keeps the context and clears the busy flag.
    world.store().fail_next = Some(DbError::Return(1));
    let recs = world.send(s, &req(ids(sale_id, SELLER)));
    assert_eq!(
        fail_reason!(MarketDealerCancelSaleReservationFail, recs, s),
        Reason::MARKETDEALER_DB_ERROR
    );
    assert!(
        !world
            .svc()
            .sale_context_manager
            .get_context(sale_id)
            .unwrap()
            .busy
    );
    let recs = world.send(s, &req(ids(sale_id, SELLER)));
    assert_eq!(only::<MarketDealerCancelSaleReservationOk>(&recs, s).tid, TID);
    assert!(world.svc().sale_context_manager.get_context(sale_id).is_none());
    assert!(world.store().sale.reserved.is_empty());
}

#[test]
fn register_sale_checks() {
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(40, 2, 100)],
        ..InMemoryMarketDb::default()
    });
    let s = world.agent(1, 2);
    let sale_id = reserve(&mut world, s, 2);
    let (empty, xml) = (Vec::new(), utf16("<x/>"));
    let good = register_req(sale_id, &empty);
    // `Initialize` fails: a log line only.
    let mut short = register_frame(&good);
    short.truncate(20);
    short[..4].copy_from_slice(&16i32.to_le_bytes());
    assert!(world.raw(s, MarketDealerRegisterSaleReq::CMD, &short).is_empty());
    let invalid = Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_PARAMETER;
    let cases = [
        (MarketDealerRegisterSaleReq { sale_id: 0, ..good }, invalid),
        (
            MarketDealerRegisterSaleReq {
                seller_pc_id: 0,
                ..good
            },
            invalid,
        ),
        (MarketDealerRegisterSaleReq { pawn_id: 0, ..good }, invalid),
        (
            MarketDealerRegisterSaleReq {
                sale_duration: 0,
                ..good
            },
            invalid,
        ),
        (
            MarketDealerRegisterSaleReq {
                item_common_category: 1,
                ..good
            },
            Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_ITEM_DATA,
        ),
        (
            MarketDealerRegisterSaleReq { item_type: 1, ..good },
            Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_MONEY_ITEM_DATA,
        ),
        (
            MarketDealerRegisterSaleReq {
                item_xml_data: wstr(&xml),
                ..good
            },
            Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_DEFAULT_ITEM_DATA,
        ),
        (
            MarketDealerRegisterSaleReq { item_type: 3, ..good },
            Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_CUSTOM_ITEM_DATA,
        ),
        (
            MarketDealerRegisterSaleReq { sale_id: 999, ..good },
            Reason::MARKETDEALER_REGISTERSALEFAIL_NO_SUCH_SALE,
        ),
        (
            MarketDealerRegisterSaleReq { sale_id: 40, ..good },
            Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_SALE_STATUS,
        ),
        (
            MarketDealerRegisterSaleReq {
                seller_pc_id: SELLER + 1,
                ..good
            },
            Reason::MARKETDEALER_REGISTERSALEFAIL_PCID_IS_NOT_SAME,
        ),
    ];
    for (req, reason) in cases {
        let recs = register(&mut world, s, &req);
        assert_eq!(
            fail_reason!(MarketDealerRegisterSaleFail, recs, s),
            reason,
            "{req:?}"
        );
    }
    assert!(world.store().calls.iter().all(|name| *name != "RegisterSale"));
    // A DB error keeps the reservation.
    world.store().fail_next = Some(DbError::Failed);
    let recs = register(&mut world, s, &good);
    assert_eq!(
        fail_reason!(MarketDealerRegisterSaleFail, recs, s),
        Reason::MARKETDEALER_DB_ERROR
    );
    let context = world.svc().sale_context_manager.get_context(sale_id).unwrap();
    assert_eq!(context.sale_info.sale_status, SaleStatus::SALESTATUS_RESERVING);
    assert!(!context.busy);
}

#[test]
fn register_sale_ok_starts_the_sale() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 2);
    let sale_id = reserve(&mut world, s, 2);
    world.h.advance(5_000);
    let xml = utf16("<item/>");
    let req = MarketDealerRegisterSaleReq {
        item_type: 3,
        item_xml_data: wstr(&xml),
        ..register_req(sale_id, &[])
    };
    // The request comes in two fragment frames.
    let frame = register_frame(&req);
    let (first, rest) = frame.split_at(30);
    assert!(world.raw(s, MarketDealerRegisterSaleReq::CMD, first).is_empty());
    // The marker of the last frame is 0 (`END_DATA`).
    let mut second = 0i32.to_le_bytes().to_vec();
    second.extend_from_slice(rest);
    let recs = world.raw(s, MarketDealerRegisterSaleReq::CMD, &second);
    assert_eq!(only::<MarketDealerRegisterSaleOk>(&recs, s).tid, TID);
    let svc = world.svc();
    let context = svc.sale_context_manager.get_context(sale_id).unwrap();
    let info = &context.sale_info;
    assert_eq!(info.sale_status, SaleStatus::SALESTATUS_SELLING);
    // 1000 / 4 items.
    assert_eq!((info.pawn_id, info.unit_price), (500, 250));
    assert_eq!(info.sale_expiration_time, START + 5 + 3600);
    assert_eq!(context.sale_item_info.item_xml_data, "<item/>");
    assert_eq!(context.sale_item_info.item_amount, 4);
    assert!(!context.busy);
    assert_eq!(svc.sale_time_context_manager.context_count(), 1);
    assert_eq!(world.store().sales.len(), 1);
    // The sale is not a reservation now.
    let recs = register(&mut world, s, &register_req(sale_id, &[]));
    assert_eq!(
        fail_reason!(MarketDealerRegisterSaleFail, recs, s),
        Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_SALE_STATUS
    );
}

/// An instant sale 40 and an auction 50 with two bids; an auction 51 with
/// no bid.
fn selling_store() -> InMemoryMarketDb {
    let mut store = auction_store();
    store.sales.push(sale_row(40, 2, 100));
    store.sales.push(sale_row(51, 1, 100));
    store
}

#[test]
fn update_sale_price_branches() {
    let mut world = World::new(selling_store());
    world.svc().config.bid_price_unit_ratio = 10;
    let s = world.agent(1, 2);
    let reserved = reserve(&mut world, s, 2);
    let req = |(tid, sale_id, seller_pc_id), new_sale_price| MarketDealerUpdateSalePriceReq {
        tid,
        sale_id,
        seller_pc_id,
        new_sale_price,
    };
    assert!(
        world
            .raw(s, MarketDealerUpdateSalePriceReq::CMD, &[0; 31])
            .is_empty()
    );
    let invalid = Reason::MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_PARAMETER;
    for (ids, price, reason) in [
        (ids(0, SELLER), 300, invalid),
        (ids(40, 0), 300, invalid),
        (ids(40, SELLER), 0, invalid),
        (
            ids(999, SELLER),
            300,
            Reason::MARKETDEALER_UPDATESALEPRICEFAIL_NO_SUCH_SALE,
        ),
        (
            ids(reserved, SELLER),
            300,
            Reason::MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_SALE_STATUS,
        ),
        (
            ids(40, SELLER + 1),
            300,
            Reason::MARKETDEALER_UPDATESALEPRICEFAIL_PCID_IS_NOT_SAME,
        ),
        (
            ids(50, SELLER),
            300,
            Reason::MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID,
        ),
    ] {
        let recs = world.send(s, &req(ids, price));
        assert_eq!(fail_reason!(MarketDealerUpdateSalePriceFail, recs, s), reason);
    }
    assert!(world.store().calls.iter().all(|name| *name != "UpdateSalePrice"));
    for (error, reason) in [
        (
            DbError::Return(2),
            Reason::MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID,
        ),
        (DbError::Return(5), Reason::MARKETDEALER_DB_ERROR),
    ] {
        world.store().fail_next = Some(error);
        let recs = world.send(s, &req(ids(40, SELLER), 300));
        assert_eq!(fail_reason!(MarketDealerUpdateSalePriceFail, recs, s), reason);
    }
    let context = world.svc().sale_context_manager.get_context(40).unwrap();
    assert_eq!(context.sale_info.sale_price, 1000);
    assert!(!context.busy);
    // An instant sale: no bid unit price.
    let recs = world.send(s, &req(ids(40, SELLER), 300));
    assert_eq!(only::<MarketDealerUpdateSalePriceOk>(&recs, s).tid, TID);
    let info = &world
        .svc()
        .sale_context_manager
        .get_context(40)
        .unwrap()
        .sale_info;
    assert_eq!(
        (info.sale_price, info.unit_price, info.bid_unit_price),
        (300, 300, 0)
    );
    // An auction with no bid: 10 % of the new price.
    let recs = world.send(s, &req(ids(51, SELLER), 700));
    assert_eq!(only::<MarketDealerUpdateSalePriceOk>(&recs, s).tid, TID);
    let info = &world
        .svc()
        .sale_context_manager
        .get_context(51)
        .unwrap()
        .sale_info;
    assert_eq!(
        (info.sale_price, info.unit_price, info.bid_unit_price),
        (700, 700, 70)
    );
    let row = world
        .store()
        .sales
        .iter()
        .find(|row| row.sale_info.sale_id == 51)
        .unwrap()
        .clone();
    assert_eq!(
        (row.sale_info.sale_price, row.sale_info.bid_unit_price),
        (700, 70)
    );
}

#[test]
fn abandon_sale_checks() {
    let mut world = World::new(selling_store());
    let s = world.agent(1, 2);
    let reserved = reserve(&mut world, s, 2);
    let req = |(tid, sale_id, seller_pc_id)| MarketDealerAbandonSaleReq {
        tid,
        sale_id,
        seller_pc_id,
    };
    assert!(world.raw(s, MarketDealerAbandonSaleReq::CMD, &[0; 23]).is_empty());
    let invalid = Reason::MARKETDEALER_ABANDONSALEFAIL_INVALID_PARAMETER;
    for (ids, reason) in [
        (ids(0, SELLER), invalid),
        (ids(40, 0), invalid),
        (
            ids(999, SELLER),
            Reason::MARKETDEALER_ABANDONSALEFAIL_NO_SUCH_SALE,
        ),
        (
            ids(reserved, SELLER),
            Reason::MARKETDEALER_ABANDONSALEFAIL_INVALID_SALE_STATUS,
        ),
        (
            ids(40, SELLER + 1),
            Reason::MARKETDEALER_ABANDONSALEFAIL_PCID_IS_NOT_SAME,
        ),
        (ids(50, SELLER), Reason::MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID),
    ] {
        let recs = world.send(s, &req(ids));
        assert_eq!(fail_reason!(MarketDealerAbandonSaleFail, recs, s), reason);
    }
    assert!(world.store().calls.iter().all(|name| *name != "AbandonSale"));
    for (error, reason) in [
        (
            DbError::Return(2),
            Reason::MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID,
        ),
        (DbError::Failed, Reason::MARKETDEALER_DB_ERROR),
    ] {
        world.store().fail_next = Some(error);
        let recs = world.send(s, &req(ids(40, SELLER)));
        assert_eq!(fail_reason!(MarketDealerAbandonSaleFail, recs, s), reason);
    }
    let svc = world.svc();
    let context = svc.sale_context_manager.get_context(40).unwrap();
    assert_eq!(context.sale_info.sale_status, SaleStatus::SALESTATUS_SELLING);
    assert!(!context.busy);
    assert_eq!(svc.delivery_context_manager.context_count(), 0);
}

#[test]
fn abandon_sale_ok_returns_the_item() {
    let mut world = World::new(selling_store());
    let market_agent = world.agent(1, 1);
    let s = world.agent(2, 2);
    let times = world.svc().sale_time_context_manager.context_count();
    let recs = world.send(
        s,
        &MarketDealerAbandonSaleReq {
            tid: TID,
            sale_id: 40,
            seller_pc_id: SELLER,
        },
    );
    // The report goes to the market agent, then the reply to the sender.
    assert_eq!(reports(&recs, market_agent), 1, "{recs:?}");
    assert_eq!(sent::<MarketDealerAbandonSaleOk>(&recs, s).len(), 1);
    assert!(matches!(recs.last(), Some(Recorded::Send { session, .. }) if *session == s));
    let svc = world.svc();
    assert!(svc.sale_context_manager.get_context(40).is_none());
    assert_eq!(svc.sale_time_context_manager.context_count(), times - 1);
    let delivery = svc.delivery_context_manager.get_context(1).unwrap();
    let info = &delivery.delivery_info;
    assert_eq!(info.delivery_reason, 3);
    assert_eq!((info.sale_id, info.pawn_id, info.pawn_service_id), (40, 400, 40));
    assert_eq!(info.pawn_owner.participant_pc_id, SELLER);
    assert_eq!(info.recipient.participant_pc_id, SELLER);
    assert_eq!(info.job_status, JobStatus::JOBSTATUS_REPORTING);
    assert_eq!(delivery.delivery_item_info.item_instance_id, 77);
    assert!(world.store().sales.iter().all(|row| row.sale_info.sale_id != 40));
}

#[test]
fn a_sale_request_on_a_busy_sale_waits() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 2);
    let sale_id = reserve(&mut world, s, 2);
    let cancel = MarketDealerCancelSaleReservationReq {
        tid: 1,
        sale_id,
        seller_pc_id: SELLER,
    };
    let first = world
        .h
        .packet(s, MarketDealerCancelSaleReservationReq::CMD, &body(&cancel));
    assert!(matches!(first[..], [Recorded::Job { .. }]));
    assert!(
        world
            .svc()
            .sale_context_manager
            .get_context(sale_id)
            .unwrap()
            .busy
    );
    // The sale is busy. A register request in two frames waits as one frame.
    let frame = register_frame(&register_req(sale_id, &[]));
    let (head, rest) = frame.split_at(40);
    assert!(
        world
            .h
            .packet(s, MarketDealerRegisterSaleReq::CMD, head)
            .is_empty()
    );
    // The marker of the last frame is 0 (`END_DATA`).
    let mut second = 0i32.to_le_bytes().to_vec();
    second.extend_from_slice(rest);
    assert!(
        world
            .h
            .packet(s, MarketDealerRegisterSaleReq::CMD, &second)
            .is_empty()
    );
    // An abandon request waits too.
    let abandon = MarketDealerAbandonSaleReq {
        tid: TID,
        sale_id,
        seller_pc_id: SELLER,
    };
    assert!(
        world
            .h
            .packet(s, MarketDealerAbandonSaleReq::CMD, &body(&abandon))
            .is_empty()
    );
    // The cancel job ends. The two requests run and find no sale.
    let recs = world.run(first);
    assert_eq!(recs.len(), 3, "{recs:?}");
    assert_eq!(sent::<MarketDealerCancelSaleReservationOk>(&recs, s).len(), 1);
    assert_eq!(
        sent::<MarketDealerRegisterSaleFail>(&recs, s)[0].fail_reason,
        Reason::MARKETDEALER_REGISTERSALEFAIL_NO_SUCH_SALE
    );
    assert_eq!(
        sent::<MarketDealerAbandonSaleFail>(&recs, s)[0].fail_reason,
        Reason::MARKETDEALER_ABANDONSALEFAIL_NO_SUCH_SALE
    );
}
