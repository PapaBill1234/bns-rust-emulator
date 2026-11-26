//! Packets between a daemon (a game world) and SmartCouponDaemon.
//!
//! Source: bns-lift `src/Server/Packet/SmartCouponPacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_HelloReq` (read).
    pub struct SmartCouponHelloReq: "SmartCoupon_HelloReqCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_HELLO_REQ_CMD, "hhQhh" {
        /// C++: `packetVersion`.
        pub packet_version: i16,
        /// C++: `daemonType`.
        pub daemon_type: u8,
        /// C++: `worldId`.
        pub world_id: i16,
        /// C++: `internalPort` (`unsigned short`, `DaemonPacketHandler.cpp` line 74).
        pub internal_port: u16,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_HelloReq` (send).
    pub struct SmartCouponHelloOk: "SmartCoupon_HelloOkCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_HelloReq` (send).
    ///
    /// The C++ sends a constant of `SmartCouponFailReason` with the format `h`.
    pub struct SmartCouponHelloFail: "SmartCoupon_HelloFailCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_HELLO_FAIL_CMD, "hh" {
        /// C++: `reason`.
        pub reason: SmartCouponFailReason,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByCharacterReq` (read).
    pub struct SmartCouponGameEventByCharacterReq: "SmartCoupon_GameEventByCharacterReqCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_CHARACTER_REQ_CMD, "hqiohq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `event->_gameEventId`.
        pub game_event_id: i32,
        /// C++: `event->_gameAccountId`.
        pub game_account_id: [u8; 16],
        /// C++: `event->_wid`.
        pub wid: i16,
        /// C++: `event->_pcdbid`.
        pub pcdbid: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByCharacterReq` (send).
    pub struct SmartCouponGameEventByCharacterOk: "SmartCoupon_GameEventByCharacterOkCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_CHARACTER_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `event->_gameEventLogId`.
        pub game_event_log_id: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByCharacterReq` (send).
    pub struct SmartCouponGameEventByCharacterFail: "SmartCoupon_GameEventByCharacterFailCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_CHARACTER_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: SmartCouponFailReason,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByAccountReq` (read).
    pub struct SmartCouponGameEventByAccountReq: "SmartCoupon_GameEventByAccountReqCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_ACCOUNT_REQ_CMD, "hqio" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `event->_gameEventId`.
        pub game_event_id: i32,
        /// C++: `event->_gameAccountId`.
        pub game_account_id: [u8; 16],
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByAccountReq` (send).
    pub struct SmartCouponGameEventByAccountOk: "SmartCoupon_GameEventByAccountOkCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_ACCOUNT_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `event->_gameEventLogId`.
        pub game_event_log_id: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByAccountReq` (send).
    pub struct SmartCouponGameEventByAccountFail: "SmartCoupon_GameEventByAccountFailCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_ACCOUNT_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: SmartCouponFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    #[test]
    fn smart_coupon_hello_req_bytes() {
        check(
            command_name,
            &SmartCouponHelloReq {
                packet_version: 0x0A09,
                daemon_type: 0x11,
                world_id: 0x1A19,
                internal_port: 0x2221,
            },
            &[0x09, 0x0A, 0x11, 0x19, 0x1A, 0x21, 0x22],
        );
    }

    #[test]
    fn smart_coupon_hello_ok_bytes() {
        check(command_name, &SmartCouponHelloOk {}, &[]);
    }

    #[test]
    fn smart_coupon_hello_fail_bytes() {
        check(
            command_name,
            &SmartCouponHelloFail {
                reason: SmartCouponFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_character_req_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByCharacterReq {
                tid: 0x100F0E0D0C0B0A09,
                game_event_id: 0x14131211,
                game_account_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                wid: 0x2221,
                pcdbid: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x21, 0x22,
                0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_character_ok_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByCharacterOk {
                tid: 0x100F0E0D0C0B0A09,
                game_event_log_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_character_fail_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByCharacterFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: SmartCouponFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_account_req_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByAccountReq {
                tid: 0x100F0E0D0C0B0A09,
                game_event_id: 0x14131211,
                game_account_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x19, 0x1A, 0x1B,
                0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_account_ok_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByAccountOk {
                tid: 0x100F0E0D0C0B0A09,
                game_event_log_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn smart_coupon_game_event_by_account_fail_bytes() {
        check(
            command_name,
            &SmartCouponGameEventByAccountFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: SmartCouponFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }
}
