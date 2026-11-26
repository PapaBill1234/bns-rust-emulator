//! `LobbyGatePredefine.cpp`: the goods records of `ListGoodsOk`.
//!
//! The C++ reads each record into a `Goods` object (`Setup`) and then writes
//! it to the client packet (`Fetch`). The LobbyD form and the client form of
//! a record are the same, so the port reads and writes one field at a time
//! and keeps no object.

use contract::Reader;

use crate::error::HandlerError;
use crate::fragment_packet::FragmentPacket;
use crate::world_list_manager::repeat_count;

// LIFT: no PDB name. The buffer sizes in PDB `Goods` (`senderDesc[51]`,
// `senderMessage[81]`, `goodsName[81]`, `goodsDesc[201]`) less the end 0.
// ❓ The C++ `Decompose` limit can be the full buffer size.
const MAX_SENDER_DESC: usize = 50;
const MAX_SENDER_MESSAGE: usize = 80;
const MAX_GOODS_NAME: usize = 80;
const MAX_GOODS_DESC: usize = 200;

/// PDB: `GoodsItem::Setup` (LobbyGate 0x152a0) and `GoodsItem::Fetch` (0x153c0).
/// C++ format: `"iiibb"` (itemNumber, itemAmount, itemDataId,
/// customizedItemAttribute_1, customizedItemAttribute_2).
fn goods_item(r: &mut Reader<'_>, fp: &mut FragmentPacket<'_>) -> Result<(), HandlerError> {
    fp.i32(r.i32()?)?.i32(r.i32()?)?.i32(r.i32()?)?;
    fp.blob(r.blob()?)?.blob(r.blob()?)?;
    Ok(())
}

/// PDB: `Goods::Setup` (LobbyGate 0x15520) and `Goods::Fetch` (0x15810).
/// C++ format: `"qiQQqqssissbbCiiibb;"` (goodsId, goodsNumber, isRefundable,
/// useRefundExpirationDate, refundExpirationDate, deliveryDate, senderDesc,
/// senderMessage, goodsIconId, goodsName, goodsDesc,
/// goodsRestrictionCondition, customizedGoodsAttribute, the items).
pub(crate) fn goods(r: &mut Reader<'_>, fp: &mut FragmentPacket<'_>) -> Result<(), HandlerError> {
    fp.i64(r.i64()?)?
        .i32(r.i32()?)?
        .u8(r.u8()?)?
        .u8(r.u8()?)?
        .i64(r.i64()?)?
        .i64(r.i64()?)?;
    fp.wstr(r.wstr_max(MAX_SENDER_DESC)?)?
        .wstr(r.wstr_max(MAX_SENDER_MESSAGE)?)?;
    fp.i32(r.i32()?)?;
    fp.wstr(r.wstr_max(MAX_GOODS_NAME)?)?
        .wstr(r.wstr_max(MAX_GOODS_DESC)?)?;
    fp.blob(r.blob()?)?.blob(r.blob()?)?;
    fp.start_repeat()?;
    for _ in 0..repeat_count(r)? {
        goods_item(r, fp)?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count();
    Ok(())
}
