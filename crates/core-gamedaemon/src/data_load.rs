//! `DataManager.cpp` of card gd-6 (lift files `datamanager_cpp_1.cpp` to `datamanager_cpp_3.cpp`,
//! `datamanager_h.cpp`): the exp getters, the hidden field loaders, the record post processors, the script id
//! getters, the slate cache and the boast event check.
//!
//! LIFT: the C++ walks a data table with `DrElIter` and finds a record with `DrDataTable::Find`. The port
//! takes the records of a table as a slice and finds a record through [`RecordTable`]. The record structs
//! here have only the fields that the ported functions use.

use core::fmt;
use std::collections::BTreeMap;

use crate::data_manager::{DataManager, DebugChecker, write_data_validation_failure_log};
use crate::npc::NpcRecord;

/// LIFT: the `Data::DataManager::_loaderDefs` indexes that the ported functions use. The PDB has no names for
/// them. The names come from the record type that the C++ reads from the table.
pub mod loader_def {
    /// Table 2: `Data::AccountPostChargeRecord`.
    pub const ACCOUNT_POST_CHARGE: usize = 2;
    /// Table 3: the achievement table (`setBoastEventSubTypeRecord`, subtype 4).
    pub const ACHIEVEMENT: usize = 3;
    /// Table 18: `Data::BattleRoyalFieldScoreConversionRecord`.
    pub const BATTLE_ROYAL_FIELD_SCORE_CONVERSION: usize = 18;
    /// Table 22: `Data::BoastEventRecord`.
    pub const BOAST_EVENT: usize = 22;
    /// Table 33: `Data::ChallengeListRecord`.
    pub const CHALLENGE_LIST: usize = 33;
    /// Table 66: `Data::DuelBotGroupRecord`.
    pub const DUEL_BOT_GROUP: usize = 66;
    /// Table 70: `Data::DuelBotTrainingRoomVersionRecord`.
    pub const DUEL_BOT_TRAINING_ROOM_VERSION: usize = 70;
    /// Table 71: `Data::DuelRecord`.
    pub const DUEL: usize = 71;
    /// Table 85: `Data::FielditemRecord`.
    pub const FIELDITEM: usize = 85;
    /// Table 114: the item table (`setBoastEventSubTypeRecord`, boast item).
    pub const ITEM: usize = 114;
    /// Table 126: `Data::ItemTransformRecipeRecord`.
    pub const ITEM_TRANSFORM_RECIPE: usize = 126;
    /// Table 146: `Data::MentoringRecord`.
    pub const MENTORING: usize = 146;
    /// Table 152: `Data::NpcBrainParametersRecord`.
    pub const NPC_BRAIN_PARAMETERS: usize = 152;
    /// Table 154: `Data::NpcRecord`.
    pub const NPC: usize = 154;
    /// Table 172: the random store table (`setBoastEventSubTypeRecord`, subtype 1).
    pub const RANDOM_STORE: usize = 172;
    /// Table 236: `Data::WarFieldRecord`.
    pub const WAR_FIELD: usize = 236;
    /// Table 247: the zone table (`getZoneScriptId`).
    pub const ZONE: usize = 247;
    /// Table 248: the env table (`getEnvScriptId`).
    pub const ENV: usize = 248;
}

/// LIFT: the load error bits that the ported loaders give. The PDB enum is not lifted.
pub mod load_error {
    /// `loadArenaDuelZoneFromDuel` failed.
    pub const ARENA_DUEL_ZONE: u64 = 0x2_0000_0000;
    /// `loadItemTransformRecipe` failed.
    pub const ITEM_TRANSFORM_RECIPE: u64 = 0x10_0000_0000;
    /// `loadHiddenFieldFromBoastEvent` failed.
    pub const BOAST_EVENT: u64 = 0x400_0000_0000_0000;
}

/// LIFT: `CONTENTQUOTA_RECORD_SUB_WEEKLY_CONTENTS_RESET`, the last `Data::ContentQuotaRecordSubType` value.
pub const CONTENT_QUOTA_RECORD_SUB_TYPE_MAX: i32 = 131;

/// LIFT: the `DrDataTable::Find` seam. A data table finds a record by its key.
pub trait RecordTable<R> {
    /// Finds the record of `key`. PDB: `DrDataTable::Find`.
    fn find(&self, key: u64) -> Option<&R>;
    /// Finds the record of `key` to change it (the hidden field loaders write into records).
    fn find_mut(&mut self, key: u64) -> Option<&mut R>;
}

impl<R> RecordTable<R> for BTreeMap<u64, R> {
    fn find(&self, key: u64) -> Option<&R> {
        self.get(&key)
    }

    fn find_mut(&mut self, key: u64) -> Option<&mut R> {
        self.get_mut(&key)
    }
}

/// PDB: `Data::AcquireSkillByQuestMission`.
// ❓ The PDB layout of `Data::AcquireSkillByQuestMission` is not in the lift. The port keeps no field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcquireSkillByQuestMission;

/// PDB: `Data::AdditionalServiceItems`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdditionalServiceItems {
    /// PDB: `Data::AdditionalServiceItems::_idList`. One sorted id list for each service item type.
    // ❓ The lift reads only `_idList[0]` (the jumping character ticket list). The list count is not known.
    pub id_list: Vec<Vec<u32>>,
}

/// PDB: `Data::ContentQuotaRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentQuotaRecord {
    /// PDB: `DrEl::subtype`. The `Data::ContentQuotaRecordSubType` of the record.
    pub subtype: i16,
    /// PDB: `Data::ContentQuotaRecord::key` (+0x8).
    pub key: u64,
}

/// PDB: `Data::BattleRoyalFieldScoreConversionRecord` (size 0x1F0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleRoyalFieldScoreConversionRecord {
    /// PDB: `Data::BattleRoyalFieldScoreConversionRecord::range_top` (+0x10).
    pub range_top: [i32; 60],
    /// PDB: `Data::BattleRoyalFieldScoreConversionRecord::conversion_value` (+0x100).
    pub conversion_value: [i32; 60],
}

impl Default for BattleRoyalFieldScoreConversionRecord {
    fn default() -> Self {
        Self {
            range_top: [0; 60],
            conversion_value: [0; 60],
        }
    }
}

/// PDB: `Data::BattleRoyalFieldScoreConversionRecord::Key`. The key of a table find.
pub fn battle_royal_field_score_conversion_key(game_mode: i8, score_type: i8) -> u64 {
    u64::from(game_mode.cast_unsigned()) | (u64::from(score_type.cast_unsigned()) << 8)
}

/// PDB: `Data::WarFieldRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarFieldRecord {
    /// PDB: `Data::WarFieldRecord::main_zone` (+0x18).
    pub main_zone: u64,
}

/// PDB: `Data::DuelBotTrainingRoomVersionRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotTrainingRoomVersionRecord {
    /// PDB: `Data::DuelBotTrainingRoomVersionRecord::version` (+0x18).
    pub version: i16,
}

/// PDB: `Data::DuelRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelRecord {
    /// PDB: `Data::DuelRecord::zone` (+0x40).
    pub zone: u64,
}

/// PDB: `Data::FielditemRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FielditemRecord {
    /// PDB: `Data::FielditemRecord::invoke_effect` (+0xC8).
    pub invoke_effect: [u64; 4],
    /// PDB: `Data::FielditemRecord::first_effect` (+0x130).
    pub first_effect: [u64; 4],
    /// PDB: `Data::FielditemRecord::second_effect` (+0x150).
    pub second_effect: [u64; 4],
    /// PDB: `Data::FielditemRecord::activated_effect` (+0x170).
    pub activated_effect: bool,
}

/// PDB: `Data::AccountPostChargeRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountPostChargeRecord {
    /// PDB: `Data::AccountPostChargeRecord::charge_item` (+0x20).
    pub charge_item: [u64; 2],
    /// PDB: `Data::AccountPostChargeRecord::charge_item_amount` (+0x30).
    pub charge_item_amount: [i32; 2],
    /// PDB: `Data::AccountPostChargeRecord::charge_item_total_count` (+0x38).
    pub charge_item_total_count: i8,
}

/// PDB: `Data::DuelBotGroupRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotGroupRecord {
    /// PDB: `Data::DuelBotGroupRecord::duel_bot` (+0x18).
    pub duel_bot: [u64; 10],
    /// PDB: `Data::DuelBotGroupRecord::duel_bot_total_count` (+0x68).
    pub duel_bot_total_count: i8,
}

/// PDB: `Data::MentoringRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MentoringRecord {
    /// PDB: `Data::MentoringRecord::Key::version` (+0x8).
    pub version: i16,
    /// PDB: `Data::MentoringRecord::enable` (+0x18).
    pub enable: bool,
}

/// PDB: `Data::ChallengeListRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeListRecord {
    /// PDB: `Data::ChallengeListRecord::Key::challenge_type` (+0x8).
    pub challenge_type: i8,
    /// PDB: `Data::ChallengeListRecord::challenge_quest_basic` (+0x18).
    pub challenge_quest_basic: [u64; 20],
    /// PDB: `Data::ChallengeListRecord::challenge_quest_total_count` (+0x159).
    pub challenge_quest_total_count: i8,
    /// PDB: `Data::ChallengeListRecord::challenge_npc_difficulty` (+0x15A).
    pub challenge_npc_difficulty: [i8; 20],
    /// PDB: `Data::ChallengeListRecord::challenge_npc_kill` (+0x170).
    pub challenge_npc_kill: [u64; 20],
    /// PDB: `Data::ChallengeListRecord::challenge_npc_kill_total_count` (+0x210).
    pub challenge_npc_kill_total_count: i8,
}

/// PDB: `Data::ItemTransformRecipeRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemTransformRecipeRecord {
    /// PDB: `Data::ItemTransformRecipeRecord::keep_main_ingredient_weapon_gem_slot` (+0x3C).
    pub keep_main_ingredient_weapon_gem_slot: bool,
}

/// PDB: `Data::BoastEventRecord` and its 6 subtype records.
// LIFT: the C++ has one class for each subtype. The port keeps one struct. `boast_from` is
// `boast_from_recipe` (subtype 0), `boast_from_random_store` (1), `boast_from_decomposed_item` (2) or
// `boast_from_env` (5); subtypes 3 and 4 have none. `boast_item` is `boast_item` or, for subtype 4,
// `boast_achievement`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoastEventRecord {
    /// PDB: `DrEl::subtype`.
    pub subtype: i16,
    /// PDB: `Data::BoastEventRecord::Key::id` (+0x8).
    pub id: i16,
    /// PDB: `Data::BoastEventRecord::broadcast` (+0x18).
    pub broadcast: i8,
    /// PDB: `Data::BoastEventRecordTransformItem::boast_from_recipe` (+0x20) and the other `boast_from_*` fields.
    pub boast_from: u64,
    /// PDB: `Data::BoastEventRecordTransformItem::boast_item` (+0x28) and the other `boast_item` fields.
    pub boast_item: u64,
}

/// PDB: `Data::NpcBrainParametersRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcBrainParametersRecord {
    /// PDB: `Data::NpcBrainParametersRecord::script` (+0x18).
    pub script: u64,
}

/// The env record of table 248.
// ❓ The lift gives no PDB name for the env record type and its field at +0x18 (`getEnvScriptId`, 0x621180).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnvRecord {
    /// LIFT: the script id at +0x18.
    pub script: u64,
}

/// PDB: `Data::ZoneRecord`. Only the script id.
// ❓ The lift has no `ZoneRecord` layout. The field at +0x60 is the script id (`getZoneScriptId`, 0x6211c0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneRecord {
    /// LIFT: the script id at +0x60.
    pub script: u64,
}

/// PDB: `Data::SummonedRecord`. Only the 4 bytes that `postprocSummoned` sorts.
// ❓ The lift gives no PDB name for the 4 bytes at +0x38 (`postprocSummoned`, 0x62f5d0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonedRecord {
    /// LIFT: the 4 signed bytes at +0x38.
    pub sorted_attribute: [i8; 4],
}

/// PDB: `Data::DuelBotEquippedItemRecord`. Only the fields that `postprocDuelBotEquippedItem` reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuelBotEquippedItemRecord {
    /// LIFT: the alias at +0x10.
    pub alias: Vec<u16>,
    /// LIFT: the hand record key at +0x18.
    // ❓ The PDB name of the field at +0x18 is not in the lift.
    pub hand: u64,
}

/// PDB: `Data::BoardGachaRewardRecord`. Only the fields that `postprocBoardGachaReward` uses.
// ❓ The lift gives no PDB names for these fields (`postprocBoardGachaReward`, 0x62fa90).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoardGachaRewardRecord {
    /// LIFT: the 5 weights at +0x22.
    pub weight: [i16; 5],
    /// LIFT: the 5 reward keys at +0x30.
    pub reward: [u64; 5],
    /// LIFT: the weight total at +0x64.
    pub total_weight: i32,
    /// LIFT: the reward count at +0x68.
    pub reward_count: i8,
}

/// PDB: `Data::SlateStoneCache`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlateStoneCache {
    /// PDB: `Data::SlateStoneCache::stone_id`.
    pub stone_id: i16,
    /// PDB: `Data::SlateStoneCache::group`.
    pub group: i8,
}

/// PDB: `Data::SlateScrollCache`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlateScrollCache {
    /// PDB: `Data::SlateScrollCache::stones`.
    pub stones: Vec<SlateStoneCache>,
}

/// PDB: `Data::SlateRelationCache`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlateRelationCache {
    /// PDB: `Data::SlateRelationCache::_scrolls`. `None` is the C++ null pointer.
    pub scrolls: Option<Vec<SlateScrollCache>>,
    /// PDB: `Data::SlateRelationCache::_scrollcnt`.
    pub scrollcnt: i64,
}

impl SlateRelationCache {
    /// PDB: `Data::SlateRelationCache::init` (GameDaemon 0x6182f0).
    // LIFT: the C++ sets `_scrollcnt` also when the allocation fails. A Rust allocation does not fail here.
    pub fn init(&mut self, rowcnt: i64) {
        if self.scrolls.is_none() {
            let count = usize::try_from(rowcnt).unwrap_or(0);
            self.scrolls = Some(vec![SlateScrollCache::default(); count]);
            self.scrollcnt = rowcnt;
        }
    }

    /// PDB: `Data::SlateRelationCache::addStoneCache` (GameDaemon 0x618390).
    pub fn add_stone_cache(&mut self, scroll_id: i64, stone_id: i16, group: i8) {
        if scroll_id > 0 && scroll_id <= self.scrollcnt {
            let index = usize::try_from(scroll_id - 1).unwrap_or(usize::MAX);
            if let Some(scroll) = self.scrolls.as_mut().and_then(|s| s.get_mut(index)) {
                scroll.stones.push(SlateStoneCache { stone_id, group });
            }
        }
    }
}

/// LIFT: the low 16 bits of a value, as a `short` store gives them.
// PARITY: the C++ cuts the value to 16 bits.
fn low_i16(v: i32) -> i16 {
    let b = v.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// The value of a `Log::Type` (`LT_ERROR` 0, `LT_DEBUG` 1, `LT_TRACE` 2, `LT_NOTICE` 3 and higher).
pub type LogType = i32;

/// PDB: `Data::WriteDataManagerLog` (GameDaemon 0x616fb0).
// ❓ The C++ formats into 0x401 wide chars with `vswprintf_s`. A longer text calls the CRT invalid parameter
// handler. The port writes the full text.
pub fn write_data_manager_log(log_type: LogType, args: fmt::Arguments<'_>) {
    match log_type {
        0 => tracing::error!("[datareader], {args}"),
        1 => tracing::debug!("[datareader], {args}"),
        2 => tracing::trace!("[datareader], {args}"),
        _ => tracing::info!("[datareader], {args}"),
    }
}

/// PDB: `Data::DataManager::IsValidCombatSeasonContentsType` (GameDaemon 0x632730).
pub fn is_valid_combat_season_contents_type(season_contents_type: i8) -> bool {
    matches!(season_contents_type, 1 | 3 | 4 | 7 | 10 | 11 | 12 | 14 | 15)
}

/// PDB: `Data::getNpcScriptId` (GameDaemon 0x621120).
pub fn get_npc_script_id(
    npcs: &impl RecordTable<NpcRecord>,
    brains: &impl RecordTable<NpcBrainParametersRecord>,
    npc_data_id: u64,
) -> u64 {
    npcs.find(npc_data_id)
        .and_then(|npc| brains.find(npc.brain_parameters))
        .map_or(0, |brain| brain.script)
}

/// PDB: `Data::getEnvScriptId` (GameDaemon 0x621180).
pub fn get_env_script_id(envs: &impl RecordTable<EnvRecord>, env_data_id: u64) -> u64 {
    envs.find(env_data_id).map_or(0, |rec| rec.script)
}

/// PDB: `Data::getZoneScriptId` (GameDaemon 0x6211c0).
pub fn get_zone_script_id(zones: &impl RecordTable<ZoneRecord>, zone_data_id: u64) -> u64 {
    zones.find(zone_data_id).map_or(0, |rec| rec.script)
}

/// PDB: `Data::postprocNpc` (GameDaemon 0x62c910).
pub fn postproc_npc(el: &mut NpcRecord) -> bool {
    let scale = i32::from(el.scale);
    el.radius = low_i16(scale * i32::from(el.radius) / 1000);
    el.formal_radius = low_i16(scale * i32::from(el.formal_radius) / 1000);
    el.immune_skill_attribute.sort_unstable_by(|a, b| b.cmp(a));
    true
}

/// PDB: `Data::postprocDuelBotEquippedItem` (GameDaemon 0x62dc10).
pub fn postproc_duel_bot_equipped_item(el: &DuelBotEquippedItemRecord) -> bool {
    if el.hand == 0 {
        tracing::error!(
            "[data], postprocDuelBotEquippedItem, must set hand. alias:{}",
            String::from_utf16_lossy(&el.alias)
        );
        return false;
    }
    true
}

/// PDB: `Data::postprocSummoned` (GameDaemon 0x62f5d0).
pub fn postproc_summoned(el: &mut SummonedRecord) -> bool {
    el.sorted_attribute.sort_unstable_by(|a, b| b.cmp(a));
    true
}

/// PDB: `Data::postprocBoardGachaReward` (GameDaemon 0x62fa90).
pub fn postproc_board_gacha_reward(el: &mut BoardGachaRewardRecord) -> bool {
    el.total_weight = 0;
    el.reward_count = 0;
    for (reward, weight) in el.reward.iter().zip(el.weight) {
        if *reward == 0 {
            break;
        }
        el.reward_count = el.reward_count.wrapping_add(1);
        el.total_weight = el.total_weight.wrapping_add(i32::from(weight));
    }
    true
}

/// PDB: `Data::DataManager::GetBattleRoyalFieldScoreConversion` (GameDaemon 0x6328e0).
pub fn get_battle_royal_field_score_conversion(
    table: &impl RecordTable<BattleRoyalFieldScoreConversionRecord>,
    game_mode: i8,
    score_type: i8,
    value: i32,
) -> i32 {
    let Some(record) = table.find(battle_royal_field_score_conversion_key(game_mode, score_type)) else {
        return 0;
    };
    for (i, (&top, &conversion)) in record.range_top.iter().zip(&record.conversion_value).enumerate() {
        if value <= top {
            return conversion;
        }
        if i == 59 && value > top {
            return conversion;
        }
    }
    0
}

fn data_validation_failure(dc: &mut DebugChecker, args: fmt::Arguments<'_>) {
    dc.data_validation_failure_count = dc.data_validation_failure_count.wrapping_add(1);
    write_data_validation_failure_log(args);
}

impl DataManager {
    /// PDB: `Data::DataManager::GetExp` (GameDaemon 0x62be40).
    // LIFT: a level out of the table gives 0. The C++ table has an entry for each valid level.
    pub fn get_exp(&self, level: i8) -> i32 {
        if (1..=70).contains(&level) {
            return usize::try_from(level)
                .ok()
                .and_then(|i| self.exp_table.get(i))
                .copied()
                .unwrap_or(0);
        }
        tracing::error!("[datamanager], GetExp, invalid level, level:{level}");
        0
    }

    /// PDB: `Data::DataManager::GetAccountExp` (GameDaemon 0x62c1b0).
    pub fn get_account_exp(&self, level: i16) -> i64 {
        if (1..=1000).contains(&level) {
            return usize::try_from(level)
                .ok()
                .and_then(|i| self.account_exp_table.get(i))
                .copied()
                .unwrap_or(0);
        }
        tracing::error!("[datamanager], GetAccountExp, invalid account level, level:{level}");
        0
    }

    /// PDB: `Data::DataManager::GetMasteryExp` (GameDaemon 0x62c2b0).
    pub fn get_mastery_exp(&self, mastery_level: i8) -> i64 {
        if (1..=50).contains(&mastery_level) {
            return usize::try_from(mastery_level)
                .ok()
                .and_then(|i| self.mastery_exp_table.get(i))
                .copied()
                .unwrap_or(0);
        }
        tracing::error!("[datamanager], GetMasteryExp, invalid masteryLevel, masteryLevel:{mastery_level}");
        0
    }

    /// PDB: `Data::DataManager::GetQuotaKeyRecord` (GameDaemon 0x62c210).
    pub fn get_quota_key_record(&self, sub_type: i32) -> Option<&ContentQuotaRecord> {
        if !(0..=CONTENT_QUOTA_RECORD_SUB_TYPE_MAX).contains(&sub_type) {
            tracing::error!("[datamanager], GetQuotaKeyRecord, invalid sub type, sub-type:{sub_type}");
            return None;
        }
        self.quota_key_record_list
            .iter()
            .flatten()
            .find(|rec| i32::from(rec.subtype) == sub_type)
    }

    /// PDB: `Data::DataManager::GetSkillByQuestMissionList` (GameDaemon 0x453e30). The C++ gives a copy.
    pub fn get_skill_by_quest_mission_list(&self) -> BTreeMap<u16, AcquireSkillByQuestMission> {
        self.skill_by_quest_mission_list.clone()
    }

    /// PDB: `Data::DataManager::CheckJumpingCharacterTicketItemDataId` (GameDaemon 0x34ef90).
    pub fn check_jumping_character_ticket_item_data_id(&self, item_data_id: u32) -> bool {
        let Some(items) = &self.additional_service_items else {
            return false;
        };
        let Some(list) = items.id_list.first() else {
            return false;
        };
        let pos = list.partition_point(|&id| id < item_data_id);
        list.get(pos).is_some_and(|&id| item_data_id >= id)
    }

    /// PDB: `Data::DataManager::IsWarFieldMainZone` (GameDaemon 0x632820).
    // PARITY: the C++ compares the low 32 bits of `main_zone` with the geo zone id.
    pub fn is_war_field_main_zone(records: &[WarFieldRecord], geo_zone_id: u32) -> bool {
        records
            .iter()
            .any(|rec| rec.main_zone & 0xFFFF_FFFF == u64::from(geo_zone_id))
    }

    /// PDB: `Data::DataManager::ConstructDuelBotTrainingRoomVersion` (GameDaemon 0x633010).
    pub fn construct_duel_bot_training_room_version(
        &mut self,
        records: &[DuelBotTrainingRoomVersionRecord],
    ) -> bool {
        let mut count = 0;
        for rec in records {
            count += 1;
            if count > 1 {
                tracing::error!("[duel bot trainning room], version info data count is not 1.");
                return false;
            }
            self.duel_bot_training_room_version = rec.version;
        }
        true
    }

    /// PDB: `Data::DataManager::onConstructData` (GameDaemon 0x61fe40).
    ///
    /// `find_npc_by_alias` is `DrDataTable::Find(alias)` on the NPC table: it gives the record key.
    /// `shake` is `TendencyManager::Shake`.
    pub fn on_construct_data(
        &mut self,
        zone_broadcast_social_action_npc: &[u16],
        zone_broadcast_social_action_npc2: &[u16],
        tendency_field_enable: bool,
        find_npc_by_alias: impl Fn(&[u16]) -> Option<u64>,
        shake: impl FnOnce(),
    ) {
        if let Some(key) = find_npc_by_alias(zone_broadcast_social_action_npc) {
            self.zone_broadcast_social_action_npc = key;
        }
        if let Some(key) = find_npc_by_alias(zone_broadcast_social_action_npc2) {
            self.zone_broadcast_social_action_npc2 = key;
        }
        if tendency_field_enable {
            shake();
        }
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromFielditem` (GameDaemon 0x6250c0).
    pub fn load_hidden_field_from_fielditem(records: &mut [FielditemRecord]) -> u64 {
        for rec in records {
            let invoked = rec.invoke_effect.iter().any(|&e| e != 0);
            let first_or_second = rec
                .first_effect
                .iter()
                .zip(rec.second_effect)
                .any(|(&first, second)| first != 0 || second != 0);
            rec.activated_effect = invoked || first_or_second;
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromAccountPostCharge` (GameDaemon 0x628ec0).
    pub fn load_hidden_field_from_account_post_charge(records: &mut [AccountPostChargeRecord]) -> u64 {
        for rec in records {
            let mut count: i8 = 0;
            for (item, amount) in rec.charge_item.iter().zip(rec.charge_item_amount) {
                if *item == 0 && amount == 0 {
                    break;
                }
                count += 1;
            }
            rec.charge_item_total_count = count;
        }
        0
    }

    /// PDB: `Data::DataManager::loadArenaDuelZoneFromDuel` (GameDaemon 0x62a2b0).
    pub fn load_arena_duel_zone_from_duel(&mut self, dc: &mut DebugChecker, records: &[DuelRecord]) -> u64 {
        for rec in records {
            if rec.zone != 0 && !self.add_to_arena_duel_zone_id_list(dc, rec.zone) {
                return load_error::ARENA_DUEL_ZONE;
            }
        }
        0
    }

    /// PDB: `Data::DataManager::loadItemTransformRecipe` (GameDaemon 0x62aa50).
    ///
    /// The closures are `checkKeepWeaponGemSlot` and `checkKeepWeaponAppearance`.
    pub fn load_item_transform_recipe(
        records: &[ItemTransformRecipeRecord],
        mut check_keep_weapon_gem_slot: impl FnMut(&ItemTransformRecipeRecord) -> bool,
        mut check_keep_weapon_appearance: impl FnMut(&ItemTransformRecipeRecord) -> bool,
    ) -> u64 {
        for rec in records {
            if rec.keep_main_ingredient_weapon_gem_slot && !check_keep_weapon_gem_slot(rec) {
                return load_error::ITEM_TRANSFORM_RECIPE;
            }
            if !check_keep_weapon_appearance(rec) {
                return load_error::ITEM_TRANSFORM_RECIPE;
            }
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromDuelBotGroup` (GameDaemon 0x6360f0).
    pub fn load_hidden_field_from_duel_bot_group(records: &mut [DuelBotGroupRecord]) -> u64 {
        for rec in records {
            rec.duel_bot_total_count = 0;
            for bot in rec.duel_bot {
                if bot > 0 {
                    rec.duel_bot_total_count = rec.duel_bot_total_count.wrapping_add(1);
                }
            }
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromMentoring` (GameDaemon 0x63cdb0).
    pub fn load_hidden_field_from_mentoring(&mut self, records: &[MentoringRecord]) -> u64 {
        for rec in records {
            if rec.enable {
                self.mentoring_record = Some(*rec);
                self.mentoring_enable_version = rec.version;
            }
            self.mentoring_last_version = rec.version;
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromChallengeList` (GameDaemon 0x63f8b0).
    pub fn load_hidden_field_from_challenge_list(records: &mut [ChallengeListRecord]) -> u64 {
        for rec in records {
            rec.challenge_quest_total_count = rec
                .challenge_quest_total_count
                .wrapping_add(count_challenge_slots(&rec.challenge_quest_basic));
            rec.challenge_npc_kill_total_count = rec
                .challenge_npc_kill_total_count
                .wrapping_add(count_challenge_slots(&rec.challenge_npc_kill));
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromNpc` (GameDaemon 0x63f770).
    // BUG(fixed): the C++ writes `check_challenge[challenge_type - 1]` with no range check. A type out of
    // 1..=17 writes out of the record. The port skips that write. The data has no such type.
    pub fn load_hidden_field_from_npc(
        records: &[ChallengeListRecord],
        npcs: &mut impl RecordTable<NpcRecord>,
    ) -> u64 {
        for rec in records {
            for (i, (&kill, &difficulty)) in
                (0_i8..).zip(rec.challenge_npc_kill.iter().zip(&rec.challenge_npc_difficulty))
            {
                if kill == 0 {
                    break;
                }
                let Some(npc) = npcs.find_mut(kill) else {
                    continue;
                };
                let Ok(ty) = usize::try_from(rec.challenge_type.wrapping_sub(1)) else {
                    continue;
                };
                let value = rec.challenge_quest_total_count.wrapping_add(i).wrapping_add(1);
                if let Some(check) = npc.check_challenge.get_mut(ty) {
                    *check = value;
                }
                if let Some(diff) = npc.challenge_difficulty_type.get_mut(ty) {
                    *diff = difficulty;
                }
            }
        }
        0
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromBoastEvent` (GameDaemon 0x662210).
    ///
    /// `exists(table, key)` is `DrDataTable::Find(key) != nullptr` on loader def `table` ([`loader_def`]).
    pub fn load_hidden_field_from_boast_event(
        &mut self,
        dc: &mut DebugChecker,
        records: &[BoastEventRecord],
        exists: impl Fn(usize, u64) -> bool,
    ) -> u64 {
        let mut ok = true;
        for rec in records {
            if rec.subtype >= 0 && rec.broadcast == 1 {
                ok &= self.set_boast_event_sub_type_record(dc, rec, &exists);
            }
        }
        if ok { 0 } else { load_error::BOAST_EVENT }
    }

    /// PDB: `Data::DataManager::setBoastEventSubTypeRecord` (GameDaemon 0x662300).
    pub fn set_boast_event_sub_type_record(
        &mut self,
        dc: &mut DebugChecker,
        record: &BoastEventRecord,
        exists: &impl Fn(usize, u64) -> bool,
    ) -> bool {
        let subtype = record.subtype;
        let id = record.id;
        if !matches!(subtype, 0..=5) {
            return false;
        }
        let boast_item = record.boast_item.cast_signed();
        if boast_item == 0 {
            data_validation_failure(
                dc,
                format_args!(
                    "[data], == DATA VALIDATION FAILURE ==, [boast-event], not exist boast event item, subtype:{subtype}, boast-data-id:{id}"
                ),
            );
            return false;
        }
        let (target_table, target_name) = if subtype == 4 {
            (loader_def::ACHIEVEMENT, "achievement")
        } else {
            (loader_def::ITEM, "item")
        };
        if !exists(target_table, record.boast_item) {
            data_validation_failure(
                dc,
                format_args!(
                    "[data], == DATA VALIDATION FAILURE ==, [boast-event], not found boast event {target_name}, subtype:{subtype}, boast-data-id:{id}, target-key:{boast_item}"
                ),
            );
            return false;
        }
        let reason = match subtype {
            0 => Some((loader_def::ITEM_TRANSFORM_RECIPE, "item recipe")),
            1 => Some((loader_def::RANDOM_STORE, "randomstore")),
            2 => Some((loader_def::ITEM, "decomposed item")),
            5 => Some((loader_def::ENV, "env")),
            _ => None,
        };
        if let Some((table, name)) = reason {
            let reason_key = record.boast_from.cast_signed();
            if reason_key == 0 {
                data_validation_failure(
                    dc,
                    format_args!(
                        "[data], == DATA VALIDATION FAILURE ==, [boast-event], not exist boast event {name}, subtype:{subtype}, boast-data-id:{id}"
                    ),
                );
                return false;
            }
            if !exists(table, record.boast_from) {
                data_validation_failure(
                    dc,
                    format_args!(
                        "[data], == DATA VALIDATION FAILURE ==, [boast-event], not found boast event {name}, subtype:{subtype}, boast-data-id:{id}, reason-key:{reason_key}"
                    ),
                );
                return false;
            }
        }
        if let Some(map) = usize::try_from(subtype)
            .ok()
            .and_then(|i| self.boast_event_map.get_mut(i))
        {
            map.entry(boast_item).or_default().push(*record);
        }
        true
    }
}

/// LIFT: the count loop of `loadHiddenFieldFromChallengeList`.
// BUG: the loop test runs after the index step, so slot 19 is never counted. The original does the same.
fn count_challenge_slots(slots: &[u64; 20]) -> i8 {
    let mut count: i8 = 0;
    let mut i = 0;
    while i < 20 {
        let slot = slots[i];
        i += 1;
        if slot == 0 || i >= 20 {
            break;
        }
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dm() -> DataManager {
        DataManager::default()
    }

    #[test]
    fn get_exp_valid_and_invalid() {
        let mut d = dm();
        d.exp_table = (0..=70).collect();
        assert_eq!(d.get_exp(1), 1);
        assert_eq!(d.get_exp(70), 70);
        assert_eq!(d.get_exp(0), 0);
        assert_eq!(d.get_exp(71), 0);
        assert_eq!(d.get_exp(-1), 0);
    }

    #[test]
    fn get_account_exp_valid_and_invalid() {
        let mut d = dm();
        d.account_exp_table = (0..=1000).collect();
        assert_eq!(d.get_account_exp(1000), 1000);
        assert_eq!(d.get_account_exp(0), 0);
        assert_eq!(d.get_account_exp(1001), 0);
    }

    #[test]
    fn get_mastery_exp_valid_and_invalid() {
        let mut d = dm();
        d.mastery_exp_table = (0..=50).map(|v| v * 10).collect();
        assert_eq!(d.get_mastery_exp(50), 500);
        assert_eq!(d.get_mastery_exp(51), 0);
        assert_eq!(d.get_mastery_exp(0), 0);
    }

    #[test]
    fn get_quota_key_record_invalid_sub_type() {
        let d = dm();
        assert!(d.get_quota_key_record(-1).is_none());
        assert!(d.get_quota_key_record(132).is_none());
    }

    #[test]
    fn get_quota_key_record_finds_first_match() {
        let mut d = dm();
        d.quota_key_record_list = vec![
            None,
            Some(ContentQuotaRecord { subtype: 5, key: 1 }),
            Some(ContentQuotaRecord { subtype: 5, key: 2 }),
        ];
        assert_eq!(d.get_quota_key_record(5).map(|r| r.key), Some(1));
        assert!(d.get_quota_key_record(6).is_none());
    }

    #[test]
    fn get_skill_by_quest_mission_list_copies() {
        let mut d = dm();
        d.skill_by_quest_mission_list
            .insert(3, AcquireSkillByQuestMission);
        assert_eq!(d.get_skill_by_quest_mission_list().len(), 1);
    }

    #[test]
    fn check_jumping_character_ticket_item_data_id_cases() {
        let mut d = dm();
        assert!(!d.check_jumping_character_ticket_item_data_id(5));
        d.additional_service_items = Some(AdditionalServiceItems {
            id_list: vec![vec![2, 5, 9]],
        });
        assert!(d.check_jumping_character_ticket_item_data_id(5));
        assert!(!d.check_jumping_character_ticket_item_data_id(6));
        assert!(!d.check_jumping_character_ticket_item_data_id(10));
        assert!(!d.check_jumping_character_ticket_item_data_id(1));
    }

    #[test]
    fn is_valid_combat_season_contents_type_cases() {
        let valid: Vec<i8> = (0..20)
            .filter(|&t| is_valid_combat_season_contents_type(t))
            .collect();
        assert_eq!(valid, [1, 3, 4, 7, 10, 11, 12, 14, 15]);
    }

    #[test]
    fn is_war_field_main_zone_low_32_bits() {
        let recs = [WarFieldRecord {
            main_zone: 0x1_0000_0007,
        }];
        assert!(DataManager::is_war_field_main_zone(&recs, 7));
        assert!(!DataManager::is_war_field_main_zone(&recs, 8));
    }

    #[test]
    fn construct_duel_bot_training_room_version_cases() {
        let mut d = dm();
        assert!(d.construct_duel_bot_training_room_version(&[]));
        assert!(
            d.construct_duel_bot_training_room_version(&[DuelBotTrainingRoomVersionRecord { version: 3 }])
        );
        assert_eq!(d.duel_bot_training_room_version, 3);
        let two = [
            DuelBotTrainingRoomVersionRecord { version: 4 },
            DuelBotTrainingRoomVersionRecord { version: 5 },
        ];
        assert!(!d.construct_duel_bot_training_room_version(&two));
        assert_eq!(d.duel_bot_training_room_version, 4);
    }

    #[test]
    fn get_battle_royal_field_score_conversion_cases() {
        let mut rec = BattleRoyalFieldScoreConversionRecord::default();
        for (i, (top, conversion)) in (0..).zip(rec.range_top.iter_mut().zip(rec.conversion_value.iter_mut()))
        {
            *top = i * 10;
            *conversion = i + 100;
        }
        let mut table = BTreeMap::new();
        table.insert(battle_royal_field_score_conversion_key(1, 2), rec);
        assert_eq!(get_battle_royal_field_score_conversion(&table, 1, 2, 15), 102);
        assert_eq!(get_battle_royal_field_score_conversion(&table, 1, 2, 0), 100);
        assert_eq!(get_battle_royal_field_score_conversion(&table, 1, 2, 9999), 159);
        assert_eq!(get_battle_royal_field_score_conversion(&table, 2, 2, 15), 0);
    }

    #[test]
    fn script_id_getters() {
        let mut npcs = BTreeMap::new();
        npcs.insert(
            1,
            NpcRecord {
                brain_parameters: 7,
                ..NpcRecord::default()
            },
        );
        npcs.insert(
            2,
            NpcRecord {
                brain_parameters: 8,
                ..NpcRecord::default()
            },
        );
        let mut brains = BTreeMap::new();
        brains.insert(7, NpcBrainParametersRecord { script: 70 });
        assert_eq!(get_npc_script_id(&npcs, &brains, 1), 70);
        assert_eq!(get_npc_script_id(&npcs, &brains, 2), 0);
        assert_eq!(get_npc_script_id(&npcs, &brains, 3), 0);
        let mut envs = BTreeMap::new();
        envs.insert(4, EnvRecord { script: 40 });
        assert_eq!(get_env_script_id(&envs, 4), 40);
        assert_eq!(get_env_script_id(&envs, 5), 0);
        let mut zones = BTreeMap::new();
        zones.insert(6, ZoneRecord { script: 60 });
        assert_eq!(get_zone_script_id(&zones, 6), 60);
        assert_eq!(get_zone_script_id(&zones, 9), 0);
    }

    #[test]
    fn postproc_npc_scales_and_sorts() {
        let mut npc = NpcRecord {
            scale: 1500,
            radius: 100,
            formal_radius: -30,
            immune_skill_attribute: [1, 5, -2, 3, 0, 0, 7, 2],
            ..NpcRecord::default()
        };
        assert!(postproc_npc(&mut npc));
        assert_eq!(npc.radius, 150);
        assert_eq!(npc.formal_radius, -45);
        assert_eq!(npc.immune_skill_attribute, [7, 5, 3, 2, 1, 0, 0, -2]);
    }

    #[test]
    fn postproc_npc_truncates_to_16_bits() {
        let mut npc = NpcRecord {
            scale: 32767,
            radius: 32767,
            ..NpcRecord::default()
        };
        postproc_npc(&mut npc);
        assert_eq!(npc.radius, low_i16(32767 * 32767 / 1000));
    }

    #[test]
    fn postproc_duel_bot_equipped_item_cases() {
        let mut rec = DuelBotEquippedItemRecord::default();
        assert!(!postproc_duel_bot_equipped_item(&rec));
        rec.hand = 1;
        assert!(postproc_duel_bot_equipped_item(&rec));
    }

    #[test]
    fn postproc_summoned_sorts_down() {
        let mut rec = SummonedRecord {
            sorted_attribute: [1, -1, 4, 2],
        };
        assert!(postproc_summoned(&mut rec));
        assert_eq!(rec.sorted_attribute, [4, 2, 1, -1]);
    }

    #[test]
    fn postproc_board_gacha_reward_stops_at_zero_key() {
        let mut rec = BoardGachaRewardRecord {
            weight: [10, -1, 30, 40, 50],
            reward: [1, 2, 0, 4, 5],
            total_weight: 99,
            reward_count: 9,
        };
        assert!(postproc_board_gacha_reward(&mut rec));
        assert_eq!(rec.total_weight, 9);
        assert_eq!(rec.reward_count, 2);
        rec.reward = [1; 5];
        postproc_board_gacha_reward(&mut rec);
        assert_eq!(rec.reward_count, 5);
        assert_eq!(rec.total_weight, 129);
    }

    #[test]
    fn slate_relation_cache_init_and_add() {
        let mut c = SlateRelationCache::default();
        c.add_stone_cache(1, 3, 1);
        assert!(c.scrolls.is_none());
        c.init(2);
        c.init(5);
        assert_eq!(c.scrollcnt, 2);
        c.add_stone_cache(2, 7, 1);
        c.add_stone_cache(0, 8, 1);
        c.add_stone_cache(3, 9, 1);
        let scrolls = c.scrolls.unwrap_or_default();
        assert!(scrolls[0].stones.is_empty());
        assert_eq!(
            scrolls[1].stones,
            [SlateStoneCache {
                stone_id: 7,
                group: 1
            }]
        );
    }

    #[test]
    fn on_construct_data_sets_found_npcs() {
        let mut d = dm();
        d.zone_broadcast_social_action_npc2 = 99;
        let mut shaken = false;
        d.on_construct_data(
            &[u16::from(b'a')],
            &[u16::from(b'b')],
            true,
            |alias| (alias == [u16::from(b'a')]).then_some(5),
            || shaken = true,
        );
        assert_eq!(d.zone_broadcast_social_action_npc, 5);
        assert_eq!(d.zone_broadcast_social_action_npc2, 99);
        assert!(shaken);
        let mut shaken2 = false;
        d.on_construct_data(&[], &[], false, |_| None, || shaken2 = true);
        assert!(!shaken2);
    }

    #[test]
    fn load_hidden_field_from_fielditem_cases() {
        let mut recs = [
            FielditemRecord::default(),
            FielditemRecord {
                invoke_effect: [0, 0, 0, 1],
                ..FielditemRecord::default()
            },
            FielditemRecord {
                second_effect: [0, 1, 0, 0],
                ..FielditemRecord::default()
            },
        ];
        recs[0].activated_effect = true;
        assert_eq!(DataManager::load_hidden_field_from_fielditem(&mut recs), 0);
        assert_eq!(recs.map(|r| r.activated_effect), [false, true, true]);
    }

    #[test]
    fn load_hidden_field_from_account_post_charge_cases() {
        let mut recs = [
            AccountPostChargeRecord::default(),
            AccountPostChargeRecord {
                charge_item_amount: [3, 0],
                ..AccountPostChargeRecord::default()
            },
            AccountPostChargeRecord {
                charge_item: [1, 2],
                ..AccountPostChargeRecord::default()
            },
        ];
        DataManager::load_hidden_field_from_account_post_charge(&mut recs);
        assert_eq!(recs.map(|r| r.charge_item_total_count), [0, 1, 2]);
    }

    #[test]
    fn load_arena_duel_zone_from_duel_skips_zero() {
        let mut d = dm();
        let mut dc = DebugChecker::default();
        let recs = [DuelRecord { zone: 0 }, DuelRecord { zone: 4 }];
        assert_eq!(d.load_arena_duel_zone_from_duel(&mut dc, &recs), 0);
        assert_eq!(d.arena_duel_zone_ids, [4]);
    }

    #[test]
    fn load_item_transform_recipe_cases() {
        let keep = ItemTransformRecipeRecord {
            keep_main_ingredient_weapon_gem_slot: true,
        };
        let plain = ItemTransformRecipeRecord::default();
        assert_eq!(
            DataManager::load_item_transform_recipe(&[keep, plain], |_| true, |_| true),
            0
        );
        assert_eq!(
            DataManager::load_item_transform_recipe(&[keep], |_| false, |_| true),
            load_error::ITEM_TRANSFORM_RECIPE
        );
        let mut gem_calls = 0;
        assert_eq!(
            DataManager::load_item_transform_recipe(
                &[plain],
                |_| {
                    gem_calls += 1;
                    false
                },
                |_| true
            ),
            0
        );
        assert_eq!(gem_calls, 0);
        assert_eq!(
            DataManager::load_item_transform_recipe(&[plain], |_| true, |_| false),
            load_error::ITEM_TRANSFORM_RECIPE
        );
    }

    #[test]
    fn load_hidden_field_from_duel_bot_group_counts() {
        let mut recs = [DuelBotGroupRecord {
            duel_bot: [1, 0, 3, 0, 0, 0, 0, 0, 0, 9],
            duel_bot_total_count: 5,
        }];
        DataManager::load_hidden_field_from_duel_bot_group(&mut recs);
        assert_eq!(recs[0].duel_bot_total_count, 3);
    }

    #[test]
    fn load_hidden_field_from_mentoring_versions() {
        let mut d = dm();
        let recs = [
            MentoringRecord {
                version: 1,
                enable: true,
            },
            MentoringRecord {
                version: 2,
                enable: false,
            },
        ];
        d.load_hidden_field_from_mentoring(&recs);
        assert_eq!(d.mentoring_record, Some(recs[0]));
        assert_eq!(d.mentoring_enable_version, 1);
        assert_eq!(d.mentoring_last_version, 2);
    }

    #[test]
    fn load_hidden_field_from_challenge_list_skips_slot_19() {
        let mut full = ChallengeListRecord {
            challenge_quest_basic: [1; 20],
            challenge_npc_kill: [1; 20],
            ..ChallengeListRecord::default()
        };
        full.challenge_npc_kill[2] = 0;
        let mut recs = [full];
        DataManager::load_hidden_field_from_challenge_list(&mut recs);
        assert_eq!(recs[0].challenge_quest_total_count, 19);
        assert_eq!(recs[0].challenge_npc_kill_total_count, 2);
    }

    #[test]
    fn load_hidden_field_from_npc_sets_challenge() {
        let mut npcs = BTreeMap::new();
        npcs.insert(10, NpcRecord::default());
        let mut rec = ChallengeListRecord {
            challenge_type: 2,
            challenge_quest_total_count: 4,
            ..ChallengeListRecord::default()
        };
        rec.challenge_npc_kill[0] = 11;
        rec.challenge_npc_kill[1] = 10;
        rec.challenge_npc_difficulty[1] = 3;
        let bad = ChallengeListRecord {
            challenge_type: 0,
            challenge_npc_kill: [10; 20],
            ..ChallengeListRecord::default()
        };
        DataManager::load_hidden_field_from_npc(&[rec, bad], &mut npcs);
        let npc = npcs.get(&10).copied().unwrap_or_default();
        assert_eq!(npc.check_challenge[1], 6);
        assert_eq!(npc.challenge_difficulty_type[1], 3);
    }

    fn boast(subtype: i16, from: u64, item: u64) -> BoastEventRecord {
        BoastEventRecord {
            subtype,
            id: 9,
            broadcast: 1,
            boast_from: from,
            boast_item: item,
        }
    }

    #[test]
    fn set_boast_event_sub_type_record_ok_inserts() {
        let mut d = dm();
        let mut dc = DebugChecker::default();
        let all = |_: usize, _: u64| true;
        for subtype in 0..=5 {
            assert!(d.set_boast_event_sub_type_record(&mut dc, &boast(subtype, 1, 7), &all));
        }
        assert!(d.set_boast_event_sub_type_record(&mut dc, &boast(0, 2, 7), &all));
        assert_eq!(d.boast_event_map[0].get(&7).map(Vec::len), Some(2));
        assert_eq!(d.boast_event_map[4].get(&7).map(Vec::len), Some(1));
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn set_boast_event_sub_type_record_failures() {
        let mut d = dm();
        let mut dc = DebugChecker::default();
        let all = |_: usize, _: u64| true;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(6, 1, 7), &all));
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(-1, 1, 7), &all));
        assert_eq!(dc.data_validation_failure_count, 0);
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(1, 1, 0), &all));
        assert_eq!(dc.data_validation_failure_count, 1);
        let no_item = |t: usize, _: u64| t != loader_def::ITEM;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(3, 0, 7), &no_item));
        let no_ach = |t: usize, _: u64| t != loader_def::ACHIEVEMENT;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(4, 0, 7), &no_ach));
        assert!(d.set_boast_event_sub_type_record(&mut dc, &boast(3, 0, 7), &no_ach));
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(0, 0, 7), &all));
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(5, 0, 7), &all));
        let no_recipe = |t: usize, _: u64| t != loader_def::ITEM_TRANSFORM_RECIPE;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(0, 1, 7), &no_recipe));
        let no_store = |t: usize, _: u64| t != loader_def::RANDOM_STORE;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(1, 1, 7), &no_store));
        let no_env = |t: usize, _: u64| t != loader_def::ENV;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(5, 1, 7), &no_env));
        let decomposed = |t: usize, k: u64| t != loader_def::ITEM || k == 7;
        assert!(!d.set_boast_event_sub_type_record(&mut dc, &boast(2, 1, 7), &decomposed));
        assert_eq!(dc.data_validation_failure_count, 9);
        assert!(d.boast_event_map[0].is_empty());
        assert_eq!(d.boast_event_map[3].get(&7).map(Vec::len), Some(1));
    }

    #[test]
    fn load_hidden_field_from_boast_event_cases() {
        let mut d = dm();
        let mut dc = DebugChecker::default();
        let mut quiet = boast(0, 0, 0);
        quiet.broadcast = 0;
        let neg = boast(-1, 0, 0);
        assert_eq!(
            d.load_hidden_field_from_boast_event(&mut dc, &[quiet, neg], |_, _| true),
            0
        );
        let bad = boast(0, 0, 0);
        let good = boast(3, 0, 8);
        assert_eq!(
            d.load_hidden_field_from_boast_event(&mut dc, &[bad, good], |_, _| true),
            load_error::BOAST_EVENT
        );
        assert_eq!(d.boast_event_map[3].get(&8).map(Vec::len), Some(1));
    }

    #[test]
    fn write_data_manager_log_all_types() {
        for t in 0..5 {
            write_data_manager_log(t, format_args!("x:{t}"));
        }
    }
}
