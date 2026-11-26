//! The enums of MarketDealerDaemon.
//!
//! Source: bns-lift `src/Server/Economy/MarketDealerDaemon/MarketDealerDefine.h`
//! and `src/Server/Packet/MarketManagerPacketCommand.h`. Each type is a newtype
//! over the wire type, so a peer value that has no name does not cause a panic.
//!
//! `MarketDealerFailReason` and `MarketDealerPacketCommand` are in
//! `proto::market_dealer`, with the packets of the agent port. This module exports them again.

pub use proto::market_dealer::{MarketDealerFailReason, MarketDealerPacketCommand};

/// PDB: `EconomyMarketDeliveryReason`. Wire and DB: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EconomyMarketDeliveryReason(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl EconomyMarketDeliveryReason {
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_INVALID_REASON`.
    pub const ECONOMY_MARKET_DELIVERYREASON_INVALID_REASON: Self = Self(0x0);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT: Self = Self(0x1);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_SUCCESS`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_SUCCESS: Self = Self(0x2);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_ABANDONMENT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_ABANDONMENT: Self = Self(0x3);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_PURCHASE_SUCCESS`.
    pub const ECONOMY_MARKET_DELIVERYREASON_PURCHASE_SUCCESS: Self = Self(0x4);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_WINNER`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_WINNER: Self = Self(0x5);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_LOSER`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_LOSER: Self = Self(0x6);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_ABANDONMENT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_ABANDONMENT: Self = Self(0x7);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_GLOBAL_MAX`.
    pub const ECONOMY_MARKET_DELIVERYREASON_GLOBAL_MAX: Self = Self(0x8);
}

/// PDB: `EconomySaleType`. Wire and DB: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EconomySaleType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl EconomySaleType {
    /// PDB: `ECONOMY_SALETYPE_INVALID_TYPE`.
    pub const ECONOMY_SALETYPE_INVALID_TYPE: Self = Self(0x0);
    /// PDB: `ECONOMY_SALETYPE_AUCTION`.
    pub const ECONOMY_SALETYPE_AUCTION: Self = Self(0x1);
    /// PDB: `ECONOMY_SALETYPE_INSTANT_SALE`.
    pub const ECONOMY_SALETYPE_INSTANT_SALE: Self = Self(0x2);
    /// PDB: `ECONOMY_SALETYPE_GLOBAL_MAX`.
    pub const ECONOMY_SALETYPE_GLOBAL_MAX: Self = Self(0x3);
}

/// PDB: `MarketDealerBidRankStatus`. Wire: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerBidRankStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerBidRankStatus {
    pub const MARKETDEALER_BIDRANKSTATUS_INVALID_STATUS: Self = Self(0);
    pub const MARKETDEALER_BIDRANKSTATUS_NO_SUCH_SALE: Self = Self(1);
    pub const MARKETDEALER_BIDRANKSTATUS_TOP_BIDDER: Self = Self(2);
    pub const MARKETDEALER_BIDRANKSTATUS_NO_TOP_BIDDER: Self = Self(3);
}

/// PDB: `MarketDealerOrderType`. Wire: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerOrderType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerOrderType {
    pub const MARKETDEALER_ORDERTYPE_INVALID_TYPE: Self = Self(0);
    pub const MARKETDEALER_ORDERTYPE_ASCENDING: Self = Self(1);
    pub const MARKETDEALER_ORDERTYPE_DESCENDING: Self = Self(2);
    pub const MARKETDEALER_ORDERTYPE_MAX_TYPE: Self = Self(3);
}

/// PDB: `MarketDealerSearchType`. Wire: 1 byte. "SERACH" is the PDB spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerSearchType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerSearchType {
    pub const MARKETDEALER_SEARCHTYPE_INVALID_TYPE: Self = Self(0);
    pub const MARKETDEALER_SEARCHTYPE_FIRST_SERACH: Self = Self(1);
    pub const MARKETDEALER_SEARCHTYPE_NEXT_SEARCH: Self = Self(2);
    pub const MARKETDEALER_SEARCHTYPE_PREV_SEARCH: Self = Self(3);
    pub const MARKETDEALER_SEARCHTYPE_MAX_TYPE: Self = Self(4);
}
