//! The game daemon side. C++ file: `GamedChannel.cpp`.
//!
//! A game daemon (gamed) connects to the lobby. Its `HelloReq` registers one [`GamedChannel`] for its world. The
//! lobby sends the packets of `LobbyGame` (`proto::lobby_game`) on that channel.

use contract::wire::MAX_BODY;
use contract::{Address, Command, Cx, Encode, EncodeError, SessionId, WStr, Writer};
use proto::FragmentPacket;
use proto::lobby_game::*;

use crate::account_inventory_lobby_packet_handler::CharacterInventoryItem;
use crate::{Job, Msg};
use bloodlib::string_util::Id128;

/// PDB: `GamedChannel`. The link to the game daemon of one world.
///
/// LIFT: the Rust channel is plain data (the session id and the wid), as `LobbyGateChannel`. Each shard has a copy,
/// so each shard can send to the gamed. See [`GamedChannel::send`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamedChannel {
    /// The session of the gamed. One shard owns it.
    pub session: SessionId,
    /// PDB: `GamedChannel::_rawChannel->GetId()`. The wid of the world.
    pub wid: i16,
}

/// LIFT: no PDB name. The reason text of `GamedChannel::SendChangedGradeNotify` (0x83ea0) as a code. The C++
/// compares the text with the five known names. Other text gives 0.
#[must_use]
pub fn changed_grade_reason_code(reason: &str) -> i8 {
    match reason {
        "Activated" => 1,
        "ActivatedWithAdding" => 2,
        "Added" => 3,
        "Deleted" => 4,
        "DeletedAndExhausted" => 5,
        _ => 0,
    }
}

impl GamedChannel {
    /// PDB: `GamedChannel::GetWid` (inline). The wid of the world.
    #[must_use]
    pub const fn get_wid(&self) -> i16 {
        self.wid
    }

    /// PDB: `SharedChannel::Send`.
    ///
    /// LIFT: the shard that owns the gamed session writes into its outbox. Each other shard encodes the frame and
    /// posts it to the owner ([`Msg::GateFrame`]).
    ///
    /// # Errors
    ///
    /// The packet does not encode.
    pub fn send<P: Command + Encode>(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        packet: &P,
    ) -> Result<(), EncodeError> {
        if self.session.shard() == cx.shard.id {
            return cx.send(self.session, packet);
        }
        let mut frame = Vec::with_capacity(64);
        frame.extend_from_slice(&P::CMD.to_le_bytes());
        packet.encode(&mut Writer::new(&mut frame, MAX_BODY))?;
        cx.post(
            Address::SessionOwner(self.session),
            Msg::GateFrame {
                session: self.session,
                frame,
            },
        );
        Ok(())
    }

    /// PDB: `TransactionChannel::TSend` (LobbyDaemon 0x7b2b0) and the compose-fail log of its caller. Returns false
    /// if the packet is not sent.
    ///
    /// PARITY: the C++ `TSend` adds the transaction to the transaction list of the channel and starts its life
    /// timer. The port keeps no transaction: the job keeps its own timer. // ❓ The `TSend` body is a lift stub.
    pub fn tsend<P: Command + Encode + core::fmt::Debug>(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        packet: &P,
        what: &'static str,
    ) -> bool {
        match self.send(cx, packet) {
            Ok(()) => true,
            Err(error) => {
                tracing::error!(wid = self.wid, packet = ?packet, %error, "{what}");
                false
            }
        }
    }

    /// PDB: `SharedChannel::Send` for a `FragmentPacket`.
    ///
    /// LIFT: as `LobbyGateChannel::send_fragment`. Each other shard posts one [`Msg::GateFrame`] for each frame.
    ///
    /// # Errors
    ///
    /// The packet does not encode.
    pub fn send_fragment(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        fp: &mut FragmentPacket,
    ) -> Result<(), EncodeError> {
        if self.session.shard() == cx.shard.id {
            return fp.send(cx.out, self.session);
        }
        for frame in fp.frames()? {
            cx.post(
                Address::SessionOwner(self.session),
                Msg::GateFrame {
                    session: self.session,
                    frame: frame.to_vec(),
                },
            );
        }
        Ok(())
    }

    /// PDB: `GamedChannel::SendStopPlayNotify` (LobbyDaemon 0x80d50).
    pub fn send_stop_play_notify(&self, cx: &mut Cx<'_, Msg, Job>, pcid: u64, reason: i8) {
        let p = LobbyGameStopPlayNotify { pcid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendCreateCharacterReq` (LobbyDaemon 0x80e20).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_create_character_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        game_account_id: Id128,
        external_info_data: &[u8],
        ipaddress: i32,
        character_name: WStr<'_>,
        character_creation_data: &[u8],
        jumping_character: bool,
        top_character_level: i16,
    ) -> bool {
        let p = LobbyGameCreateCharacterReq {
            tid,
            pcid,
            game_account_id: game_account_id.0,
            external_info_data,
            ipaddress,
            character_name,
            character_creation_data,
            jumping_character: u8::from(jumping_character),
            top_character_level,
        };
        self.tsend(cx, &p, "[gamed], send create character req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendDeleteCharacterReq` (LobbyDaemon 0x81040).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    pub fn send_delete_character_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        external_info_data: &[u8],
        ipaddress: i32,
    ) -> bool {
        let p = LobbyGameDeleteCharacterReq {
            tid,
            pcid,
            external_info_data,
            ipaddress,
        };
        self.tsend(cx, &p, "[gamed], send delete character req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendRestoreCharacterReq` (LobbyDaemon 0x811c0).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    pub fn send_restore_character_req(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, pcid: u64) -> bool {
        let p = LobbyGameRestoreCharacterReq { tid, pcid };
        self.tsend(cx, &p, "[gamed], send restore character req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendDeleteCharacterCompleteNotify` (LobbyDaemon 0x81320).
    pub fn send_delete_character_complete_notify(&self, cx: &mut Cx<'_, Msg, Job>, pcid: u64) {
        let p = LobbyGameDeleteCharacterCompleteNotify { pcid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendCloseSessionNotify` (LobbyDaemon 0x813e0).
    pub fn send_close_session_notify(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64) {
        let p = LobbyGameCloseSessionNotify { clikey };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendKickReq` (LobbyDaemon 0x814a0).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    pub fn send_kick_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        clikey: u64,
        gamekey: u64,
        reason: i8,
    ) -> bool {
        let p = LobbyGameKickReq {
            tid,
            pcid,
            clikey,
            gamekey,
            reason,
        };
        self.tsend(cx, &p, "[gamed], send kick req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendEnterWorldFail` (LobbyDaemon 0x81620).
    pub fn send_enter_world_fail(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, reason: LobbyGameFailReason) {
        let p = LobbyGameEnterWorldFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendLeaveWorldOk` (LobbyDaemon 0x816f0).
    pub fn send_leave_world_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, token: u64) {
        let p = LobbyGameLeaveWorldOk { tid, token };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendLeaveWorldFail` (LobbyDaemon 0x817c0).
    pub fn send_leave_world_fail(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, reason: LobbyGameFailReason) {
        let p = LobbyGameLeaveWorldFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateCharacterDataOk` (LobbyDaemon 0x81890).
    pub fn send_update_character_data_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64) {
        let p = LobbyGameUpdateCharacterDataOk { tid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateCharacterDataFail` (LobbyDaemon 0x81950).
    pub fn send_update_character_data_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateCharacterDataFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountDataOk` (LobbyDaemon 0x81a20).
    pub fn send_update_account_data_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64) {
        let p = LobbyGameUpdateAccountDataOk { tid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountDataFail` (LobbyDaemon 0x81ae0).
    pub fn send_update_account_data_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateAccountDataFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendTryRegisterGuildOk` (LobbyDaemon 0x81bb0).
    pub fn send_try_register_guild_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, guildid: u64) {
        let p = LobbyGameTryRegisterGuildOk { tid, guildid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendTryRegisterGuildFail` (LobbyDaemon 0x81c80).
    pub fn send_try_register_guild_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameTryRegisterGuildFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendTryRenameGuildOk` (LobbyDaemon 0x81d50).
    pub fn send_try_rename_guild_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        guild_id: u64,
        rename_guild_type: i8,
        renamekey: u64,
    ) {
        let p = LobbyGameTryRenameGuildOk {
            tid,
            guild_id,
            rename_guild_type,
            renamekey,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendTryRenameGuildFail` (LobbyDaemon 0x81e40).
    pub fn send_try_rename_guild_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        guild_id: u64,
        rename_guild_type: i8,
        fail_reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameTryRenameGuildFail {
            tid,
            guild_id,
            rename_guild_type,
            fail_reason,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendStartChargeOk` (LobbyDaemon 0x821f0).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_start_charge_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        charge_key: WStr<'_>,
        remain_play_time: i32,
        charge_base_type: i8,
        item_id: u32,
        reservations: i16,
    ) {
        let p = LobbyGameStartChargeOk {
            tid,
            charge_key,
            remain_play_time,
            charge_base_type,
            item_id,
            reservations,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendStartChargeFail` (LobbyDaemon 0x82300).
    pub fn send_start_charge_fail(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, reason: LobbyGameFailReason) {
        let p = LobbyGameStartChargeFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendStopChargeOk` (LobbyDaemon 0x823d0).
    pub fn send_stop_charge_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64) {
        let p = LobbyGameStopChargeOk { tid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendStopChargeFail` (LobbyDaemon 0x82490).
    pub fn send_stop_charge_fail(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, reason: LobbyGameFailReason) {
        let p = LobbyGameStopChargeFail { tid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateChargeRemainTimeNotify` (LobbyDaemon 0x82560).
    pub fn send_update_charge_remain_time_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pcid: u64,
        remain_play_time: i32,
        reservations: i16,
        item_id: u32,
    ) {
        let p = LobbyGameUpdateChargeRemainTimeNotify {
            pcid,
            remain_play_time,
            reservations,
            item_id,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendApplyNewChargeItemNotify` (LobbyDaemon 0x82650).
    pub fn send_apply_new_charge_item_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pcid: u64,
        charge_key: WStr<'_>,
        remain_play_time: i32,
        item_id: u32,
        reservations: i16,
    ) {
        let p = LobbyGameApplyNewChargeItemNotify {
            pcid,
            charge_key,
            remain_play_time,
            item_id,
            reservations,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendChangeCharacterAppearanceReq` (LobbyDaemon 0x82750).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    pub fn send_change_character_appearance_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        service_id: u64,
        pcid: u64,
        showcase_data: &[u8],
        making_data: &[u8],
    ) -> bool {
        if showcase_data.is_empty() || making_data.is_empty() {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                "== CRASH == [gamed], send change-character-appearance req fail; invalid parameter"
            );
            return false;
        }
        let p = LobbyGameChangeCharacterAppearanceReq {
            tid,
            service_id,
            pcid,
            showcase_data,
            making_data,
        };
        self.tsend(
            cx,
            &p,
            "[gamed], send change-character-appearance req fail; compose fail",
        )
    }

    /// PDB: `GamedChannel::SendChangeCharacterSexReq` (LobbyDaemon 0x82950).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_change_character_sex_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        service_id: u64,
        pcid: u64,
        new_sex: i8,
        showcase_data: &[u8],
        making_data: &[u8],
    ) -> bool {
        if new_sex <= 0 || showcase_data.is_empty() || making_data.is_empty() {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                "== CRASH == [gamed], send change-character-sex req fail; invalid parameter"
            );
            return false;
        }
        let p = LobbyGameChangeCharacterSexReq {
            tid,
            service_id,
            pcid,
            new_sex,
            showcase_data,
            making_data,
        };
        self.tsend(
            cx,
            &p,
            "[gamed], send change-character-sex req fail; compose fail",
        )
    }

    /// PDB: `GamedChannel::SendChangeCharacterRaceReq` (LobbyDaemon 0x82b70).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_change_character_race_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        service_id: u64,
        pcid: u64,
        new_race: i8,
        new_sex: i8,
        showcase_data: &[u8],
        making_data: &[u8],
    ) -> bool {
        if new_race <= 0 || new_sex <= 0 || showcase_data.is_empty() || making_data.is_empty() {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                "== CRASH == [gamed], send change-character-race req fail; invalid parameter"
            );
            return false;
        }
        let p = LobbyGameChangeCharacterRaceReq {
            tid,
            service_id,
            pcid,
            new_race,
            new_sex,
            showcase_data,
            making_data,
        };
        self.tsend(
            cx,
            &p,
            "[gamed], send change-character-race req fail; compose fail",
        )
    }

    /// PDB: `GamedChannel::SendRenameCharacterReq` (LobbyDaemon 0x82db0).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    /// LIFT: the "invalid parameter" branch (a null name) cannot occur.
    pub fn send_rename_character_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        service_id: u64,
        pcid: u64,
        old_name: WStr<'_>,
        new_name: WStr<'_>,
    ) -> bool {
        let p = LobbyGameRenameCharacterReq {
            tid,
            service_id,
            pcid,
            old_name,
            new_name,
        };
        self.tsend(cx, &p, "[gamed], send rename-character req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` (LobbyDaemon 0x82f70).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        remain_quota: i32,
    ) {
        let p = LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk { tid, remain_quota };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send extend-jumping-character-creation-quota ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail` (LobbyDaemon 0x83060).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail { tid, reason };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send extend-jumping-character-creation-quota fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendUpgradeJumpingCharacterStateWithCreationQuotaOk` (LobbyDaemon 0x83150).
    pub fn send_upgrade_jumping_character_state_with_creation_quota_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        jumping_character_state: i8,
        remain_quota: i32,
    ) {
        let p = LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaOk {
            tid,
            jumping_character_state,
            remain_quota,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send upgrade-jumping-character-state ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendUpgradeJumpingCharacterStateWithCreationQuotaFail` (LobbyDaemon 0x83250).
    pub fn send_upgrade_jumping_character_state_with_creation_quota_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail { tid, reason };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send upgrade-jumping-character-state fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendUpdateJumpingCharacterStateOk` (LobbyDaemon 0x83340).
    pub fn send_update_jumping_character_state_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        jumping_character_state: i8,
    ) {
        let p = LobbyGameUpdateJumpingCharacterStateOk {
            tid,
            jumping_character_state,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send update-jumping-character-state ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendUpdateJumpingCharacterStateFail` (LobbyDaemon 0x83430).
    pub fn send_update_jumping_character_state_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateJumpingCharacterStateFail { tid, reason };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send update-jumping-character-state fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendSecondPasswordGetStatusOk` (LobbyDaemon 0x83520).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_second_password_get_status_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        block_status: i8,
        auth_fail_limit_count: i32,
        auth_fail_count: i32,
        blocked_until: i64,
        delete_at: i64,
        action_mask: i64,
    ) {
        let p = LobbyGameSecondPasswordGetStatusOk {
            tid,
            pcid,
            block_status,
            auth_fail_limit_count,
            auth_fail_count,
            blocked_until,
            delete_at,
            action_mask,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send second-password-get-status ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendSecondPasswordGetStatusFail` (LobbyDaemon 0x83670).
    pub fn send_second_password_get_status_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameSecondPasswordGetStatusFail { tid, pcid, reason };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send second-password-get-status fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendSecondPasswordIsVerifiedOk` (LobbyDaemon 0x83770).
    pub fn send_second_password_is_verified_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, pcid: u64) {
        let p = LobbyGameSecondPasswordIsVerifiedOk { tid, pcid };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send second-password-is-verified ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendSecondPasswordIsVerifiedFail` (LobbyDaemon 0x83860).
    pub fn send_second_password_is_verified_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameSecondPasswordIsVerifiedFail { tid, pcid, reason };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send second-password-is-verified fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendAuctionEscrowReq` (LobbyDaemon 0x83960).
    ///
    /// LIFT: the C++ takes the transaction (`t`). The port takes its tid. The "null transaction" branch cannot occur.
    /// PARITY: `TSend` sends the packet and returns the result of the send. See [`GamedChannel::tsend`].
    pub fn send_auction_escrow_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        money: i64,
        auction_id: Id128,
        escrow_id: u64,
    ) -> bool {
        let p = LobbyGameAuctionEscrowReq {
            tid,
            pcid,
            money,
            auction_id: auction_id.0,
            escrow_id,
        };
        self.tsend(cx, &p, "[gamed], send auction escrow req fail; compose fail")
    }

    /// PDB: `GamedChannel::SendGetGradeListFail` (LobbyDaemon 0x83b00).
    pub fn send_get_grade_list_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        location_hint: i8,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameGetGradeListFail {
            tid,
            location_hint,
            pcid,
            reason,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send get grade list fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendActivateGradeOk` (LobbyDaemon 0x83c20).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_activate_grade_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        game_grade_key: i32,
        grade_id: i32,
        effective_from: i64,
        effective_to: i64,
    ) {
        let p = LobbyGameActivateGradeOk {
            tid,
            pcid,
            game_grade_key,
            grade_id,
            effective_from,
            effective_to,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send activate grade ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendActivateGradeFail` (LobbyDaemon 0x83d60).
    pub fn send_activate_grade_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        key_type: i8,
        key: i32,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameActivateGradeFail {
            tid,
            pcid,
            key_type,
            key,
            reason,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send activate grade fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendChangedGradeNotify` (LobbyDaemon 0x83ea0).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_changed_grade_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pcid: u64,
        revision: i32,
        game_grade_key: i32,
        grade_id: i32,
        activation: bool,
        grade_count: i32,
        total_effective_from: i64,
        total_effective_to: i64,
        reason: &str,
    ) {
        let p = LobbyGameChangedGradeNotify {
            pcid,
            revision,
            game_grade_key,
            grade_id,
            activation: u8::from(activation),
            grade_count,
            total_effective_from,
            total_effective_to,
            reason_code: changed_grade_reason_code(reason),
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendChangedGradeLevelNotify` (LobbyDaemon 0x84090).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_changed_grade_level_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pcid: u64,
        revision: i32,
        level_id: i32,
        accumulate_grade_score: i32,
        minimum_level_score: i32,
        maximum_level_score: i32,
        maximum_grade_score: i32,
    ) {
        let p = LobbyGameChangedGradeLevelNotify {
            pcid,
            revision,
            level_id,
            accumulate_grade_score,
            minimum_level_score,
            maximum_level_score,
            maximum_grade_score,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendDepositGameMileageOk` (LobbyDaemon 0x841a0).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_deposit_game_mileage_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        location_hint: i8,
        deposit_type: i8,
        request_id: u64,
        external_key: u64,
        pcid: u64,
        user_id: Id128,
        receipt_id: u64,
        virtual_currency_id: i16,
        virtual_currency_amount: i64,
        error_info: i32,
    ) {
        let p = LobbyGameDepositGameMileageOk {
            tid,
            location_hint,
            deposit_type,
            request_id,
            external_key,
            pcid,
            user_id: user_id.0,
            receipt_id,
            virtual_currency_id,
            virtual_currency_amount,
            error_info,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendDepositGameMileageFail` (LobbyDaemon 0x84310).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_deposit_game_mileage_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        location_hint: i8,
        deposit_type: i8,
        request_id: u64,
        external_key: u64,
        pcid: u64,
        user_id: Id128,
        fail_reason: LobbyGameFailReason,
        error_info: i32,
    ) {
        let p = LobbyGameDepositGameMileageFail {
            tid,
            location_hint,
            deposit_type,
            request_id,
            external_key,
            pcid,
            user_id: user_id.0,
            fail_reason,
            error_info,
        };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendAuctionBidOk` (LobbyDaemon 0x84460).
    pub fn send_auction_bid_ok(&self, cx: &mut Cx<'_, Msg, Job>, pc_id: u64, auction_id: Id128) {
        let p = LobbyGameAuctionBidOk {
            pc_id,
            auction_id: auction_id.0,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send auction bid ok fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendAuctionBidFail` (LobbyDaemon 0x845f0).
    pub fn send_auction_bid_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pc_id: u64,
        auction_id: Id128,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameAuctionBidFail {
            pc_id,
            auction_id: auction_id.0,
            reason,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send auction bid fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendTakeAccountTimeBasedPlayRewardFail` (LobbyDaemon 0x84790).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_take_account_time_based_play_reward_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        schedule: i32,
        target_type: i8,
        play_time: i16,
        request_time: i64,
        fail_reason: LobbyGameFailReason,
        error_info: i32,
    ) {
        let p = LobbyGameTakeAccountTimeBasedPlayRewardFail {
            tid,
            pcid,
            schedule,
            target_type,
            play_time,
            request_time,
            fail_reason,
            error_info,
        };
        if let Err(error) = self.send(cx, &p) {
            tracing::error!(packet = ?p, %error, "[gamed], send take account time based play reward fail fail; compose fail");
        }
    }

    /// PDB: `GamedChannel::SendUpdateAccountExpOk` (LobbyDaemon 0x848f0).
    pub fn send_update_account_exp_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, pcid: u64) {
        let p = LobbyGameUpdateAccountExpOk { tid, pcid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountExpFail` (LobbyDaemon 0x849c0).
    pub fn send_update_account_exp_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateAccountExpFail { tid, pcid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountContentQuotaOk` (LobbyDaemon 0x84aa0).
    pub fn send_update_account_content_quota_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, pcid: u64) {
        let p = LobbyGameUpdateAccountContentQuotaOk { tid, pcid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountContentQuotaFail` (LobbyDaemon 0x84b70).
    pub fn send_update_account_content_quota_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateAccountContentQuotaFail { tid, pcid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountRecycleTimeOk` (LobbyDaemon 0x84c50).
    pub fn send_update_account_recycle_time_ok(&self, cx: &mut Cx<'_, Msg, Job>, tid: u64, pcid: u64) {
        let p = LobbyGameUpdateAccountRecycleTimeOk { tid, pcid };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendUpdateAccountRecycleTimeFail` (LobbyDaemon 0x84d20).
    pub fn send_update_account_recycle_time_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        pcid: u64,
        reason: LobbyGameFailReason,
    ) {
        let p = LobbyGameUpdateAccountRecycleTimeFail { tid, pcid, reason };
        // PARITY: the C++ does not log a compose fail.
        let _ = self.send(cx, &p);
    }

    /// PDB: `GamedChannel::SendAccountInventoryNotify` (LobbyDaemon 0x81f30). Fragment format `"hiqQCqqi;Qq"`.
    pub fn send_account_inventory_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        pcid: u64,
        notification_type: u8,
        items: &[CharacterInventoryItem],
        item_remain: u8,
        goods_label_id_min: u64,
    ) {
        let mut fp = FragmentPacket::new(LobbyGameAccountInventoryNotify::CMD);
        // PARITY: the C++ does not test the result of the head and the tail compose.
        let _ = fp.compose(&LobbyGameAccountInventoryNotify {
            pcid,
            notification_type,
        });
        let _ = fp.start_repeat();
        for (index, item) in items.iter().enumerate() {
            let res = fp.compose(&LobbyGameAccountInventoryNotifyItem {
                instance_id: item.instance_id,
                label_id: item.label_id,
                data_id: item.data_id.cast_signed(),
            });
            if res.and_then(|()| fp.inc_repeat_count()).is_err() {
                tracing::error!(
                    index,
                    label_id = format_args!("0x{:X}", item.label_id),
                    item_instance_id = format_args!("0x{:X}", item.instance_id),
                    item_data_id = item.data_id,
                    "[gamed], send list character inventory item ok fail; compose item fail"
                );
                return;
            }
        }
        let _ = fp.pop_repeat_count();
        let _ = fp.compose(&LobbyGameAccountInventoryNotifyTail {
            item_remain,
            goods_label_id_min,
        });
        // PARITY: the C++ does not log a send fail.
        let _ = self.send_fragment(cx, &mut fp);
    }
}

/// PDB: `GamedChannelManager`. The directory of the registered gameds, one slot for each world id.
///
/// LIFT: each shard has a copy of the directory. The shard that takes a `HelloReq` adds the channel and posts
/// a `GamedUp` message to all shards. The number of worlds is small, so the directory is a `Vec` in wid order. The id
/// range is the range of `SharedChannelList`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GamedChannelManager {
    /// PDB: `SharedChannelList::_idmin` of `GamedChannelManager::_channels`.
    idmin: i16,
    /// The last id of `SharedChannelList`. `idmax < idmin` = not initialized.
    idmax: i16,
    /// PDB: `GamedChannelManager::_channels`.
    channels: Vec<GamedChannel>,
}

impl GamedChannelManager {
    /// An empty directory with no id range. Call [`Self::initialize`] before use.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            idmin: 0,
            idmax: -1,
            channels: Vec::new(),
        }
    }

    /// PDB: `GamedChannelManager::Initialize` (inline in `LobbyDaemon::initNetwork`, 0x9d520).
    ///
    /// LIFT: `SharedChannelList::Initialize` fails on `idmax == 0`, on `idmin > idmax` and on a second call.
    pub fn initialize(&mut self, idmin: i16, idmax: i16) -> bool {
        if idmax == 0 || idmin > idmax || self.idmax >= self.idmin {
            tracing::error!("[gamed], initialize fail; init channel list fail");
            return false;
        }
        self.idmin = idmin;
        self.idmax = idmax;
        true
    }

    const fn in_range(&self, wid: i16) -> bool {
        wid >= self.idmin && wid <= self.idmax
    }

    /// PDB: `GamedChannelManager::Add` (LobbyDaemon 0x803e0). Fails on wid 0, on a wid out of the range and on a
    /// wid that is in use.
    pub fn add(&mut self, channel: GamedChannel) -> bool {
        if channel.wid == 0 {
            tracing::error!("[gamed], add fail; invalid parameter");
            return false;
        }
        // PDB: `SharedChannelList::Set`.
        if !self.in_range(channel.wid) {
            tracing::error!(
                id = channel.wid,
                "[shared-channel-list], add fail; id out of range"
            );
            return false;
        }
        match self.channels.binary_search_by_key(&channel.wid, |c| c.wid) {
            Ok(_) => {
                tracing::error!(
                    id = channel.wid,
                    "[shared-channel-list], add fail; already exists"
                );
                false
            }
            Err(at) => {
                self.channels.insert(at, channel);
                true
            }
        }
    }

    /// PDB: `GamedChannelManager::Remove` (LobbyDaemon 0x804a0).
    pub fn remove(&mut self, wid: i16) -> Option<GamedChannel> {
        if wid == 0 {
            tracing::error!("[gamed], remove fail; invalid wid");
            return None;
        }
        if !self.in_range(wid) {
            // PARITY: the C++ text says "acquire" (the inline `SharedChannelList::Acquire`).
            tracing::error!(id = wid, "[shared-channel-list], acquire fail; id out of range");
            return None;
        }
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        Some(self.channels.remove(at))
    }

    /// PDB: `GamedChannelManager::Acquire` (LobbyDaemon 0x805b0). Finds a gamed by its wid.
    #[must_use]
    pub fn acquire(&self, wid: i16) -> Option<GamedChannel> {
        if wid == 0 {
            tracing::error!("[gamed], acquire fail; invalid wid");
            return None;
        }
        if !self.in_range(wid) {
            tracing::error!(id = wid, "[shared-channel-list], acquire fail; id out of range");
            return None;
        }
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        self.channels.get(at).copied()
    }

    /// LIFT: finds the gamed of a session. PDB: `Session::GetChannel` and `RawChannel::_owner` in
    /// `GamedChannelManager::PacketHandler` (0x80980) and `GamedChannelManager::OnClose` (0x80790).
    #[must_use]
    pub fn by_session(&self, session: SessionId) -> Option<GamedChannel> {
        self.channels.iter().find(|c| c.session == session).copied()
    }

    /// LIFT: the registered gameds in wid order.
    pub fn iter(&self) -> impl Iterator<Item = &GamedChannel> {
        self.channels.iter()
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::session;

    use super::*;
    use crate::tests::{H, Rec, config, fragment, send};

    fn gamed() -> SessionId {
        session(7)
    }

    fn name() -> WStr<'static> {
        WStr::from_bytes(b"N\0a\0").unwrap_or_else(|| unreachable!())
    }

    fn run(f: impl FnOnce(&mut Cx<'_, Msg, Job>)) -> Rec {
        let mut h = H::new(&config());
        let ((), mut rec) = h.with_cx(|_, cx| f(cx));
        assert_eq!(rec.len(), 1, "{rec:?}");
        rec.remove(0)
    }

    #[test]
    fn manager_add_remove_acquire() {
        let ch = |n, wid| GamedChannel {
            session: session(n),
            wid,
        };
        let mut m = GamedChannelManager::new();
        assert!(!m.add(ch(1, 1101)));
        assert!(m.acquire(1101).is_none());
        assert!(m.initialize(1101, 1110));
        assert!(!m.initialize(1101, 1110));
        assert!(!m.add(ch(1, 0)));
        assert!(!m.add(ch(1, 1100)));
        assert!(!m.add(ch(1, 1111)));
        assert!(m.add(ch(1, 1102)));
        assert!(m.add(ch(2, 1101)));
        assert!(!m.add(ch(3, 1102)));
        assert_eq!(m.acquire(1102).map(|c| c.session), Some(session(1)));
        assert_eq!(m.by_session(session(2)).map(|c| c.get_wid()), Some(1101));
        assert_eq!(m.iter().map(|c| c.wid).collect::<Vec<_>>(), [1101, 1102]);
        assert_eq!(m.remove(0), None);
        assert_eq!(m.remove(1100), None);
        assert_eq!(m.remove(1102).map(|c| c.session), Some(session(1)));
        assert_eq!(m.acquire(1102), None);
        assert_eq!(m.acquire(0), None);
    }

    #[test]
    fn changed_grade_reason_codes() {
        for (text, code) in [
            ("Activated", 1),
            ("ActivatedWithAdding", 2),
            ("Added", 3),
            ("Deleted", 4),
            ("DeletedAndExhausted", 5),
            ("", 0),
            ("deleted", 0),
        ] {
            assert_eq!(changed_grade_reason_code(text), code);
        }
    }

    #[test]
    fn sends_have_the_cpp_fields() {
        let g = GamedChannel {
            session: gamed(),
            wid: 1101,
        };
        let cases = vec![
            (
                run(|cx| {
                    g.send_stop_play_notify(cx, 0x11, 18);
                }),
                send(
                    gamed(),
                    &LobbyGameStopPlayNotify {
                        pcid: 0x11,
                        reason: 18,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_create_character_req(
                        cx,
                        0x11,
                        0x12,
                        Id128([0x13; 16]),
                        &[1, 2, 3],
                        0x15,
                        name(),
                        &[1, 2, 3],
                        true,
                        0x19,
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameCreateCharacterReq {
                        tid: 0x11,
                        pcid: 0x12,
                        game_account_id: [0x13; 16],
                        external_info_data: &[1, 2, 3],
                        ipaddress: 0x15,
                        character_name: name(),
                        character_creation_data: &[1, 2, 3],
                        jumping_character: 1,
                        top_character_level: 0x19,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_delete_character_req(cx, 0x11, 0x12, &[1, 2, 3], 0x14);
                }),
                send(
                    gamed(),
                    &LobbyGameDeleteCharacterReq {
                        tid: 0x11,
                        pcid: 0x12,
                        external_info_data: &[1, 2, 3],
                        ipaddress: 0x14,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_restore_character_req(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameRestoreCharacterReq {
                        tid: 0x11,
                        pcid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_delete_character_complete_notify(cx, 0x11);
                }),
                send(gamed(), &LobbyGameDeleteCharacterCompleteNotify { pcid: 0x11 }),
            ),
            (
                run(|cx| {
                    g.send_close_session_notify(cx, 0x11);
                }),
                send(gamed(), &LobbyGameCloseSessionNotify { clikey: 0x11 }),
            ),
            (
                run(|cx| {
                    g.send_kick_req(cx, 0x11, 0x12, 0x13, 0x14, 21);
                }),
                send(
                    gamed(),
                    &LobbyGameKickReq {
                        tid: 0x11,
                        pcid: 0x12,
                        clikey: 0x13,
                        gamekey: 0x14,
                        reason: 21,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_enter_world_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameEnterWorldFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_leave_world_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameLeaveWorldOk {
                        tid: 0x11,
                        token: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_leave_world_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameLeaveWorldFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_character_data_ok(cx, 0x11);
                }),
                send(gamed(), &LobbyGameUpdateCharacterDataOk { tid: 0x11 }),
            ),
            (
                run(|cx| {
                    g.send_update_character_data_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateCharacterDataFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_data_ok(cx, 0x11);
                }),
                send(gamed(), &LobbyGameUpdateAccountDataOk { tid: 0x11 }),
            ),
            (
                run(|cx| {
                    g.send_update_account_data_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountDataFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_try_register_guild_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameTryRegisterGuildOk {
                        tid: 0x11,
                        guildid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_try_register_guild_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameTryRegisterGuildFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_try_rename_guild_ok(cx, 0x11, 0x12, 19, 0x14);
                }),
                send(
                    gamed(),
                    &LobbyGameTryRenameGuildOk {
                        tid: 0x11,
                        guild_id: 0x12,
                        rename_guild_type: 19,
                        renamekey: 0x14,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_try_rename_guild_fail(cx, 0x11, 0x12, 19, LobbyGameFailReason(20));
                }),
                send(
                    gamed(),
                    &LobbyGameTryRenameGuildFail {
                        tid: 0x11,
                        guild_id: 0x12,
                        rename_guild_type: 19,
                        fail_reason: LobbyGameFailReason(20),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_start_charge_ok(cx, 0x11, name(), 0x13, 20, 0x15, 0x16);
                }),
                send(
                    gamed(),
                    &LobbyGameStartChargeOk {
                        tid: 0x11,
                        charge_key: name(),
                        remain_play_time: 0x13,
                        charge_base_type: 20,
                        item_id: 0x15,
                        reservations: 0x16,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_start_charge_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameStartChargeFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_stop_charge_ok(cx, 0x11);
                }),
                send(gamed(), &LobbyGameStopChargeOk { tid: 0x11 }),
            ),
            (
                run(|cx| {
                    g.send_stop_charge_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameStopChargeFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_charge_remain_time_notify(cx, 0x11, 0x12, 0x13, 0x14);
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateChargeRemainTimeNotify {
                        pcid: 0x11,
                        remain_play_time: 0x12,
                        reservations: 0x13,
                        item_id: 0x14,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_apply_new_charge_item_notify(cx, 0x11, name(), 0x13, 0x14, 0x15);
                }),
                send(
                    gamed(),
                    &LobbyGameApplyNewChargeItemNotify {
                        pcid: 0x11,
                        charge_key: name(),
                        remain_play_time: 0x13,
                        item_id: 0x14,
                        reservations: 0x15,
                    },
                ),
            ),
            (
                run(|cx| {
                    let _ =
                        g.send_change_character_appearance_req(cx, 0x11, 0x12, 0x13, &[1, 2, 3], &[1, 2, 3]);
                }),
                send(
                    gamed(),
                    &LobbyGameChangeCharacterAppearanceReq {
                        tid: 0x11,
                        service_id: 0x12,
                        pcid: 0x13,
                        showcase_data: &[1, 2, 3],
                        making_data: &[1, 2, 3],
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_change_character_sex_req(cx, 0x11, 0x12, 0x13, 1, &[1, 2, 3], &[1, 2, 3]);
                }),
                send(
                    gamed(),
                    &LobbyGameChangeCharacterSexReq {
                        tid: 0x11,
                        service_id: 0x12,
                        pcid: 0x13,
                        new_sex: 1,
                        showcase_data: &[1, 2, 3],
                        making_data: &[1, 2, 3],
                    },
                ),
            ),
            (
                run(|cx| {
                    let _ =
                        g.send_change_character_race_req(cx, 0x11, 0x12, 0x13, 1, 1, &[1, 2, 3], &[1, 2, 3]);
                }),
                send(
                    gamed(),
                    &LobbyGameChangeCharacterRaceReq {
                        tid: 0x11,
                        service_id: 0x12,
                        pcid: 0x13,
                        new_race: 1,
                        new_sex: 1,
                        showcase_data: &[1, 2, 3],
                        making_data: &[1, 2, 3],
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_rename_character_req(cx, 0x11, 0x12, 0x13, name(), name());
                }),
                send(
                    gamed(),
                    &LobbyGameRenameCharacterReq {
                        tid: 0x11,
                        service_id: 0x12,
                        pcid: 0x13,
                        old_name: name(),
                        new_name: name(),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
                        cx, 0x11, 0x12,
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                        tid: 0x11,
                        remain_quota: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
                        cx,
                        0x11,
                        LobbyGameFailReason(18),
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_upgrade_jumping_character_state_with_creation_quota_ok(cx, 0x11, 18, 0x13);
                }),
                send(
                    gamed(),
                    &LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaOk {
                        tid: 0x11,
                        jumping_character_state: 18,
                        remain_quota: 0x13,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_upgrade_jumping_character_state_with_creation_quota_fail(
                        cx,
                        0x11,
                        LobbyGameFailReason(18),
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_jumping_character_state_ok(cx, 0x11, 18);
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateJumpingCharacterStateOk {
                        tid: 0x11,
                        jumping_character_state: 18,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_jumping_character_state_fail(cx, 0x11, LobbyGameFailReason(18));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateJumpingCharacterStateFail {
                        tid: 0x11,
                        reason: LobbyGameFailReason(18),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_second_password_get_status_ok(cx, 0x11, 0x12, 19, 0x14, 0x15, 0x16, 0x17, 0x18);
                }),
                send(
                    gamed(),
                    &LobbyGameSecondPasswordGetStatusOk {
                        tid: 0x11,
                        pcid: 0x12,
                        block_status: 19,
                        auth_fail_limit_count: 0x14,
                        auth_fail_count: 0x15,
                        blocked_until: 0x16,
                        delete_at: 0x17,
                        action_mask: 0x18,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_second_password_get_status_fail(cx, 0x11, 0x12, LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameSecondPasswordGetStatusFail {
                        tid: 0x11,
                        pcid: 0x12,
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_second_password_is_verified_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameSecondPasswordIsVerifiedOk {
                        tid: 0x11,
                        pcid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_second_password_is_verified_fail(cx, 0x11, 0x12, LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameSecondPasswordIsVerifiedFail {
                        tid: 0x11,
                        pcid: 0x12,
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_auction_escrow_req(cx, 0x11, 0x12, 0x13, Id128([0x14; 16]), 0x15);
                }),
                send(
                    gamed(),
                    &LobbyGameAuctionEscrowReq {
                        tid: 0x11,
                        pcid: 0x12,
                        money: 0x13,
                        auction_id: [0x14; 16],
                        escrow_id: 0x15,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_get_grade_list_fail(cx, 0x11, 18, 0x13, LobbyGameFailReason(20));
                }),
                send(
                    gamed(),
                    &LobbyGameGetGradeListFail {
                        tid: 0x11,
                        location_hint: 18,
                        pcid: 0x13,
                        reason: LobbyGameFailReason(20),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_activate_grade_ok(cx, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16);
                }),
                send(
                    gamed(),
                    &LobbyGameActivateGradeOk {
                        tid: 0x11,
                        pcid: 0x12,
                        game_grade_key: 0x13,
                        grade_id: 0x14,
                        effective_from: 0x15,
                        effective_to: 0x16,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_activate_grade_fail(cx, 0x11, 0x12, 19, 0x14, LobbyGameFailReason(21));
                }),
                send(
                    gamed(),
                    &LobbyGameActivateGradeFail {
                        tid: 0x11,
                        pcid: 0x12,
                        key_type: 19,
                        key: 0x14,
                        reason: LobbyGameFailReason(21),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_changed_grade_notify(
                        cx, 0x11, 0x12, 0x13, 0x14, true, 0x16, 0x17, 0x18, "Deleted",
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameChangedGradeNotify {
                        pcid: 0x11,
                        revision: 0x12,
                        game_grade_key: 0x13,
                        grade_id: 0x14,
                        activation: 1,
                        grade_count: 0x16,
                        total_effective_from: 0x17,
                        total_effective_to: 0x18,
                        reason_code: 4,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_changed_grade_level_notify(cx, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17);
                }),
                send(
                    gamed(),
                    &LobbyGameChangedGradeLevelNotify {
                        pcid: 0x11,
                        revision: 0x12,
                        level_id: 0x13,
                        accumulate_grade_score: 0x14,
                        minimum_level_score: 0x15,
                        maximum_level_score: 0x16,
                        maximum_grade_score: 0x17,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_deposit_game_mileage_ok(
                        cx,
                        0x11,
                        18,
                        19,
                        0x14,
                        0x15,
                        0x16,
                        Id128([0x17; 16]),
                        0x18,
                        0x19,
                        0x1a,
                        0x1b,
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameDepositGameMileageOk {
                        tid: 0x11,
                        location_hint: 18,
                        deposit_type: 19,
                        request_id: 0x14,
                        external_key: 0x15,
                        pcid: 0x16,
                        user_id: [0x17; 16],
                        receipt_id: 0x18,
                        virtual_currency_id: 0x19,
                        virtual_currency_amount: 0x1a,
                        error_info: 0x1b,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_deposit_game_mileage_fail(
                        cx,
                        0x11,
                        18,
                        19,
                        0x14,
                        0x15,
                        0x16,
                        Id128([0x17; 16]),
                        LobbyGameFailReason(24),
                        0x19,
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameDepositGameMileageFail {
                        tid: 0x11,
                        location_hint: 18,
                        deposit_type: 19,
                        request_id: 0x14,
                        external_key: 0x15,
                        pcid: 0x16,
                        user_id: [0x17; 16],
                        fail_reason: LobbyGameFailReason(24),
                        error_info: 0x19,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_auction_bid_ok(cx, 0x11, Id128([0x12; 16]));
                }),
                send(
                    gamed(),
                    &LobbyGameAuctionBidOk {
                        pc_id: 0x11,
                        auction_id: [0x12; 16],
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_auction_bid_fail(cx, 0x11, Id128([0x12; 16]), LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameAuctionBidFail {
                        pc_id: 0x11,
                        auction_id: [0x12; 16],
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_take_account_time_based_play_reward_fail(
                        cx,
                        0x11,
                        0x12,
                        0x13,
                        20,
                        0x15,
                        0x16,
                        LobbyGameFailReason(23),
                        0x18,
                    );
                }),
                send(
                    gamed(),
                    &LobbyGameTakeAccountTimeBasedPlayRewardFail {
                        tid: 0x11,
                        pcid: 0x12,
                        schedule: 0x13,
                        target_type: 20,
                        play_time: 0x15,
                        request_time: 0x16,
                        fail_reason: LobbyGameFailReason(23),
                        error_info: 0x18,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_exp_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountExpOk {
                        tid: 0x11,
                        pcid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_exp_fail(cx, 0x11, 0x12, LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountExpFail {
                        tid: 0x11,
                        pcid: 0x12,
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_content_quota_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountContentQuotaOk {
                        tid: 0x11,
                        pcid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_content_quota_fail(cx, 0x11, 0x12, LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountContentQuotaFail {
                        tid: 0x11,
                        pcid: 0x12,
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_recycle_time_ok(cx, 0x11, 0x12);
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountRecycleTimeOk {
                        tid: 0x11,
                        pcid: 0x12,
                    },
                ),
            ),
            (
                run(|cx| {
                    g.send_update_account_recycle_time_fail(cx, 0x11, 0x12, LobbyGameFailReason(19));
                }),
                send(
                    gamed(),
                    &LobbyGameUpdateAccountRecycleTimeFail {
                        tid: 0x11,
                        pcid: 0x12,
                        reason: LobbyGameFailReason(19),
                    },
                ),
            ),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn change_character_req_rejects_empty_data() {
        let g = GamedChannel {
            session: gamed(),
            wid: 1101,
        };
        let mut h = H::new(&config());
        let (ok, rec) = h.with_cx(|_, cx| {
            [
                g.send_change_character_appearance_req(cx, 1, 2, 3, &[], &[1]),
                g.send_change_character_sex_req(cx, 1, 2, 3, 1, &[1], &[]),
                g.send_change_character_race_req(cx, 1, 2, 3, 1, 1, &[], &[]),
            ]
        });
        assert_eq!(ok, [false; 3]);
        assert!(rec.is_empty());
    }

    #[test]
    fn account_inventory_notify_is_one_fragment() {
        let g = GamedChannel {
            session: gamed(),
            wid: 1101,
        };
        let items = [
            CharacterInventoryItem {
                instance_id: 0x21,
                label_id: 0x22,
                data_id: 0x23,
            },
            CharacterInventoryItem {
                instance_id: 0x31,
                label_id: 0x32,
                data_id: 0x33,
            },
        ];
        let mut h = H::new(&config());
        let ((), rec) = h.with_cx(|_, cx| g.send_account_inventory_notify(cx, 0x11, 2, &items, 1, 0x44));
        let mut fp = FragmentPacket::new(LobbyGameAccountInventoryNotify::CMD);
        fp.compose(&LobbyGameAccountInventoryNotify {
            pcid: 0x11,
            notification_type: 2,
        })
        .unwrap();
        fp.start_repeat().unwrap();
        for item in &items {
            fp.compose(&LobbyGameAccountInventoryNotifyItem {
                instance_id: item.instance_id,
                label_id: item.label_id,
                data_id: item.data_id.cast_signed(),
            })
            .unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        fp.compose(&LobbyGameAccountInventoryNotifyTail {
            item_remain: 1,
            goods_label_id_min: 0x44,
        })
        .unwrap();
        assert_eq!(rec, fragment(gamed(), &mut fp));
    }

    #[test]
    fn send_from_another_shard_posts_the_frame() {
        let g = GamedChannel {
            session: SessionId::new(contract::ShardId(1), 7, 1).unwrap_or_else(|| unreachable!()),
            wid: 1101,
        };
        let mut h = H::new(&config());
        let (ok, rec) = h.with_cx(|_, cx| g.send_restore_character_req(cx, 0x11, 0x12));
        assert!(ok);
        let mut frame = LobbyGameRestoreCharacterReq::CMD.to_le_bytes().to_vec();
        frame.extend_from_slice(&crate::tests::body(&LobbyGameRestoreCharacterReq {
            tid: 0x11,
            pcid: 0x12,
        }));
        assert_eq!(
            rec,
            [contract::testing::Recorded::Post {
                to: Address::SessionOwner(g.session),
                msg: Msg::GateFrame {
                    session: g.session,
                    frame,
                },
            }]
        );
    }
}
