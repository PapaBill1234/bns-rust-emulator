//! Command ids and fail reasons of `cache_economy`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `src/Server/Packet/CacheEconomyPacketCommand.h`.

command_ids! {
    /// PDB: `CacheEconomyPacketCommand`. A command id on the wire.
    pub struct CacheEconomyPacketCommand;
    commands {
        CACHE_ECONOMY_HELLO_REQ_CMD = 0x401, "CacheEconomy_HelloReqCmd";
        CACHE_ECONOMY_HELLO_OK_CMD = 0x402, "CacheEconomy_HelloOkCmd";
        CACHE_ECONOMY_HELLO_FAIL_CMD = 0x403, "CacheEconomy_HelloFailCmd";
        CACHE_ECONOMY_FAIL_CMD = 0x404, "CacheEconomy_FailCmd";
        CACHE_ECONOMY_PING_REQ_CMD = 0x407, "CacheEconomy_PingReqCmd";
        CACHE_ECONOMY_PING_OK_CMD = 0x408, "CacheEconomy_PingOkCmd";
        CACHE_ECONOMY_PING_FAIL_CMD = 0x409, "CacheEconomy_PingFailCmd";
        CACHE_ECONOMY_REMOVE_PAWN_REQ_CMD = 0x40A, "CacheEconomy_RemovePawnReqCmd";
        CACHE_ECONOMY_REMOVE_PAWN_OK_CMD = 0x40B, "CacheEconomy_RemovePawnOkCmd";
        CACHE_ECONOMY_REMOVE_PAWN_FAIL_CMD = 0x40C, "CacheEconomy_RemovePawnFailCmd";
        CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_REQ_CMD = 0x40D, "CacheEconomy_RetrieveCharacterInfoReqCmd";
        CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_OK_CMD = 0x40E, "CacheEconomy_RetrieveCharacterInfoOkCmd";
        CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_FAIL_CMD = 0x40F, "CacheEconomy_RetrieveCharacterInfoFailCmd";
        CACHE_ECONOMY_CHECK_POST_CAPACITY_REQ_CMD = 0x410, "CacheEconomy_CheckPostCapacityReqCmd";
        CACHE_ECONOMY_CHECK_POST_CAPACITY_OK_CMD = 0x411, "CacheEconomy_CheckPostCapacityOkCmd";
        CACHE_ECONOMY_CHECK_POST_CAPACITY_FAIL_CMD = 0x412, "CacheEconomy_CheckPostCapacityFailCmd";
        CACHE_ECONOMY_DELIVER_POST_REQ_CMD = 0x413, "CacheEconomy_DeliverPostReqCmd";
        CACHE_ECONOMY_DELIVER_POST_OK_CMD = 0x414, "CacheEconomy_DeliverPostOkCmd";
        CACHE_ECONOMY_DELIVER_POST_FAIL_CMD = 0x415, "CacheEconomy_DeliverPostFailCmd";
    }
    limits {
        CACHEECONOMY_CMD_MAX = 0x416, "CACHEECONOMY_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `CacheEconomyFailReason`. A fail reason on the wire (format `E`).
    pub struct CacheEconomyFailReason;
    reasons {
        CACHEECONOMY_SUCCESS = 0x0;
        CACHEECONOMY_UNKNOWN_ERROR = 0x1;
        CACHEECONOMY_SYSTEM_ERROR = 0x2;
        CACHEECONOMY_DB_ERROR = 0x3;
        CACHEECONOMY_INVALID_DESTINATION = 0x4;
        CACHEECONOMY_SERVICE_NOT_AVAILABLE = 0x5;
        CACHEECONOMY_HELLOFAIL_INVALID_PACKET_VERSION = 0x6;
        CACHEECONOMY_HELLOFAIL_INVALID_WORLD_ID = 0x7;
        CACHEECONOMY_FAILREASON_INVALID_COMMAND = 0x8;
        CACHEECONOMY_REMOVEPAWNFAILREASON_INVALID_WORLD_ID = 0x9;
        CACHEECONOMY_REMOVEPAWNFAILREASON_INVALID_PARAMETER = 0xA;
        CACHEECONOMY_REMOVEPAWNFAILREASON_ALREADY_REMOVED = 0xB;
        CACHEECONOMY_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER = 0xC;
        CACHEECONOMY_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC = 0xD;
        CACHEECONOMY_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER = 0xE;
        CACHEECONOMY_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC = 0xF;
        CACHEECONOMY_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS = 0x10;
        CACHEECONOMY_DELIVERPOSTFAILREASON_INVALID_WORLD = 0x11;
        CACHEECONOMY_DELIVERPOSTFAILREASON_DUPLICATED_POST = 0x12;
        CACHEECONOMY_DELIVERPOSTFAILREASON_NO_SUCH_CHARACTER = 0x13;
        CACHEECONOMY_GLOBAL_MAX = 0x14;
    }
    aliases {
    }
}
