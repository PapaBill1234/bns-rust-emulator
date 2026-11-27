//! The goods of the account inventory. C++ file: `AccountInventory.cpp`, types from `LobbyGoodsTypes.h`.

use contract::{EncodeError, WStr};
use proto::FragmentPacket;
use proto::lobby_lobby_gate::{LobbyLobbyGateListGoodsOkGoods, LobbyLobbyGateListGoodsOkGoodsItem};

/// PDB: `GoodsItem`. One item of one goods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoodsItem {
    /// PDB: `itemNumber`.
    pub item_number: u32,
    /// PDB: `itemAmount`.
    pub item_amount: i32,
    /// PDB: `itemDataId`.
    pub item_data_id: u32,
    /// PDB: `customizedItemAttribute_1`, `customizedItemAttribute_1_Size` bytes.
    pub customized_item_attribute_1: Vec<u8>,
    /// PDB: `customizedItemAttribute_2`, `customizedItemAttribute_2_Size` bytes.
    pub customized_item_attribute_2: Vec<u8>,
}

impl GoodsItem {
    /// PDB: `GoodsItem::Fetch` (LobbyDaemon 0x5e60).
    ///
    /// LIFT: `AccountInventory.cpp` is a stub in the lift. // ❓ the field order is the one that LobbyGate reads
    /// (`HandleLobbyLobbyGate_ListGoodsOk`); the frame split of the LobbyDaemon body is not known.
    ///
    /// # Errors
    ///
    /// A field does not fit.
    pub fn fetch(&self, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
        fp.compose(&LobbyLobbyGateListGoodsOkGoodsItem {
            item_number: self.item_number.cast_signed(),
            item_amount: self.item_amount,
            item_data_id: self.item_data_id.cast_signed(),
            customized_item_attribute_1: &self.customized_item_attribute_1,
            customized_item_attribute_2: &self.customized_item_attribute_2,
        })
    }
}

/// PDB: `Goods`. One goods of the account inventory. The strings are UTF-16LE bytes with no terminator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Goods {
    /// PDB: `goodsId`.
    pub goods_id: u64,
    /// PDB: `goodsNumber`.
    pub goods_number: i32,
    /// PDB: `isRefundable`.
    pub is_refundable: u8,
    /// PDB: `useRefundExpirationDate`.
    pub use_refund_expiration_date: u8,
    /// PDB: `refundExpirationDate`.
    pub refund_expiration_date: i64,
    /// PDB: `deliveryDate`.
    pub delivery_date: i64,
    /// PDB: `senderDesc` (`wchar_t[51]`).
    pub sender_desc: Vec<u8>,
    /// PDB: `senderMessage` (`wchar_t[81]`).
    pub sender_message: Vec<u8>,
    /// PDB: `goodsIconId`.
    pub goods_icon_id: i32,
    /// PDB: `goodsName` (`wchar_t[81]`).
    pub goods_name: Vec<u8>,
    /// PDB: `goodsDesc` (`wchar_t[201]`).
    pub goods_desc: Vec<u8>,
    /// PDB: `goodsRestrictionCondition`, `goodsRestrictionConditionSize` bytes.
    pub goods_restriction_condition: Vec<u8>,
    /// PDB: `customizedGoodsAttribute`, `customizedGoodsAttributeSize` bytes.
    pub customized_goods_attribute: Vec<u8>,
    /// PDB: `goodsItemList`, `goodsItemCount` items.
    pub goods_item_list: Vec<GoodsItem>,
}

/// A UTF-16LE view of owned bytes. An odd length (not possible from a decoded packet) is an encode error.
fn wstr(bytes: &[u8]) -> Result<WStr<'_>, EncodeError> {
    WStr::from_bytes(bytes).ok_or(EncodeError::TooLong)
}

impl Goods {
    /// PDB: `Goods::Fetch` (LobbyDaemon 0x6010). Writes the goods and its item list into `fp`.
    ///
    /// LIFT: `AccountInventory.cpp` is a stub in the lift. // ❓ the field order is the one that LobbyGate reads
    /// (`HandleLobbyLobbyGate_ListGoodsOk`); the frame split of the LobbyDaemon body is not known.
    ///
    /// # Errors
    ///
    /// A field does not fit.
    pub fn fetch(&self, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
        fp.compose(&LobbyLobbyGateListGoodsOkGoods {
            goods_id: self.goods_id,
            goods_number: self.goods_number,
            is_refundable: self.is_refundable,
            use_refund_expiration_date: self.use_refund_expiration_date,
            refund_expiration_date: self.refund_expiration_date,
            delivery_date: self.delivery_date,
            sender_desc: wstr(&self.sender_desc)?,
            sender_message: wstr(&self.sender_message)?,
            goods_icon_id: self.goods_icon_id,
            goods_name: wstr(&self.goods_name)?,
            goods_desc: wstr(&self.goods_desc)?,
            goods_restriction_condition: &self.goods_restriction_condition,
            customized_goods_attribute: &self.customized_goods_attribute,
        })?;
        fp.start_repeat()?;
        for item in &self.goods_item_list {
            item.fetch(fp)?;
            fp.inc_repeat_count()?;
        }
        fp.pop_repeat_count()
    }
}
