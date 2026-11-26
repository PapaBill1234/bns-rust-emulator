//! PDB: `ReserveBidJob`, `CancelBidReservationJob`, `RegisterBidJob`,
//! `UpdateBidPriceJob` and `AbandonBidJob` (JobContext.obj, 0xef60 to
//! 0x12810). The bid jobs of the agent port.
//!
//! The steps are the same as in [`crate::sale_jobs`]. A bid has no lock of
//! its own in the C++: each job holds the lock of the sale. The port sets
//! the busy flag of the sale.

use std::collections::BTreeMap;

use contract::{Command, SessionId};

use crate::dealings::{BidInfo, BidStatus, DealingInfo, MarketStatement, Participant};
use crate::delivery_context::{DeliveryContext, DeliveryInfo, JobStatus};
use crate::error::{DbResult, HandlerError};
use crate::market_db::{DbCall, MarketDb};
use crate::market_dealer_daemon::{Handled, Job, MarketDealerDaemon, MdCx};
use crate::market_dealer_define::{
    EconomyMarketDeliveryReason as DeliveryReason, EconomySaleType, MarketDealerFailReason as Reason,
};
use crate::sale_context::{SaleContext, SaleInfo, SaleStatus};
use crate::sale_jobs::{MEM_NO_ROW, Stop, db_failure, decompose, locked_context, unlock};
use proto::market_dealer::*;

/// PDB: `ReserveBidJob`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReserveBidJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_bidInfo`. The DB call gives `_dealingId`.
    pub bid_info: BidInfo,
    /// PDB: `_concurrentBidCount`. ❓ The constructor is not in the lift.
    /// The port gives `MarketDealerConfig::_concurrentBidCount`.
    pub concurrent_bid_count: i32,
}

/// PDB: `CancelBidReservationJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelBidReservationJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_bidId`.
    pub bid_id: i64,
    /// PDB: `_bidderPcId`.
    pub bidder_pc_id: i64,
    /// LIFT: no PDB name. `true`: the job found the sale context and set it
    /// busy. `false`: the sale is closed; only the DB row is cancelled.
    pub has_context: bool,
}

/// PDB: `RegisterBidJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterBidJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_bidId`.
    pub bid_id: i64,
    /// PDB: `_bidderPcId`.
    pub bidder_pc_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_bidPrice`.
    pub bid_price: i64,
    /// PDB: `_newUnitPrice`.
    pub new_unit_price: i64,
}

/// PDB: `UpdateBidPriceJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateBidPriceJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_bidId`.
    pub bid_id: i64,
    /// PDB: `_bidderPcId`.
    pub bidder_pc_id: i64,
    /// PDB: `_maxDealingPrice`.
    pub max_dealing_price: i64,
    /// PDB: `_extraBidPrice`.
    pub extra_bid_price: i64,
    /// PDB: `_newBidPrice`.
    pub new_bid_price: i64,
    /// PDB: `_newUnitPrice`.
    pub new_unit_price: i64,
}

/// PDB: `AbandonBidJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbandonBidJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_bidId`.
    pub bid_id: i64,
    /// PDB: `_bidderPcId`.
    pub bidder_pc_id: i64,
}

/// The DB calls of the bid jobs. Each variant holds the session that gets
/// the reply and the decoded job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BidDbCall {
    /// `MarketDB::ReserveBid` (0x222a0).
    ReserveBid(SessionId, Box<ReserveBidJob>),
    /// `MarketDB::CancelBidReservation` (0x22710).
    CancelBidReservation(SessionId, CancelBidReservationJob),
    /// `MarketDB::RegisterBid` (0x22980).
    RegisterBid(SessionId, RegisterBidJob),
    /// `MarketDB::UpdateBidPrice` (0x22d20).
    UpdateBidPrice(SessionId, UpdateBidPriceJob),
    /// `MarketDB::AbandonBid` (0x23070).
    AbandonBid(SessionId, AbandonBidJob),
}

/// The out values of the bid DB calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BidDbOut {
    /// No out value.
    None,
    /// `ReserveBid`: the id of the new bid.
    BidId(i64),
    /// `AbandonBid`: the delivery id and the statement.
    Delivery(i64, MarketStatement),
}

/// The part of `MarketDB` that the bid jobs use. `Err(DbError::Return(n))`
/// is the return value `n != 0` of the stored procedure.
pub trait BidDb {
    /// PDB: `MarketDB::ReserveBid` (0x222a0). Gives the bid id. Return
    /// value 2: too many concurrent bids. 3: the PC has a bid already.
    ///
    /// # Errors
    /// The call failed.
    fn reserve_bid(&mut self, job: &ReserveBidJob) -> DbResult<i64>;
    /// PDB: `MarketDB::CancelBidReservation` (0x22710).
    ///
    /// # Errors
    /// The call failed.
    fn cancel_bid_reservation(&mut self, job: &CancelBidReservationJob) -> DbResult<()>;
    /// PDB: `MarketDB::RegisterBid` (0x22980).
    ///
    /// # Errors
    /// The call failed.
    fn register_bid(&mut self, job: &RegisterBidJob) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateBidPrice` (0x22d20).
    ///
    /// # Errors
    /// The call failed.
    fn update_bid_price(&mut self, job: &UpdateBidPriceJob) -> DbResult<()>;
    /// PDB: `MarketDB::AbandonBid` (0x23070). Gives the delivery id and the
    /// statement. Return value 2: the bidder is the top bidder.
    ///
    /// # Errors
    /// The call failed.
    fn abandon_bid(&mut self, job: &AbandonBidJob) -> DbResult<(i64, MarketStatement)>;
}

/// The bid part of [`crate::store::InMemoryMarketDb`].
#[derive(Clone, Debug, Default)]
pub struct BidMem {
    /// The last bid id that `ReserveBid` gave.
    pub last_bid_id: i64,
    /// The reserved bids (status RESERVING), by bid id, with the sale id.
    /// `RegisterBid` moves a bid to [`crate::store::InMemoryMarketDb::bids`].
    pub reserved: BTreeMap<i64, (i64, BidInfo)>,
}

impl crate::store::InMemoryMarketDb {
    fn bid_index(&self, bid_id: i64, bidder_pc_id: i64) -> DbResult<usize> {
        self.bids
            .iter()
            .position(|(_, bid)| {
                let dealing = &bid.dealing_info;
                dealing.dealing_id == bid_id && dealing.trader.participant_pc_id == bidder_pc_id
            })
            .ok_or(MEM_NO_ROW)
    }

    fn take_reserved_bid(&mut self, bid_id: i64, bidder_pc_id: i64) -> DbResult<(i64, BidInfo)> {
        match self.bid.reserved.get(&bid_id) {
            Some((_, bid)) if bid.dealing_info.trader.participant_pc_id == bidder_pc_id => {
                self.bid.reserved.remove(&bid_id).ok_or(MEM_NO_ROW)
            }
            _ => Err(MEM_NO_ROW),
        }
    }
}

impl BidDb for crate::store::InMemoryMarketDb {
    fn reserve_bid(&mut self, job: &ReserveBidJob) -> DbResult<i64> {
        self.begin("ReserveBid")?;
        let used = self.bids.iter().map(|(_, bid)| bid.dealing_info.dealing_id).max();
        let bid_id = self.bid.last_bid_id.max(used.unwrap_or(0)).saturating_add(1);
        self.bid.last_bid_id = bid_id;
        let mut bid = job.bid_info.clone();
        bid.dealing_info.dealing_id = bid_id;
        bid.bid_status = BidStatus::BIDSTATUS_RESERVING;
        self.bid.reserved.insert(bid_id, (job.sale_id, bid));
        Ok(bid_id)
    }

    fn cancel_bid_reservation(&mut self, job: &CancelBidReservationJob) -> DbResult<()> {
        self.begin("CancelBidReservation")?;
        self.take_reserved_bid(job.bid_id, job.bidder_pc_id).map(|_| ())
    }

    fn register_bid(&mut self, job: &RegisterBidJob) -> DbResult<()> {
        self.begin("RegisterBid")?;
        let (sale_id, mut bid) = self.take_reserved_bid(job.bid_id, job.bidder_pc_id)?;
        bid.dealing_info.pawn_id = job.pawn_id;
        bid.bid_status = BidStatus::BIDSTATUS_BIDDING;
        self.bids.push((sale_id, bid));
        Ok(())
    }

    fn update_bid_price(&mut self, job: &UpdateBidPriceJob) -> DbResult<()> {
        self.begin("UpdateBidPrice")?;
        let index = self.bid_index(job.bid_id, job.bidder_pc_id)?;
        if let Some((_, bid)) = self.bids.get_mut(index) {
            bid.dealing_info.dealing_price = job.new_bid_price;
        }
        Ok(())
    }

    fn abandon_bid(&mut self, job: &AbandonBidJob) -> DbResult<(i64, MarketStatement)> {
        self.begin("AbandonBid")?;
        let index = self.bid_index(job.bid_id, job.bidder_pc_id)?;
        self.bids.remove(index);
        self.next_delivery_id += 1;
        Ok((self.next_delivery_id, self.statement.clone()))
    }
}

/// LIFT: no PDB name. Which job class a reply is for.
#[derive(Clone, Copy)]
enum Kind {
    Reserve,
    Cancel,
    Register,
    UpdatePrice,
    Abandon,
}

/// PDB: `ReplyFailure` of the five classes (0xf080, 0xfd60, 0x10800,
/// 0x11630, 0x12660).
fn reply_failure(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    session: SessionId,
    kind: Kind,
    tid: u64,
    reason: Reason,
) {
    let fail_reason = reason;
    match kind {
        Kind::Reserve => svc.send(cx, session, &MarketDealerReserveBidFail { tid, fail_reason }),
        Kind::Cancel => svc.send(
            cx,
            session,
            &MarketDealerCancelBidReservationFail { tid, fail_reason },
        ),
        Kind::Register => svc.send(cx, session, &MarketDealerRegisterBidFail { tid, fail_reason }),
        Kind::UpdatePrice => svc.send(cx, session, &MarketDealerUpdateBidPriceFail { tid, fail_reason }),
        Kind::Abandon => svc.send(cx, session, &MarketDealerAbandonBidFail { tid, fail_reason }),
    }
}

/// The entry of the agent dispatch. `None`: the command is not a bid command.
pub(crate) fn handle(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    session: SessionId,
    cmd: u16,
    body: &[u8],
) -> Option<Result<Handled, HandlerError>> {
    let (kind, step) = match cmd {
        MarketDealerReserveBidReq::CMD => (Kind::Reserve, reserve_bid(svc, session, body)),
        MarketDealerCancelBidReservationReq::CMD => {
            (Kind::Cancel, cancel_bid_reservation(svc, session, body))
        }
        MarketDealerRegisterBidReq::CMD => (Kind::Register, register_bid(svc, session, body)),
        MarketDealerUpdateBidPriceReq::CMD => (Kind::UpdatePrice, update_bid_price(svc, session, body)),
        MarketDealerAbandonBidReq::CMD => (Kind::Abandon, abandon_bid(svc, session, body)),
        _ => return None,
    };
    Some(Ok(match step {
        Ok(call) => {
            cx.job(Job::Db(DbCall::Bid(call)));
            Handled::Done
        }
        Err(Stop::Decode) => Handled::Done,
        Err(Stop::Busy) => Handled::Busy,
        Err(Stop::Fail(tid, reason)) => {
            reply_failure(svc, cx, session, kind, tid, reason);
            Handled::Done
        }
    }))
}

/// LIFT: no PDB name. The price rule of `ReserveBidJob::handleJob` and
/// `RegisterBidJob::handleJob`. `true`: the price is too low. With a top
/// bid, a bid must be the top bid plus the bid unit price or more. With no
/// top bid, a bid must be the sale price or more.
fn insufficient_bid_price(info: &SaleInfo, price: i64) -> bool {
    if info.top_bid_price > 0 {
        info.bid_unit_price.saturating_add(info.top_bid_price) > price
    } else {
        info.sale_price > price
    }
}

/// PDB: `ReserveBidJob::Initialize`, `verifyParameter` (0xf1b0) and the
/// part of `handleJob` (0xf3b0) before `MarketDB::ReserveBid`.
fn reserve_bid(svc: &mut MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<BidDbCall, Stop> {
    let req: MarketDealerReserveBidReq<'_> = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0
        || req.bidder_wid <= 0
        || req.bidder_pc_id <= 0
        || req.bidder_account_id == [0; 16]
        || req.bidder_world_name.is_empty()
        || req.bidder_name.is_empty()
        || req.dealing_price <= 0
    {
        return Err(fail(Reason::MARKETDEALER_RESERVEBIDFAIL_INVALID_PARAMETER));
    }
    let concurrent_bid_count = svc.config.concurrent_bid_count;
    let no_such_sale = Reason::MARKETDEALER_RESERVEBIDFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_RESERVEBIDFAIL_INVALID_SALE_STATUS));
    }
    if context.sale_type() != EconomySaleType::ECONOMY_SALETYPE_AUCTION {
        return Err(fail(Reason::MARKETDEALER_RESERVEBIDFAIL_SALE_TYPE_IS_NOT_AUCTION));
    }
    if info.seller.participant_pc_id == req.bidder_pc_id {
        return Err(fail(
            Reason::MARKETDEALER_RESERVEBIDFAIL_SELLER_AND_BIDDER_ARE_SAME,
        ));
    }
    if context.is_bidding(req.bidder_pc_id) {
        return Err(fail(Reason::MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID));
    }
    if insufficient_bid_price(info, req.dealing_price) {
        return Err(fail(Reason::MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE));
    }
    context.busy = true;
    let bid_info = BidInfo {
        dealing_info: DealingInfo {
            dealing_id: 0,
            pawn_id: 0,
            trader: Participant {
                participant_wid: req.bidder_wid,
                participant_pc_id: req.bidder_pc_id,
                participant_account_id: req.bidder_account_id,
                participant_world_name: req.bidder_world_name.to_string_lossy(),
                participant_name: req.bidder_name.to_string_lossy(),
            },
            dealing_price: req.dealing_price,
        },
        bid_status: BidStatus::BIDSTATUS_INVALID_STATUS,
    };
    let job = ReserveBidJob {
        tid,
        sale_id: req.sale_id,
        bid_info,
        concurrent_bid_count,
    };
    Ok(BidDbCall::ReserveBid(session, Box::new(job)))
}

/// LIFT: no PDB name. The checks that the last four jobs do on the bid:
/// `GetBidContext`, the bid id, the PC id and the bid status.
fn checked_bid(
    context: &SaleContext,
    tid: u64,
    (bid_id, bidder_pc_id): (i64, i64),
    status: BidStatus,
    (no_such_bid, pcid_is_not_same, invalid_bid_status): (Reason, Reason, Reason),
) -> Result<&BidInfo, Stop> {
    let fail = |reason| Stop::Fail(tid, reason);
    let bid = context
        .get_bid_context(bidder_pc_id)
        .ok_or_else(|| fail(no_such_bid))?;
    if bid.dealing_info.dealing_id != bid_id {
        return Err(fail(no_such_bid));
    }
    if bid.dealing_info.trader.participant_pc_id != bidder_pc_id {
        return Err(fail(pcid_is_not_same));
    }
    if bid.bid_status != status {
        return Err(fail(invalid_bid_status));
    }
    Ok(bid)
}

/// PDB: `CancelBidReservationJob::Initialize` (0xfae0), `verifyParameter`
/// (0xfe80) and the part of `handleJob` (0xff10) before the DB call.
fn cancel_bid_reservation(
    svc: &mut MarketDealerDaemon,
    session: SessionId,
    body: &[u8],
) -> Result<BidDbCall, Stop> {
    let req: MarketDealerCancelBidReservationReq = decompose(body)?;
    let tid = req.tid;
    if req.sale_id <= 0 || req.bid_id <= 0 || req.bidder_pc_id <= 0 {
        let reason = Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_PARAMETER;
        return Err(Stop::Fail(tid, reason));
    }
    let mut job = CancelBidReservationJob {
        tid,
        sale_id: req.sale_id,
        bid_id: req.bid_id,
        bidder_pc_id: req.bidder_pc_id,
        has_context: false,
    };
    // PDB: with no sale context (the sale is closed), the job cancels only
    // the DB row.
    if let Some(context) = svc.sale_context_manager.get_context_mut(req.sale_id) {
        if context.busy {
            return Err(Stop::Busy);
        }
        checked_bid(
            context,
            tid,
            (req.bid_id, req.bidder_pc_id),
            BidStatus::BIDSTATUS_RESERVING,
            (
                Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_NO_SUCH_BID,
                Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_PCID_IS_NOT_SAME,
                Reason::MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_BID_STATUS,
            ),
        )?;
        context.busy = true;
        job.has_context = true;
    }
    Ok(BidDbCall::CancelBidReservation(session, job))
}

/// PDB: `RegisterBidJob::Initialize` (0x10540), `verifyParameter` (0x10930)
/// and the part of `handleJob` (0x109d0) before `MarketDB::RegisterBid`.
///
/// BUG(fixed): 0x109d0: the C++ gives the reserve bid fail reason
/// `MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE` (39) for a price
/// that is too low. Fix: `MARKETDEALER_REGISTERBIDFAIL_INSUFFICIENT_BID_PRICE`
/// (51). Client sees: difference: fail reason 51, not 39.
fn register_bid(svc: &mut MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<BidDbCall, Stop> {
    let req: MarketDealerRegisterBidReq = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0 || req.bid_id <= 0 || req.bidder_pc_id <= 0 || req.pawn_id <= 0 {
        return Err(fail(Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_PARAMETER));
    }
    let no_such_sale = Reason::MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_SALE_STATUS));
    }
    let bid = checked_bid(
        context,
        tid,
        (req.bid_id, req.bidder_pc_id),
        BidStatus::BIDSTATUS_RESERVING,
        (
            Reason::MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_BID,
            Reason::MARKETDEALER_REGISTERBIDFAIL_PCID_IS_NOT_SAME,
            Reason::MARKETDEALER_REGISTERBIDFAIL_INVALID_BID_STATUS,
        ),
    )?;
    let bid_price = bid.dealing_info.dealing_price;
    if insufficient_bid_price(info, bid_price) {
        return Err(fail(Reason::MARKETDEALER_REGISTERBIDFAIL_INSUFFICIENT_BID_PRICE));
    }
    let new_unit_price = SaleContext::determine_unit_price(bid_price, context.sale_item_info.item_amount)
        .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?;
    context.busy = true;
    let job = RegisterBidJob {
        tid,
        sale_id: req.sale_id,
        bid_id: req.bid_id,
        bidder_pc_id: req.bidder_pc_id,
        pawn_id: req.pawn_id,
        bid_price,
        new_unit_price,
    };
    Ok(BidDbCall::RegisterBid(session, job))
}

/// PDB: `UpdateBidPriceJob::Initialize` (0x11360), `verifyParameter`
/// (0x11770) and the part of `handleJob` (0x11820) before the DB call.
fn update_bid_price(
    svc: &mut MarketDealerDaemon,
    session: SessionId,
    body: &[u8],
) -> Result<BidDbCall, Stop> {
    let req: MarketDealerUpdateBidPriceReq = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0
        || req.bid_id <= 0
        || req.bidder_pc_id <= 0
        || req.max_dealing_price <= 0
        || req.extra_bid_price <= 0
    {
        return Err(fail(Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_PARAMETER));
    }
    let no_such_sale = Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_SALE_STATUS));
    }
    let bid = checked_bid(
        context,
        tid,
        (req.bid_id, req.bidder_pc_id),
        BidStatus::BIDSTATUS_BIDDING,
        (
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_BID,
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_PCID_IS_NOT_SAME,
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_BID_STATUS,
        ),
    )?;
    if info.top_bidder.participant_pc_id == req.bidder_pc_id {
        return Err(fail(Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_TOP_BIDDER));
    }
    // PARITY: the C++ adds two `__int64` values with no check. The port
    // saturates: no panic on peer data.
    let new_bid_price = req.extra_bid_price.saturating_add(bid.dealing_info.dealing_price);
    if info.bid_unit_price > req.extra_bid_price
        || info.bid_unit_price.saturating_add(info.top_bid_price) > new_bid_price
    {
        return Err(fail(
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_INSUFFICIENT_BID_PRICE,
        ));
    }
    if new_bid_price > req.max_dealing_price {
        return Err(fail(
            Reason::MARKETDEALER_UPDATEBIDPRICEFAIL_MAX_DEALING_PRICE_EXCESS,
        ));
    }
    let new_unit_price = SaleContext::determine_unit_price(new_bid_price, context.sale_item_info.item_amount)
        .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?;
    context.busy = true;
    let job = UpdateBidPriceJob {
        tid,
        sale_id: req.sale_id,
        bid_id: req.bid_id,
        bidder_pc_id: req.bidder_pc_id,
        max_dealing_price: req.max_dealing_price,
        extra_bid_price: req.extra_bid_price,
        new_bid_price,
        new_unit_price,
    };
    Ok(BidDbCall::UpdateBidPrice(session, job))
}

/// PDB: `AbandonBidJob::Initialize` (0x123e0), `verifyParameter` (0x12780)
/// and the part of `handleJob` (0x12810) before `MarketDB::AbandonBid`.
fn abandon_bid(svc: &mut MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<BidDbCall, Stop> {
    let req: MarketDealerAbandonBidReq = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0 || req.bid_id <= 0 || req.bidder_pc_id <= 0 {
        return Err(fail(Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_PARAMETER));
    }
    let no_such_sale = Reason::MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_SALE_STATUS));
    }
    checked_bid(
        context,
        tid,
        (req.bid_id, req.bidder_pc_id),
        BidStatus::BIDSTATUS_BIDDING,
        (
            Reason::MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_BID,
            Reason::MARKETDEALER_ABANDONBIDFAIL_PCID_IS_NOT_SAME,
            Reason::MARKETDEALER_ABANDONBIDFAIL_INVALID_BID_STATUS,
        ),
    )?;
    if info.top_bidder.participant_pc_id == req.bidder_pc_id {
        return Err(fail(Reason::MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER));
    }
    context.busy = true;
    let job = AbandonBidJob {
        tid,
        sale_id: req.sale_id,
        bid_id: req.bid_id,
        bidder_pc_id: req.bidder_pc_id,
    };
    Ok(BidDbCall::AbandonBid(session, job))
}

/// Runs one DB call. The job runner calls this function on a job thread.
pub(crate) fn run<T: MarketDb>(store: &mut T, call: &BidDbCall) -> DbResult<BidDbOut> {
    match call {
        BidDbCall::ReserveBid(_, job) => store.reserve_bid(job).map(BidDbOut::BidId),
        BidDbCall::CancelBidReservation(_, job) => store.cancel_bid_reservation(job).map(|()| BidDbOut::None),
        BidDbCall::RegisterBid(_, job) => store.register_bid(job).map(|()| BidDbOut::None),
        BidDbCall::UpdateBidPrice(_, job) => store.update_bid_price(job).map(|()| BidDbOut::None),
        BidDbCall::AbandonBid(_, job) => store
            .abandon_bid(job)
            .map(|(delivery_id, statement)| BidDbOut::Delivery(delivery_id, statement)),
    }
}

/// Applies the result of one DB call on the home shard, then replies.
pub(crate) fn done(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    call: BidDbCall,
    result: DbResult<BidDbOut>,
) {
    match call {
        BidDbCall::ReserveBid(session, job) => {
            let tid = job.tid;
            match reserve_bid_done(svc, *job, result) {
                Ok(bid_id) => svc.send(cx, session, &MarketDealerReserveBidOk { tid, bid_id }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Reserve, tid, reason),
            }
        }
        BidDbCall::CancelBidReservation(session, job) => {
            let tid = job.tid;
            match cancel_bid_reservation_done(svc, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerCancelBidReservationOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Cancel, tid, reason),
            }
        }
        BidDbCall::RegisterBid(session, job) => {
            let tid = job.tid;
            match register_bid_done(svc, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerRegisterBidOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Register, tid, reason),
            }
        }
        BidDbCall::UpdateBidPrice(session, job) => {
            let tid = job.tid;
            match update_bid_price_done(svc, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerUpdateBidPriceOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::UpdatePrice, tid, reason),
            }
        }
        BidDbCall::AbandonBid(session, job) => {
            let tid = job.tid;
            // PDB: `Postman::DeliverPost` runs in `handleJob`, before the reply.
            match abandon_bid_done(svc, cx, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerAbandonBidOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Abandon, tid, reason),
            }
        }
    }
}

/// LIFT: no PDB name. The bid of the job after the DB call. `Err`: the bid
/// is gone. That is not possible while the sale is busy.
fn bid_mut(context: &mut SaleContext, bidder_pc_id: i64) -> Result<&mut BidInfo, Reason> {
    context.bid_list.get_mut(&bidder_pc_id).ok_or_else(|| {
        tracing::error!(bidder_pc_id, "[md], bid context is gone after the db call");
        Reason::MARKETDEALER_SYSTEM_ERROR
    })
}

/// PDB: `ReserveBidJob::handleJob` (0xf3b0), the part after
/// `MarketDB::ReserveBid`.
fn reserve_bid_done(
    svc: &mut MarketDealerDaemon,
    job: ReserveBidJob,
    result: DbResult<BidDbOut>,
) -> Result<i64, Reason> {
    let context = unlock(svc, job.sale_id)?;
    let bid_id = match result {
        Ok(BidDbOut::BidId(bid_id)) => bid_id,
        Ok(_) => return Err(Reason::MARKETDEALER_DB_ERROR),
        Err(error) => {
            error.log("ReserveBidJob::handleJob");
            return Err(match error.db_ret_value() {
                2 => Reason::MARKETDEALER_RESERVEBIDFAIL_EXCEEDED_CONCURRENT_BID_COUNT,
                3 => Reason::MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID,
                _ => Reason::MARKETDEALER_DB_ERROR,
            });
        }
    };
    let mut bid_info = job.bid_info;
    bid_info.dealing_info.dealing_id = bid_id;
    bid_info.bid_status = BidStatus::BIDSTATUS_RESERVING;
    if !context.add_bid_context(bid_info) {
        // PDB: a crash log line; the job gives `true`.
        tracing::error!(tid = job.tid, bid_id, "[md], failed to add bid context");
    }
    Ok(bid_id)
}

/// PDB: `CancelBidReservationJob::handleJob` (0xff10), the part after
/// `MarketDB::CancelBidReservation`.
fn cancel_bid_reservation_done(
    svc: &mut MarketDealerDaemon,
    job: &CancelBidReservationJob,
    result: DbResult<BidDbOut>,
) -> Result<(), Reason> {
    let what = "CancelBidReservationJob::handleJob";
    if !job.has_context {
        return result.map(|_| ()).map_err(|error| db_failure(error, what, None));
    }
    let context = unlock(svc, job.sale_id)?;
    result.map_err(|error| db_failure(error, what, None))?;
    bid_mut(context, job.bidder_pc_id)?.bid_status = BidStatus::BIDSTATUS_RESERVATION_CANCELLATION;
    if !context.remove_bid_context(job.bidder_pc_id) {
        tracing::error!(bid_id = job.bid_id, "[md], failed to remove bid context");
    }
    Ok(())
}

/// PDB: `RegisterBidJob::handleJob` (0x109d0), the part after
/// `MarketDB::RegisterBid`.
fn register_bid_done(
    svc: &mut MarketDealerDaemon,
    job: &RegisterBidJob,
    result: DbResult<BidDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    result.map_err(|error| db_failure(error, "RegisterBidJob::handleJob", None))?;
    let bid = bid_mut(context, job.bidder_pc_id)?;
    bid.dealing_info.pawn_id = job.pawn_id;
    bid.bid_status = BidStatus::BIDSTATUS_BIDDING;
    let bid = bid.clone();
    context.bid_count += 1;
    // PDB: a `false` of `SetTopBidInfo` gives a log line only.
    let _ = context.set_top_bid_info(&bid);
    context.sale_info.unit_price = job.new_unit_price;
    Ok(())
}

/// PDB: `UpdateBidPriceJob::handleJob` (0x11820), the part after
/// `MarketDB::UpdateBidPrice`.
fn update_bid_price_done(
    svc: &mut MarketDealerDaemon,
    job: &UpdateBidPriceJob,
    result: DbResult<BidDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    result.map_err(|error| db_failure(error, "UpdateBidPriceJob::handleJob", None))?;
    let bid = bid_mut(context, job.bidder_pc_id)?;
    // PDB: `BidContext::SetNewBidPrice` (0x6f20). The new price must be
    // more than the old price.
    if job.new_bid_price <= 0 || job.new_bid_price <= bid.dealing_info.dealing_price {
        tracing::error!(
            bid_id = job.bid_id,
            "[bid context], SetNewBidPrice; invalid parameter"
        );
    } else {
        bid.dealing_info.dealing_price = job.new_bid_price;
    }
    let bid = bid.clone();
    let _ = context.set_top_bid_info(&bid);
    context.sale_info.unit_price = job.new_unit_price;
    Ok(())
}

/// PDB: `AbandonBidJob::handleJob` (0x12810), the part after
/// `MarketDB::AbandonBid`.
///
/// BUG(fixed): 0x12810: the C++ does not check the `DeliveryContext` alloc
/// and locks a null context. Fix: the context is a value. Client sees: same.
fn abandon_bid_done(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    job: &AbandonBidJob,
    result: DbResult<BidDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    let (delivery_id, statement) = match result {
        Ok(BidDbOut::Delivery(delivery_id, statement)) => (delivery_id, statement),
        Ok(_) => return Err(Reason::MARKETDEALER_DB_ERROR),
        Err(error) => {
            let top_bidder = Reason::MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER;
            return Err(db_failure(error, "AbandonBidJob::handleJob", Some(top_bidder)));
        }
    };
    let Some(mut bid) = context.bid_list.remove(&job.bidder_pc_id) else {
        tracing::error!(bid_id = job.bid_id, "[md], failed to remove bid context");
        return Err(Reason::MARKETDEALER_SYSTEM_ERROR);
    };
    bid.bid_status = BidStatus::BIDSTATUS_BID_ABANDONMENT;
    context.bid_count -= 1;
    let dealing = bid.dealing_info;
    let delivery = DeliveryContext::with_money(
        DeliveryInfo {
            delivery_id,
            delivery_reason: DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_BID_ABANDONMENT.0,
            sale_id: job.sale_id,
            pawn_id: dealing.pawn_id,
            pawn_service_id: dealing.dealing_id,
            pawn_owner: dealing.trader.clone(),
            recipient: dealing.trader,
            market_statement: statement,
            job_status: JobStatus::JOBSTATUS_DELIVERY_READY,
        },
        dealing.dealing_price,
    );
    svc.add_and_deliver(cx, delivery);
    Ok(())
}
