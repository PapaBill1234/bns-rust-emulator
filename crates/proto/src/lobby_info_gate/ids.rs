//! Command ids and fail reasons of `lobby_info_gate`. Made by `tools/gen_ids.py`. Do not edit.
//!
//! Source: bns-lift `include/pdb/LobbyDaemon/types.h`.

command_ids! {
    /// PDB: `LobbyInfoGateMainPacketCommand`. A command id on the wire.
    pub struct LobbyInfoGateMainPacketCommand;
    commands {
        LOBBY_INFO_GATE_HELLO_REQ_CMD = 0x1, "LobbyInfoGate_HelloReqCmd";
        LOBBY_INFO_GATE_HELLO_OK_CMD = 0x2, "LobbyInfoGate_HelloOkCmd";
        LOBBY_INFO_GATE_HELLO_FAIL_CMD = 0x3, "LobbyInfoGate_HelloFailCmd";
        LOBBY_INFO_GATE_AUTH_TOKEN_REQ_CMD = 0x4, "LobbyInfoGate_AuthTokenReqCmd";
        LOBBY_INFO_GATE_AUTH_TOKEN_OK_CMD = 0x5, "LobbyInfoGate_AuthTokenOkCmd";
        LOBBY_INFO_GATE_AUTH_TOKEN_FAIL_CMD = 0x6, "LobbyInfoGate_AuthTokenFailCmd";
        LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_REQ_CMD = 0x7, "LobbyInfoGate_GetWorldInfoListReqCmd";
        LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_OK_CMD = 0x8, "LobbyInfoGate_GetWorldInfoListOkCmd";
        LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_FAIL_CMD = 0x9, "LobbyInfoGate_GetWorldInfoListFailCmd";
        LOBBY_INFO_GATE_BOAST_EVENT_IN_WORLD_NOTIFY_CMD = 0xA, "LobbyInfoGate_BoastEventInWorldNotifyCmd";
    }
    limits {
        LOBBYINFOGATE_CMD_MIN = 0x1, "LOBBYINFOGATE_CMD_MIN";
        LOBBYINFOGATE_CMD_MAX = 0xB, "LOBBYINFOGATE_CMD_MAX";
    }
}

fail_reasons! {
    /// PDB: `LobbyInfoGateFailReason`. A fail reason on the wire (format `E`).
    pub struct LobbyInfoGateFailReason;
    reasons {
        LOBBYINFOGATE_NO_ERROR = 0x0;
        LOBBYINFOGATE_UNKNOWN_ERROR = 0x1;
        LOBBYINFOGATE_SYSTEM_ERROR = 0x2;
        LOBBYINFOGATE_DB_ERROR = 0x3;
        LOBBYINFOGATE_NO_SUCH_SESSION = 0x4;
        LOBBYINFOGATE_INVALID_SESSION_STATE = 0x5;
        LOBBYINFOGATE_INVALID_PARAMETER = 0x6;
        LOBBYINFOGATE_SERVICE_NOT_AVAILABLE = 0x7;
        LOBBYINFOGATE_NOT_AUTHORIZED = 0x8;
        LOBBYINFOGATE_IN_SERVICE_ENTRY = 0x9;
        LOBBYINFOGATE_HELLOFAIL_INVALID_PACKET_VERSION = 0xA;
        LOBBYINFOGATE_HELLOFAIL_NO_SUCH_INFO_GATE = 0xB;
        LOBBYINFOGATE_HELLOFAIL_IP_ADDRESS_MISMATCH = 0xC;
        LOBBYINFOGATE_HELLOFAIL_PORT_MISMATCH = 0xD;
        LOBBYINFOGATE_HELLOFAIL_ALREADY_EXISTS = 0xE;
        LOBBYINFOGATE_AUTHTOKENFAILREASON_TOKEN_MISMATCH = 0xF;
        LOBBYINFOGATE_GLOBAL_MAX = 0x10;
    }
    aliases {
    }
}
