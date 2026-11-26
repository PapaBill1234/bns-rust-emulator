//! Packets between an agent and MarketDealerDaemon (the agent port).
//!
//! Source: the format strings of the `Decompose` and `Send` calls in bns-lift
//! `src/Server/Economy/MarketDealerDaemon`. The lift has no `MarketDealerPacketCommand.h`: the command
//! enum is in `MarketDealerDefine.h`. The packets of the manager port are in [`crate::market_manager`].
//!
//! | Group | Packets |
//! | --- | --- |
//! | Hello | ❓ `MarketDealer_Hello*Cmd`. The handler and the command ids are not in the lift |
//! | Delivery status | `MarketDealer_UpdateStatusTo*Cmd` |
//! | Sale jobs | `MarketDealer_*Sale*Cmd` |
//! | Bid jobs | `MarketDealer_*Bid*Cmd` |
//!
//! This module has the packets that the MarketDealer core uses now. `JobContext.cpp` has format
//! strings for more commands (`Retrieve*`, `*Purchase*`, `*ReservationList*`). Add a packet here
//! when the core gets its handler.

mod ids;

use contract::wire::WStr;

pub use ids::*;

impl MarketDealerPacketCommand {
    /// PDB: the size of `MarketDealerPacketServerSideHandlerList` (76). A range value, not a command.
    pub const MAX: u16 = 76;
}

// ---- hello ----

packet! {
    /// ❓ The agent hello handler is not in the lift.
    /// The format follows `MarketManager_HelloReqCmd` and the members of `AgentChannel`.
    pub struct MarketDealerHelloReq: "MarketDealer_HelloReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_HELLO_REQ_CMD, "hhhhc" {
        /// C++: `marketdealerPacketVersion` ❓.
        pub marketdealer_packet_version: i16,
        /// C++: `economyCommonPacketVersion` ❓.
        pub economy_common_packet_version: i16,
        /// PDB: `AgentChannel::_agentWid`.
        pub agent_wid: u16,
        /// PDB: `AgentChannel::_connectionType`.
        pub connection_type: i8,
    }
}

packet! {
    /// ❓ The agent hello handler is not in the lift. The format follows `MarketManager_HelloOkCmd`.
    pub struct MarketDealerHelloOk: "MarketDealer_HelloOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_HELLO_OK_CMD, "h" {
    }
}

packet! {
    /// ❓ The agent hello handler is not in the lift. The format follows `MarketManager_HelloFailCmd`.
    pub struct MarketDealerHelloFail: "MarketDealer_HelloFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_HELLO_FAIL_CMD, "hh" {
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

// ---- delivery status ----

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToReportSuccessJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToReportSuccessReq: "MarketDealer_UpdateStatusToReportSuccessReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_REPORT_SUCCESS_REQ_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToReportSuccessJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToReportSuccessOk: "MarketDealer_UpdateStatusToReportSuccessOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_REPORT_SUCCESS_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToReportSuccessFail: "MarketDealer_UpdateStatusToReportSuccessFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_REPORT_SUCCESS_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPawnRemovalFailureJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToPawnRemovalFailureReq: "MarketDealer_UpdateStatusToPawnRemovalFailureReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_FAILURE_REQ_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPawnRemovalFailureJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToPawnRemovalFailureOk: "MarketDealer_UpdateStatusToPawnRemovalFailureOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_FAILURE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToPawnRemovalFailureFail: "MarketDealer_UpdateStatusToPawnRemovalFailureFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_FAILURE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPawnRemovalSuccessJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToPawnRemovalSuccessReq: "MarketDealer_UpdateStatusToPawnRemovalSuccessReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_SUCCESS_REQ_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPawnRemovalSuccessJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToPawnRemovalSuccessOk: "MarketDealer_UpdateStatusToPawnRemovalSuccessOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_SUCCESS_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToPawnRemovalSuccessFail: "MarketDealer_UpdateStatusToPawnRemovalSuccessFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_PAWN_REMOVAL_SUCCESS_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPostRegistrationFailureJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToPostRegistrationFailureReq: "MarketDealer_UpdateStatusToPostRegistrationFailureReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_FAILURE_REQ_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPostRegistrationFailureJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToPostRegistrationFailureOk: "MarketDealer_UpdateStatusToPostRegistrationFailureOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_FAILURE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToPostRegistrationFailureFail: "MarketDealer_UpdateStatusToPostRegistrationFailureFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_FAILURE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPostRegistrationSuccessJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToPostRegistrationSuccessReq: "MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_SUCCESS_REQ_CMD, "hqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
        /// C++: `_receiptId`. The receipt id of the post.
        pub receipt_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToPostRegistrationSuccessJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToPostRegistrationSuccessOk: "MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_SUCCESS_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToPostRegistrationSuccessFail: "MarketDealer_UpdateStatusToPostRegistrationSuccessFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_POST_REGISTRATION_SUCCESS_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToRetryReadyJob::Initialize` (read).
    pub struct MarketDealerUpdateStatusToRetryReadyReq: "MarketDealer_UpdateStatusToRetryReadyReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_RETRY_READY_REQ_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_deliveryId`.
        pub delivery_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateStatusToRetryReadyJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateStatusToRetryReadyOk: "MarketDealer_UpdateStatusToRetryReadyOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_RETRY_READY_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job (inlined in the agent handlers).
    /// The format follows the other `MarketDealer_*FailCmd` packets with a tid.
    pub struct MarketDealerUpdateStatusToRetryReadyFail: "MarketDealer_UpdateStatusToRetryReadyFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_STATUS_TO_RETRY_READY_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

// ---- sale jobs ----

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveSaleJob::Initialize` (0xb6d0, read).
    pub struct MarketDealerReserveSaleReq<'a>: "MarketDealer_ReserveSaleReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_SALE_REQ_CMD, "hqQhqossqii" {
        /// C++: `_tid`. The transaction id.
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
        pub seller_world_name: WStr<'a> [max 32],
        /// PDB: `_participantName` of the seller. At most 32 units.
        pub seller_name: WStr<'a> [max 32],
        /// PDB: `_saleInfo._salePrice`.
        pub sale_price: i64,
        /// C++: `concurrentSaleCountBonus`.
        pub concurrent_sale_count_bonus: i32,
        /// C++: `accumulatedSaleCountBonus`.
        pub accumulated_sale_count_bonus: i32,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveSaleJob::ReplySuccess` (send).
    pub struct MarketDealerReserveSaleOk: "MarketDealer_ReserveSaleOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_SALE_OK_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleInfo._saleId`. The id of the new sale.
        pub sale_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveSaleJob::ReplyFailure` (send).
    pub struct MarketDealerReserveSaleFail: "MarketDealer_ReserveSaleFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_SALE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `CancelSaleReservationJob::Initialize` (read).
    pub struct MarketDealerCancelSaleReservationReq: "MarketDealer_CancelSaleReservationReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_SALE_RESERVATION_REQ_CMD, "hqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_sellerPcId`.
        pub seller_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `CancelSaleReservationJob::ReplySuccess` (send).
    pub struct MarketDealerCancelSaleReservationOk: "MarketDealer_CancelSaleReservationOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_SALE_RESERVATION_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job. The format follows `ReserveSaleJob::ReplyFailure`.
    pub struct MarketDealerCancelSaleReservationFail: "MarketDealer_CancelSaleReservationFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_SALE_RESERVATION_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

fragment_head! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `RegisterSaleJob::Initialize` (0xc8a0, read).
    ///
    /// The `i` after the command id is the size field of the fragment frame. It is not a field.
    pub struct MarketDealerRegisterSaleReq<'a>: "MarketDealer_RegisterSaleReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_SALE_REQ_CMD, "hiqqqqiQcccQqihiiccs" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_sellerPcId`.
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
        pub item_xml_data: WStr<'a> [max 1024],
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `RegisterSaleJob::ReplySuccess` (send).
    pub struct MarketDealerRegisterSaleOk: "MarketDealer_RegisterSaleOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_SALE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job. The format follows `ReserveSaleJob::ReplyFailure`.
    pub struct MarketDealerRegisterSaleFail: "MarketDealer_RegisterSaleFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_SALE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateSalePriceJob::Initialize` (read).
    pub struct MarketDealerUpdateSalePriceReq: "MarketDealer_UpdateSalePriceReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_SALE_PRICE_REQ_CMD, "hqqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_sellerPcId`.
        pub seller_pc_id: i64,
        /// C++: `_newSalePrice`.
        pub new_sale_price: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateSalePriceJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateSalePriceOk: "MarketDealer_UpdateSalePriceOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_SALE_PRICE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateSalePriceJob::ReplyFailure` (send).
    pub struct MarketDealerUpdateSalePriceFail: "MarketDealer_UpdateSalePriceFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_SALE_PRICE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `AbandonSaleJob::Initialize` (read).
    pub struct MarketDealerAbandonSaleReq: "MarketDealer_AbandonSaleReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_SALE_REQ_CMD, "hqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_sellerPcId`.
        pub seller_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `AbandonSaleJob::ReplySuccess` (send).
    pub struct MarketDealerAbandonSaleOk: "MarketDealer_AbandonSaleOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_SALE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// ❓ The lift does not have `ReplyFailure` of this job. The format follows `ReserveSaleJob::ReplyFailure`.
    pub struct MarketDealerAbandonSaleFail: "MarketDealer_AbandonSaleFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_SALE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

// ---- bid jobs ----

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveBidJob::Initialize` (read).
    pub struct MarketDealerReserveBidReq<'a>: "MarketDealer_ReserveBidReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_BID_REQ_CMD, "hqqhqossq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// PDB: `_participantWid` of the bidder.
        pub bidder_wid: i16,
        /// PDB: `_participantPcId` of the bidder.
        pub bidder_pc_id: i64,
        /// PDB: `_participantAccountId` of the bidder.
        pub bidder_account_id: [u8; 16],
        /// PDB: `_participantWorldName` of the bidder. At most 32 units.
        pub bidder_world_name: WStr<'a> [max 32],
        /// PDB: `_participantName` of the bidder. At most 32 units.
        pub bidder_name: WStr<'a> [max 32],
        /// PDB: `_dealingPrice`.
        pub dealing_price: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveBidJob::ReplySuccess` (send).
    pub struct MarketDealerReserveBidOk: "MarketDealer_ReserveBidOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_BID_OK_CMD, "hqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `dealing._dealingId`. The id of the new bid.
        pub bid_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `ReserveBidJob::ReplyFailure` (send).
    pub struct MarketDealerReserveBidFail: "MarketDealer_ReserveBidFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_RESERVE_BID_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `CancelBidReservationJob::Initialize` (read).
    pub struct MarketDealerCancelBidReservationReq: "MarketDealer_CancelBidReservationReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_BID_RESERVATION_REQ_CMD, "hqqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_bidId`.
        pub bid_id: i64,
        /// C++: `_bidderPcId`.
        pub bidder_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `CancelBidReservationJob::ReplySuccess` (send).
    pub struct MarketDealerCancelBidReservationOk: "MarketDealer_CancelBidReservationOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_BID_RESERVATION_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `CancelBidReservationJob::ReplyFailure` (send).
    pub struct MarketDealerCancelBidReservationFail: "MarketDealer_CancelBidReservationFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_CANCEL_BID_RESERVATION_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `RegisterBidJob::Initialize` (read).
    pub struct MarketDealerRegisterBidReq: "MarketDealer_RegisterBidReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_BID_REQ_CMD, "hqqqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_bidId`.
        pub bid_id: i64,
        /// C++: `_bidderPcId`.
        pub bidder_pc_id: i64,
        /// PDB: `_pawnId`.
        pub pawn_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `RegisterBidJob::ReplySuccess` (send).
    pub struct MarketDealerRegisterBidOk: "MarketDealer_RegisterBidOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_BID_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `RegisterBidJob::ReplyFailure` (send).
    pub struct MarketDealerRegisterBidFail: "MarketDealer_RegisterBidFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_REGISTER_BID_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateBidPriceJob::Initialize` (read).
    pub struct MarketDealerUpdateBidPriceReq: "MarketDealer_UpdateBidPriceReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_BID_PRICE_REQ_CMD, "hqqqqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_bidId`.
        pub bid_id: i64,
        /// C++: `_bidderPcId`.
        pub bidder_pc_id: i64,
        /// PDB: `_maxDealingPrice`.
        pub max_dealing_price: i64,
        /// PDB: `_extraBidPrice`.
        pub extra_bid_price: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateBidPriceJob::ReplySuccess` (send).
    pub struct MarketDealerUpdateBidPriceOk: "MarketDealer_UpdateBidPriceOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_BID_PRICE_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `UpdateBidPriceJob::ReplyFailure` (send).
    pub struct MarketDealerUpdateBidPriceFail: "MarketDealer_UpdateBidPriceFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_UPDATE_BID_PRICE_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `AbandonBidJob::Initialize` (read).
    pub struct MarketDealerAbandonBidReq: "MarketDealer_AbandonBidReqCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_BID_REQ_CMD, "hqqqq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `_saleId`.
        pub sale_id: i64,
        /// C++: `_bidId`.
        pub bid_id: i64,
        /// C++: `_bidderPcId`.
        pub bidder_pc_id: i64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `AbandonBidJob::ReplySuccess` (send).
    pub struct MarketDealerAbandonBidOk: "MarketDealer_AbandonBidOkCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_BID_OK_CMD, "hq" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
    }
}

packet! {
    /// Site: `Economy/MarketDealerDaemon/JobContext.cpp`, `AbandonBidJob::ReplyFailure` (send).
    pub struct MarketDealerAbandonBidFail: "MarketDealer_AbandonBidFailCmd"
        = MarketDealerPacketCommand::MARKET_DEALER_ABANDON_BID_FAIL_CMD, "hqE" {
        /// C++: `_tid`. The transaction id.
        pub tid: u64,
        /// C++: `failReason`.
        pub fail_reason: MarketDealerFailReason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, check_record, w};
    use contract::wire::Command;

    #[test]
    fn market_dealer_hello_req_bytes() {
        check(
            command_name,
            &MarketDealerHelloReq {
                marketdealer_packet_version: 0x0A09,
                economy_common_packet_version: 0x1211,
                agent_wid: 0x1A19,
                connection_type: 0x21,
            },
            &[0x09, 0x0A, 0x11, 0x12, 0x19, 0x1A, 0x21],
        );
    }

    #[test]
    fn market_dealer_hello_ok_bytes() {
        check(command_name, &MarketDealerHelloOk {}, &[]);
    }

    #[test]
    fn market_dealer_hello_fail_bytes() {
        check(
            command_name,
            &MarketDealerHelloFail {
                fail_reason: MarketDealerFailReason(0x0A09),
            },
            &[0x09, 0x0A],
        );
    }

    #[test]
    fn market_dealer_update_status_to_report_success_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToReportSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_report_success_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToReportSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_report_success_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToReportSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_failure_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_failure_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_failure_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_success_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_success_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_pawn_removal_success_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPawnRemovalSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_failure_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationFailureReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_failure_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationFailureOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_failure_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationFailureFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_success_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationSuccessReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
                receipt_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_success_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationSuccessOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_post_registration_success_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToPostRegistrationSuccessFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_status_to_retry_ready_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToRetryReadyReq {
                tid: 0x100F0E0D0C0B0A09,
                delivery_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_update_status_to_retry_ready_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToRetryReadyOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_status_to_retry_ready_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateStatusToRetryReadyFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_reserve_sale_req_bytes() {
        check(
            command_name,
            &MarketDealerReserveSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_type: 0x11,
                seller_wid: 0x1A19,
                seller_pc_id: 0x2827262524232221,
                seller_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                seller_world_name: w(&[0x31, 0x00, 0x32, 0x00]),
                seller_name: w(&[0x39, 0x00, 0x3A, 0x00]),
                sale_price: 0x4847464544434241,
                concurrent_sale_count_bonus: 0x4C4B4A49,
                accumulated_sale_count_bonus: 0x54535251,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x19, 0x1A, 0x21, 0x22, 0x23, 0x24,
                0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33,
                0x34, 0x35, 0x36, 0x37, 0x38, 0x02, 0x00, 0x31, 0x00, 0x32, 0x00, 0x02, 0x00, 0x39, 0x00,
                0x3A, 0x00, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x51,
                0x52, 0x53, 0x54,
            ],
        );
    }

    #[test]
    fn market_dealer_reserve_sale_ok_bytes() {
        check(
            command_name,
            &MarketDealerReserveSaleOk {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_reserve_sale_fail_bytes() {
        check(
            command_name,
            &MarketDealerReserveSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_cancel_sale_reservation_req_bytes() {
        check(
            command_name,
            &MarketDealerCancelSaleReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn market_dealer_cancel_sale_reservation_ok_bytes() {
        check(
            command_name,
            &MarketDealerCancelSaleReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_cancel_sale_reservation_fail_bytes() {
        check(
            command_name,
            &MarketDealerCancelSaleReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_register_sale_req_bytes() {
        assert_eq!(
            command_name(MarketDealerRegisterSaleReq::CMD),
            Some(MarketDealerRegisterSaleReq::NAME)
        );
        check_record(
            &MarketDealerRegisterSaleReq {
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
                item_xml_data: w(&[0x11, 0x00, 0x12, 0x00]),
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x31, 0x39, 0x41, 0x49, 0x51, 0x59, 0x5A, 0x5B, 0x5C,
                0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x62, 0x63, 0x64, 0x69, 0x6A, 0x71, 0x72, 0x73, 0x74, 0x79,
                0x7A, 0x7B, 0x7C, 0x01, 0x09, 0x02, 0x00, 0x11, 0x00, 0x12, 0x00,
            ],
        );
    }

    #[test]
    fn market_dealer_register_sale_ok_bytes() {
        check(
            command_name,
            &MarketDealerRegisterSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_register_sale_fail_bytes() {
        check(
            command_name,
            &MarketDealerRegisterSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_sale_price_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateSalePriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
                new_sale_price: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_dealer_update_sale_price_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateSalePriceOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_sale_price_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateSalePriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_abandon_sale_req_bytes() {
        check(
            command_name,
            &MarketDealerAbandonSaleReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                seller_pc_id: 0x201F1E1D1C1B1A19,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
            ],
        );
    }

    #[test]
    fn market_dealer_abandon_sale_ok_bytes() {
        check(
            command_name,
            &MarketDealerAbandonSaleOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_abandon_sale_fail_bytes() {
        check(
            command_name,
            &MarketDealerAbandonSaleFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_reserve_bid_req_bytes() {
        check(
            command_name,
            &MarketDealerReserveBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bidder_wid: 0x1A19,
                bidder_pc_id: 0x2827262524232221,
                bidder_account_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                bidder_world_name: w(&[0x31, 0x00, 0x32, 0x00]),
                bidder_name: w(&[0x39, 0x00, 0x3A, 0x00]),
                dealing_price: 0x4847464544434241,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C,
                0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x02, 0x00, 0x31,
                0x00, 0x32, 0x00, 0x02, 0x00, 0x39, 0x00, 0x3A, 0x00, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46,
                0x47, 0x48,
            ],
        );
    }

    #[test]
    fn market_dealer_reserve_bid_ok_bytes() {
        check(
            command_name,
            &MarketDealerReserveBidOk {
                tid: 0x100F0E0D0C0B0A09,
                bid_id: 0x1817161514131211,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18,
            ],
        );
    }

    #[test]
    fn market_dealer_reserve_bid_fail_bytes() {
        check(
            command_name,
            &MarketDealerReserveBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_cancel_bid_reservation_req_bytes() {
        check(
            command_name,
            &MarketDealerCancelBidReservationReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_dealer_cancel_bid_reservation_ok_bytes() {
        check(
            command_name,
            &MarketDealerCancelBidReservationOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_cancel_bid_reservation_fail_bytes() {
        check(
            command_name,
            &MarketDealerCancelBidReservationFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_register_bid_req_bytes() {
        check(
            command_name,
            &MarketDealerRegisterBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                pawn_id: 0x302F2E2D2C2B2A29,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn market_dealer_register_bid_ok_bytes() {
        check(
            command_name,
            &MarketDealerRegisterBidOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_register_bid_fail_bytes() {
        check(
            command_name,
            &MarketDealerRegisterBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_update_bid_price_req_bytes() {
        check(
            command_name,
            &MarketDealerUpdateBidPriceReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
                max_dealing_price: 0x302F2E2D2C2B2A29,
                extra_bid_price: 0x3837363534333231,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
                0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn market_dealer_update_bid_price_ok_bytes() {
        check(
            command_name,
            &MarketDealerUpdateBidPriceOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_update_bid_price_fail_bytes() {
        check(
            command_name,
            &MarketDealerUpdateBidPriceFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn market_dealer_abandon_bid_req_bytes() {
        check(
            command_name,
            &MarketDealerAbandonBidReq {
                tid: 0x100F0E0D0C0B0A09,
                sale_id: 0x1817161514131211,
                bid_id: 0x201F1E1D1C1B1A19,
                bidder_pc_id: 0x2827262524232221,
            },
            &[
                0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
                0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26,
                0x27, 0x28,
            ],
        );
    }

    #[test]
    fn market_dealer_abandon_bid_ok_bytes() {
        check(
            command_name,
            &MarketDealerAbandonBidOk {
                tid: 0x100F0E0D0C0B0A09,
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10],
        );
    }

    #[test]
    fn market_dealer_abandon_bid_fail_bytes() {
        check(
            command_name,
            &MarketDealerAbandonBidFail {
                tid: 0x100F0E0D0C0B0A09,
                fail_reason: MarketDealerFailReason(0x1211),
            },
            &[0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12],
        );
    }

    #[test]
    fn text_limits() {
        use contract::wire::{Decode, Reader};
        // 33 units in a name of at most 32 units.
        let mut body = vec![0u8; 8 + 8 + 2 + 8 + 16];
        body.extend_from_slice(&33i16.to_le_bytes());
        body.extend_from_slice(&[0x41, 0x00].repeat(33));
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&[0; 8]);
        assert!(MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_err());
        body[42] = 32;
        body.truncate(body.len() - 12);
        body.extend_from_slice(&[0; 10]);
        assert!(MarketDealerReserveBidReq::decode(&mut Reader::new(&body)).is_ok());
    }

    #[test]
    fn command_names() {
        assert_eq!(command_name(0x1), Some("MarketDealer_HelloReqCmd"));
        assert_eq!(
            command_name(0x43),
            Some("MarketDealer_UpdateStatusToRetryReadyReqCmd")
        );
        assert_eq!(command_name(0), None);
        assert_eq!(command_name(MarketDealerPacketCommand::MAX), None);
    }
}
