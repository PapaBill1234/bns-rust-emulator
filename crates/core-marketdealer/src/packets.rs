//! The MarketDealerDaemon packets.
//!
//! LIFT: stand-in for `proto` until the step 3 merge. The lead replaces this
//! module with `pub(crate) use proto::...`. The types follow STYLE R1 and R7.
//! Source: the format strings in bns-lift
//! `src/Server/Economy/MarketDealerDaemon` (`Decompose` and `Send` calls).
//! The first `h` of each format is the command id; it is not a field.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, Writer};

use crate::market_dealer_define::{MarketDealerPacketCommand as Md, MarketManagerPacketCommand as Mm};

/// LIFT: no PDB name. Makes a packet type of fixed-size fields. The type of
/// each field is also the name of the `Reader` / `Writer` method.
macro_rules! scalar_packet {
    ($(#[$meta:meta])* $name:ident, $cmd:expr, $pdb:expr, { $($(#[$fmeta:meta])* $field:ident : $ty:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$fmeta])* pub $field: $ty,)*
        }

        impl Command for $name {
            const CMD: u16 = $cmd.0;
            const NAME: &'static str = $pdb;
        }

        impl Encode for $name {
            fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                $(w.$ty(self.$field)?;)*
                let _ = w;
                Ok(())
            }
        }

        impl<'a> Decode<'a> for $name {
            fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                let _ = &r;
                Ok(Self { $($field: r.$ty()?,)* })
            }
        }
    };
}

// ---- manager port ----

scalar_packet!(
    /// PDB: `MarketManager_HelloReqCmd`. C++ format: `"hhhh"` (cmd,
    /// marketmanager packet version, economy common packet version, manager wid).
    MarketManagerHelloReq, Mm::MarketManager_HelloReqCmd, "MarketManager_HelloReqCmd", {
        /// The marketmanager packet version.
        marketmanager_packet_version: i16,
        /// The economy common packet version.
        economy_common_packet_version: i16,
        /// The world id of the manager.
        manager_wid: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_HelloOkCmd`. C++ format: `"h"`.
    MarketManagerHelloOk, Mm::MarketManager_HelloOkCmd, "MarketManager_HelloOkCmd", {}
);
scalar_packet!(
    /// PDB: `MarketManager_HelloFailCmd`. C++ format: `"hh"` (cmd, fail reason).
    MarketManagerHelloFail, Mm::MarketManager_HelloFailCmd, "MarketManager_HelloFailCmd", {
        /// PDB: `MarketManagerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_SuspendSaleReqCmd`. C++ format: `"hqqq"`.
    MarketManagerSuspendSaleReq, Mm::MarketManager_SuspendSaleReqCmd, "MarketManager_SuspendSaleReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the seller.
        seller_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_SuspendSaleOkCmd`. ❓ The lift has no `ReplySuccess`
    /// of `SuspendSaleManagementJob`. The format `"hqq"` follows the fail packet.
    MarketManagerSuspendSaleOk, Mm::MarketManager_SuspendSaleOkCmd, "MarketManager_SuspendSaleOkCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_SuspendSaleFailCmd`. C++ format: `"hqqE"`.
    MarketManagerSuspendSaleFail, Mm::MarketManager_SuspendSaleFailCmd, "MarketManager_SuspendSaleFailCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// PDB: `MarketManagerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetrySingleDeliveryFailureReqCmd`. C++ format: `"hqqqq"`.
    MarketManagerRetrySingleDeliveryFailureReq, Mm::MarketManager_RetrySingleDeliveryFailureReqCmd,
    "MarketManager_RetrySingleDeliveryFailureReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetrySingleDeliveryFailureOkCmd`. C++ format: `"hqqqq"`.
    MarketManagerRetrySingleDeliveryFailureOk, Mm::MarketManager_RetrySingleDeliveryFailureOkCmd,
    "MarketManager_RetrySingleDeliveryFailureOkCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetrySingleDeliveryFailureFailCmd`. C++ format: `"hqqqqE"`.
    MarketManagerRetrySingleDeliveryFailureFail, Mm::MarketManager_RetrySingleDeliveryFailureFailCmd,
    "MarketManager_RetrySingleDeliveryFailureFailCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
        /// PDB: `MarketManagerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetryAllDeliveryFailureReqCmd`. C++ format: `"hq"`.
    MarketManagerRetryAllDeliveryFailureReq, Mm::MarketManager_RetryAllDeliveryFailureReqCmd,
    "MarketManager_RetryAllDeliveryFailureReqCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetryAllDeliveryFailureOkCmd`. C++ format: `"hq"`.
    MarketManagerRetryAllDeliveryFailureOk, Mm::MarketManager_RetryAllDeliveryFailureOkCmd,
    "MarketManager_RetryAllDeliveryFailureOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_RetryAllDeliveryFailureFailCmd`. C++ format: `"hqE"`.
    MarketManagerRetryAllDeliveryFailureFail, Mm::MarketManager_RetryAllDeliveryFailureFailCmd,
    "MarketManager_RetryAllDeliveryFailureFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketManagerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_UpdateStatusToReportFailureReqCmd`. C++ format: `"hqqqq"`.
    MarketManagerUpdateStatusToReportFailureReq, Mm::MarketManager_UpdateStatusToReportFailureReqCmd,
    "MarketManager_UpdateStatusToReportFailureReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_UpdateStatusToReportFailureOkCmd`. C++ format: `"hqqqq"`.
    MarketManagerUpdateStatusToReportFailureOk, Mm::MarketManager_UpdateStatusToReportFailureOkCmd,
    "MarketManager_UpdateStatusToReportFailureOkCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketManager_UpdateStatusToReportFailureFailCmd`. C++ format: `"hqqqqE"`.
    MarketManagerUpdateStatusToReportFailureFail, Mm::MarketManager_UpdateStatusToReportFailureFailCmd,
    "MarketManager_UpdateStatusToReportFailureFailCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the recipient.
        recipient_pc_id: i64,
        /// PDB: `MarketManagerFailReason`.
        fail_reason: u16,
    }
);

// ---- agent port: hello ----

scalar_packet!(
    /// ❓ The agent hello handler is not in the lift (card 14). The format
    /// `"hhhhc"` follows `MarketManager_HelloReqCmd` and the members of
    /// `AgentChannel` (`_agentWid`, `_connectionType`).
    MarketDealerHelloReq, Md::MarketDealer_HelloReqCmd, "MarketDealer_HelloReqCmd", {
        /// The marketdealer packet version.
        marketdealer_packet_version: i16,
        /// The economy common packet version.
        economy_common_packet_version: i16,
        /// The world id of the agent.
        agent_wid: u16,
        /// PDB: `AgentChannel::_connectionType`.
        connection_type: i8,
    }
);
scalar_packet!(
    /// ❓ Not in the lift (card 14). The format `"h"` follows the manager hello.
    MarketDealerHelloOk, Md::MarketDealer_HelloOkCmd, "MarketDealer_HelloOkCmd", {}
);
scalar_packet!(
    /// ❓ Not in the lift (card 14). The format `"hh"` follows the manager hello.
    MarketDealerHelloFail, Md::MarketDealer_HelloFailCmd, "MarketDealer_HelloFailCmd", {
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);

// ---- agent port: delivery status ----

/// LIFT: no PDB name. Makes the Req / Ok / Fail packets of one
/// `UpdateStatusTo*` job. Req: `"hqq"`. Ok: `"hq"`.
/// ❓ Fail: the lift has no `ReplyFailure` of these jobs (inlined in the
/// agent handlers, card 14). The format `"hqE"` follows the other
/// `MarketDealer_*FailCmd` packets with a tid.
macro_rules! delivery_status_packets {
    ($req:ident, $ok:ident, $fail:ident, $req_cmd:ident, $ok_cmd:ident, $fail_cmd:ident) => {
        scalar_packet!(
            /// C++ format: `"hqq"` (cmd, tid, delivery id).
            $req, Md::$req_cmd, stringify!($req_cmd), {
                /// The transaction id.
                tid: u64,
                /// The delivery id.
                delivery_id: i64,
            }
        );
        scalar_packet!(
            /// C++ format: `"hq"` (cmd, tid).
            $ok, Md::$ok_cmd, stringify!($ok_cmd), {
                /// The transaction id.
                tid: u64,
            }
        );
        scalar_packet!(
            /// ❓ Format `"hqE"` (cmd, tid, fail reason). See the macro doc.
            $fail, Md::$fail_cmd, stringify!($fail_cmd), {
                /// The transaction id.
                tid: u64,
                /// PDB: `MarketDealerFailReason`.
                fail_reason: u16,
            }
        );
    };
}

delivery_status_packets!(
    MarketDealerUpdateStatusToReportSuccessReq,
    MarketDealerUpdateStatusToReportSuccessOk,
    MarketDealerUpdateStatusToReportSuccessFail,
    MarketDealer_UpdateStatusToReportSuccessReqCmd,
    MarketDealer_UpdateStatusToReportSuccessOkCmd,
    MarketDealer_UpdateStatusToReportSuccessFailCmd
);
delivery_status_packets!(
    MarketDealerUpdateStatusToPawnRemovalFailureReq,
    MarketDealerUpdateStatusToPawnRemovalFailureOk,
    MarketDealerUpdateStatusToPawnRemovalFailureFail,
    MarketDealer_UpdateStatusToPawnRemovalFailureReqCmd,
    MarketDealer_UpdateStatusToPawnRemovalFailureOkCmd,
    MarketDealer_UpdateStatusToPawnRemovalFailureFailCmd
);
delivery_status_packets!(
    MarketDealerUpdateStatusToPawnRemovalSuccessReq,
    MarketDealerUpdateStatusToPawnRemovalSuccessOk,
    MarketDealerUpdateStatusToPawnRemovalSuccessFail,
    MarketDealer_UpdateStatusToPawnRemovalSuccessReqCmd,
    MarketDealer_UpdateStatusToPawnRemovalSuccessOkCmd,
    MarketDealer_UpdateStatusToPawnRemovalSuccessFailCmd
);
delivery_status_packets!(
    MarketDealerUpdateStatusToPostRegistrationFailureReq,
    MarketDealerUpdateStatusToPostRegistrationFailureOk,
    MarketDealerUpdateStatusToPostRegistrationFailureFail,
    MarketDealer_UpdateStatusToPostRegistrationFailureReqCmd,
    MarketDealer_UpdateStatusToPostRegistrationFailureOkCmd,
    MarketDealer_UpdateStatusToPostRegistrationFailureFailCmd
);
delivery_status_packets!(
    MarketDealerUpdateStatusToRetryReadyReq,
    MarketDealerUpdateStatusToRetryReadyOk,
    MarketDealerUpdateStatusToRetryReadyFail,
    MarketDealer_UpdateStatusToRetryReadyReqCmd,
    MarketDealer_UpdateStatusToRetryReadyOkCmd,
    MarketDealer_UpdateStatusToRetryReadyFailCmd
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd`.
    /// C++ format: `"hqqq"` (cmd, tid, delivery id, receipt id).
    MarketDealerUpdateStatusToPostRegistrationSuccessReq,
    Md::MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd,
    "MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The delivery id.
        delivery_id: i64,
        /// The receipt id of the post.
        receipt_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd`. C++ format: `"hq"`.
    MarketDealerUpdateStatusToPostRegistrationSuccessOk,
    Md::MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd,
    "MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// ❓ Format `"hqE"`. See [`delivery_status_packets`].
    MarketDealerUpdateStatusToPostRegistrationSuccessFail,
    Md::MarketDealer_UpdateStatusToPostRegistrationSuccessFailCmd,
    "MarketDealer_UpdateStatusToPostRegistrationSuccessFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);

/// PDB: the literal 3076 of `Postman::DeliverPost` (0x2aa60). The command id
/// of the delivery report to the market agent. ❓ The name of the command
/// (`MarketAgentPacketCommand` is not in the lift). The packet is a fragment
/// packet; see [`crate::delivery_context::DeliveryContext::compose_report_packet`].
pub const MARKET_AGENT_REPORT_CMD: u16 = 3076;

#[cfg(test)]
mod tests {
    use super::*;
    use contract::wire::MAX_BODY;

    #[test]
    fn scalar_packets_round_trip() {
        let p = MarketManagerRetrySingleDeliveryFailureFail {
            tid: 1,
            delivery_id: 2,
            sale_id: 3,
            recipient_pc_id: 4,
            fail_reason: 10,
        };
        let mut buf = Vec::new();
        p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
        assert_eq!(buf.len(), 34);
        assert_eq!(
            MarketManagerRetrySingleDeliveryFailureFail::decode(&mut Reader::new(&buf)).unwrap(),
            p
        );
        assert!(MarketManagerRetrySingleDeliveryFailureFail::decode(&mut Reader::new(&buf[..33])).is_err());
        assert_eq!(MarketDealerUpdateStatusToRetryReadyReq::CMD, 0x43);
        assert_eq!(
            MarketDealerUpdateStatusToRetryReadyReq::NAME,
            "MarketDealer_UpdateStatusToRetryReadyReqCmd"
        );
        assert_eq!(MarketManagerHelloOk::CMD, 2);
    }
}
