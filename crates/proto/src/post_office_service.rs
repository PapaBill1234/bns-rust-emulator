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

fragment_head! {
    /// Full C++ format: `"hiqqQcqoQhqosshqsssCQQqihqs;"`.
    /// Site: `Economy/PostOfficeDaemon/WorldPacketHandler.cpp`, `HandlePostOfficeService_RegisterPostReq`
    /// (PostOfficeDaemon 0x20720, read).
    ///
    /// The format and the fields are those of `post_office::PostOfficeRegisterPostReq`
    /// (`AgentPacketHandler.cpp`). The command id is different.
    /// The items of the repeat are `post_office::PostOfficeAttachedItemInfo`.
    pub struct PostOfficeServiceRegisterPostReq<'a>: "PostOfficeService_RegisterPostReqCmd"
        = PostOfficeServicePacketCommand::POST_OFFICE_SERVICE_REGISTER_POST_REQ_CMD, "hiqqQcqoQhqosshqsss" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `postInfo._invoiceId`.
        pub invoice_id: i64,
        /// C++: `postInfo._postType`.
        pub post_type: u8,
        /// C++: `postInfo._deliveryReason`.
        pub delivery_reason: u8,
        /// C++: `postInfo._postHint`.
        pub post_hint: i64,
        /// C++: `postInfo._reservedHint`.
        pub reserved_hint: [u8; 16],
        /// C++: `postInfo._senderServiceType`.
        pub sender_service_type: u8,
        /// C++: `postInfo._senderWid`.
        pub sender_wid: i16,
        /// C++: `postInfo._senderPcId`.
        pub sender_pc_id: u64,
        /// C++: `postInfo._senderAccountId`.
        pub sender_account_id: [u8; 16],
        /// C++: `postInfo._senderWorldName` (buffer of 33 units).
        pub sender_world_name: WStr<'a> [max 32],
        /// C++: `postInfo._senderName` (buffer of 33 units).
        pub sender_name: WStr<'a> [max 32],
        /// C++: `postInfo._recipientWid`.
        pub recipient_wid: i16,
        /// C++: `postInfo._recipientPcId`.
        pub recipient_pc_id: u64,
        /// C++: `postInfo._recipientName` (buffer of 33 units).
        pub recipient_name: WStr<'a> [max 32],
        /// C++: `postInfo._postTitle` (buffer of 65 units).
        pub post_title: WStr<'a> [max 64],
        /// C++: `postInfo._postMessage` (buffer of 1025 units).
        pub post_message: WStr<'a> [max 1024],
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

    #[test]
    fn post_office_service_register_post_req_frame() {
        use crate::post_office::{PostOfficeAttachedItemInfo, PostOfficeRegisterPostReq};
        use crate::testing::check_fragment;
        use contract::wire::{Command, Decode, Reader};

        let head = PostOfficeServiceRegisterPostReq {
            tid: 0x0807060504030201,
            invoice_id: 0x1817161514131211,
            post_type: 0x21,
            delivery_reason: 0x22,
            post_hint: 0x2A29282726252423,
            reserved_hint: [0x30; 16],
            sender_service_type: 0x41,
            sender_wid: 0x4342,
            sender_pc_id: 0x4B4A494847464544,
            sender_account_id: [0x50; 16],
            sender_world_name: w(b"W\0"),
            sender_name: w(b"S\0"),
            recipient_wid: 0x6261,
            recipient_pc_id: 0x6A69686766656463,
            recipient_name: w(b"R\0"),
            post_title: w(b"T\0"),
            post_message: w(b"M\0"),
        };
        let item = PostOfficeAttachedItemInfo {
            item_type: 0x71,
            item_category: 0x72,
            item_instance_id: 0x7A79787776757473,
            item_data_id: 0x7E7D7C7B,
            item_level: 0x0201,
            item_amount: 0x0A09080706050403,
            item_xml_data: w(b"X\0"),
        };
        let mut frame = vec![0x0A, 0x00, 0x81, 0x00, 0x00, 0x00];
        frame.extend_from_slice(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]);
        frame.extend_from_slice(&[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x21, 0x22]);
        frame.extend_from_slice(&[0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A]);
        frame.extend_from_slice(&[0x30; 16]);
        frame.extend_from_slice(&[0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B]);
        frame.extend_from_slice(&[0x50; 16]);
        frame.extend_from_slice(&[0x01, 0x00, 0x57, 0x00, 0x01, 0x00, 0x53, 0x00]);
        frame.extend_from_slice(&[0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A]);
        frame.extend_from_slice(&[
            0x01, 0x00, 0x52, 0x00, 0x01, 0x00, 0x54, 0x00, 0x01, 0x00, 0x4D, 0x00,
        ]);
        frame.extend_from_slice(&[
            0x01, 0x00, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A,
        ]);
        frame.extend_from_slice(&[
            0x7B, 0x7C, 0x7D, 0x7E, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
        ]);
        frame.extend_from_slice(&[0x09, 0x0A, 0x01, 0x00, 0x58, 0x00]);
        check_fragment(
            command_name,
            PostOfficeServiceRegisterPostReq::CMD,
            PostOfficeServiceRegisterPostReq::NAME,
            "hiqqQcqoQhqosshqsssCQQqihqs;",
            |fp| {
                fp.compose(&head).unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&item).unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
            },
            &frame,
        );
        let mut r = Reader::new(&frame[6..]);
        assert_eq!(PostOfficeServiceRegisterPostReq::decode(&mut r).unwrap(), head);
        assert_eq!(crate::fragment::repeat_count(&mut r).unwrap(), 1);
        assert_eq!(PostOfficeAttachedItemInfo::decode(&mut r).unwrap(), item);
        assert_eq!(r.remaining(), 0);
        // The agent packet has the same payload.
        let agent = PostOfficeRegisterPostReq::decode(&mut Reader::new(&frame[6..])).unwrap();
        assert_eq!(agent.tid, head.tid);
        assert_eq!(agent.post_message, head.post_message);
    }
}
