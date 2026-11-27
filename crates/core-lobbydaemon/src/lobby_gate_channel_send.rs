//! The send functions of `LobbyGateChannel` that the session, NP, account inventory and charge paths use.
//! C++ file: `LobbyGateChannel.cpp`.
//!
//! LIFT: a second `impl LobbyGateChannel` block. It keeps the edits to `lobby_gate_channel.rs` small.

use contract::{Command, Cx, WStr};
use proto::Repeat;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAccountExpInfo, LobbyLobbyGateAccountInventoryNotify, LobbyLobbyGateBindCharacterSlotFail,
    LobbyLobbyGateCancelWaitCharacterDeletionFail, LobbyLobbyGateCancelWaitCharacterDeletionOk,
    LobbyLobbyGateChangedGradeLevelNotify, LobbyLobbyGateChangedGradeNotify,
    LobbyLobbyGateCreateCharacterFail, LobbyLobbyGateCreateCharacterOk, LobbyLobbyGateDeleteCharacterFail,
    LobbyLobbyGateDeleteCharacterOk, LobbyLobbyGateEndWaitCharacterDeletionNotify,
    LobbyLobbyGateEndWaitNotify,
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail,
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk, LobbyLobbyGateFailReason,
    LobbyLobbyGateGetChargeInfoFail, LobbyLobbyGateGetChargeInfoOk, LobbyLobbyGateGetEnterWorldTokenFail,
    LobbyLobbyGateGetEnterWorldTokenOk, LobbyLobbyGateGetGoodsCountFail, LobbyLobbyGateGetGoodsCountOk,
    LobbyLobbyGateGetLobbyServiceItemInfoFail, LobbyLobbyGateGetLobbyServiceItemInfoOk,
    LobbyLobbyGateGetWaitInfoFail, LobbyLobbyGateGetWaitInfoOk, LobbyLobbyGateGiveupWaitFail,
    LobbyLobbyGateGiveupWaitOk, LobbyLobbyGateInitSessionWithNPTokenFail,
    LobbyLobbyGateInitSessionWithNPTokenOk, LobbyLobbyGateListGoodsFail, LobbyLobbyGateListGoodsOk,
    LobbyLobbyGateListLobbyServiceItemInfoFail, LobbyLobbyGateListLobbyServiceItemInfoOk,
    LobbyLobbyGateLobbyServiceItem, LobbyLobbyGateRecoverCharacterFail, LobbyLobbyGateRecoverCharacterOk,
    LobbyLobbyGateStartSessionWithNPTokenFail, LobbyLobbyGateStartSessionWithNPTokenOk,
    LobbyLobbyGateStartSessionWithNPTokenOkTail, LobbyLobbyGateStartWaitNotify, LobbyLobbyGateTakeGoodsFail,
    LobbyLobbyGateTakeGoodsOk, LobbyLobbyGateWaitQueueInfo,
};

use crate::account_inventory::Goods;
use crate::character::ClientState;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::{Job, Msg};
use bloodlib::string_util::Id128;

/// The state code that the client reads in a character fail packet.
///
/// LIFT: no PDB name. Inlined in `SendDeleteCharacterFail` (0xbd130), `SendCancelWaitCharacterDeletionFail`
/// (0xbd330) and `SendRecoverCharacterFail` (0xbe2d0).
const fn client_state_code(state: ClientState) -> u8 {
    match state {
        ClientState::CLIENTSTATE_IN_USUAL => 1,
        ClientState::CLIENTSTATE_IN_WAIT_DELETION => 2,
        ClientState::CLIENTSTATE_IN_STUCK => 3,
        _ => 0,
    }
}

/// The reason code of `ChangedGradeNotify`. Other text (and empty text) gives 0.
///
/// LIFT: no PDB name. Inlined in `SendChangedGradeNotify` (0xc07e0).
fn grade_reason_code(reason: &str) -> u8 {
    match reason {
        "Activated" => 1,
        "ActivatedWithAdding" => 2,
        "Added" => 3,
        "Deleted" => 4,
        "DeletedAndExhausted" => 5,
        _ => 0,
    }
}

/// The arguments of [`LobbyGateChannel::send_create_character_ok`].
///
/// LIFT: no PDB name. The C++ function has eleven arguments; this struct holds the character fields.
#[derive(Clone, Copy, Debug)]
pub struct CreatedCharacter<'a> {
    /// C++: `pcId`.
    pub pc_id: u64,
    /// C++: `slotid`.
    pub slotid: Id128,
    /// C++: `wid`.
    pub wid: i16,
    /// C++: `characterName` (UTF-16LE).
    pub character_name: WStr<'a>,
    /// C++: `showcaseData`, `showcaseDataSize` bytes.
    pub showcase_data: &'a [u8],
    /// C++: `lastPlayEndDate`.
    pub last_play_end_date: i64,
    /// C++: `jumpingCharacterState`.
    pub jumping_character_state: u8,
    /// C++: `deleteRemainTime`. The C++ changes it to an `int`.
    pub delete_remain_time: i64,
}

/// The arguments of [`LobbyGateChannel::send_start_session_with_np_token_ok`].
///
/// LIFT: no PDB name. The C++ function has eleven arguments.
#[derive(Clone, Copy, Debug)]
pub struct NpSessionStart<'a> {
    /// C++: `createInitialUserName`.
    pub create_initial_user_name: u8,
    /// C++: `infoGateToken`.
    pub info_gate_token: Id128,
    /// C++: `infoGatePubAddr`.
    pub info_gate_pub_addr: u32,
    /// C++: `infoGatePubPort`.
    pub info_gate_pub_port: u16,
    /// C++: `teen`.
    pub teen: bool,
    /// C++: `closestEndTime`.
    pub closest_end_time: i64,
    /// C++: `remainJumpingCharacterCreationQuota`.
    pub remain_jumping_character_creation_quota: i32,
    /// C++: `accExpInfo._info`.
    pub acc_exp_info: &'a LobbyLobbyGateAccountExpInfo,
}

/// The arguments of [`LobbyGateChannel::send_get_charge_info_ok`].
///
/// LIFT: no PDB name. The C++ function has ten arguments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChargeInfo {
    /// C++: `chargeBaseType`.
    pub charge_base_type: u8,
    /// C++: `personalInfo`.
    pub personal_info: u8,
    /// C++: `remainPlayTime`.
    pub remain_play_time: i32,
    /// C++: `reservations`.
    pub reservations: i16,
    /// C++: `valueType`.
    pub value_type: u8,
    /// C++: `itemId`.
    pub item_id: u32,
    /// C++: `computationBasis`.
    pub computation_basis: u8,
    /// C++: `pcCafeInfo`.
    pub pc_cafe_info: u8,
    /// C++: `ipKind`.
    pub ip_kind: u8,
}

/// The arguments of [`LobbyGateChannel::send_changed_grade_notify`].
///
/// LIFT: no PDB name. The C++ function has eight arguments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangedGrade<'a> {
    /// C++: `gameGradeKey`.
    pub game_grade_key: i32,
    /// C++: `gradeId`.
    pub grade_id: i32,
    /// C++: `activation`.
    pub activation: bool,
    /// C++: `gradeCount`.
    pub grade_count: i32,
    /// C++: `totalEffectiveFrom`.
    pub total_effective_from: i64,
    /// C++: `totalEffectiveTo`.
    pub total_effective_to: i64,
    /// C++: `reason`. Empty for a null pointer.
    pub reason: &'a str,
}

/// The arguments of [`LobbyGateChannel::send_changed_grade_level_notify`].
///
/// LIFT: no PDB name. PDB fields of `_StsMsgNotifyGradeNotifyScoreChanged`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangedGradeLevel {
    /// C++: `levelId`.
    pub level_id: i32,
    /// C++: `accumulateGradeScore`.
    pub accumulate_grade_score: i32,
    /// C++: `minimumLevelScore`.
    pub minimum_level_score: i32,
    /// C++: `maximumLevelScore`.
    pub maximum_level_score: i32,
    /// C++: `maximumGradeScore`.
    pub maximum_grade_score: i32,
}

/// PDB: `WaitInfo`. The wait queue state of one client.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitInfo<'a> {
    /// PDB: `turn`.
    pub turn: i32,
    /// PDB: `avg`. The C++ changes it to an `int`.
    pub avg: i32,
    /// PDB: `waitQueueInfo`, `waitQueueInfoCount` items.
    pub wait_queue_info: &'a [LobbyLobbyGateWaitQueueInfo],
}

impl LobbyGateChannel {
    /// PDB: `LobbyGateChannel::SendInitSessionWithNPTokenOk` (LobbyDaemon 0xbbe90).
    pub fn send_init_session_with_np_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        gatekey: u64,
        clikey: u64,
        nptoken: Id128,
        portal_account_id: Id128,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateInitSessionWithNPTokenOk {
                gate_key: gatekey,
                cli_key: clikey,
                np_token: nptoken.0,
                portal_account_id: portal_account_id.0,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendInitSessionWithNPTokenFail` (LobbyDaemon 0xbbfb0).
    pub fn send_init_session_with_np_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        gatekey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateInitSessionWithNPTokenFail {
                gate_key: gatekey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendStartSessionWithNPTokenOk` (LobbyDaemon 0xbc220).
    /// Fragment format `"hiqQoihCiiiii;CiiQiqq;Qqiqiq"`.
    ///
    /// LIFT: `GradeService` is not ported. The two grade lists are empty; this is the C++ form for
    /// `enableGrade == false`. // ❓ the form for `enableGrade == true` (`GradeService::FetchGradeLevel`,
    /// `GradeService::FetchGameGradeList`) waits for the port of `GradeService`.
    pub fn send_start_session_with_np_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        start: &NpSessionStart<'_>,
    ) -> bool {
        self.send_fragment(
            cx,
            LobbyLobbyGateStartSessionWithNPTokenOk::CMD,
            LobbyLobbyGateStartSessionWithNPTokenOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOk {
                    cli_key: clikey,
                    create_initial_user_name: start.create_initial_user_name,
                    info_gate_token: start.info_gate_token.0,
                    info_gate_pub_addr: start.info_gate_pub_addr.cast_signed(),
                    info_gate_pub_port: start.info_gate_pub_port.cast_signed(),
                })?;
                // The grade level list.
                fp.start_repeat()?;
                fp.pop_repeat_count()?;
                // The grade list.
                fp.start_repeat()?;
                fp.pop_repeat_count()?;
                fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOkTail {
                    teen: u8::from(start.teen),
                    closest_end_time: start.closest_end_time,
                    remain_jumping_character_creation_quota: start.remain_jumping_character_creation_quota,
                })?;
                fp.compose(start.acc_exp_info)
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendStartSessionWithNPTokenFail` (LobbyDaemon 0xbc540).
    pub fn send_start_session_with_np_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateStartSessionWithNPTokenFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendCreateCharacterOk` (LobbyDaemon 0xbcdd0). The C++ writes state 1 and a 0
    /// field.
    pub fn send_create_character_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        character: &CreatedCharacter<'_>,
    ) -> bool {
        // PARITY: `static_cast<int>(deleteRemainTime)` keeps the low 32 bits.
        #[expect(clippy::cast_possible_truncation, reason = "C++ static_cast<int>")]
        let delete_remain_time = character.delete_remain_time as i32;
        self.send(
            cx,
            &LobbyLobbyGateCreateCharacterOk {
                cli_key: clikey,
                pc_id: character.pc_id,
                slot: character.slotid.0,
                wid: character.wid,
                character_name: character.character_name,
                showcase_data: character.showcase_data,
                last_play_end_date: character.last_play_end_date,
                state: 1,
                jumping_character_state: character.jumping_character_state,
                unknown_0: 0,
                delete_remain_time,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendCreateCharacterFail` (LobbyDaemon 0xbcf40).
    pub fn send_create_character_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateCreateCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendDeleteCharacterOk` (LobbyDaemon 0xbd030).
    pub fn send_delete_character_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        delete_action_type: u8,
        delete_remain_time: i32,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateDeleteCharacterOk {
                cli_key: clikey,
                slot: slotid.0,
                delete_action_type,
                delete_remain_time,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendDeleteCharacterFail` (LobbyDaemon 0xbd130).
    pub fn send_delete_character_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        state: ClientState,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateDeleteCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendCancelWaitCharacterDeletionOk` (LobbyDaemon 0xbd250).
    pub fn send_cancel_wait_character_deletion_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateCancelWaitCharacterDeletionOk {
                cli_key: clikey,
                slot: slotid.0,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendCancelWaitCharacterDeletionFail` (LobbyDaemon 0xbd330).
    pub fn send_cancel_wait_character_deletion_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        state: ClientState,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateCancelWaitCharacterDeletionFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendEndWaitCharacterDeletionNotify` (LobbyDaemon 0xbd450).
    pub fn send_end_wait_character_deletion_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateEndWaitCharacterDeletionNotify {
                cli_key: clikey,
                slot: slotid.0,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetEnterWorldTokenFail` (LobbyDaemon 0xbd530).
    pub fn send_get_enter_world_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetEnterWorldTokenFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetEnterWorldTokenOk` (LobbyDaemon 0xbd600).
    pub fn send_get_enter_world_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        token: u64,
        world_id: i16,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetEnterWorldTokenOk {
                cli_key: clikey,
                token,
                world_id,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendStartWaitNotify` (LobbyDaemon 0xbd6e0).
    pub fn send_start_wait_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        waitinfo: &WaitInfo<'_>,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateStartWaitNotify {
                cli_key: clikey,
                turn: waitinfo.turn,
                avg: waitinfo.avg,
                wait_queue_info: Repeat::Items(waitinfo.wait_queue_info),
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetWaitInfoOk` (LobbyDaemon 0xbd9c0).
    pub fn send_get_wait_info_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        waitinfo: &WaitInfo<'_>,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetWaitInfoOk {
                cli_key: clikey,
                turn: waitinfo.turn,
                avg: waitinfo.avg,
                wait_queue_info: Repeat::Items(waitinfo.wait_queue_info),
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetWaitInfoFail` (LobbyDaemon 0xbdca0).
    pub fn send_get_wait_info_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetWaitInfoFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGiveupWaitOk` (LobbyDaemon 0xbdd70).
    pub fn send_giveup_wait_ok(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64) -> bool {
        self.send(cx, &LobbyLobbyGateGiveupWaitOk { cli_key: clikey })
    }

    /// PDB: `LobbyGateChannel::SendGiveupWaitFail` (LobbyDaemon 0xbde30).
    pub fn send_giveup_wait_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGiveupWaitFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendEndWaitNotify` (LobbyDaemon 0xbdf00).
    pub fn send_end_wait_notify(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, token: u64) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateEndWaitNotify {
                cli_key: clikey,
                token,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetChargeInfoOk` (LobbyDaemon 0xbdfd0).
    pub fn send_get_charge_info_ok(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, info: &ChargeInfo) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetChargeInfoOk {
                cli_key: clikey,
                charge_base_type: info.charge_base_type,
                personal_info: info.personal_info,
                remain_play_time: info.remain_play_time,
                reservations: info.reservations,
                value_type: info.value_type,
                item_id: info.item_id.cast_signed(),
                computation_basis: info.computation_basis,
                pc_cafe_info: info.pc_cafe_info,
                ip_kind: info.ip_kind,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetChargeInfoFail` (LobbyDaemon 0xbe120).
    pub fn send_get_charge_info_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetChargeInfoFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendRecoverCharacterOk` (LobbyDaemon 0xbe1f0).
    pub fn send_recover_character_ok(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, slotid: Id128) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateRecoverCharacterOk {
                cli_key: clikey,
                slot: slotid.0,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendRecoverCharacterFail` (LobbyDaemon 0xbe2d0).
    pub fn send_recover_character_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        state: ClientState,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateRecoverCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendBindCharacterSlotFail` (LobbyDaemon 0xbe3f0).
    pub fn send_bind_character_slot_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        pc_id: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateBindCharacterSlotFail {
                cli_key: clikey,
                slot: slotid.0,
                pc_id,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendAccountInventoryNotify` (LobbyDaemon 0xbe4f0).
    pub fn send_account_inventory_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        notification_type: u8,
        goods_item_ins_id_min: u64,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateAccountInventoryNotify {
                cli_key: clikey,
                notification_type,
                goods_item_ins_id_min,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetGoodsCountOk` (LobbyDaemon 0xbe5d0).
    pub fn send_get_goods_count_ok(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, count: i32) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetGoodsCountOk {
                cli_key: clikey,
                count,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetGoodsCountFail` (LobbyDaemon 0xbe6a0).
    pub fn send_get_goods_count_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetGoodsCountFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendListGoodsOk` (LobbyDaemon 0xbe770). Fragment format
    /// `"hiqCqiQQqqssissbbCiiibb;;"`.
    ///
    /// A `Goods::Fetch` fail logs and sends nothing.
    pub fn send_list_goods_ok(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, goods_list: &[Goods]) -> bool {
        self.send_fragment(
            cx,
            LobbyLobbyGateListGoodsOk::CMD,
            LobbyLobbyGateListGoodsOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateListGoodsOk { cli_key: clikey })?;
                fp.start_repeat()?;
                for goods in goods_list {
                    if let Err(error) = goods.fetch(fp) {
                        tracing::error!(
                            cli_key = format_args!("{clikey:#X}"),
                            "[lobby-gate], send list-goods-count ok fail; compose packet fail"
                        );
                        return Err(error);
                    }
                    fp.inc_repeat_count()?;
                }
                fp.pop_repeat_count()
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendListGoodsFail` (LobbyDaemon 0xbe980).
    pub fn send_list_goods_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateListGoodsFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendTakeGoodsOk` (LobbyDaemon 0xbea50). Fragment format `"hiqqCqqqiQ;"`.
    pub fn send_take_goods_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        goods_id: u64,
        items: &[LobbyLobbyGateLobbyServiceItem],
    ) -> bool {
        self.send_fragment(
            cx,
            LobbyLobbyGateTakeGoodsOk::CMD,
            LobbyLobbyGateTakeGoodsOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateTakeGoodsOk {
                    cli_key: clikey,
                    goods_id,
                })?;
                fp.start_repeat()?;
                for item in items {
                    fp.compose(item)?;
                    fp.inc_repeat_count()?;
                }
                fp.pop_repeat_count()
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendTakeGoodsFail` (LobbyDaemon 0xbed00).
    pub fn send_take_goods_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateTakeGoodsFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendListLobbyServiceItemInfoOk` (LobbyDaemon 0xbedd0). Fragment format
    /// `"hiqQiCqqqiQ;"`.
    pub fn send_list_lobby_service_item_info_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        search_type: u8,
        search_count: i32,
        items: &[LobbyLobbyGateLobbyServiceItem],
    ) -> bool {
        self.send_fragment(
            cx,
            LobbyLobbyGateListLobbyServiceItemInfoOk::CMD,
            LobbyLobbyGateListLobbyServiceItemInfoOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateListLobbyServiceItemInfoOk {
                    cli_key: clikey,
                    search_type,
                    search_count,
                })?;
                fp.start_repeat()?;
                for item in items {
                    fp.compose(item)?;
                    fp.inc_repeat_count()?;
                }
                fp.pop_repeat_count()
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendListLobbyServiceItemInfoFail` (LobbyDaemon 0xbf080).
    pub fn send_list_lobby_service_item_info_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        search_type: u8,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateListLobbyServiceItemInfoFail {
                cli_key: clikey,
                search_type,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetLobbyServiceItemInfoOk` (LobbyDaemon 0xbf160).
    pub fn send_get_lobby_service_item_info_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        item: &LobbyLobbyGateLobbyServiceItem,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetLobbyServiceItemInfoOk {
                cli_key: clikey,
                owner_pc_id: item.owner_pc_id,
                instance_id: item.instance_id,
                label_id: item.label_id,
                data_id: item.data_id,
                state: item.state,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetLobbyServiceItemInfoFail` (LobbyDaemon 0xbf2e0).
    pub fn send_get_lobby_service_item_info_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        item_instance_id: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetLobbyServiceItemInfoFail {
                cli_key: clikey,
                item_instance_id,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` (LobbyDaemon
    /// 0xc0160).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        label_id: u64,
        item_instance_id: u64,
        remain_quota: i32,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                cli_key: clikey,
                label_id,
                item_instance_id,
                remain_quota,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail` (LobbyDaemon
    /// 0xc0250).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        label_id: u64,
        item_instance_id: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                cli_key: clikey,
                label_id,
                item_instance_id,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendChangedGradeNotify` (LobbyDaemon 0xc07e0).
    pub fn send_changed_grade_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        grade: &ChangedGrade<'_>,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateChangedGradeNotify {
                cli_key: clikey,
                game_grade_key: grade.game_grade_key,
                grade_id: grade.grade_id,
                activation: u8::from(grade.activation),
                grade_count: grade.grade_count,
                total_effective_from: grade.total_effective_from,
                total_effective_to: grade.total_effective_to,
                reason_code: grade_reason_code(grade.reason),
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendChangedGradeLevelNotify` (LobbyDaemon 0xc0970).
    pub fn send_changed_grade_level_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        level: &ChangedGradeLevel,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateChangedGradeLevelNotify {
                cli_key: clikey,
                level_id: level.level_id,
                accumulate_grade_score: level.accumulate_grade_score,
                minimum_level_score: level.minimum_level_score,
                maximum_level_score: level.maximum_level_score,
                maximum_grade_score: level.maximum_grade_score,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::Harness;
    use proto::FragmentPacket;
    use proto::lobby_lobby_gate::*;

    use super::*;
    use crate::account_inventory::GoodsItem;
    use crate::tests::{H, Rec, config, fragment, gate, lgate, send};

    const CLI: u64 = 0x0001_0000_0000_0042;

    fn h() -> H {
        Harness::new(&config())
    }

    fn run(f: impl FnOnce(&mut Cx<'_, Msg, Job>) -> bool) -> Vec<Rec> {
        let mut h = h();
        let (ok, rec) = h.with_cx(|_, cx| f(cx));
        assert!(ok);
        rec
    }

    fn reason() -> LobbyLobbyGateFailReason {
        LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR
    }

    #[test]
    fn init_session_with_np_token_ok_bytes() {
        let rec = run(|cx| {
            lgate().send_init_session_with_np_token_ok(cx, 0x11, 0x22, Id128([0xA1; 16]), Id128([0xB2; 16]))
        });
        let mut body = Vec::new();
        body.extend_from_slice(&0x11u64.to_le_bytes());
        body.extend_from_slice(&0x22u64.to_le_bytes());
        body.extend_from_slice(&[0xA1; 16]);
        body.extend_from_slice(&[0xB2; 16]);
        assert_eq!(
            rec,
            vec![Rec::Send {
                session: gate(),
                cmd: 7,
                body
            }]
        );
    }

    #[test]
    fn fail_packets_carry_key_and_reason() {
        let r = reason();
        let cases: Vec<(Vec<Rec>, Rec)> = vec![
            (
                run(|cx| lgate().send_init_session_with_np_token_fail(cx, 5, r)),
                send(
                    gate(),
                    &LobbyLobbyGateInitSessionWithNPTokenFail {
                        gate_key: 5,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_start_session_with_np_token_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateStartSessionWithNPTokenFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_enter_world_token_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGetEnterWorldTokenFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_wait_info_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGetWaitInfoFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_giveup_wait_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGiveupWaitFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_charge_info_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGetChargeInfoFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_goods_count_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGetGoodsCountFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_list_goods_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateListGoodsFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_take_goods_fail(cx, CLI, r)),
                send(
                    gate(),
                    &LobbyLobbyGateTakeGoodsFail {
                        cli_key: CLI,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_list_lobby_service_item_info_fail(cx, CLI, 2, r)),
                send(
                    gate(),
                    &LobbyLobbyGateListLobbyServiceItemInfoFail {
                        cli_key: CLI,
                        search_type: 2,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_lobby_service_item_info_fail(cx, CLI, 9, r)),
                send(
                    gate(),
                    &LobbyLobbyGateGetLobbyServiceItemInfoFail {
                        cli_key: CLI,
                        item_instance_id: 9,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_create_character_fail(cx, CLI, Id128([3; 16]), r)),
                send(
                    gate(),
                    &LobbyLobbyGateCreateCharacterFail {
                        cli_key: CLI,
                        slot: [3; 16],
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_bind_character_slot_fail(cx, CLI, Id128([3; 16]), 77, r)),
                send(
                    gate(),
                    &LobbyLobbyGateBindCharacterSlotFail {
                        cli_key: CLI,
                        slot: [3; 16],
                        pc_id: 77,
                        reason: r,
                    },
                ),
            ),
            (
                run(|cx| {
                    lgate().send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
                        cx, CLI, 4, 5, r,
                    )
                }),
                send(
                    gate(),
                    &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                        cli_key: CLI,
                        label_id: 4,
                        item_instance_id: 5,
                        reason: r,
                    },
                ),
            ),
        ];
        for (got, want) in cases {
            assert_eq!(got, vec![want]);
        }
    }

    #[test]
    fn ok_packets_carry_their_fields() {
        let slot = Id128([6; 16]);
        let cases: Vec<(Vec<Rec>, Rec)> = vec![
            (
                run(|cx| lgate().send_get_enter_world_token_ok(cx, CLI, 0xAB, 1101)),
                send(
                    gate(),
                    &LobbyLobbyGateGetEnterWorldTokenOk {
                        cli_key: CLI,
                        token: 0xAB,
                        world_id: 1101,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_giveup_wait_ok(cx, CLI)),
                send(gate(), &LobbyLobbyGateGiveupWaitOk { cli_key: CLI }),
            ),
            (
                run(|cx| lgate().send_end_wait_notify(cx, CLI, 0xCD)),
                send(
                    gate(),
                    &LobbyLobbyGateEndWaitNotify {
                        cli_key: CLI,
                        token: 0xCD,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_delete_character_ok(cx, CLI, slot, 2, 3600)),
                send(
                    gate(),
                    &LobbyLobbyGateDeleteCharacterOk {
                        cli_key: CLI,
                        slot: slot.0,
                        delete_action_type: 2,
                        delete_remain_time: 3600,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_cancel_wait_character_deletion_ok(cx, CLI, slot)),
                send(
                    gate(),
                    &LobbyLobbyGateCancelWaitCharacterDeletionOk {
                        cli_key: CLI,
                        slot: slot.0,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_end_wait_character_deletion_notify(cx, CLI, slot)),
                send(
                    gate(),
                    &LobbyLobbyGateEndWaitCharacterDeletionNotify {
                        cli_key: CLI,
                        slot: slot.0,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_recover_character_ok(cx, CLI, slot)),
                send(
                    gate(),
                    &LobbyLobbyGateRecoverCharacterOk {
                        cli_key: CLI,
                        slot: slot.0,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_account_inventory_notify(cx, CLI, 1, 0x99)),
                send(
                    gate(),
                    &LobbyLobbyGateAccountInventoryNotify {
                        cli_key: CLI,
                        notification_type: 1,
                        goods_item_ins_id_min: 0x99,
                    },
                ),
            ),
            (
                run(|cx| lgate().send_get_goods_count_ok(cx, CLI, 12)),
                send(
                    gate(),
                    &LobbyLobbyGateGetGoodsCountOk {
                        cli_key: CLI,
                        count: 12,
                    },
                ),
            ),
            (
                run(|cx| {
                    lgate().send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
                        cx, CLI, 4, 5, 6,
                    )
                }),
                send(
                    gate(),
                    &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                        cli_key: CLI,
                        label_id: 4,
                        item_instance_id: 5,
                        remain_quota: 6,
                    },
                ),
            ),
            (
                run(|cx| {
                    lgate().send_changed_grade_level_notify(
                        cx,
                        CLI,
                        &ChangedGradeLevel {
                            level_id: 1,
                            accumulate_grade_score: 2,
                            minimum_level_score: 3,
                            maximum_level_score: 4,
                            maximum_grade_score: 5,
                        },
                    )
                }),
                send(
                    gate(),
                    &LobbyLobbyGateChangedGradeLevelNotify {
                        cli_key: CLI,
                        level_id: 1,
                        accumulate_grade_score: 2,
                        minimum_level_score: 3,
                        maximum_level_score: 4,
                        maximum_grade_score: 5,
                    },
                ),
            ),
        ];
        for (got, want) in cases {
            assert_eq!(got, vec![want]);
        }
    }

    #[test]
    fn get_charge_info_ok_bytes() {
        let info = ChargeInfo {
            charge_base_type: 1,
            personal_info: 2,
            remain_play_time: 0x0304,
            reservations: 5,
            value_type: 6,
            item_id: 0x0708,
            computation_basis: 9,
            pc_cafe_info: 10,
            ip_kind: 11,
        };
        let rec = run(|cx| lgate().send_get_charge_info_ok(cx, CLI, &info));
        // "hqQQihQiQQQ".
        let mut body = CLI.to_le_bytes().to_vec();
        body.extend_from_slice(&[1, 2]);
        body.extend_from_slice(&0x0304i32.to_le_bytes());
        body.extend_from_slice(&5i16.to_le_bytes());
        body.push(6);
        body.extend_from_slice(&0x0708i32.to_le_bytes());
        body.extend_from_slice(&[9, 10, 11]);
        assert_eq!(
            rec,
            vec![Rec::Send {
                session: gate(),
                cmd: 61,
                body
            }]
        );
    }

    #[test]
    fn character_fail_state_code_follows_client_state() {
        let slot = Id128([1; 16]);
        let r = reason();
        for (state, code) in [
            (ClientState::CLIENTSTATE_UNKNOWN, 0),
            (ClientState::CLIENTSTATE_IN_USUAL, 1),
            (ClientState::CLIENTSTATE_IN_WAIT_DELETION, 2),
            (ClientState::CLIENTSTATE_IN_STUCK, 3),
        ] {
            assert_eq!(
                run(|cx| lgate().send_delete_character_fail(cx, CLI, slot, state, r)),
                vec![send(
                    gate(),
                    &LobbyLobbyGateDeleteCharacterFail {
                        cli_key: CLI,
                        slot: slot.0,
                        state_code: code,
                        reason: r
                    }
                )]
            );
            assert_eq!(
                run(|cx| lgate().send_cancel_wait_character_deletion_fail(cx, CLI, slot, state, r)),
                vec![send(
                    gate(),
                    &LobbyLobbyGateCancelWaitCharacterDeletionFail {
                        cli_key: CLI,
                        slot: slot.0,
                        state_code: code,
                        reason: r
                    }
                )]
            );
            assert_eq!(
                run(|cx| lgate().send_recover_character_fail(cx, CLI, slot, state, r)),
                vec![send(
                    gate(),
                    &LobbyLobbyGateRecoverCharacterFail {
                        cli_key: CLI,
                        slot: slot.0,
                        state_code: code,
                        reason: r
                    }
                )]
            );
        }
    }

    #[test]
    fn create_character_ok_writes_state_one_and_zero() {
        let name = [b'A', 0, b'b', 0];
        let character = CreatedCharacter {
            pc_id: 0x55,
            slotid: Id128([2; 16]),
            wid: 1101,
            character_name: WStr::from_bytes(&name).unwrap(),
            showcase_data: &[9, 8],
            last_play_end_date: 0x66,
            jumping_character_state: 4,
            delete_remain_time: 0x1_0000_0007,
        };
        let rec = run(|cx| lgate().send_create_character_ok(cx, CLI, &character));
        // "hqqohsbqQQii": the name has a u16 length, the showcase a u16 size.
        let mut body = CLI.to_le_bytes().to_vec();
        body.extend_from_slice(&0x55u64.to_le_bytes());
        body.extend_from_slice(&[2; 16]);
        body.extend_from_slice(&1101i16.to_le_bytes());
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&name);
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&[9, 8]);
        body.extend_from_slice(&0x66i64.to_le_bytes());
        body.extend_from_slice(&[1, 4]);
        body.extend_from_slice(&0i32.to_le_bytes());
        body.extend_from_slice(&7i32.to_le_bytes());
        assert_eq!(
            rec,
            vec![Rec::Send {
                session: gate(),
                cmd: 45,
                body
            }]
        );
    }

    #[test]
    fn changed_grade_notify_maps_reason_text() {
        for (text, code) in [
            ("", 0),
            ("Activated", 1),
            ("ActivatedWithAdding", 2),
            ("Added", 3),
            ("Deleted", 4),
            ("DeletedAndExhausted", 5),
            ("activated", 0),
        ] {
            let grade = ChangedGrade {
                game_grade_key: 7,
                grade_id: 8,
                activation: true,
                grade_count: 2,
                total_effective_from: 10,
                total_effective_to: 20,
                reason: text,
            };
            assert_eq!(
                run(|cx| lgate().send_changed_grade_notify(cx, CLI, &grade)),
                vec![send(
                    gate(),
                    &LobbyLobbyGateChangedGradeNotify {
                        cli_key: CLI,
                        game_grade_key: 7,
                        grade_id: 8,
                        activation: 1,
                        grade_count: 2,
                        total_effective_from: 10,
                        total_effective_to: 20,
                        reason_code: code,
                    }
                )]
            );
        }
    }

    #[test]
    fn wait_packets_repeat_the_queues() {
        let queues = [
            LobbyLobbyGateWaitQueueInfo {
                queue_type: -1,
                waiting_player_count: 3,
            },
            LobbyLobbyGateWaitQueueInfo {
                queue_type: 2,
                waiting_player_count: 4,
            },
        ];
        let info = WaitInfo {
            turn: 5,
            avg: 6,
            wait_queue_info: &queues,
        };
        // "hqiiCch;".
        let mut body = CLI.to_le_bytes().to_vec();
        body.extend_from_slice(&5i32.to_le_bytes());
        body.extend_from_slice(&6i32.to_le_bytes());
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&[0xFF, 3, 0, 2, 4, 0]);
        assert_eq!(
            run(|cx| lgate().send_start_wait_notify(cx, CLI, &info)),
            vec![Rec::Send {
                session: gate(),
                cmd: 27,
                body: body.clone()
            }]
        );
        assert_eq!(
            run(|cx| lgate().send_get_wait_info_ok(cx, CLI, &info)),
            vec![Rec::Send {
                session: gate(),
                cmd: 29,
                body
            }]
        );
    }

    #[test]
    fn start_session_with_np_token_ok_has_empty_grade_lists() {
        let exp = LobbyLobbyGateAccountExpInfo {
            exp: 100,
            exp_quota_per_day: 7,
            last_update_time: 200,
        };
        let start = NpSessionStart {
            create_initial_user_name: 1,
            info_gate_token: Id128([4; 16]),
            info_gate_pub_addr: 0x0100_007F,
            info_gate_pub_port: 10_900,
            teen: true,
            closest_end_time: 300,
            remain_jumping_character_creation_quota: 2,
            acc_exp_info: &exp,
        };
        let rec = run(|cx| lgate().send_start_session_with_np_token_ok(cx, CLI, &start));
        let mut fp = FragmentPacket::new(LobbyLobbyGateStartSessionWithNPTokenOk::CMD);
        fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOk {
            cli_key: CLI,
            create_initial_user_name: 1,
            info_gate_token: [4; 16],
            info_gate_pub_addr: 0x0100_007F,
            info_gate_pub_port: 10_900,
        })
        .unwrap();
        fp.start_repeat().unwrap();
        fp.pop_repeat_count().unwrap();
        fp.start_repeat().unwrap();
        fp.pop_repeat_count().unwrap();
        fp.compose(&LobbyLobbyGateStartSessionWithNPTokenOkTail {
            teen: 1,
            closest_end_time: 300,
            remain_jumping_character_creation_quota: 2,
        })
        .unwrap();
        fp.compose(&exp).unwrap();
        assert_eq!(rec, fragment(gate(), &mut fp));
    }

    fn goods() -> Goods {
        Goods {
            goods_id: 0x10,
            goods_number: 2,
            is_refundable: 1,
            use_refund_expiration_date: 0,
            refund_expiration_date: 30,
            delivery_date: 40,
            sender_desc: vec![b'S', 0],
            sender_message: vec![],
            goods_icon_id: 5,
            goods_name: vec![b'N', 0],
            goods_desc: vec![b'D', 0],
            goods_restriction_condition: vec![1],
            customized_goods_attribute: vec![],
            goods_item_list: vec![GoodsItem {
                item_number: 1,
                item_amount: 3,
                item_data_id: 0x77,
                customized_item_attribute_1: vec![],
                customized_item_attribute_2: vec![2, 2],
            }],
        }
    }

    #[test]
    fn list_goods_ok_writes_goods_and_items() {
        let list = [goods()];
        let rec = run(|cx| lgate().send_list_goods_ok(cx, CLI, &list));
        // "hiqCqiQQqqssissbbCiiibb;;" with one goods and one item.
        let mut fp = FragmentPacket::new(LobbyLobbyGateListGoodsOk::CMD);
        fp.compose(&LobbyLobbyGateListGoodsOk { cli_key: CLI }).unwrap();
        fp.start_repeat().unwrap();
        fp.compose(&LobbyLobbyGateListGoodsOkGoods {
            goods_id: 0x10,
            goods_number: 2,
            is_refundable: 1,
            use_refund_expiration_date: 0,
            refund_expiration_date: 30,
            delivery_date: 40,
            sender_desc: WStr::from_bytes(&[b'S', 0]).unwrap(),
            sender_message: WStr::from_bytes(&[]).unwrap(),
            goods_icon_id: 5,
            goods_name: WStr::from_bytes(&[b'N', 0]).unwrap(),
            goods_desc: WStr::from_bytes(&[b'D', 0]).unwrap(),
            goods_restriction_condition: &[1],
            customized_goods_attribute: &[],
        })
        .unwrap();
        fp.start_repeat().unwrap();
        fp.compose(&LobbyLobbyGateListGoodsOkGoodsItem {
            item_number: 1,
            item_amount: 3,
            item_data_id: 0x77,
            customized_item_attribute_1: &[],
            customized_item_attribute_2: &[2, 2],
        })
        .unwrap();
        fp.inc_repeat_count().unwrap();
        fp.pop_repeat_count().unwrap();
        fp.inc_repeat_count().unwrap();
        fp.pop_repeat_count().unwrap();
        assert_eq!(rec, fragment(gate(), &mut fp));
    }

    #[test]
    fn list_goods_ok_with_bad_string_sends_nothing() {
        let mut bad = goods();
        bad.goods_name = vec![b'N'];
        let mut h = h();
        let (ok, rec) = h.with_cx(|_, cx| lgate().send_list_goods_ok(cx, CLI, &[bad]));
        assert!(!ok);
        assert_eq!(rec, vec![]);
    }

    fn item(n: u64) -> LobbyLobbyGateLobbyServiceItem {
        LobbyLobbyGateLobbyServiceItem {
            owner_pc_id: n,
            instance_id: n + 1,
            label_id: n + 2,
            data_id: 3,
            state: 1,
        }
    }

    #[test]
    fn take_goods_ok_and_list_service_items_repeat_items() {
        let items = [item(10), item(20)];
        let rec = run(|cx| lgate().send_take_goods_ok(cx, CLI, 0x31, &items));
        let mut fp = FragmentPacket::new(LobbyLobbyGateTakeGoodsOk::CMD);
        fp.compose(&LobbyLobbyGateTakeGoodsOk {
            cli_key: CLI,
            goods_id: 0x31,
        })
        .unwrap();
        fp.start_repeat().unwrap();
        for i in &items {
            fp.compose(i).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        assert_eq!(rec, fragment(gate(), &mut fp));

        let rec = run(|cx| lgate().send_list_lobby_service_item_info_ok(cx, CLI, 1, 2, &items));
        let mut fp = FragmentPacket::new(LobbyLobbyGateListLobbyServiceItemInfoOk::CMD);
        fp.compose(&LobbyLobbyGateListLobbyServiceItemInfoOk {
            cli_key: CLI,
            search_type: 1,
            search_count: 2,
        })
        .unwrap();
        fp.start_repeat().unwrap();
        for i in &items {
            fp.compose(i).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        assert_eq!(rec, fragment(gate(), &mut fp));

        let one = item(40);
        assert_eq!(
            run(|cx| lgate().send_get_lobby_service_item_info_ok(cx, CLI, &one)),
            vec![send(
                gate(),
                &LobbyLobbyGateGetLobbyServiceItemInfoOk {
                    cli_key: CLI,
                    owner_pc_id: 40,
                    instance_id: 41,
                    label_id: 42,
                    data_id: 3,
                    state: 1,
                }
            )]
        );
    }
}
