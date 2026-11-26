//! Packets between a manager tool and SmartCouponDaemon.
//!
//! Source: bns-lift `src/Server/Packet/SmartCouponManagerPacketCommand.h`. Each packet gives its C++ format string and call site.

mod ids;

pub use ids::*;

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_HelloReq` (read).
    pub struct SmartCouponManagerHelloReq: "SmartCouponManager_HelloReqCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_HELLO_REQ_CMD, "hhh" {
        /// C++: `version`.
        pub version: i16,
        /// C++: `managerWid` (`unsigned short`, `ManagerPacketHandler.cpp` line 46).
        pub manager_wid: u16,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_HelloReq` (send).
    pub struct SmartCouponManagerHelloOk: "SmartCouponManager_HelloOkCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_HelloReq` (send).
    pub struct SmartCouponManagerHelloFail: "SmartCouponManager_HelloFailCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_HELLO_FAIL_CMD, "hh" {
        /// C++: `failReason`.
        pub fail_reason: SmartCouponManagerFailReason,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_RetryCouponPublicationReq` (read).
    pub struct SmartCouponManagerRetryCouponPublicationReq: "SmartCouponManager_RetryCouponPublicationReqCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_REQ_CMD, "hqoq" {
        /// C++: `event->_tid`.
        pub tid: i64,
        /// C++: `event->_gameAccountId`.
        pub game_account_id: [u8; 16],
        /// C++: `event->_publicationId`.
        pub publication_id: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerChannel.cpp`, `ManagerChannel::SendRetryCouponPublicationOk` (send).
    pub struct SmartCouponManagerRetryCouponPublicationOk: "SmartCouponManager_RetryCouponPublicationOkCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `acceptTid`.
        pub accept_tid: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerChannel.cpp`, `ManagerChannel::SendRetryCouponPublicationFail` (send).
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_RetryCouponPublicationReq` (send).
    pub struct SmartCouponManagerRetryCouponPublicationFail: "SmartCouponManager_RetryCouponPublicationFailCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_RETRY_COUPON_PUBLICATION_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: SmartCouponManagerFailReason,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_LoadRetryReadyGameEventLogListReq` (read).
    pub struct SmartCouponManagerLoadRetryReadyGameEventLogListReq: "SmartCouponManager_LoadRetryReadyGameEventLogListReqCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_REQ_CMD, "hq" {
        /// C++: `tid`.
        pub tid: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_LoadRetryReadyGameEventLogListReq` (send).
    pub struct SmartCouponManagerLoadRetryReadyGameEventLogListOk: "SmartCouponManager_LoadRetryReadyGameEventLogListOkCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: i64,
    }
}

packet! {
    /// Site: `SmartCouponDaemon/ManagerPacketHandler.cpp`, `HandleSmartCouponManager_LoadRetryReadyGameEventLogListReq` (send).
    pub struct SmartCouponManagerLoadRetryReadyGameEventLogListFail: "SmartCouponManager_LoadRetryReadyGameEventLogListFailCmd"
        = SmartCouponManagerPacketCommand::SMART_COUPON_MANAGER_LOAD_RETRY_READY_GAME_EVENT_LOG_LIST_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: SmartCouponManagerFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    #[test]
    fn smart_coupon_manager_hello_req_bytes() {
        check(
            command_name,
            &SmartCouponManagerHelloReq {
                version: 0x0A09,
                manager_wid: 0x1211,
            },
            &[0x09, 0x0A, 0x11, 0x12],
        );
    }

    #[test]
    fn smart_coupon_manager_hello_ok_bytes() {
        check(command_name, &SmartCouponManagerHelloOk {}, &[]);
    }

    #[test]
    fn smart_coupon_manager_hello_fail_bytes() {
        check(
            command_name,
            &SmartCouponManagerHelloFail {
                fail_reason: SmartCouponManagerFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn smart_coupon_manager_retry_coupon_publication_req_bytes() {
        check(
            command_name,
            &SmartCouponManagerRetryCouponPublicationReq {
                tid: 0x100F0E0D0C0B0A09,
                game_account_id: [
                    0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                    0x20,
                ],
                publication_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
                0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn smart_coupon_manager_retry_coupon_publication_ok_bytes() {
        check(
            command_name,
            &SmartCouponManagerRetryCouponPublicationOk {
                tid: 0x100F0E0D0C0B0A09,
                accept_tid: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn smart_coupon_manager_retry_coupon_publication_fail_bytes() {
        check(
            command_name,
            &SmartCouponManagerRetryCouponPublicationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: SmartCouponManagerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn smart_coupon_manager_load_retry_ready_game_event_log_list_req_bytes() {
        check(
            command_name,
            &SmartCouponManagerLoadRetryReadyGameEventLogListReq {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn smart_coupon_manager_load_retry_ready_game_event_log_list_ok_bytes() {
        check(
            command_name,
            &SmartCouponManagerLoadRetryReadyGameEventLogListOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn smart_coupon_manager_load_retry_ready_game_event_log_list_fail_bytes() {
        check(
            command_name,
            &SmartCouponManagerLoadRetryReadyGameEventLogListFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: SmartCouponManagerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }
}
