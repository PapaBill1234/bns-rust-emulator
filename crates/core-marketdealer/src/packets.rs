//! The packets of the agent port of MarketDealerDaemon.
//!
//! LIFT: `proto` has no `market_dealer` module (the lift has no `MarketDealerPacketCommand.h`), so
//! these types stay in the core. Move them to `proto::market_dealer` when that module exists.
//! The packets of the manager port are in `proto::market_manager`.
//! Source: the format strings in bns-lift
//! `src/Server/Economy/MarketDealerDaemon` (`Decompose` and `Send` calls).
//! The first `h` of each format is the command id; it is not a field.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};

use crate::dealings::{MAX_NAME_UNITS, MAX_TEXT_UNITS};

use crate::market_dealer_define::MarketDealerPacketCommand as Md;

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

    #[test]
    fn scalar_packets_command_and_name() {
        assert_eq!(MarketDealerUpdateStatusToRetryReadyReq::CMD, 0x43);
        assert_eq!(
            MarketDealerUpdateStatusToRetryReadyReq::NAME,
            "MarketDealer_UpdateStatusToRetryReadyReqCmd"
        );
    }
}

/// Temporary: compares each local packet type with its `proto::market_dealer` type, byte for byte.
#[cfg(test)]
mod proto_compare {
    use contract::wire::{Command, Decode, Encode, Reader, WStr, Writer};
    use proto::Fields;
    use proto::market_dealer as new;

    use crate::packets as old;

    fn enc_old<P: Encode>(p: &P) -> Vec<u8> {
        let mut buf = Vec::new();
        p.encode(&mut Writer::new(&mut buf, 4096)).unwrap();
        buf
    }

    fn enc_new<P: Fields>(p: &P) -> Vec<u8> {
        let mut buf = Vec::new();
        p.fields(&mut Writer::new(&mut buf, 4096)).unwrap();
        buf
    }

    #[test]
    fn each_packet_has_the_same_bytes() {
        let mut count = 0;

        {
            let a = old::MarketDealerHelloReq {
                marketdealer_packet_version: 0x0A09,
                economy_common_packet_version: 0x1211,
                agent_wid: 0x1A19,
                connection_type: 0x21,
            };
            let b = new::MarketDealerHelloReq {
                marketdealer_packet_version: 0x0A09,
                economy_common_packet_version: 0x1211,
                agent_wid: 0x1A19,
                connection_type: 0x21,
            };
            assert_eq!(old::MarketDealerHelloReq::CMD, new::MarketDealerHelloReq::CMD);
            assert_eq!(old::MarketDealerHelloReq::NAME, new::MarketDealerHelloReq::NAME);
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerHelloReq");
            assert_eq!(
                old::MarketDealerHelloReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerHelloReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerHelloReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerHelloReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerHelloOk {};
            let b = new::MarketDealerHelloOk {};
            assert_eq!(old::MarketDealerHelloOk::CMD, new::MarketDealerHelloOk::CMD);
            assert_eq!(old::MarketDealerHelloOk::NAME, new::MarketDealerHelloOk::NAME);
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerHelloOk");
            assert_eq!(
                old::MarketDealerHelloOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerHelloOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerHelloOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerHelloOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerHelloFail { fail_reason: 0x0A09 };
            let b = new::MarketDealerHelloFail {
                fail_reason: new::MarketDealerFailReason(0x0A09),
            };
            assert_eq!(old::MarketDealerHelloFail::CMD, new::MarketDealerHelloFail::CMD);
            assert_eq!(old::MarketDealerHelloFail::NAME, new::MarketDealerHelloFail::NAME);
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerHelloFail");
            assert_eq!(
                old::MarketDealerHelloFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerHelloFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerHelloFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerHelloFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToReportSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            let b = new::MarketDealerUpdateStatusToReportSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessReq::CMD,
                new::MarketDealerUpdateStatusToReportSuccessReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessReq::NAME,
                new::MarketDealerUpdateStatusToReportSuccessReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToReportSuccessReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToReportSuccessReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToReportSuccessReq::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToReportSuccessReq::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToReportSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToReportSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessOk::CMD,
                new::MarketDealerUpdateStatusToReportSuccessOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessOk::NAME,
                new::MarketDealerUpdateStatusToReportSuccessOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToReportSuccessOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToReportSuccessOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToReportSuccessOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToReportSuccessOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToReportSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToReportSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessFail::CMD,
                new::MarketDealerUpdateStatusToReportSuccessFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessFail::NAME,
                new::MarketDealerUpdateStatusToReportSuccessFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToReportSuccessFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToReportSuccessFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToReportSuccessFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToReportSuccessFail::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToReportSuccessFail::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureReq::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalFailureReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureReq::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalFailureReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalFailureReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalFailureReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalFailureReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalFailureReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureOk::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalFailureOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureOk::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalFailureOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalFailureOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalFailureOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalFailureOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalFailureOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureFail::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalFailureFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureFail::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalFailureFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalFailureFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalFailureFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalFailureFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalFailureFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalFailureFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessReq::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessReq::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalSuccessReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalSuccessReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalSuccessReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalSuccessReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessOk::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessOk::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalSuccessOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalSuccessOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalSuccessOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalSuccessOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPawnRemovalSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToPawnRemovalSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessFail::CMD,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessFail::NAME,
                new::MarketDealerUpdateStatusToPawnRemovalSuccessFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPawnRemovalSuccessFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToPawnRemovalSuccessFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPawnRemovalSuccessFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPawnRemovalSuccessFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPawnRemovalSuccessFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureReq::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationFailureReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureReq::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationFailureReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationFailureReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureReq::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationFailureReq::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationFailureReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationFailureReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureOk::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationFailureOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureOk::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationFailureOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationFailureOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureOk::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationFailureOk::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationFailureOk::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationFailureOk::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureFail::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationFailureFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureFail::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationFailureFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationFailureFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationFailureFail::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationFailureFail::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationFailureFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationFailureFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                receipt_id: 0x201F1E1D1C1B1A19,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                receipt_id: 0x201F1E1D1C1B1A19,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessReq::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessReq::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationSuccessReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessReq::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationSuccessReq::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationSuccessReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationSuccessReq::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessOk::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessOk::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationSuccessOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessOk::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationSuccessOk::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationSuccessOk::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationSuccessOk::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToPostRegistrationSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToPostRegistrationSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessFail::CMD,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessFail::NAME,
                new::MarketDealerUpdateStatusToPostRegistrationSuccessFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToPostRegistrationSuccessFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToPostRegistrationSuccessFail::decode(&mut Reader::new(&wb))
                    .unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToPostRegistrationSuccessFail::decode(&mut Reader::new(&wa))
                    .unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToPostRegistrationSuccessFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToPostRegistrationSuccessFail::decode(&mut Reader::new(
                        &wa[..cut]
                    ))
                    .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToRetryReadyReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            let b = new::MarketDealerUpdateStatusToRetryReadyReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyReq::CMD,
                new::MarketDealerUpdateStatusToRetryReadyReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyReq::NAME,
                new::MarketDealerUpdateStatusToRetryReadyReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToRetryReadyReq");
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToRetryReadyReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToRetryReadyReq::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToRetryReadyReq::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToRetryReadyOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateStatusToRetryReadyOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyOk::CMD,
                new::MarketDealerUpdateStatusToRetryReadyOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyOk::NAME,
                new::MarketDealerUpdateStatusToRetryReadyOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToRetryReadyOk");
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToRetryReadyOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToRetryReadyOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToRetryReadyOk::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateStatusToRetryReadyFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateStatusToRetryReadyFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyFail::CMD,
                new::MarketDealerUpdateStatusToRetryReadyFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyFail::NAME,
                new::MarketDealerUpdateStatusToRetryReadyFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateStatusToRetryReadyFail");
            assert_eq!(
                old::MarketDealerUpdateStatusToRetryReadyFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateStatusToRetryReadyFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerUpdateStatusToRetryReadyFail::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
                assert!(
                    new::MarketDealerUpdateStatusToRetryReadyFail::decode(&mut Reader::new(&wa[..cut]))
                        .is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_type: 0x11,
                seller_wid: 0x1A19,
                seller_pc_id: 0x2827262524232221,
                seller_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                seller_world_name: WStr::from_bytes(&[0x31, 0x00, 0x32, 0x00]).unwrap(),
                seller_name: WStr::from_bytes(&[0x39, 0x00, 0x3A, 0x00]).unwrap(),
                sale_price: 0x4847464544434241,
                concurrent_sale_count_bonus: 0x4C4B4A49,
                accumulated_sale_count_bonus: 0x54535251,
            };
            let b = new::MarketDealerReserveSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_type: 0x11,
                seller_wid: 0x1A19,
                seller_pc_id: 0x2827262524232221,
                seller_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                seller_world_name: WStr::from_bytes(&[0x31, 0x00, 0x32, 0x00]).unwrap(),
                seller_name: WStr::from_bytes(&[0x39, 0x00, 0x3A, 0x00]).unwrap(),
                sale_price: 0x4847464544434241,
                concurrent_sale_count_bonus: 0x4C4B4A49,
                accumulated_sale_count_bonus: 0x54535251,
            };
            assert_eq!(
                old::MarketDealerReserveSaleReq::CMD,
                new::MarketDealerReserveSaleReq::CMD
            );
            assert_eq!(
                old::MarketDealerReserveSaleReq::NAME,
                new::MarketDealerReserveSaleReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveSaleReq");
            assert_eq!(
                old::MarketDealerReserveSaleReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveSaleReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveSaleOk {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
            };
            let b = new::MarketDealerReserveSaleOk {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerReserveSaleOk::CMD,
                new::MarketDealerReserveSaleOk::CMD
            );
            assert_eq!(
                old::MarketDealerReserveSaleOk::NAME,
                new::MarketDealerReserveSaleOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveSaleOk");
            assert_eq!(
                old::MarketDealerReserveSaleOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveSaleOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerReserveSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerReserveSaleFail::CMD,
                new::MarketDealerReserveSaleFail::CMD
            );
            assert_eq!(
                old::MarketDealerReserveSaleFail::NAME,
                new::MarketDealerReserveSaleFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveSaleFail");
            assert_eq!(
                old::MarketDealerReserveSaleFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveSaleFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelSaleReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            };
            let b = new::MarketDealerCancelSaleReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            };
            assert_eq!(
                old::MarketDealerCancelSaleReservationReq::CMD,
                new::MarketDealerCancelSaleReservationReq::CMD
            );
            assert_eq!(
                old::MarketDealerCancelSaleReservationReq::NAME,
                new::MarketDealerCancelSaleReservationReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelSaleReservationReq");
            assert_eq!(
                old::MarketDealerCancelSaleReservationReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelSaleReservationReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelSaleReservationReq::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelSaleReservationReq::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelSaleReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerCancelSaleReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerCancelSaleReservationOk::CMD,
                new::MarketDealerCancelSaleReservationOk::CMD
            );
            assert_eq!(
                old::MarketDealerCancelSaleReservationOk::NAME,
                new::MarketDealerCancelSaleReservationOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelSaleReservationOk");
            assert_eq!(
                old::MarketDealerCancelSaleReservationOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelSaleReservationOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelSaleReservationOk::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelSaleReservationOk::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelSaleReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerCancelSaleReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerCancelSaleReservationFail::CMD,
                new::MarketDealerCancelSaleReservationFail::CMD
            );
            assert_eq!(
                old::MarketDealerCancelSaleReservationFail::NAME,
                new::MarketDealerCancelSaleReservationFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelSaleReservationFail");
            assert_eq!(
                old::MarketDealerCancelSaleReservationFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelSaleReservationFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelSaleReservationFail::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelSaleReservationFail::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
                pawn_id: 0x2827262524232221,
                sale_duration: 0x2C2B2A29,
                item_common_category: 0x31,
                item_first_category: 0x39,
                item_second_category: 0x41,
                item_third_category: 0x49,
                item_type: 0x51,
                item_instance_id: 0x605F5E5D5C5B5A59,
                item_data_id: 0x64636261,
                item_level: 0x6A69,
                item_exp: 0x74737271,
                item_amount: 0x7C7B7A79,
                item_grade: 0x01,
                item_equip_level: 0x09,
                item_xml_data: WStr::from_bytes(&[0x11, 0x00, 0x12, 0x00]).unwrap(),
            };
            let b = new::MarketDealerRegisterSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
                pawn_id: 0x2827262524232221,
                sale_duration: 0x2C2B2A29,
                item_common_category: 0x31,
                item_first_category: 0x39,
                item_second_category: 0x41,
                item_third_category: 0x49,
                item_type: 0x51,
                item_instance_id: 0x605F5E5D5C5B5A59,
                item_data_id: 0x64636261,
                item_level: 0x6A69,
                item_exp: 0x74737271,
                item_amount: 0x7C7B7A79,
                item_grade: 0x01,
                item_equip_level: 0x09,
                item_xml_data: WStr::from_bytes(&[0x11, 0x00, 0x12, 0x00]).unwrap(),
            };
            assert_eq!(
                old::MarketDealerRegisterSaleReq::CMD,
                new::MarketDealerRegisterSaleReq::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterSaleReq::NAME,
                new::MarketDealerRegisterSaleReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterSaleReq");
            assert_eq!(
                old::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerRegisterSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerRegisterSaleOk::CMD,
                new::MarketDealerRegisterSaleOk::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterSaleOk::NAME,
                new::MarketDealerRegisterSaleOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterSaleOk");
            assert_eq!(
                old::MarketDealerRegisterSaleOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterSaleOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerRegisterSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerRegisterSaleFail::CMD,
                new::MarketDealerRegisterSaleFail::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterSaleFail::NAME,
                new::MarketDealerRegisterSaleFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterSaleFail");
            assert_eq!(
                old::MarketDealerRegisterSaleFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterSaleFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateSalePriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
                new_sale_price: 0x2827262524232221,
            };
            let b = new::MarketDealerUpdateSalePriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
                new_sale_price: 0x2827262524232221,
            };
            assert_eq!(
                old::MarketDealerUpdateSalePriceReq::CMD,
                new::MarketDealerUpdateSalePriceReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateSalePriceReq::NAME,
                new::MarketDealerUpdateSalePriceReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateSalePriceReq");
            assert_eq!(
                old::MarketDealerUpdateSalePriceReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateSalePriceReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateSalePriceReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateSalePriceReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateSalePriceOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateSalePriceOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateSalePriceOk::CMD,
                new::MarketDealerUpdateSalePriceOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateSalePriceOk::NAME,
                new::MarketDealerUpdateSalePriceOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateSalePriceOk");
            assert_eq!(
                old::MarketDealerUpdateSalePriceOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateSalePriceOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateSalePriceOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateSalePriceOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateSalePriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateSalePriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateSalePriceFail::CMD,
                new::MarketDealerUpdateSalePriceFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateSalePriceFail::NAME,
                new::MarketDealerUpdateSalePriceFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateSalePriceFail");
            assert_eq!(
                old::MarketDealerUpdateSalePriceFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateSalePriceFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateSalePriceFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateSalePriceFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            };
            let b = new::MarketDealerAbandonSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            };
            assert_eq!(
                old::MarketDealerAbandonSaleReq::CMD,
                new::MarketDealerAbandonSaleReq::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonSaleReq::NAME,
                new::MarketDealerAbandonSaleReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonSaleReq");
            assert_eq!(
                old::MarketDealerAbandonSaleReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonSaleReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonSaleReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerAbandonSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerAbandonSaleOk::CMD,
                new::MarketDealerAbandonSaleOk::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonSaleOk::NAME,
                new::MarketDealerAbandonSaleOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonSaleOk");
            assert_eq!(
                old::MarketDealerAbandonSaleOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonSaleOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonSaleOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerAbandonSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerAbandonSaleFail::CMD,
                new::MarketDealerAbandonSaleFail::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonSaleFail::NAME,
                new::MarketDealerAbandonSaleFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonSaleFail");
            assert_eq!(
                old::MarketDealerAbandonSaleFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonSaleFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonSaleFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bidder_wid: 0x1A19,
                bidder_pc_id: 0x2827262524232221,
                bidder_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                bidder_world_name: WStr::from_bytes(&[0x31, 0x00, 0x32, 0x00]).unwrap(),
                bidder_name: WStr::from_bytes(&[0x39, 0x00, 0x3A, 0x00]).unwrap(),
                dealing_price: 0x4847464544434241,
            };
            let b = new::MarketDealerReserveBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bidder_wid: 0x1A19,
                bidder_pc_id: 0x2827262524232221,
                bidder_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                bidder_world_name: WStr::from_bytes(&[0x31, 0x00, 0x32, 0x00]).unwrap(),
                bidder_name: WStr::from_bytes(&[0x39, 0x00, 0x3A, 0x00]).unwrap(),
                dealing_price: 0x4847464544434241,
            };
            assert_eq!(
                old::MarketDealerReserveBidReq::CMD,
                new::MarketDealerReserveBidReq::CMD
            );
            assert_eq!(
                old::MarketDealerReserveBidReq::NAME,
                new::MarketDealerReserveBidReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveBidReq");
            assert_eq!(
                old::MarketDealerReserveBidReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveBidReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveBidOk {
                tid: 0x100F0E0D0C0B0A09,
                bid_id: 0x1817161514131211,
            };
            let b = new::MarketDealerReserveBidOk {
                tid: 0x100F0E0D0C0B0A09,
                bid_id: 0x1817161514131211,
            };
            assert_eq!(
                old::MarketDealerReserveBidOk::CMD,
                new::MarketDealerReserveBidOk::CMD
            );
            assert_eq!(
                old::MarketDealerReserveBidOk::NAME,
                new::MarketDealerReserveBidOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveBidOk");
            assert_eq!(
                old::MarketDealerReserveBidOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveBidOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerReserveBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerReserveBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerReserveBidFail::CMD,
                new::MarketDealerReserveBidFail::CMD
            );
            assert_eq!(
                old::MarketDealerReserveBidFail::NAME,
                new::MarketDealerReserveBidFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerReserveBidFail");
            assert_eq!(
                old::MarketDealerReserveBidFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerReserveBidFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerReserveBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerReserveBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelBidReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            };
            let b = new::MarketDealerCancelBidReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            };
            assert_eq!(
                old::MarketDealerCancelBidReservationReq::CMD,
                new::MarketDealerCancelBidReservationReq::CMD
            );
            assert_eq!(
                old::MarketDealerCancelBidReservationReq::NAME,
                new::MarketDealerCancelBidReservationReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelBidReservationReq");
            assert_eq!(
                old::MarketDealerCancelBidReservationReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelBidReservationReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelBidReservationReq::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelBidReservationReq::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelBidReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerCancelBidReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerCancelBidReservationOk::CMD,
                new::MarketDealerCancelBidReservationOk::CMD
            );
            assert_eq!(
                old::MarketDealerCancelBidReservationOk::NAME,
                new::MarketDealerCancelBidReservationOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelBidReservationOk");
            assert_eq!(
                old::MarketDealerCancelBidReservationOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelBidReservationOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelBidReservationOk::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelBidReservationOk::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerCancelBidReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerCancelBidReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerCancelBidReservationFail::CMD,
                new::MarketDealerCancelBidReservationFail::CMD
            );
            assert_eq!(
                old::MarketDealerCancelBidReservationFail::NAME,
                new::MarketDealerCancelBidReservationFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerCancelBidReservationFail");
            assert_eq!(
                old::MarketDealerCancelBidReservationFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerCancelBidReservationFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(
                    old::MarketDealerCancelBidReservationFail::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
                assert!(
                    new::MarketDealerCancelBidReservationFail::decode(&mut Reader::new(&wa[..cut])).is_err()
                );
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                pawn_id: 0x302F2E2D2C2B2A29,
            };
            let b = new::MarketDealerRegisterBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                pawn_id: 0x302F2E2D2C2B2A29,
            };
            assert_eq!(
                old::MarketDealerRegisterBidReq::CMD,
                new::MarketDealerRegisterBidReq::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterBidReq::NAME,
                new::MarketDealerRegisterBidReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterBidReq");
            assert_eq!(
                old::MarketDealerRegisterBidReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterBidReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterBidOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerRegisterBidOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerRegisterBidOk::CMD,
                new::MarketDealerRegisterBidOk::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterBidOk::NAME,
                new::MarketDealerRegisterBidOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterBidOk");
            assert_eq!(
                old::MarketDealerRegisterBidOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterBidOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerRegisterBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerRegisterBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerRegisterBidFail::CMD,
                new::MarketDealerRegisterBidFail::CMD
            );
            assert_eq!(
                old::MarketDealerRegisterBidFail::NAME,
                new::MarketDealerRegisterBidFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerRegisterBidFail");
            assert_eq!(
                old::MarketDealerRegisterBidFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerRegisterBidFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerRegisterBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerRegisterBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateBidPriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                max_dealing_price: 0x302F2E2D2C2B2A29,
                extra_bid_price: 0x3837363534333231,
            };
            let b = new::MarketDealerUpdateBidPriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                max_dealing_price: 0x302F2E2D2C2B2A29,
                extra_bid_price: 0x3837363534333231,
            };
            assert_eq!(
                old::MarketDealerUpdateBidPriceReq::CMD,
                new::MarketDealerUpdateBidPriceReq::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateBidPriceReq::NAME,
                new::MarketDealerUpdateBidPriceReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateBidPriceReq");
            assert_eq!(
                old::MarketDealerUpdateBidPriceReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateBidPriceReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateBidPriceReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateBidPriceReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateBidPriceOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerUpdateBidPriceOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerUpdateBidPriceOk::CMD,
                new::MarketDealerUpdateBidPriceOk::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateBidPriceOk::NAME,
                new::MarketDealerUpdateBidPriceOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateBidPriceOk");
            assert_eq!(
                old::MarketDealerUpdateBidPriceOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateBidPriceOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateBidPriceOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateBidPriceOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerUpdateBidPriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerUpdateBidPriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerUpdateBidPriceFail::CMD,
                new::MarketDealerUpdateBidPriceFail::CMD
            );
            assert_eq!(
                old::MarketDealerUpdateBidPriceFail::NAME,
                new::MarketDealerUpdateBidPriceFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerUpdateBidPriceFail");
            assert_eq!(
                old::MarketDealerUpdateBidPriceFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerUpdateBidPriceFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerUpdateBidPriceFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerUpdateBidPriceFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            };
            let b = new::MarketDealerAbandonBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            };
            assert_eq!(
                old::MarketDealerAbandonBidReq::CMD,
                new::MarketDealerAbandonBidReq::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonBidReq::NAME,
                new::MarketDealerAbandonBidReq::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonBidReq");
            assert_eq!(
                old::MarketDealerAbandonBidReq::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonBidReq::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonBidReq::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonBidOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            let b = new::MarketDealerAbandonBidOk {
                tid: 0x100F0E0D0C0B0A09,
            };
            assert_eq!(
                old::MarketDealerAbandonBidOk::CMD,
                new::MarketDealerAbandonBidOk::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonBidOk::NAME,
                new::MarketDealerAbandonBidOk::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonBidOk");
            assert_eq!(
                old::MarketDealerAbandonBidOk::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonBidOk::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonBidOk::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        {
            let a = old::MarketDealerAbandonBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: 0x1211,
            };
            let b = new::MarketDealerAbandonBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: new::MarketDealerFailReason(0x1211),
            };
            assert_eq!(
                old::MarketDealerAbandonBidFail::CMD,
                new::MarketDealerAbandonBidFail::CMD
            );
            assert_eq!(
                old::MarketDealerAbandonBidFail::NAME,
                new::MarketDealerAbandonBidFail::NAME
            );
            let (wa, wb) = (enc_old(&a), enc_new(&b));
            assert_eq!(wa, wb, "MarketDealerAbandonBidFail");
            assert_eq!(
                old::MarketDealerAbandonBidFail::decode(&mut Reader::new(&wb)).unwrap(),
                a
            );
            assert_eq!(
                new::MarketDealerAbandonBidFail::decode(&mut Reader::new(&wa)).unwrap(),
                b
            );
            for cut in 0..wa.len() {
                assert!(old::MarketDealerAbandonBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
                assert!(new::MarketDealerAbandonBidFail::decode(&mut Reader::new(&wa[..cut])).is_err());
            }
            count += 1;
        }
        assert_eq!(count, 51);
    }

    /// A text of `units` code units at the end of a body of `head` zero bytes.
    fn with_text(head: usize, units: usize, tail: usize) -> Vec<u8> {
        let mut body = vec![0u8; head];
        body.extend_from_slice(&i16::try_from(units).unwrap().to_le_bytes());
        body.extend_from_slice(&[0x41, 0x00].repeat(units));
        body.extend_from_slice(&vec![0u8; tail]);
        body
    }

    #[test]
    fn the_text_limits_are_the_same() {
        // (head bytes before the text, the limit, the bytes after the text)
        for (units, ok) in [(32, true), (33, false)] {
            // ReserveSaleReq: seller_world_name, then an empty seller_name and 16 bytes.
            let body = with_text(8 + 1 + 2 + 8 + 16, units, 2 + 16);
            assert_eq!(
                old::MarketDealerReserveSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            assert_eq!(
                new::MarketDealerReserveSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            // ReserveSaleReq: seller_name.
            let body = with_text(8 + 1 + 2 + 8 + 16 + 2, units, 16);
            assert_eq!(
                old::MarketDealerReserveSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            assert_eq!(
                new::MarketDealerReserveSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            // ReserveBidReq: bidder_world_name and bidder_name.
            let body = with_text(8 + 8 + 2 + 8 + 16, units, 2 + 8);
            assert_eq!(
                old::MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            assert_eq!(
                new::MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            let body = with_text(8 + 8 + 2 + 8 + 16 + 2, units, 8);
            assert_eq!(
                old::MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            assert_eq!(
                new::MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
        }
        for (units, ok) in [(1024, true), (1025, false)] {
            let body = with_text(8 * 4 + 4 + 5 + 8 + 4 + 2 + 4 + 4 + 2, units, 0);
            assert_eq!(
                old::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
            assert_eq!(
                new::MarketDealerRegisterSaleReq::decode(&mut Reader::new(&body)).is_ok(),
                ok
            );
        }
    }

    #[test]
    fn the_enums_are_the_same() {
        use crate::market_dealer_define as def;
        for v in 0..=0x100u16 {
            let name = new::MarketDealerFailReason(v).name();
            assert_eq!(
                name.is_some(),
                v <= def::MarketDealerFailReason::MARKETDEALER_GLOBAL_MAX.0
            );
        }
        assert_eq!(
            def::MarketDealerPacketCommand::MAX,
            new::MarketDealerPacketCommand::MAX
        );
        for v in 1..def::MarketDealerPacketCommand::MAX {
            assert!(new::command_name(v).is_some(), "{v}");
        }
    }
}
