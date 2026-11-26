//! Packets between an agent (LobbyDaemon, MarketDealerDaemon) and PostOfficeDaemon.
//!
//! Source: bns-lift `src/Server/Packet/PostOfficePacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

use contract::wire::WStr;

packet! {
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeHelloReq` (read).
    /// Site: `LobbyDaemon/PostOfficeChannel.cpp`, `PostOfficeChannel::SendHelloReq` (send: 15, 0, 10, the world id, 0).
    pub struct PostOfficeHelloReq: "PostOffice_HelloReqCmd"
        = PostOfficePacketCommand::POST_OFFICE_HELLO_REQ_CMD, "hhhhhQ" {
        /// C++: `postofficePacketVersion`.
        pub postoffice_packet_version: i16,
        /// C++: `postofficeAgentPacketVersion`.
        pub postoffice_agent_packet_version: i16,
        /// C++: `economyCommonPacketVersion`.
        pub economy_common_packet_version: i16,
        /// C++: `agentWid`.
        pub agent_wid: i16,
        /// C++: `connectionType`.
        pub connection_type: u8,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeHelloReq` (send).
    pub struct PostOfficeHelloOk: "PostOffice_HelloOkCmd"
        = PostOfficePacketCommand::POST_OFFICE_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeHelloReq` (send).
    pub struct PostOfficeHelloFail: "PostOffice_HelloFailCmd"
        = PostOfficePacketCommand::POST_OFFICE_HELLO_FAIL_CMD, "hh" {
        /// C++: `failReason`.
        pub fail_reason: PostOfficeFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeRegisterPostReq` (send).
    pub struct PostOfficeRegisterPostOk: "PostOffice_RegisterPostOkCmd"
        = PostOfficePacketCommand::POST_OFFICE_REGISTER_POST_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `postInfo._postId`.
        pub post_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeRegisterPostReq` (send).
    pub struct PostOfficeRegisterPostFail: "PostOffice_RegisterPostFailCmd"
        = PostOfficePacketCommand::POST_OFFICE_REGISTER_POST_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `postInfo._postId`.
        pub post_id: i64,
        /// C++: `failReason`.
        pub fail_reason: PostOfficeFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqqQcqoQhqosshqsssCQQqihqs;"`.
    /// Site: `LobbyDaemon/PostOfficeChannel.cpp`, `PostOfficeChannel::SendRegisterPostReq` (send).
    /// Site: `Economy/PostOfficeDaemon/AgentPacketHandler.cpp`, `HandlePostOfficeRegisterPostReq` (read).
    ///
    /// The field names come from the read site (`PostInfo`).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&PostOfficeRegisterPostReq { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&PostOfficeAttachedItemInfo { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct PostOfficeRegisterPostReq<'a>: "PostOffice_RegisterPostReqCmd"
        = PostOfficePacketCommand::POST_OFFICE_REGISTER_POST_REQ_CMD, "hiqqQcqoQhqosshqsss" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `postInfo._invoiceId`.
        pub invoice_id: i64,
        // ❓ The two sites disagree. The read site reads `_postType`, then `_deliveryReason`.
        // The send site gives `deliveryReason`, then `postType`. This type uses the read site.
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

record! {
    /// PDB: `PostOfficeAttachedItemInfo` (send side), `AttachedItemInfo` (read side).
    /// One item of the repeat in `PostOfficeRegisterPostReq`.
    ///
    /// The send site starts a new frame when fewer than 0x18 bytes are free.
    pub struct PostOfficeAttachedItemInfo<'a>: "QQqihqs" {
        /// C++: `itemInfo._itemType`.
        pub item_type: u8 [reserve 0x18],
        /// C++: `itemInfo._itemCategory`.
        pub item_category: u8,
        /// C++: `itemInfo._itemInstanceId`.
        pub item_instance_id: u64,
        /// C++: `itemInfo._itemDataId`.
        pub item_data_id: i32,
        /// C++: `itemInfo._itemLevel`.
        pub item_level: i16,
        /// C++: `itemInfo._itemAmount`.
        pub item_amount: i64,
        /// C++: `itemInfo._itemXmlData` (buffer of 1025 units).
        pub item_xml_data: WStr<'a> [max 1024],
    }
}

#[cfg(test)]
mod tests {
    use contract::wire::{Command, Decode, Reader};

    use super::*;
    use crate::testing::{check, check_fragment, w};

    #[test]
    fn post_office_hello_req_bytes() {
        check(
            command_name,
            &PostOfficeHelloReq {
                postoffice_packet_version: 0x0A09,
                postoffice_agent_packet_version: 0x1211,
                economy_common_packet_version: 0x1A19,
                agent_wid: 0x2221,
                connection_type: 0x29,
            },
            &[0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x21, 0x22, 0x29],
        );
    }

    #[test]
    fn post_office_hello_ok_bytes() {
        check(command_name, &PostOfficeHelloOk {}, &[]);
    }

    #[test]
    fn post_office_hello_fail_bytes() {
        check(
            command_name,
            &PostOfficeHelloFail {
                fail_reason: PostOfficeFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn post_office_register_post_ok_bytes() {
        check(
            command_name,
            &PostOfficeRegisterPostOk {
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
    fn post_office_register_post_fail_bytes() {
        check(
            command_name,
            &PostOfficeRegisterPostFail {
                tid: 0x100F0E0D0C0B0A09,
                post_id: 0x1817161514131211,
                fail_reason: PostOfficeFailReason(0x1A19),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A,
            ],
        );
    }
    #[test]
    fn post_office_register_post_req_frame() {
        let head = PostOfficeRegisterPostReq {
            tid: 0x0807060504030201,
            invoice_id: 0x1817161514131211,
            post_type: 0x21,
            delivery_reason: 0x22,
            post_hint: 0x2A29282726252423,
            reserved_hint: [
                0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E,
                0x3F,
            ],
            sender_service_type: 0x41,
            sender_wid: 0x4342,
            sender_pc_id: 0x4B4A494847464544,
            sender_account_id: [
                0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E,
                0x5F,
            ],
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
        let frame = [
            0x04, 0x00, 0x81, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x11, 0x12,
            0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F,
            0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x50, 0x51, 0x52, 0x53, 0x54,
            0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x01, 0x00, 0x57, 0x00, 0x01,
            0x00, 0x53, 0x00, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x01, 0x00, 0x52,
            0x00, 0x01, 0x00, 0x54, 0x00, 0x01, 0x00, 0x4D, 0x00, 0x01, 0x00, 0x71, 0x72, 0x73, 0x74, 0x75,
            0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
            0x08, 0x09, 0x0A, 0x01, 0x00, 0x58, 0x00,
        ];
        check_fragment(
            command_name,
            PostOfficeRegisterPostReq::CMD,
            PostOfficeRegisterPostReq::NAME,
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
        // Decode: the head, the count, then each item.
        let mut r = Reader::new(&frame[6..]);
        assert_eq!(PostOfficeRegisterPostReq::decode(&mut r).unwrap(), head);
        assert_eq!(crate::fragment::repeat_count(&mut r).unwrap(), 1);
        assert_eq!(PostOfficeAttachedItemInfo::decode(&mut r).unwrap(), item);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn post_office_register_post_req_rejects_a_long_name() {
        // 61 bytes of fixed fields, then `senderWorldName` with 33 units.
        let mut bytes = vec![0u8; 61];
        bytes.extend_from_slice(&33i16.to_le_bytes());
        bytes.extend_from_slice(&[0x6E, 0x00].repeat(33));
        assert!(PostOfficeRegisterPostReq::decode(&mut Reader::new(&bytes)).is_err());
    }
}
