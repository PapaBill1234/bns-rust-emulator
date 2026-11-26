//! Command ids and fail reasons of `smart_coupon_manager`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/SmartCouponManagerPacketCommand.h`.

command_ids! {
    /// PDB: `SmartCouponManagerPacketCommand`. A command id on the wire.
    pub struct SmartCouponManagerPacketCommand;
    commands {
        SMART_COUPON_MANAGER_HELLO_REQ_CMD = 0x1, "SmartCouponManager_HelloReqCmd";
        SMART_COUPON_MANAGER_HELLO_OK_CMD = 0x2, "SmartCouponManager_HelloOkCmd";
        SMART_COUPON_MANAGER_HELLO_FAIL_CMD = 0x3, "SmartCouponManager_HelloFailCmd";
        SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_REQ_CMD = 0x4, "SmartCouponManager_RetryCouponPublicationReqCmd";
        SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_OK_CMD = 0x5, "SmartCouponManager_RetryCouponPublicationOkCmd";
        SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_FAIL_CMD = 0x6, "SmartCouponManager_RetryCouponPublicationFailCmd";
        SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_REQ_CMD = 0x7, "SmartCouponManager_LoadRetryReadyGameEventLogListReqCmd";
        SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_OK_CMD = 0x8, "SmartCouponManager_LoadRetryReadyGameEventLogListOkCmd";
        SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_FAIL_CMD = 0x9, "SmartCouponManager_LoadRetryReadyGameEventLogListFailCmd";
    }
    limits {
        SMARTCOUPONMANAGER_CMD_MIN = 0x1, "SMARTCOUPONMANAGER_CMD_MIN";
        SMARTCOUPONMANAGER_CMD_MAX = 0xA, "SMARTCOUPONMANAGER_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `SmartCouponManagerFailReason`. A fail reason on the wire (format `E`).
    pub struct SmartCouponManagerFailReason;
    reasons {
        SMARTCOUPONMANAGER_NO_ERROR = 0x0;
        SMARTCOUPONMANAGER_UNKNOWN_ERROR = 0x1;
        SMARTCOUPONMANAGER_SYSTEM_ERROR = 0x2;
        SMARTCOUPONMANAGER_TIMEOUT = 0x3;
        SMARTCOUPONMANAGER_DB_ERROR = 0x4;
        SMARTCOUPONMANAGER_NP_NOT_AVAILABLE = 0x5;
        SMARTCOUPONMANAGER_NP_ERROR = 0x6;
        SMARTCOUPONMANAGER_INVALID_PARAMETER = 0x7;
        SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ = 0x8;
        SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION = 0x9;
        SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID = 0xA;
        SMARTCOUPONMANAGER_GLOBAL_MAX = 0xB;
    }
    aliases {
    }
}
