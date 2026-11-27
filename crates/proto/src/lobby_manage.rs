//! Packets between a manage tool and LobbyDaemon.
//!
//! Source: bns-lift `include/pdb/LobbyDaemon/types.h` (the lift has no `LobbyManagePacketCommand.h`). Each packet
//! gives its C++ format string and call site.
//!
//! LIFT: only the packets of the lifted handlers are here. The handlers of `AnnounceNotify`, `KickReq` and
//! `RetryMileageDepositReq` are `LIFT_STUB` in the lift.

mod ids;

pub use ids::*;

packet! {
    /// Site: `LobbyDaemon/LobbyManagePacketHandler.cpp`, `HandleLobbyManage_HelloReq` (read).
    pub struct LobbyManageHelloReq: "LobbyManage_HelloReqCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_HELLO_REQ_CMD, "hhh" {
        /// C++: `manageWid` (`short`; the channel keeps it as `unsigned short`).
        pub manage_wid: i16,
        /// C++: `packetVersion`.
        pub packet_version: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyManagePacketHandler.cpp`, `HandleLobbyManage_HelloReq` (send).
    pub struct LobbyManageHelloOk: "LobbyManage_HelloOkCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyManagePacketHandler.cpp`, `HandleLobbyManage_HelloReq` (send). The C++ sends the
    /// reason with format `h`; `E` gives the same 2 bytes.
    pub struct LobbyManageHelloFail: "LobbyManage_HelloFailCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_HELLO_FAIL_CMD, "hh" {
        /// C++: the second argument of `Send` (1 or 7).
        pub fail_reason: LobbyManageFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyManagePacketHandler.cpp`, `HandleLobbyManage_CleanupGameAccountIdIndexReq` (read).
    pub struct LobbyManageCleanupGameAccountIdIndexReq: "LobbyManage_CleanupGameAccountIdIndexReqCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_REQ_CMD, "hqo" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `account`.
        pub account: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/ManageChannel.cpp`, `ManageChannel::SendCleanupGameAccountIdIndexOk` (send).
    pub struct LobbyManageCleanupGameAccountIdIndexOk: "LobbyManage_CleanupGameAccountIdIndexOkCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/ManageChannel.cpp`, `ManageChannel::SendCleanupGameAccountIdIndexFail` (send).
    pub struct LobbyManageCleanupGameAccountIdIndexFail: "LobbyManage_CleanupGameAccountIdIndexFailCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_GAME_ACCOUNT_ID_INDEX_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub fail_reason: LobbyManageFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyManagePacketHandler.cpp`, `HandleLobbyManage_CleanupPcidIndexReq` (read).
    pub struct LobbyManageCleanupPcidIndexReq: "LobbyManage_CleanupPcidIndexReqCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_PCID_INDEX_REQ_CMD, "hqqh" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `wid`.
        pub wid: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/ManageChannel.cpp`, `ManageChannel::SendCleanupPcidIndexOk` (send).
    pub struct LobbyManageCleanupPcidIndexOk: "LobbyManage_CleanupPcidIndexOkCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_PCID_INDEX_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/ManageChannel.cpp`, `ManageChannel::SendCleanupPcidIndexFail` (send).
    pub struct LobbyManageCleanupPcidIndexFail: "LobbyManage_CleanupPcidIndexFailCmd"
        = LobbyManageMainPacketCommand::LOBBY_MANAGE_CLEANUP_PCID_INDEX_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub fail_reason: LobbyManageFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    const TID: u64 = 0x100F_0E0D_0C0B_0A09;
    const TID_BYTES: [u8; 8] = [0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10];

    #[test]
    fn lobby_manage_hello_req_bytes() {
        check(
            command_name,
            &LobbyManageHelloReq {
                manage_wid: 0x0A09,
                packet_version: 7,
            },
            &[0x09, 0x0A, 0x07, 0x00],
        );
    }

    #[test]
    fn lobby_manage_hello_ok_bytes() {
        check(command_name, &LobbyManageHelloOk {}, &[]);
    }

    #[test]
    fn lobby_manage_hello_fail_bytes() {
        check(
            command_name,
            &LobbyManageHelloFail {
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_HELLOFAILREASON_INVALID_PACKET_VERSION,
            },
            &[0x07, 0x00],
        );
    }

    #[test]
    fn lobby_manage_cleanup_game_account_id_index_req_bytes() {
        let account: [u8; 16] = core::array::from_fn(|i| u8::try_from(0x11 + i).unwrap_or(0));
        let mut bytes = TID_BYTES.to_vec();
        bytes.extend_from_slice(&account);
        check(
            command_name,
            &LobbyManageCleanupGameAccountIdIndexReq { tid: TID, account },
            &bytes,
        );
    }

    #[test]
    fn lobby_manage_cleanup_game_account_id_index_ok_bytes() {
        check(
            command_name,
            &LobbyManageCleanupGameAccountIdIndexOk { tid: TID },
            &TID_BYTES,
        );
    }

    #[test]
    fn lobby_manage_cleanup_game_account_id_index_fail_bytes() {
        let mut bytes = TID_BYTES.to_vec();
        bytes.extend_from_slice(&[0x04, 0x00]);
        check(
            command_name,
            &LobbyManageCleanupGameAccountIdIndexFail {
                tid: TID,
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION,
            },
            &bytes,
        );
    }

    #[test]
    fn lobby_manage_cleanup_pcid_index_req_bytes() {
        let mut bytes = TID_BYTES.to_vec();
        bytes.extend_from_slice(&[0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x4D, 0x04]);
        check(
            command_name,
            &LobbyManageCleanupPcidIndexReq {
                tid: TID,
                pcid: 0x2827_2625_2423_2221,
                wid: 1101,
            },
            &bytes,
        );
    }

    #[test]
    fn lobby_manage_cleanup_pcid_index_ok_bytes() {
        check(
            command_name,
            &LobbyManageCleanupPcidIndexOk { tid: TID },
            &TID_BYTES,
        );
    }

    #[test]
    fn lobby_manage_cleanup_pcid_index_fail_bytes() {
        let mut bytes = TID_BYTES.to_vec();
        bytes.extend_from_slice(&[0x02, 0x00]);
        check(
            command_name,
            &LobbyManageCleanupPcidIndexFail {
                tid: TID,
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_SYSTEM_ERROR,
            },
            &bytes,
        );
    }
}
