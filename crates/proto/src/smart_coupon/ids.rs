//! Command ids and fail reasons of `smart_coupon`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/SmartCouponPacketCommand.h`.

command_ids! {
    /// PDB: `SmartCouponMainPacketCommand`. A command id on the wire.
    pub struct SmartCouponMainPacketCommand;
    commands {
        SMART_COUPON_HELLO_REQ_CMD = 0x1, "SmartCoupon_HelloReqCmd";
        SMART_COUPON_HELLO_OK_CMD = 0x2, "SmartCoupon_HelloOkCmd";
        SMART_COUPON_HELLO_FAIL_CMD = 0x3, "SmartCoupon_HelloFailCmd";
        SMART_COUPON_GAME_EVENT_BY_CHARACTER_REQ_CMD = 0x4, "SmartCoupon_GameEventByCharacterReqCmd";
        SMART_COUPON_GAME_EVENT_BY_CHARACTER_OK_CMD = 0x5, "SmartCoupon_GameEventByCharacterOkCmd";
        SMART_COUPON_GAME_EVENT_BY_CHARACTER_FAIL_CMD = 0x6, "SmartCoupon_GameEventByCharacterFailCmd";
        SMART_COUPON_GAME_EVENT_BY_ACCOUNT_REQ_CMD = 0x7, "SmartCoupon_GameEventByAccountReqCmd";
        SMART_COUPON_GAME_EVENT_BY_ACCOUNT_OK_CMD = 0x8, "SmartCoupon_GameEventByAccountOkCmd";
        SMART_COUPON_GAME_EVENT_BY_ACCOUNT_FAIL_CMD = 0x9, "SmartCoupon_GameEventByAccountFailCmd";
    }
    limits {
        SMARTCOUPON_CMD_MIN = 0x1, "SMARTCOUPON_CMD_MIN";
        SMARTCOUPON_CMD_MAX = 0xA, "SMARTCOUPON_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `SmartCouponFailReason`. A fail reason on the wire (format `E`).
    pub struct SmartCouponFailReason;
    reasons {
        SMARTCOUPON_NO_ERROR = 0x0;
        SMARTCOUPON_UNKNOWN_ERROR = 0x1;
        SMARTCOUPON_SYSTEM_ERROR = 0x2;
        SMARTCOUPON_TIMEOUT = 0x3;
        SMARTCOUPON_NP_ERROR = 0x4;
        SMARTCOUPON_NP_NOT_AVAILABLE = 0x5;
        SMARTCOUPON_DB_ERROR = 0x6;
        SMARTCOUPON_INVALID_PARAMETER = 0x7;
        SMARTCOUPON_SERVICE_NOT_AVAILABLE = 0x8;
        SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION = 0x9;
        SMARTCOUPON_HELLOFAIL_NOT_CONFIGURED = 0xA;
        SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH = 0xB;
        SMARTCOUPON_HELLOFAIL_PORT_MISMATCH = 0xC;
        SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD = 0xD;
        SMARTCOUPON_HELLOFAIL_DAEMON_TYPE_MISMATCH = 0xE;
        SMARTCOUPON_GAMEEVENTFAIL_FAIL = 0xF;
        SMARTCOUPON_GLOBAL_MAX = 0x10;
    }
    aliases {
    }
}
