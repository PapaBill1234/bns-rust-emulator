//! PDB: `Postman` (Postman.obj).

use crate::delivery_context::JobStatus;
use crate::error::DbResult;
use crate::market_db::{DbCall, DbOut};
use crate::market_dealer_daemon::{Job, MarketDealerDaemon, MdCx};

/// PDB: the literal 3076 of `Postman::DeliverPost` (0x2aa60). The command id
/// of the delivery report to the market agent. ❓ The name of the command
/// (`MarketAgentPacketCommand` is not in the lift). The packet is a fragment
/// packet; see [`crate::delivery_context::DeliveryContext::compose_report_packet`].
pub(crate) const MARKET_AGENT_REPORT_CMD: u16 = 3076;

impl MarketDealerDaemon {
    /// PDB: `Postman::DeliverPost` (0x2aa60). Sends the report of one
    /// delivery to the market agent. `false`: the daemon stops, there is no
    /// market agent, or the delivery is busy.
    pub(crate) fn deliver_post(&mut self, cx: &mut MdCx<'_>, delivery_id: i64) -> bool {
        if self.stopping {
            return false;
        }
        let Some(agent) = self.agent_channel_manager.market_agent_channel() else {
            return false;
        };
        let now = Self::time64(cx);
        let Some(context) = self.delivery_context_manager.get_context_mut(delivery_id) else {
            return false;
        };
        if context.busy {
            return false;
        }
        self.fragment.reset(MARKET_AGENT_REPORT_CMD);
        if let Err(error) = context.compose_report_packet(&mut self.fragment, &mut self.scratch) {
            tracing::error!(delivery_id, %error, "[md], DeliverPost; failed to compose report packet");
            return false;
        }
        context.report_time = now;
        let status = context.delivery_info.job_status;
        if status == JobStatus::JOBSTATUS_DELIVERY_READY || status == JobStatus::JOBSTATUS_RETRY_READY {
            context.delivery_info.job_status = JobStatus::JOBSTATUS_REPORTING;
            // The busy mark keeps the order of the DB calls of this
            // delivery: a status job of the agent waits for this call.
            context.busy = true;
            cx.job(Job::Db(DbCall::UpdateStatusToReporting { delivery_id }));
        }
        let mut packet = std::mem::take(&mut self.fragment);
        match packet.frames() {
            // A frame is `[cmd][marker][payload]`. `send_body` writes the command.
            Ok(frames) => {
                for frame in frames {
                    self.send_body(cx, agent, MARKET_AGENT_REPORT_CMD, frame.get(2..).unwrap_or(&[]));
                }
            }
            Err(error) => {
                tracing::error!(delivery_id, %error, "[md], DeliverPost; failed to finalize report packet");
            }
        }
        self.fragment = packet;
        true
    }

    /// PDB: the end of `Postman::DeliverPost` (0x2aa60): the result of
    /// `MarketDB::UpdateStatusToReporting` gives a log line only.
    pub(crate) fn update_status_to_reporting_done(&mut self, delivery_id: i64, result: DbResult<DbOut>) {
        if let Some(context) = self.delivery_context_manager.get_context_mut(delivery_id) {
            context.busy = false;
        }
        if let Err(error) = result {
            error.log("Postman::DeliverPost");
        }
    }
}
