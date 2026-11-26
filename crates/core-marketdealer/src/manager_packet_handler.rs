//! PDB: `ManagerSessionHandler` and the `HandleMarketManager*` functions
//! (ManagerPacketHandler.obj), and the handler list
//! (`MarketManagerServerSideHandlerList.cpp`).

use contract::{Command, Decode, Reader, SessionId};

use crate::error::HandlerError;
use crate::management_job_context::{
    RetrySingleDeliveryFailureManagementJob, UpdateStatusToReportFailureManagementJob,
};
use crate::manager_channel::ManagerChannel;
use crate::market_db::DbCall;
use crate::market_dealer_daemon::{Channel, Handled, Job, MarketDealerDaemon, MdCx};
use proto::market_manager::MarketManagerFailReason as Reason;
use proto::market_manager::*;

/// LIFT: no PDB name. The marketmanager packet version in the hello
/// (`HandleMarketManagerHelloReq` 0x1a940).
pub const MARKETMANAGER_PACKET_VERSION: i16 = 4;
/// LIFT: no PDB name. The economy common packet version in the hello.
pub const ECONOMY_COMMON_PACKET_VERSION: i16 = 10;

impl MarketDealerDaemon {
    /// PDB: `ManagerSessionHandler::PacketHandler` (0x1a6c0).
    pub(crate) fn manager_packet_handler(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        has_channel: bool,
        cmd: u16,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        if !has_channel && cmd != MarketManagerHelloReq::CMD {
            return Err(HandlerError::Rejected("manager: command before hello"));
        }
        // PDB: `MarketManagerServerSideHandlerList`: the slots 1, 4, 7, 10
        // and 13 have a handler.
        match cmd {
            MarketManagerHelloReq::CMD => self.handle_market_manager_hello_req(cx, session, body),
            MarketManagerSuspendSaleReq::CMD => {
                self.handle_market_manager_suspend_sale_req(cx, session, body);
                Ok(Handled::Done)
            }
            MarketManagerRetrySingleDeliveryFailureReq::CMD => {
                self.handle_market_manager_retry_single_delivery_failure_req(cx, session, body);
                Ok(Handled::Done)
            }
            MarketManagerRetryAllDeliveryFailureReq::CMD => {
                self.handle_market_manager_retry_all_delivery_failure_req(cx, session, body);
                Ok(Handled::Done)
            }
            MarketManagerUpdateStatusToReportFailureReq::CMD => {
                Ok(self.handle_market_manager_update_status_to_report_failure_req(cx, session, body))
            }
            _ => Err(HandlerError::UnknownCommand(cmd)),
        }
    }

    /// PDB: `HandleMarketManagerHelloReq` (0x1a940).
    ///
    /// BUG(fixed): 0x1a940: the C++ does not check the `ManagerChannel`
    /// alloc. Fix: the channel is a value. Client sees: same.
    fn handle_market_manager_hello_req(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        let Ok(req) = MarketManagerHelloReq::decode(&mut Reader::new(body)) else {
            let fail_reason = Reason::MARKETMANAGER_SYSTEM_ERROR;
            self.send(cx, session, &MarketManagerHelloFail { fail_reason });
            return Err(HandlerError::Rejected("manager hello: decompose"));
        };
        if req.marketmanager_packet_version != MARKETMANAGER_PACKET_VERSION
            || req.economy_common_packet_version != ECONOMY_COMMON_PACKET_VERSION
        {
            let fail_reason = Reason::MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION;
            self.send(cx, session, &MarketManagerHelloFail { fail_reason });
            return Err(HandlerError::Rejected("manager hello: packet version"));
        }
        let channel = Channel::Manager(ManagerChannel {
            manager_wid: req.manager_wid.cast_unsigned(),
        });
        self.set_channel(session, channel)?;
        self.send(cx, session, &MarketManagerHelloOk {});
        Ok(Handled::Done)
    }

    /// PDB: `HandleMarketManagerSuspendSaleReq` (0x1ac40).
    ///
    /// ❓ The C++ handler calls `Initialize` and then only
    /// `ReplyFailure(MARKETMANAGER_UNKNOWN_ERROR)`. It does not call
    /// `SuspendSaleManagementJob::verifyParameter` (0x18c00) or `handleJob`
    /// (0x18c80). The port keeps this.
    fn handle_market_manager_suspend_sale_req(&mut self, cx: &mut MdCx<'_>, session: SessionId, body: &[u8]) {
        match MarketManagerSuspendSaleReq::decode(&mut Reader::new(body)) {
            Ok(req) => self.send(
                cx,
                session,
                &MarketManagerSuspendSaleFail {
                    tid: req.tid,
                    sale_id: req.sale_id,
                    fail_reason: Reason::MARKETMANAGER_UNKNOWN_ERROR,
                },
            ),
            Err(error) => tracing::error!(%error, "[md], SuspendSaleManagementJob::Initialize; decompose"),
        }
    }

    /// PDB: `HandleMarketManagerRetrySingleDeliveryFailureReq` (0x1ad20).
    fn handle_market_manager_retry_single_delivery_failure_req(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        body: &[u8],
    ) {
        match MarketManagerRetrySingleDeliveryFailureReq::decode(&mut Reader::new(body)) {
            Ok(req) => self.retry_single_delivery_failure(
                cx,
                session,
                RetrySingleDeliveryFailureManagementJob {
                    tid: req.tid.cast_unsigned(),
                    delivery_id: req.delivery_id,
                    sale_id: req.sale_id,
                    recipient_pc_id: req.recipient_pc_id,
                },
            ),
            Err(error) => {
                tracing::error!(%error, "[md], RetrySingleDeliveryFailureManagementJob::Initialize; decompose");
            }
        }
    }

    /// PDB: `HandleMarketManagerRetryAllDeliveryFailureReq` (0x1ae50).
    /// `verifyParameter` is always true.
    fn handle_market_manager_retry_all_delivery_failure_req(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        body: &[u8],
    ) {
        match MarketManagerRetryAllDeliveryFailureReq::decode(&mut Reader::new(body)) {
            Ok(req) => cx.job(Job::Db(DbCall::RetryAllDeliveryFailure {
                session,
                tid: req.tid.cast_unsigned(),
            })),
            Err(error) => {
                tracing::error!(%error, "[md], RetryAllDeliveryFailureManagementJob::Initialize; decompose");
            }
        }
    }

    /// PDB: `HandleMarketManagerUpdateStatusToReportFailureReq` (0x1b040).
    fn handle_market_manager_update_status_to_report_failure_req(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Handled {
        match MarketManagerUpdateStatusToReportFailureReq::decode(&mut Reader::new(body)) {
            Ok(req) => self.update_status_to_report_failure(
                cx,
                session,
                UpdateStatusToReportFailureManagementJob {
                    tid: req.tid.cast_unsigned(),
                    delivery_id: req.delivery_id,
                    sale_id: req.sale_id,
                    recipient_pc_id: req.recipient_pc_id,
                },
            ),
            Err(error) => {
                tracing::error!(%error, "[md], UpdateStatusToReportFailureManagementJob::Initialize; decompose");
                Handled::Done
            }
        }
    }
}
