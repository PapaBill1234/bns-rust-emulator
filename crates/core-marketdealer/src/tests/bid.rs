//! Harness tests of the bid jobs (`bid_jobs.rs`).

use contract::WStr;

use super::*;
use crate::error::DbError;
use crate::market_dealer_define::MarketDealerFailReason as Reason;

const TID: u64 = 11;
/// The auction with no bid in [`store`].
const AUCTION: i64 = 51;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The store of `auction_store`, with instant sale 40 and auction 51.
fn store() -> InMemoryMarketDb {
    let mut store = auction_store();
    store.sales.push(sale_row(40, 2, 100));
    store.sales.push(sale_row(AUCTION, 1, 100));
    store
}

fn reserve_frame(sale_id: i64, bidder_pc_id: i64, name: &str, dealing_price: i64) -> Vec<u8> {
    let (world_name, name) = (utf16("world"), utf16(name));
    body(&MarketDealerReserveBidReq {
        tid: TID,
        sale_id,
        bidder_wid: 1,
        bidder_pc_id,
        bidder_account_id: [7; 16],
        bidder_world_name: WStr::from_bytes(&world_name).unwrap(),
        bidder_name: WStr::from_bytes(&name).unwrap(),
        dealing_price,
    })
}

fn reserve_recs(world: &mut World, s: SessionId, sale_id: i64, bidder: i64, price: i64) -> Vec<Rec> {
    let frame = reserve_frame(sale_id, bidder, "bidder", price);
    world.raw(s, MarketDealerReserveBidReq::CMD, &frame)
}

/// Reserves one bid. Gives the bid id.
fn reserve(world: &mut World, s: SessionId, sale_id: i64, bidder: i64, price: i64) -> i64 {
    let recs = reserve_recs(world, s, sale_id, bidder, price);
    only::<MarketDealerReserveBidOk>(&recs, s).bid_id
}

fn register_req(sale_id: i64, bid_id: i64, bidder_pc_id: i64) -> MarketDealerRegisterBidReq {
    MarketDealerRegisterBidReq {
        tid: TID,
        sale_id,
        bid_id,
        bidder_pc_id,
        pawn_id: 5000 + bidder_pc_id,
    }
}

/// Reserves and registers one bid. Gives the bid id.
fn place(world: &mut World, s: SessionId, sale_id: i64, bidder: i64, price: i64) -> i64 {
    let bid_id = reserve(world, s, sale_id, bidder, price);
    let recs = world.send(s, &register_req(sale_id, bid_id, bidder));
    only::<MarketDealerRegisterBidOk>(&recs, s);
    bid_id
}

fn sale(world: &mut World, sale_id: i64) -> &mut crate::sale_context::SaleContext {
    world.svc().sale_context_manager.get_context_mut(sale_id).unwrap()
}

macro_rules! fail_reason {
    ($fail:ident, $recs:expr, $s:expr) => {{
        let fail: $fail = only(&$recs, $s);
        assert_eq!(fail.tid, TID);
        Reason(fail.fail_reason)
    }};
}

#[test]
fn reserve_bid_checks() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    // `Initialize` fails: a log line only.
    assert!(world.raw(s, MarketDealerReserveBidReq::CMD, &[0; 20]).is_empty());
    let invalid = Reason::MARKETDEALER_RESERVEBIDFAIL_INVALID_PARAMETER;
    for frame in [
        reserve_frame(0, 300, "bidder", 1000),
        reserve_frame(AUCTION, 0, "bidder", 1000),
        reserve_frame(AUCTION, 300, "", 1000),
        reserve_frame(AUCTION, 300, "bidder", 0),
    ] {
        let recs = world.raw(s, MarketDealerReserveBidReq::CMD, &frame);
        assert_eq!(fail_reason!(MarketDealerReserveBidFail, recs, s), invalid);
    }
    sale(&mut world, 40).sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    for (sale_id, bidder, price, reason) in [
        (999, 300, 1000, Reason::MARKETDEALER_RESERVEBIDFAIL_NO_SUCH_SALE),
        (
            40,
            300,
            1000,
            Reason::MARKETDEALER_RESERVEBIDFAIL_INVALID_SALE_STATUS,
        ),
        (
            AUCTION,
            SELLER,
            1000,
            Reason::MARKETDEALER_RESERVEBIDFAIL_SELLER_AND_BIDDER_ARE_SAME,
        ),
        (50, 200, 5000, Reason::MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID),
        (
            AUCTION,
            300,
            999,
            Reason::MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE,
        ),
    ] {
        let recs = reserve_recs(&mut world, s, sale_id, bidder, price);
        assert_eq!(fail_reason!(MarketDealerReserveBidFail, recs, s), reason);
    }
    sale(&mut world, 40).sale_info.sale_status = SaleStatus::SALESTATUS_SELLING;
    let recs = reserve_recs(&mut world, s, 40, 300, 1000);
    assert_eq!(
        fail_reason!(MarketDealerReserveBidFail, recs, s),
        Reason::MARKETDEALER_RESERVEBIDFAIL_SALE_TYPE_IS_NOT_AUCTION
    );
    // With a top bid, the bid must be the top bid plus the bid unit price.
    let info = &mut sale(&mut world, AUCTION).sale_info;
    info.top_bid_price = 1000;
    info.bid_unit_price = 100;
    let recs = reserve_recs(&mut world, s, AUCTION, 300, 1099);
    assert_eq!(
        fail_reason!(MarketDealerReserveBidFail, recs, s),
        Reason::MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE
    );
    assert!(world.store().calls.iter().all(|name| *name != "ReserveBid"));
}

#[test]
fn reserve_bid_db_results() {
    let mut world = World::new(store());
    world.svc().config.concurrent_bid_count = 4;
    let s = world.agent(1, 2);
    for (ret, reason) in [
        (
            2,
            Reason::MARKETDEALER_RESERVEBIDFAIL_EXCEEDED_CONCURRENT_BID_COUNT,
        ),
        (3, Reason::MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID),
        (9, Reason::MARKETDEALER_DB_ERROR),
    ] {
        world.store().fail_next = Some(DbError::Return(ret));
        let recs = reserve_recs(&mut world, s, AUCTION, 300, 1000);
        assert_eq!(fail_reason!(MarketDealerReserveBidFail, recs, s), reason);
        let context = sale(&mut world, AUCTION);
        assert!(!context.busy);
        assert!(context.bid_list.is_empty());
    }
    let bid_id = reserve(&mut world, s, AUCTION, 300, 1000);
    // Bids 61 and 62 are in the store.
    assert_eq!(bid_id, 63);
    let context = sale(&mut world, AUCTION);
    assert!(!context.busy);
    assert_eq!(context.bid_count, 0);
    let bid = context.get_bid_context(300).unwrap();
    assert_eq!(bid.dealing_info.dealing_id, bid_id);
    assert_eq!(bid.dealing_info.dealing_price, 1000);
    assert_eq!(bid.dealing_info.trader.participant_name, "bidder");
    assert_eq!(bid.bid_status, BidStatus::BIDSTATUS_RESERVING);
    assert!(world.store().bid.reserved.contains_key(&bid_id));
    // The same PC cannot reserve a second bid.
    let recs = reserve_recs(&mut world, s, AUCTION, 300, 1000);
    assert_eq!(
        fail_reason!(MarketDealerReserveBidFail, recs, s),
        Reason::MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID
    );
}

#[test]
fn a_busy_sale_defers_the_bid_request() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    let first = world.h.packet(
        s,
        MarketDealerReserveBidReq::CMD,
        &reserve_frame(AUCTION, 300, "a", 1000),
    );
    assert!(sale(&mut world, AUCTION).busy);
    // The second request waits for the DB completion of the first.
    let second = world.h.packet(
        s,
        MarketDealerReserveBidReq::CMD,
        &reserve_frame(AUCTION, 301, "b", 1000),
    );
    assert!(second.is_empty(), "{second:?}");
    let recs = world.run(first);
    assert_eq!(sent::<MarketDealerReserveBidOk>(&recs, s).len(), 2, "{recs:?}");
    assert_eq!(sale(&mut world, AUCTION).bid_list.len(), 2);
}

#[test]
fn cancel_bid_reservation_branches() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    let bid_id = reserve(&mut world, s, AUCTION, 300, 1000);
    let req = |sale_id, bid_id, bidder_pc_id| MarketDealerCancelBidReservationReq {
        tid: TID,
        sale_id,
        bid_id,
        bidder_pc_id,
    };
    assert!(
        world
            .raw(s, MarketDealerCancelBidReservationReq::CMD, &[0; 31])
            .is_empty()
    );
    let invalid = Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_PARAMETER;
    let no_such_bid = Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_NO_SUCH_BID;
    for (req, reason) in [
        (req(0, bid_id, 300), invalid),
        (req(AUCTION, 0, 300), invalid),
        (req(AUCTION, bid_id, 0), invalid),
        (req(AUCTION, bid_id, 999), no_such_bid),
        (req(AUCTION, bid_id + 1, 300), no_such_bid),
        (
            req(50, 61, 200),
            Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_BID_STATUS,
        ),
        // The sale has no context: only the DB call runs. It finds no row.
        (req(999, bid_id + 1, 300), Reason::MARKETDEALER_DB_ERROR),
    ] {
        let recs = world.send(s, &req);
        assert_eq!(
            fail_reason!(MarketDealerCancelBidReservationFail, recs, s),
            reason
        );
    }
    world.store().fail_next = Some(DbError::Return(1));
    let recs = world.send(s, &req(AUCTION, bid_id, 300));
    assert_eq!(
        fail_reason!(MarketDealerCancelBidReservationFail, recs, s),
        Reason::MARKETDEALER_DB_ERROR
    );
    assert!(!sale(&mut world, AUCTION).busy);
    let recs = world.send(s, &req(AUCTION, bid_id, 300));
    assert_eq!(only::<MarketDealerCancelBidReservationOk>(&recs, s).tid, TID);
    let context = sale(&mut world, AUCTION);
    assert!(!context.busy);
    assert!(context.bid_list.is_empty());
    assert!(world.store().bid.reserved.is_empty());
    // The sale has no context, the DB row is there: the cancel is ok.
    let bid_id = reserve(&mut world, s, AUCTION, 300, 1000);
    let recs = world.send(s, &req(999, bid_id, 300));
    assert_eq!(only::<MarketDealerCancelBidReservationOk>(&recs, s).tid, TID);
}

#[test]
fn register_bid_branches() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    let bid_id = reserve(&mut world, s, AUCTION, 300, 1000);
    assert!(world.raw(s, MarketDealerRegisterBidReq::CMD, &[0; 39]).is_empty());
    let invalid = Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_PARAMETER;
    let no_such_bid = Reason::MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_BID;
    let no_pawn = MarketDealerRegisterBidReq {
        pawn_id: 0,
        ..register_req(AUCTION, bid_id, 300)
    };
    sale(&mut world, 40).sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    for (req, reason) in [
        (register_req(0, bid_id, 300), invalid),
        (register_req(AUCTION, 0, 300), invalid),
        (register_req(AUCTION, bid_id, 0), invalid),
        (no_pawn, invalid),
        (
            register_req(999, bid_id, 300),
            Reason::MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_SALE,
        ),
        (
            register_req(40, bid_id, 300),
            Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_SALE_STATUS,
        ),
        (register_req(AUCTION, bid_id, 999), no_such_bid),
        (register_req(AUCTION, bid_id + 1, 300), no_such_bid),
        (
            register_req(50, 61, 200),
            Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_BID_STATUS,
        ),
    ] {
        let recs = world.send(s, &req);
        assert_eq!(fail_reason!(MarketDealerRegisterBidFail, recs, s), reason);
    }
    // The sale price went up after the reservation. The fixed reason is 51.
    sale(&mut world, AUCTION).sale_info.sale_price = 2000;
    let recs = world.send(s, &register_req(AUCTION, bid_id, 300));
    let reason = fail_reason!(MarketDealerRegisterBidFail, recs, s);
    assert_eq!(
        reason,
        Reason::MARKETDEALER_REGISTERBIDFAIL_INSUFFICIENT_BID_PRICE
    );
    assert_eq!(reason.0, 51);
    sale(&mut world, AUCTION).sale_info.sale_price = 1000;
    // `DetermineUnitPrice` fails.
    sale(&mut world, AUCTION).sale_item_info.item_amount = 0;
    let recs = world.send(s, &register_req(AUCTION, bid_id, 300));
    assert_eq!(
        fail_reason!(MarketDealerRegisterBidFail, recs, s),
        Reason::MARKETDEALER_SYSTEM_ERROR
    );
    sale(&mut world, AUCTION).sale_item_info.item_amount = 4;
    assert!(world.store().calls.iter().all(|name| *name != "RegisterBid"));
    world.store().fail_next = Some(DbError::Return(1));
    let recs = world.send(s, &register_req(AUCTION, bid_id, 300));
    assert_eq!(
        fail_reason!(MarketDealerRegisterBidFail, recs, s),
        Reason::MARKETDEALER_DB_ERROR
    );
    assert_eq!(sale(&mut world, AUCTION).bid_count, 0);

    let recs = world.send(s, &register_req(AUCTION, bid_id, 300));
    assert_eq!(only::<MarketDealerRegisterBidOk>(&recs, s).tid, TID);
    let context = sale(&mut world, AUCTION);
    assert!(!context.busy);
    assert_eq!(context.bid_count, 1);
    let bid = context.get_bid_context(300).unwrap();
    assert_eq!(bid.bid_status, BidStatus::BIDSTATUS_BIDDING);
    assert_eq!(bid.dealing_info.pawn_id, 5300);
    let info = &context.sale_info;
    assert_eq!(info.top_bid_id, bid_id);
    assert_eq!(info.top_bid_price, 1000);
    assert_eq!(info.top_bidder.participant_pc_id, 300);
    assert_eq!(info.top_bidder_pawn_id, 5300);
    assert_eq!(info.unit_price, 250);
    let store = world.store();
    assert!(store.bid.reserved.is_empty());
    assert!(store.bids.iter().any(|(sale_id, bid)| *sale_id == AUCTION
        && bid.dealing_info.dealing_id == bid_id
        && bid.bid_status == BidStatus::BIDSTATUS_BIDDING));
    // A registered bid cannot be registered again.
    let recs = world.send(s, &register_req(AUCTION, bid_id, 300));
    assert_eq!(
        fail_reason!(MarketDealerRegisterBidFail, recs, s),
        Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_BID_STATUS
    );
}

/// Bidder 300 has 1000, bidder 301 has 1200 (top), bidder 302 is reserved.
/// Gives the bid ids of 300, 301 and 302.
fn three_bidders(world: &mut World, s: SessionId) -> (i64, i64, i64) {
    let low = place(world, s, AUCTION, 300, 1000);
    let top = place(world, s, AUCTION, 301, 1200);
    let reserved = reserve(world, s, AUCTION, 302, 1300);
    sale(world, AUCTION).sale_info.bid_unit_price = 100;
    (low, top, reserved)
}

#[test]
fn update_bid_price_branches() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    let (low, top, reserved) = three_bidders(&mut world, s);
    let req =
        |sale_id, bid_id, bidder_pc_id, max_dealing_price, extra_bid_price| MarketDealerUpdateBidPriceReq {
            tid: TID,
            sale_id,
            bid_id,
            bidder_pc_id,
            max_dealing_price,
            extra_bid_price,
        };
    assert!(
        world
            .raw(s, MarketDealerUpdateBidPriceReq::CMD, &[0; 47])
            .is_empty()
    );
    let invalid = Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_PARAMETER;
    let no_such_bid = Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_BID;
    let insufficient = Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INSUFFICIENT_BID_PRICE;
    sale(&mut world, 40).sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    for (req, reason) in [
        (req(0, low, 300, 5000, 400), invalid),
        (req(AUCTION, 0, 300, 5000, 400), invalid),
        (req(AUCTION, low, 0, 5000, 400), invalid),
        (req(AUCTION, low, 300, 0, 400), invalid),
        (req(AUCTION, low, 300, 5000, 0), invalid),
        (
            req(999, low, 300, 5000, 400),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_SALE,
        ),
        (
            req(40, low, 300, 5000, 400),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_SALE_STATUS,
        ),
        (req(AUCTION, low, 999, 5000, 400), no_such_bid),
        (req(AUCTION, low + 100, 300, 5000, 400), no_such_bid),
        (
            req(AUCTION, reserved, 302, 5000, 400),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_BID_STATUS,
        ),
        (
            req(AUCTION, top, 301, 5000, 400),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_TOP_BIDDER,
        ),
        // The extra price is less than the bid unit price.
        (req(AUCTION, low, 300, 5000, 50), insufficient),
        // 1000 + 250 is less than the top bid 1200 + 100.
        (req(AUCTION, low, 300, 5000, 250), insufficient),
        (
            req(AUCTION, low, 300, 1399, 400),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_MAX_DEALING_PRICE_EXCESS,
        ),
        // The sum does not wrap.
        (
            req(AUCTION, low, 300, 5000, i64::MAX),
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_MAX_DEALING_PRICE_EXCESS,
        ),
    ] {
        let recs = world.send(s, &req);
        assert_eq!(
            fail_reason!(MarketDealerUpdateBidPriceFail, recs, s),
            reason,
            "{req:?}"
        );
    }
    assert!(world.store().calls.iter().all(|name| *name != "UpdateBidPrice"));
    world.store().fail_next = Some(DbError::Return(1));
    let recs = world.send(s, &req(AUCTION, low, 300, 1400, 400));
    assert_eq!(
        fail_reason!(MarketDealerUpdateBidPriceFail, recs, s),
        Reason::MARKETDEALER_DB_ERROR
    );
    assert_eq!(sale(&mut world, AUCTION).sale_info.top_bid_price, 1200);

    let recs = world.send(s, &req(AUCTION, low, 300, 1400, 400));
    assert_eq!(only::<MarketDealerUpdateBidPriceOk>(&recs, s).tid, TID);
    let context = sale(&mut world, AUCTION);
    assert!(!context.busy);
    assert_eq!(context.bid_count, 2);
    assert_eq!(
        context.get_bid_context(300).unwrap().dealing_info.dealing_price,
        1400
    );
    let info = &context.sale_info;
    assert_eq!(info.top_bid_id, low);
    assert_eq!(info.top_bid_price, 1400);
    assert_eq!(info.top_bidder.participant_pc_id, 300);
    assert_eq!(info.unit_price, 1400);
    assert!(
        world
            .store()
            .bids
            .iter()
            .any(|(_, bid)| bid.dealing_info.dealing_id == low && bid.dealing_info.dealing_price == 1400)
    );
}

#[test]
fn abandon_bid_branches() {
    let mut world = World::new(store());
    let s = world.agent(1, 2);
    let (low, top, reserved) = three_bidders(&mut world, s);
    let req = |sale_id, bid_id, bidder_pc_id| MarketDealerAbandonBidReq {
        tid: TID,
        sale_id,
        bid_id,
        bidder_pc_id,
    };
    assert!(world.raw(s, MarketDealerAbandonBidReq::CMD, &[0; 31]).is_empty());
    let invalid = Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_PARAMETER;
    let no_such_bid = Reason::MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_BID;
    sale(&mut world, 40).sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    for (req, reason) in [
        (req(0, low, 300), invalid),
        (req(AUCTION, 0, 300), invalid),
        (req(AUCTION, low, 0), invalid),
        (
            req(999, low, 300),
            Reason::MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_SALE,
        ),
        (
            req(40, low, 300),
            Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_SALE_STATUS,
        ),
        (req(AUCTION, low, 999), no_such_bid),
        (req(AUCTION, low + 100, 300), no_such_bid),
        (
            req(AUCTION, reserved, 302),
            Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_BID_STATUS,
        ),
        (
            req(AUCTION, top, 301),
            Reason::MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER,
        ),
    ] {
        let recs = world.send(s, &req);
        assert_eq!(
            fail_reason!(MarketDealerAbandonBidFail, recs, s),
            reason,
            "{req:?}"
        );
    }
    assert!(world.store().calls.iter().all(|name| *name != "AbandonBid"));
    for (ret, reason) in [
        (2, Reason::MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER),
        (9, Reason::MARKETDEALER_DB_ERROR),
    ] {
        world.store().fail_next = Some(DbError::Return(ret));
        let recs = world.send(s, &req(AUCTION, low, 300));
        assert_eq!(fail_reason!(MarketDealerAbandonBidFail, recs, s), reason);
    }
    let context = sale(&mut world, AUCTION);
    assert!(!context.busy);
    assert_eq!(context.bid_count, 2);
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
}

#[test]
fn abandon_bid_gives_the_money_back() {
    let mut world = World::new(store());
    let market_agent = world.agent(1, 1);
    let s = world.agent(2, 2);
    let (low, _, _) = three_bidders(&mut world, s);
    let recs = world.send(
        s,
        &MarketDealerAbandonBidReq {
            tid: TID,
            sale_id: AUCTION,
            bid_id: low,
            bidder_pc_id: 300,
        },
    );
    // The report goes to the market agent, then the reply to the sender.
    assert_eq!(reports(&recs, market_agent), 1, "{recs:?}");
    assert_eq!(sent::<MarketDealerAbandonBidOk>(&recs, s).len(), 1, "{recs:?}");
    let svc = world.svc();
    let context = svc.sale_context_manager.get_context(AUCTION).unwrap();
    assert!(!context.busy);
    assert_eq!(context.bid_count, 1);
    assert!(context.get_bid_context(300).is_none());
    assert_eq!(svc.delivery_context_manager.context_count(), 1);
    let delivery_id = world.store().next_delivery_id;
    let delivery = world
        .svc()
        .delivery_context_manager
        .get_context(delivery_id)
        .unwrap();
    let info = &delivery.delivery_info;
    assert_eq!(info.delivery_reason, 7);
    assert_eq!(info.sale_id, AUCTION);
    assert_eq!(info.pawn_id, 5300);
    assert_eq!(info.pawn_service_id, low);
    assert_eq!(info.pawn_owner.participant_pc_id, 300);
    assert_eq!(info.recipient.participant_pc_id, 300);
    assert_eq!(delivery.delivery_item_info.item_amount, 1000);
    assert!(
        world
            .store()
            .bids
            .iter()
            .all(|(_, bid)| bid.dealing_info.dealing_id != low)
    );
}
