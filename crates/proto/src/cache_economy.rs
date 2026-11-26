//! Packets between an economy daemon and CacheD. They go through CacheGate.
//!
//! Source: bns-lift `src/Server/Packet/CacheEconomyPacketCommand.h`. Each packet gives its C++ format string and call site.
//!
//! Each packet is the `payload` of a `cache_gate::CacheGateRelay`: `[cmd][body]`. To read one, make a
//! `Reader` on the payload, read the command id (`u16`), then decode the packet type.
//! PDB: `EconomyHeader` for the first three fields of each packet.

mod ids;

pub use ids::*;

use contract::wire::WStr;

packet! {
    /// Site: `Economy/PostOfficeDaemon/PingRelay.cpp`, `PingRelayContext::ComposeRequestPacket` (send).
    pub struct CacheEconomyPingReq: "CacheEconomy_PingReqCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_PING_REQ_CMD, "hhhqq" {
        /// C++: `fromWid`.
        pub from_wid: i16,
        /// C++: `toWid`.
        pub to_wid: i16,
        /// C++: `relayTid`.
        pub relay_tid: i64,
        /// C++: `_request._pingSeq`.
        pub ping_seq: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyPingOk` (read).
    pub struct CacheEconomyPingOk: "CacheEconomy_PingOkCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_PING_OK_CMD, "hhhqq" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `response._pingSeq`.
        pub ping_seq: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyPingFail` (read).
    pub struct CacheEconomyPingFail: "CacheEconomy_PingFailCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_PING_FAIL_CMD, "hhhqqE" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `response._pingSeq`.
        pub ping_seq: i64,
        /// C++: `response._failReason`.
        pub fail_reason: CacheEconomyFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/RetrieveCharacterInfoRelay.cpp`, `RetrieveCharacterInfoRelayContext::ComposeRequestPacket` (send).
    pub struct CacheEconomyRetrieveCharacterInfoReq<'a>: "CacheEconomy_RetrieveCharacterInfoReqCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_REQ_CMD, "hhhqqs" {
        /// C++: `_economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `_economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `_economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
        /// C++: `targetCharacterName`.
        pub target_character_name: WStr<'a>,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyRetrieveCharacterInfoOk` (read).
    pub struct CacheEconomyRetrieveCharacterInfoOk: "CacheEconomy_RetrieveCharacterInfoOkCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_OK_CMD, "hhhqqq" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `gameTid`.
        pub game_tid: i64,
        /// C++: `response._resultPcId`.
        pub result_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyRetrieveCharacterInfoFail` (read).
    pub struct CacheEconomyRetrieveCharacterInfoFail: "CacheEconomy_RetrieveCharacterInfoFailCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_FAIL_CMD, "hhhqqE" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `gameTid`.
        pub game_tid: i64,
        /// C++: `response._failReason`.
        pub fail_reason: CacheEconomyFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CheckPostCapacityRelay.cpp`, `CheckPostCapacityRelayContext::ComposeRequestPacket` (send).
    pub struct CacheEconomyCheckPostCapacityReq: "CacheEconomy_CheckPostCapacityReqCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_CHECK_POST_CAPACITY_REQ_CMD, "hhhqqq" {
        /// C++: `_economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `_economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `_economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `_request._gameTid`.
        pub game_tid: i64,
        /// C++: `_request._targetPcId`.
        pub target_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyCheckPostCapacityOk` (read).
    pub struct CacheEconomyCheckPostCapacityOk: "CacheEconomy_CheckPostCapacityOkCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_CHECK_POST_CAPACITY_OK_CMD, "hhhqq" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `gameTid`.
        pub game_tid: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyCheckPostCapacityFail` (read).
    pub struct CacheEconomyCheckPostCapacityFail: "CacheEconomy_CheckPostCapacityFailCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_CHECK_POST_CAPACITY_FAIL_CMD, "hhhqqE" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `gameTid`.
        pub game_tid: i64,
        /// C++: `response._failReason`.
        pub fail_reason: CacheEconomyFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyDeliverPostOk` (read).
    pub struct CacheEconomyDeliverPostOk: "CacheEconomy_DeliverPostOkCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_DELIVER_POST_OK_CMD, "hhhq" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheEconomyPacketHandler.cpp`, `HandleCacheEconomyDeliverPostFail` (read).
    pub struct CacheEconomyDeliverPostFail: "CacheEconomy_DeliverPostFailCmd"
        = CacheEconomyPacketCommand::CACHE_ECONOMY_DELIVER_POST_FAIL_CMD, "hhhqE" {
        /// C++: `economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `response._failReason`.
        pub fail_reason: CacheEconomyFailReason,
    }
}

record! {
    /// `CacheEconomy_DeliverPostReqCmd` (0x413): the fields after the command id.
    /// Full C++ format of the fragment packet: `"hihhqhq"` + `"hhhqqQcqqoQhqosshqsssCQQqihqs;"`.
    /// Site: `Economy/PostOfficeDaemon/DeliverPostRelay.cpp`,
    /// `DeliverPostRelayContext::ComposeRequestPacket(FragmentPacket&)` (PostOfficeDaemon 0x10350)
    /// and `Economy/PostOfficeDaemon/PostContext.cpp`, `PostContext::ComposeDeliveryPacket` (send).
    ///
    /// The packet is in a `CacheGate_FragmentRelayCmd` fragment packet
    /// (`CacheGateChannel::SendFragmentRelayRequest`, PostOfficeDaemon 0x71e0).
    /// Compose order with `FragmentPacket::new(CacheGate_FragmentRelayCmd)`:
    ///
    /// 1. `compose(&cache_gate::OuterWorldDdataHeader { .. })`
    /// 2. `field(&CacheEconomyDeliverPostReq::CMD)`
    /// 3. `compose(&CacheEconomyDeliverPostReq { .. })`
    /// 4. `start_repeat()`
    /// 5. for each item: the free-size test of the send site, then `compose(&CacheEconomyDeliverPostItem { .. })`
    /// 6. `inc_repeat_count()`
    /// 7. `pop_repeat_count()`
    pub struct CacheEconomyDeliverPostReq<'a>: "hhqqQcqqoQhqosshqsss" {
        /// C++: `_economyHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `_economyHeader._toWid`.
        pub to_wid: i16,
        /// C++: `_economyHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `info._postId`.
        pub post_id: i64,
        /// C++: `info._postType`.
        pub post_type: u8,
        /// C++: `info._deliveryReason`.
        pub delivery_reason: u8,
        /// C++: `info._invoiceId`.
        pub invoice_id: i64,
        /// C++: `info._postHint`.
        pub post_hint: i64,
        /// C++: `info._reservedHint`.
        pub reserved_hint: [u8; 16],
        /// C++: `info._senderServiceType`.
        pub sender_service_type: u8,
        /// C++: `info._senderWid`.
        pub sender_wid: i16,
        /// C++: `info._senderPcId`.
        pub sender_pc_id: i64,
        /// C++: `info._senderAccountId`.
        pub sender_account_id: [u8; 16],
        /// C++: `info._senderWorldName` (buffer of 33 units).
        pub sender_world_name: WStr<'a> [max 32],
        /// C++: `info._senderName` (buffer of 33 units).
        pub sender_name: WStr<'a> [max 32],
        /// C++: `info._recipientWid`.
        pub recipient_wid: i16,
        /// C++: `info._recipientPcId`.
        pub recipient_pc_id: i64,
        /// C++: `info._recipientName` (buffer of 33 units).
        pub recipient_name: WStr<'a> [max 32],
        /// C++: `info._postTitle` (buffer of 65 units).
        pub post_title: WStr<'a> [max 64],
        /// C++: `info._postMessage` (buffer of 1025 units).
        pub post_message: WStr<'a> [max 1024],
    }
}

impl contract::wire::Command for CacheEconomyDeliverPostReq<'_> {
    const CMD: u16 = CacheEconomyPacketCommand::CACHE_ECONOMY_DELIVER_POST_REQ_CMD.0;
    const NAME: &'static str = "CacheEconomy_DeliverPostReqCmd";
}

record! {
    /// PDB: `AttachedItemContext` (PostOfficeDaemon). One item of the repeat in `CacheEconomyDeliverPostReq`.
    /// Site: `Economy/PostOfficeDaemon/PostContext.cpp`, `PostContext::ComposeDeliveryPacket` (send).
    ///
    /// The send site starts a new frame before an item when
    /// `FreeSize() <= 2 * (wcslen(itemXmlData) + 1) + 24`. The caller does this test.
    // LIFT: no PDB name for the wire record. The name is the packet name + `Item`.
    pub struct CacheEconomyDeliverPostItem<'a>: "QQqihqs" {
        /// C++: `item._itemType`.
        pub item_type: u8,
        /// C++: `item._itemCategory`.
        pub item_category: u8,
        /// C++: `item._itemInstanceId`.
        pub item_instance_id: i64,
        /// C++: `item._itemDataId`.
        pub item_data_id: i32,
        /// C++: `item._itemLevel`.
        pub item_level: i16,
        /// C++: `item._itemAmount`.
        pub item_amount: i64,
        /// C++: `item._itemXmlData` (buffer of 1025 units).
        pub item_xml_data: WStr<'a> [max 1024],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, w};

    #[test]
    fn cache_economy_ping_req_bytes() {
        check(
            command_name,
            &CacheEconomyPingReq {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                ping_seq: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn cache_economy_ping_ok_bytes() {
        check(
            command_name,
            &CacheEconomyPingOk {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                ping_seq: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn cache_economy_ping_fail_bytes() {
        check(
            command_name,
            &CacheEconomyPingFail {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                ping_seq: 0x2827262524232221,
                fail_reason: CacheEconomyFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn cache_economy_retrieve_character_info_req_bytes() {
        check(
            command_name,
            &CacheEconomyRetrieveCharacterInfoReq {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
                target_character_name: w(b"F\0z\0"),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x02, 0x00, 0x46, 0x00, 0x7A, 0x00,
            ],
        );
    }

    #[test]
    fn cache_economy_retrieve_character_info_ok_bytes() {
        check(
            command_name,
            &CacheEconomyRetrieveCharacterInfoOk {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
                result_pc_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn cache_economy_retrieve_character_info_fail_bytes() {
        check(
            command_name,
            &CacheEconomyRetrieveCharacterInfoFail {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
                fail_reason: CacheEconomyFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn cache_economy_check_post_capacity_req_bytes() {
        check(
            command_name,
            &CacheEconomyCheckPostCapacityReq {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
                target_pc_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn cache_economy_check_post_capacity_ok_bytes() {
        check(
            command_name,
            &CacheEconomyCheckPostCapacityOk {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn cache_economy_check_post_capacity_fail_bytes() {
        check(
            command_name,
            &CacheEconomyCheckPostCapacityFail {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                game_tid: 0x2827262524232221,
                fail_reason: CacheEconomyFailReason(0x2A29),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
                0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn cache_economy_deliver_post_ok_bytes() {
        check(
            command_name,
            &CacheEconomyDeliverPostOk {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn cache_economy_deliver_post_fail_bytes() {
        check(
            command_name,
            &CacheEconomyDeliverPostFail {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                fail_reason: CacheEconomyFailReason(0x2221),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    /// A CacheEconomy packet goes in the payload of a `CacheGateRelay`.
    #[test]
    fn cache_economy_ping_req_in_a_relay() {
        use contract::wire::{Command, Decode, Encode, Reader, Writer};

        use crate::cache_gate::CacheGateRelay;
        use crate::field::Rest;

        let ping = CacheEconomyPingReq {
            from_wid: 0x0B0A,
            to_wid: 0x0D0C,
            relay_tid: 7,
            ping_seq: 9,
        };
        // The payload: `[cmd][body]`.
        let mut payload = Vec::new();
        let mut w = Writer::new(&mut payload, 100);
        w.u16(CacheEconomyPingReq::CMD).unwrap();
        ping.encode(&mut w).unwrap();
        let relay = CacheGateRelay {
            from_wid: 0x0B0A,
            to_wid: 0x0D0C,
            relay_tid: 7,
            hint: 1031,
            reserved: 0,
            payload: Rest(&payload),
        };
        let mut body = Vec::new();
        relay.encode(&mut Writer::new(&mut body, 100)).unwrap();
        assert_eq!(body.len(), 22 + 2 + 20);

        let got = CacheGateRelay::decode(&mut Reader::new(&body)).unwrap();
        let mut r = Reader::new(got.payload.0);
        assert_eq!(r.u16().unwrap(), CacheEconomyPingReq::CMD);
        assert_eq!(CacheEconomyPingReq::decode(&mut r).unwrap(), ping);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn cache_economy_deliver_post_req_bytes() {
        use crate::testing::check_record;
        use contract::wire::Command;

        assert_eq!(
            command_name(CacheEconomyDeliverPostReq::CMD),
            Some(CacheEconomyDeliverPostReq::NAME)
        );
        let mut bytes = vec![0x01, 0x02, 0x03, 0x04];
        bytes.extend_from_slice(&[0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C]);
        bytes.extend_from_slice(&[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x21, 0x22]);
        bytes.extend_from_slice(&[0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A]);
        bytes.extend_from_slice(&[0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32]);
        bytes.extend_from_slice(&[0x33; 16]);
        bytes.extend_from_slice(&[0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B]);
        bytes.extend_from_slice(&[0x50; 16]);
        bytes.extend_from_slice(&[0x01, 0x00, 0x57, 0x00, 0x01, 0x00, 0x53, 0x00]);
        bytes.extend_from_slice(&[0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A]);
        bytes.extend_from_slice(&[
            0x01, 0x00, 0x52, 0x00, 0x01, 0x00, 0x54, 0x00, 0x01, 0x00, 0x4D, 0x00,
        ]);
        check_record(
            &CacheEconomyDeliverPostReq {
                from_wid: 0x0201,
                to_wid: 0x0403,
                relay_tid: 0x0C0B0A0908070605,
                post_id: 0x1817161514131211,
                post_type: 0x21,
                delivery_reason: 0x22,
                invoice_id: 0x2A29282726252423,
                post_hint: 0x3231302F2E2D2C2B,
                reserved_hint: [0x33; 16],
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
            },
            &bytes,
        );
    }

    #[test]
    fn cache_economy_deliver_post_item_bytes() {
        use crate::testing::check_record;

        check_record(
            &CacheEconomyDeliverPostItem {
                item_type: 0x71,
                item_category: 0x72,
                item_instance_id: 0x7A79787776757473,
                item_data_id: 0x7E7D7C7B,
                item_level: 0x0201,
                item_amount: 0x0A09080706050403,
                item_xml_data: w(b"X\0"),
            },
            &[
                0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x01,
                0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x01, 0x00, 0x58, 0x00,
            ],
        );
    }
}
