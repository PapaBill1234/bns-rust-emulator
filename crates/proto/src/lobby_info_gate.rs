//! Packets between an info gate and LobbyDaemon.
//!
//! Source: bns-lift `include/pdb/LobbyDaemon/types.h`. Each packet gives its C++ format string and call site.

use contract::WStr;

mod ids;

pub use ids::*;

packet! {
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_HelloReq` (read).
    pub struct LobbyInfoGateHelloReq: "LobbyInfoGate_HelloReqCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_HELLO_REQ_CMD, "hhhh" {
        /// C++: `gateWid`.
        pub gate_wid: i16,
        /// C++: `packetVersion`.
        pub packet_version: i16,
        /// C++: `internalPort`.
        pub internal_port: i16,
    }
}

fragment_head! {
    /// Full C++ format: `"hiChhQ;"`.
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_HelloReq` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyInfoGateHelloOk {})`
    /// 2. `start_repeat()`
    /// 3. for each world: `compose(&LobbyInfoGateWorldInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyInfoGateHelloOk: "LobbyInfoGate_HelloOkCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_HELLO_OK_CMD, "hi" {
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_HelloReq` (send). The C++
    /// sends the reason with format `h`; `E` gives the same 2 bytes.
    pub struct LobbyInfoGateHelloFail: "LobbyInfoGate_HelloFailCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_HELLO_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: LobbyInfoGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_AuthTokenReq` (read).
    pub struct LobbyInfoGateAuthTokenReq: "LobbyInfoGate_AuthTokenReqCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_AUTH_TOKEN_REQ_CMD, "hqqo" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `clikey`.
        pub clikey: u64,
        /// C++: `infoGateToken`.
        pub info_gate_token: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/InfoGateChannel.cpp`, `InfoGateChannel::SendAuthTokenOk` (send).
    pub struct LobbyInfoGateAuthTokenOk: "LobbyInfoGate_AuthTokenOkCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_AUTH_TOKEN_OK_CMD, "hqqo" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `clikey`.
        pub clikey: u64,
        /// C++: `infoGateToken`. The caller gives the user id of the account (`acb._userid`).
        pub info_gate_token: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/InfoGateChannel.cpp`, `InfoGateChannel::SendAuthTokenFail` (send).
    pub struct LobbyInfoGateAuthTokenFail: "LobbyInfoGate_AuthTokenFailCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_AUTH_TOKEN_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `clikey`.
        pub clikey: u64,
        /// C++: `reason`.
        pub reason: LobbyInfoGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_GetWorldInfoListReq` (read).
    pub struct LobbyInfoGateGetWorldInfoListReq: "LobbyInfoGate_GetWorldInfoListReqCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_REQ_CMD, "h" {
    }
}

fragment_head! {
    /// Full C++ format: `"hiChhQ;"`.
    /// Site: `LobbyDaemon/LobbyInfoGatePacketHandler.cpp`, `HandleLobbyInfoGate_GetWorldInfoListReq` (send).
    ///
    /// The compose order is the same as for [`LobbyInfoGateHelloOk`].
    pub struct LobbyInfoGateGetWorldInfoListOk: "LobbyInfoGate_GetWorldInfoListOkCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_OK_CMD, "hi" {
    }
}

packet! {
    /// Site: `LobbyDaemon/InfoGateChannel.cpp`, `InfoGateChannel::SendGetWorldInfoListFail` (send). The C++
    /// sends the reason with format `h`; `E` gives the same 2 bytes.
    pub struct LobbyInfoGateGetWorldInfoListFail: "LobbyInfoGate_GetWorldInfoListFailCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_GET_WORLD_INFO_LIST_FAIL_CMD, "hh" {
        /// C++: the constant 2 (the C++ does not use `reason`).
        pub reason: LobbyInfoGateFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/InfoGateChannel.cpp`, `InfoGateChannelManager::BroadcastBoastEventInWorldNotify` (send).
    pub struct LobbyInfoGateBoastEventInWorldNotify<'a>: "LobbyInfoGate_BoastEventInWorldNotifyCmd"
        = LobbyInfoGateMainPacketCommand::LOBBY_INFO_GATE_BOAST_EVENT_IN_WORLD_NOTIFY_CMD, "hhsh" {
        /// C++: `worldClusterId`.
        pub world_cluster_id: i16,
        /// C++: `pcName`.
        pub pc_name: WStr<'a>,
        /// C++: `boastEventDataId`.
        pub boast_event_data_id: i16,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One world of [`LobbyInfoGateHelloOk`] and [`LobbyInfoGateGetWorldInfoListOk`].
    /// Site: `LobbyDaemon/GameWorld.cpp`, `GameWorld::FetchWorldInfoForInfoGate` (send).
    pub struct LobbyInfoGateWorldInfo: "hhQ" {
        /// C++: `_db.wid`.
        pub wid: i16,
        /// C++: `_db.clusterId`.
        pub cluster_id: i16,
        /// C++: `_db.use` (`bool`; `Q` writes the low byte).
        pub r#use: u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, check_fragment, check_record, w};
    use contract::wire::Command;

    #[test]
    fn lobby_info_gate_hello_req_bytes() {
        check(
            command_name,
            &LobbyInfoGateHelloReq {
                gate_wid: 0x1211,
                packet_version: 3,
                internal_port: 0x1615,
            },
            &[0x11, 0x12, 0x03, 0x00, 0x15, 0x16],
        );
    }

    #[test]
    fn lobby_info_gate_hello_fail_bytes() {
        check(
            command_name,
            &LobbyInfoGateHelloFail {
                reason: LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_ALREADY_EXISTS,
            },
            &[0x0E, 0x00],
        );
    }

    #[test]
    fn lobby_info_gate_auth_token_req_bytes() {
        check(
            command_name,
            &LobbyInfoGateAuthTokenReq {
                tid: 0x1817_1615_1413_1211,
                clikey: 0x201F_1E1D_1C1B_1A19,
                info_gate_token: [0x21; 16],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21, 0x21,
                0x21, 0x21,
            ],
        );
    }

    #[test]
    fn lobby_info_gate_auth_token_ok_bytes() {
        check(
            command_name,
            &LobbyInfoGateAuthTokenOk {
                tid: 1,
                clikey: 2,
                info_gate_token: [0x33; 16],
            },
            &[
                1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x33,
                0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x33,
            ],
        );
    }

    #[test]
    fn lobby_info_gate_auth_token_fail_bytes() {
        check(
            command_name,
            &LobbyInfoGateAuthTokenFail {
                tid: 1,
                clikey: 2,
                reason: LobbyInfoGateFailReason::LOBBYINFOGATE_AUTHTOKENFAILREASON_TOKEN_MISMATCH,
            },
            &[1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0x0F, 0x00],
        );
    }

    #[test]
    fn lobby_info_gate_get_world_info_list_req_bytes() {
        check(command_name, &LobbyInfoGateGetWorldInfoListReq {}, &[]);
    }

    #[test]
    fn lobby_info_gate_get_world_info_list_fail_bytes() {
        check(
            command_name,
            &LobbyInfoGateGetWorldInfoListFail {
                reason: LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR,
            },
            &[0x02, 0x00],
        );
    }

    #[test]
    fn lobby_info_gate_boast_event_in_world_notify_bytes() {
        check(
            command_name,
            &LobbyInfoGateBoastEventInWorldNotify {
                world_cluster_id: 0x1211,
                pc_name: w(b"A\0z\0"),
                boast_event_data_id: 0x1413,
            },
            &[0x11, 0x12, 0x02, 0x00, 0x41, 0x00, 0x7A, 0x00, 0x13, 0x14],
        );
    }

    #[test]
    fn lobby_info_gate_world_info_bytes() {
        check_record(
            &LobbyInfoGateWorldInfo {
                wid: 1101,
                cluster_id: 0x0B,
                r#use: 1,
            },
            &[0x4D, 0x04, 0x0B, 0x00, 0x01],
        );
    }

    #[test]
    fn lobby_info_gate_hello_ok_frame() {
        check_fragment(
            command_name,
            LobbyInfoGateHelloOk::CMD,
            LobbyInfoGateHelloOk::NAME,
            "hiChhQ;",
            |fp| {
                fp.compose(&LobbyInfoGateHelloOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyInfoGateWorldInfo {
                    wid: 1101,
                    cluster_id: 0x0B,
                    r#use: 1,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[
                0x02, 0x00, 0x07, 0x00, 0x00, 0x00, 0x01, 0x00, 0x4D, 0x04, 0x0B, 0x00, 0x01,
            ],
        );
    }

    #[test]
    fn lobby_info_gate_get_world_info_list_ok_frame() {
        check_fragment(
            command_name,
            LobbyInfoGateGetWorldInfoListOk::CMD,
            LobbyInfoGateGetWorldInfoListOk::NAME,
            "hiChhQ;",
            |fp| {
                fp.compose(&LobbyInfoGateGetWorldInfoListOk {}).unwrap();
                fp.start_repeat().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &[0x08, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00],
        );
    }
}
