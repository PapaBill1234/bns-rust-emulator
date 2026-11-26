//! Packets between a daemon (CacheD, an economy daemon) and CacheGate.
//!
//! Source: bns-lift `src/Server/Packet/CacheGatePacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

use crate::field::Rest;

packet! {
    /// Site: `Economy/CacheGate/CacheGateSessionHandler.cpp`, `HandleCacheGateHello` (read).
    /// Site: `Economy/CacheGate/CacheDChannel.cpp`, `CacheDChannel::onConnect` (send: 4, 10, `cached->_id`).
    /// Site: `Economy/PostOfficeDaemon/CacheGateChannel.cpp`, `CacheGateSessionHandler::OnConnect` (send: 4, 10, `serviceWid`).
    pub struct CacheGateHello: "CacheGate_HelloCmd"
        = CacheGatePacketCommand::CACHE_GATE_HELLO_CMD, "hhhh" {
        /// C++: `packetVersion`.
        pub packet_version: i16,
        /// C++: `economyPacketVersion`.
        pub economy_packet_version: i16,
        /// C++: `wid`.
        pub wid: i16,
    }
}

packet! {
    /// Site: `Economy/CacheGate/CacheGateSessionHandler.cpp`, `HandleCacheGateHello` (send).
    pub struct CacheGateHelloOk: "CacheGate_HelloOkCmd"
        = CacheGatePacketCommand::CACHE_GATE_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `Economy/CacheGate/CacheGateSessionHandler.cpp`, `HandleCacheGateHello` (send).
    /// Site: `Economy/PostOfficeDaemon/CacheGatePacketHandler.cpp`, `HandleCacheGateHelloFail` (read).
    ///
    /// Three of the four C++ send sites in `HandleCacheGateHello` give no reason argument. The C++ sends 2 bytes that are not defined. A core must give a reason. // ❓
    pub struct CacheGateHelloFail: "CacheGate_HelloFailCmd"
        = CacheGatePacketCommand::CACHE_GATE_HELLO_FAIL_CMD, "hE" {
        /// C++: `failReason`.
        pub fail_reason: CacheGateFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheGateChannel.cpp`, `CacheGateChannel::composeRelayHeader` (send).
    /// Site: `Economy/PostOfficeDaemon/CacheGatePacketHandler.cpp`, `HandleCacheGateRelay` (read).
    /// Site: `Economy/CacheGate/CacheGateSessionHandler.cpp` (read, then send to the other side).
    ///
    /// PDB: `RelayHeader` for the first five fields. `*` is not a C++ format character: it is the rest of the body. `hint` is the economy command id at the PostOfficeDaemon send sites.
    pub struct CacheGateRelay<'a>: "CacheGate_RelayCmd"
        = CacheGatePacketCommand::CACHE_GATE_RELAY_CMD, "hhhqhq*" {
        /// C++: `relayHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `relayHeader._toWid`.
        pub to_wid: i16,
        /// C++: `relayHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `relayHeader._hint`.
        pub hint: i16,
        /// C++: `relayHeader._reserved`.
        pub reserved: i64,
        /// C++: `payload`.
        pub payload: Rest<'a>,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheGatePacketHandler.cpp`, `HandleCacheGateRelayFail` (read).
    /// Site: `Economy/CacheGate/CacheGateSessionHandler.cpp` (send with `Packet::Add`).
    pub struct CacheGateRelayFail: "CacheGate_RelayFailCmd"
        = CacheGatePacketCommand::CACHE_GATE_RELAY_FAIL_CMD, "hhhqhqE" {
        /// C++: `relayHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `relayHeader._toWid`.
        pub to_wid: i16,
        /// C++: `relayHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `relayHeader._hint`.
        pub hint: i16,
        /// C++: `relayHeader._reserved`.
        pub reserved: i64,
        /// C++: `relayFailReason`.
        pub relay_fail_reason: CacheGateFailReason,
    }
}

packet! {
    /// Site: `Economy/PostOfficeDaemon/CacheGatePacketHandler.cpp`, `HandleCacheGateRelayInvalid` (read).
    pub struct CacheGateRelayInvalid: "CacheGate_RelayInvalidCmd"
        = CacheGatePacketCommand::CACHE_GATE_RELAY_INVALID_CMD, "hhhqhqhh" {
        /// C++: `relayHeader._fromWid`.
        pub from_wid: i16,
        /// C++: `relayHeader._toWid`.
        pub to_wid: i16,
        /// C++: `relayHeader._relayTid`.
        pub relay_tid: i64,
        /// C++: `relayHeader._hint`.
        pub hint: i16,
        /// C++: `relayHeader._reserved`.
        pub reserved: i64,
        /// C++: `toWid`.
        pub invalid_to_wid: i16,
        /// C++: `relayInvalidReason`.
        pub relay_invalid_reason: i16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    #[test]
    fn cache_gate_hello_bytes() {
        check(
            command_name,
            &CacheGateHello {
                packet_version: 0x0A09,
                economy_packet_version: 0x1211,
                wid: 0x1A19,
            },
            &[0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A],
        );
    }

    #[test]
    fn cache_gate_hello_ok_bytes() {
        check(command_name, &CacheGateHelloOk {}, &[]);
    }

    #[test]
    fn cache_gate_hello_fail_bytes() {
        check(
            command_name,
            &CacheGateHelloFail {
                fail_reason: CacheGateFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn cache_gate_relay_bytes() {
        check(
            command_name,
            &CacheGateRelay {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                hint: 0x2221,
                reserved: 0x302F2E2D2C2B2A29,
                payload: Rest(&[0xE6, 0x09]),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0xE6, 0x09,
            ],
        );
    }

    #[test]
    fn cache_gate_relay_fail_bytes() {
        check(
            command_name,
            &CacheGateRelayFail {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                hint: 0x2221,
                reserved: 0x302F2E2D2C2B2A29,
                relay_fail_reason: CacheGateFailReason(0x3231),
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32,
            ],
        );
    }

    #[test]
    fn cache_gate_relay_invalid_bytes() {
        check(
            command_name,
            &CacheGateRelayInvalid {
                from_wid: 0x0A09,
                to_wid: 0x1211,
                relay_tid: 0x201F1E1D1C1B1A19,
                hint: 0x2221,
                reserved: 0x302F2E2D2C2B2A29,
                invalid_to_wid: 0x3231,
                relay_invalid_reason: 0x3A39,
            },
            &[
                0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x29,
                0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x39, 0x3A,
            ],
        );
    }
}
