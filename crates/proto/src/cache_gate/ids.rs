//! Command ids and fail reasons of `cache_gate`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/CacheGatePacketCommand.h`.

command_ids! {
    /// PDB: `CacheGatePacketCommand`. A command id on the wire.
    pub struct CacheGatePacketCommand;
    commands {
        CACHE_GATE_HELLO_CMD = 0x1, "CacheGate_HelloCmd";
        CACHE_GATE_HELLO_OK_CMD = 0x2, "CacheGate_HelloOkCmd";
        CACHE_GATE_HELLO_FAIL_CMD = 0x3, "CacheGate_HelloFailCmd";
        CACHE_GATE_RELAY_CMD = 0x4, "CacheGate_RelayCmd";
        CACHE_GATE_RELAY_FAIL_CMD = 0x5, "CacheGate_RelayFailCmd";
        CACHE_GATE_RELAY_INVALID_CMD = 0x6, "CacheGate_RelayInvalidCmd";
        CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD = 0x7, "CacheGate_TheOtherSideListReqCmd";
        CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD = 0x8, "CacheGate_TheOtherSideListAckCmd";
        CACHE_GATE_FRAGMENT_RELAY_CMD = 0x9, "CacheGate_FragmentRelayCmd";
    }
    limits {
        CACHEGATE_CMD_MAX = 0xA, "CACHEGATE_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `CacheGateFailReason`. A fail reason on the wire (format `E`).
    pub struct CacheGateFailReason;
    reasons {
        CACHEGATE_NO_ERROR = 0x0;
        CACHEGATE_UNKNOWN_ERROR = 0x1;
        CACHEGATE_SYSTEM_ERROR = 0x2;
        CACHEGATE_SERVICE_NOT_AVAILABLE = 0x3;
        CACHEGATE_HELLOFAIL_INVALID_PARAMETER = 0x4;
        CACHEGATE_HELLOFAIL_INVALID_PACKET_VERSION = 0x5;
        CACHEGATE_HELLOFAIL_INVALID_WORLD_ID = 0x6;
        CACHEGATE_HELLOFAIL_DUPLICATE_SERVER_ID = 0x7;
        CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION = 0x8;
        CACHEGATE_RELAYFAIL_INVALID_CONNECTION = 0x9;
        CACHEGATE_RELAYINVALID_INCORRECT_TO_WID = 0xA;
        CACHEGATE_RELAYINVALID_INCORRECT_DATA_COMMAND = 0xB;
        CACHEGATE_GLOBAL_MAX = 0xC;
    }
    aliases {
    }
}
