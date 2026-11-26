//! The MarketDealerDaemon packets.
//!
//! LIFT: stand-in for `proto` until the step 3 merge. The lead replaces this
//! module with `pub(crate) use proto::...`. The types follow STYLE R1 and R7.
//! Source: the format strings in bns-lift
//! `src/Server/Economy/MarketDealerDaemon` (`Decompose` and `Send` calls).
//! The first `h` of each format is the command id; it is not a field.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};

use crate::dealings::{MAX_NAME_UNITS, MAX_TEXT_UNITS};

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

// ---- agent port: sale jobs ----

scalar_packet!(
    /// PDB: `MarketDealer_ReserveSaleOkCmd`. C++ format: `"hqq"`.
    MarketDealerReserveSaleOk, Md::MarketDealer_ReserveSaleOkCmd, "MarketDealer_ReserveSaleOkCmd", {
        /// The transaction id.
        tid: u64,
        /// The id of the new sale.
        sale_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_ReserveSaleFailCmd`. C++ format: `"hqE"`.
    MarketDealerReserveSaleFail, Md::MarketDealer_ReserveSaleFailCmd, "MarketDealer_ReserveSaleFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelSaleReservationReqCmd`. C++ format: `"hqqq"`.
    MarketDealerCancelSaleReservationReq, Md::MarketDealer_CancelSaleReservationReqCmd, "MarketDealer_CancelSaleReservationReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the seller.
        seller_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelSaleReservationOkCmd`. C++ format: `"hq"`.
    MarketDealerCancelSaleReservationOk, Md::MarketDealer_CancelSaleReservationOkCmd, "MarketDealer_CancelSaleReservationOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelSaleReservationFailCmd`. ❓ The lift has no `ReplyFailure` of `CancelSaleReservationJob`. The format `"hqE"` follows `ReserveSaleJob::ReplyFailure`.
    MarketDealerCancelSaleReservationFail, Md::MarketDealer_CancelSaleReservationFailCmd, "MarketDealer_CancelSaleReservationFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_RegisterSaleOkCmd`. C++ format: `"hq"`.
    MarketDealerRegisterSaleOk, Md::MarketDealer_RegisterSaleOkCmd, "MarketDealer_RegisterSaleOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_RegisterSaleFailCmd`. ❓ The lift has no `ReplyFailure` of `RegisterSaleJob`. The format `"hqE"` follows `ReserveSaleJob::ReplyFailure`.
    MarketDealerRegisterSaleFail, Md::MarketDealer_RegisterSaleFailCmd, "MarketDealer_RegisterSaleFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateSalePriceReqCmd`. C++ format: `"hqqqq"`.
    MarketDealerUpdateSalePriceReq, Md::MarketDealer_UpdateSalePriceReqCmd, "MarketDealer_UpdateSalePriceReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the seller.
        seller_pc_id: i64,
        /// The new sale price.
        new_sale_price: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateSalePriceOkCmd`. C++ format: `"hq"`.
    MarketDealerUpdateSalePriceOk, Md::MarketDealer_UpdateSalePriceOkCmd, "MarketDealer_UpdateSalePriceOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateSalePriceFailCmd`. C++ format: `"hqE"`.
    MarketDealerUpdateSalePriceFail, Md::MarketDealer_UpdateSalePriceFailCmd, "MarketDealer_UpdateSalePriceFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonSaleReqCmd`. C++ format: `"hqqq"`.
    MarketDealerAbandonSaleReq, Md::MarketDealer_AbandonSaleReqCmd, "MarketDealer_AbandonSaleReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The PC id of the seller.
        seller_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonSaleOkCmd`. C++ format: `"hq"`.
    MarketDealerAbandonSaleOk, Md::MarketDealer_AbandonSaleOkCmd, "MarketDealer_AbandonSaleOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonSaleFailCmd`. ❓ The lift has no `ReplyFailure` of `AbandonSaleJob`. The format `"hqE"` follows `ReserveSaleJob::ReplyFailure`.
    MarketDealerAbandonSaleFail, Md::MarketDealer_AbandonSaleFailCmd, "MarketDealer_AbandonSaleFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);

/// PDB: `MarketDealer_ReserveSaleReqCmd`. C++ format: `"hqQhqossqii"`
/// (`ReserveSaleJob::Initialize`, 0xb6d0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerReserveSaleReq<'a> {
    /// The transaction id.
    pub tid: u64,
    /// PDB: `_saleInfo._saleType`.
    pub sale_type: i8,
    /// PDB: `_participantWid` of the seller.
    pub seller_wid: i16,
    /// PDB: `_participantPcId` of the seller.
    pub seller_pc_id: i64,
    /// PDB: `_participantAccountId` of the seller.
    pub seller_account_id: [u8; 16],
    /// PDB: `_participantWorldName` of the seller. At most 32 units.
    pub seller_world_name: WStr<'a>,
    /// PDB: `_participantName` of the seller. At most 32 units.
    pub seller_name: WStr<'a>,
    /// PDB: `_saleInfo._salePrice`.
    pub sale_price: i64,
    /// PDB: `concurrentSaleCountBonus`.
    pub concurrent_sale_count_bonus: i32,
    /// PDB: `accumulatedSaleCountBonus`.
    pub accumulated_sale_count_bonus: i32,
}

impl Command for MarketDealerReserveSaleReq<'_> {
    const CMD: u16 = Md::MarketDealer_ReserveSaleReqCmd.0;
    const NAME: &'static str = "MarketDealer_ReserveSaleReqCmd";
}

impl Encode for MarketDealerReserveSaleReq<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.tid)?.i8(self.sale_type)?.i16(self.seller_wid)?;
        w.i64(self.seller_pc_id)?.bytes16(&self.seller_account_id)?;
        w.wstr(self.seller_world_name)?.wstr(self.seller_name)?;
        w.i64(self.sale_price)?;
        w.i32(self.concurrent_sale_count_bonus)?;
        w.i32(self.accumulated_sale_count_bonus)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for MarketDealerReserveSaleReq<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            tid: r.u64()?,
            sale_type: r.i8()?,
            seller_wid: r.i16()?,
            seller_pc_id: r.i64()?,
            seller_account_id: r.bytes16()?,
            seller_world_name: r.wstr_max(MAX_NAME_UNITS)?,
            seller_name: r.wstr_max(MAX_NAME_UNITS)?,
            sale_price: r.i64()?,
            concurrent_sale_count_bonus: r.i32()?,
            accumulated_sale_count_bonus: r.i32()?,
        })
    }
}

/// PDB: `MarketDealer_RegisterSaleReqCmd`. C++ format:
/// `"hiqqqqiQcccQqihiiccs"` (`RegisterSaleJob::Initialize`, 0xc8a0). The
/// packet is a fragment packet: the `i` after the command id is the size
/// field of the fragment frame. It is not a field of this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerRegisterSaleReq<'a> {
    /// The transaction id.
    pub tid: u64,
    /// The sale id.
    pub sale_id: i64,
    /// The PC id of the seller.
    pub seller_pc_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_saleDuration`.
    pub sale_duration: i32,
    /// PDB: `_itemCommonCategory`.
    pub item_common_category: i8,
    /// PDB: `_itemFirstCategory`.
    pub item_first_category: i8,
    /// PDB: `_itemSecondCategory`.
    pub item_second_category: i8,
    /// PDB: `_itemThirdCategory`.
    pub item_third_category: i8,
    /// PDB: `_itemType`.
    pub item_type: i8,
    /// PDB: `_itemInstanceId`.
    pub item_instance_id: i64,
    /// PDB: `_itemDataId`.
    pub item_data_id: i32,
    /// PDB: `_itemLevel`.
    pub item_level: i16,
    /// PDB: `_itemExp`.
    pub item_exp: i32,
    /// PDB: `_itemAmount`.
    pub item_amount: i32,
    /// PDB: `_itemGrade`.
    pub item_grade: i8,
    /// PDB: `_itemEquipLevel`.
    pub item_equip_level: i8,
    /// PDB: `_itemXmlData`. At most 1024 units.
    pub item_xml_data: WStr<'a>,
}

impl Command for MarketDealerRegisterSaleReq<'_> {
    const CMD: u16 = Md::MarketDealer_RegisterSaleReqCmd.0;
    const NAME: &'static str = "MarketDealer_RegisterSaleReqCmd";
}

impl Encode for MarketDealerRegisterSaleReq<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.tid)?.i64(self.sale_id)?.i64(self.seller_pc_id)?;
        w.i64(self.pawn_id)?.i32(self.sale_duration)?;
        w.i8(self.item_common_category)?.i8(self.item_first_category)?;
        w.i8(self.item_second_category)?.i8(self.item_third_category)?;
        w.i8(self.item_type)?.i64(self.item_instance_id)?;
        w.i32(self.item_data_id)?.i16(self.item_level)?;
        w.i32(self.item_exp)?.i32(self.item_amount)?;
        w.i8(self.item_grade)?.i8(self.item_equip_level)?;
        w.wstr(self.item_xml_data)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for MarketDealerRegisterSaleReq<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            tid: r.u64()?,
            sale_id: r.i64()?,
            seller_pc_id: r.i64()?,
            pawn_id: r.i64()?,
            sale_duration: r.i32()?,
            item_common_category: r.i8()?,
            item_first_category: r.i8()?,
            item_second_category: r.i8()?,
            item_third_category: r.i8()?,
            item_type: r.i8()?,
            item_instance_id: r.i64()?,
            item_data_id: r.i32()?,
            item_level: r.i16()?,
            item_exp: r.i32()?,
            item_amount: r.i32()?,
            item_grade: r.i8()?,
            item_equip_level: r.i8()?,
            item_xml_data: r.wstr_max(MAX_TEXT_UNITS)?,
        })
    }
}

// ---- agent port: bid jobs ----

scalar_packet!(
    /// PDB: `MarketDealer_ReserveBidOkCmd`. C++ format: `"hqq"`.
    MarketDealerReserveBidOk, Md::MarketDealer_ReserveBidOkCmd, "MarketDealer_ReserveBidOkCmd", {
        /// The transaction id.
        tid: u64,
        /// The id of the new bid.
        bid_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_ReserveBidFailCmd`. C++ format: `"hqE"`.
    MarketDealerReserveBidFail, Md::MarketDealer_ReserveBidFailCmd, "MarketDealer_ReserveBidFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelBidReservationReqCmd`. C++ format: `"hqqqq"`.
    MarketDealerCancelBidReservationReq, Md::MarketDealer_CancelBidReservationReqCmd, "MarketDealer_CancelBidReservationReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The bid id.
        bid_id: i64,
        /// The PC id of the bidder.
        bidder_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelBidReservationOkCmd`. C++ format: `"hq"`.
    MarketDealerCancelBidReservationOk, Md::MarketDealer_CancelBidReservationOkCmd, "MarketDealer_CancelBidReservationOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_CancelBidReservationFailCmd`. C++ format: `"hqE"`.
    MarketDealerCancelBidReservationFail, Md::MarketDealer_CancelBidReservationFailCmd, "MarketDealer_CancelBidReservationFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_RegisterBidReqCmd`. C++ format: `"hqqqqq"`.
    MarketDealerRegisterBidReq, Md::MarketDealer_RegisterBidReqCmd, "MarketDealer_RegisterBidReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The bid id.
        bid_id: i64,
        /// The PC id of the bidder.
        bidder_pc_id: i64,
        /// PDB: `_pawnId`.
        pawn_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_RegisterBidOkCmd`. C++ format: `"hq"`.
    MarketDealerRegisterBidOk, Md::MarketDealer_RegisterBidOkCmd, "MarketDealer_RegisterBidOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_RegisterBidFailCmd`. C++ format: `"hqE"`.
    MarketDealerRegisterBidFail, Md::MarketDealer_RegisterBidFailCmd, "MarketDealer_RegisterBidFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateBidPriceReqCmd`. C++ format: `"hqqqqqq"`.
    MarketDealerUpdateBidPriceReq, Md::MarketDealer_UpdateBidPriceReqCmd, "MarketDealer_UpdateBidPriceReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The bid id.
        bid_id: i64,
        /// The PC id of the bidder.
        bidder_pc_id: i64,
        /// PDB: `_maxDealingPrice`.
        max_dealing_price: i64,
        /// PDB: `_extraBidPrice`.
        extra_bid_price: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateBidPriceOkCmd`. C++ format: `"hq"`.
    MarketDealerUpdateBidPriceOk, Md::MarketDealer_UpdateBidPriceOkCmd, "MarketDealer_UpdateBidPriceOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_UpdateBidPriceFailCmd`. C++ format: `"hqE"`.
    MarketDealerUpdateBidPriceFail, Md::MarketDealer_UpdateBidPriceFailCmd, "MarketDealer_UpdateBidPriceFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonBidReqCmd`. C++ format: `"hqqqq"`.
    MarketDealerAbandonBidReq, Md::MarketDealer_AbandonBidReqCmd, "MarketDealer_AbandonBidReqCmd", {
        /// The transaction id.
        tid: u64,
        /// The sale id.
        sale_id: i64,
        /// The bid id.
        bid_id: i64,
        /// The PC id of the bidder.
        bidder_pc_id: i64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonBidOkCmd`. C++ format: `"hq"`.
    MarketDealerAbandonBidOk, Md::MarketDealer_AbandonBidOkCmd, "MarketDealer_AbandonBidOkCmd", {
        /// The transaction id.
        tid: u64,
    }
);
scalar_packet!(
    /// PDB: `MarketDealer_AbandonBidFailCmd`. C++ format: `"hqE"`.
    MarketDealerAbandonBidFail, Md::MarketDealer_AbandonBidFailCmd, "MarketDealer_AbandonBidFailCmd", {
        /// The transaction id.
        tid: u64,
        /// PDB: `MarketDealerFailReason`.
        fail_reason: u16,
    }
);

/// PDB: `MarketDealer_ReserveBidReqCmd`. C++ format: `"hqqhqossq"`
/// (`ReserveBidJob::Initialize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerReserveBidReq<'a> {
    /// The transaction id.
    pub tid: u64,
    /// The sale id.
    pub sale_id: i64,
    /// PDB: `_participantWid` of the bidder.
    pub bidder_wid: i16,
    /// PDB: `_participantPcId` of the bidder.
    pub bidder_pc_id: i64,
    /// PDB: `_participantAccountId` of the bidder.
    pub bidder_account_id: [u8; 16],
    /// PDB: `_participantWorldName` of the bidder. At most 32 units.
    pub bidder_world_name: WStr<'a>,
    /// PDB: `_participantName` of the bidder. At most 32 units.
    pub bidder_name: WStr<'a>,
    /// PDB: `_dealingPrice`.
    pub dealing_price: i64,
}

impl Command for MarketDealerReserveBidReq<'_> {
    const CMD: u16 = Md::MarketDealer_ReserveBidReqCmd.0;
    const NAME: &'static str = "MarketDealer_ReserveBidReqCmd";
}

impl Encode for MarketDealerReserveBidReq<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.tid)?.i64(self.sale_id)?.i16(self.bidder_wid)?;
        w.i64(self.bidder_pc_id)?.bytes16(&self.bidder_account_id)?;
        w.wstr(self.bidder_world_name)?.wstr(self.bidder_name)?;
        w.i64(self.dealing_price)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for MarketDealerReserveBidReq<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            tid: r.u64()?,
            sale_id: r.i64()?,
            bidder_wid: r.i16()?,
            bidder_pc_id: r.i64()?,
            bidder_account_id: r.bytes16()?,
            bidder_world_name: r.wstr_max(MAX_NAME_UNITS)?,
            bidder_name: r.wstr_max(MAX_NAME_UNITS)?,
            dealing_price: r.i64()?,
        })
    }
}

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
