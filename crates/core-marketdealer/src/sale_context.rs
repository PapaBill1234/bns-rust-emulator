//! PDB: `SaleInfo`, `SaleItemInfo`, `SaleContext`, `SaleContextManager`
//! (SaleContext.obj) and `SaleTimeContextManager` (SaleTimeContext.obj).
//!
//! The C++ managers have `_bucketCount` maps, each with a lock. The Rust
//! managers have one map: the home shard owns all market state. The C++
//! `_lock` of a context is the `busy` flag: a DB job of the context is in
//! work.

use std::collections::{BTreeMap, BTreeSet};

use crate::dealings::{BidInfo, Participant, PurchaseInfo};
use crate::market_dealer_define::{EconomySaleType, MarketDealerFailReason};

/// PDB: `SaleInfo::SaleStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaleStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl SaleStatus {
    pub const SALESTATUS_INVALID_STATUS: Self = Self(0);
    pub const SALESTATUS_RESERVING: Self = Self(1);
    pub const SALESTATUS_SELLING: Self = Self(2);
    pub const SALESTATUS_SALE_TIMEOUT: Self = Self(3);
    pub const SALESTATUS_SOLDOUT: Self = Self(4);
    pub const SALESTATUS_RESERVATION_CANCELLATION: Self = Self(5);
    pub const SALESTATUS_SALE_ABANDONMENT: Self = Self(6);
    pub const SALESTATUS_SUSPENSION_OF_SALE: Self = Self(7);
    pub const SALESTATUS_MAX: Self = Self(8);
}

/// PDB: `SaleInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaleInfo {
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_saleType`.
    pub sale_type: i8,
    /// PDB: `_seller`.
    pub seller: Participant,
    /// PDB: `_salePrice`.
    pub sale_price: i64,
    /// PDB: `_unitPrice`.
    pub unit_price: i64,
    /// PDB: `_bidUnitPrice`.
    pub bid_unit_price: i64,
    /// PDB: `_topBidId`.
    pub top_bid_id: i64,
    /// PDB: `_topBidderPawnId`.
    pub top_bidder_pawn_id: i64,
    /// PDB: `_topBidder`.
    pub top_bidder: Participant,
    /// PDB: `_topBidPrice`.
    pub top_bid_price: i64,
    /// PDB: `_saleStatus`.
    pub sale_status: SaleStatus,
    /// PDB: `_saleExpirationTime`. Seconds (`_time64`).
    pub sale_expiration_time: i64,
}

/// PDB: `SaleItemInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaleItemInfo {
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
    /// PDB: `_itemXmlData`.
    pub item_xml_data: String,
}

/// PDB: `SaleContext`. `_lock` is [`SaleContext::busy`]. The bid and the
/// purchase lists have the PC id of the trader as key, as in the C++.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaleContext {
    /// PDB: `_lock`. `true` while a DB job of this sale is in work.
    pub busy: bool,
    /// PDB: `_saleInfo`.
    pub sale_info: SaleInfo,
    /// PDB: `_saleItemInfo`.
    pub sale_item_info: SaleItemInfo,
    /// PDB: `_bidList`. Key: the PC id of the bidder.
    pub bid_list: BTreeMap<i64, BidInfo>,
    /// PDB: `_bidCount`.
    pub bid_count: i32,
    /// PDB: `_purchaseList`. Key: the PC id of the purchaser.
    pub purchase_list: BTreeMap<i64, PurchaseInfo>,
}

impl SaleContext {
    /// PDB: `SaleContext::SaleContext(SaleInfo const&)` (0x2b080).
    #[must_use]
    pub fn new(sale_info: SaleInfo) -> Self {
        Self {
            sale_info,
            ..Self::default()
        }
    }

    /// PDB: `SaleContext::SaleContext(SaleInfo const&, SaleItemInfo const&)` (0x2b260).
    #[must_use]
    pub fn with_item(sale_info: SaleInfo, sale_item_info: SaleItemInfo) -> Self {
        Self {
            sale_info,
            sale_item_info,
            ..Self::default()
        }
    }

    /// LIFT: no PDB name. The sale type as the enum type.
    #[must_use]
    pub const fn sale_type(&self) -> EconomySaleType {
        EconomySaleType(self.sale_info.sale_type)
    }

    /// PDB: `SaleContext::DetermineUnitPrice` (0x2b880).
    #[must_use]
    pub fn determine_unit_price(sale_price: i64, item_amount: i32) -> Option<i64> {
        if sale_price <= 0 || item_amount <= 0 {
            tracing::error!(
                sale_price,
                item_amount,
                "[sale context], DetermineUnitPrice; invalid parameter"
            );
            return None;
        }
        Some((sale_price / i64::from(item_amount)).max(1))
    }

    /// PDB: `SaleContext::DetermineBidUnitPrice` (0x2b950). The C++ reads
    /// `_bidPriceUnitRatio` from the config; the caller gives it here.
    #[must_use]
    pub fn determine_bid_unit_price(sale_price: i64, bid_price_unit_ratio: i32) -> Option<i64> {
        if sale_price <= 0 {
            tracing::error!(
                sale_price,
                "[sale context], DetermineBidUnitPrice; invalid parameter"
            );
            return None;
        }
        // PARITY: the C++ uses double arithmetic (ratio / 100.0 * price) and
        // truncates.
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let price = (f64::from(bid_price_unit_ratio) / 100.0 * sale_price as f64) as i64;
        Some(price.max(1))
    }

    /// PDB: `SaleContext::SetTopBidInfo` (0x2ba20).
    pub fn set_top_bid_info(&mut self, new_top: &BidInfo) -> bool {
        let info = &mut self.sale_info;
        if info.top_bid_id == new_top.dealing_info.dealing_id
            || info.top_bid_price < new_top.dealing_info.dealing_price
        {
            info.top_bid_id = new_top.dealing_info.dealing_id;
            info.top_bidder_pawn_id = new_top.dealing_info.pawn_id;
            info.top_bidder = new_top.dealing_info.trader.clone();
            info.top_bid_price = new_top.dealing_info.dealing_price;
            return true;
        }
        tracing::error!(
            sale_id = info.sale_id,
            "[sale context], SetTopBidInfo; invalid parameter"
        );
        false
    }

    /// PDB: `SaleContext::GetBidContext` (0x2bb50).
    #[must_use]
    pub fn get_bid_context(&self, bidder_pc_id: i64) -> Option<&BidInfo> {
        if bidder_pc_id <= 0 {
            return None;
        }
        self.bid_list.get(&bidder_pc_id)
    }

    /// PDB: `SaleContext::IsBidding` (0x2bcf0).
    #[must_use]
    pub fn is_bidding(&self, bidder_pc_id: i64) -> bool {
        self.bid_list.contains_key(&bidder_pc_id)
    }

    /// PDB: `SaleContext::AddBidContext` (0x2be00). `false`: the bidder has
    /// a context already.
    pub fn add_bid_context(&mut self, bid_info: BidInfo) -> bool {
        let pc_id = bid_info.dealing_info.trader.participant_pc_id;
        if self.bid_list.contains_key(&pc_id) {
            return false;
        }
        self.bid_list.insert(pc_id, bid_info);
        true
    }

    /// PDB: `SaleContext::RemoveBidContext` (0x2bf30).
    pub fn remove_bid_context(&mut self, bidder_pc_id: i64) -> bool {
        self.bid_list.remove(&bidder_pc_id).is_some()
    }

    /// PDB: `SaleContext::GetPurchaseContext` (0x2c120).
    #[must_use]
    pub fn get_purchase_context(&self, purchaser_pc_id: i64) -> Option<&PurchaseInfo> {
        if purchaser_pc_id <= 0 {
            return None;
        }
        self.purchase_list.get(&purchaser_pc_id)
    }

    /// PDB: `SaleContext::IsPurchasing` (0x2c2c0).
    #[must_use]
    pub fn is_purchasing(&self, purchaser_pc_id: i64) -> bool {
        self.purchase_list.contains_key(&purchaser_pc_id)
    }

    /// PDB: `SaleContext::AddPurchaseContext` (0x2c3d0).
    pub fn add_purchase_context(&mut self, purchase_info: PurchaseInfo) -> bool {
        let pc_id = purchase_info.dealing_info.trader.participant_pc_id;
        if self.purchase_list.contains_key(&pc_id) {
            return false;
        }
        self.purchase_list.insert(pc_id, purchase_info);
        true
    }

    /// PDB: `SaleContext::RemovePurchaseContext` (0x2c500).
    pub fn remove_purchase_context(&mut self, purchaser_pc_id: i64) -> bool {
        self.purchase_list.remove(&purchaser_pc_id).is_some()
    }
}

impl SaleItemInfo {
    /// PDB: `SaleItemInfo::CheckItemDataValidity` (0x2af30).
    /// The C++ gives the literals 17, 18, 19 and 20.
    #[must_use]
    pub fn check_item_data_validity(&self) -> MarketDealerFailReason {
        let invalid = MarketDealerFailReason(17);
        if self.item_common_category <= 1 || self.item_common_category >= 7 {
            return invalid;
        }
        if self.item_first_category <= 0 || self.item_second_category <= 0 || self.item_third_category <= 0 {
            return invalid;
        }
        if self.item_type <= 0
            || self.item_type >= 4
            || self.item_exp < 0
            || self.item_amount <= 0
            || self.item_grade <= 0
            || self.item_equip_level <= 0
        {
            return invalid;
        }
        match self.item_type {
            1 => {
                if self.item_instance_id != 0
                    || self.item_data_id != 0
                    || self.item_level != 0
                    || !self.item_xml_data.is_empty()
                {
                    return MarketDealerFailReason(18);
                }
            }
            2 => {
                if self.item_instance_id <= 0
                    || self.item_data_id <= 0
                    || self.item_level <= 0
                    || !self.item_xml_data.is_empty()
                {
                    return MarketDealerFailReason(19);
                }
            }
            3 => {
                if self.item_instance_id <= 0
                    || self.item_data_id <= 0
                    || self.item_level <= 0
                    || self.item_xml_data.is_empty()
                {
                    return MarketDealerFailReason(20);
                }
            }
            _ => return invalid,
        }
        MarketDealerFailReason::MARKETDEALER_NO_ERROR
    }
}

/// PDB: `SaleContextManager`. One map on the home shard.
#[derive(Debug, Default)]
pub struct SaleContextManager {
    container: BTreeMap<i64, SaleContext>,
}

impl SaleContextManager {
    /// PDB: `SaleContextManager::GetContext` (0x2c880).
    #[must_use]
    pub fn get_context(&self, sale_id: i64) -> Option<&SaleContext> {
        self.container.get(&sale_id)
    }

    /// LIFT: no PDB name. The mutable form of `GetContext`.
    pub fn get_context_mut(&mut self, sale_id: i64) -> Option<&mut SaleContext> {
        self.container.get_mut(&sale_id)
    }

    /// PDB: `SaleContextManager::AddContext` (0x2caf0). `false`: the id is
    /// not valid or the map has the id already.
    pub fn add_context(&mut self, sale_context: SaleContext) -> bool {
        let sale_id = sale_context.sale_info.sale_id;
        if sale_id <= 0 || self.container.contains_key(&sale_id) {
            return false;
        }
        self.container.insert(sale_id, sale_context);
        true
    }

    /// PDB: `SaleContextManager::RemoveContext` (0x2cd50).
    pub fn remove_context(&mut self, sale_id: i64) -> Option<SaleContext> {
        self.container.remove(&sale_id)
    }

    /// PDB: `_contextCount`.
    #[must_use]
    pub fn context_count(&self) -> usize {
        self.container.len()
    }
}

/// PDB: `CompoundKey`. The order is the C++ `operator<`: the expiration
/// time first, then the sale id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompoundKey {
    /// PDB: `_saleExpirationTime`.
    pub sale_expiration_time: i64,
    /// PDB: `_saleId`.
    pub sale_id: i64,
}

/// PDB: `SaleTimeContextManager`. The C++ value `SaleTimeContext` holds the
/// sale id, the sale type and a pointer to the sale context. The Rust set
/// has only the key; the timer reads the rest from [`SaleContextManager`].
#[derive(Debug, Default)]
pub struct SaleTimeContextManager {
    container: BTreeSet<CompoundKey>,
}

impl SaleTimeContextManager {
    /// PDB: `SaleTimeContextManager::AddContext` (0x2da50).
    pub fn add_context(&mut self, sale_id: i64, expiration_time: i64) -> bool {
        if sale_id <= 0 {
            return false;
        }
        self.container.insert(CompoundKey {
            sale_expiration_time: expiration_time,
            sale_id,
        })
    }

    /// PDB: `SaleTimeContextManager::RemoveContext` (0x2dd30).
    pub fn remove_context(&mut self, sale_id: i64, expiration_time: i64) -> bool {
        self.container.remove(&CompoundKey {
            sale_expiration_time: expiration_time,
            sale_id,
        })
    }

    /// LIFT: no PDB name. The keys with an expiration time before
    /// `current_time`, in key order (the loop of
    /// `TimeoutTimer::checkSaleExpiration`, 0x31b10).
    pub fn expired(&self, current_time: i64) -> impl Iterator<Item = CompoundKey> + '_ {
        self.container
            .iter()
            .copied()
            .take_while(move |key| key.sale_expiration_time < current_time)
    }

    /// PDB: `_contextCount`.
    #[must_use]
    pub fn context_count(&self) -> usize {
        self.container.len()
    }
}
