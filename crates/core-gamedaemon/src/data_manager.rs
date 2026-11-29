//! `DataManager.cpp` (lift files `datamanager_cpp_1.cpp` to `datamanager_cpp_3.cpp`, `datamanager_h.cpp`): the
//! data getters, the arena zone id lists and the data log files of card gd-5.
//!
//! LIFT: the C++ `DataManager` is one large object (`Data::DataManager::Instance`, size 0xD6E8). The port has
//! only the fields that the ported functions use. The caller owns the struct.

use core::fmt;
use std::collections::BTreeMap;

use crate::data_load;
use crate::data_manager_load::RandomDistributionAccumulated;

/// The `tracing` target of the data reader error log file.
pub const DATA_READER_ERROR_LOG: &str = "data_reader_error";
/// The `tracing` target of the script loader error log file.
pub const SCRIPT_LOADER_ERROR_LOG: &str = "script_loader_error";
/// The `tracing` target of the data load error log file.
pub const DATA_LOAD_ERROR_LOG: &str = "data_load_error";
/// The `tracing` target of the data validation failure log file.
pub const DATA_VALIDATION_FAILURE_LOG: &str = "data_validation_failure";

/// LIFT: the growth step of the arena zone id arrays (`addToArenaDungeonZoneIdList`, `addToArenaDuelZoneIdList`).
const ZONE_ID_LIST_GROWTH: usize = 128;

/// LIFT: the PDB globals `GameDaemon::DEBUG_CHECKER_MODE`, `GameDaemon::DEBUG_CHECKER_MODE_DATAVALIDATION_FAILURE_COUNT`
/// and `GameDaemon::DEBUG_CHECKER_MODE_DATAVALIDATION_CRASH_COUNT` in one struct. The core has no global state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugChecker {
    /// PDB: `GameDaemon::DEBUG_CHECKER_MODE` (rva 0xF9B1AB).
    pub mode: bool,
    /// PDB: `GameDaemon::DEBUG_CHECKER_MODE_DATAVALIDATION_FAILURE_COUNT` (rva 0xF9DDC8).
    pub data_validation_failure_count: i32,
    /// PDB: `GameDaemon::DEBUG_CHECKER_MODE_DATAVALIDATION_CRASH_COUNT` (rva 0xF9DCEC).
    pub data_validation_crash_count: i32,
}

/// PDB: `Data::GradeBenefit`.
// LIFT: the C++ links the entries with `next`. The port keeps a list in a `Vec`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradeBenefit {
    /// PDB: `Data::GradeBenefit::benefitType`.
    pub benefit_type: i32,
}

/// PDB: `Data::DataManager::PvEStageStartInfoID`. The derived order is the C++ `operator<` (attraction first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PvEStageStartInfoId {
    /// PDB: `Data::DataManager::PvEStageStartInfoID::attraction`.
    pub attraction: i16,
    /// PDB: `Data::DataManager::PvEStageStartInfoID::attractionKey`.
    pub attraction_key: u64,
}

/// PDB: `Data::DataManager::RankingPvEStageStartInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RankingPvEStageStartInfo {
    /// PDB: `Data::DataManager::RankingPvEStageStartInfo::id`.
    pub id: PvEStageStartInfoId,
    /// PDB: `Data::DataManager::RankingPvEStageStartInfo::seasonContentsType`.
    pub season_contents_type: i8,
}

/// PDB: `Data::DataManager`. Only the fields that the ported functions use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataManager {
    /// PDB: `Data::DataManager::_arenaDungeonZoneIds` (+0x72B0). The `Vec` length is `_arenaDungeonZoneIdCount`
    /// and its capacity is `_arenaDungeonZoneIdCapacity`.
    pub arena_dungeon_zone_ids: Vec<u64>,
    /// PDB: `Data::DataManager::_arenaDuelZoneIds` (+0x72C0). The `Vec` length is `_arenaDuelZoneIdCount` and
    /// its capacity is `_arenaDuelZoneIdCapacity`.
    pub arena_duel_zone_ids: Vec<u64>,
    /// PDB: `Data::DataManager::_gradeBenefitListMap` (+0x73D0).
    pub grade_benefit_list_map: BTreeMap<i32, Vec<GradeBenefit>>,
    /// PDB: `Data::DataManager::_weaponBrandMaxGemSlotCountMap` (+0x73F0).
    pub weapon_brand_max_gem_slot_count_map: BTreeMap<u64, i8>,
    /// PDB: `Data::DataManager::_rankingPvEStageStartInfoMap` (+0x86F0).
    // LIFT: the C++ map holds pointers and tests them for null. The port holds values.
    pub ranking_pv_e_stage_start_info_map: BTreeMap<PvEStageStartInfoId, RankingPvEStageStartInfo>,
    /// PDB: `Data::DataManager::_expTable` (+0x6410). Index = level. Card gd-6.
    pub exp_table: Vec<i32>,
    /// PDB: `Data::DataManager::_masteryExpTable` (+0x6430). Index = mastery level. Card gd-6.
    pub mastery_exp_table: Vec<i64>,
    /// PDB: `Data::DataManager::_accountExpTable` (+0x6438). Index = account level. Card gd-6.
    pub account_exp_table: Vec<i64>,
    /// PDB: `Data::DataManager::_quotaKeyRecordList` (+0x72D0) with `_quotaKeyRecordListCount` (+0x72CC). Card gd-6.
    pub quota_key_record_list: Vec<Option<data_load::ContentQuotaRecord>>,
    /// PDB: `Data::DataManager::_zoneBroadcastSocialActionNpc` (+0x72D8). Card gd-6.
    pub zone_broadcast_social_action_npc: u64,
    /// PDB: `Data::DataManager::_zoneBroadcastSocialActionNpc2` (+0x72E0). Card gd-6.
    pub zone_broadcast_social_action_npc2: u64,
    /// PDB: `Data::DataManager::_skillByQuestMissionList` (+0x7300). Card gd-6.
    pub skill_by_quest_mission_list: BTreeMap<u16, data_load::AcquireSkillByQuestMission>,
    /// PDB: `Data::DataManager::_duelBotTrainingRoomVersion` (+0x7BFC). Card gd-6.
    pub duel_bot_training_room_version: i16,
    /// PDB: `Data::DataManager::_mentoringRecordPtr` (+0x7C28). Card gd-6.
    // LIFT: the C++ keeps a record pointer. The port keeps a copy of the record.
    pub mentoring_record: Option<data_load::MentoringRecord>,
    /// PDB: `Data::DataManager::_mentoringEnableVersion` (+0x7C30). Card gd-6.
    pub mentoring_enable_version: i16,
    /// PDB: `Data::DataManager::_mentoringLastVersion` (+0x7C32). Card gd-6.
    pub mentoring_last_version: i16,
    /// PDB: `Data::DataManager::_boastEventMap` (+0x85E0). Index = boast event subtype. Card gd-6.
    // LIFT: the C++ type is a `std::multimap` of record pointers. The port keeps the records of one key in a
    // `Vec` in insert order (the multimap order of equal keys).
    pub boast_event_map: [BTreeMap<i64, Vec<data_load::BoastEventRecord>>; 6],
    /// PDB: `Data::DataManager::_additionalServiceItems` (+0xD6B0). Card gd-6.
    pub additional_service_items: Option<data_load::AdditionalServiceItems>,
    /// PDB: `Data::DataManager::_skillChildrenMap` (+0x7390). Card gd-8.
    // LIFT: the C++ type is a `std::multimap`. The port keeps the values of one key in a `Vec` in insert order.
    pub skill_children_map: BTreeMap<i32, Vec<i32>>,
    /// PDB: `Data::DataManager::_skillVariationMap` (+0x73B0). Card gd-8.
    // LIFT: the C++ type is a `std::multimap`. The port keeps the values of one key in a `Vec` in insert order.
    pub skill_variation_map: BTreeMap<i32, Vec<u64>>,
    /// PDB: `Data::DataManager::_newbieInfoFlag` (+0x7C00). Card gd-8.
    pub newbie_info_flag: i64,
    /// PDB: `Data::DataManager::_randomDistributionKeyMap` (+0x7C08). Card gd-8.
    pub random_distribution_key_map: BTreeMap<u64, RandomDistributionAccumulated>,
}

impl DataManager {
    /// PDB: `Data::DataManager::GetGradeBenefitList` (GameDaemon 0x62c300). `None` when the key is not in the
    /// map (the C++ gives null).
    pub fn get_grade_benefit_list(&self, grade_key: i32) -> Option<&[GradeBenefit]> {
        self.grade_benefit_list_map.get(&grade_key).map(Vec::as_slice)
    }

    /// PDB: `Data::DataManager::GetWeaponBrandMaxGemSlotCount` (GameDaemon 0x62c370). -1 when the key is not in
    /// the map.
    pub fn get_weapon_brand_max_gem_slot_count(&self, brand_key: u64) -> i8 {
        self.weapon_brand_max_gem_slot_count_map
            .get(&brand_key)
            .copied()
            .unwrap_or(-1)
    }

    /// PDB: `Data::DataManager::IsRankingPvEStageStartInfo` (GameDaemon 0x453e60).
    ///
    /// The season contents type of the stage start info, or 0 when the id is not in the map.
    pub fn is_ranking_pv_e_stage_start_info(&self, attraction: i16, attraction_key: u64) -> i8 {
        let id = PvEStageStartInfoId {
            attraction,
            attraction_key,
        };
        self.ranking_pv_e_stage_start_info_map
            .get(&id)
            .map_or(0, |info| info.season_contents_type)
    }

    /// PDB: `Data::DataManager::addToArenaDungeonZoneIdList` (GameDaemon 0x62aed0).
    ///
    /// Appends the id. A full array grows by 128. An allocation fail logs a data validation failure and gives
    /// false.
    pub fn add_to_arena_dungeon_zone_id_list(&mut self, dc: &mut DebugChecker, geo_zone_id: u64) -> bool {
        add_to_zone_id_list(
            &mut self.arena_dungeon_zone_ids,
            dc,
            geo_zone_id,
            "addToArenaDungeonZoneIdList",
        )
    }

    /// PDB: `Data::DataManager::addToArenaDuelZoneIdList` (GameDaemon 0x62afc0).
    ///
    /// Appends the id. A full array grows by 128. An allocation fail logs a data validation failure and gives
    /// false.
    pub fn add_to_arena_duel_zone_id_list(&mut self, dc: &mut DebugChecker, geo_zone_id: u64) -> bool {
        add_to_zone_id_list(
            &mut self.arena_duel_zone_ids,
            dc,
            geo_zone_id,
            "addToArenaDuelZoneIdList",
        )
    }
}

/// LIFT: the shared body of `addToArenaDungeonZoneIdList` (0x62aed0) and `addToArenaDuelZoneIdList` (0x62afc0).
/// `name` is the function name in the log text.
fn add_to_zone_id_list(list: &mut Vec<u64>, dc: &mut DebugChecker, geo_zone_id: u64, name: &str) -> bool {
    if list.capacity() <= list.len() && list.try_reserve_exact(ZONE_ID_LIST_GROWTH).is_err() {
        zone_id_list_allocation_failed(dc, geo_zone_id, list.capacity(), name);
        return false;
    }
    list.push(geo_zone_id);
    true
}

/// LIFT: the allocation fail branch of the two zone id list functions (0x62aed0, 0x62afc0).
// LIFT: the C++ sets the array pointer to null when `ReallocZero` fails. A Rust `try_reserve_exact` fail keeps
// the old list.
fn zone_id_list_allocation_failed(dc: &mut DebugChecker, geo_zone_id: u64, capacity: usize, name: &str) {
    dc.data_validation_failure_count = dc.data_validation_failure_count.wrapping_add(1);
    write_data_validation_failure_log(format_args!(
        "[data], == DATA VALIDATION FAILURE ==, [datamanager], {name}; allocation failed, geoZoneId:{} capacity:{capacity}",
        geo_zone_id.cast_signed()
    ));
}

/// PDB: `Data::DataManager::GetCombatSeasonContentsTypeCount` (GameDaemon 0x6327a0).
///
/// The count of the combat season contents types in 1..16 (type 2 is not a combat type). The value is 9.
pub const fn get_combat_season_contents_type_count() -> i32 {
    let mut count = 0;
    let mut i: i8 = 1;
    while i < 16 {
        if i != 2 && matches!(i, 1 | 3 | 4 | 7 | 10 | 11 | 12 | 14 | 15) {
            count += 1;
        }
        i += 1;
    }
    count
}

/// PDB: `Data::DataManager::GetGameModeFromArenaMatchingRuleDetailType` (GameDaemon 0x632990).
///
/// Game mode 9 with detail type 1 gives 2. Game mode 9 with another detail type logs a crash line and gives 2.
/// Another game mode gives 2 for the detail types 8 and 10, else 1.
pub fn get_game_mode_from_arena_matching_rule_detail_type(
    dc: &mut DebugChecker,
    game_mode: i8,
    detail_type: i8,
) -> i8 {
    const NAME: &str = "Data::DataManager::GetGameModeFromArenaMatchingRuleDetailType";
    if game_mode == 9 {
        if detail_type == 1 {
            return 2;
        }
        dc.data_validation_crash_count = dc.data_validation_crash_count.wrapping_add(1);
        if dc.mode {
            write_data_validation_failure_log(format_args!(
                "[data], == CRASH ==, [battle-royal-field], {NAME}; invalid detailType:{detail_type}"
            ));
        } else {
            // LIFT: the C++ also calls `AlertSender::Write` with the same text (rules.tsv: tracing replaces it).
            tracing::error!("== CRASH == [battle-royal-field], {NAME}; invalid detailType:{detail_type}");
        }
        return 2;
    }
    if detail_type == 8 || detail_type == 10 {
        2
    } else {
        1
    }
}

/// PDB: `Data::DataManager::WriteDataReaderErrorLog` (GameDaemon 0x662a10).
///
/// LIFT: the C++ writes to the data reader error log file when the file is open. The port writes one `tracing`
/// line with the target [`DATA_READER_ERROR_LOG`]. The subscriber picks the file.
// BUG(fixed): in a parallel load the C++ enters the log lock and leaves it only when the file is open. With no
// file the lock stays held. The port has no lock. No client or peer sees this.
pub fn write_data_reader_error_log(args: fmt::Arguments<'_>) {
    tracing::error!(target: DATA_READER_ERROR_LOG, "{args}");
}

/// PDB: `Data::DataManager::WriteScriptLoaderErrorLog` (GameDaemon 0x662a80).
///
/// LIFT: the C++ writes to the script loader error log file when the file is open. The port writes one
/// `tracing` line with the target [`SCRIPT_LOADER_ERROR_LOG`].
pub fn write_script_loader_error_log(args: fmt::Arguments<'_>) {
    tracing::error!(target: SCRIPT_LOADER_ERROR_LOG, "{args}");
}

/// PDB: `Data::DataManager::WriteDataLoadErrorLog` (GameDaemon 0x662ab0).
///
/// LIFT: the C++ writes to the data load error log file when the file is open. The port writes one `tracing`
/// line with the target [`DATA_LOAD_ERROR_LOG`].
pub fn write_data_load_error_log(args: fmt::Arguments<'_>) {
    tracing::error!(target: DATA_LOAD_ERROR_LOG, "{args}");
}

/// PDB: `Data::DataManager::WriteDataValidationFailureLog` (GameDaemon 0x662ae0).
///
/// LIFT: the C++ writes to the data validation failure log file when the file is open. The port writes one
/// `tracing` line with the target [`DATA_VALIDATION_FAILURE_LOG`].
pub fn write_data_validation_failure_log(args: fmt::Arguments<'_>) {
    tracing::error!(target: DATA_VALIDATION_FAILURE_LOG, "{args}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_combat_season_contents_type_count_is_nine() {
        assert_eq!(get_combat_season_contents_type_count(), 9);
    }

    #[test]
    fn get_game_mode_from_arena_matching_rule_detail_type_mode_9_detail_1() {
        let mut dc = DebugChecker::default();
        assert_eq!(
            get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 9, 1),
            2
        );
        assert_eq!(dc, DebugChecker::default());
    }

    #[test]
    fn get_game_mode_from_arena_matching_rule_detail_type_mode_9_bad_detail() {
        for mode in [false, true] {
            let mut dc = DebugChecker {
                mode,
                ..DebugChecker::default()
            };
            assert_eq!(
                get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 9, 8),
                2
            );
            assert_eq!(dc.data_validation_crash_count, 1);
            assert_eq!(dc.data_validation_failure_count, 0);
        }
    }

    #[test]
    fn get_game_mode_from_arena_matching_rule_detail_type_other_mode() {
        let mut dc = DebugChecker::default();
        assert_eq!(
            get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 1, 8),
            2
        );
        assert_eq!(
            get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 1, 10),
            2
        );
        assert_eq!(
            get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 1, 1),
            1
        );
        assert_eq!(
            get_game_mode_from_arena_matching_rule_detail_type(&mut dc, 0, 9),
            1
        );
        assert_eq!(dc, DebugChecker::default());
    }

    #[test]
    fn get_grade_benefit_list_found_and_missing() {
        let mut dm = DataManager::default();
        let list = vec![GradeBenefit { benefit_type: 3 }, GradeBenefit { benefit_type: 5 }];
        dm.grade_benefit_list_map.insert(7, list.clone());
        assert_eq!(dm.get_grade_benefit_list(7), Some(list.as_slice()));
        assert_eq!(dm.get_grade_benefit_list(8), None);
    }

    #[test]
    fn get_weapon_brand_max_gem_slot_count_found_and_missing() {
        let mut dm = DataManager::default();
        dm.weapon_brand_max_gem_slot_count_map.insert(0x10, 4);
        assert_eq!(dm.get_weapon_brand_max_gem_slot_count(0x10), 4);
        assert_eq!(dm.get_weapon_brand_max_gem_slot_count(0x11), -1);
    }

    #[test]
    fn is_ranking_pv_e_stage_start_info_found_and_missing() {
        let mut dm = DataManager::default();
        let id = PvEStageStartInfoId {
            attraction: 3,
            attraction_key: 0x99,
        };
        dm.ranking_pv_e_stage_start_info_map.insert(
            id,
            RankingPvEStageStartInfo {
                id,
                season_contents_type: 11,
            },
        );
        assert_eq!(dm.is_ranking_pv_e_stage_start_info(3, 0x99), 11);
        assert_eq!(dm.is_ranking_pv_e_stage_start_info(3, 0x98), 0);
        assert_eq!(dm.is_ranking_pv_e_stage_start_info(4, 0x99), 0);
    }

    #[test]
    fn pv_e_stage_start_info_id_order_is_attraction_first() {
        let a = PvEStageStartInfoId {
            attraction: 1,
            attraction_key: 9,
        };
        let b = PvEStageStartInfoId {
            attraction: 2,
            attraction_key: 0,
        };
        let c = PvEStageStartInfoId {
            attraction: 2,
            attraction_key: 1,
        };
        assert!(a < b && b < c);
    }

    #[test]
    fn add_to_arena_zone_id_lists_append_and_grow_by_128() {
        let mut dm = DataManager::default();
        let mut dc = DebugChecker::default();
        assert!(dm.add_to_arena_dungeon_zone_id_list(&mut dc, 5));
        assert_eq!(dm.arena_dungeon_zone_ids.capacity(), 128);
        for id in 0..128 {
            assert!(dm.add_to_arena_duel_zone_id_list(&mut dc, id));
        }
        assert_eq!(dm.arena_duel_zone_ids.capacity(), 128);
        assert!(dm.add_to_arena_duel_zone_id_list(&mut dc, 200));
        assert_eq!(dm.arena_duel_zone_ids.capacity(), 256);
        assert_eq!(dm.arena_dungeon_zone_ids, [5]);
        assert_eq!(dm.arena_duel_zone_ids.len(), 129);
        assert_eq!(dm.arena_duel_zone_ids.last(), Some(&200));
        assert_eq!(dc, DebugChecker::default());
    }

    /// The allocation fail cannot be forced in a test. This test calls the fail branch directly.
    #[test]
    fn zone_id_list_allocation_failed_counts_a_failure() {
        let mut dc = DebugChecker::default();
        zone_id_list_allocation_failed(&mut dc, 7, 128, "addToArenaDuelZoneIdList");
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(dc.data_validation_crash_count, 0);
    }

    #[test]
    fn write_logs_take_any_text() {
        write_data_reader_error_log(format_args!("a {}", 1));
        write_script_loader_error_log(format_args!("b"));
        write_data_load_error_log(format_args!("c"));
        write_data_validation_failure_log(format_args!("d"));
    }
}
