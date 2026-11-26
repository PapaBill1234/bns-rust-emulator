//! PDB: `ReserveSaleJob`, `CancelSaleReservationJob`, `RegisterSaleJob`,
//! `UpdateSalePriceJob` and `AbandonSaleJob` (JobContext.obj, 0xb6d0 to
//! 0xe4c0). The sale jobs of the agent port.
//!
//! Each job has three steps. See `docs/style/core-marketdealer.md`
//! ("How to add a job").
//!
//! | Step | C++ | Rust |
//! | --- | --- | --- |
//! | 1 | `Initialize`, `verifyParameter`, `handleJob` before the DB call | [`handle`] |
//! | 2 | the `MarketDB` call | [`run`] |
//! | 3 | `handleJob` after the DB call, `ReplySuccess` / `ReplyFailure` | [`done`] |

use std::collections::BTreeMap;

use contract::{Command, Decode, Reader, SessionId};

use crate::dealings::{MarketStatement, Participant};
use crate::delivery_context::{DeliveryContext, DeliveryInfo, JobStatus};
use crate::error::{DbError, DbResult, HandlerError};
use crate::market_db::{DbCall, MarketDb, SaleRow};
use crate::market_dealer_daemon::{Handled, Job, MarketDealerDaemon, MdCx};
use crate::market_dealer_define::{
    EconomyMarketDeliveryReason as DeliveryReason, EconomySaleType, MarketDealerFailReason as Reason,
};
use crate::sale_context::{SaleContext, SaleInfo, SaleItemInfo, SaleStatus};
use proto::market_dealer::*;

/// PDB: `ReserveSaleJob`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReserveSaleJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleInfo`. The DB call gives `_saleId`.
    pub sale_info: SaleInfo,
    /// PDB: `_concurrentSaleCount`. The config value plus the bonus.
    pub concurrent_sale_count: i32,
    /// PDB: `_accumulatedSaleCount`. The config value plus the bonus.
    pub accumulated_sale_count: i32,
    /// PDB: `_ruleResetTime`.
    pub rule_reset_time: i32,
}

/// PDB: `CancelSaleReservationJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelSaleReservationJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_sellerPcId`.
    pub seller_pc_id: i64,
}

/// PDB: `RegisterSaleJob`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterSaleJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_sellerPcId`.
    pub seller_pc_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_saleDuration`. ❓ The unit. The stored procedure adds it to
    /// the DB time.
    pub sale_duration: i32,
    /// PDB: `_unitPrice`.
    pub unit_price: i64,
    /// PDB: `_saleItemInfo`.
    pub sale_item_info: SaleItemInfo,
    /// LIFT: no PDB name. The time of the request (`_time64`). The C++ has
    /// no such field: the SQL server uses its own clock. A store with no
    /// clock uses this value.
    pub request_time: i64,
}

/// PDB: `UpdateSalePriceJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateSalePriceJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_saleType`.
    pub sale_type: i8,
    /// PDB: `_sellerPcId`.
    pub seller_pc_id: i64,
    /// PDB: `_newSalePrice`.
    pub new_sale_price: i64,
    /// PDB: `_newUnitPrice`.
    pub new_unit_price: i64,
    /// PDB: `_newBidUnitPrice`. 0: the DB gets NULL.
    pub new_bid_unit_price: i64,
}

/// PDB: `AbandonSaleJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbandonSaleJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_saleType`.
    pub sale_type: i8,
    /// PDB: `_sellerPcId`.
    pub seller_pc_id: i64,
}

/// The DB calls of the sale jobs. Each variant holds the session that gets
/// the reply and the decoded job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaleDbCall {
    /// `MarketDB::ReserveSale` (0x20b90).
    ReserveSale(SessionId, Box<ReserveSaleJob>),
    /// `MarketDB::CancelSaleReservation` (0x21150).
    CancelSaleReservation(SessionId, CancelSaleReservationJob),
    /// `MarketDB::RegisterSale` (0x213c0).
    RegisterSale(SessionId, Box<RegisterSaleJob>),
    /// `MarketDB::UpdateSalePrice` (0x21b00).
    UpdateSalePrice(SessionId, UpdateSalePriceJob),
    /// `MarketDB::AbandonSale` (0x21ec0).
    AbandonSale(SessionId, AbandonSaleJob),
}

/// The out values of the sale DB calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaleDbOut {
    /// No out value.
    None,
    /// `ReserveSale`: the id of the new sale.
    SaleId(i64),
    /// `RegisterSale`: the sale expiration time (`_time64` seconds).
    ExpirationTime(i64),
    /// `AbandonSale`: the delivery id and the statement.
    Delivery(i64, MarketStatement),
}

/// The part of `MarketDB` that the sale jobs use. `Err(DbError::Return(n))`
/// is the return value `n != 0` of the stored procedure.
pub trait SaleDb {
    /// PDB: `MarketDB::ReserveSale` (0x20b90). Gives the sale id. Return
    /// value 2: too many concurrent sales. 3: too many accumulated sales.
    ///
    /// # Errors
    /// The call failed.
    fn reserve_sale(&mut self, job: &ReserveSaleJob) -> DbResult<i64>;
    /// PDB: `MarketDB::CancelSaleReservation` (0x21150).
    ///
    /// # Errors
    /// The call failed.
    fn cancel_sale_reservation(&mut self, job: &CancelSaleReservationJob) -> DbResult<()>;
    /// PDB: `MarketDB::RegisterSale` (0x213c0). Gives the sale expiration
    /// time. An empty xml text goes to the DB as NULL.
    ///
    /// # Errors
    /// The call failed.
    fn register_sale(&mut self, job: &RegisterSaleJob) -> DbResult<i64>;
    /// PDB: `MarketDB::UpdateSalePrice` (0x21b00). Return value 2: the sale
    /// has a bid.
    ///
    /// # Errors
    /// The call failed.
    fn update_sale_price(&mut self, job: &UpdateSalePriceJob) -> DbResult<()>;
    /// PDB: `MarketDB::AbandonSale` (0x21ec0). Gives the delivery id and
    /// the statement. Return value 2: the sale has a bid.
    ///
    /// # Errors
    /// The call failed.
    fn abandon_sale(&mut self, job: &AbandonSaleJob) -> DbResult<(i64, MarketStatement)>;
}

/// The sale part of [`crate::store::InMemoryMarketDb`].
#[derive(Clone, Debug, Default)]
pub struct SaleMem {
    /// The last sale id that `ReserveSale` gave.
    pub last_sale_id: i64,
    /// The reserved sales (status RESERVING), by sale id. `RegisterSale`
    /// moves a sale to [`crate::store::InMemoryMarketDb::sales`].
    pub reserved: BTreeMap<i64, SaleInfo>,
}

/// The return value of the in-memory store when the row is not there. A
/// store choice: the stored procedures are not in the lift.
pub(crate) const MEM_NO_ROW: DbError = DbError::Return(1);
/// PDB: the return value 2 of `UpdateSalePrice` and `AbandonSale`.
const DB_RET_EXISTS_BID: i32 = 2;

impl crate::store::InMemoryMarketDb {
    fn sale_has_bid(&self, sale_id: i64) -> bool {
        self.bids.iter().any(|(id, _)| *id == sale_id)
    }

    fn sale_index(&self, sale_id: i64, seller_pc_id: i64) -> DbResult<usize> {
        self.sales
            .iter()
            .position(|row| {
                row.sale_info.sale_id == sale_id && row.sale_info.seller.participant_pc_id == seller_pc_id
            })
            .ok_or(MEM_NO_ROW)
    }
}

impl SaleDb for crate::store::InMemoryMarketDb {
    fn reserve_sale(&mut self, job: &ReserveSaleJob) -> DbResult<i64> {
        self.begin("ReserveSale")?;
        let used = self.sales.iter().map(|row| row.sale_info.sale_id).max();
        let sale_id = self.sale.last_sale_id.max(used.unwrap_or(0)).saturating_add(1);
        self.sale.last_sale_id = sale_id;
        let mut info = job.sale_info.clone();
        info.sale_id = sale_id;
        info.sale_status = SaleStatus::SALESTATUS_RESERVING;
        self.sale.reserved.insert(sale_id, info);
        Ok(sale_id)
    }

    fn cancel_sale_reservation(&mut self, job: &CancelSaleReservationJob) -> DbResult<()> {
        self.begin("CancelSaleReservation")?;
        match self.sale.reserved.get(&job.sale_id) {
            Some(info) if info.seller.participant_pc_id == job.seller_pc_id => {
                self.sale.reserved.remove(&job.sale_id);
                Ok(())
            }
            _ => Err(MEM_NO_ROW),
        }
    }

    fn register_sale(&mut self, job: &RegisterSaleJob) -> DbResult<i64> {
        self.begin("RegisterSale")?;
        let reserved = &mut self.sale.reserved;
        let mut info = match reserved.get(&job.sale_id) {
            Some(info) if info.seller.participant_pc_id == job.seller_pc_id => {
                reserved.remove(&job.sale_id).ok_or(MEM_NO_ROW)?
            }
            _ => return Err(MEM_NO_ROW),
        };
        // ❓ The unit of `_saleDuration`. The store reads it as seconds.
        let expiration_time = job.request_time.saturating_add(i64::from(job.sale_duration));
        info.pawn_id = job.pawn_id;
        info.unit_price = job.unit_price;
        info.sale_expiration_time = expiration_time;
        info.sale_status = SaleStatus::SALESTATUS_SELLING;
        self.sales.push(SaleRow {
            sale_info: info,
            sale_item_info: Some(job.sale_item_info.clone()),
        });
        Ok(expiration_time)
    }

    fn update_sale_price(&mut self, job: &UpdateSalePriceJob) -> DbResult<()> {
        self.begin("UpdateSalePrice")?;
        let index = self.sale_index(job.sale_id, job.seller_pc_id)?;
        if self.sale_has_bid(job.sale_id) {
            return Err(DbError::Return(DB_RET_EXISTS_BID));
        }
        if let Some(row) = self.sales.get_mut(index) {
            row.sale_info.sale_price = job.new_sale_price;
            row.sale_info.unit_price = job.new_unit_price;
            row.sale_info.bid_unit_price = job.new_bid_unit_price;
        }
        Ok(())
    }

    fn abandon_sale(&mut self, job: &AbandonSaleJob) -> DbResult<(i64, MarketStatement)> {
        self.begin("AbandonSale")?;
        let index = self.sale_index(job.sale_id, job.seller_pc_id)?;
        if self.sale_has_bid(job.sale_id) {
            return Err(DbError::Return(DB_RET_EXISTS_BID));
        }
        self.sales.remove(index);
        self.next_delivery_id += 1;
        Ok((self.next_delivery_id, self.statement.clone()))
    }
}

/// LIFT: no PDB name. Why step 1 of a job stops.
pub(crate) enum Stop {
    /// `Initialize` gives `false`: a log line only. No reply, no close.
    Decode,
    /// The sale context has a DB job in work (the C++ waits on `_lock`).
    Busy,
    /// `verifyParameter` or `handleJob` gives `false`: `ReplyFailure`.
    Fail(u64, Reason),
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

/// PDB: `ReplyFailure` of the five classes (`ReserveSaleJob`: 0xbd30).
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
        Kind::Reserve => svc.send(cx, session, &MarketDealerReserveSaleFail { tid, fail_reason }),
        Kind::Cancel => svc.send(
            cx,
            session,
            &MarketDealerCancelSaleReservationFail { tid, fail_reason },
        ),
        Kind::Register => svc.send(cx, session, &MarketDealerRegisterSaleFail { tid, fail_reason }),
        Kind::UpdatePrice => svc.send(cx, session, &MarketDealerUpdateSalePriceFail { tid, fail_reason }),
        Kind::Abandon => svc.send(cx, session, &MarketDealerAbandonSaleFail { tid, fail_reason }),
    }
}

/// LIFT: no PDB name. The `Decompose` step of `Initialize`.
pub(crate) fn decompose<'a, P: Command + Decode<'a>>(body: &'a [u8]) -> Result<P, Stop> {
    P::decode(&mut Reader::new(body)).map_err(|error| {
        tracing::error!(cmd = P::NAME, %error, "[md], Initialize; failed to decompose packet");
        Stop::Decode
    })
}

/// The entry of the agent dispatch. `None`: the command is not a sale command.
pub(crate) fn handle(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    session: SessionId,
    cmd: u16,
    body: &[u8],
) -> Option<Result<Handled, HandlerError>> {
    let (kind, step) = match cmd {
        MarketDealerReserveSaleReq::CMD => (Kind::Reserve, reserve_sale(svc, session, body)),
        MarketDealerCancelSaleReservationReq::CMD => {
            (Kind::Cancel, cancel_sale_reservation(svc, session, body))
        }
        MarketDealerRegisterSaleReq::CMD => (Kind::Register, register_sale(svc, cx, session, body)),
        MarketDealerUpdateSalePriceReq::CMD => (Kind::UpdatePrice, update_sale_price(svc, session, body)),
        MarketDealerAbandonSaleReq::CMD => (Kind::Abandon, abandon_sale(svc, session, body)),
        _ => return None,
    };
    Some(Ok(match step {
        Ok(call) => {
            cx.job(Job::Db(DbCall::Sale(call)));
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

/// PDB: `ReserveSaleJob::Initialize` (0xb6d0), `verifyParameter` and the
/// part of `handleJob` (0xbe20) before `MarketDB::ReserveSale`.
fn reserve_sale(svc: &MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<SaleDbCall, Stop> {
    let req: MarketDealerReserveSaleReq<'_> = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    let type_ok = req.sale_type > EconomySaleType::ECONOMY_SALETYPE_INVALID_TYPE.0
        && req.sale_type < EconomySaleType::ECONOMY_SALETYPE_GLOBAL_MAX.0;
    if !type_ok
        || req.seller_wid <= 0
        || req.seller_pc_id <= 0
        || req.seller_account_id == [0; 16]
        || req.seller_world_name.is_empty()
        || req.seller_name.is_empty()
        || req.sale_price <= 0
    {
        return Err(fail(Reason::MARKETDEALER_RESERVESALEFAIL_INVALID_PARAMETER));
    }
    let config = &svc.config;
    // Only an auction has a bid unit price. The DB gets NULL for 0.
    let bid_unit_price = if req.sale_type == EconomySaleType::ECONOMY_SALETYPE_AUCTION.0 {
        SaleContext::determine_bid_unit_price(req.sale_price, config.bid_price_unit_ratio)
            .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?
    } else {
        0
    };
    let sale_info = SaleInfo {
        sale_type: req.sale_type,
        seller: Participant {
            participant_wid: req.seller_wid,
            participant_pc_id: req.seller_pc_id,
            participant_account_id: req.seller_account_id,
            participant_world_name: req.seller_world_name.to_string_lossy(),
            participant_name: req.seller_name.to_string_lossy(),
        },
        sale_price: req.sale_price,
        unit_price: req.sale_price,
        bid_unit_price,
        ..SaleInfo::default()
    };
    // PARITY: the C++ adds two `int` values with no check. The port
    // saturates: no panic on peer data.
    let job = ReserveSaleJob {
        tid,
        sale_info,
        concurrent_sale_count: config
            .concurrent_sale_count
            .saturating_add(req.concurrent_sale_count_bonus),
        accumulated_sale_count: config
            .accumulated_sale_count
            .saturating_add(req.accumulated_sale_count_bonus),
        rule_reset_time: config.rule_reset_time,
    };
    Ok(SaleDbCall::ReserveSale(session, Box::new(job)))
}

/// LIFT: no PDB name. The start of each `handleJob` that works on a sale:
/// `GetContext`, then the lock.
pub(crate) fn locked_context(
    svc: &mut MarketDealerDaemon,
    sale_id: i64,
    tid: u64,
    no_such_sale: Reason,
) -> Result<&mut SaleContext, Stop> {
    let context = svc
        .sale_context_manager
        .get_context_mut(sale_id)
        .ok_or(Stop::Fail(tid, no_such_sale))?;
    if context.busy {
        return Err(Stop::Busy);
    }
    Ok(context)
}

/// PDB: `CancelSaleReservationJob::Initialize` (0xc160), `verifyParameter`
/// and the part of `handleJob` (0xc450) before the DB call.
fn cancel_sale_reservation(
    svc: &mut MarketDealerDaemon,
    session: SessionId,
    body: &[u8],
) -> Result<SaleDbCall, Stop> {
    let req: MarketDealerCancelSaleReservationReq = decompose(body)?;
    let tid = req.tid;
    if req.sale_id <= 0 || req.seller_pc_id <= 0 {
        let reason = Reason::MARKETDEALER_CANCELSALERESERVATIONFAIL_INVALID_PARAMETER;
        return Err(Stop::Fail(tid, reason));
    }
    // The C++ gives NO_SUCH_SALE for each of the three checks.
    let no_such_sale = Reason::MARKETDEALER_CANCELSALERESERVATIONFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_RESERVING
        || info.seller.participant_pc_id != req.seller_pc_id
    {
        return Err(Stop::Fail(tid, no_such_sale));
    }
    context.busy = true;
    let job = CancelSaleReservationJob {
        tid,
        sale_id: req.sale_id,
        seller_pc_id: req.seller_pc_id,
    };
    Ok(SaleDbCall::CancelSaleReservation(session, job))
}

/// PDB: `RegisterSaleJob::Initialize` (0xc8a0), `verifyParameter` (0xcd60)
/// and the part of `handleJob` (0xd170) before `MarketDB::RegisterSale`.
/// `body` is the payload of the fragment packet.
fn register_sale(
    svc: &mut MarketDealerDaemon,
    cx: &MdCx<'_>,
    session: SessionId,
    body: &[u8],
) -> Result<SaleDbCall, Stop> {
    let req: MarketDealerRegisterSaleReq<'_> = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0 || req.seller_pc_id <= 0 || req.pawn_id <= 0 || req.sale_duration <= 0 {
        return Err(fail(Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_PARAMETER));
    }
    let sale_item_info = SaleItemInfo {
        item_common_category: req.item_common_category,
        item_first_category: req.item_first_category,
        item_second_category: req.item_second_category,
        item_third_category: req.item_third_category,
        item_type: req.item_type,
        item_instance_id: req.item_instance_id,
        item_data_id: req.item_data_id,
        item_level: req.item_level,
        item_exp: req.item_exp,
        item_amount: req.item_amount,
        item_grade: req.item_grade,
        item_equip_level: req.item_equip_level,
        item_xml_data: req.item_xml_data.to_string_lossy(),
    };
    match sale_item_info.check_item_data_validity() {
        Reason::MARKETDEALER_NO_ERROR => {}
        reason @ (Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_ITEM_DATA
        | Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_MONEY_ITEM_DATA
        | Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_DEFAULT_ITEM_DATA
        | Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_CUSTOM_ITEM_DATA) => return Err(fail(reason)),
        _ => return Err(fail(Reason::MARKETDEALER_UNKNOWN_ERROR)),
    }
    let request_time = MarketDealerDaemon::time64(cx);
    let no_such_sale = Reason::MARKETDEALER_REGISTERSALEFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_RESERVING {
        return Err(fail(Reason::MARKETDEALER_REGISTERSALEFAIL_INVALID_SALE_STATUS));
    }
    if info.seller.participant_pc_id != req.seller_pc_id {
        return Err(fail(Reason::MARKETDEALER_REGISTERSALEFAIL_PCID_IS_NOT_SAME));
    }
    let unit_price = SaleContext::determine_unit_price(info.sale_price, sale_item_info.item_amount)
        .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?;
    context.busy = true;
    let job = RegisterSaleJob {
        tid,
        sale_id: req.sale_id,
        seller_pc_id: req.seller_pc_id,
        pawn_id: req.pawn_id,
        sale_duration: req.sale_duration,
        unit_price,
        sale_item_info,
        request_time,
    };
    Ok(SaleDbCall::RegisterSale(session, Box::new(job)))
}

/// PDB: `UpdateSalePriceJob::Initialize` (0xd700), `verifyParameter` and
/// the part of `handleJob` (0xdb30) before `MarketDB::UpdateSalePrice`.
fn update_sale_price(
    svc: &mut MarketDealerDaemon,
    session: SessionId,
    body: &[u8],
) -> Result<SaleDbCall, Stop> {
    let req: MarketDealerUpdateSalePriceReq = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0 || req.seller_pc_id <= 0 || req.new_sale_price <= 0 {
        return Err(fail(Reason::MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_PARAMETER));
    }
    let ratio = svc.config.bid_price_unit_ratio;
    let no_such_sale = Reason::MARKETDEALER_UPDATESALEPRICEFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_SALE_STATUS));
    }
    if info.seller.participant_pc_id != req.seller_pc_id {
        return Err(fail(Reason::MARKETDEALER_UPDATESALEPRICEFAIL_PCID_IS_NOT_SAME));
    }
    let auction = context.sale_type() == EconomySaleType::ECONOMY_SALETYPE_AUCTION;
    if auction && context.bid_count > 0 {
        return Err(fail(Reason::MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID));
    }
    let new_bid_unit_price = if auction {
        SaleContext::determine_bid_unit_price(req.new_sale_price, ratio)
            .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?
    } else {
        0
    };
    let item_amount = context.sale_item_info.item_amount;
    let new_unit_price = SaleContext::determine_unit_price(req.new_sale_price, item_amount)
        .ok_or_else(|| fail(Reason::MARKETDEALER_SYSTEM_ERROR))?;
    let job = UpdateSalePriceJob {
        tid,
        sale_id: req.sale_id,
        sale_type: info.sale_type,
        seller_pc_id: req.seller_pc_id,
        new_sale_price: req.new_sale_price,
        new_unit_price,
        new_bid_unit_price,
    };
    context.busy = true;
    Ok(SaleDbCall::UpdateSalePrice(session, job))
}

/// PDB: `AbandonSaleJob::Initialize` (0xe1d0), `verifyParameter` and the
/// part of `handleJob` (0xe4c0) before `MarketDB::AbandonSale`.
fn abandon_sale(svc: &mut MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<SaleDbCall, Stop> {
    let req: MarketDealerAbandonSaleReq = decompose(body)?;
    let tid = req.tid;
    let fail = |reason| Stop::Fail(tid, reason);
    if req.sale_id <= 0 || req.seller_pc_id <= 0 {
        return Err(fail(Reason::MARKETDEALER_ABANDONSALEFAIL_INVALID_PARAMETER));
    }
    let no_such_sale = Reason::MARKETDEALER_ABANDONSALEFAIL_NO_SUCH_SALE;
    let context = locked_context(svc, req.sale_id, tid, no_such_sale)?;
    let info = &context.sale_info;
    if info.sale_status != SaleStatus::SALESTATUS_SELLING {
        return Err(fail(Reason::MARKETDEALER_ABANDONSALEFAIL_INVALID_SALE_STATUS));
    }
    if info.seller.participant_pc_id != req.seller_pc_id {
        return Err(fail(Reason::MARKETDEALER_ABANDONSALEFAIL_PCID_IS_NOT_SAME));
    }
    if context.sale_type() == EconomySaleType::ECONOMY_SALETYPE_AUCTION && context.bid_count > 0 {
        return Err(fail(Reason::MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID));
    }
    let job = AbandonSaleJob {
        tid,
        sale_id: req.sale_id,
        sale_type: info.sale_type,
        seller_pc_id: req.seller_pc_id,
    };
    context.busy = true;
    Ok(SaleDbCall::AbandonSale(session, job))
}

/// Runs one DB call. The job runner calls this function on a job thread.
pub(crate) fn run<T: MarketDb>(store: &mut T, call: &SaleDbCall) -> DbResult<SaleDbOut> {
    match call {
        SaleDbCall::ReserveSale(_, job) => store.reserve_sale(job).map(SaleDbOut::SaleId),
        SaleDbCall::CancelSaleReservation(_, job) => {
            store.cancel_sale_reservation(job).map(|()| SaleDbOut::None)
        }
        SaleDbCall::RegisterSale(_, job) => store.register_sale(job).map(SaleDbOut::ExpirationTime),
        SaleDbCall::UpdateSalePrice(_, job) => store.update_sale_price(job).map(|()| SaleDbOut::None),
        SaleDbCall::AbandonSale(_, job) => store
            .abandon_sale(job)
            .map(|(delivery_id, statement)| SaleDbOut::Delivery(delivery_id, statement)),
    }
}

/// LIFT: no PDB name. Clears the busy flag of the sale after the DB call
/// and gives the context. `Err`: the context is gone. That is not possible
/// while the flag is set; the reply is SYSTEM_ERROR.
pub(crate) fn unlock(svc: &mut MarketDealerDaemon, sale_id: i64) -> Result<&mut SaleContext, Reason> {
    let Some(context) = svc.sale_context_manager.get_context_mut(sale_id) else {
        tracing::error!(sale_id, "[md], sale context is gone after the db call");
        return Err(Reason::MARKETDEALER_SYSTEM_ERROR);
    };
    context.busy = false;
    Ok(context)
}

/// LIFT: no PDB name. The fail reason of a failed DB call. `exists_bid`:
/// the reason for the return value 2.
pub(crate) fn db_failure(error: DbError, what: &'static str, exists_bid: Option<Reason>) -> Reason {
    error.log(what);
    match exists_bid {
        Some(reason) if error.db_ret_value() == DB_RET_EXISTS_BID => reason,
        _ => Reason::MARKETDEALER_DB_ERROR,
    }
}

/// Applies the result of one DB call on the home shard, then replies.
pub(crate) fn done(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    call: SaleDbCall,
    result: DbResult<SaleDbOut>,
) {
    match call {
        SaleDbCall::ReserveSale(session, job) => {
            let tid = job.tid;
            match reserve_sale_done(svc, *job, result) {
                Ok(sale_id) => svc.send(cx, session, &MarketDealerReserveSaleOk { tid, sale_id }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Reserve, tid, reason),
            }
        }
        SaleDbCall::CancelSaleReservation(session, job) => {
            let tid = job.tid;
            match cancel_sale_reservation_done(svc, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerCancelSaleReservationOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Cancel, tid, reason),
            }
        }
        SaleDbCall::RegisterSale(session, job) => {
            let tid = job.tid;
            match register_sale_done(svc, *job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerRegisterSaleOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Register, tid, reason),
            }
        }
        SaleDbCall::UpdateSalePrice(session, job) => {
            let tid = job.tid;
            match update_sale_price_done(svc, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerUpdateSalePriceOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::UpdatePrice, tid, reason),
            }
        }
        SaleDbCall::AbandonSale(session, job) => {
            let tid = job.tid;
            // PDB: `Postman::DeliverPost` runs in `handleJob`, before the reply.
            match abandon_sale_done(svc, cx, &job, result) {
                Ok(()) => svc.send(cx, session, &MarketDealerAbandonSaleOk { tid }),
                Err(reason) => reply_failure(svc, cx, session, Kind::Abandon, tid, reason),
            }
        }
    }
}

/// PDB: `ReserveSaleJob::handleJob` (0xbe20), the part after
/// `MarketDB::ReserveSale`.
///
/// BUG(fixed): 0xbe20: the C++ does not check the `SaleContext` alloc and
/// gives a null context to `AddContext`. Fix: the context is a value.
/// Client sees: same.
fn reserve_sale_done(
    svc: &mut MarketDealerDaemon,
    job: ReserveSaleJob,
    result: DbResult<SaleDbOut>,
) -> Result<i64, Reason> {
    let sale_id = match result {
        Ok(SaleDbOut::SaleId(sale_id)) => sale_id,
        Ok(_) => return Err(Reason::MARKETDEALER_DB_ERROR),
        Err(error) => {
            error.log("ReserveSaleJob::handleJob");
            return Err(match error.db_ret_value() {
                2 => Reason::MARKETDEALER_RESERVESALEFAIL_EXCEEDED_CONCURRENT_SALE_COUNT,
                3 => Reason::MARKETDEALER_RESERVESALEFAIL_EXCEEDED_ACCUMULATED_SALE_COUNT,
                _ => Reason::MARKETDEALER_DB_ERROR,
            });
        }
    };
    let mut sale_info = job.sale_info;
    sale_info.sale_id = sale_id;
    sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    if !svc.sale_context_manager.add_context(SaleContext::new(sale_info)) {
        // PDB: a crash log line; the job gives `true`.
        tracing::error!(tid = job.tid, sale_id, "[md], failed to add sale context");
    }
    Ok(sale_id)
}

/// PDB: `CancelSaleReservationJob::handleJob` (0xc450), the part after
/// `MarketDB::CancelSaleReservation`.
fn cancel_sale_reservation_done(
    svc: &mut MarketDealerDaemon,
    job: &CancelSaleReservationJob,
    result: DbResult<SaleDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    result.map_err(|error| db_failure(error, "CancelSaleReservationJob::handleJob", None))?;
    context.sale_info.sale_status = SaleStatus::SALESTATUS_RESERVATION_CANCELLATION;
    if svc.sale_context_manager.remove_context(job.sale_id).is_none() {
        tracing::error!(sale_id = job.sale_id, "[md], failed to remove sale context");
    }
    Ok(())
}

/// PDB: `RegisterSaleJob::handleJob` (0xd170), the part after
/// `MarketDB::RegisterSale`.
fn register_sale_done(
    svc: &mut MarketDealerDaemon,
    job: RegisterSaleJob,
    result: DbResult<SaleDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    let expiration_time = match result {
        Ok(SaleDbOut::ExpirationTime(time)) => time,
        Ok(_) => return Err(Reason::MARKETDEALER_DB_ERROR),
        Err(error) => return Err(db_failure(error, "RegisterSaleJob::handleJob", None)),
    };
    let info = &mut context.sale_info;
    info.pawn_id = job.pawn_id;
    info.unit_price = job.unit_price;
    info.sale_expiration_time = expiration_time;
    info.sale_status = SaleStatus::SALESTATUS_SELLING;
    context.sale_item_info = job.sale_item_info;
    if !svc
        .sale_time_context_manager
        .add_context(job.sale_id, expiration_time)
    {
        // PDB: a crash log line; the job gives `true`.
        tracing::error!(sale_id = job.sale_id, "[md], failed to add saletime context");
    }
    Ok(())
}

/// PDB: `UpdateSalePriceJob::handleJob` (0xdb30), the part after
/// `MarketDB::UpdateSalePrice`.
fn update_sale_price_done(
    svc: &mut MarketDealerDaemon,
    job: &UpdateSalePriceJob,
    result: DbResult<SaleDbOut>,
) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;
    result.map_err(|error| {
        let exists_bid = Reason::MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID;
        db_failure(error, "UpdateSalePriceJob::handleJob", Some(exists_bid))
    })?;
    let auction = context.sale_type() == EconomySaleType::ECONOMY_SALETYPE_AUCTION;
    let info = &mut context.sale_info;
    if auction {
        info.bid_unit_price = job.new_bid_unit_price;
    }
    info.unit_price = job.new_unit_price;
    info.sale_price = job.new_sale_price;
    Ok(())
}

/// PDB: `AbandonSaleJob::handleJob` (0xe4c0), the part after
/// `MarketDB::AbandonSale`.
///
/// BUG(fixed): 0xe4c0: the C++ does not check the `DeliveryContext` alloc
/// and locks a null context. Fix: the context is a value. Client sees: same.
fn abandon_sale_done(
    svc: &mut MarketDealerDaemon,
    cx: &mut MdCx<'_>,
    job: &AbandonSaleJob,
    result: DbResult<SaleDbOut>,
) -> Result<(), Reason> {
    let sale_id = job.sale_id;
    let context = unlock(svc, sale_id)?;
    let (delivery_id, statement) = match result {
        Ok(SaleDbOut::Delivery(delivery_id, statement)) => (delivery_id, statement),
        Ok(_) => return Err(Reason::MARKETDEALER_DB_ERROR),
        Err(error) => {
            let exists_bid = Reason::MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID;
            return Err(db_failure(error, "AbandonSaleJob::handleJob", Some(exists_bid)));
        }
    };
    context.sale_info.sale_status = SaleStatus::SALESTATUS_SALE_ABANDONMENT;
    let info = &context.sale_info;
    let time = info.sale_expiration_time;
    let delivery = DeliveryContext::with_item(
        DeliveryInfo {
            delivery_id,
            delivery_reason: DeliveryReason::ECONOMY_MARKET_DELIVERYREASON_SALE_ABANDONMENT.0,
            sale_id,
            pawn_id: info.pawn_id,
            pawn_service_id: info.sale_id,
            pawn_owner: info.seller.clone(),
            recipient: info.seller.clone(),
            market_statement: statement,
            job_status: JobStatus::JOBSTATUS_DELIVERY_READY,
        },
        &context.sale_item_info,
    );
    if !svc.sale_time_context_manager.remove_context(sale_id, time) {
        tracing::error!(sale_id, "[md], failed to remove saletime context");
    }
    if svc.sale_context_manager.remove_context(sale_id).is_none() {
        tracing::error!(sale_id, "[md], failed to remove sale context");
    }
    svc.add_and_deliver(cx, delivery);
    Ok(())
}
