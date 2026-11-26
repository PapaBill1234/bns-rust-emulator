//! Command ids and fail reasons of `market_manager`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/MarketManagerPacketCommand.h` and `src/Server/Economy/MarketDealerDaemon/MarketDealerDefine.h`.

command_ids! {
    /// PDB: `MarketManagerPacketCommand`. A command id on the wire.
    pub struct MarketManagerPacketCommand;
    commands {
        MARKET_MANAGER_HELLO_REQ_CMD = 0x1, "MarketManager_HelloReqCmd";
        MARKET_MANAGER_HELLO_OK_CMD = 0x2, "MarketManager_HelloOkCmd";
        MARKET_MANAGER_HELLO_FAIL_CMD = 0x3, "MarketManager_HelloFailCmd";
        MARKET_MANAGER_SUSPEND_SALE_REQ_CMD = 0x4, "MarketManager_SuspendSaleReqCmd";
        MARKET_MANAGER_SUSPEND_SALE_OK_CMD = 0x5, "MarketManager_SuspendSaleOkCmd";
        MARKET_MANAGER_SUSPEND_SALE_FAIL_CMD = 0x6, "MarketManager_SuspendSaleFailCmd";
        MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_REQ_CMD = 0x7, "MarketManager_RetrySingleDeliveryFailureReqCmd";
        MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_OK_CMD = 0x8, "MarketManager_RetrySingleDeliveryFailureOkCmd";
        MARKET_MANAGER_RETRY_SINGLE_DELIVERY_FAILURE_FAIL_CMD = 0x9, "MarketManager_RetrySingleDeliveryFailureFailCmd";
        MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_REQ_CMD = 0xA, "MarketManager_RetryAllDeliveryFailureReqCmd";
        MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_OK_CMD = 0xB, "MarketManager_RetryAllDeliveryFailureOkCmd";
        MARKET_MANAGER_RETRY_ALL_DELIVERY_FAILURE_FAIL_CMD = 0xC, "MarketManager_RetryAllDeliveryFailureFailCmd";
        MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_REQ_CMD = 0xD, "MarketManager_UpdateStatusToReportFailureReqCmd";
        MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_OK_CMD = 0xE, "MarketManager_UpdateStatusToReportFailureOkCmd";
        MARKET_MANAGER_UPDATE_STATUS_TO_REPORT_FAILURE_FAIL_CMD = 0xF, "MarketManager_UpdateStatusToReportFailureFailCmd";
    }
    limits {
        MARKETMANAGER_CMD_MAX = 0x10, "MARKETMANAGER_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `MarketManagerFailReason`. A fail reason on the wire (format `E`).
    pub struct MarketManagerFailReason;
    reasons {
        MARKETMANAGER_NO_ERROR = 0x0;
        MARKETMANAGER_UNKNOWN_ERROR = 0x1;
        MARKETMANAGER_SYSTEM_ERROR = 0x2;
        MARKETMANAGER_DB_ERROR = 0x3;
        MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION = 0x4;
        MARKETMANAGER_SUSPENDSALEFAIL_INVALID_PARAMETER = 0x5;
        MARKETMANAGER_SUSPENDSALEFAIL_NO_SUCH_SALE = 0x6;
        MARKETMANAGER_SUSPENDSALEFAIL_INVALID_SALE_STATUS = 0x7;
        MARKETMANAGER_SUSPENDSALEFAIL_PCID_IS_NOT_SAME = 0x8;
        MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER = 0x9;
        MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT = 0xA;
        MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER = 0xB;
        MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS = 0xC;
        MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME = 0xD;
        MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME = 0xE;
        MARKETMANAGER_GLOBAL_MAX = 0xF;
    }
    aliases {
    }
}
