//! Packets between a game daemon (gamed) and LobbyDaemon.
//!
//! Source: bns-lift `include/pdb/LobbyDaemon/types.h` (the lift has no `LobbyGamePacketCommand.h`). Each packet
//! gives its C++ format string and call site.
//!
//! LIFT: only the packets of the ported sends and handlers are here.

use contract::WStr;

mod ids;

pub use ids::*;

packet! {
    /// Site: `LobbyDaemon/LobbyGamePacketHandler.cpp`, `HandleLobbyGame_HelloReq` (read).
    pub struct LobbyGameHelloReq: "LobbyGame_HelloReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_REQ_CMD, "hhhhh" {
        /// C++: `worldClusterId`.
        pub world_cluster_id: i16,
        /// C++: `worldId`.
        pub world_id: i16,
        /// C++: `packetVersion`.
        pub packet_version: i16,
        /// C++: `internalPort`.
        pub internal_port: u16,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGamePacketHandler.cpp`, `HandleLobbyGame_HelloReq` (send). The C++ sends the
    /// reason with format `h`; `E` gives the same 2 bytes.
    pub struct LobbyGameHelloFail: "LobbyGame_HelloFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_FAIL_CMD, "hh" {
        /// C++: `errorCode`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGamePacketHandler.cpp`, `HandleLobbyGame_ServiceOpenNotify` (read).
    pub struct LobbyGameServiceOpenNotify: "LobbyGame_ServiceOpenNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_SERVICE_OPEN_NOTIFY_CMD, "hhh" {
        /// C++: `worldClusterId`.
        pub world_cluster_id: i16,
        /// C++: `worldId`.
        pub world_id: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendStopPlayNotify` (send).
    pub struct LobbyGameStopPlayNotify: "LobbyGame_StopPlayNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_STOP_PLAY_NOTIFY_CMD, "hqQ" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`. The C++ gives an `int`; `Q` writes the low byte.
        pub reason: i8,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendCreateCharacterReq` (send).
    pub struct LobbyGameCreateCharacterReq<'a>: "LobbyGame_CreateCharacterReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CREATE_CHARACTER_REQ_CMD, "hqqobisbQh" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `gameAccountId`.
        pub game_account_id: [u8; 16],
        /// C++: `externalInfoData`.
        pub external_info_data: &'a [u8],
        /// C++: `ipaddress`.
        pub ipaddress: i32,
        /// C++: `characterName`.
        pub character_name: WStr<'a>,
        /// C++: `characterCreationData`.
        pub character_creation_data: &'a [u8],
        /// C++: `jumpingCharacter`.
        pub jumping_character: u8,
        /// C++: `topCharacterLevel`.
        pub top_character_level: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendDeleteCharacterReq` (send).
    pub struct LobbyGameDeleteCharacterReq<'a>: "LobbyGame_DeleteCharacterReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_DELETE_CHARACTER_REQ_CMD, "hqqbi" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `externalInfoData`.
        pub external_info_data: &'a [u8],
        /// C++: `ipaddress`.
        pub ipaddress: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendRestoreCharacterReq` (send).
    pub struct LobbyGameRestoreCharacterReq: "LobbyGame_RestoreCharacterReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_RESTORE_CHARACTER_REQ_CMD, "hqq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendDeleteCharacterCompleteNotify` (send).
    pub struct LobbyGameDeleteCharacterCompleteNotify: "LobbyGame_DeleteCharacterCompleteNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_DELETE_CHARACTER_COMPLETE_NOTIFY_CMD, "hq" {
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendCloseSessionNotify` (send).
    pub struct LobbyGameCloseSessionNotify: "LobbyGame_CloseSessionNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CLOSE_SESSION_NOTIFY_CMD, "hq" {
        /// C++: `clikey`.
        pub clikey: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendKickReq` (send).
    pub struct LobbyGameKickReq: "LobbyGame_KickReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_KICK_REQ_CMD, "hqqqqQ" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `clikey`.
        pub clikey: u64,
        /// C++: `gamekey`.
        pub gamekey: u64,
        /// C++: `reason`. The C++ gives an `int`; `Q` writes the low byte.
        pub reason: i8,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendEnterWorldFail` (send).
    pub struct LobbyGameEnterWorldFail: "LobbyGame_EnterWorldFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_ENTER_WORLD_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendLeaveWorldOk` (send).
    pub struct LobbyGameLeaveWorldOk: "LobbyGame_LeaveWorldOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_LEAVE_WORLD_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `token`.
        pub token: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendLeaveWorldFail` (send).
    pub struct LobbyGameLeaveWorldFail: "LobbyGame_LeaveWorldFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_LEAVE_WORLD_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateCharacterDataOk` (send).
    pub struct LobbyGameUpdateCharacterDataOk: "LobbyGame_UpdateCharacterDataOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_CHARACTER_DATA_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateCharacterDataFail` (send).
    pub struct LobbyGameUpdateCharacterDataFail: "LobbyGame_UpdateCharacterDataFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_CHARACTER_DATA_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountDataOk` (send).
    pub struct LobbyGameUpdateAccountDataOk: "LobbyGame_UpdateAccountDataOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_DATA_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountDataFail` (send).
    pub struct LobbyGameUpdateAccountDataFail: "LobbyGame_UpdateAccountDataFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_DATA_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendTryRegisterGuildOk` (send).
    pub struct LobbyGameTryRegisterGuildOk: "LobbyGame_TryRegisterGuildOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_TRY_REGISTER_GUILD_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `guildid`.
        pub guildid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendTryRegisterGuildFail` (send).
    pub struct LobbyGameTryRegisterGuildFail: "LobbyGame_TryRegisterGuildFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_TRY_REGISTER_GUILD_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendTryRenameGuildOk` (send).
    pub struct LobbyGameTryRenameGuildOk: "LobbyGame_TryRenameGuildOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_TRY_RENAME_GUILD_OK_CMD, "hqqcq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `guildId`.
        pub guild_id: u64,
        /// C++: `renameGuildType`.
        pub rename_guild_type: i8,
        /// C++: `renamekey`.
        pub renamekey: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendTryRenameGuildFail` (send).
    pub struct LobbyGameTryRenameGuildFail: "LobbyGame_TryRenameGuildFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_TRY_RENAME_GUILD_FAIL_CMD, "hqqcE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `guildId`.
        pub guild_id: u64,
        /// C++: `renameGuildType`.
        pub rename_guild_type: i8,
        /// C++: `failReason`.
        pub fail_reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendStartChargeOk` (send).
    pub struct LobbyGameStartChargeOk<'a>: "LobbyGame_StartChargeOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_START_CHARGE_OK_CMD, "hqsiQih" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `chargeKey`.
        pub charge_key: WStr<'a>,
        /// C++: `remainPlayTime`.
        pub remain_play_time: i32,
        /// C++: `chargeBaseType`. The C++ gives an `int`; `Q` writes the low byte.
        pub charge_base_type: i8,
        /// C++: `itemId`.
        pub item_id: u32,
        /// C++: `reservations`.
        pub reservations: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendStartChargeFail` (send).
    pub struct LobbyGameStartChargeFail: "LobbyGame_StartChargeFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_START_CHARGE_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendStopChargeOk` (send).
    pub struct LobbyGameStopChargeOk: "LobbyGame_StopChargeOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_STOP_CHARGE_OK_CMD, "hq" {
        /// C++: `tid`.
        pub tid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendStopChargeFail` (send).
    pub struct LobbyGameStopChargeFail: "LobbyGame_StopChargeFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_STOP_CHARGE_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateChargeRemainTimeNotify` (send).
    pub struct LobbyGameUpdateChargeRemainTimeNotify: "LobbyGame_UpdateChargeRemainTimeNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_CHARGE_REMAIN_TIME_NOTIFY_CMD, "hqihi" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `remainPlayTime`.
        pub remain_play_time: i32,
        /// C++: `reservations`.
        pub reservations: i16,
        /// C++: `itemId`.
        pub item_id: u32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendApplyNewChargeItemNotify` (send).
    pub struct LobbyGameApplyNewChargeItemNotify<'a>: "LobbyGame_ApplyNewChargeItemNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_APPLY_NEW_CHARGE_ITEM_NOTIFY_CMD, "hqsiih" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `chargeKey`.
        pub charge_key: WStr<'a>,
        /// C++: `remainPlayTime`.
        pub remain_play_time: i32,
        /// C++: `itemId`.
        pub item_id: u32,
        /// C++: `reservations`.
        pub reservations: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendChangeCharacterAppearanceReq` (send).
    pub struct LobbyGameChangeCharacterAppearanceReq<'a>: "LobbyGame_ChangeCharacterAppearanceReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CHANGE_CHARACTER_APPEARANCE_REQ_CMD, "hqqqbb" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `serviceId`.
        pub service_id: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `showcaseData`.
        pub showcase_data: &'a [u8],
        /// C++: `makingData`.
        pub making_data: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendChangeCharacterSexReq` (send).
    pub struct LobbyGameChangeCharacterSexReq<'a>: "LobbyGame_ChangeCharacterSexReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CHANGE_CHARACTER_SEX_REQ_CMD, "hqqqcbb" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `serviceId`.
        pub service_id: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `newSex`.
        pub new_sex: i8,
        /// C++: `showcaseData`.
        pub showcase_data: &'a [u8],
        /// C++: `makingData`.
        pub making_data: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendChangeCharacterRaceReq` (send).
    pub struct LobbyGameChangeCharacterRaceReq<'a>: "LobbyGame_ChangeCharacterRaceReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CHANGE_CHARACTER_RACE_REQ_CMD, "hqqqccbb" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `serviceId`.
        pub service_id: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `newRace`.
        pub new_race: i8,
        /// C++: `newSex`.
        pub new_sex: i8,
        /// C++: `showcaseData`.
        pub showcase_data: &'a [u8],
        /// C++: `makingData`.
        pub making_data: &'a [u8],
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendRenameCharacterReq` (send).
    pub struct LobbyGameRenameCharacterReq<'a>: "LobbyGame_RenameCharacterReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_RENAME_CHARACTER_REQ_CMD, "hqqqss" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `serviceId`.
        pub service_id: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `oldName`.
        pub old_name: WStr<'a>,
        /// C++: `newName`.
        pub new_name: WStr<'a>,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` (send).
    pub struct LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk: "LobbyGame_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA_WITH_ACCOUNT_INVENTORY_ITEM_OK_CMD, "hqi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `remainQuota`.
        pub remain_quota: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail` (send).
    pub struct LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail: "LobbyGame_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA_WITH_ACCOUNT_INVENTORY_ITEM_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpgradeJumpingCharacterStateWithCreationQuotaOk` (send).
    pub struct LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaOk: "LobbyGame_UpgradeJumpingCharacterStateWithCreationQuotaOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPGRADE_JUMPING_CHARACTER_STATE_WITH_CREATION_QUOTA_OK_CMD, "hqQi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `jumpingCharacterState`. The C++ gives an `int`; `Q` writes the low byte.
        pub jumping_character_state: i8,
        /// C++: `remainQuota`.
        pub remain_quota: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpgradeJumpingCharacterStateWithCreationQuotaFail` (send).
    pub struct LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail: "LobbyGame_UpgradeJumpingCharacterStateWithCreationQuotaFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPGRADE_JUMPING_CHARACTER_STATE_WITH_CREATION_QUOTA_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGamePacketHandler.cpp`, `HandleLobbyGame_NPPresenceKickReq` (send). The C++ gives
    /// `int` values; `Q` writes the low byte.
    pub struct LobbyGameNpPresenceKickNotify: "LobbyGame_NPPresenceKickNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_NP_PRESENCE_KICK_NOTIFY_CMD, "hqQQ" {
        /// C++: `pcdbid`.
        pub pcdbid: u64,
        /// C++: `targetApp`.
        pub target_app: i8,
        /// C++: `force`.
        pub force: i8,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateJumpingCharacterStateOk` (send).
    pub struct LobbyGameUpdateJumpingCharacterStateOk: "LobbyGame_UpdateJumpingCharacterStateOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_JUMPING_CHARACTER_STATE_OK_CMD, "hqQ" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `jumpingCharacterState`. The C++ gives an `int`; `Q` writes the low byte.
        pub jumping_character_state: i8,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateJumpingCharacterStateFail` (send).
    pub struct LobbyGameUpdateJumpingCharacterStateFail: "LobbyGame_UpdateJumpingCharacterStateFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_JUMPING_CHARACTER_STATE_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendSecondPasswordGetStatusOk` (send).
    pub struct LobbyGameSecondPasswordGetStatusOk: "LobbyGame_SecondPasswordGetStatusOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_SECOND_PASSWORD_GET_STATUS_OK_CMD, "hqqQiiqqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `blockStatus`. The C++ gives an `int`; `Q` writes the low byte.
        pub block_status: i8,
        /// C++: `authFailLimitCount`.
        pub auth_fail_limit_count: i32,
        /// C++: `authFailCount`.
        pub auth_fail_count: i32,
        /// C++: `blockedUntil`.
        pub blocked_until: i64,
        /// C++: `deleteAt`.
        pub delete_at: i64,
        /// C++: `actionMask`.
        pub action_mask: i64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendSecondPasswordGetStatusFail` (send).
    pub struct LobbyGameSecondPasswordGetStatusFail: "LobbyGame_SecondPasswordGetStatusFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_SECOND_PASSWORD_GET_STATUS_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendSecondPasswordIsVerifiedOk` (send).
    pub struct LobbyGameSecondPasswordIsVerifiedOk: "LobbyGame_SecondPasswordIsVerifiedOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_SECOND_PASSWORD_IS_VERIFIED_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendSecondPasswordIsVerifiedFail` (send).
    pub struct LobbyGameSecondPasswordIsVerifiedFail: "LobbyGame_SecondPasswordIsVerifiedFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_SECOND_PASSWORD_IS_VERIFIED_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendAuctionEscrowReq` (send).
    pub struct LobbyGameAuctionEscrowReq: "LobbyGame_AuctionEscrowReqCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_AUCTION_ESCROW_REQ_CMD, "hqqqoq" {
        /// C++: `t->GetTid()`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `money`.
        pub money: i64,
        /// C++: `auctionId`.
        pub auction_id: [u8; 16],
        /// C++: `escrowId`.
        pub escrow_id: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendGetGradeListFail` (send).
    pub struct LobbyGameGetGradeListFail: "LobbyGame_GetGradeListFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_GET_GRADE_LIST_FAIL_CMD, "hqQqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `locationHint`. The C++ gives an `int`; `Q` writes the low byte.
        pub location_hint: i8,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendActivateGradeOk` (send).
    pub struct LobbyGameActivateGradeOk: "LobbyGame_ActivateGradeOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_ACTIVATE_GRADE_OK_CMD, "hqqiiqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `gameGradeKey`.
        pub game_grade_key: i32,
        /// C++: `gradeId`.
        pub grade_id: i32,
        /// C++: `effectiveFrom`.
        pub effective_from: i64,
        /// C++: `effectiveTo`.
        pub effective_to: i64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendActivateGradeFail` (send).
    pub struct LobbyGameActivateGradeFail: "LobbyGame_ActivateGradeFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_ACTIVATE_GRADE_FAIL_CMD, "hqqQiE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `keyType`. The C++ gives an `int`; `Q` writes the low byte.
        pub key_type: i8,
        /// C++: `key`.
        pub key: i32,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendChangedGradeNotify` (send).
    pub struct LobbyGameChangedGradeNotify: "LobbyGame_ChangedGradeNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CHANGED_GRADE_NOTIFY_CMD, "hqiiiQiqqQ" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `revision`.
        pub revision: i32,
        /// C++: `gameGradeKey`.
        pub game_grade_key: i32,
        /// C++: `gradeId`.
        pub grade_id: i32,
        /// C++: `activation`.
        pub activation: u8,
        /// C++: `gradeCount`.
        pub grade_count: i32,
        /// C++: `totalEffectiveFrom`.
        pub total_effective_from: i64,
        /// C++: `totalEffectiveTo`.
        pub total_effective_to: i64,
        /// C++: `reasonCode`. The C++ gives an `int`; `Q` writes the low byte.
        pub reason_code: i8,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendChangedGradeLevelNotify` (send).
    pub struct LobbyGameChangedGradeLevelNotify: "LobbyGame_ChangedGradeLevelNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_CHANGED_GRADE_LEVEL_NOTIFY_CMD, "hqiiiiii" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `revision`.
        pub revision: i32,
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
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendDepositGameMileageOk` (send).
    pub struct LobbyGameDepositGameMileageOk: "LobbyGame_DepositGameMileageOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_DEPOSIT_GAME_MILEAGE_OK_CMD, "hqQQqqqoqhqi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `locationHint`. The C++ gives an `int`; `Q` writes the low byte.
        pub location_hint: i8,
        /// C++: `depositType`. The C++ gives an `int`; `Q` writes the low byte.
        pub deposit_type: i8,
        /// C++: `requestId`.
        pub request_id: u64,
        /// C++: `externalKey`.
        pub external_key: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `userId`.
        pub user_id: [u8; 16],
        /// C++: `receiptId`.
        pub receipt_id: u64,
        /// C++: `virtualCurrencyId`.
        pub virtual_currency_id: i16,
        /// C++: `virtualCurrencyAmount`.
        pub virtual_currency_amount: i64,
        /// C++: `errorInfo`.
        pub error_info: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendDepositGameMileageFail` (send).
    pub struct LobbyGameDepositGameMileageFail: "LobbyGame_DepositGameMileageFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_DEPOSIT_GAME_MILEAGE_FAIL_CMD, "hqQQqqqoEi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `locationHint`. The C++ gives an `int`; `Q` writes the low byte.
        pub location_hint: i8,
        /// C++: `depositType`. The C++ gives an `int`; `Q` writes the low byte.
        pub deposit_type: i8,
        /// C++: `requestId`.
        pub request_id: u64,
        /// C++: `externalKey`.
        pub external_key: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `userId`.
        pub user_id: [u8; 16],
        /// C++: `failReason`.
        pub fail_reason: LobbyGameFailReason,
        /// C++: `errorInfo`.
        pub error_info: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendAuctionBidOk` (send).
    pub struct LobbyGameAuctionBidOk: "LobbyGame_AuctionBidOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_AUCTION_BID_OK_CMD, "hqo" {
        /// C++: `pcId`.
        pub pc_id: u64,
        /// C++: `auctionId`.
        pub auction_id: [u8; 16],
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendAuctionBidFail` (send).
    pub struct LobbyGameAuctionBidFail: "LobbyGame_AuctionBidFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_AUCTION_BID_FAIL_CMD, "hqoE" {
        /// C++: `pcId`.
        pub pc_id: u64,
        /// C++: `auctionId`.
        pub auction_id: [u8; 16],
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendTakeAccountTimeBasedPlayRewardFail` (send).
    pub struct LobbyGameTakeAccountTimeBasedPlayRewardFail: "LobbyGame_TakeAccountTimeBasedPlayRewardFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_TAKE_ACCOUNT_TIME_BASED_PLAY_REWARD_FAIL_CMD, "hqqiQhqEi" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `schedule`.
        pub schedule: i32,
        /// C++: `targetType`. The C++ gives an `int`; `Q` writes the low byte.
        pub target_type: i8,
        /// C++: `playTime`.
        pub play_time: i16,
        /// C++: `requestTime`.
        pub request_time: i64,
        /// C++: `failReason`.
        pub fail_reason: LobbyGameFailReason,
        /// C++: `errorInfo`.
        pub error_info: i32,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountExpOk` (send).
    pub struct LobbyGameUpdateAccountExpOk: "LobbyGame_UpdateAccountExpOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_EXP_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountExpFail` (send).
    pub struct LobbyGameUpdateAccountExpFail: "LobbyGame_UpdateAccountExpFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_EXP_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountContentQuotaOk` (send).
    pub struct LobbyGameUpdateAccountContentQuotaOk: "LobbyGame_UpdateAccountContentQuotaOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_CONTENT_QUOTA_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountContentQuotaFail` (send).
    pub struct LobbyGameUpdateAccountContentQuotaFail: "LobbyGame_UpdateAccountContentQuotaFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_CONTENT_QUOTA_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountRecycleTimeOk` (send).
    pub struct LobbyGameUpdateAccountRecycleTimeOk: "LobbyGame_UpdateAccountRecycleTimeOkCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_RECYCLE_TIME_OK_CMD, "hqq" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
    }
}

packet! {
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendUpdateAccountRecycleTimeFail` (send).
    pub struct LobbyGameUpdateAccountRecycleTimeFail: "LobbyGame_UpdateAccountRecycleTimeFailCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_UPDATE_ACCOUNT_RECYCLE_TIME_FAIL_CMD, "hqqE" {
        /// C++: `tid`.
        pub tid: u64,
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `reason`.
        pub reason: LobbyGameFailReason,
    }
}

fragment_head! {
    /// Full C++ format: `"hiqQCqqi;Qq"`.
    /// Site: `LobbyDaemon/GamedChannel.cpp`, `GamedChannel::SendAccountInventoryNotify` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyGameAccountInventoryNotify { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyGameAccountInventoryNotifyItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    /// 6. `compose(&LobbyGameAccountInventoryNotifyTail { .. })`
    pub struct LobbyGameAccountInventoryNotify: "LobbyGame_AccountInventoryNotifyCmd"
        = LobbyGameMainPacketCommand::LOBBY_GAME_ACCOUNT_INVENTORY_NOTIFY_CMD, "hiqQ" {
        /// C++: `pcid`.
        pub pcid: u64,
        /// C++: `notificationType` (`char`, sent as `unsigned int`; `Q` writes the low byte).
        pub notification_type: u8,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// One item of [`LobbyGameAccountInventoryNotify`].
    pub struct LobbyGameAccountInventoryNotifyItem: "qqi" {
        /// C++: `items->instanceId`.
        pub instance_id: u64,
        /// C++: `items->labelId`.
        pub label_id: u64,
        /// C++: `items->dataId` (sent as `int`).
        pub data_id: i32,
    }
}

// LIFT: no PDB name. A group of fields of a fragment packet.
record! {
    /// The fields after the item list of [`LobbyGameAccountInventoryNotify`].
    pub struct LobbyGameAccountInventoryNotifyTail: "Qq" {
        /// C++: `itemRemain` (`char`, sent as `unsigned int`; `Q` writes the low byte).
        pub item_remain: u8,
        /// C++: `goodsLabelIdMin`.
        pub goods_label_id_min: u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{check, check_fragment, check_record, w};
    use contract::wire::Command;

    #[test]
    fn lobby_game_hello_req_bytes() {
        check(
            command_name,
            &LobbyGameHelloReq {
                world_cluster_id: 0x0B,
                world_id: 1101,
                packet_version: 83,
                internal_port: 0xA1B2,
            },
            &[0x0B, 0x00, 0x4D, 0x04, 0x53, 0x00, 0xB2, 0xA1],
        );
    }

    #[test]
    fn lobby_game_service_open_notify_bytes() {
        check(
            command_name,
            &LobbyGameServiceOpenNotify {
                world_cluster_id: 0x0B,
                world_id: 1101,
            },
            &[0x0B, 0x00, 0x4D, 0x04],
        );
    }

    #[test]
    fn lobby_game_hello_fail_bytes() {
        check(
            command_name,
            &LobbyGameHelloFail {
                reason: LobbyGameFailReason(9),
            },
            &[0x09, 0x00],
        );
    }

    #[test]
    fn lobby_game_stop_play_notify_bytes() {
        check(
            command_name,
            &LobbyGameStopPlayNotify {
                pcid: 0x1817161514131211,
                reason: 0x19,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19],
        );
    }

    #[test]
    fn lobby_game_create_character_req_bytes() {
        check(
            command_name,
            &LobbyGameCreateCharacterReq {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                game_account_id: [
                    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
                    0x30,
                ],
                external_info_data: &[0x31, 0x32, 0x33],
                ipaddress: 0x37363534,
                character_name: w(b"A\0z\0"),
                character_creation_data: &[0x38, 0x39, 0x3A],
                jumping_character: 0x3B,
                top_character_level: 0x3D3C,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x03, 0x00, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x02, 0x00, 0x41, 0x00,
                0x7A, 0x00, 0x03, 0x00, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
            ],
        );
    }

    #[test]
    fn lobby_game_delete_character_req_bytes() {
        check(
            command_name,
            &LobbyGameDeleteCharacterReq {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                external_info_data: &[0x21, 0x22, 0x23],
                ipaddress: 0x27262524,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x03, 0x00, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
            ],
        );
    }

    #[test]
    fn lobby_game_restore_character_req_bytes() {
        check(
            command_name,
            &LobbyGameRestoreCharacterReq {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_delete_character_complete_notify_bytes() {
        check(
            command_name,
            &LobbyGameDeleteCharacterCompleteNotify {
                pcid: 0x1817161514131211,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
        );
    }

    #[test]
    fn lobby_game_close_session_notify_bytes() {
        check(
            command_name,
            &LobbyGameCloseSessionNotify {
                clikey: 0x1817161514131211,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
        );
    }

    #[test]
    fn lobby_game_kick_req_bytes() {
        check(
            command_name,
            &LobbyGameKickReq {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                clikey: 0x2827262524232221,
                gamekey: 0x302F2E2D2C2B2A29,
                reason: 0x31,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31,
            ],
        );
    }

    #[test]
    fn lobby_game_enter_world_fail_bytes() {
        check(
            command_name,
            &LobbyGameEnterWorldFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_leave_world_ok_bytes() {
        check(
            command_name,
            &LobbyGameLeaveWorldOk {
                tid: 0x1817161514131211,
                token: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_leave_world_fail_bytes() {
        check(
            command_name,
            &LobbyGameLeaveWorldFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_update_character_data_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateCharacterDataOk {
                tid: 0x1817161514131211,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
        );
    }

    #[test]
    fn lobby_game_update_character_data_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateCharacterDataFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_update_account_data_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountDataOk {
                tid: 0x1817161514131211,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
        );
    }

    #[test]
    fn lobby_game_update_account_data_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountDataFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_try_register_guild_ok_bytes() {
        check(
            command_name,
            &LobbyGameTryRegisterGuildOk {
                tid: 0x1817161514131211,
                guildid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_try_register_guild_fail_bytes() {
        check(
            command_name,
            &LobbyGameTryRegisterGuildFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_try_rename_guild_ok_bytes() {
        check(
            command_name,
            &LobbyGameTryRenameGuildOk {
                tid: 0x1817161514131211,
                guild_id: 0x201F1E1D1C1B1A19,
                rename_guild_type: 0x21,
                renamekey: 0x2928272625242322,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29,
            ],
        );
    }

    #[test]
    fn lobby_game_try_rename_guild_fail_bytes() {
        check(
            command_name,
            &LobbyGameTryRenameGuildFail {
                tid: 0x1817161514131211,
                guild_id: 0x201F1E1D1C1B1A19,
                rename_guild_type: 0x21,
                fail_reason: LobbyGameFailReason(0x2322),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23,
            ],
        );
    }

    #[test]
    fn lobby_game_start_charge_ok_bytes() {
        check(
            command_name,
            &LobbyGameStartChargeOk {
                tid: 0x1817161514131211,
                charge_key: w(b"A\0z\0"),
                remain_play_time: 0x1C1B1A19,
                charge_base_type: 0x1D,
                item_id: 0x21201F1E,
                reservations: 0x2322,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x02, 0x00, 0x41, 0x00, 0x7A, 0x00, 0x19,
                0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
            ],
        );
    }

    #[test]
    fn lobby_game_start_charge_fail_bytes() {
        check(
            command_name,
            &LobbyGameStartChargeFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_stop_charge_ok_bytes() {
        check(
            command_name,
            &LobbyGameStopChargeOk {
                tid: 0x1817161514131211,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
        );
    }

    #[test]
    fn lobby_game_stop_charge_fail_bytes() {
        check(
            command_name,
            &LobbyGameStopChargeFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_update_charge_remain_time_notify_bytes() {
        check(
            command_name,
            &LobbyGameUpdateChargeRemainTimeNotify {
                pcid: 0x1817161514131211,
                remain_play_time: 0x1C1B1A19,
                reservations: 0x1E1D,
                item_id: 0x2221201F,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_apply_new_charge_item_notify_bytes() {
        check(
            command_name,
            &LobbyGameApplyNewChargeItemNotify {
                pcid: 0x1817161514131211,
                charge_key: w(b"A\0z\0"),
                remain_play_time: 0x1C1B1A19,
                item_id: 0x201F1E1D,
                reservations: 0x2221,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x02, 0x00, 0x41, 0x00, 0x7A, 0x00, 0x19,
                0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_change_character_appearance_req_bytes() {
        check(
            command_name,
            &LobbyGameChangeCharacterAppearanceReq {
                tid: 0x1817161514131211,
                service_id: 0x201F1E1D1C1B1A19,
                pcid: 0x2827262524232221,
                showcase_data: &[0x29, 0x2A, 0x2B],
                making_data: &[0x2C, 0x2D, 0x2E],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x03, 0x00, 0x29, 0x2A, 0x2B, 0x03,
                0x00, 0x2C, 0x2D, 0x2E,
            ],
        );
    }

    #[test]
    fn lobby_game_change_character_sex_req_bytes() {
        check(
            command_name,
            &LobbyGameChangeCharacterSexReq {
                tid: 0x1817161514131211,
                service_id: 0x201F1E1D1C1B1A19,
                pcid: 0x2827262524232221,
                new_sex: 0x29,
                showcase_data: &[0x2A, 0x2B, 0x2C],
                making_data: &[0x2D, 0x2E, 0x2F],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x03, 0x00, 0x2A, 0x2B, 0x2C,
                0x03, 0x00, 0x2D, 0x2E, 0x2F,
            ],
        );
    }

    #[test]
    fn lobby_game_change_character_race_req_bytes() {
        check(
            command_name,
            &LobbyGameChangeCharacterRaceReq {
                tid: 0x1817161514131211,
                service_id: 0x201F1E1D1C1B1A19,
                pcid: 0x2827262524232221,
                new_race: 0x29,
                new_sex: 0x2A,
                showcase_data: &[0x2B, 0x2C, 0x2D],
                making_data: &[0x2E, 0x2F, 0x30],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x03, 0x00, 0x2B, 0x2C,
                0x2D, 0x03, 0x00, 0x2E, 0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_game_rename_character_req_bytes() {
        check(
            command_name,
            &LobbyGameRenameCharacterReq {
                tid: 0x1817161514131211,
                service_id: 0x201F1E1D1C1B1A19,
                pcid: 0x2827262524232221,
                old_name: w(b"A\0z\0"),
                new_name: w(b"A\0z\0"),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x02, 0x00, 0x41, 0x00, 0x7A, 0x00,
                0x02, 0x00, 0x41, 0x00, 0x7A, 0x00,
            ],
        );
    }

    #[test]
    fn lobby_game_extend_jumping_character_creation_quota_with_account_inventory_item_ok_bytes() {
        check(
            command_name,
            &LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                tid: 0x1817161514131211,
                remain_quota: 0x1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C,
            ],
        );
    }

    #[test]
    fn lobby_game_extend_jumping_character_creation_quota_with_account_inventory_item_fail_bytes() {
        check(
            command_name,
            &LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_upgrade_jumping_character_state_with_creation_quota_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaOk {
                tid: 0x1817161514131211,
                jumping_character_state: 0x19,
                remain_quota: 0x1D1C1B1A,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D,
            ],
        );
    }

    #[test]
    fn lobby_game_upgrade_jumping_character_state_with_creation_quota_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpgradeJumpingCharacterStateWithCreationQuotaFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_np_presence_kick_notify_bytes() {
        check(
            command_name,
            &LobbyGameNpPresenceKickNotify {
                pcdbid: 0x1817161514131211,
                target_app: 0x19,
                force: 0x1A,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_update_jumping_character_state_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateJumpingCharacterStateOk {
                tid: 0x1817161514131211,
                jumping_character_state: 0x19,
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19],
        );
    }

    #[test]
    fn lobby_game_update_jumping_character_state_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateJumpingCharacterStateFail {
                tid: 0x1817161514131211,
                reason: LobbyGameFailReason(0x1A19),
            },
            &[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A],
        );
    }

    #[test]
    fn lobby_game_second_password_get_status_ok_bytes() {
        check(
            command_name,
            &LobbyGameSecondPasswordGetStatusOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                block_status: 0x21,
                auth_fail_limit_count: 0x25242322,
                auth_fail_count: 0x29282726,
                blocked_until: 0x31302F2E2D2C2B2A,
                delete_at: 0x3938373635343332,
                action_mask: 0x41403F3E3D3C3B3A,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
                0x3E, 0x3F, 0x40, 0x41,
            ],
        );
    }

    #[test]
    fn lobby_game_second_password_get_status_fail_bytes() {
        check(
            command_name,
            &LobbyGameSecondPasswordGetStatusFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                reason: LobbyGameFailReason(0x2221),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_second_password_is_verified_ok_bytes() {
        check(
            command_name,
            &LobbyGameSecondPasswordIsVerifiedOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_second_password_is_verified_fail_bytes() {
        check(
            command_name,
            &LobbyGameSecondPasswordIsVerifiedFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                reason: LobbyGameFailReason(0x2221),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_auction_escrow_req_bytes() {
        check(
            command_name,
            &LobbyGameAuctionEscrowReq {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                money: 0x2827262524232221,
                auction_id: [
                    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
                    0x38,
                ],
                escrow_id: 0x403F3E3D3C3B3A39,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
                0x3E, 0x3F, 0x40,
            ],
        );
    }

    #[test]
    fn lobby_game_get_grade_list_fail_bytes() {
        check(
            command_name,
            &LobbyGameGetGradeListFail {
                tid: 0x1817161514131211,
                location_hint: 0x19,
                pcid: 0x21201F1E1D1C1B1A,
                reason: LobbyGameFailReason(0x2322),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23,
            ],
        );
    }

    #[test]
    fn lobby_game_activate_grade_ok_bytes() {
        check(
            command_name,
            &LobbyGameActivateGradeOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                game_grade_key: 0x24232221,
                grade_id: 0x28272625,
                effective_from: 0x302F2E2D2C2B2A29,
                effective_to: 0x3837363534333231,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ],
        );
    }

    #[test]
    fn lobby_game_activate_grade_fail_bytes() {
        check(
            command_name,
            &LobbyGameActivateGradeFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                key_type: 0x21,
                key: 0x25242322,
                reason: LobbyGameFailReason(0x2726),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
            ],
        );
    }

    #[test]
    fn lobby_game_changed_grade_notify_bytes() {
        check(
            command_name,
            &LobbyGameChangedGradeNotify {
                pcid: 0x1817161514131211,
                revision: 0x1C1B1A19,
                game_grade_key: 0x201F1E1D,
                grade_id: 0x24232221,
                activation: 0x25,
                grade_count: 0x29282726,
                total_effective_from: 0x31302F2E2D2C2B2A,
                total_effective_to: 0x3938373635343332,
                reason_code: 0x3A,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A,
            ],
        );
    }

    #[test]
    fn lobby_game_changed_grade_level_notify_bytes() {
        check(
            command_name,
            &LobbyGameChangedGradeLevelNotify {
                pcid: 0x1817161514131211,
                revision: 0x1C1B1A19,
                level_id: 0x201F1E1D,
                accumulate_grade_score: 0x24232221,
                minimum_level_score: 0x28272625,
                maximum_level_score: 0x2C2B2A29,
                maximum_grade_score: 0x302F2E2D,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30,
            ],
        );
    }

    #[test]
    fn lobby_game_deposit_game_mileage_ok_bytes() {
        check(
            command_name,
            &LobbyGameDepositGameMileageOk {
                tid: 0x1817161514131211,
                location_hint: 0x19,
                deposit_type: 0x1A,
                request_id: 0x2221201F1E1D1C1B,
                external_key: 0x2A29282726252423,
                pcid: 0x3231302F2E2D2C2B,
                user_id: [
                    0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41,
                    0x42,
                ],
                receipt_id: 0x4A49484746454443,
                virtual_currency_id: 0x4C4B,
                virtual_currency_amount: 0x54535251504F4E4D,
                error_info: 0x58575655,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
                0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C,
                0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58,
            ],
        );
    }

    #[test]
    fn lobby_game_deposit_game_mileage_fail_bytes() {
        check(
            command_name,
            &LobbyGameDepositGameMileageFail {
                tid: 0x1817161514131211,
                location_hint: 0x19,
                deposit_type: 0x1A,
                request_id: 0x2221201F1E1D1C1B,
                external_key: 0x2A29282726252423,
                pcid: 0x3231302F2E2D2C2B,
                user_id: [
                    0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41,
                    0x42,
                ],
                fail_reason: LobbyGameFailReason(0x4443),
                error_info: 0x48474645,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
                0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
            ],
        );
    }

    #[test]
    fn lobby_game_auction_bid_ok_bytes() {
        check(
            command_name,
            &LobbyGameAuctionBidOk {
                pc_id: 0x1817161514131211,
                auction_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
            ],
        );
    }

    #[test]
    fn lobby_game_auction_bid_fail_bytes() {
        check(
            command_name,
            &LobbyGameAuctionBidFail {
                pc_id: 0x1817161514131211,
                auction_id: [
                    0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                    0x28,
                ],
                reason: LobbyGameFailReason(0x2A29),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
            ],
        );
    }

    #[test]
    fn lobby_game_take_account_time_based_play_reward_fail_bytes() {
        check(
            command_name,
            &LobbyGameTakeAccountTimeBasedPlayRewardFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                schedule: 0x24232221,
                target_type: 0x25,
                play_time: 0x2726,
                request_time: 0x2F2E2D2C2B2A2928,
                fail_reason: LobbyGameFailReason(0x3130),
                error_info: 0x35343332,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E,
                0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_exp_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountExpOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_exp_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountExpFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                reason: LobbyGameFailReason(0x2221),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_content_quota_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountContentQuotaOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_content_quota_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountContentQuotaFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                reason: LobbyGameFailReason(0x2221),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_recycle_time_ok_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountRecycleTimeOk {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20,
            ],
        );
    }

    #[test]
    fn lobby_game_update_account_recycle_time_fail_bytes() {
        check(
            command_name,
            &LobbyGameUpdateAccountRecycleTimeFail {
                tid: 0x1817161514131211,
                pcid: 0x201F1E1D1C1B1A19,
                reason: LobbyGameFailReason(0x2221),
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
                0x20, 0x21, 0x22,
            ],
        );
    }

    #[test]
    fn lobby_game_account_inventory_notify_item_bytes() {
        check_record(
            &LobbyGameAccountInventoryNotifyItem {
                instance_id: 0x1817_1615_1413_1211,
                label_id: 0x2827_2625_2423_2221,
                data_id: 0x3433_3231,
            },
            &[
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
                0x28, 0x31, 0x32, 0x33, 0x34,
            ],
        );
    }

    #[test]
    fn lobby_game_account_inventory_notify_tail_bytes() {
        check_record(
            &LobbyGameAccountInventoryNotifyTail {
                item_remain: 0x41,
                goods_label_id_min: 0x5857_5655_5453_5251,
            },
            &[0x41, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58],
        );
    }

    #[test]
    fn lobby_game_account_inventory_notify_frame() {
        check_fragment(
            command_name,
            LobbyGameAccountInventoryNotify::CMD,
            LobbyGameAccountInventoryNotify::NAME,
            "hiqQCqqi;Qq",
            |fp| {
                fp.compose(&LobbyGameAccountInventoryNotify {
                    pcid: 0x0807_0605_0403_0201,
                    notification_type: 3,
                })
                .unwrap();
                fp.start_repeat().unwrap();
                fp.compose(&LobbyGameAccountInventoryNotifyItem {
                    instance_id: 0x11,
                    label_id: 0x22,
                    data_id: 0x33,
                })
                .unwrap();
                fp.inc_repeat_count().unwrap();
                fp.pop_repeat_count().unwrap();
                fp.compose(&LobbyGameAccountInventoryNotifyTail {
                    item_remain: 1,
                    goods_label_id_min: 0x44,
                })
                .unwrap();
            },
            &[
                0x38, 0x00, 0x28, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x03,
                0x01, 0x00, 0x11, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x22, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x33, 0x00, 0x00, 0x00, 0x01, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00,
            ],
        );
    }
}
