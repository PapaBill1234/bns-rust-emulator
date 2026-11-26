//! Byte-compare of the core-local packet types and the `proto` types.
//!
// LIFT: a test for the proto swap of integration wave 1. It goes away with `packets.rs`.

use contract::{Command, Decode, Encode, Reader, Writer};
use proto::smart_coupon as n;
use proto::smart_coupon_manager as m;
use shared::Id128;

use crate::packets as o;

fn bytes<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, 256)).unwrap();
    buf
}

/// Compares the command, the name and the bytes. Decodes in the two directions.
/// Each cut body must fail in the two decoders.
fn compare<O, N>(old: &O, new: &N)
where
    O: Command + Encode + for<'a> Decode<'a> + PartialEq + core::fmt::Debug,
    N: Command + Encode + for<'a> Decode<'a> + PartialEq + core::fmt::Debug,
{
    assert_eq!(O::CMD, N::CMD, "{}", O::NAME);
    assert_eq!(O::NAME, N::NAME);
    let old_bytes = bytes(old);
    let new_bytes = bytes(new);
    assert_eq!(old_bytes, new_bytes, "{}", O::NAME);
    assert_eq!(&N::decode(&mut Reader::new(&old_bytes)).unwrap(), new);
    assert_eq!(&O::decode(&mut Reader::new(&new_bytes)).unwrap(), old);
    for cut in 0..old_bytes.len() {
        let part = old_bytes.get(..cut).unwrap();
        assert!(
            O::decode(&mut Reader::new(part)).is_err(),
            "{} cut {cut}",
            O::NAME
        );
        assert!(
            N::decode(&mut Reader::new(part)).is_err(),
            "{} cut {cut}",
            O::NAME
        );
    }
}

const ACC: [u8; 16] = [
    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
];
const TID: i64 = 0x100F_0E0D_0C0B_0A09;
const LOG: i64 = -0x0102_0304_0506_0708;

#[test]
fn smart_coupon_packets_have_the_proto_bytes() {
    compare(
        &o::SmartCouponHelloReq {
            packet_version: 0x0A09,
            daemon_type: 0x11,
            world_id: -2,
            internal_port: 0xFEDC,
        },
        &n::SmartCouponHelloReq {
            packet_version: 0x0A09,
            daemon_type: 0x11,
            world_id: -2,
            internal_port: 0xFEDC,
        },
    );
    compare(&o::SmartCouponHelloOk {}, &n::SmartCouponHelloOk {});
    for reason in 0..=0x10u16 {
        compare(
            &o::SmartCouponHelloFail {
                reason: o::SmartCouponFailReason(reason),
            },
            &n::SmartCouponHelloFail {
                reason: n::SmartCouponFailReason(reason),
            },
        );
        compare(
            &o::SmartCouponGameEventByCharacterFail {
                tid: TID,
                reason: o::SmartCouponFailReason(reason),
            },
            &n::SmartCouponGameEventByCharacterFail {
                tid: TID,
                fail_reason: n::SmartCouponFailReason(reason),
            },
        );
        compare(
            &o::SmartCouponGameEventByAccountFail {
                tid: TID,
                reason: o::SmartCouponFailReason(reason),
            },
            &n::SmartCouponGameEventByAccountFail {
                tid: TID,
                fail_reason: n::SmartCouponFailReason(reason),
            },
        );
    }
    compare(
        &o::SmartCouponGameEventByCharacterReq {
            tid: TID,
            game_event_id: 0x1413_1211,
            game_account_id: Id128(ACC),
            wid: 0x2221,
            pcdbid: LOG,
        },
        &n::SmartCouponGameEventByCharacterReq {
            tid: TID,
            game_event_id: 0x1413_1211,
            game_account_id: ACC,
            wid: 0x2221,
            pcdbid: LOG,
        },
    );
    compare(
        &o::SmartCouponGameEventByCharacterOk {
            tid: TID,
            log_id: LOG,
        },
        &n::SmartCouponGameEventByCharacterOk {
            tid: TID,
            game_event_log_id: LOG,
        },
    );
    compare(
        &o::SmartCouponGameEventByAccountReq {
            tid: TID,
            game_event_id: -5,
            game_account_id: Id128(ACC),
        },
        &n::SmartCouponGameEventByAccountReq {
            tid: TID,
            game_event_id: -5,
            game_account_id: ACC,
        },
    );
    compare(
        &o::SmartCouponGameEventByAccountOk {
            tid: TID,
            log_id: LOG,
        },
        &n::SmartCouponGameEventByAccountOk {
            tid: TID,
            game_event_log_id: LOG,
        },
    );
}

#[test]
fn smart_coupon_manager_packets_have_the_proto_bytes() {
    compare(
        &o::SmartCouponManagerHelloReq {
            packet_version: 2,
            manager_wid: 0xFEDC,
        },
        &m::SmartCouponManagerHelloReq {
            version: 2,
            manager_wid: 0xFEDC,
        },
    );
    compare(&o::SmartCouponManagerHelloOk {}, &m::SmartCouponManagerHelloOk {});
    for reason in 0..=0xBu16 {
        compare(
            &o::SmartCouponManagerHelloFail {
                reason: o::SmartCouponManagerFailReason(reason),
            },
            &m::SmartCouponManagerHelloFail {
                fail_reason: m::SmartCouponManagerFailReason(reason),
            },
        );
        compare(
            &o::SmartCouponManagerRetryCouponPublicationFail {
                tid: TID,
                reason: o::SmartCouponManagerFailReason(reason),
            },
            &m::SmartCouponManagerRetryCouponPublicationFail {
                tid: TID,
                fail_reason: m::SmartCouponManagerFailReason(reason),
            },
        );
        compare(
            &o::SmartCouponManagerLoadRetryReadyGameEventLogListFail {
                tid: TID,
                reason: o::SmartCouponManagerFailReason(reason),
            },
            &m::SmartCouponManagerLoadRetryReadyGameEventLogListFail {
                tid: TID,
                fail_reason: m::SmartCouponManagerFailReason(reason),
            },
        );
    }
    compare(
        &o::SmartCouponManagerRetryCouponPublicationReq {
            tid: TID,
            game_account_id: Id128(ACC),
            publication_id: LOG,
        },
        &m::SmartCouponManagerRetryCouponPublicationReq {
            tid: TID,
            game_account_id: ACC,
            publication_id: LOG,
        },
    );
    compare(
        &o::SmartCouponManagerRetryCouponPublicationOk {
            tid: TID,
            accept_tid: LOG,
        },
        &m::SmartCouponManagerRetryCouponPublicationOk {
            tid: TID,
            accept_tid: LOG,
        },
    );
    compare(
        &o::SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid: TID },
        &m::SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid: TID },
    );
    compare(
        &o::SmartCouponManagerLoadRetryReadyGameEventLogListOk { tid: TID },
        &m::SmartCouponManagerLoadRetryReadyGameEventLogListOk { tid: TID },
    );
}

#[test]
fn fail_reason_constants_have_the_proto_values() {
    use n::SmartCouponFailReason as N;
    use o::SmartCouponFailReason as O;
    let pairs = [
        (O::SMARTCOUPON_NO_ERROR.0, N::SMARTCOUPON_NO_ERROR.0),
        (O::SMARTCOUPON_UNKNOWN_ERROR.0, N::SMARTCOUPON_UNKNOWN_ERROR.0),
        (O::SMARTCOUPON_SYSTEM_ERROR.0, N::SMARTCOUPON_SYSTEM_ERROR.0),
        (O::SMARTCOUPON_TIMEOUT.0, N::SMARTCOUPON_TIMEOUT.0),
        (O::SMARTCOUPON_NP_ERROR.0, N::SMARTCOUPON_NP_ERROR.0),
        (
            O::SMARTCOUPON_NP_NOT_AVAILABLE.0,
            N::SMARTCOUPON_NP_NOT_AVAILABLE.0,
        ),
        (O::SMARTCOUPON_DB_ERROR.0, N::SMARTCOUPON_DB_ERROR.0),
        (
            O::SMARTCOUPON_INVALID_PARAMETER.0,
            N::SMARTCOUPON_INVALID_PARAMETER.0,
        ),
        (
            O::SMARTCOUPON_SERVICE_NOT_AVAILABLE.0,
            N::SMARTCOUPON_SERVICE_NOT_AVAILABLE.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION.0,
            N::SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_NOT_CONFIGURED.0,
            N::SMARTCOUPON_HELLOFAIL_NOT_CONFIGURED.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH.0,
            N::SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_PORT_MISMATCH.0,
            N::SMARTCOUPON_HELLOFAIL_PORT_MISMATCH.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD.0,
            N::SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD.0,
        ),
        (
            O::SMARTCOUPON_HELLOFAIL_DAEMON_TYPE_MISMATCH.0,
            N::SMARTCOUPON_HELLOFAIL_DAEMON_TYPE_MISMATCH.0,
        ),
        (
            O::SMARTCOUPON_GAMEEVENTFAIL_FAIL.0,
            N::SMARTCOUPON_GAMEEVENTFAIL_FAIL.0,
        ),
    ];
    for (old, new) in pairs {
        assert_eq!(old, new);
    }
    use m::SmartCouponManagerFailReason as MN;
    use o::SmartCouponManagerFailReason as MO;
    let pairs = [
        (
            MO::SMARTCOUPONMANAGER_NO_ERROR.0,
            MN::SMARTCOUPONMANAGER_NO_ERROR.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_UNKNOWN_ERROR.0,
            MN::SMARTCOUPONMANAGER_UNKNOWN_ERROR.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_SYSTEM_ERROR.0,
            MN::SMARTCOUPONMANAGER_SYSTEM_ERROR.0,
        ),
        (MO::SMARTCOUPONMANAGER_TIMEOUT.0, MN::SMARTCOUPONMANAGER_TIMEOUT.0),
        (
            MO::SMARTCOUPONMANAGER_DB_ERROR.0,
            MN::SMARTCOUPONMANAGER_DB_ERROR.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_NP_NOT_AVAILABLE.0,
            MN::SMARTCOUPONMANAGER_NP_NOT_AVAILABLE.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_NP_ERROR.0,
            MN::SMARTCOUPONMANAGER_NP_ERROR.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_INVALID_PARAMETER.0,
            MN::SMARTCOUPONMANAGER_INVALID_PARAMETER.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ.0,
            MN::SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION.0,
            MN::SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION.0,
        ),
        (
            MO::SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID.0,
            MN::SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID.0,
        ),
    ];
    for (old, new) in pairs {
        assert_eq!(old, new);
    }
}
