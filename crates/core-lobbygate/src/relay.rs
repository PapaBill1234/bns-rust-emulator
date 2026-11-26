//! The record copies from a LobbyD packet to a client packet.
//!
//! The C++ handlers read each record with `Decompose` into a local object and
//! write it to the client packet with `Compose`. The port reads the
//! `proto::lobby_lobby_gate` record and writes the `proto::lobby_gate` record.
// LIFT: no PDB name. The C++ code is inline in each handler of `LobbyDPacketHandler.cpp`
// and in the `Client::Send...Ok` functions of `Client.cpp`.

use contract::{Command, Decode, Reader};
use proto::lobby_gate::{
    LobbyGateAccountExpInfo, LobbyGateBroadcastCryptKey, LobbyGateGetCharacterInfoListOk,
    LobbyGateGetCharacterInfoListOkItem, LobbyGateGetServiceEntryListOkItem, LobbyGateGradeInfo,
    LobbyGateGradeLevelInfo, LobbyGateListGoodsOkGoods, LobbyGateListGoodsOkGoodsItem,
    LobbyGateListLobbyServiceItemInfoOk, LobbyGateLobbyServiceItem, LobbyGateLoginWithLobbyTokenOk,
    LobbyGateLoginWithLobbyTokenOkQuota, LobbyGateLoginWithNPTokenOk, LobbyGateLoginWithNPTokenOkTail,
    LobbyGateTakeGoodsOk,
};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAccountExpInfo, LobbyLobbyGateGetCharacterInfoListOk,
    LobbyLobbyGateGetCharacterInfoListOkItem, LobbyLobbyGateGetServiceEntryListOk,
    LobbyLobbyGateGetServiceEntryListOkItem, LobbyLobbyGateGradeInfo, LobbyLobbyGateGradeLevelInfo,
    LobbyLobbyGateListGoodsOk, LobbyLobbyGateListGoodsOkGoods, LobbyLobbyGateListGoodsOkGoodsItem,
    LobbyLobbyGateListLobbyServiceItemInfoOk, LobbyLobbyGateLobbyServiceItem,
    LobbyLobbyGateStartSessionWithLobbyTokenOk, LobbyLobbyGateStartSessionWithLobbyTokenOkQuota,
    LobbyLobbyGateStartSessionWithNPTokenOk, LobbyLobbyGateStartSessionWithNPTokenOkTail,
    LobbyLobbyGateTakeGoodsOk,
};
use proto::{Fields, FragmentPacket};

use crate::error::HandlerError;
use crate::world_list_manager::repeat_count;

/// Copies a repeat of records (`C...;`) from LobbyD to the client packet.
pub(crate) fn copy_repeat<'a, I: Decode<'a>, O: Fields>(
    r: &mut Reader<'a>,
    fp: &mut FragmentPacket,
    map: impl Fn(I) -> O,
) -> Result<usize, HandlerError> {
    fp.start_repeat()?;
    let count = repeat_count(r)?;
    for _ in 0..count {
        fp.compose(&map(I::decode(r)?))?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    Ok(count)
}

/// PDB: `GradeLevelInfo` (`"iiiii"`).
fn grade_level_info(v: LobbyLobbyGateGradeLevelInfo) -> LobbyGateGradeLevelInfo {
    LobbyGateGradeLevelInfo {
        level: v.level,
        score: v.score,
        min_level_score: v.min_level_score,
        max_level_score: v.max_level_score,
        max_grade_score: v.max_grade_score,
    }
}

/// PDB: `GradeInfo` (`"iiQiqq"`).
fn grade_info(v: LobbyLobbyGateGradeInfo) -> LobbyGateGradeInfo {
    LobbyGateGradeInfo {
        game_grade_key: v.game_grade_key,
        grade_id: v.grade_id,
        activation: v.activation,
        grade_count: v.grade_count,
        total_effective_from: v.effective_from,
        total_effective_to: v.effective_to,
    }
}

/// PDB: `AccountExpInfo` (`"qiq"`).
fn account_exp_info(v: LobbyLobbyGateAccountExpInfo) -> LobbyGateAccountExpInfo {
    LobbyGateAccountExpInfo {
        exp: v.exp,
        exp_quota_per_day: v.exp_quota_per_day,
        last_update_time: v.last_update_time,
    }
}

/// PDB: `LobbyServiceItem` (`"qqqiQ"`).
fn lobby_service_item(v: LobbyLobbyGateLobbyServiceItem) -> LobbyGateLobbyServiceItem {
    LobbyGateLobbyServiceItem {
        owner_pc_id: v.owner_pc_id,
        instance_id: v.instance_id,
        label_id: v.label_id,
        data_id: v.data_id,
        state: v.state,
    }
}

/// PDB: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` (LobbyGate 0xcd00): the
/// decode of `"qQoihCiiiii;CiiQiqq;Qqiqiq"` and the compose of
/// `LobbyGate_LoginWithNPTokenOkCmd` (the same fields, then format `K`).
///
/// `r` is after the head. Gives the packet in `fp`, not finalized.
pub(crate) fn login_with_np_token_ok(
    head: LobbyLobbyGateStartSessionWithNPTokenOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
    broadcast_key: &[u8],
) -> Result<(), HandlerError> {
    fp.reset(LobbyGateLoginWithNPTokenOk::CMD);
    fp.compose(&LobbyGateLoginWithNPTokenOk {
        cli_key: head.cli_key,
        create_initial_user_name: head.create_initial_user_name,
        info_gate_token: head.info_gate_token,
        info_gate_pub_addr: head.info_gate_pub_addr,
        info_gate_pub_port: head.info_gate_pub_port,
    })?;
    // ❓ The lift has no `IncRepeatCount` call in the 2 loops of this function and of
    // 0xf230. The port writes the counts that LobbyD sent.
    copy_repeat(r, fp, grade_level_info)?;
    copy_repeat(r, fp, grade_info)?;
    let tail = LobbyLobbyGateStartSessionWithNPTokenOkTail::decode(r)?;
    fp.compose(&LobbyGateLoginWithNPTokenOkTail {
        teen: tail.teen,
        closest_end_time: tail.closest_end_time,
        remain_jumping_character_creation_quota: tail.remain_jumping_character_creation_quota,
    })?;
    fp.compose(&account_exp_info(LobbyLobbyGateAccountExpInfo::decode(r)?))?;
    fp.compose(&LobbyGateBroadcastCryptKey { key: broadcast_key })?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate 0xf230): the
/// decode of `"qCiiiii;CiiQiqq;iqiq"` and the compose of
/// `LobbyGate_LoginWithLobbyTokenOkCmd` (the same fields, then format `K`).
pub(crate) fn login_with_lobby_token_ok(
    head: LobbyLobbyGateStartSessionWithLobbyTokenOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
    broadcast_key: &[u8],
) -> Result<(), HandlerError> {
    fp.reset(LobbyGateLoginWithLobbyTokenOk::CMD);
    fp.compose(&LobbyGateLoginWithLobbyTokenOk {
        cli_key: head.cli_key,
    })?;
    copy_repeat(r, fp, grade_level_info)?;
    copy_repeat(r, fp, grade_info)?;
    let quota = LobbyLobbyGateStartSessionWithLobbyTokenOkQuota::decode(r)?;
    fp.compose(&LobbyGateLoginWithLobbyTokenOkQuota {
        remain_jumping_character_creation_quota: quota.remain_jumping_character_creation_quota,
    })?;
    fp.compose(&account_exp_info(LobbyLobbyGateAccountExpInfo::decode(r)?))?;
    fp.compose(&LobbyGateBroadcastCryptKey { key: broadcast_key })?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_GetCharacterInfoListOk` (LobbyGate 0x10ab0) and
/// `Client::SendGetCharacterInfoListOk` (0x4520).
///
/// LobbyD format `"qqhCqohsbqQQi;"`, client format `"qhCqohsbqQQi;"`.
/// The string limits are the C++ buffers `characterName[33]` and
/// `characterData[1024]` (`LobbyGate/LobbyDPacketHandler.cpp`, lines 1150 to 1153).
pub(crate) fn get_character_info_list_ok(
    head: LobbyLobbyGateGetCharacterInfoListOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), HandlerError> {
    fp.reset(LobbyGateGetCharacterInfoListOk::CMD);
    fp.compose(&LobbyGateGetCharacterInfoListOk {
        now: head.now,
        time_zone_bias: head.time_zone_bias,
    })?;
    copy_repeat(r, fp, |c: LobbyLobbyGateGetCharacterInfoListOkItem<'_>| {
        LobbyGateGetCharacterInfoListOkItem {
            pc_id: c.pcid,
            slot_id: c.slotid,
            world_id: c.belonging_world,
            character_name: c.name,
            character_data: c.showcase,
            last_play_end_date: c.last_play_end_time,
            state: c.state,
            jumping_character_state: c.jumping_character_state,
            delete_remain_time: c.delete_remain_time,
        }
    })?;
    Ok(())
}

/// PDB: `GoodsItem::Setup` (LobbyGate 0x152a0) and `GoodsItem::Fetch` (0x153c0).
fn goods_item(v: LobbyLobbyGateListGoodsOkGoodsItem<'_>) -> LobbyGateListGoodsOkGoodsItem<'_> {
    LobbyGateListGoodsOkGoodsItem {
        item_number: v.item_number,
        item_amount: v.item_amount,
        item_data_id: v.item_data_id,
        customized_item_attribute_1: v.customized_item_attribute_1,
        customized_item_attribute_2: v.customized_item_attribute_2,
    }
}

/// PDB: `Goods::Setup` (LobbyGate 0x15520) and `Goods::Fetch` (0x15810).
/// C++ format: `"qiQQqqssissbbCiiibb;"`. The string limits are the C++ buffers
/// `senderDesc[51]`, `senderMessage[81]`, `goodsName[81]` and `goodsDesc[201]`
/// (`LobbyGate/LobbyGatePredefine.h`), less the end 0.
fn goods(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), HandlerError> {
    let v = LobbyLobbyGateListGoodsOkGoods::decode(r)?;
    fp.compose(&LobbyGateListGoodsOkGoods {
        goods_id: v.goods_id,
        goods_number: v.goods_number,
        is_refundable: v.is_refundable,
        use_refund_expiration_date: v.use_refund_expiration_date,
        refund_expiration_date: v.refund_expiration_date,
        delivery_date: v.delivery_date,
        sender_desc: v.sender_desc,
        sender_message: v.sender_message,
        goods_icon_id: v.goods_icon_id,
        goods_name: v.goods_name,
        goods_desc: v.goods_desc,
        goods_restriction_condition: v.goods_restriction_condition,
        customized_goods_attribute: v.customized_goods_attribute,
    })?;
    copy_repeat(r, fp, goods_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_ListGoodsOk` (LobbyGate 0x11060) and `Client::SendListGoodsOk` (0x4990).
pub(crate) fn list_goods_ok(
    _head: LobbyLobbyGateListGoodsOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), HandlerError> {
    fp.reset(proto::lobby_gate::LobbyGateListGoodsOk::CMD);
    fp.start_repeat()?;
    for _ in 0..repeat_count(r)? {
        goods(r, fp)?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_TakeGoodsOk` (LobbyGate 0x113e0) and `Client::SendTakeGoodsOk` (0x4b40).
pub(crate) fn take_goods_ok(
    head: LobbyLobbyGateTakeGoodsOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), HandlerError> {
    fp.reset(LobbyGateTakeGoodsOk::CMD);
    fp.compose(&LobbyGateTakeGoodsOk {
        goods_id: head.goods_id,
    })?;
    copy_repeat(r, fp, lobby_service_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_ListLobbyServiceItemInfoOk` (LobbyGate 0x117a0) and
/// `Client::SendListLobbyServiceItemInfoOk` (0x4d60).
pub(crate) fn list_lobby_service_item_info_ok(
    head: LobbyLobbyGateListLobbyServiceItemInfoOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), HandlerError> {
    fp.reset(LobbyGateListLobbyServiceItemInfoOk::CMD);
    fp.compose(&LobbyGateListLobbyServiceItemInfoOk {
        search_type: head.search_type,
        search_count: head.search_count,
    })?;
    copy_repeat(r, fp, lobby_service_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_GetServiceEntryListOk` (LobbyGate 0x11b60) and
/// `Client::SendGetServiceEntryListOk` (0x4f90).
pub(crate) fn get_service_entry_list_ok(
    _head: LobbyLobbyGateGetServiceEntryListOk,
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), HandlerError> {
    fp.reset(proto::lobby_gate::LobbyGateGetServiceEntryListOk::CMD);
    copy_repeat(r, fp, |e: LobbyLobbyGateGetServiceEntryListOkItem| {
        LobbyGateGetServiceEntryListOkItem {
            service_id: e.service_id,
            service_kind: e.service_type,
            item_instance_id: e.item_instance_id,
            target_slot_id: e.target_slot_id,
            target_world_id: e.target_world_id,
            hint1: e.hint1,
        }
    })?;
    Ok(())
}
