//! Command ids and fail reasons of `post_office`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/PostOfficePacketCommand.h`.

command_ids! {
    /// PDB: `PostOfficePacketCommand`. A command id on the wire.
    pub struct PostOfficePacketCommand;
    commands {
        POST_OFFICE_HELLO_REQ_CMD = 0x1, "PostOffice_HelloReqCmd";
        POST_OFFICE_HELLO_OK_CMD = 0x2, "PostOffice_HelloOkCmd";
        POST_OFFICE_HELLO_FAIL_CMD = 0x3, "PostOffice_HelloFailCmd";
        POST_OFFICE_REGISTER_POST_REQ_CMD = 0x4, "PostOffice_RegisterPostReqCmd";
        POST_OFFICE_REGISTER_POST_OK_CMD = 0x5, "PostOffice_RegisterPostOkCmd";
        POST_OFFICE_REGISTER_POST_FAIL_CMD = 0x6, "PostOffice_RegisterPostFailCmd";
    }
    limits {
        POSTOFFICE_CMD_MAX = 0x7, "POSTOFFICE_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `PostOfficeFailReason`. A fail reason on the wire (format `E`).
    pub struct PostOfficeFailReason;
    reasons {
        POSTOFFICE_NO_ERROR = 0x0;
        POSTOFFICE_UNKNOWN_ERROR = 0x1;
        POSTOFFICE_SYSTEM_ERROR = 0x2;
        POSTOFFICE_DB_ERROR = 0x3;
        POSTOFFICE_HELLOFAIL_INVALID_CONNECTION_TYPE = 0x4;
        POSTOFFICE_HELLOFAIL_INVALID_PACKET_VERSION = 0x5;
        POSTOFFICE_REGISTERPOSTFAIL_INVALID_POST_DATA = 0x6;
        POSTOFFICE_REGISTERPOSTFAIL_INVALID_ITEM_DATA = 0x7;
        POSTOFFICE_REGISTERPOSTFAIL_INVALID_MONEY_ITEM_DATA = 0x8;
        POSTOFFICE_REGISTERPOSTFAIL_INVALID_DEFAULT_ITEM_DATA = 0x9;
        POSTOFFICE_REGISTERPOSTFAIL_INVALID_CUSTOM_ITEM_DATA = 0xA;
        POSTOFFICE_REGISTERPOSTFAIL_NO_SUCH_ITEM_TYPE = 0xB;
        POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID = 0xC;
        POSTOFFICE_GLOBAL_MAX = 0xD;
    }
    aliases {
    }
}
