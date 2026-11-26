//! Byte compare of the old manager packets and the `proto::market_manager` packets.
//!
//! This file goes away when the core uses the `proto` types.

use contract::{Command, Encode, Writer};
use proto::market_manager as new;

use crate::market_dealer_define::{MarketManagerFailReason, MarketManagerPacketCommand};
use crate::packets as old;

fn bytes<P: Encode>(packet: &P) -> Vec<u8> {
    let mut body = Vec::new();
    packet.encode(&mut Writer::new(&mut body, 4096)).unwrap();
    body
}

fn same<A: Command + Encode, B: Command + Encode>(a: &A, b: &B) {
    assert_eq!(A::CMD, B::CMD, "{}", A::NAME);
    assert_eq!(A::NAME, B::NAME);
    assert_eq!(bytes(a), bytes(b), "{}", A::NAME);
}

const TID: u64 = 0xF0E0_D0C0_B0A0_9080;
const REASON: u16 = 0xFFF1;

#[test]
fn market_manager_hello_packets_equal() {
    same(
        &old::MarketManagerHelloReq {
            marketmanager_packet_version: 4,
            economy_common_packet_version: 10,
            manager_wid: 0xFF01,
        },
        &new::MarketManagerHelloReq {
            marketmanager_packet_version: 4,
            economy_common_packet_version: 10,
            manager_wid: 0xFF01_u16.cast_signed(),
        },
    );
    same(&old::MarketManagerHelloOk {}, &new::MarketManagerHelloOk {});
    same(
        &old::MarketManagerHelloFail { fail_reason: REASON },
        &new::MarketManagerHelloFail {
            fail_reason: new::MarketManagerFailReason(REASON),
        },
    );
}

#[test]
fn market_manager_suspend_sale_packets_equal() {
    same(
        &old::MarketManagerSuspendSaleReq {
            tid: TID,
            sale_id: -2,
            seller_pc_id: 3,
        },
        &new::MarketManagerSuspendSaleReq {
            tid: TID.cast_signed(),
            sale_id: -2,
            seller_pc_id: 3,
        },
    );
    same(
        &old::MarketManagerSuspendSaleFail {
            tid: TID,
            sale_id: -2,
            fail_reason: REASON,
        },
        &new::MarketManagerSuspendSaleFail {
            tid: TID.cast_signed(),
            sale_id: -2,
            fail_reason: new::MarketManagerFailReason(REASON),
        },
    );
}

/// The 3 packets of one job with the fields tid, delivery id, sale id and recipient PC id.
macro_rules! delivery_packets_equal {
    ($req:ident, $ok:ident, $fail:ident) => {
        same(
            &old::$req {
                tid: TID,
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
            },
            &new::$req {
                tid: TID.cast_signed(),
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
            },
        );
        same(
            &old::$ok {
                tid: TID,
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
            },
            &new::$ok {
                tid: TID.cast_signed(),
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
            },
        );
        same(
            &old::$fail {
                tid: TID,
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
                fail_reason: REASON,
            },
            &new::$fail {
                tid: TID.cast_signed(),
                delivery_id: -4,
                sale_id: 5,
                recipient_pc_id: 6,
                fail_reason: new::MarketManagerFailReason(REASON),
            },
        );
    };
}

#[test]
fn market_manager_retry_single_delivery_failure_packets_equal() {
    delivery_packets_equal!(
        MarketManagerRetrySingleDeliveryFailureReq,
        MarketManagerRetrySingleDeliveryFailureOk,
        MarketManagerRetrySingleDeliveryFailureFail
    );
}

#[test]
fn market_manager_update_status_to_report_failure_packets_equal() {
    delivery_packets_equal!(
        MarketManagerUpdateStatusToReportFailureReq,
        MarketManagerUpdateStatusToReportFailureOk,
        MarketManagerUpdateStatusToReportFailureFail
    );
}

#[test]
fn market_manager_retry_all_delivery_failure_packets_equal() {
    same(
        &old::MarketManagerRetryAllDeliveryFailureReq { tid: TID },
        &new::MarketManagerRetryAllDeliveryFailureReq {
            tid: TID.cast_signed(),
        },
    );
    same(
        &old::MarketManagerRetryAllDeliveryFailureOk { tid: TID },
        &new::MarketManagerRetryAllDeliveryFailureOk {
            tid: TID.cast_signed(),
        },
    );
    same(
        &old::MarketManagerRetryAllDeliveryFailureFail {
            tid: TID,
            fail_reason: REASON,
        },
        &new::MarketManagerRetryAllDeliveryFailureFail {
            tid: TID.cast_signed(),
            fail_reason: new::MarketManagerFailReason(REASON),
        },
    );
}

#[test]
fn market_manager_ids_and_fail_reasons_equal() {
    use MarketManagerFailReason as R;
    use new::MarketManagerFailReason as N;
    assert_eq!(
        MarketManagerPacketCommand::MARKETMANAGER_CMD_MAX.0,
        new::MarketManagerPacketCommand::MARKETMANAGER_CMD_MAX.0
    );
    assert_eq!(
        MarketManagerPacketCommand::MarketManager_SuspendSaleOkCmd.0,
        new::MarketManagerPacketCommand::MARKET_MANAGER_SUSPEND_SALE_OK_CMD.0
    );
    let pairs = [
        (R::MARKETMANAGER_NO_ERROR, N::MARKETMANAGER_NO_ERROR),
        (R::MARKETMANAGER_UNKNOWN_ERROR, N::MARKETMANAGER_UNKNOWN_ERROR),
        (R::MARKETMANAGER_SYSTEM_ERROR, N::MARKETMANAGER_SYSTEM_ERROR),
        (R::MARKETMANAGER_DB_ERROR, N::MARKETMANAGER_DB_ERROR),
        (
            R::MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION,
            N::MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION,
        ),
        (
            R::MARKETMANAGER_SUSPENDSALEFAIL_INVALID_PARAMETER,
            N::MARKETMANAGER_SUSPENDSALEFAIL_INVALID_PARAMETER,
        ),
        (
            R::MARKETMANAGER_SUSPENDSALEFAIL_NO_SUCH_SALE,
            N::MARKETMANAGER_SUSPENDSALEFAIL_NO_SUCH_SALE,
        ),
        (
            R::MARKETMANAGER_SUSPENDSALEFAIL_INVALID_SALE_STATUS,
            N::MARKETMANAGER_SUSPENDSALEFAIL_INVALID_SALE_STATUS,
        ),
        (
            R::MARKETMANAGER_SUSPENDSALEFAIL_PCID_IS_NOT_SAME,
            N::MARKETMANAGER_SUSPENDSALEFAIL_PCID_IS_NOT_SAME,
        ),
        (
            R::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER,
            N::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER,
        ),
        (
            R::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT,
            N::MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT,
        ),
        (
            R::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER,
            N::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER,
        ),
        (
            R::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS,
            N::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS,
        ),
        (
            R::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME,
            N::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME,
        ),
        (
            R::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME,
            N::MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME,
        ),
        (R::MARKETMANAGER_GLOBAL_MAX, N::MARKETMANAGER_GLOBAL_MAX),
    ];
    for (old_reason, new_reason) in pairs {
        assert_eq!(old_reason.0, new_reason.0);
    }
}
