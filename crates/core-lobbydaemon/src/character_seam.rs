//! LIFT: the stand-ins that the character jobs and services use for the parts of the daemon that are not ported
//! (game world registry, gamed channel, NP slot service, config keys that the host does not read). No C++ file.
//!
//! A job gets a copy of [`CharacterSeam`] in its constructor. The production value ([`CharacterSeam::DEFAULT`])
//! does what the C++ does when the part is missing: no world, no gamed channel, no NP channel. A test gives
//! other values to reach the later branches.

use std::borrow::Cow;

use bloodlib::string_util::Id128;

use crate::Env;
use crate::character::{Character, ClientState};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_db_call::{DbReply, LobbyDbCall};
use crate::lobby_job::LobbyJob;
use crate::lobby_locale::LobbyLocaleSet;
use crate::rule_set::banned_word_filter_result::{SWF_ERROR, SWF_FORBIDDEN, SWF_INVALID_PARAMETER, SWF_OK};

/// PDB: `LobbyConfig`, the keys of the character jobs that [`crate::Config`] does not have.
///
/// LIFT: the host does not read these keys yet. Each field has the C++ default of `LobbyConfigDef.cpp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterConfig {
    /// PDB: `LobbyConfig::_enableContentBan` (`enable-content-ban`).
    pub enable_content_ban: bool,
    /// PDB: `LobbyConfig::_contentBanIdForJumpingCharacter` (`content-ban-id-for-jumping-character`).
    pub content_ban_id_for_jumping_character: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMin` (`allowed-min-character-name-length`).
    pub allowed_character_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameLenMax` (`allowed-max-character-name-length`).
    pub allowed_character_name_len_max: i32,
    /// PDB: `LobbyConfig::_allowedCharacterNameSpaceAmount` (`allowed-character-name-space-amount`).
    pub allowed_character_name_space_amount: i32,
    /// PDB: `LobbyConfig::_enableNumericForCharacterName` (`enable-numeric-for-character-name`).
    pub enable_numeric_for_character_name: bool,
    /// PDB: `LobbyConfig::_forceSentenceCaseForCharacterName` (`force-sentence-case-for-character-name`).
    pub force_sentence_case_for_character_name: bool,
    /// PDB: `LobbyConfig::_enableMultilingualCharacterName` (`enable-multilingual-for-character-name`).
    pub enable_multilingual_character_name: bool,
    /// PDB: `LobbyConfig::_forbiddenCharactersForCharacterName` (`forbidden-characters-for-character-name`).
    pub forbidden_characters_for_character_name: Vec<u16>,
    /// PDB: `LobbyConfig::_enableJumpingCharacterCreation` (`enable-jumping-character-creation`).
    pub enable_jumping_character_creation: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuota` (`use-jumping-character-creation-quota`).
    pub use_jumping_character_creation_quota: bool,
    /// PDB: `LobbyConfig::_useJumpingCharacterCreationQuotaInWorld`
    /// (`use-jumping-character-creation-quota-in-world`).
    pub use_jumping_character_creation_quota_in_world: bool,
    /// PDB: `LobbyConfig::_tencentUICEnable` (`tencent-uic-enable`).
    pub tencent_uic_enable: bool,
    /// PDB: `LobbyConfig::_enableSecondPassword` (`enable-second-password`).
    pub enable_second_password: bool,
    /// PDB: `LobbyConfig::_secondPasswordType` (`second-password-type`).
    pub second_password_type: i32,
    /// PDB: `LobbyConfig::_useAccountInventory` (`use-account-inventory`).
    pub use_account_inventory: bool,
    /// PDB: `LobbyConfig::_checkCharacterGoodsForCharacterDeletion`
    /// (`check-character-goods-for-character-deletion`).
    pub check_character_goods_for_character_deletion: bool,
    /// PDB: `LobbyConfig::_waitCharacterDeletion` (`wait-character-deletion`).
    pub wait_character_deletion: bool,
    /// PDB: `LobbyConfig::_shortTermWaitCharacterDeletionTime` (`short-term-character-deletion-time`). Seconds.
    pub short_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionTime` (`long-term-character-deletion-time`). Seconds.
    pub long_term_wait_character_deletion_time: i32,
    /// PDB: `LobbyConfig::_longTermWaitCharacterDeletionCriteriaLevel`
    /// (`long-term-character-deletion-criteria-level`).
    pub long_term_wait_character_deletion_criteria_level: i32,
    /// PDB: `LobbyConfig::_itemDataIdsForExtendJumpingCharacterCreationQuota`
    /// (`extend-jumping-character-creation-quota-item-data-ids`).
    ///
    /// LIFT: the C++ key is a string with ids and `;`. `ServiceItems::Add` (LobbyDaemon) parses it into
    /// `LobbyDaemon::_serviceItems`. This field holds the parsed ids.
    pub item_data_ids_for_extend_jumping_character_creation_quota: Cow<'static, [u32]>,
}

impl CharacterConfig {
    /// The C++ defaults (`LobbyConfigDef.cpp`).
    pub const DEFAULT: Self = Self {
        enable_content_ban: false,
        content_ban_id_for_jumping_character: 5,
        allowed_character_name_len_min: 1,
        allowed_character_name_len_max: 12,
        allowed_character_name_space_amount: 2,
        // ❓ A required key with no default in `LobbyConfigDef.cpp`. The value is a guess.
        enable_numeric_for_character_name: false,
        // ❓ A required key with no default in `LobbyConfigDef.cpp`. The value is a guess.
        force_sentence_case_for_character_name: false,
        enable_multilingual_character_name: true,
        forbidden_characters_for_character_name: Vec::new(),
        enable_jumping_character_creation: true,
        use_jumping_character_creation_quota: false,
        use_jumping_character_creation_quota_in_world: false,
        tencent_uic_enable: false,
        // ❓ A required key with no default in `LobbyConfigDef.cpp`. The value is a guess.
        enable_second_password: false,
        second_password_type: 3,
        // ❓ A required key with no default in `LobbyConfigDef.cpp`. The value is a guess.
        use_account_inventory: false,
        check_character_goods_for_character_deletion: false,
        // ❓ A required key with no default in `LobbyConfigDef.cpp`. The value is a guess.
        wait_character_deletion: true,
        short_term_wait_character_deletion_time: 600,
        long_term_wait_character_deletion_time: 86400,
        long_term_wait_character_deletion_criteria_level: 10,
        item_data_ids_for_extend_jumping_character_creation_quota: Cow::Borrowed(&[111]),
    };

    /// LIFT: the test `_useJumpingCharacterCreationQuota && !_useJumpingCharacterCreationQuotaInWorld`. The C++
    /// repeats it inline in `CreateCharacterJob`.
    #[must_use]
    pub const fn uses_lobby_quota(&self) -> bool {
        self.use_jumping_character_creation_quota && !self.use_jumping_character_creation_quota_in_world
    }

    /// LIFT: the test `_useAccountInventory && _checkCharacterGoodsForCharacterDeletion`. The C++ repeats it
    /// inline in `DeleteCharacterJob`.
    #[must_use]
    pub const fn checks_character_goods(&self) -> bool {
        self.use_account_inventory && self.check_character_goods_for_character_deletion
    }
}

/// LIFT: stand-in for `GameWorld`. The card ld-world ports the class. Only the result of
/// `GameWorld::PermitCharacterManagement` is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameWorld {
    /// PDB: `GameWorld::_db.wid`.
    pub wid: i16,
    /// The result of `GameWorld::PermitCharacterManagement`. `Some` = the world denies, with `TLobbyError`.
    pub deny: Option<LobbyError>,
}

impl GameWorld {
    /// LIFT: stand-in for `GameWorld::PermitCharacterManagement` (LobbyDaemon 0x4d120). The card ld-world ports
    /// it. The stand-in does not read the session or the creation flag.
    ///
    /// # Errors
    ///
    /// The `TLobbyError` value of the C++.
    pub const fn permit_character_management(
        &self,
        _cs: &CliSession,
        _creation: bool,
    ) -> Result<(), LobbyError> {
        match self.deny {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// LIFT: stand-in for `GameWorldRegistry` (`LobbyDaemon::_gameWorldRegistry`). The card ld-world ports it. The
/// production value is empty, so `get` finds no world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameWorldRegistry {
    /// The worlds.
    pub worlds: Vec<GameWorld>,
}

impl GameWorldRegistry {
    /// LIFT: stand-in for `GameWorldRegistry::Get`.
    #[must_use]
    pub fn get(&self, wid: i16) -> Option<&GameWorld> {
        self.worlds.iter().find(|w| w.wid == wid)
    }
}

/// LIFT: stand-in for `GamedChannel`. The card ld-world ports the gamed link. A send writes a debug log and
/// gives `send_ok`. No transaction timer runs, so no expire task comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamedChannel {
    /// PDB: `GamedChannel::_rawChannel->GetId()`. The wid of the world.
    pub wid: i16,
    /// The result of each send (the C++ `TSend`).
    pub send_ok: bool,
}

impl GamedChannel {
    /// LIFT: stand-in for `GamedChannel::SendCreateCharacterReq` (LobbyDaemon 0x80e20).
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn send_create_character_req(
        &self,
        jobid: u64,
        pcid: u64,
        game_account_id: &Id128,
        external_info_data: &[u8],
        ipaddress: u32,
        character_name: &[u16],
        character_creation_data: &[u8],
        jumping_character: bool,
        top_character_level: i16,
    ) -> bool {
        tracing::debug!(
            wid = self.wid,
            tid = jobid,
            pcid,
            game_account_id = %game_account_id,
            external_info_size = external_info_data.len(),
            ipaddress,
            character_name = %String::from_utf16_lossy(character_name),
            creation_data_size = character_creation_data.len(),
            jumping_character,
            top_character_level,
            "[gamed], send create character req; gamed link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `GamedChannel::SendDeleteCharacterReq` (LobbyDaemon 0x81040).
    pub fn send_delete_character_req(
        &self,
        jobid: u64,
        pcid: u64,
        external_info_data: &[u8],
        ipaddress: u32,
    ) -> bool {
        tracing::debug!(
            wid = self.wid,
            tid = jobid,
            pcid,
            external_info_size = external_info_data.len(),
            ipaddress,
            "[gamed], send delete character req; gamed link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `GamedChannel::SendRestoreCharacterReq` (LobbyDaemon 0x811c0).
    pub fn send_restore_character_req(&self, jobid: u64, pcid: u64) -> bool {
        tracing::debug!(
            wid = self.wid,
            tid = jobid,
            pcid,
            "[gamed], send restore character req; gamed link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk`
    /// (LobbyDaemon 0x82f70).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
        &self,
        game_tid: u64,
        remain_quota: i32,
    ) {
        tracing::debug!(
            wid = self.wid,
            game_tid,
            remain_quota,
            "[gamed], send extend jumping character creation quota ok; gamed link not ported"
        );
    }

    /// LIFT: stand-in for `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail`
    /// (LobbyDaemon 0x83060).
    pub fn send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
        &self,
        game_tid: u64,
        reason: i16,
    ) {
        tracing::debug!(
            wid = self.wid,
            game_tid,
            reason,
            "[gamed], send extend jumping character creation quota fail; gamed link not ported"
        );
    }
}

/// LIFT: stand-in for `GamedChannelManager` (`LobbyDaemon::_gamedchmgr`). The card ld-world ports it. The
/// production value is empty, so `acquire` finds no channel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GamedChannelManager {
    /// The channels.
    pub channels: Vec<GamedChannel>,
}

impl GamedChannelManager {
    /// LIFT: stand-in for `GamedChannelManager::Acquire`.
    #[must_use]
    pub fn acquire(&self, wid: i16) -> Option<GamedChannel> {
        self.channels.iter().find(|c| c.wid == wid).copied()
    }
}

/// LIFT: stand-in for `NPGameServiceChannel` (`LobbyDaemon::_npServchmgr->_gameServChannel`). The card
/// ld-session ports the NP link. The production value has no link, so each send fails.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpGameServiceChannel {
    /// True if the NP link is up.
    pub connected: bool,
}

impl NpGameServiceChannel {
    /// LIFT: stand-in for `NPGameServiceChannel::SendRequestSlotGetSlot`. The answer comes as
    /// [`StsMsgResponseSlotGetSlot`] in task 37.
    pub fn send_request_slot_get_slot(&self, jobid: u64, game_account_id: &Id128, slotid: &Id128) -> bool {
        tracing::debug!(
            tid = jobid,
            game_account_id = %game_account_id,
            slot_id = %slotid,
            connected = self.connected,
            "[np], send request slot get slot; np link not ported"
        );
        self.connected
    }

    /// LIFT: stand-in for `NPGameServiceChannel::SendMsg` with a `StsMsgLib::_StsMsgRequestSecondPasswordGetStatus`.
    /// The answer comes as [`StsMsgResponseSecondPasswordGetStatus`].
    pub fn send_second_password_get_status(&self, jobid: u64, userid: &Id128, r#type: i32) -> bool {
        tracing::debug!(
            tid = jobid,
            user_id = %userid,
            r#type,
            connected = self.connected,
            "[np], send second password get status; np link not ported"
        );
        self.connected
    }

    /// LIFT: stand-in for `NPGameServiceChannel::SendMsg` with a
    /// `StsMsgLib::_StsMsgRequestSecondPasswordIsVerified`. The answer comes as
    /// [`StsMsgResponseSecondPasswordIsVerified`].
    pub fn send_second_password_is_verified(
        &self,
        jobid: u64,
        userid: &Id128,
        r#type: i32,
        action_index: u32,
    ) -> bool {
        tracing::debug!(
            tid = jobid,
            user_id = %userid,
            r#type,
            action_index,
            connected = self.connected,
            "[np], send second password is verified; np link not ported"
        );
        self.connected
    }
}

/// PDB: `StsMsgLib::_StsMsgResponseSecondPasswordGetStatus`. The fields that
/// `DeleteCharacterJob::checkSecondPasswordStatusResponse` reads.
///
/// LIFT: the card ld-session ports the NP message. This is the task parameter until then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StsMsgResponseSecondPasswordGetStatus {
    /// PDB: `msgInfo.errInfo.nStatusCode`.
    pub status_code: u32,
    /// PDB: `msgInfo.errInfo.pwszReason`. `None` = null.
    pub reason: Option<String>,
    /// PDB: `msgInfo.errInfo.nErrorCode`.
    pub error_code: i32,
    /// PDB: `eBlockStatus`. 1 = `EBLOCKSTATUS_BLOCKED`.
    pub block_status: i32,
    /// PDB: `tBlockedUntil`.
    pub blocked_until: i64,
    /// PDB: `nActionMask`.
    pub action_mask: u64,
}

/// PDB: `StsMsgLib::_StsMsgResponseSecondPasswordIsVerified`. It has no own members.
///
/// LIFT: the card ld-session ports the NP message. This is the task parameter until then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StsMsgResponseSecondPasswordIsVerified {
    /// PDB: `msgInfo.errInfo.nStatusCode`.
    pub status_code: u32,
    /// PDB: `msgInfo.errInfo.pwszReason`. `None` = null.
    pub reason: Option<String>,
    /// PDB: `msgInfo.errInfo.nErrorCode`.
    pub error_code: i32,
}

/// LIFT: stand-in for `AccountInventoryChannel` (`LobbyDaemon::_accountInventoryChannel`). The card ld-session
/// ports the account inventory link. A send writes a debug log and gives `send_ok`. No transaction timer runs, so
/// no expire task comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountInventoryChannel {
    /// The result of `AccountInventoryChannel::IsConnected`.
    pub connected: bool,
    /// The result of each send (the C++ `TSend`).
    pub send_ok: bool,
}

impl AccountInventoryChannel {
    /// LIFT: stand-in for `AccountInventoryChannel::IsConnected`.
    #[must_use]
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// LIFT: stand-in for `AccountInventoryChannel::SendRetrieveCharacterGoodsCountReq` (LobbyDaemon 0x7d30).
    pub fn send_retrieve_character_goods_count_req(
        &self,
        jobid: u64,
        account: &Id128,
        character_id: u64,
    ) -> bool {
        tracing::debug!(
            tid = jobid,
            account = %account,
            character_id,
            "[acciv], send retrieve character goods count req; account inventory link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `AccountInventoryChannel::SendRetrieveSingleWarehouseItemReq` (LobbyDaemon 0x72f0).
    pub fn send_retrieve_single_warehouse_item_req(
        &self,
        jobid: u64,
        item_instance_id: u64,
        account: &Id128,
        owner_pc_id: u64,
    ) -> bool {
        tracing::debug!(
            tid = jobid,
            item_instance_id,
            account = %account,
            owner_pc_id,
            "[acciv], send retrieve single warehouse item req; account inventory link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `AccountInventoryChannel::SendTryWarehouseItemConsumptionReq` (LobbyDaemon 0x7590).
    pub fn send_try_warehouse_item_consumption_req(
        &self,
        jobid: u64,
        label_id: u64,
        item_instance_id: u64,
        account: &Id128,
    ) -> bool {
        tracing::debug!(
            tid = jobid,
            label_id,
            item_instance_id,
            account = %account,
            "[acciv], send try warehouse item consumption req; account inventory link not ported"
        );
        self.send_ok
    }

    /// LIFT: stand-in for `AccountInventoryChannel::SendFinishWarehouseItemConsumptionReq` (LobbyDaemon 0x7810).
    pub fn send_finish_warehouse_item_consumption_req(
        &self,
        jobid: u64,
        label_id: u64,
        item_instance_id: u64,
        account: &Id128,
        result: i16,
    ) -> bool {
        tracing::debug!(
            tid = jobid,
            label_id,
            item_instance_id,
            account = %account,
            result,
            "[acciv], send finish warehouse item consumption req; account inventory link not ported"
        );
        self.send_ok
    }
}

/// PDB: `LobbyServiceItem` (`LobbyGoodsTypes.h`).
///
/// LIFT: the card ld-session ports the account inventory messages. This is part of a task parameter until then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LobbyServiceItem {
    /// PDB: `ownerPcId`.
    pub owner_pc_id: u64,
    /// PDB: `instanceId`.
    pub instance_id: u64,
    /// PDB: `labelId`.
    pub label_id: u64,
    /// PDB: `dataId`.
    pub data_id: u32,
    /// PDB: `state`. 1 = usable.
    pub state: i8,
}

/// PDB: `RetrieveSingleWarehouseItemOkParam`. The parameter of the account inventory "retrieve single warehouse
/// item" ok task.
///
/// LIFT: the card ld-session ports the account inventory messages. This is the task parameter until then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetrieveSingleWarehouseItemOkParam {
    /// PDB: `item`. `None` = null.
    pub item: Option<LobbyServiceItem>,
}

/// LIFT: stand-in for `LobbyDaemon::CheckServiceItemDataId` (LobbyDaemon 0x9f340). The card ld-session ports it
/// with `ServiceItems`. `ids` is the id list of one `ServiceItemType`. The C++ sorts the list and does a binary
/// search. The result is the same as `contains`.
#[must_use]
pub fn check_service_item_data_id(ids: &[u32], item_data_id: u32) -> bool {
    ids.contains(&item_data_id)
}

/// PDB: `StsMsgLib::_StsMsgResponseSlotGetSlot`. The fields that `CreateCharacterJob::responseGetSlot` reads.
///
/// LIFT: the card ld-session ports the NP message. This is the task parameter until then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StsMsgResponseSlotGetSlot {
    /// PDB: `msgInfo.errInfo.nStatusCode`.
    pub status_code: u32,
    /// PDB: `msgInfo.errInfo.pwszReason`. `None` = null.
    pub reason: Option<String>,
    /// PDB: `msgInfo.errInfo.nErrorCode`.
    pub error_code: i32,
    /// PDB: `guidSlotId`.
    pub guid_slot_id: Id128,
    /// PDB: `pwszSlotType`. `None` = null.
    pub slot_type: Option<String>,
    /// PDB: `bSystemSlot`.
    pub system_slot: bool,
    /// PDB: `slotData.serviceId`.
    pub service_id: i64,
}

/// PDB: `LobbyService`, the type of the entries in `CliSession::_serviceEntries`. The port is in
/// [`crate::lobby_service`].
pub use crate::lobby_service::LobbyServiceEntry;

/// LIFT: stand-in for `TencentUIC` (`LobbyDaemon::_tencentUIC`). The card ld-session ports it. The production
/// value denies each name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TencentUic {
    /// The result of `TencentUIC::CheckNameFilter`.
    pub name_ok: bool,
}

impl TencentUic {
    /// LIFT: stand-in for `TencentUIC::CheckNameFilter`.
    #[must_use]
    pub const fn check_name_filter(&self, _qqid: u32, _name: &[u16]) -> bool {
        self.name_ok
    }
}

/// LIFT: stand-in for the `BannedWordFilter` of `LobbyDaemon::_bannedWordFilter`. The card ld-session ports it.
/// `None` = not ready (the production value).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BannedWordFilter {
    /// The words that the filter finds.
    pub words: Vec<Vec<u16>>,
}

/// LIFT: stand-in for `LobbyDaemon::FilterBannedWord` (LobbyDaemon 0x9f240). The card ld-session ports it. It
/// keeps the C++ branches.
#[must_use]
pub fn filter_banned_word(filter: Option<&BannedWordFilter>, word: &[u16]) -> i32 {
    if word.is_empty() {
        return SWF_INVALID_PARAMETER;
    }
    let Some(filter) = filter else {
        tracing::error!(
            word = %String::from_utf16_lossy(word),
            "[lobby], filter word fail;not ready"
        );
        return SWF_ERROR;
    };
    if filter.words.iter().any(|w| w == word) {
        tracing::debug!(name = %String::from_utf16_lossy(word), "[lobby], forbidden word");
        return SWF_FORBIDDEN;
    }
    SWF_OK
}

/// LIFT: the parts of the daemon that the character jobs read and that are not ported. A job holds a copy.
///
/// PARITY: the C++ reads the live config and the live registries at each step. The job reads the copy that it
/// got at its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterSeam {
    /// The config keys.
    pub config: CharacterConfig,
    /// PDB: `LobbyDaemon::_localeset`.
    pub localeset: LobbyLocaleSet,
    /// PDB: `LobbyDaemon::_bannedWordFilter`.
    pub banned_word_filter: Option<BannedWordFilter>,
    /// PDB: `LobbyDaemon::_tencentUIC`.
    pub tencent_uic: TencentUic,
    /// PDB: `LobbyDaemon::_gameWorldRegistry`.
    pub game_world_registry: GameWorldRegistry,
    /// PDB: `LobbyDaemon::_gamedchmgr`.
    pub gamedchmgr: GamedChannelManager,
    /// PDB: `LobbyDaemon::_npServchmgr->_gameServChannel`.
    pub np_game_serv_channel: NpGameServiceChannel,
    /// LIFT: true if `LobbyDaemon::_npServchmgr->_gameServChannel` is not null. The C++ makes the channel when
    /// the NP manager starts. Some jobs check the pointer before they send.
    pub np_game_serv_channel_exists: bool,
    /// PDB: `LobbyDaemon::_accountInventoryChannel`. `None` = null.
    pub account_inventory_channel: Option<AccountInventoryChannel>,
}

impl CharacterSeam {
    /// The production value: C++ config defaults, no locale, no filter, no world, no gamed and no NP link.
    pub const DEFAULT: Self = Self {
        config: CharacterConfig::DEFAULT,
        localeset: LobbyLocaleSet {
            locales: Vec::new(),
            languages: [false; crate::lobby_locale::LanguageType::LANGUAGE_MAX],
        },
        banned_word_filter: None,
        tencent_uic: TencentUic { name_ok: false },
        game_world_registry: GameWorldRegistry { worlds: Vec::new() },
        gamedchmgr: GamedChannelManager { channels: Vec::new() },
        np_game_serv_channel: NpGameServiceChannel { connected: false },
        np_game_serv_channel_exists: true,
        account_inventory_channel: None,
    };
}

/// LIFT: `CliSession::getCharacterInSlot` is inline in the PDB (no body). The C++ finds the first character with
/// the slot id. A zero slot id finds nothing.
#[must_use]
pub fn get_character_in_slot<'a>(owner: &'a CliSession, slotid: &Id128) -> Option<&'a Character> {
    if slotid.is_zero() {
        return None;
    }
    owner.characters.iter().find(|c| c.db.slotid == *slotid)
}

/// LIFT: the search of `CliSession::getCharacter` (LobbyDaemon 0x35cf0), which the jobs inline. A pcid of 0 finds
/// nothing.
pub fn find_character(owner: &mut CliSession, pcid: u64) -> Option<&mut Character> {
    if pcid == 0 {
        return None;
    }
    owner.characters.iter_mut().find(|c| c.db.pcid == pcid)
}

/// LIFT: the body of `CliSession::removeCharacter` (LobbyDaemon 0x35d30). The card ld-session ports the function
/// with its address. It removes the first character with the pcid.
pub fn remove_character(owner: &mut CliSession, pcid: u64) {
    if pcid == 0 {
        return;
    }
    if let Some(i) = owner.characters.iter().position(|c| c.db.pcid == pcid) {
        owner.characters.remove(i);
    }
}

/// LIFT: the body of `CliSession::getLobbyServiceByType` (LobbyDaemon 0x37670). The card ld-session ports the
/// function with its address. The first entry with the service id decides.
#[must_use]
pub fn get_lobby_service_by_type(
    owner: &CliSession,
    service_id: u64,
    r#type: i32,
) -> Option<&LobbyServiceEntry> {
    owner
        .service_entries
        .iter()
        .find(|e| e.get_db().service_id == service_id)
        .filter(|e| i32::from(e.get_db().service_type) == r#type)
}

/// LIFT: [`get_lobby_service_by_type`] for a change of the entry. The C++ gives a pointer that the caller can
/// change.
pub fn get_lobby_service_by_type_mut(
    owner: &mut CliSession,
    service_id: u64,
    r#type: i32,
) -> Option<&mut LobbyServiceEntry> {
    owner
        .service_entries
        .iter_mut()
        .find(|e| e.get_db().service_id == service_id)
        .filter(|e| i32::from(e.get_db().service_type) == r#type)
}

/// LIFT: the body of `CliSession::addLobbyService` (LobbyDaemon 0x373a0). The card ld-session ports the function
/// with its address.
///
/// LIFT: the C++ tests `serviceEntry == nullptr` and logs `[cs], add lobby-service fail; invalid param`. A Rust
/// value is never null, so the function always succeeds.
pub fn add_lobby_service(owner: &mut CliSession, service_entry: LobbyServiceEntry) {
    let db = *service_entry.get_db();
    owner.service_entries.push(service_entry);
    tracing::debug!(
        lobby_service_id = db.service_id,
        r#type = db.service_type,
        state = db.service_state,
        item_instance_id = db.item_instance_id,
        cli_key = owner.clikey,
        cli_state = %owner.state,
        "[cs], add lobby-service ok"
    );
}

/// LIFT: the body of `CliSession::removeLobbyService` (LobbyDaemon 0x37530). The card ld-session ports the
/// function with its address. It removes the first entry with the service id.
pub fn remove_lobby_service(owner: &mut CliSession, service_id: u64) {
    if service_id == 0 {
        tracing::error!(
            cli_key = owner.clikey,
            cli_state = %owner.state,
            "[cs], remove service entry fail; invalid parameter"
        );
        return;
    }
    if let Some(i) = owner
        .service_entries
        .iter()
        .position(|e| e.get_db().service_id == service_id)
    {
        owner.service_entries.remove(i);
        tracing::debug!(
            lobby_service_id = service_id,
            cli_key = owner.clikey,
            cli_state = %owner.state,
            "[cs], remove service entry ok"
        );
        return;
    }
    tracing::error!(
        lobby_service_id = service_id,
        cli_key = owner.clikey,
        cli_state = %owner.state,
        "[cs], remove service entry fail; no such entry exists"
    );
}

/// LIFT: the body of `CliSession::queryLobbyService` (LobbyDaemon 0x376b0). The card ld-session ports the
/// function with its address. It gives the first service entry for which `LobbyService::IsServiceTarget(pc)` is
/// true.
///
/// LIFT: [`LobbyServiceEntry`] has no `IsServiceTarget(Character*)`. The base `LobbyService::IsServiceTarget`
/// (0xefb20) gives false, so the function gives `None`.
/// ❓ The C++ lift has only stubs for the overrides (`RenameCharacterService` 0x6e170, `ChangeCharacterRaceService`
/// 0x6c760). Only IDA can give their bodies.
#[must_use]
pub fn query_lobby_service<'a>(owner: &'a CliSession, pc: &Character) -> Option<&'a LobbyServiceEntry> {
    owner.service_entries.iter().find(|e| is_service_target(e, pc))
}

/// LIFT: stand-in for `LobbyService::IsServiceTarget(Character*)` (LobbyDaemon 0xefb20, folded). See
/// [`query_lobby_service`].
const fn is_service_target(_entry: &LobbyServiceEntry, _pc: &Character) -> bool {
    false
}

/// LIFT: the `stateCode` of `LobbyGateChannel::SendCancelWaitCharacterDeletionFail` (LobbyDaemon 0xbd330) and
/// `LobbyGateChannel::SendRecoverCharacterFail` (LobbyDaemon 0xbe2d0). The card ld-session ports the two send
/// functions.
#[must_use]
pub const fn client_state_code(state: ClientState) -> u8 {
    match state {
        ClientState::CLIENTSTATE_IN_USUAL => 1,
        ClientState::CLIENTSTATE_IN_WAIT_DELETION => 2,
        ClientState::CLIENTSTATE_IN_STUCK => 3,
        _ => 0,
    }
}

/// LIFT: sends a `LobbyDB` call of a job to the job pool. The result comes back to the job as task `task` with
/// `TaskParam::Db`. The C++ calls the database in the step and waits.
pub fn call_lobby_db(
    job: &LobbyJob,
    owner: &CliSession,
    env: &mut Env<'_, '_>,
    task: i32,
    call: LobbyDbCall,
) {
    env.cx.job(crate::Job::LobbyDb {
        reply: Some(DbReply {
            clikey: owner.clikey,
            jobid: job.id,
            task,
        }),
        call,
    });
}

/// Test helpers for the character jobs.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::lobby_job::{CliSessionJob, CliSessionJobKind, JobCx, TaskParam};
    use crate::lobby_locale::{LanguageType, LobbyLocale};
    use crate::tests::{H, Rec, drive};

    /// A seam that reaches each later branch: Korean names, an empty word filter, world 1101 that permits, a
    /// gamed channel that sends, and an NP link.
    pub(crate) fn seam() -> CharacterSeam {
        let mut seam = CharacterSeam::DEFAULT;
        seam.localeset
            .locales
            .push(LobbyLocale::create_locale(LanguageType::LANGUAGE_KOREAN));
        seam.localeset.languages[usize::try_from(LanguageType::LANGUAGE_KOREAN.0).unwrap_or(0)] = true;
        seam.banned_word_filter = Some(BannedWordFilter::default());
        seam.game_world_registry.worlds.push(GameWorld {
            wid: 1101,
            deny: None,
        });
        seam.gamedchmgr.channels.push(GamedChannel {
            wid: 1101,
            send_ok: true,
        });
        seam.np_game_serv_channel.connected = true;
        seam.account_inventory_channel = Some(AccountInventoryChannel {
            connected: true,
            send_ok: true,
        });
        seam
    }

    /// Starts a job with a task parameter. Returns the job id and the actions.
    pub(crate) fn start(
        h: &mut H,
        clikey: u64,
        kind: CliSessionJobKind,
        task: i32,
        param: TaskParam,
    ) -> (u64, Vec<Rec>) {
        drive(h, |d, cx| {
            let mut jc = JobCx {
                cx,
                config: &d.config,
                table: &mut d.clisessions,
                gates: &d.lgatechmgr,
            };
            d.job_mgr
                .start(CliSessionJob::new(clikey, kind), &mut jc, task, param)
        })
    }

    /// Runs a task of a job that waits. Returns the actions.
    pub(crate) fn exec(h: &mut H, jobid: u64, task: i32, param: TaskParam) -> Vec<Rec> {
        let (found, rec) = drive(h, |d, cx| d.execute_job(cx, jobid, task, param));
        assert!(found, "the job waits");
        rec
    }

    /// The session of the test.
    pub(crate) fn owner(h: &mut H, clikey: u64) -> &mut CliSession {
        h.service
            .clisessions
            .sessions
            .get_mut(&clikey)
            .unwrap_or_else(|| unreachable!("the session exists"))
    }

    /// The `LobbyDB` call that a job sent, with its reply.
    pub(crate) fn db(clikey: u64, jobid: u64, task: i32, call: LobbyDbCall) -> Rec {
        Rec::Job {
            job: crate::Job::LobbyDb {
                reply: Some(DbReply { clikey, jobid, task }),
                call,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::CharacterState;
    use crate::character::tests::character;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn filter_banned_word_keeps_each_branch() {
        let filter = BannedWordFilter {
            words: vec![w("bad")],
        };
        assert_eq!(filter_banned_word(Some(&filter), &[]), SWF_INVALID_PARAMETER);
        assert_eq!(filter_banned_word(None, &w("ok")), SWF_ERROR);
        assert_eq!(filter_banned_word(Some(&filter), &w("bad")), SWF_FORBIDDEN);
        assert_eq!(filter_banned_word(Some(&filter), &w("ok")), SWF_OK);
    }

    #[test]
    fn get_character_in_slot_ignores_zero_slot() {
        let mut s = CliSession::new(1);
        s.characters = vec![character(0x100, CharacterState::IN_NORMAL)];
        let slot = s.characters[0].db.slotid;
        assert_eq!(get_character_in_slot(&s, &slot).map(|c| c.db.pcid), Some(0x100));
        assert!(get_character_in_slot(&s, &Id128::ZERO).is_none());
    }

    #[test]
    fn remove_character_removes_first_match_only() {
        let mut s = CliSession::new(1);
        s.characters = vec![
            character(0x100, CharacterState::IN_NORMAL),
            character(0x100, CharacterState::IN_DELETED),
        ];
        remove_character(&mut s, 0);
        assert_eq!(s.characters.len(), 2);
        remove_character(&mut s, 0x100);
        assert_eq!(s.characters.len(), 1);
        assert_eq!(s.characters[0].db.state, CharacterState::IN_DELETED);
        assert!(find_character(&mut s, 0).is_none());
    }

    #[test]
    fn get_lobby_service_by_type_first_id_match_decides() {
        let mut s = CliSession::new(1);
        s.service_entries = vec![
            crate::lobby_service::tests::entry(7, 2),
            crate::lobby_service::tests::entry(7, 1),
        ];
        assert!(get_lobby_service_by_type(&s, 7, 1).is_none());
        assert!(get_lobby_service_by_type(&s, 7, 2).is_some());
        assert!(get_lobby_service_by_type(&s, 8, 2).is_none());
    }

    #[test]
    fn get_lobby_service_by_type_mut_first_id_match_decides() {
        let mut s = CliSession::new(1);
        s.service_entries = vec![
            crate::lobby_service::tests::entry(7, 2),
            crate::lobby_service::tests::entry(7, 1),
        ];
        assert!(get_lobby_service_by_type_mut(&mut s, 7, 1).is_none());
        assert!(get_lobby_service_by_type_mut(&mut s, 7, 2).is_some());
        assert!(get_lobby_service_by_type_mut(&mut s, 8, 2).is_none());
    }

    #[test]
    fn add_and_remove_lobby_service_keep_each_branch() {
        let mut s = CliSession::new(1);
        add_lobby_service(&mut s, crate::lobby_service::tests::entry(7, 6));
        add_lobby_service(&mut s, crate::lobby_service::tests::entry(7, 2));
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 0);
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 8);
        assert_eq!(s.service_entries.len(), 2);
        remove_lobby_service(&mut s, 7);
        assert_eq!(s.service_entries.len(), 1);
        assert_eq!(s.service_entries[0].get_db().service_type, 2);
    }

    #[test]
    fn check_service_item_data_id_finds_listed_ids() {
        let ids = CharacterConfig::DEFAULT.item_data_ids_for_extend_jumping_character_creation_quota;
        assert!(check_service_item_data_id(&ids, 111));
        assert!(!check_service_item_data_id(&ids, 112));
        assert!(!check_service_item_data_id(&[], 111));
    }

    #[test]
    fn client_state_code_maps_each_state() {
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_UNKNOWN), 0);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_USUAL), 1);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_WAIT_DELETION), 2);
        assert_eq!(client_state_code(ClientState::CLIENTSTATE_IN_STUCK), 3);
        assert_eq!(client_state_code(ClientState(7)), 0);
    }

    #[test]
    fn registries_find_by_wid() {
        let mut seam = CharacterSeam::DEFAULT;
        assert!(seam.game_world_registry.get(1101).is_none());
        assert!(seam.gamedchmgr.acquire(1101).is_none());
        seam.game_world_registry.worlds.push(GameWorld {
            wid: 1101,
            deny: None,
        });
        seam.gamedchmgr.channels.push(GamedChannel {
            wid: 1101,
            send_ok: true,
        });
        assert!(seam.game_world_registry.get(1101).is_some());
        assert_eq!(seam.gamedchmgr.acquire(1101).map(|c| c.wid), Some(1101));
        assert!(!NpGameServiceChannel::default().send_request_slot_get_slot(1, &Id128::ZERO, &Id128::ZERO));
    }
}
