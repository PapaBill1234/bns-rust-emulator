//! `DataManager.cpp` of card gd-8 (lift file `datamanager_cpp_2.cpp`): the hidden field loaders for the bot
//! scoring destination, the newbie care, the fishing field and the contents reset tables, the random
//! distribution tables and the skill child and variation finders.
//!
//! LIFT: the C++ walks a data table with `DrElIter` and finds a record with `DrDataTable::Find`. The port takes
//! the records of a table as a slice. It reaches the other tables through [`RecordTable`] and small seams.
//! The record structs have only the fields that the ported functions use.

use crate::data_load::RecordTable;
use crate::data_manager::{DataManager, DebugChecker, write_data_validation_failure_log};

/// LIFT: the load error bits that the loaders of this module give. The PDB enum is not lifted.
pub mod load_error {
    /// `loadHiddenFieldFromBotScoringDestination` failed.
    pub const BOT_SCORING_DESTINATION: u64 = 0x200_0000;
    /// `loadHiddenFieldFromNewbieCare` failed.
    pub const NEWBIE_CARE: u64 = 0x80_0000;
    /// `loadHiddenFieldFromFishingField` failed.
    pub const FISHING_FIELD: u64 = 0x8000;
    /// `loadHiddenFieldFromContentsReset` failed.
    pub const CONTENTS_RESET: u64 = 0x8_0000;
}

/// LIFT: the `Data::DataManager::_loaderDefs` index of the skill3 table that `FindSkill3Keys` reads.
// ❓ The PDB name of the record type of table 188 is not in the lift.
pub const SKILL3_LOADER_DEF: usize = 188;

/// LIFT: the key count limit of `FindSkillChildren` and `FindSkill3Keys` (the C++ caller arrays have 32 entries).
pub const SKILL_FIND_MAX: usize = 32;

/// LIFT: the `GetRandRangeByDistribution` range count (the C++ always writes 101 in `rangeCount`).
pub const RANDOM_DISTRIBUTION_RANGE_COUNT: i32 = 101;

/// LIFT: the fish count limit of one grade in a fishing field record.
const FISH_GRADE_SLOTS: usize = 20;

/// LIFT: the limit of the total fish weight of one grade.
const FISH_TOTAL_WEIGHT_MAX: i32 = 100_000;

/// PDB: `Data::RandomDistributionAccumulated` (size 404). The sum of the weights: `value[0]` is the start
/// value and `value[i + 1] = value[i] + weight[i]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomDistributionAccumulated {
    /// LIFT: the 101 accumulated values.
    pub value: [i32; 101],
}

/// PDB: `Data::RandomDistributionRecord`. Only the fields that `ConstructRandomDistributionAccumulated` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomDistributionRecord {
    /// LIFT: the key at +8.
    pub key: u64,
    /// LIFT: the start value (a `short`) at +24. The lift calls it `type`.
    // ❓ The PDB name of the field at +24 is not in the lift.
    pub start: i16,
    /// LIFT: the 100 weights (`short`) at +26.
    // ❓ The PDB name of the field at +26 is not in the lift.
    pub weight: [i16; 100],
}

impl Default for RandomDistributionRecord {
    fn default() -> Self {
        Self {
            key: 0,
            start: 0,
            weight: [0; 100],
        }
    }
}

/// LIFT: the `Data::BotScoringDestination` record (table 28). Only the fields that the loader reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotScoringDestinationRecord {
    /// LIFT: the destination type (+8). 0 zone, 1 quest, 2 npc alias, 3 item alias.
    pub dest_type: i8,
    /// LIFT: the destination id (+12).
    pub dest_id: i32,
    /// LIFT: the destination alias (+16).
    pub dest_alias: Vec<u16>,
}

/// The seam of the 4 tables that `loadHiddenFieldFromBotScoringDestination` sets flags in. Each method finds
/// the record and sets the flag. It gives false when the record is not found.
pub trait BotScoringTargets {
    /// Zone table (`_loaderDefs[247]`), `Data::ZoneRecord::bot_scoring_zone_flag` (+0x500).
    fn set_zone_flag(&mut self, zone_id: u64) -> bool;
    /// `Quest::GetQuest(id)`, `Data::QuestQuest::bot_scoring_quest_flag` (+0x16A).
    fn set_quest_flag(&mut self, quest_id: u16) -> bool;
    /// Npc table (`_loaderDefs[154]`) found by alias, `Data::NpcRecord::bot_scoring_npc_flag` (+0x8B9).
    fn set_npc_flag_by_alias(&mut self, alias: &[u16]) -> bool;
    /// Item table (`_loaderDefs[114]`) found by alias, `Data::ItemRecord::bot_scoring_item_for_env_manipulate_flag`
    /// (+0x7C5).
    fn set_item_flag_by_alias(&mut self, alias: &[u16]) -> bool;
}

/// LIFT: the `Data::NewbieCareRecord` (table 151). Only the fields that the loader reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewbieCareRecord {
    /// LIFT: the key at +8. The id is the low byte.
    pub key: u64,
    /// LIFT: the alias at +16.
    pub alias: Vec<u16>,
    /// LIFT: the achievement register key at +24.
    pub achievement_register: u64,
}

/// PDB: `Data::AchievementRegisterRecordKillBossNpc` (table 4, size 0x40). Only the fields that the loader uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AchievementRegisterRecord {
    /// PDB: `DrEl::subtype`.
    pub subtype: i16,
    /// LIFT: `for_newbie_care` (+32).
    pub for_newbie_care: bool,
    /// LIFT: `newbiecare` (+40).
    pub newbiecare: u64,
    /// LIFT: `boss_npc` (+48).
    pub boss_npc: u64,
}

/// PDB: `Data::NpcRecord`. Only the fields that `loadHiddenFieldFromNewbieCare` uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewbieCareNpcRecord {
    /// PDB: `Data::NpcRecord::boss_npc` (+0x28).
    pub boss_npc: u64,
    /// PDB: `Data::NpcRecord::newbiecare` (+0x8C8).
    pub newbiecare: u64,
}

/// One grade of a fishing field record: 20 fish ids, their weights and the weight total.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FishGrade {
    /// LIFT: the fish ids (`unsigned __int64`).
    pub fish: [u64; FISH_GRADE_SLOTS],
    /// LIFT: the weight of each fish (`int`).
    pub weight: [i32; FISH_GRADE_SLOTS],
    /// LIFT: the weight total. The loader adds to it.
    pub total_weight: i32,
}

/// LIFT: the `Data::FishingFieldRecord` (table 90). The 5 grades are `ss`, `s`, `a`, `b` and `c`.
// ❓ The PDB names of the fields are not in the lift (offsets: id +8, alias +16, ids +24/+184/+344/+504/+664,
// weights +832/+912/+992/+1072/+1152, totals +1232/+1236/+1240/+1244/+1248).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FishingFieldRecord {
    /// LIFT: the fishing field id (a `short`, +8).
    pub id: i16,
    /// LIFT: the alias (+16).
    pub alias: Vec<u16>,
    /// LIFT: the grades `ss`, `s`, `a`, `b`, `c`.
    pub grades: [FishGrade; 5],
}

/// LIFT: the grade names of [`FishingFieldRecord::grades`] in the log texts.
const FISH_GRADE_NAMES: [&str; 5] = ["ss", "s", "a", "b", "c"];

/// LIFT: the `Data::ContentsResetRecord` (table 44). Only the fields that the loader reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentsResetRecord {
    /// LIFT: the key at +8.
    pub key: u64,
    /// LIFT: the contents type at +16 (the low word). 167 quest, 170 raid dungeon.
    pub contents_type: u16,
    /// LIFT: the value at +24. The quest id or the raid dungeon key.
    pub value: u64,
}

/// What the quest seam found for `loadHiddenFieldFromContentsReset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestContentsReset {
    /// `GetQuest` gave null.
    NoQuest,
    /// The quest has no record (`_questRecord` is null).
    NoRecord,
    /// The key is set.
    Set,
}

/// The seam of the 2 tables that `loadHiddenFieldFromContentsReset` sets keys in.
pub trait ContentsResetTargets {
    /// `Quest::GetQuest(quest_id)`. Sets `Data::QuestQuest` +0x170 (the contents reset key) of its record.
    fn set_quest_contents_reset_key(&mut self, quest_id: u16, key: u64) -> QuestContentsReset;
    /// Raid dungeon table (`_loaderDefs[170]`). Sets `Data::RaidDungeonRecord` +0x190 of the record. False when
    /// the record is not found.
    fn set_raid_dungeon_contents_reset_key(&mut self, raid_dungeon_key: u64, key: u64) -> bool;
}

/// LIFT: the low 16 bits of a value (a C++ cast to `unsigned short`).
pub(crate) fn low_word(value: u64) -> u16 {
    u16::try_from(value & 0xFFFF).unwrap_or(0)
}

pub(crate) fn wide_text(alias: &[u16]) -> String {
    String::from_utf16_lossy(alias)
}

/// LIFT: the shared prefix of the failure branches: count it, then write the data validation failure log.
pub(crate) fn data_validation_failure(dc: &mut DebugChecker, args: core::fmt::Arguments<'_>) {
    dc.data_validation_failure_count = dc.data_validation_failure_count.wrapping_add(1);
    write_data_validation_failure_log(args);
}

/// LIFT: the shared crash branch. It counts a crash. In the debug checker mode it writes the data validation
/// failure log. Else it writes the error log (`Log::Write`; `AlertSender::Write` has the same text and
/// `tracing` replaces it).
pub(crate) fn data_crash(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    dc.data_validation_crash_count = dc.data_validation_crash_count.wrapping_add(1);
    if dc.mode {
        write_data_validation_failure_log(format_args!("[data], == CRASH ==, [data], {body}"));
    } else {
        tracing::error!("== CRASH == [data], {body}");
    }
}

impl DataManager {
    /// PDB: `Data::DataManager::loadHiddenFieldFromBotScoringDestination` (GameDaemon 0x630ee0).
    ///
    /// Sets the bot scoring flag of the zone, quest, npc or item that each record names. A target that is not
    /// found logs a data validation failure and the loader gives the error bit.
    pub fn load_hidden_field_from_bot_scoring_destination(
        dc: &mut DebugChecker,
        records: &[BotScoringDestinationRecord],
        tables: &mut impl BotScoringTargets,
    ) -> u64 {
        let mut ok = true;
        for record in records {
            let dest_type = record.dest_type;
            let dest_id = record.dest_id;
            match dest_type {
                0 => {
                    // LIFT: the C++ widens the id as `unsigned int`.
                    if !tables.set_zone_flag(u64::from(dest_id.cast_unsigned())) {
                        data_validation_failure(
                            dc,
                            format_args!(
                                "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromBotScoringDestination, invalid zone id, dest-type:{dest_type}, dest-id:{dest_id}"
                            ),
                        );
                        ok = false;
                    }
                }
                1 => {
                    // LIFT: the C++ cuts the id to `unsigned short`.
                    if !tables.set_quest_flag(low_word(u64::from(dest_id.cast_unsigned()))) {
                        data_validation_failure(
                            dc,
                            format_args!(
                                "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromBotScoringDestination, invalid quest id, dest-type:{dest_type}, dest-id:{dest_id}"
                            ),
                        );
                        ok = false;
                    }
                }
                2 => {
                    if !tables.set_npc_flag_by_alias(&record.dest_alias) {
                        let alias = wide_text(&record.dest_alias);
                        data_validation_failure(
                            dc,
                            format_args!(
                                "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromBotScoringDestination, invalid npc alias, dest-type:{dest_type}, dest-alias:{alias}"
                            ),
                        );
                        ok = false;
                    }
                }
                3 if !tables.set_item_flag_by_alias(&record.dest_alias) => {
                    let alias = wide_text(&record.dest_alias);
                    data_validation_failure(
                        dc,
                        format_args!(
                            "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromBotScoringDestination, invalid item alias, dest-type:{dest_type}, dest-alias:{alias}"
                        ),
                    );
                    ok = false;
                }
                _ => {}
            }
        }
        if ok {
            0
        } else {
            load_error::BOT_SCORING_DESTINATION
        }
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromNewbieCare` (GameDaemon 0x631120).
    ///
    /// A newbie care record finds its achievement register. The register must be of subtype 1, have no newbie
    /// care yet and have `for_newbie_care`. The loader sets the register, the boss npc and `_newbieInfoFlag`.
    // LIFT: the C++ tests `reg->subtype != 1` again after the first test passed (log line 11532). That branch
    // cannot run. The port has no such branch.
    pub fn load_hidden_field_from_newbie_care(
        &mut self,
        dc: &mut DebugChecker,
        records: &[NewbieCareRecord],
        registers: &mut impl RecordTable<AchievementRegisterRecord>,
        npcs: &mut impl RecordTable<NewbieCareNpcRecord>,
    ) -> u64 {
        let mut ok = true;
        for record in records {
            let id = record.key.to_le_bytes()[0].cast_signed();
            let alias = wide_text(&record.alias);
            let found = registers
                .find_mut(record.achievement_register)
                .filter(|reg| reg.subtype == 1 && reg.newbiecare == 0 && reg.for_newbie_care);
            let Some(reg) = found else {
                data_validation_failure(
                    dc,
                    format_args!(
                        "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromNewbieCare, invalid achievementRegister, newbieCareDataId:{id}, newbieCareDataAlias:{alias}"
                    ),
                );
                ok = false;
                continue;
            };
            reg.newbiecare = record.key;
            let boss = npcs.find_mut(reg.boss_npc).filter(|npc| npc.boss_npc != 0);
            if let Some(npc) = boss {
                npc.newbiecare = record.key;
            } else {
                let subtype = reg.subtype;
                let boss_npc = reg.boss_npc.cast_signed();
                data_validation_failure(
                    dc,
                    format_args!(
                        "[data], == DATA VALIDATION FAILURE ==, loadHiddenFieldFromNewbieCare, invalid achievementRegister, newbieCareDataId:{id}, newbieCareDataAlias:{alias}, achievementRegisterSubtype:{subtype}, bossNpc:{boss_npc}"
                    ),
                );
                ok = false;
            }
            // LIFT: the shift count is the low byte. The x86 `shl` masks it to 6 bits, so does `wrapping_shl`.
            self.newbie_info_flag |= 1_i64.wrapping_shl(u32::from(record.key.to_le_bytes()[0]));
        }
        if ok { 0 } else { load_error::NEWBIE_CARE }
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromFishingField` (GameDaemon 0x631380).
    ///
    /// `fishing_config` is the `ContentsRuleConfig::Config` byte +0x789. With 0 the loader does nothing. For
    /// each grade it adds up the fish weights and checks them: a fish with weight 0 and a total above 100000 are
    /// crash errors.
    pub fn load_hidden_field_from_fishing_field(
        dc: &mut DebugChecker,
        fishing_config: bool,
        records: &mut [FishingFieldRecord],
    ) -> u64 {
        if !fishing_config {
            return 0;
        }
        let mut ok = true;
        for rec in records {
            let id = rec.id;
            let alias = wide_text(&rec.alias);
            for (index, (grade, name)) in rec.grades.iter_mut().zip(FISH_GRADE_NAMES).enumerate() {
                let mut n = 0;
                while grade.fish[n] != 0 {
                    if grade.weight[n] == 0 {
                        data_crash(
                            dc,
                            format_args!(
                                "loadHiddenFieldFromFishingField; invalid grade-{name}-fish-prob-weight, fishing-field-id:{id}, grade-{name}-fish-prob-weight-{}:{}",
                                n + 1,
                                grade.weight[n]
                            ),
                        );
                        ok = false;
                        break;
                    }
                    grade.total_weight = grade.total_weight.wrapping_add(grade.weight[n]);
                    n += 1;
                    if n >= FISH_GRADE_SLOTS {
                        break;
                    }
                }
                if grade.total_weight > FISH_TOTAL_WEIGHT_MAX {
                    // LIFT: the grade `ss` has no alias suffix.
                    let suffix = if index == 0 {
                        String::new()
                    } else {
                        format!(", FishingField-alias:{alias}")
                    };
                    data_crash(
                        dc,
                        format_args!(
                            "loadHiddenFieldFromFishingField; grade-{name}-fish-total-prob-weight exceeded max prob weight({FISH_TOTAL_WEIGHT_MAX}), fishing-field-id:{id}{suffix}"
                        ),
                    );
                    ok = false;
                }
            }
        }
        if ok { 0 } else { load_error::FISHING_FIELD }
    }

    /// PDB: `Data::DataManager::loadHiddenFieldFromContentsReset` (GameDaemon 0x632410).
    ///
    /// `contents_reset_config` is the `ContentsRuleConfig::Config` byte +0x7E1. With 0 the loader does nothing.
    /// A record of type 167 sets the key in a quest. A record of type 170 sets it in a raid dungeon. A target that
    /// is not found is a crash error.
    // BUG: the original does not skip the quest record check when `GetQuest` gives null. The lift skips it. The
    // port follows the lift.
    pub fn load_hidden_field_from_contents_reset(
        dc: &mut DebugChecker,
        contents_reset_config: bool,
        records: &[ContentsResetRecord],
        tables: &mut impl ContentsResetTargets,
    ) -> u64 {
        if !contents_reset_config {
            return 0;
        }
        let mut ok = true;
        for record in records {
            let key = record.key.cast_signed();
            match record.contents_type {
                167 => {
                    // LIFT: the C++ cuts the value to `unsigned short` for `GetQuest` and prints it as `short`.
                    let quest_id = low_word(record.value);
                    let printed = quest_id.cast_signed();
                    match tables.set_quest_contents_reset_key(quest_id, record.key) {
                        QuestContentsReset::Set => {}
                        QuestContentsReset::NoQuest => {
                            data_crash(
                                dc,
                                format_args!(
                                    "loadHiddenFieldFromContentsReset, invalid Quest data, key:{key}, questId:{printed}"
                                ),
                            );
                            ok = false;
                        }
                        QuestContentsReset::NoRecord => {
                            data_crash(
                                dc,
                                format_args!(
                                    "loadHiddenFieldFromContentsReset, invalid Quest record, quest record is null, key:{key}, questId:{printed}"
                                ),
                            );
                            ok = false;
                        }
                    }
                }
                170 if !tables.set_raid_dungeon_contents_reset_key(record.value, record.key) => {
                    let raid = u32::try_from(record.value & 0xFFFF_FFFF)
                        .unwrap_or(0)
                        .cast_signed();
                    data_crash(
                        dc,
                        format_args!(
                            "loadHiddenFieldFromContentsReset, invalid RaidDungeon record, key:{key}, raidDungeonId:{raid}"
                        ),
                    );
                    ok = false;
                }
                _ => {}
            }
        }
        if ok { 0 } else { load_error::CONTENTS_RESET }
    }

    /// PDB: `Data::DataManager::ConstructRandomDistributionAccumulated` (GameDaemon 0x633110).
    ///
    /// Builds the accumulated sums of each record of the random distribution table (`_loaderDefs[171]`). A null
    /// record (`None`) logs an error and gives false. A key that is in the map already keeps its first entry
    /// (`std::map::insert`).
    pub fn construct_random_distribution_accumulated(
        &mut self,
        records: &[Option<RandomDistributionRecord>],
    ) -> bool {
        for record in records {
            let Some(record) = record else {
                tracing::error!(
                    "[DataManager], ConstructRandomDistributionAccumulated, RandomDistributionRecordPtr is not valid"
                );
                return false;
            };
            let mut value = [0_i32; 101];
            value[0] = i32::from(record.start);
            for (i, weight) in record.weight.iter().enumerate() {
                value[i + 1] = value[i].wrapping_add(i32::from(*weight));
            }
            self.random_distribution_key_map
                .entry(record.key)
                .or_insert(RandomDistributionAccumulated { value });
        }
        true
    }

    /// PDB: `Data::DataManager::GetRandRangeByDistribution` (GameDaemon 0x6332b0).
    ///
    /// Draws a value in `0..=accumulated[100]` and finds its index in the accumulated sums with a binary search.
    /// It gives the index. The range count is always [`RANDOM_DISTRIBUTION_RANGE_COUNT`]. An unknown key logs an
    /// error and gives `None`. `random_value2(low, high)` is `randomValue2(int, int)` (GameDaemon 0x96bb0).
    pub fn get_rand_range_by_distribution(
        &self,
        rand_dist_key: u64,
        random_value2: impl FnOnce(i32, i32) -> i32,
    ) -> Option<i32> {
        let Some(accumulated) = self.random_distribution_key_map.get(&rand_dist_key) else {
            tracing::error!(
                "[random distribution], invalid RandomDistributionKey, randDistKey:{}",
                rand_dist_key.cast_signed()
            );
            return None;
        };
        let value = &accumulated.value;
        let target = random_value2(0, value[100]);
        let mut low: i32 = 0;
        let mut high: i32 = 100;
        loop {
            let mid = (high + low) / 2;
            // LIFT: the 2 guards cannot run (low and high stay in 0..=100). The C++ has them.
            let Ok(index) = usize::try_from(mid) else {
                tracing::error!("[DataManager], GetRandRangeByDistribution, selectedIndex is below 0.");
                return Some(0);
            };
            let Some(&at) = value.get(index) else {
                tracing::error!("[DataManager], GetRandRangeByDistribution, selectedIndex is exceed MAX.");
                return Some(100);
            };
            if at > target {
                high = mid - 1;
            } else {
                if at >= target {
                    return Some(mid);
                }
                low = mid + 1;
            }
            if low > high {
                return Some(mid);
            }
        }
    }

    /// PDB: `Data::DataManager::FindSkillChildren` (GameDaemon 0x633490).
    ///
    /// The child skill ids of a parent skill, at most [`SKILL_FIND_MAX`] in map order. The C++ gives true when
    /// there is one id or more. Here that is a non empty `Vec`.
    pub fn find_skill_children(&self, parent_skill_id: i32) -> Vec<i32> {
        self.skill_children_map
            .get(&parent_skill_id)
            .map(|children| children.iter().copied().take(SKILL_FIND_MAX).collect())
            .unwrap_or_default()
    }

    /// PDB: `Data::DataManager::FindSkill3Keys` (GameDaemon 0x6335b0).
    ///
    /// The skill3 keys of a skill3 id, at most [`SKILL_FIND_MAX`] in map order. A key that is not in the skill3
    /// table (`exists(SKILL3_LOADER_DEF, key)`) does not count. The C++ gives true when there is one key or
    /// more. Here that is a non empty `Vec`.
    pub fn find_skill3_keys(&self, skill3_id: i32, exists: impl Fn(usize, u64) -> bool) -> Vec<u64> {
        let mut keys = Vec::new();
        for &key in self.skill_variation_map.get(&skill3_id).into_iter().flatten() {
            if keys.len() >= SKILL_FIND_MAX {
                break;
            }
            if exists(SKILL3_LOADER_DEF, key) {
                keys.push(key);
            }
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[derive(Default)]
    struct Targets {
        zones: Vec<u64>,
        quests: Vec<u16>,
        npcs: Vec<Vec<u16>>,
        items: Vec<Vec<u16>>,
        missing: bool,
    }

    impl BotScoringTargets for Targets {
        fn set_zone_flag(&mut self, zone_id: u64) -> bool {
            self.zones.push(zone_id);
            !self.missing
        }
        fn set_quest_flag(&mut self, quest_id: u16) -> bool {
            self.quests.push(quest_id);
            !self.missing
        }
        fn set_npc_flag_by_alias(&mut self, alias: &[u16]) -> bool {
            self.npcs.push(alias.to_vec());
            !self.missing
        }
        fn set_item_flag_by_alias(&mut self, alias: &[u16]) -> bool {
            self.items.push(alias.to_vec());
            !self.missing
        }
    }

    fn dest(dest_type: i8, dest_id: i32, alias: &str) -> BotScoringDestinationRecord {
        BotScoringDestinationRecord {
            dest_type,
            dest_id,
            dest_alias: wide(alias),
        }
    }

    #[test]
    fn bot_scoring_destination_sets_each_target_type() {
        let mut dc = DebugChecker::default();
        let mut t = Targets::default();
        let records = [
            dest(0, -1, ""),
            dest(1, 0x1_0005, ""),
            dest(2, 0, "npc_a"),
            dest(3, 0, "item_b"),
            dest(9, 0, ""),
        ];
        assert_eq!(
            DataManager::load_hidden_field_from_bot_scoring_destination(&mut dc, &records, &mut t),
            0
        );
        assert_eq!(t.zones, vec![0xFFFF_FFFF]);
        assert_eq!(t.quests, vec![5]);
        assert_eq!(t.npcs, vec![wide("npc_a")]);
        assert_eq!(t.items, vec![wide("item_b")]);
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn bot_scoring_destination_counts_each_missing_target() {
        let mut dc = DebugChecker::default();
        let mut t = Targets {
            missing: true,
            ..Targets::default()
        };
        let records = [dest(0, 1, ""), dest(1, 2, ""), dest(2, 3, "n"), dest(3, 4, "i")];
        assert_eq!(
            DataManager::load_hidden_field_from_bot_scoring_destination(&mut dc, &records, &mut t),
            load_error::BOT_SCORING_DESTINATION
        );
        assert_eq!(dc.data_validation_failure_count, 4);
    }

    fn register(
        subtype: i16,
        for_newbie_care: bool,
        newbiecare: u64,
        boss_npc: u64,
    ) -> AchievementRegisterRecord {
        AchievementRegisterRecord {
            subtype,
            for_newbie_care,
            newbiecare,
            boss_npc,
        }
    }

    fn care(key: u64, register: u64) -> NewbieCareRecord {
        NewbieCareRecord {
            key,
            alias: wide("care"),
            achievement_register: register,
        }
    }

    #[test]
    fn newbie_care_links_register_and_boss_and_sets_the_flag() {
        let mut dm = DataManager::default();
        let mut dc = DebugChecker::default();
        let mut regs = BTreeMap::from([(7_u64, register(1, true, 0, 99))]);
        let mut npcs = BTreeMap::from([(
            99_u64,
            NewbieCareNpcRecord {
                boss_npc: 1,
                newbiecare: 0,
            },
        )]);
        let result = dm.load_hidden_field_from_newbie_care(&mut dc, &[care(3, 7)], &mut regs, &mut npcs);
        assert_eq!(result, 0);
        assert_eq!(regs[&7].newbiecare, 3);
        assert_eq!(npcs[&99].newbiecare, 3);
        assert_eq!(dm.newbie_info_flag, 1 << 3);
    }

    #[test]
    fn newbie_care_refuses_a_bad_register() {
        let mut dm = DataManager::default();
        let mut dc = DebugChecker::default();
        let mut npcs = BTreeMap::<u64, NewbieCareNpcRecord>::new();
        // No register, wrong subtype, newbiecare set already, `for_newbie_care` off.
        for reg in [
            None,
            Some(register(2, true, 0, 0)),
            Some(register(1, true, 5, 0)),
            Some(register(1, false, 0, 0)),
        ] {
            let mut regs = BTreeMap::new();
            if let Some(reg) = reg {
                regs.insert(7_u64, reg);
            }
            let before = dc.data_validation_failure_count;
            let result = dm.load_hidden_field_from_newbie_care(&mut dc, &[care(3, 7)], &mut regs, &mut npcs);
            assert_eq!(result, load_error::NEWBIE_CARE);
            assert_eq!(dc.data_validation_failure_count, before + 1);
        }
        assert_eq!(dm.newbie_info_flag, 0);
    }

    #[test]
    fn newbie_care_boss_not_found_still_sets_register_and_flag() {
        let mut dm = DataManager::default();
        let mut dc = DebugChecker::default();
        let mut regs = BTreeMap::from([(7_u64, register(1, true, 0, 99))]);
        // The npc exists but is not a boss.
        let mut npcs = BTreeMap::from([(99_u64, NewbieCareNpcRecord::default())]);
        let result = dm.load_hidden_field_from_newbie_care(&mut dc, &[care(4, 7)], &mut regs, &mut npcs);
        assert_eq!(result, load_error::NEWBIE_CARE);
        assert_eq!(regs[&7].newbiecare, 4);
        assert_eq!(npcs[&99].newbiecare, 0);
        assert_eq!(dm.newbie_info_flag, 1 << 4);
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    fn field(id: i16, ss: &[(u64, i32)], b: &[(u64, i32)]) -> FishingFieldRecord {
        let mut rec = FishingFieldRecord {
            id,
            alias: wide("pond"),
            ..FishingFieldRecord::default()
        };
        for (i, (fish, weight)) in ss.iter().enumerate() {
            rec.grades[0].fish[i] = *fish;
            rec.grades[0].weight[i] = *weight;
        }
        for (i, (fish, weight)) in b.iter().enumerate() {
            rec.grades[3].fish[i] = *fish;
            rec.grades[3].weight[i] = *weight;
        }
        rec
    }

    #[test]
    fn fishing_field_off_does_nothing() {
        let mut dc = DebugChecker::default();
        let mut recs = [field(1, &[(5, 10)], &[])];
        assert_eq!(
            DataManager::load_hidden_field_from_fishing_field(&mut dc, false, &mut recs),
            0
        );
        assert_eq!(recs[0].grades[0].total_weight, 0);
    }

    #[test]
    fn fishing_field_adds_the_weights_of_each_grade() {
        let mut dc = DebugChecker::default();
        let mut recs = [field(1, &[(5, 10), (6, 20)], &[(7, 3)])];
        assert_eq!(
            DataManager::load_hidden_field_from_fishing_field(&mut dc, true, &mut recs),
            0
        );
        assert_eq!(recs[0].grades[0].total_weight, 30);
        assert_eq!(recs[0].grades[3].total_weight, 3);
        assert_eq!(dc.data_validation_crash_count, 0);
    }

    #[test]
    fn fishing_field_zero_weight_is_a_crash_error_and_stops_the_grade() {
        let mut dc = DebugChecker::default();
        let mut recs = [field(1, &[(5, 10), (6, 0), (7, 50)], &[])];
        assert_eq!(
            DataManager::load_hidden_field_from_fishing_field(&mut dc, true, &mut recs),
            load_error::FISHING_FIELD
        );
        assert_eq!(recs[0].grades[0].total_weight, 10);
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn fishing_field_total_above_100000_is_a_crash_error_in_both_modes() {
        for mode in [false, true] {
            let mut dc = DebugChecker {
                mode,
                ..DebugChecker::default()
            };
            let mut recs = [field(1, &[], &[(5, 60_000), (6, 40_001)])];
            assert_eq!(
                DataManager::load_hidden_field_from_fishing_field(&mut dc, true, &mut recs),
                load_error::FISHING_FIELD
            );
            assert_eq!(dc.data_validation_crash_count, 1);
        }
        // 100000 is allowed.
        let mut dc = DebugChecker::default();
        let mut recs = [field(1, &[(5, 100_000)], &[])];
        assert_eq!(
            DataManager::load_hidden_field_from_fishing_field(&mut dc, true, &mut recs),
            0
        );
    }

    #[test]
    fn fishing_field_stops_at_20_fish() {
        let mut dc = DebugChecker::default();
        let mut rec = FishingFieldRecord::default();
        rec.grades[1].fish = [1; 20];
        rec.grades[1].weight = [2; 20];
        let mut recs = [rec];
        assert_eq!(
            DataManager::load_hidden_field_from_fishing_field(&mut dc, true, &mut recs),
            0
        );
        assert_eq!(recs[0].grades[1].total_weight, 40);
    }

    #[derive(Default)]
    struct Reset {
        quests: BTreeMap<u16, Option<u64>>,
        raids: BTreeMap<u64, u64>,
        raid_missing: bool,
    }

    impl ContentsResetTargets for Reset {
        fn set_quest_contents_reset_key(&mut self, quest_id: u16, key: u64) -> QuestContentsReset {
            match self.quests.get_mut(&quest_id) {
                None => QuestContentsReset::NoQuest,
                Some(slot) if slot.is_none() && key == u64::MAX => QuestContentsReset::NoRecord,
                Some(slot) => {
                    *slot = Some(key);
                    QuestContentsReset::Set
                }
            }
        }
        fn set_raid_dungeon_contents_reset_key(&mut self, raid_dungeon_key: u64, key: u64) -> bool {
            if self.raid_missing {
                return false;
            }
            self.raids.insert(raid_dungeon_key, key);
            true
        }
    }

    fn reset(key: u64, contents_type: u16, value: u64) -> ContentsResetRecord {
        ContentsResetRecord {
            key,
            contents_type,
            value,
        }
    }

    #[test]
    fn contents_reset_off_does_nothing() {
        let mut dc = DebugChecker::default();
        let mut t = Reset::default();
        assert_eq!(
            DataManager::load_hidden_field_from_contents_reset(&mut dc, false, &[reset(1, 167, 5)], &mut t),
            0
        );
        assert_eq!(dc.data_validation_crash_count, 0);
    }

    #[test]
    fn contents_reset_sets_quest_and_raid_keys() {
        let mut dc = DebugChecker::default();
        let mut t = Reset::default();
        t.quests.insert(5, None);
        let records = [reset(11, 167, 5), reset(12, 170, 77), reset(13, 1, 0)];
        assert_eq!(
            DataManager::load_hidden_field_from_contents_reset(&mut dc, true, &records, &mut t),
            0
        );
        assert_eq!(t.quests[&5], Some(11));
        assert_eq!(t.raids[&77], 12);
    }

    #[test]
    fn contents_reset_missing_quest_is_a_crash_error() {
        let mut dc = DebugChecker::default();
        let mut t = Reset::default();
        assert_eq!(
            DataManager::load_hidden_field_from_contents_reset(&mut dc, true, &[reset(1, 167, 5)], &mut t),
            load_error::CONTENTS_RESET
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn contents_reset_quest_without_record_is_a_crash_error() {
        let mut dc = DebugChecker {
            mode: true,
            ..DebugChecker::default()
        };
        let mut t = Reset::default();
        t.quests.insert(5, None);
        assert_eq!(
            DataManager::load_hidden_field_from_contents_reset(
                &mut dc,
                true,
                &[reset(u64::MAX, 167, 5)],
                &mut t
            ),
            load_error::CONTENTS_RESET
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn contents_reset_missing_raid_is_a_crash_error() {
        let mut dc = DebugChecker::default();
        let mut t = Reset {
            raid_missing: true,
            ..Reset::default()
        };
        assert_eq!(
            DataManager::load_hidden_field_from_contents_reset(&mut dc, true, &[reset(1, 170, 5)], &mut t),
            load_error::CONTENTS_RESET
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    fn distribution(key: u64, start: i16, weights: &[(usize, i16)]) -> RandomDistributionRecord {
        let mut rec = RandomDistributionRecord {
            key,
            start,
            ..RandomDistributionRecord::default()
        };
        for &(i, w) in weights {
            rec.weight[i] = w;
        }
        rec
    }

    #[test]
    fn random_distribution_accumulates_the_weights() {
        let mut dm = DataManager::default();
        let records = [Some(distribution(9, 2, &[(0, 10), (1, 5), (99, 1)]))];
        assert!(dm.construct_random_distribution_accumulated(&records));
        let value = &dm.random_distribution_key_map[&9].value;
        assert_eq!(value[0], 2);
        assert_eq!(value[1], 12);
        assert_eq!(value[2], 17);
        assert_eq!(value[99], 17);
        assert_eq!(value[100], 18);
    }

    #[test]
    fn random_distribution_null_record_fails_and_a_duplicate_key_keeps_the_first() {
        let mut dm = DataManager::default();
        assert!(!dm.construct_random_distribution_accumulated(&[None]));
        let records = [
            Some(distribution(9, 0, &[(0, 1)])),
            Some(distribution(9, 0, &[(0, 50)])),
        ];
        assert!(dm.construct_random_distribution_accumulated(&records));
        assert_eq!(dm.random_distribution_key_map[&9].value[1], 1);
    }

    #[test]
    fn rand_range_unknown_key_gives_none() {
        let dm = DataManager::default();
        assert_eq!(dm.get_rand_range_by_distribution(1, |_, _| 0), None);
    }

    #[test]
    fn rand_range_finds_the_index_of_the_drawn_value() {
        let mut dm = DataManager::default();
        let weights: Vec<(usize, i16)> = (0..100).map(|i| (i, 1)).collect();
        assert!(dm.construct_random_distribution_accumulated(&[Some(distribution(1, 0, &weights))]));
        let mut seen = None;
        assert_eq!(
            dm.get_rand_range_by_distribution(1, |low, high| {
                seen = Some((low, high));
                37
            }),
            Some(37)
        );
        assert_eq!(seen, Some((0, 100)));
        assert_eq!(dm.get_rand_range_by_distribution(1, |_, _| 0), Some(0));
        assert_eq!(dm.get_rand_range_by_distribution(1, |_, _| 100), Some(100));
        assert_eq!(RANDOM_DISTRIBUTION_RANGE_COUNT, 101);
    }

    #[test]
    fn rand_range_between_two_sums_gives_the_index_before_the_gap() {
        let mut dm = DataManager::default();
        // Sums: 0, 10, 10, 10, ... A draw of 5 lies below the first sum of 10.
        assert!(dm.construct_random_distribution_accumulated(&[Some(distribution(1, 0, &[(0, 10)]))]));
        assert_eq!(dm.get_rand_range_by_distribution(1, |_, _| 5), Some(1));
        // All weights 0: every sum is 0 and the first probe (index 50) matches a draw of 0.
        assert!(dm.construct_random_distribution_accumulated(&[Some(distribution(2, 0, &[]))]));
        assert_eq!(dm.get_rand_range_by_distribution(2, |_, _| 0), Some(50));
    }

    #[test]
    fn find_skill_children_gives_the_ids_in_order_and_at_most_32() {
        let mut dm = DataManager::default();
        assert!(dm.find_skill_children(1).is_empty());
        dm.skill_children_map.insert(1, vec![30, 10, 20]);
        assert_eq!(dm.find_skill_children(1), vec![30, 10, 20]);
        dm.skill_children_map.insert(2, (0..40).collect());
        assert_eq!(dm.find_skill_children(2), (0..32).collect::<Vec<i32>>());
    }

    #[test]
    fn find_skill3_keys_skips_keys_that_are_not_in_the_table() {
        let mut dm = DataManager::default();
        assert!(dm.find_skill3_keys(1, |_, _| true).is_empty());
        dm.skill_variation_map.insert(1, vec![5, 6, 7]);
        let keys = dm.find_skill3_keys(1, |table, key| {
            assert_eq!(table, SKILL3_LOADER_DEF);
            key != 6
        });
        assert_eq!(keys, vec![5, 7]);
        assert!(dm.find_skill3_keys(1, |_, _| false).is_empty());
        dm.skill_variation_map.insert(2, (0..40).collect());
        assert_eq!(dm.find_skill3_keys(2, |_, _| true).len(), 32);
    }
}
