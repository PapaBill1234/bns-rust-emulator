//! Packets between a game world and PostOfficeDaemon.
//!
//! Source: bns-lift `src/Server/Packet/PostOfficeServicePacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

use contract::wire::WStr;

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceHelloReq` (read).
    pub struct PostOfficeServiceHelloReq: "PostOfficeService_HelloReqCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_HELLO_REQ_CMD, "hhhhih" {
        /// C++: `postofficeServicePacketVersion`.
        pub postoffice_service_packet_version: i16,
        /// C++: `economyCommonPacketVersion`.
        pub economy_common_packet_version: i16,
        /// C++: `wid`.
        pub wid: i16,
        /// C++: `ipAddress`.
        pub ip_address: i32,
        /// C++: `portNo`.
        pub port_no: i16,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceHelloReq` (send).
    pub struct PostOfficeServiceHelloOk: "PostOfficeService_HelloOkCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceHelloReq` (send).
    pub struct PostOfficeServiceHelloFail: "PostOfficeService_HelloFailCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_HELLO_FAIL_CMD, "hh" {
        /// C++: `failReason`.
        pub fail_reason: PostOfficeServiceFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceRetrieveCharacterInfoReq` (read).
    pub struct PostOfficeServiceRetrieveCharacterInfoReq<'a>: "PostOfficeService_RetrieveCharacterInfoReqCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_RETRIEVE_CHARACTER_INFO_REQ_CMD, "hqhs" {
        /// C++: `request._gameTid`.
        pub game_tid: i64,
        /// C++: `request._targetWid`.
        pub target_wid: i16,
        /// C++: `request._targetCharacterName`.
        pub target_character_name: WStr<'a> [max 32],
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/RetrieveCharacterInfoRelay.cpp`, `RetrieveCharacterInfoRelayContext::ComposeResponsePacket` (send).
    pub struct PostOfficeServiceRetrieveCharacterInfoOk: "PostOfficeService_RetrieveCharacterInfoOkCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_RETRIEVE_CHARACTER_INFO_OK_CMD, "hqq" {
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
        /// C++: `_response._resultPcId`.
        pub result_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/RetrieveCharacterInfoRelay.cpp`, `RetrieveCharacterInfoRelayContext::ComposeResponsePacket` (send).
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceRetrieveCharacterInfoReq` (send).
    pub struct PostOfficeServiceRetrieveCharacterInfoFail: "PostOfficeService_RetrieveCharacterInfoFailCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_RETRIEVE_CHARACTER_INFO_FAIL_CMD, "hqE" {
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
        /// C++: `failReason`.
        pub fail_reason: PostOfficeServiceFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceCheckPostCapacityReq` (read).
    pub struct PostOfficeServiceCheckPostCapacityReq: "PostOfficeService_CheckPostCapacityReqCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_CHECK_POST_CAPACITY_REQ_CMD, "hqhq" {
        /// C++: `request._gameTid`.
        pub game_tid: i64,
        /// C++: `request._targetWid`.
        pub target_wid: i16,
        /// C++: `request._targetPcId`.
        pub target_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CheckPostCapacityRelay.cpp`, `CheckPostCapacityRelayContext::ComposeResponsePacket` (send).
    pub struct PostOfficeServiceCheckPostCapacityOk: "PostOfficeService_CheckPostCapacityOkCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_CHECK_POST_CAPACITY_OK_CMD, "hq" {
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CheckPostCapacityRelay.cpp`, `CheckPostCapacityRelayContext::ComposeResponsePacket` (send).
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceCheckPostCapacityReq` (send).
    pub struct PostOfficeServiceCheckPostCapacityFail: "PostOfficeService_CheckPostCapacityFailCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_CHECK_POST_CAPACITY_FAIL_CMD, "hqE" {
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
        /// C++: `failReason`.
        pub fail_reason: PostOfficeServiceFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceRegisterPostReq` (send).
    pub struct PostOfficeServiceRegisterPostOk: "PostOfficeService_RegisterPostOkCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_REGISTER_POST_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `postInfo._postId`.
        pub post_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeServiceRegisterPostReq` (send).
    pub struct PostOfficeServiceRegisterPostFail: "PostOfficeService_RegisterPostFailCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_REGISTER_POST_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: PostOfficeServiceFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, w};

    #[test]
    fn post_office_service_hello_req_bytes() {
        check(
            command_name,
            &PostOfficeServiceHelloReq {
                postoffice_service_packet_version: 0x0A09,
                economy_common_packet_version: 0x1211,
                wid: 0x1A19,
                ip_address: 0x24232221,
                port_no: 0x2A29,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x21, 0x22, 0x23, 0x24, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn post_office_service_hello_ok_bytes() {
        check(command_name, &PostOfficeServiceHelloOk {}, &[]);
    }

    #[test]
    fn post_office_service_hello_fail_bytes() {
        check(
            command_name,
            &PostOfficeServiceHelloFail {
                fail_reason: PostOfficeServiceFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn post_office_service_retrieve_character_info_req_bytes() {
        check(
            command_name,
            &PostOfficeServiceRetrieveCharacterInfoReq {
                game_tid: 0x100F0E0D0C0B0A09,
                target_wid: 0x1211,
                target_character_name: w(b"D\0z\0"),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x02, 0x00, 0x44, 0x00, 0x7A,
                0x00,
            ],
        );
    }

    #[test]
    fn post_office_service_retrieve_character_info_ok_bytes() {
        check(
            command_name,
            &PostOfficeServiceRetrieveCharacterInfoOk {
                game_tid: 0x100F0E0D0C0B0A09,
                result_pc_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn post_office_service_retrieve_character_info_fail_bytes() {
        check(
            command_name,
            &PostOfficeServiceRetrieveCharacterInfoFail {
                game_tid: 0x100F0E0D0C0B0A09,
                fail_reason: PostOfficeServiceFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn post_office_service_check_post_capacity_req_bytes() {
        check(
            command_name,
            &PostOfficeServiceCheckPostCapacityReq {
                game_tid: 0x100F0E0D0C0B0A09,
                target_wid: 0x1211,
                target_pc_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D,
                0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn post_office_service_check_post_capacity_ok_bytes() {
        check(
            command_name,
            &PostOfficeServiceCheckPostCapacityOk {
                game_tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn post_office_service_check_post_capacity_fail_bytes() {
        check(
            command_name,
            &PostOfficeServiceCheckPostCapacityFail {
                game_tid: 0x100F0E0D0C0B0A09,
                fail_reason: PostOfficeServiceFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn post_office_service_register_post_ok_bytes() {
        check(
            command_name,
            &PostOfficeServiceRegisterPostOk {
                tid: 0x100F0E0D0C0B0A09,
                post_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn post_office_service_register_post_fail_bytes() {
        check(
            command_name,
            &PostOfficeServiceRegisterPostFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: PostOfficeServiceFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }
}
