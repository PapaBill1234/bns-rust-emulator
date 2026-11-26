//! A [`MarketDb`] in memory, for tests and for a host with no SQL server.
//!
//! The store keeps rows and status values. It does not copy the rules of
//! the stored procedures: those are not in the lift.

use std::collections::BTreeMap;

use crate::bid_jobs::BidMem;
use crate::dealings::{BidInfo, DeliveryRelation, MarketStatement, PurchaseInfo};
use crate::delivery_context::JobStatus;
use crate::error::{DbError, DbResult};
use crate::market_db::{DeliveryRow, MarketDb, SaleRow};
use crate::purchase_jobs::PurchaseMem;
use crate::retrieve_jobs::RetrieveMem;
use crate::sale_jobs::SaleMem;

/// A [`MarketDb`] in memory.
#[derive(Clone, Debug, Default)]
pub struct InMemoryMarketDb {
    /// The rows of `LoadSaleList`.
    pub sales: Vec<SaleRow>,
    /// The rows of `LoadBidList`.
    pub bids: Vec<(i64, BidInfo)>,
    /// The rows of `LoadPurchaseList`.
    pub purchases: Vec<(i64, PurchaseInfo)>,
    /// The rows of `LoadDeliveryList`.
    pub deliveries: Vec<DeliveryRow>,
    /// The deliveries that failed (status REPORT_FAILURE and the like). The
    /// manager reset calls move them to the retry ready rows.
    pub failed_deliveries: Vec<DeliveryRow>,
    /// The rows of `LoadRetryReadyDeliveryList`.
    pub retry_ready: Vec<DeliveryRow>,
    /// The relations `ExpireAuction` gives, by sale id.
    pub auction_relations: BTreeMap<i64, Vec<DeliveryRelation>>,
    /// The statement `ExpireSale` gives.
    pub statement: MarketStatement,
    /// The next delivery id of `ExpireSale`.
    pub next_delivery_id: i64,
    /// The status of each delivery the store saw an update for.
    pub delivery_status: BTreeMap<i64, JobStatus>,
    /// When set, the next call fails with this error.
    pub fail_next: Option<DbError>,
    /// The names of the calls, in order.
    pub calls: Vec<&'static str>,
    /// The state of `sale_jobs`.
    pub sale: SaleMem,
    /// The state of `bid_jobs`.
    pub bid: BidMem,
    /// The state of `purchase_jobs`.
    pub purchase: PurchaseMem,
    /// The state of `retrieve_jobs`.
    pub retrieve: RetrieveMem,
}

impl InMemoryMarketDb {
    /// Starts a call: writes the name and gives the planned error.
    ///
    /// # Errors
    /// The error of [`InMemoryMarketDb::fail_next`].
    pub fn begin(&mut self, name: &'static str) -> DbResult<()> {
        self.calls.push(name);
        self.fail_next.take().map_or(Ok(()), Err)
    }

    fn set_status(&mut self, name: &'static str, delivery_id: i64, status: JobStatus) -> DbResult<()> {
        self.begin(name)?;
        self.delivery_status.insert(delivery_id, status);
        Ok(())
    }
}

impl MarketDb for InMemoryMarketDb {
    fn load_sale_list(&mut self) -> DbResult<Vec<SaleRow>> {
        self.begin("LoadSaleList")?;
        Ok(self.sales.clone())
    }

    fn load_bid_list(&mut self) -> DbResult<Vec<(i64, BidInfo)>> {
        self.begin("LoadBidList")?;
        Ok(self.bids.clone())
    }

    fn load_purchase_list(&mut self) -> DbResult<Vec<(i64, PurchaseInfo)>> {
        self.begin("LoadPurchaseList")?;
        Ok(self.purchases.clone())
    }

    fn load_delivery_list(&mut self) -> DbResult<Vec<DeliveryRow>> {
        self.begin("LoadDeliveryList")?;
        Ok(self.deliveries.clone())
    }

    fn expire_sale(&mut self, sale_id: i64) -> DbResult<(i64, MarketStatement)> {
        self.begin("ExpireSale")?;
        self.sales.retain(|row| row.sale_info.sale_id != sale_id);
        self.next_delivery_id += 1;
        Ok((self.next_delivery_id, self.statement.clone()))
    }

    fn expire_auction(
        &mut self,
        sale_id: i64,
        _rule_reset_time: i32,
        _array_size: i32,
    ) -> DbResult<Vec<DeliveryRelation>> {
        self.begin("ExpireAuction")?;
        self.sales.retain(|row| row.sale_info.sale_id != sale_id);
        Ok(self.auction_relations.remove(&sale_id).unwrap_or_default())
    }

    fn update_status_to_reporting(&mut self, delivery_id: i64) -> DbResult<()> {
        self.set_status(
            "UpdateStatusToReporting",
            delivery_id,
            JobStatus::JOBSTATUS_REPORTING,
        )
    }

    fn update_status_to_report_success(&mut self, delivery_id: i64) -> DbResult<()> {
        self.set_status(
            "UpdateStatusToReportSuccess",
            delivery_id,
            JobStatus::JOBSTATUS_REPORT_SUCCESS,
        )
    }

    fn update_status_to_pawn_removal_success(&mut self, delivery_id: i64) -> DbResult<()> {
        let status = JobStatus::JOBSTATUS_PAWN_REMOVAL_SUCCESS;
        self.set_status("UpdateStatusToPawnRemovalSuccess", delivery_id, status)
    }

    fn update_status_to_pawn_removal_failure(&mut self, delivery_id: i64) -> DbResult<()> {
        let status = JobStatus::JOBSTATUS_PAWN_REMOVAL_FAILURE;
        self.set_status("UpdateStatusToPawnRemovalFailure", delivery_id, status)
    }

    fn update_status_to_post_registration_success(
        &mut self,
        delivery_id: i64,
        _receipt_id: i64,
    ) -> DbResult<()> {
        let status = JobStatus::JOBSTATUS_POST_REGISTRATION_SUCCESS;
        self.set_status("UpdateStatusToPostRegistrationSuccess", delivery_id, status)
    }

    fn update_status_to_post_registration_failure(&mut self, delivery_id: i64) -> DbResult<()> {
        let status = JobStatus::JOBSTATUS_POST_REGISTRATION_FAILURE;
        self.set_status("UpdateStatusToPostRegistrationFailure", delivery_id, status)
    }

    fn update_status_to_retry_ready(&mut self, delivery_id: i64) -> DbResult<()> {
        self.set_status(
            "UpdateStatusToRetryReady",
            delivery_id,
            JobStatus::JOBSTATUS_RETRY_READY,
        )
    }

    fn load_retry_ready_single_delivery(&mut self, delivery_id: i64) -> DbResult<Option<DeliveryRow>> {
        self.begin("LoadRetryReadySingleDelivery")?;
        let index = self
            .retry_ready
            .iter()
            .position(|row| row.delivery_info.delivery_id == delivery_id);
        Ok(index.map(|index| self.retry_ready.remove(index)))
    }

    fn reset_delivery_failure_by_manager(
        &mut self,
        delivery_id: i64,
        sale_id: i64,
        recipient_pc_id: i64,
    ) -> DbResult<()> {
        self.begin("ResetDeliveryFailureByManager")?;
        let index = self.failed_deliveries.iter().position(|row| {
            let info = &row.delivery_info;
            info.delivery_id == delivery_id
                && info.sale_id == sale_id
                && info.recipient.participant_pc_id == recipient_pc_id
        });
        // The return value 1 is a store choice: the row is not there.
        let index = index.ok_or(DbError::Return(1))?;
        let mut row = self.failed_deliveries.remove(index);
        row.delivery_info.job_status = JobStatus::JOBSTATUS_RETRY_READY;
        self.retry_ready.push(row);
        Ok(())
    }

    fn reset_all_delivery_failure_by_manager(&mut self) -> DbResult<()> {
        self.begin("ResetAllDeliveryFailureByManager")?;
        for mut row in core::mem::take(&mut self.failed_deliveries) {
            row.delivery_info.job_status = JobStatus::JOBSTATUS_RETRY_READY;
            self.retry_ready.push(row);
        }
        Ok(())
    }

    fn load_retry_ready_delivery_list(&mut self) -> DbResult<Vec<DeliveryRow>> {
        self.begin("LoadRetryReadyDeliveryList")?;
        Ok(core::mem::take(&mut self.retry_ready))
    }

    fn update_status_to_report_failure(
        &mut self,
        delivery_id: i64,
        _sale_id: i64,
        _recipient_pc_id: i64,
    ) -> DbResult<()> {
        self.set_status(
            "UpdateStatusToReportFailure",
            delivery_id,
            JobStatus::JOBSTATUS_REPORT_FAILURE,
        )
    }
}
