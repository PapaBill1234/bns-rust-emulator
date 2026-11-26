//! PDB: `JobContext` and the `UpdateStatusTo*Job` classes (JobContext.obj,
//! 0x15a00 to 0x17300). The delivery status jobs of the agent port.
//!
//! The C++ pattern of an agent job is `Initialize` (decode), then
//! `verifyParameter && handleJob`, then `ReplySuccess` or `ReplyFailure`.
//! A decode error gives a log line only: no reply, no close.
//! ❓ The agent handlers that call the jobs are not in the lift (card 14).
//! The pattern follows the manager handlers (`ManagerPacketHandler.cpp`).

use contract::{Command, Decode, Reader, SessionId};

use crate::delivery_context::JobStatus;
use crate::error::{DbResult, HandlerError};
use crate::market_db::{DbCall, MarketDb};
use crate::market_dealer_daemon::{Handled, Job, MarketDealerDaemon, MdCx};
use crate::market_dealer_define::MarketDealerFailReason as Reason;
use proto::market_dealer::*;

/// LIFT: no PDB name. Which `UpdateStatusTo*Job` class a job is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryStatusKind {
    /// PDB: `UpdateStatusToReportSuccessJob`.
    ReportSuccess,
    /// PDB: `UpdateStatusToPawnRemovalFailureJob`.
    PawnRemovalFailure,
    /// PDB: `UpdateStatusToPawnRemovalSuccessJob`.
    PawnRemovalSuccess,
    /// PDB: `UpdateStatusToPostRegistrationFailureJob`.
    PostRegistrationFailure,
    /// PDB: `UpdateStatusToPostRegistrationSuccessJob`.
    PostRegistrationSuccess,
    /// PDB: `UpdateStatusToRetryReadyJob`.
    RetryReady,
}

/// The data of one `UpdateStatusTo*Job`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeliveryStatusJob {
    /// The job class.
    pub kind: DeliveryStatusKind,
    /// PDB: `_tid`.
    pub tid: u64,
    /// PDB: `_deliveryId`.
    pub delivery_id: i64,
    /// PDB: `UpdateStatusToPostRegistrationSuccessJob::_receiptId`. 0 for
    /// the other classes.
    pub receipt_id: i64,
}

impl DeliveryStatusJob {
    /// PDB: `Initialize` of the six classes (for example 0x16fa0).
    fn initialize(cmd: u16, body: &[u8]) -> Option<Result<Self, contract::DecodeError>> {
        use DeliveryStatusKind as K;
        fn simple<'a, P: Decode<'a>>(
            body: &'a [u8],
            f: impl Fn(P) -> (u64, i64),
        ) -> Result<(u64, i64, i64), contract::DecodeError> {
            let (tid, delivery_id) = f(P::decode(&mut Reader::new(body))?);
            Ok((tid, delivery_id, 0))
        }
        let (kind, fields) = match cmd {
            MarketDealerUpdateStatusToReportSuccessReq::CMD => (
                K::ReportSuccess,
                simple(body, |p: MarketDealerUpdateStatusToReportSuccessReq| {
                    (p.tid, p.delivery_id)
                }),
            ),
            MarketDealerUpdateStatusToPawnRemovalFailureReq::CMD => (
                K::PawnRemovalFailure,
                simple(body, |p: MarketDealerUpdateStatusToPawnRemovalFailureReq| {
                    (p.tid, p.delivery_id)
                }),
            ),
            MarketDealerUpdateStatusToPawnRemovalSuccessReq::CMD => (
                K::PawnRemovalSuccess,
                simple(body, |p: MarketDealerUpdateStatusToPawnRemovalSuccessReq| {
                    (p.tid, p.delivery_id)
                }),
            ),
            MarketDealerUpdateStatusToPostRegistrationFailureReq::CMD => (
                K::PostRegistrationFailure,
                simple(body, |p: MarketDealerUpdateStatusToPostRegistrationFailureReq| {
                    (p.tid, p.delivery_id)
                }),
            ),
            MarketDealerUpdateStatusToPostRegistrationSuccessReq::CMD => (
                K::PostRegistrationSuccess,
                MarketDealerUpdateStatusToPostRegistrationSuccessReq::decode(&mut Reader::new(body))
                    .map(|p| (p.tid, p.delivery_id, p.receipt_id)),
            ),
            MarketDealerUpdateStatusToRetryReadyReq::CMD => (
                K::RetryReady,
                simple(body, |p: MarketDealerUpdateStatusToRetryReadyReq| {
                    (p.tid, p.delivery_id)
                }),
            ),
            _ => return None,
        };
        Some(fields.map(|(tid, delivery_id, receipt_id)| Self {
            kind,
            tid,
            delivery_id,
            receipt_id,
        }))
    }

    /// PDB: `verifyParameter` of the six classes (for example 0x16c00).
    fn verify_parameter(&self) -> Result<(), Reason> {
        use DeliveryStatusKind as K;
        let (ok, reason) = match self.kind {
            K::ReportSuccess => (
                self.delivery_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_PARAMETER,
            ),
            K::PawnRemovalFailure => (
                self.delivery_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTOPAWNREMOVALFAILUREFAIL_INVALID_PARAMETER,
            ),
            K::PawnRemovalSuccess => (
                self.delivery_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTOPAWNREMOVALSUCCESSFAIL_INVALID_PARAMETER,
            ),
            K::PostRegistrationFailure => (
                self.delivery_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONFAILUREFAIL_INVALID_PARAMETER,
            ),
            K::PostRegistrationSuccess => (
                self.delivery_id > 0 && self.receipt_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONSUCCESSFAIL_INVALID_PARAMETER,
            ),
            K::RetryReady => (
                self.delivery_id > 0,
                Reason::MARKETDEALER_UPDATESTATUSTORETRYREADYFAIL_INVALID_PARAMETER,
            ),
        };
        if ok { Ok(()) } else { Err(reason) }
    }

    /// The `MarketDB::UpdateStatusTo*` call of the job.
    pub(crate) fn run<T: MarketDb>(&self, store: &mut T) -> DbResult<()> {
        use DeliveryStatusKind as K;
        match self.kind {
            K::ReportSuccess => store.update_status_to_report_success(self.delivery_id),
            K::PawnRemovalFailure => store.update_status_to_pawn_removal_failure(self.delivery_id),
            K::PawnRemovalSuccess => store.update_status_to_pawn_removal_success(self.delivery_id),
            K::PostRegistrationFailure => store.update_status_to_post_registration_failure(self.delivery_id),
            K::PostRegistrationSuccess => {
                store.update_status_to_post_registration_success(self.delivery_id, self.receipt_id)
            }
            K::RetryReady => store.update_status_to_retry_ready(self.delivery_id),
        }
    }
}

impl MarketDealerDaemon {
    /// The entry of the agent dispatch for the six delivery status
    /// commands. `None`: the command is not one of them.
    pub(crate) fn handle_delivery_status(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        cmd: u16,
        body: &[u8],
    ) -> Option<Result<Handled, HandlerError>> {
        let job = match DeliveryStatusJob::initialize(cmd, body)? {
            Ok(job) => job,
            Err(error) => {
                // PDB: `Initialize` gives `false`: a log line, no reply.
                tracing::error!(cmd, %error, "[md], UpdateStatusTo*Job::Initialize; failed to decompose packet");
                return Some(Ok(Handled::Done));
            }
        };
        if let Err(reason) = job.verify_parameter() {
            self.reply_delivery_status(cx, session, &job, Err(reason));
            return Some(Ok(Handled::Done));
        }
        if job.kind == DeliveryStatusKind::ReportSuccess {
            // PDB: `UpdateStatusToReportSuccessJob::handleJob` (0x15d60).
            let Some(context) = self.delivery_context_manager.get_context_mut(job.delivery_id) else {
                let reason = Reason::MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_NO_SUCH_DELIVERY;
                self.reply_delivery_status(cx, session, &job, Err(reason));
                return Some(Ok(Handled::Done));
            };
            if context.busy {
                return Some(Ok(Handled::Busy));
            }
            if context.delivery_info.job_status != JobStatus::JOBSTATUS_REPORTING {
                let reason = Reason::MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_JOB_STATUS;
                self.reply_delivery_status(cx, session, &job, Err(reason));
                return Some(Ok(Handled::Done));
            }
            context.busy = true;
        }
        cx.job(Job::Db(DbCall::DeliveryStatus { session, job }));
        Some(Ok(Handled::Done))
    }

    /// The second half of `handleJob`: the DB call is done.
    pub(crate) fn delivery_status_done(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &DeliveryStatusJob,
        result: DbResult<()>,
    ) {
        if job.kind == DeliveryStatusKind::ReportSuccess {
            match result {
                Ok(()) => {
                    // PDB: status REPORT_SUCCESS, then `RemoveContext`.
                    if self
                        .delivery_context_manager
                        .remove_context(job.delivery_id)
                        .is_none()
                    {
                        tracing::error!(
                            delivery_id = job.delivery_id,
                            "[md], failed to remove delivery context"
                        );
                    }
                }
                Err(_) => {
                    if let Some(context) = self.delivery_context_manager.get_context_mut(job.delivery_id) {
                        context.busy = false;
                    }
                }
            }
        }
        let outcome = result.map_err(|error| {
            error.log("UpdateStatusTo*Job::handleJob");
            Reason::MARKETDEALER_DB_ERROR
        });
        self.reply_delivery_status(cx, session, job, outcome);
    }

    /// PDB: `ReplySuccess` (for example 0x16ba0) and `ReplyFailure` of the
    /// six classes.
    fn reply_delivery_status(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        job: &DeliveryStatusJob,
        outcome: Result<(), Reason>,
    ) {
        use DeliveryStatusKind as K;
        let tid = job.tid;
        macro_rules! reply {
            ($ok:ident, $fail:ident) => {
                match outcome {
                    Ok(()) => self.send(cx, session, &$ok { tid }),
                    Err(reason) => self.send(
                        cx,
                        session,
                        &$fail {
                            tid,
                            fail_reason: reason,
                        },
                    ),
                }
            };
        }
        match job.kind {
            K::ReportSuccess => {
                reply!(
                    MarketDealerUpdateStatusToReportSuccessOk,
                    MarketDealerUpdateStatusToReportSuccessFail
                );
            }
            K::PawnRemovalFailure => reply!(
                MarketDealerUpdateStatusToPawnRemovalFailureOk,
                MarketDealerUpdateStatusToPawnRemovalFailureFail
            ),
            K::PawnRemovalSuccess => reply!(
                MarketDealerUpdateStatusToPawnRemovalSuccessOk,
                MarketDealerUpdateStatusToPawnRemovalSuccessFail
            ),
            K::PostRegistrationFailure => reply!(
                MarketDealerUpdateStatusToPostRegistrationFailureOk,
                MarketDealerUpdateStatusToPostRegistrationFailureFail
            ),
            K::PostRegistrationSuccess => reply!(
                MarketDealerUpdateStatusToPostRegistrationSuccessOk,
                MarketDealerUpdateStatusToPostRegistrationSuccessFail
            ),
            K::RetryReady => {
                reply!(
                    MarketDealerUpdateStatusToRetryReadyOk,
                    MarketDealerUpdateStatusToRetryReadyFail
                );
            }
        }
    }
}
