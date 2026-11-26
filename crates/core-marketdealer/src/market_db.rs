//! PDB: `MarketDB` (MarketDB.obj). The DB work of the daemon.
//!
//! The C++ calls the stored procedures on the I/O thread, with the context
//! lock held. The core cannot block. Each call is a [`DbCall`] in a
//! [`Job`]; the result comes back as [`Msg::Db`]. The row checks of the C++
//! `MarketDB::Load*` functions stay in the core (`apply_*` functions).

use contract::SessionId;
use contract::service::JobRunner;

use crate::bid_jobs::{self, BidDb, BidDbCall, BidDbOut};
use crate::dealings::{BidInfo, BidStatus, DeliveryRelation, MarketStatement, PurchaseInfo};
use crate::delivery_context::{DeliveryContext, DeliveryInfo};
use crate::error::{DbError, DbResult};
use crate::job_context::DeliveryStatusJob;
use crate::management_job_context::{
    RetrySingleDeliveryFailureManagementJob, UpdateStatusToReportFailureManagementJob,
};
use crate::market_dealer_daemon::{Job, MarketDealerDaemon, Msg};
use crate::market_dealer_define::EconomySaleType;
use crate::purchase_jobs::{self, PurchaseDb, PurchaseDbCall, PurchaseDbOut};
use crate::retrieve_jobs::{self, RetrieveDb, RetrieveDbCall, RetrieveDbOut};
use crate::sale_context::{SaleContext, SaleInfo, SaleItemInfo, SaleStatus};
use crate::sale_jobs::{self, SaleDb, SaleDbCall, SaleDbOut};

/// One row of `LoadSaleList`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaleRow {
    /// The sale columns.
    pub sale_info: SaleInfo,
    /// The item columns. `None`: the columns are NULL.
    pub sale_item_info: Option<SaleItemInfo>,
}

/// One row of `LoadDeliveryList`, `LoadRetryReadyDeliveryList` and
/// `LoadRetryReadySingleDelivery`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryRow {
    /// The delivery columns (1 to 14).
    pub delivery_info: DeliveryInfo,
    /// Column 15.
    pub money_amount: i64,
    /// The item columns (16 to 28). `None`: the columns are NULL.
    pub sale_item_info: Option<SaleItemInfo>,
}

/// The data of the start load.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadData {
    /// `LoadSaleList`.
    pub sales: Vec<SaleRow>,
    /// `LoadBidList`: sale id and bid.
    pub bids: Vec<(i64, BidInfo)>,
    /// `LoadPurchaseList`: sale id and purchase.
    pub purchases: Vec<(i64, PurchaseInfo)>,
    /// `LoadDeliveryList`.
    pub deliveries: Vec<DeliveryRow>,
}

/// PDB: `MarketDB`. One method for each stored procedure call. An
/// implementation gives `Err(DbError::Return(n))` when the procedure gives
/// the return value `n != 0`.
pub trait MarketDb: SaleDb + BidDb + PurchaseDb + RetrieveDb + Send + 'static {
    /// PDB: `MarketDB::LoadSaleList` (0x1cc10), the fetch part.
    fn load_sale_list(&mut self) -> DbResult<Vec<SaleRow>>;
    /// PDB: `MarketDB::LoadBidList`, the fetch part.
    fn load_bid_list(&mut self) -> DbResult<Vec<(i64, BidInfo)>>;
    /// PDB: `MarketDB::LoadPurchaseList`, the fetch part.
    fn load_purchase_list(&mut self) -> DbResult<Vec<(i64, PurchaseInfo)>>;
    /// PDB: `MarketDB::LoadDeliveryList` (0x1e400), the fetch part.
    fn load_delivery_list(&mut self) -> DbResult<Vec<DeliveryRow>>;
    /// PDB: `MarketDB::ExpireSale`. Gives the item delivery id and the statement.
    fn expire_sale(&mut self, sale_id: i64) -> DbResult<(i64, MarketStatement)>;
    /// PDB: `MarketDB::ExpireAuction`. `array_size` is the largest row count.
    fn expire_auction(
        &mut self,
        sale_id: i64,
        rule_reset_time: i32,
        array_size: i32,
    ) -> DbResult<Vec<DeliveryRelation>>;
    /// PDB: `MarketDB::UpdateStatusToReporting`.
    fn update_status_to_reporting(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToReportSuccess`.
    fn update_status_to_report_success(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToPawnRemovalSuccess`.
    fn update_status_to_pawn_removal_success(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToPawnRemovalFailure`.
    fn update_status_to_pawn_removal_failure(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToPostRegistrationSuccess`.
    fn update_status_to_post_registration_success(
        &mut self,
        delivery_id: i64,
        receipt_id: i64,
    ) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToPostRegistrationFailure`.
    fn update_status_to_post_registration_failure(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::UpdateStatusToRetryReady`.
    fn update_status_to_retry_ready(&mut self, delivery_id: i64) -> DbResult<()>;
    /// PDB: `MarketDB::LoadRetryReadySingleDelivery` (0x25dd0), the fetch
    /// part. `None`: the procedure gives no row.
    fn load_retry_ready_single_delivery(&mut self, delivery_id: i64) -> DbResult<Option<DeliveryRow>>;
    /// PDB: `MarketDB::ResetDeliveryFailureByManager`.
    fn reset_delivery_failure_by_manager(
        &mut self,
        delivery_id: i64,
        sale_id: i64,
        recipient_pc_id: i64,
    ) -> DbResult<()>;
    /// PDB: `MarketDB::ResetAllDeliveryFailureByManager`.
    fn reset_all_delivery_failure_by_manager(&mut self) -> DbResult<()>;
    /// PDB: `MarketDB::LoadRetryReadyDeliveryList` (0x27b50), the fetch part.
    fn load_retry_ready_delivery_list(&mut self) -> DbResult<Vec<DeliveryRow>>;
    /// PDB: `MarketDB::UpdateStatusToReportFailure`.
    fn update_status_to_report_failure(
        &mut self,
        delivery_id: i64,
        sale_id: i64,
        recipient_pc_id: i64,
    ) -> DbResult<()>;
}

/// One DB step of the core. The variant holds all data the core needs when
/// the result comes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DbCall {
    /// The start load: the four `MarketDB::Load*List` calls.
    Load,
    /// `MarketDB::ExpireSale` for `InstantSaleTimeoutEvent`.
    ExpireSale {
        /// The sale.
        sale_id: i64,
    },
    /// `MarketDB::ExpireAuction` for `AuctionTimeoutEvent`.
    ExpireAuction {
        /// The sale.
        sale_id: i64,
        /// PDB: `MarketDealerConfig::_ruleResetTime`.
        rule_reset_time: i32,
        /// PDB: `arraySize` (bid count + 1).
        array_size: i32,
    },
    /// `MarketDB::UpdateStatusToReporting` for `Postman::DeliverPost`.
    UpdateStatusToReporting {
        /// The delivery.
        delivery_id: i64,
    },
    /// The DB call of one `UpdateStatusTo*Job` of the agent port.
    DeliveryStatus {
        /// The session that gets the reply.
        session: SessionId,
        /// The decoded job.
        job: DeliveryStatusJob,
    },
    /// `ResetDeliveryFailureByManager`, then `LoadRetryReadySingleDelivery`.
    RetrySingleDeliveryFailure {
        /// The session that gets the reply.
        session: SessionId,
        /// The decoded job.
        job: RetrySingleDeliveryFailureManagementJob,
    },
    /// `ResetAllDeliveryFailureByManager`, then `LoadRetryReadyDeliveryList`.
    RetryAllDeliveryFailure {
        /// The session that gets the reply.
        session: SessionId,
        /// The transaction id.
        tid: u64,
    },
    /// `MarketDB::UpdateStatusToReportFailure`.
    UpdateStatusToReportFailure {
        /// The session that gets the reply.
        session: SessionId,
        /// The decoded job.
        job: UpdateStatusToReportFailureManagementJob,
        /// `true`: the job found a delivery context and set it busy.
        has_context: bool,
    },
    /// A call of `sale_jobs`.
    Sale(SaleDbCall),
    /// A call of `bid_jobs`.
    Bid(BidDbCall),
    /// A call of `purchase_jobs`.
    Purchase(PurchaseDbCall),
    /// A call of `retrieve_jobs`.
    Retrieve(RetrieveDbCall),
}

/// The out values of a [`DbCall`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DbOut {
    /// No out value.
    None,
    /// [`DbCall::Load`].
    Load(LoadData),
    /// [`DbCall::ExpireSale`]: the item delivery id and the statement.
    ExpireSale(i64, MarketStatement),
    /// [`DbCall::ExpireAuction`].
    ExpireAuction(Vec<DeliveryRelation>),
    /// [`DbCall::RetrySingleDeliveryFailure`]. `None`: no row.
    Delivery(Option<Box<DeliveryRow>>),
    /// [`DbCall::RetryAllDeliveryFailure`].
    Deliveries(Vec<DeliveryRow>),
    /// [`DbCall::Sale`].
    Sale(SaleDbOut),
    /// [`DbCall::Bid`].
    Bid(BidDbOut),
    /// [`DbCall::Purchase`].
    Purchase(PurchaseDbOut),
    /// [`DbCall::Retrieve`].
    Retrieve(RetrieveDbOut),
}

/// A finished [`DbCall`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DbDone {
    /// The call.
    pub call: DbCall,
    /// The result.
    pub result: DbResult<DbOut>,
}

/// LIFT: no PDB name. Runs one call on a store. The C++ order of the calls
/// in a job is kept.
pub fn run_db_call<T: MarketDb>(store: &mut T, call: &DbCall) -> DbResult<DbOut> {
    match call {
        DbCall::Load => Ok(DbOut::Load(LoadData {
            sales: store.load_sale_list()?,
            bids: store.load_bid_list()?,
            purchases: store.load_purchase_list()?,
            deliveries: store.load_delivery_list()?,
        })),
        DbCall::ExpireSale { sale_id } => {
            let (delivery_id, statement) = store.expire_sale(*sale_id)?;
            Ok(DbOut::ExpireSale(delivery_id, statement))
        }
        DbCall::ExpireAuction {
            sale_id,
            rule_reset_time,
            array_size,
        } => Ok(DbOut::ExpireAuction(store.expire_auction(
            *sale_id,
            *rule_reset_time,
            *array_size,
        )?)),
        DbCall::UpdateStatusToReporting { delivery_id } => store
            .update_status_to_reporting(*delivery_id)
            .map(|()| DbOut::None),
        DbCall::DeliveryStatus { job, .. } => job.run(store).map(|()| DbOut::None),
        DbCall::RetrySingleDeliveryFailure { job, .. } => {
            store.reset_delivery_failure_by_manager(job.delivery_id, job.sale_id, job.recipient_pc_id)?;
            let row = store.load_retry_ready_single_delivery(job.delivery_id)?;
            Ok(DbOut::Delivery(row.map(Box::new)))
        }
        DbCall::RetryAllDeliveryFailure { .. } => {
            store.reset_all_delivery_failure_by_manager()?;
            Ok(DbOut::Deliveries(store.load_retry_ready_delivery_list()?))
        }
        DbCall::UpdateStatusToReportFailure { job, .. } => store
            .update_status_to_report_failure(job.delivery_id, job.sale_id, job.recipient_pc_id)
            .map(|()| DbOut::None),
        DbCall::Sale(call) => sale_jobs::run(store, call).map(DbOut::Sale),
        DbCall::Bid(call) => bid_jobs::run(store, call).map(DbOut::Bid),
        DbCall::Purchase(call) => purchase_jobs::run(store, call).map(DbOut::Purchase),
        DbCall::Retrieve(call) => retrieve_jobs::run(store, call).map(DbOut::Retrieve),
    }
}

/// The job runner of MarketDealerDaemon. One for each pool thread.
#[derive(Debug)]
pub struct StoreJobRunner<T> {
    store: T,
}

impl<T: MarketDb> StoreJobRunner<T> {
    /// Makes a runner on a store.
    pub const fn new(store: T) -> Self {
        Self { store }
    }

    /// The store of the runner.
    pub const fn store_mut(&mut self) -> &mut T {
        &mut self.store
    }
}

impl<T: MarketDb> JobRunner<MarketDealerDaemon> for StoreJobRunner<T> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        match job {
            Job::Db(call) => {
                let result = run_db_call(&mut self.store, &call);
                Some(Msg::Db(Box::new(DbDone { call, result })))
            }
        }
    }
}

/// LIFT: no PDB name. The row check of `LoadDeliveryList` and the two
/// `LoadRetryReady*` functions: a delivery has an item or money, not both
/// and not neither. `None`: the row is not valid.
#[must_use]
pub fn delivery_context_of_row(row: DeliveryRow) -> Option<DeliveryContext> {
    match row.sale_item_info {
        None if row.money_amount == 0 => None,
        Some(_) if row.money_amount > 0 => None,
        Some(item) => Some(DeliveryContext::with_item(row.delivery_info, &item)),
        None => Some(DeliveryContext::with_money(row.delivery_info, row.money_amount)),
    }
}

impl MarketDealerDaemon {
    /// PDB: the row loops of `MarketDB::LoadSaleList` (0x1cc10),
    /// `LoadBidList`, `LoadPurchaseList` and `LoadDeliveryList` (0x1e400).
    pub(crate) fn apply_load(&mut self, data: LoadData) {
        for row in data.sales {
            let status = row.sale_info.sale_status;
            let has_item = row.sale_item_info.is_some();
            if (status == SaleStatus::SALESTATUS_RESERVING && has_item)
                || (status == SaleStatus::SALESTATUS_SELLING && !has_item)
            {
                tracing::error!(
                    sale_id = row.sale_info.sale_id,
                    "[md], LoadSaleList; invalid sale row"
                );
                continue;
            }
            let (sale_id, time) = (row.sale_info.sale_id, row.sale_info.sale_expiration_time);
            let context = match row.sale_item_info {
                Some(item) => SaleContext::with_item(row.sale_info, item),
                None => SaleContext::new(row.sale_info),
            };
            if !self.sale_context_manager.add_context(context) {
                tracing::error!(sale_id, "[md], LoadSaleList; failed to add sale context");
                continue;
            }
            if status == SaleStatus::SALESTATUS_SELLING
                && !self.sale_time_context_manager.add_context(sale_id, time)
            {
                tracing::error!(sale_id, "[md], LoadSaleList; failed to add sale time context");
            }
        }
        for (sale_id, bid_info) in data.bids {
            let Some(sale) = self.sale_context_manager.get_context_mut(sale_id) else {
                tracing::error!(sale_id, "[md], LoadBidList; no such sale");
                continue;
            };
            if sale.sale_info.sale_status != SaleStatus::SALESTATUS_SELLING
                || sale.sale_type() != EconomySaleType::ECONOMY_SALETYPE_AUCTION
            {
                tracing::error!(sale_id, "[md], LoadBidList; invalid sale status or sale type");
                continue;
            }
            let bidding = bid_info.bid_status == BidStatus::BIDSTATUS_BIDDING;
            if !sale.add_bid_context(bid_info) {
                tracing::error!(sale_id, "[md], LoadBidList; failed to add bid context");
                continue;
            }
            if bidding {
                sale.bid_count += 1;
            }
        }
        for (sale_id, purchase_info) in data.purchases {
            let Some(sale) = self.sale_context_manager.get_context_mut(sale_id) else {
                tracing::error!(sale_id, "[md], LoadPurchaseList; no such sale");
                continue;
            };
            if sale.sale_info.sale_status != SaleStatus::SALESTATUS_SELLING
                || sale.sale_type() != EconomySaleType::ECONOMY_SALETYPE_INSTANT_SALE
            {
                tracing::error!(
                    sale_id,
                    "[md], LoadPurchaseList; invalid sale status or sale type"
                );
                continue;
            }
            if !sale.add_purchase_context(purchase_info) {
                tracing::error!(sale_id, "[md], LoadPurchaseList; failed to add purchase context");
            }
        }
        self.apply_delivery_rows(data.deliveries);
    }

    /// PDB: the row loop of `MarketDB::LoadDeliveryList` (0x1e400) and
    /// `MarketDB::LoadRetryReadyDeliveryList` (0x27b50).
    ///
    /// BUG(fixed): 0x1e400, 0x27b50, 0x25dd0: the C++ does not check the
    /// `DeliveryContext` alloc and reads a null pointer. Fix: the context is
    /// a value; no alloc can fail here. Client sees: same.
    pub(crate) fn apply_delivery_rows(&mut self, rows: Vec<DeliveryRow>) {
        for row in rows {
            let delivery_id = row.delivery_info.delivery_id;
            let Some(context) = delivery_context_of_row(row) else {
                tracing::error!(delivery_id, "[md], LoadDeliveryList; invalid delivery row");
                continue;
            };
            if !self.delivery_context_manager.add_context(context) {
                tracing::error!(
                    delivery_id,
                    "[md], LoadDeliveryList; failed to add delivery context"
                );
            }
        }
    }
}

impl DbError {
    /// LIFT: no PDB name. Log text for a failed call.
    pub(crate) fn log(self, what: &'static str) {
        tracing::error!(db_ret_value = self.db_ret_value(), "[md], {what}; db call failed");
    }
}
