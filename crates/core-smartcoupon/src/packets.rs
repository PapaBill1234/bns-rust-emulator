//! The packets of the two listeners.
//!
//! | Listener | C++ header | Peer |
//! | --- | --- | --- |
//! | daemon | `SmartCouponPacket.h` | a game daemon |
//! | manage | `SmartCouponManagerPacket.h` | the manager daemon |
//!
//! The two protocols use the same command numbers (1 to 9). The listener of
//! the session selects the protocol.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, Writer};
use shared::Id128;

/// PDB: `SMARTCOUPON_PACKET_VERSION`.
pub const SMARTCOUPON_PACKET_VERSION: i16 = 1;
/// PDB: `SMARTCOUPONMANAGER_PACKET_VERSION`.
pub const SMARTCOUPONMANAGER_PACKET_VERSION: i16 = 2;

/// One field of a packet.
// LIFT: helper for the `packet!` macro. No PDB source.
trait Field: Sized {
    fn put(self, w: &mut Writer<'_>) -> Result<(), EncodeError>;
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError>;
}

macro_rules! int_field {
    ($($t:ident),*) => {$(
        impl Field for $t {
            fn put(self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                w.$t(self).map(|_| ())
            }
            fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
                r.$t()
            }
        }
    )*};
}
int_field!(u8, i16, u16, i32, i64);

impl Field for Id128 {
    fn put(self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.bytes16(&self.0).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.bytes16().map(Id128)
    }
}

macro_rules! fail_reason {
    ($(#[$m:meta])* $name:ident { $($(#[$cm:meta])* $c:ident = $v:expr,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(pub u16);
        impl $name {
            $($(#[$cm])* pub const $c: Self = Self($v);)*
        }
        impl Field for $name {
            fn put(self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                w.u16(self.0).map(|_| ())
            }
            fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
                r.u16().map(Self)
            }
        }
    };
}

fail_reason! {
    /// PDB: `SmartCouponFailReason`.
    SmartCouponFailReason {
        /// No error.
        SMARTCOUPON_NO_ERROR = 0,
        /// An error with no other code.
        SMARTCOUPON_UNKNOWN_ERROR = 1,
        /// The daemon cannot do the request (bad packet, world not in the list).
        SMARTCOUPON_SYSTEM_ERROR = 2,
        /// A time limit ended.
        SMARTCOUPON_TIMEOUT = 3,
        /// The NP gateway gave an error.
        SMARTCOUPON_NP_ERROR = 4,
        /// There is no link to the NP gateway.
        SMARTCOUPON_NP_NOT_AVAILABLE = 5,
        /// A database call failed.
        SMARTCOUPON_DB_ERROR = 6,
        /// A field of the request is not correct.
        SMARTCOUPON_INVALID_PARAMETER = 7,
        /// The daemon did not start fully, or it is in cooldown.
        SMARTCOUPON_SERVICE_NOT_AVAILABLE = 8,
        /// The packet version of the peer is not correct.
        SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION = 9,
        /// Not used by the lifted code.
        SMARTCOUPON_HELLOFAIL_NOT_CONFIGURED = 0xA,
        /// The peer address is not the address in the daemon list.
        SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH = 0xB,
        /// Not used by the lifted code.
        SMARTCOUPON_HELLOFAIL_PORT_MISMATCH = 0xC,
        /// A session of this world exists.
        SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD = 0xD,
        /// Not used by the lifted code.
        SMARTCOUPON_HELLOFAIL_DAEMON_TYPE_MISMATCH = 0xE,
        /// Not used by the lifted code.
        SMARTCOUPON_GAMEEVENTFAIL_FAIL = 0xF,
    }
}

fail_reason! {
    /// PDB: `SmartCouponManagerFailReason`.
    SmartCouponManagerFailReason {
        /// No error.
        SMARTCOUPONMANAGER_NO_ERROR = 0,
        /// An error with no other code.
        SMARTCOUPONMANAGER_UNKNOWN_ERROR = 1,
        /// The daemon cannot do the request (bad packet, job start failure).
        SMARTCOUPONMANAGER_SYSTEM_ERROR = 2,
        /// A time limit ended.
        SMARTCOUPONMANAGER_TIMEOUT = 3,
        /// A database call failed.
        SMARTCOUPONMANAGER_DB_ERROR = 4,
        /// There is no link to the NP gateway.
        SMARTCOUPONMANAGER_NP_NOT_AVAILABLE = 5,
        /// The NP gateway gave an error.
        SMARTCOUPONMANAGER_NP_ERROR = 6,
        /// A field of the request is not correct.
        SMARTCOUPONMANAGER_INVALID_PARAMETER = 7,
        /// The session sent a hello before.
        SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ = 8,
        /// The packet version of the peer is not correct.
        SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION = 9,
        /// The database has no such publication.
        SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID = 0xA,
    }
}

macro_rules! packet {
    ($(#[$m:meta])* $name:ident = $cmd:expr, $pdb:literal { $($(#[$fm:meta])* $f:ident: $t:ty,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$fm])* pub $f: $t,)*
        }
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
        impl Encode for $name {
            fn encode(&self, _w: &mut Writer<'_>) -> Result<(), EncodeError> {
                $(Field::put(self.$f, _w)?;)*
                Ok(())
            }
        }
        impl<'a> Decode<'a> for $name {
            fn decode(_r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                Ok(Self { $($f: Field::get(_r)?,)* })
            }
        }
    };
}

packet! {
    /// PDB: `SmartCoupon_HelloReqCmd`. C++ format: `"hhQhh"` (cmd, packetVersion, daemonType, worldId, internalPort).
    SmartCouponHelloReq = 1, "SmartCoupon_HelloReqCmd" {
        /// The packet version of the peer.
        packet_version: i16,
        /// PDB: `SmartCouponDaemonType`, as the peer sent it.
        daemon_type: u8,
        /// The world of the game daemon.
        world_id: i16,
        /// The internal port of the game daemon.
        internal_port: u16,
    }
}

packet! {
    /// PDB: `SmartCoupon_HelloOkCmd`. C++ format: `"h"` (cmd).
    SmartCouponHelloOk = 2, "SmartCoupon_HelloOkCmd" {}
}

packet! {
    /// PDB: `SmartCoupon_HelloFailCmd`. C++ format: `"hh"` (cmd, failReason).
    SmartCouponHelloFail = 3, "SmartCoupon_HelloFailCmd" {
        /// The fail reason.
        reason: SmartCouponFailReason,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByCharacterReqCmd`. C++ format: `"hqiohq"`
    /// (cmd, tid, gameEventId, gameAccountId, wid, pcdbid).
    SmartCouponGameEventByCharacterReq = 4, "SmartCoupon_GameEventByCharacterReqCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The game event.
        game_event_id: i32,
        /// The account.
        game_account_id: Id128,
        /// The world of the character.
        wid: i16,
        /// The character.
        pcdbid: i64,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByCharacterOkCmd`. C++ format: `"hqq"` (cmd, tid, logId).
    SmartCouponGameEventByCharacterOk = 5, "SmartCoupon_GameEventByCharacterOkCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The id of the new game event log row.
        log_id: i64,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByCharacterFailCmd`. C++ format: `"hqE"` (cmd, tid, failReason).
    SmartCouponGameEventByCharacterFail = 6, "SmartCoupon_GameEventByCharacterFailCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The fail reason.
        reason: SmartCouponFailReason,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByAccountReqCmd`. C++ format: `"hqio"` (cmd, tid, gameEventId, gameAccountId).
    SmartCouponGameEventByAccountReq = 7, "SmartCoupon_GameEventByAccountReqCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The game event.
        game_event_id: i32,
        /// The account.
        game_account_id: Id128,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByAccountOkCmd`. C++ format: `"hqq"` (cmd, tid, logId).
    SmartCouponGameEventByAccountOk = 8, "SmartCoupon_GameEventByAccountOkCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The id of the new game event log row.
        log_id: i64,
    }
}

packet! {
    /// PDB: `SmartCoupon_GameEventByAccountFailCmd`. C++ format: `"hqE"` (cmd, tid, failReason).
    SmartCouponGameEventByAccountFail = 9, "SmartCoupon_GameEventByAccountFailCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The fail reason.
        reason: SmartCouponFailReason,
    }
}

packet! {
    /// PDB: `SmartCouponManager_HelloReqCmd`. C++ format: `"hhh"` (cmd, packetVersion, managerWid).
    SmartCouponManagerHelloReq = 1, "SmartCouponManager_HelloReqCmd" {
        /// The packet version of the peer.
        packet_version: i16,
        /// The world id of the manager daemon.
        manager_wid: u16,
    }
}

packet! {
    /// PDB: `SmartCouponManager_HelloOkCmd`. C++ format: `"h"` (cmd).
    SmartCouponManagerHelloOk = 2, "SmartCouponManager_HelloOkCmd" {}
}

packet! {
    /// PDB: `SmartCouponManager_HelloFailCmd`. C++ format: `"hh"` (cmd, failReason).
    SmartCouponManagerHelloFail = 3, "SmartCouponManager_HelloFailCmd" {
        /// The fail reason.
        reason: SmartCouponManagerFailReason,
    }
}

packet! {
    /// PDB: `SmartCouponManager_RetryCouponPublicationReqCmd`. C++ format: `"hqoq"`
    /// (cmd, tid, gameAccountId, publicationId).
    SmartCouponManagerRetryCouponPublicationReq = 4, "SmartCouponManager_RetryCouponPublicationReqCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The account.
        game_account_id: Id128,
        /// The coupon publication.
        publication_id: i64,
    }
}

packet! {
    /// PDB: `SmartCouponManager_RetryCouponPublicationOkCmd`. C++ format: `"hqq"` (cmd, tid, acceptTid).
    SmartCouponManagerRetryCouponPublicationOk = 5, "SmartCouponManager_RetryCouponPublicationOkCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The accept id from the NP gateway. 0 = none.
        accept_tid: i64,
    }
}

packet! {
    /// PDB: `SmartCouponManager_RetryCouponPublicationFailCmd`. C++ format: `"hqE"` (cmd, tid, failReason).
    SmartCouponManagerRetryCouponPublicationFail = 6, "SmartCouponManager_RetryCouponPublicationFailCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The fail reason.
        reason: SmartCouponManagerFailReason,
    }
}

packet! {
    /// PDB: `SmartCouponManager_LoadRetryReadyGameEventLogListReqCmd`. C++ format: `"hq"` (cmd, tid).
    SmartCouponManagerLoadRetryReadyGameEventLogListReq = 7, "SmartCouponManager_LoadRetryReadyGameEventLogListReqCmd" {
        /// The transaction id of the peer.
        tid: i64,
    }
}

packet! {
    /// PDB: `SmartCouponManager_LoadRetryReadyGameEventLogListOkCmd`. C++ format: `"hq"` (cmd, tid).
    SmartCouponManagerLoadRetryReadyGameEventLogListOk = 8, "SmartCouponManager_LoadRetryReadyGameEventLogListOkCmd" {
        /// The transaction id of the peer.
        tid: i64,
    }
}

packet! {
    /// PDB: `SmartCouponManager_LoadRetryReadyGameEventLogListFailCmd`. C++ format: `"hqE"` (cmd, tid, failReason).
    SmartCouponManagerLoadRetryReadyGameEventLogListFail = 9, "SmartCouponManager_LoadRetryReadyGameEventLogListFailCmd" {
        /// The transaction id of the peer.
        tid: i64,
        /// The fail reason.
        reason: SmartCouponManagerFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes<P: Encode>(p: &P) -> Vec<u8> {
        let mut buf = Vec::new();
        p.encode(&mut Writer::new(&mut buf, 256)).unwrap();
        buf
    }

    #[test]
    fn smart_coupon_hello_req_layout() {
        let p = SmartCouponHelloReq {
            packet_version: 1,
            daemon_type: 1,
            world_id: 0x0102,
            internal_port: 0x5678,
        };
        let b = bytes(&p);
        assert_eq!(b, [1, 0, 1, 2, 1, 0x78, 0x56]);
        assert_eq!(SmartCouponHelloReq::decode(&mut Reader::new(&b)).unwrap(), p);
    }

    #[test]
    fn smart_coupon_game_event_by_character_req_layout() {
        let p = SmartCouponGameEventByCharacterReq {
            tid: 1,
            game_event_id: 2,
            game_account_id: Id128([9; 16]),
            wid: 3,
            pcdbid: 4,
        };
        let b = bytes(&p);
        assert_eq!(b.len(), 8 + 4 + 16 + 2 + 8);
        assert_eq!(&b[12..28], &[9; 16]);
        assert_eq!(
            SmartCouponGameEventByCharacterReq::decode(&mut Reader::new(&b)).unwrap(),
            p
        );
    }

    #[test]
    fn smart_coupon_game_event_by_character_req_truncated() {
        assert!(SmartCouponGameEventByCharacterReq::decode(&mut Reader::new(&[0; 37])).is_err());
    }

    #[test]
    fn smart_coupon_manager_retry_coupon_publication_fail_layout() {
        let p = SmartCouponManagerRetryCouponPublicationFail {
            tid: -1,
            reason: SmartCouponManagerFailReason::SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID,
        };
        let b = bytes(&p);
        assert_eq!(b, [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x0A, 0]);
    }

    #[test]
    fn command_numbers_match_the_headers() {
        assert_eq!(SmartCouponHelloOk::CMD, 2);
        assert_eq!(SmartCouponHelloFail::CMD, 3);
        assert_eq!(SmartCouponGameEventByCharacterOk::CMD, 5);
        assert_eq!(SmartCouponGameEventByCharacterFail::CMD, 6);
        assert_eq!(SmartCouponGameEventByAccountReq::CMD, 7);
        assert_eq!(SmartCouponGameEventByAccountOk::CMD, 8);
        assert_eq!(SmartCouponGameEventByAccountFail::CMD, 9);
        assert_eq!(SmartCouponManagerHelloReq::CMD, 1);
        assert_eq!(SmartCouponManagerRetryCouponPublicationOk::CMD, 5);
        assert_eq!(SmartCouponManagerLoadRetryReadyGameEventLogListFail::CMD, 9);
    }
}
