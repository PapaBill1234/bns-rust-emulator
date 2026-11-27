//! Command ids and fail reasons of `lobby_manage`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `include/pdb/LobbyDaemon/types.h`.

command_ids! {
    /// PDB: `LobbyManageMainPacketCommand`. A command id on the wire.
    pub struct LobbyManageMainPacketCommand;
    commands {
        LOBBY_MANAGE_HELLO_REQ_CMD = 0x1, "LobbyManage_HelloReqCmd";
        LOBBY_MANAGE_HELLO_OK_CMD = 0x2, "LobbyManage_HelloOkCmd";
        LOBBY_MANAGE_HELLO_FAIL_CMD = 0x3, "LobbyManage_HelloFailCmd";
        LOBBY_MANAGE_ANNOUNCE_NOTIFY_CMD = 0x4, "LobbyManage_AnnounceNotifyCmd";
        LOBBY_MANAGE_KICK_REQ_CMD = 0x5, "LobbyManage_KickReqCmd";
        LOBBY_MANAGE_KICK_OK_CMD = 0x6, "LobbyManage_KickOkCmd";
        LOBBY_MANAGE_KICK_FAIL_CMD = 0x7, "LobbyManage_KickFailCmd";
        LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_REQ_CMD = 0x8, "LobbyManage_CleanupGameAccountIdIndexReqCmd";
        LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_OK_CMD = 0x9, "LobbyManage_CleanupGameAccountIdIndexOkCmd";
        LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_FAIL_CMD = 0xA, "LobbyManage_CleanupGameAccountIdIndexFailCmd";
        LOBBY_MANAGE_CLEANUP_PCID_INDEX_REQ_CMD = 0xB, "LobbyManage_CleanupPcidIndexReqCmd";
        LOBBY_MANAGE_CLEANUP_PCID_INDEX_OK_CMD = 0xC, "LobbyManage_CleanupPcidIndexOkCmd";
        LOBBY_MANAGE_CLEANUP_PCID_INDEX_FAIL_CMD = 0xD, "LobbyManage_CleanupPcidIndexFailCmd";
        LOBBY_MANAGE_RETRY_MILEAGE_DEPOSIT_REQ_CMD = 0xE, "LobbyManage_RetryMileageDepositReqCmd";
        LOBBY_MANAGE_RETRY_MILEAGE_DEPOSIT_OK_CMD = 0xF, "LobbyManage_RetryMileageDepositOkCmd";
        LOBBY_MANAGE_RETRY_MILEAGE_DEPOSIT_FAIL_CMD = 0x10, "LobbyManage_RetryMileageDepositFailCmd";
    }
    limits {
        LOBBYMANAGE_CMD_MIN = 0x1, "LOBBYMANAGE_CMD_MIN";
        LOBBYMANAGE_CMD_MAX = 0x11, "LOBBYMANAGE_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `LobbyManageFailReason`. A fail reason on the wire (format `E`).
    pub struct LobbyManageFailReason;
    reasons {
        LOBBYMANAGE_NO_ERROR = 0x0;
        LOBBYMANAGE_UNKNOWN_ERROR = 0x1;
        LOBBYMANAGE_SYSTEM_ERROR = 0x2;
        LOBBYMANAGE_DB_ERROR = 0x3;
        LOBBYMANAGE_NO_SUCH_SESSION = 0x4;
        LOBBYMANAGE_INVALID_PARAMETER = 0x5;
        LOBBYMANAGE_SERVICE_NOT_AVAILABLE = 0x6;
        LOBBYMANAGE_HELLOFAILREASON_INVALID_PACKET_VERSION = 0x7;
        LOBBYMANAGE_KICKFAILREASON_ALREADY_FIN = 0x8;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_NO_SUCH_DEPOSIT = 0x9;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_TIMEOUT = 0xA;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_SERVICE_NOT_AVAILABLE = 0xB;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_THIRD_PARTY_MODULE = 0xC;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_CURRENCY_NOT_FOUND = 0xD;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_PASSBOOK_NOT_FOUND = 0xE;
        LOBBYMANAGE_RETRYMILEAGEDEPOSITFAILREASON_BLOCKED_PASSBOOK = 0xF;
        LOBBYMANAGE_GLOBAL_MAX = 0x10;
    }
    aliases {
    }
}
