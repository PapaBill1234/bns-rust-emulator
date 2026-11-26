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
}
