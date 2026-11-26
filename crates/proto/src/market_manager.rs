//! Packets between a manager tool and MarketDealerDaemon.
//!
//! Source: bns-lift `src/Server/Packet/MarketManagerPacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagerPacketHandler.cpp`, `HandleMarketManagerHelloReq` (read).
    pub struct MarketManagerHelloReq: "MarketManager_HelloReqCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_HELLO_REQ_CMD, "hhhh" {
        /// C++: `marketmanagerPacketVersion`.
        pub marketmanager_packet_version: i16,
        /// C++: `economyCommonPacketVersion`.
        pub economy_common_packet_version: i16,
        /// C++: `managerWid`.
        pub manager_wid: i16,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagerPacketHandler.cpp`, `HandleMarketManagerHelloReq` (send).
    pub struct MarketManagerHelloOk: "MarketManager_HelloOkCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagerPacketHandler.cpp`, `HandleMarketManagerHelloReq` (send).
    pub struct MarketManagerHelloFail: "MarketManager_HelloFailCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_HELLO_FAIL_CMD, "hh" {
        /// C++: `failReason`.
        pub fail_reason: MarketManagerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `SuspendSaleManagementJob::Initialize` (read).
    pub struct MarketManagerSuspendSaleReq: "MarketManager_SuspendSaleReqCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_SUSPEND_SALE_REQ_CMD, "hqqq" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_sellerPcId`.
        pub seller_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `SuspendSaleManagementJob::ReplyFailure` (send).
    pub struct MarketManagerSuspendSaleFail: "MarketManager_SuspendSaleFailCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_SUSPEND_SALE_FAIL_CMD, "hqqE" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `failReason`.
        pub fail_reason: MarketManagerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetrySingleDeliveryFailureManagementJob::Initialize` (read).
    pub struct MarketManagerRetrySingleDeliveryFailureReq: "MarketManager_RetrySingleDeliveryFailureReqCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_REQ_CMD, "hqqqq" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetrySingleDeliveryFailureManagementJob::ReplySuccess` (send).
    pub struct MarketManagerRetrySingleDeliveryFailureOk: "MarketManager_RetrySingleDeliveryFailureOkCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_OK_CMD, "hqqqq" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetrySingleDeliveryFailureManagementJob::ReplyFailure` (send).
    pub struct MarketManagerRetrySingleDeliveryFailureFail: "MarketManager_RetrySingleDeliveryFailureFailCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_FAIL_CMD, "hqqqqE" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
        /// C++: `failReason`.
        pub fail_reason: MarketManagerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetryAllDeliveryFailureManagementJob::Initialize` (read).
    pub struct MarketManagerRetryAllDeliveryFailureReq: "MarketManager_RetryAllDeliveryFailureReqCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_REQ_CMD, "hq" {
        /// C++: `_tid`.
        pub tid: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetryAllDeliveryFailureManagementJob::ReplySuccess` (send).
    pub struct MarketManagerRetryAllDeliveryFailureOk: "MarketManager_RetryAllDeliveryFailureOkCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_OK_CMD, "hq" {
        /// C++: `_tid`.
        pub tid: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `RetryAllDeliveryFailureManagementJob::ReplyFailure` (send).
    pub struct MarketManagerRetryAllDeliveryFailureFail: "MarketManager_RetryAllDeliveryFailureFailCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_FAIL_CMD, "hqE" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: MarketManagerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `UpdateStatusToReportFailureManagementJob::Initialize` (read).
    pub struct MarketManagerUpdateStatusToReportFailureReq: "MarketManager_UpdateStatusToReportFailureReqCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_REQ_CMD, "hqqqq" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `UpdateStatusToReportFailureManagementJob::ReplySuccess` (send).
    pub struct MarketManagerUpdateStatusToReportFailureOk: "MarketManager_UpdateStatusToReportFailureOkCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_OK_CMD, "hqqqq" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/ManagementJobContext.cpp`, `UpdateStatusToReportFailureManagementJob::ReplyFailure` (send).
    pub struct MarketManagerUpdateStatusToReportFailureFail: "MarketManager_UpdateStatusToReportFailureFailCmd"
        = MarketManagerPacketCommand::MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_FAIL_CMD, "hqqqqE" {
        /// C++: `_tid`.
        pub tid: i64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_recipientPcId`.
        pub recipient_pc_id: i64,
        /// C++: `failReason`.
        pub fail_reason: MarketManagerFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    #[test]
    fn market_manager_hello_req_bytes() {
        check(
            command_name,
            &MarketManagerHelloReq {
                marketmanager_packet_version: 0x0A09,
                economy_common_packet_version: 0x1211,
                manager_wid: 0x1A19,
            },
            &[0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A],
        );
    }

    #[test]
    fn market_manager_hello_ok_bytes() {
        check(command_name, &MarketManagerHelloOk {}, &[]);
    }

    #[test]
    fn market_manager_hello_fail_bytes() {
        check(
            command_name,
            &MarketManagerHelloFail {
                fail_reason: MarketManagerFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn market_manager_suspend_sale_req_bytes() {
        check(
            command_name,
            &MarketManagerSuspendSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn market_manager_suspend_sale_fail_bytes() {
        check(
            command_name,
            &MarketManagerSuspendSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                fail_reason: MarketManagerFailReason(0x1A19),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A,
            ],
        );
    }

    #[test]
    fn market_manager_retry_single_delivery_failure_req_bytes() {
        check(
            command_name,
            &MarketManagerRetrySingleDeliveryFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_manager_retry_single_delivery_failure_ok_bytes() {
        check(
            command_name,
            &MarketManagerRetrySingleDeliveryFailureOk {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_manager_retry_single_delivery_failure_fail_bytes() {
        check(
            command_name,
            &MarketManagerRetrySingleDeliveryFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
                fail_reason: MarketManagerFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn market_manager_retry_all_delivery_failure_req_bytes() {
        check(
            command_name,
            &MarketManagerRetryAllDeliveryFailureReq {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_manager_retry_all_delivery_failure_ok_bytes() {
        check(
            command_name,
            &MarketManagerRetryAllDeliveryFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_manager_retry_all_delivery_failure_fail_bytes() {
        check(
            command_name,
            &MarketManagerRetryAllDeliveryFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketManagerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_manager_update_status_to_report_failure_req_bytes() {
        check(
            command_name,
            &MarketManagerUpdateStatusToReportFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_manager_update_status_to_report_failure_ok_bytes() {
        check(
            command_name,
            &MarketManagerUpdateStatusToReportFailureOk {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_manager_update_status_to_report_failure_fail_bytes() {
        check(
            command_name,
            &MarketManagerUpdateStatusToReportFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                sale_id: 0x201F1E1D1C1B1A19,
                recipient_pc_id: 0x2827262524232221,
                fail_reason: MarketManagerFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }
}
