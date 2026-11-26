//! PDB: `Participant`, `MarketStatement`, `DeliveryRelation`, `DealingInfo`,
//! `BidInfo`, `PurchaseInfo` (MarketDealerDaemon PDB).
//!
//! Source: bns-lift `Participant.h`, `MarketStatement.h`, `DeliveryRelation.h`
//! and `Dealings.h`. The C++ text arrays (`wchar_t[33]`, `[65]`, `[1025]`)
//! are `String` here. The decode step applies the C++ limits.

use crate::market_dealer_define::EconomyMarketDeliveryReason;

/// The C++ limit of a name: `wchar_t[33]`, 32 units and the NUL.
pub const MAX_NAME_UNITS: usize = 32;
/// The C++ limit of a statement title: `wchar_t[65]`.
pub const MAX_STATEMENT_TITLE_UNITS: usize = 64;
/// The C++ limit of a statement body and of the item XML: `wchar_t[1025]`.
pub const MAX_TEXT_UNITS: usize = 1024;

/// PDB: `Participant` (size 0xA8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Participant {
    /// PDB: `_participantWid`.
    pub participant_wid: i16,
    /// PDB: `_participantPcId`.
    pub participant_pc_id: i64,
    /// PDB: `_participantAccountId` (`id128`).
    pub participant_account_id: [u8; 16],
    /// PDB: `_participantWorldName`.
    pub participant_world_name: String,
    /// PDB: `_participantName`.
    pub participant_name: String,
}

/// PDB: `MarketStatement`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketStatement {
    /// PDB: `_statementTitle`.
    pub statement_title: String,
    /// PDB: `_statementBody`.
    pub statement_body: String,
}

/// PDB: `DeliveryRelation`. One row of `MarketDB::ExpireAuction`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryRelation {
    /// PDB: `_deliveryId`.
    pub delivery_id: i64,
    /// PDB: `_deliveryReason`.
    pub delivery_reason: i8,
    /// PDB: `_pawnOwnerServiceId`.
    pub pawn_owner_service_id: i64,
    /// PDB: `_pawnOwnerPcId`.
    pub pawn_owner_pc_id: i64,
    /// PDB: `_recipientPcId`.
    pub recipient_pc_id: i64,
    /// PDB: `_marketStatement`.
    pub market_statement: MarketStatement,
    /// PDB: `_moneyAmount`.
    pub money_amount: i64,
}

impl DeliveryRelation {
    /// LIFT: no PDB name. The reason as the enum type.
    #[must_use]
    pub const fn reason(&self) -> EconomyMarketDeliveryReason {
        EconomyMarketDeliveryReason(self.delivery_reason)
    }
}

/// PDB: `DealingInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DealingInfo {
    /// PDB: `_dealingId`.
    pub dealing_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_trader`.
    pub trader: Participant,
    /// PDB: `_dealingPrice`.
    pub dealing_price: i64,
}

/// PDB: `BidInfo::BidStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BidStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl BidStatus {
    pub const BIDSTATUS_INVALID_STATUS: Self = Self(0);
    pub const BIDSTATUS_RESERVING: Self = Self(1);
    pub const BIDSTATUS_BIDDING: Self = Self(2);
    pub const BIDSTATUS_BID_WINNER: Self = Self(3);
    pub const BIDSTATUS_BID_LOSER: Self = Self(4);
    pub const BIDSTATUS_RESERVATION_CANCELLATION: Self = Self(5);
    pub const BIDSTATUS_BID_ABANDONMENT: Self = Self(6);
    pub const BIDSTATUS_MAX: Self = Self(7);
}

/// PDB: `BidInfo`. Also the value of `BidContext` (the C++ context holds
/// only `_bidInfo`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BidInfo {
    /// PDB: `_dealingInfo`.
    pub dealing_info: DealingInfo,
    /// PDB: `_bidStatus`.
    pub bid_status: BidStatus,
}

/// PDB: `PurchaseInfo::PurchaseStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PurchaseStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl PurchaseStatus {
    pub const PURCHASESTATUS_INVALID_STATUS: Self = Self(0);
    pub const PURCHASESTATUS_RESERVING: Self = Self(1);
    pub const PURCHASESTATUS_BUYOUT: Self = Self(2);
    pub const PURCHASESTATUS_RESERVATION_CANCELLATION: Self = Self(3);
    pub const PURCHASESTATUS_MAX: Self = Self(4);
}

/// PDB: `PurchaseInfo`. Also the value of `PurchaseContext`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PurchaseInfo {
    /// PDB: `_dealingInfo`.
    pub dealing_info: DealingInfo,
    /// PDB: `_purchaseStatus`.
    pub purchase_status: PurchaseStatus,
}
