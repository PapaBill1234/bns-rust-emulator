//! PDB: `ManagementJobContext` and its classes (ManagementJobContext.obj).
//! The jobs of the manager port. The handlers are in
//! [`crate::manager_packet_handler`].

use contract::SessionId;

use crate::delivery_context::JobStatus;
use crate::error::DbResult;
use crate::market_db::{DbCall, DbOut, delivery_context_of_row};
use crate::market_dealer_daemon::{Handled, Job, MarketDealerDaemon, MdCx};
use proto::market_manager::MarketManagerFailReason as Reason;
use proto::market_manager::*;

/// PDB: `RetrySingleDeliveryFailureManagementJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetrySingleDeliveryFailureManagementJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_deliveryId`.
    pub delivery_id: i64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_recipientPcId`.
    pub recipient_pc_id: i64,
}

/// PDB: `UpdateStatusToReportFailureManagementJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateStatusToReportFailureManagementJob {
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_deliveryId`.
    pub delivery_id: i64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_recipientPcId`.
    pub recipient_pc_id: i64,
}

impl MarketDealerDaemon {
    /// PDB: `RetrySingleDeliveryFailureManagementJob::verifyParameter` and
    /// `handleJob`, the part before the DB calls.
    pub(crate) fn retry_single_delivery_failure(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: RetrySingleDeliveryFailureManagementJob,
    ) {
        let reason = if job.delivery_id <= 0 || job.sale_id <= 0 || job.recipient_pc_id <= 0 {
            Some(Reason::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER)
        } else if self
            .delivery_context_manager
            .get_context(job.delivery_id)
            .is_some()
        {
            Some(Reason::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT)
        } else {
            None
        };
        match reason {
            Some(reason) => self.reply_retry_single(cx, session, &job, Err(reason)),
            None => cx.job(Job::Db(DbCall::RetrySingleDeliveryFailure { session, job })),
        }
    }

    /// The second half of `handleJob`: `MarketDB::LoadRetryReadySingleDelivery`
    /// (0x25dd0), the row part.
    pub(crate) fn retry_single_delivery_failure_done(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &RetrySingleDeliveryFailureManagementJob,
        result: DbResult<DbOut>,
    ) {
        let outcome = match result {
            // PDB: no row, or a row that is not valid, gives `false`.
            Ok(DbOut::Delivery(Some(row))) => match delivery_context_of_row(*row) {
                Some(context) => {
                    if !self.delivery_context_manager.add_context(context) {
                        tracing::error!(
                            delivery_id = job.delivery_id,
                            "[md], failed to add delivery context"
                        );
                    }
                    Ok(())
                }
                None => Err(Reason::MARKETMANAGER_DB_ERROR),
            },
            Ok(_) => Err(Reason::MARKETMANAGER_DB_ERROR),
            Err(error) => {
                error.log("RetrySingleDeliveryFailureManagementJob::handleJob");
                Err(Reason::MARKETMANAGER_DB_ERROR)
            }
        };
        self.reply_retry_single(cx, session, job, outcome);
    }

    /// PDB: `RetrySingleDeliveryFailureManagementJob::ReplySuccess` / `ReplyFailure`.
    fn reply_retry_single(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &RetrySingleDeliveryFailureManagementJob,
        outcome: Result<(), Reason>,
    ) {
        match outcome {
            Ok(()) => self.send(
                cx,
                session,
                &MarketManagerRetrySingleDeliveryFailureOk {
                    tid: job.tid.cast_signed(),
                    delivery_id: job.delivery_id,
                    sale_id: job.sale_id,
                    recipient_pc_id: job.recipient_pc_id,
                },
            ),
            Err(reason) => self.send(
                cx,
                session,
                &MarketManagerRetrySingleDeliveryFailureFail {
                    tid: job.tid.cast_signed(),
                    delivery_id: job.delivery_id,
                    sale_id: job.sale_id,
                    recipient_pc_id: job.recipient_pc_id,
                    fail_reason: reason,
                },
            ),
        }
    }

    /// PDB: `RetryAllDeliveryFailureManagementJob::handleJob`, the part
    /// after the DB calls.
    pub(crate) fn retry_all_delivery_failure_done(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        tid: u64,
        result: DbResult<DbOut>,
    ) {
        match result {
            Ok(DbOut::Deliveries(rows)) => {
                self.apply_delivery_rows(rows);
                self.send(
                    cx,
                    session,
                    &MarketManagerRetryAllDeliveryFailureOk {
                        tid: tid.cast_signed(),
                    },
                );
            }
            other => {
                if let Err(error) = other {
                    error.log("RetryAllDeliveryFailureManagementJob::handleJob");
                }
                let fail_reason = Reason::MARKETMANAGER_DB_ERROR;
                self.send(
                    cx,
                    session,
                    &MarketManagerRetryAllDeliveryFailureFail {
                        tid: tid.cast_signed(),
                        fail_reason,
                    },
                );
            }
        }
    }

    /// PDB: `UpdateStatusToReportFailureManagementJob::verifyParameter` and
    /// `handleJob`, the part before the DB call.
    pub(crate) fn update_status_to_report_failure(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: UpdateStatusToReportFailureManagementJob,
    ) -> Handled {
        if job.delivery_id <= 0 || job.sale_id <= 0 || job.recipient_pc_id <= 0 {
            let reason = Reason::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER;
            self.reply_report_failure(cx, session, &job, Err(reason));
            return Handled::Done;
        }
        let mut has_context = false;
        if let Some(context) = self.delivery_context_manager.get_context_mut(job.delivery_id) {
            if context.busy {
                return Handled::Busy;
            }
            let info = &context.delivery_info;
            let reason = if info.job_status != JobStatus::JOBSTATUS_REPORTING {
                Some(Reason::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS)
            } else if info.sale_id != job.sale_id {
                Some(Reason::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME)
            } else if info.recipient.participant_pc_id != job.recipient_pc_id {
                Some(Reason::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME)
            } else {
                None
            };
            if let Some(reason) = reason {
                self.reply_report_failure(cx, session, &job, Err(reason));
                return Handled::Done;
            }
            context.busy = true;
            has_context = true;
        }
        cx.job(Job::Db(DbCall::UpdateStatusToReportFailure {
            session,
            job,
            has_context,
        }));
        Handled::Done
    }

    /// The second half of `handleJob`: the DB call is done.
    pub(crate) fn update_status_to_report_failure_done(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &UpdateStatusToReportFailureManagementJob,
        has_context: bool,
        result: DbResult<DbOut>,
    ) {
        let outcome = match result {
            Ok(_) => {
                // PDB: status REPORT_FAILURE, then `RemoveContext`.
                if has_context
                    && self
                        .delivery_context_manager
                        .remove_context(job.delivery_id)
                        .is_none()
                {
                    tracing::error!(
                        delivery_id = job.delivery_id,
                        "[md], failed to remove delivery context"
                    );
                }
                Ok(())
            }
            Err(error) => {
                error.log("UpdateStatusToReportFailureManagementJob::handleJob");
                if let Some(context) = self.delivery_context_manager.get_context_mut(job.delivery_id) {
                    context.busy = false;
                }
                Err(Reason::MARKETMANAGER_DB_ERROR)
            }
        };
        self.reply_report_failure(cx, session, job, outcome);
    }

    /// PDB: `UpdateStatusToReportFailureManagementJob::ReplySuccess` / `ReplyFailure`.
    fn reply_report_failure(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &UpdateStatusToReportFailureManagementJob,
        outcome: Result<(), Reason>,
    ) {
        match outcome {
            Ok(()) => self.send(
                cx,
                session,
                &MarketManagerUpdateStatusToReportFailureOk {
                    tid: job.tid.cast_signed(),
                    delivery_id: job.delivery_id,
                    sale_id: job.sale_id,
                    recipient_pc_id: job.recipient_pc_id,
                },
            ),
            Err(reason) => self.send(
                cx,
                session,
                &MarketManagerUpdateStatusToReportFailureFail {
                    tid: job.tid.cast_signed(),
                    delivery_id: job.delivery_id,
                    sale_id: job.sale_id,
                    recipient_pc_id: job.recipient_pc_id,
                    fail_reason: reason,
                },
            ),
        }
    }
}
