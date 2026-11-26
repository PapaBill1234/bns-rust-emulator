//! The handler of the NP reward responses. C++ file: `NPMessageHandler.cpp`.

use shared::np_channel2::EMessageType;

use crate::Cx;
use crate::event_noti_job::TASK_EVENT_NOTI_RES;
use crate::np_service_channel::{NpJobTransaction, NpResponse};
use crate::smart_coupon_daemon::SmartCouponDaemon;

impl SmartCouponDaemon {
    /// Gives a reward response to the job that waits for it.
    ///
    /// PDB: `NPHandlerEventNoti` (SmartCouponDaemon 0xFBC0).
    // PARITY: the C++ checks `tran->GetKind() != 1`. The Rust context has one type, so the check is not here.
    pub(crate) fn np_handler_event_noti(
        &mut self,
        cx: &mut Cx<'_>,
        msg: &NpResponse,
        tran: Option<&NpJobTransaction>,
    ) -> bool {
        if msg.message_type != EMessageType::Response {
            return false;
        }
        if let Some(job) = tran {
            if !self.job_manager_execute_w(cx, job.jobid, TASK_EVENT_NOTI_RES, Some(msg)) {
                tracing::error!(
                    np_tid = msg.txn_id,
                    jobid = job.jobid,
                    "[np], handle event-noti fail; execute job fail"
                );
                return false;
            }
            tracing::debug!(np_tid = msg.txn_id, jobid = job.jobid, "[np], handle event-noti");
            return true;
        }
        tracing::debug!(
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            r#type = msg.message_type as u8,
            status_code = msg.status_code,
            reason = msg.reason.as_deref().unwrap_or("null"),
            error_code = msg.error_code,
            "[np], handle event-noti ok, without transaction"
        );
        true
    }
}
