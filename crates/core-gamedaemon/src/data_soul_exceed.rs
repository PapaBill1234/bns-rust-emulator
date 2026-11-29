//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the soul NPC skill tables and the exceed
//! level data.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`]. The members that the
//! functions write are in [`SoulNpcSkillState`] and [`ExceedLevelState`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::RawTables;
use crate::data_manager::DebugChecker;

/// The loader index of the soul NPC skill table.
const SOUL_NPC_SKILL_LOADER_DEF: usize = 217;
/// The loader index of the NPC brain parameters table.
const NPC_BRAIN_PARAMETERS_LOADER_DEF: usize = 152;

/// The number of soul NPC skill categories (1 to 4).
const SOUL_NPC_SKILL_CATEGORY_COUNT: usize = 4;
/// The most soul NPC skills in the table. PDB: the literal 0x78 in `loadSoulNpcSkill`.
const SOUL_NPC_SKILL_MAX: u64 = 0x78;
/// The least soul NPC skills in each category.
const SOUL_NPC_SKILL_CATEGORY_MIN: u64 = 4;

/// Members of `Data::DataManager` that the soul NPC skill functions use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoulNpcSkillState {
    /// PDB: `Data::DataManager::_enableSouNpcSkill` (+0x7410).
    pub enable_sou_npc_skill: bool,
    /// PDB: `Data::DataManager::_soulNpcSkills` (+0x7418). The skill ids of the categories 1 to 4 (index 0 is
    /// the category 1). PDB `Data::SoulNpcSkillCategoryData` has the skill array and its count (the `Vec` length).
    pub soul_npc_skills: [Vec<i8>; SOUL_NPC_SKILL_CATEGORY_COUNT],
}

/// PDB: `Data::DataManager::loadSoulNpcSkill` (GameDaemon 0x62c3e0).
///
/// Walks the soul NPC skill table (217). The category (+104, as a byte) must be 0 to 4. The table can be
/// empty (an error log, no failure, the feature stays off). It has at most 120 skills with a category, and each
/// category 1 to 4 has at least 4 skills. Then the loader keeps the skill ids (+8) of each category and turns
/// the feature on. Gives true, or false after a data validation failure.
pub fn load_soul_npc_skill(dc: &mut DebugChecker, tables: &RawTables, state: &mut SoulNpcSkillState) -> bool {
    let records = tables.snapshot(SOUL_NPC_SKILL_LOADER_DEF);
    let mut total = 0_u64;
    let mut counts = [0_u64; SOUL_NPC_SKILL_CATEGORY_COUNT + 1];
    for (_, rec) in &records {
        let category = rec.u8_at(104);
        if category > 4 {
            fail(
                dc,
                format_args!(
                    "[data], validate soulnpcskill, invalid soul-npc-skill-category({})",
                    rec.i8_at(104)
                ),
            );
            return false;
        }
        if category != 0 {
            total += 1;
            if let Some(count) = counts.get_mut(usize::from(category)) {
                *count += 1;
            }
        }
    }
    if total == 0 {
        tracing::error!("[data], validate soulnpcskill, not exist Soul Npc Skill Data file.");
        return true;
    }
    if total > SOUL_NPC_SKILL_MAX {
        fail(
            dc,
            format_args!("[data], validate soulnpcskill, out of max-id({SOUL_NPC_SKILL_MAX}), data({total})"),
        );
        return false;
    }
    for (category, &count) in counts.iter().enumerate().skip(1) {
        if count < SOUL_NPC_SKILL_CATEGORY_MIN {
            fail(
                dc,
                format_args!(
                    "[data], validate soulnpcskill, category({category})'s count({count}) less than {SOUL_NPC_SKILL_CATEGORY_MIN}"
                ),
            );
            return false;
        }
    }
    state.soul_npc_skills = Default::default();
    for (_, rec) in &records {
        let category = usize::from(rec.u8_at(104));
        if (1..=SOUL_NPC_SKILL_CATEGORY_COUNT).contains(&category)
            && let Some(list) = state.soul_npc_skills.get_mut(category - 1)
        {
            list.push(rec.i8_at(8));
        }
    }
    state.enable_sou_npc_skill = true;
    true
}

/// PDB: `Data::DataManager::getNextSoulNpcSkills` (GameDaemon 0x62c740).
///
/// Picks the next soul NPC skills of an NPC brain parameters record (table 152). The record has the category
/// of each of 4 slots (+880) and the wanted count of each category (+884, index 1 to 4). For each category
/// with a wanted count, `pickup(candidates, selected, count, wanted)` picks `wanted` skills from the skills of
/// the category (`randomInt8Pickup2`). They go to the slots of that category in order. The function does
/// nothing when the record needs no pick (+884 is 4) or the feature is off. Gives false when the record is
/// not in the table.
///
/// `pickup` gives true when it picked. The 4 bytes of `selected` start at 0 once for the 4 categories.
// ❓ `randomInt8Pickup2` (0x453920) has the body `LIFT_STUB` in the lift. The port has a seam for it.
// LIFT: the original copies the skills of the category to a temporary buffer before the call. The port passes
// a copy too (the callee may change its input).
// LIFT: `selected` is one buffer for the 4 categories (original behaviour).
pub fn get_next_soul_npc_skills(
    state: &SoulNpcSkillState,
    tables: &RawTables,
    npc_brain_param_key: u64,
    next_soul_npc_skills: &mut [i8; 4],
    pickup: &mut impl FnMut(&mut [i8], &mut [i8; 4], i32, i32) -> bool,
) -> bool {
    if !state.enable_sou_npc_skill {
        return true;
    }
    let Some(rec) = tables.find(NPC_BRAIN_PARAMETERS_LOADER_DEF, npc_brain_param_key) else {
        tracing::error!(
            "[data], getNextSoulNpcSkills, can not find npc brain parameters({})",
            npc_brain_param_key.cast_signed()
        );
        return false;
    };
    if rec.i8_at(884) == 4 {
        return true;
    }
    // The buffer is shared by the 4 categories: the original clears it once.
    let mut selected = [0_i8; 4];
    for category in 1..=SOUL_NPC_SKILL_CATEGORY_COUNT {
        let mut wanted = i32::from(rec.i8_at(884 + category));
        if wanted <= 0 {
            continue;
        }
        let mut candidates = state
            .soul_npc_skills
            .get(category - 1)
            .cloned()
            .unwrap_or_default();
        let count = i32::try_from(candidates.len()).unwrap_or(i32::MAX);
        if wanted > count || !pickup(&mut candidates, &mut selected, count, wanted) {
            wanted = 0;
        }
        let mut picked = 0_i32;
        let mut slot = 0_usize;
        // The original loop is a do-while with `wanted > 0` checked before it.
        while wanted > 0 && slot < 4 {
            if usize::try_from(rec.i8_at(880 + slot)).ok() == Some(category) {
                let src = usize::try_from(picked)
                    .ok()
                    .and_then(|i| selected.get(i))
                    .copied();
                if let (Some(dst), Some(src)) = (next_soul_npc_skills.get_mut(slot), src) {
                    *dst = src;
                }
                picked += 1;
            }
            slot += 1;
            if picked >= wanted {
                break;
            }
        }
    }
    true
}

/// One entry of `Data::ExceedLevelData`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExceedLevelData {
    /// PDB: `Data::ExceedLevelData::exceedLevel`.
    pub exceed_level: i8,
    /// PDB: `Data::ExceedLevelData::questId`.
    pub quest_id: u16,
    /// PDB: `Data::ExceedLevelData::nextExceedLevel`.
    pub next_exceed_level: i8,
}

/// The most entries in the exceed level list. PDB: the literal 70 in `AddExceedLevelData`.
pub const EXCEED_LEVEL_DATA_MAX: usize = 70;

/// Members of `Data::DataManager` that `AddExceedLevelData` uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExceedLevelState {
    /// PDB: `Data::DataManager::_exceedLevelDataList` (+0x6420) with `_exceedLevelDataListCount` (+0x6428).
    /// `None` is a null list (the loader did not allocate it).
    pub exceed_level_data_list: Option<Vec<ExceedLevelData>>,
    /// PDB: `Data::DataManager::_exceedLevelFirstLevel` (+0x642C).
    pub exceed_level_first_level: i32,
}

/// What `AddExceedLevelData` reads and writes outside the `DataManager`.
// ❓ `Quest`, `QuestTableImpl` and the level table (`_levelDataTable`) are not in `core-gamedaemon` yet.
// The port has a seam for them.
pub trait ExceedLevelSeams {
    /// PDB: `QuestTableImpl::GetQuest` (GameDaemon 0x6f86a0). True when the quest exists.
    fn has_quest(&self, quest_id: u16) -> bool;

    /// The high byte of the sub-type of the entry 60 of the quest record: the original writes the next level
    /// there for the quest that `has_quest` found.
    // LIFT: no PDB name for the field (`_questRecord[60].subtype`, high byte).
    fn set_quest_next_exceed_level(&mut self, quest_id: u16, next_level: i8);

    /// PDB: `GameDaemon::GetRuleConfig()->_pcLevelMax`.
    fn pc_level_max(&self) -> i32;

    /// PDB: `Data::DataManager::_levelDataTable` entry of the level. `None`: no record. `Some(value)`: the
    /// record exists and `value` is the 8 bytes at +160 of the record (0 for a level that is not the max).
    // LIFT: no PDB name for the field at +160.
    fn level_record(&self, level: i8) -> Option<u64>;
}

/// PDB: `Data::DataManager::AddExceedLevelData` (GameDaemon 0x62be90).
///
/// Adds one entry to the exceed level list. It fails when the list is null, the quest does not exist, the list
/// is full (70), the next level has no record, or the next level is not the max level. A next level above the
/// max level gives true and adds nothing. After an add, an entry before it with a wrong next level is fixed
/// and gives false (a data validation failure).
pub fn add_exceed_level_data(
    dc: &mut DebugChecker,
    state: &mut ExceedLevelState,
    seams: &mut impl ExceedLevelSeams,
    exceed_level: i8,
    quest_id: u16,
    next_level: i8,
) -> bool {
    let Some(list) = state.exceed_level_data_list.as_mut() else {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, system error, list null, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}"
            ),
        );
        return false;
    };
    if !seams.has_quest(quest_id) {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, invalid quest, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}"
            ),
        );
        return false;
    }
    let count = list.len();
    let pc_level_max = seams.pc_level_max();
    if count >= EXCEED_LEVEL_DATA_MAX {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, full, count:{count}, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}"
            ),
        );
        return false;
    }
    if i32::from(next_level) > pc_level_max {
        return true;
    }
    // The inlined `GetLevelData`: a level outside 1 to 70 is an error log and no record.
    let record = if next_level.cast_unsigned().wrapping_sub(1) > 0x45 {
        tracing::error!("[datamanager], GetLevelData, invalid level, level:{next_level}");
        None
    } else {
        seams.level_record(next_level)
    };
    let Some(field_160) = record else {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, invalid next level data, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}"
            ),
        );
        return false;
    };
    if i32::from(next_level) < pc_level_max && field_160 == 0 {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, next level is not max, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}"
            ),
        );
        return false;
    }
    let mut result = true;
    seams.set_quest_next_exceed_level(quest_id, next_level);
    if let Some(prev) = list.last_mut()
        && prev.next_exceed_level != exceed_level
    {
        fail(
            dc,
            format_args!(
                "AddExceedLevelData, invalid prev nextLevel, level:{exceed_level}, quest:{quest_id}, nextLevel:{next_level}, prev-level:{}, prev-quest:{}, prev-nextLevel:{}",
                prev.exceed_level, prev.quest_id, prev.next_exceed_level
            ),
        );
        prev.next_exceed_level = exceed_level;
        result = false;
    }
    list.push(ExceedLevelData {
        exceed_level,
        quest_id,
        next_exceed_level: next_level,
    });
    tracing::debug!(
        "ExceedLevelData, exceedLevel:{exceed_level}, questId:{quest_id}, nextExceedLevel:{next_level}"
    );
    if state.exceed_level_first_level == 0 || i32::from(exceed_level) < state.exceed_level_first_level {
        state.exceed_level_first_level = i32::from(exceed_level);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    fn skill_tables(rows: &[(u8, i8)]) -> RawTables {
        let mut t = RawTables::default();
        let table = rows
            .iter()
            .enumerate()
            .map(|(i, &(category, skill))| {
                let mut r = RawRecord::zeroed(112);
                r.set_u8_at(104, category);
                r.set_i8_at(8, skill);
                (i as u64 + 1, r)
            })
            .collect();
        t.insert(SOUL_NPC_SKILL_LOADER_DEF, table);
        t
    }

    fn full_rows() -> Vec<(u8, i8)> {
        (1..=4_u8)
            .flat_map(|c| (0..4_i8).map(move |k| (c, i8::try_from(c).unwrap_or(0) * 10 + k)))
            .collect()
    }

    #[test]
    fn soul_npc_skill_loads_the_four_categories() {
        let mut dc = DebugChecker::default();
        let mut state = SoulNpcSkillState::default();
        assert!(load_soul_npc_skill(
            &mut dc,
            &skill_tables(&full_rows()),
            &mut state
        ));
        assert!(state.enable_sou_npc_skill);
        assert_eq!(state.soul_npc_skills[0], vec![10, 11, 12, 13]);
        assert_eq!(state.soul_npc_skills[3], vec![40, 41, 42, 43]);
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn soul_npc_skill_empty_table_is_not_a_failure() {
        let mut dc = DebugChecker::default();
        let mut state = SoulNpcSkillState::default();
        assert!(load_soul_npc_skill(&mut dc, &skill_tables(&[(0, 5)]), &mut state));
        assert!(!state.enable_sou_npc_skill);
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn soul_npc_skill_fails_on_a_bad_category_a_small_category_and_a_big_table() {
        let mut dc = DebugChecker::default();
        let mut state = SoulNpcSkillState::default();
        assert!(!load_soul_npc_skill(
            &mut dc,
            &skill_tables(&[(5, 1)]),
            &mut state
        ));
        let mut rows = full_rows();
        rows.pop();
        assert!(!load_soul_npc_skill(&mut dc, &skill_tables(&rows), &mut state));
        let big: Vec<(u8, i8)> = (0..121).map(|i| (1 + (i % 4) as u8, 1)).collect();
        assert!(!load_soul_npc_skill(&mut dc, &skill_tables(&big), &mut state));
        assert_eq!(dc.data_validation_failure_count, 3);
        assert!(!state.enable_sou_npc_skill);
    }

    fn brain_tables(slots: [i8; 4], wanted: [i8; 5]) -> RawTables {
        let mut r = RawRecord::zeroed(0x380);
        for (i, s) in slots.iter().enumerate() {
            r.set_i8_at(880 + i, *s);
        }
        for (i, w) in wanted.iter().enumerate() {
            r.set_i8_at(884 + i, *w);
        }
        let mut t = RawTables::default();
        t.insert(
            NPC_BRAIN_PARAMETERS_LOADER_DEF,
            [(7_u64, r)].into_iter().collect(),
        );
        t
    }

    fn enabled_state() -> SoulNpcSkillState {
        let mut state = SoulNpcSkillState::default();
        let mut dc = DebugChecker::default();
        assert!(load_soul_npc_skill(
            &mut dc,
            &skill_tables(&full_rows()),
            &mut state
        ));
        state
    }

    #[test]
    fn next_soul_npc_skills_fills_the_slots_of_a_category() {
        let state = enabled_state();
        // Slot 0 and 2 are category 1 and 2. Category 1 wants 1 skill, category 2 wants 1 skill.
        let tables = brain_tables([1, 3, 2, 3], [0, 1, 1, 0, 0]);
        let mut out = [0_i8; 4];
        let mut calls = Vec::new();
        let mut pickup = |cand: &mut [i8], sel: &mut [i8; 4], count: i32, wanted: i32| {
            calls.push((count, wanted));
            sel[0] = cand[1];
            true
        };
        assert!(get_next_soul_npc_skills(
            &state,
            &tables,
            7,
            &mut out,
            &mut pickup
        ));
        assert_eq!(out, [11, 0, 21, 0]);
        assert_eq!(calls, vec![(4, 1), (4, 1)]);
    }

    #[test]
    fn next_soul_npc_skills_edge_cases() {
        let off = SoulNpcSkillState::default();
        let mut out = [9_i8; 4];
        let mut pickup = |_: &mut [i8], _: &mut [i8; 4], _: i32, _: i32| false;
        assert!(get_next_soul_npc_skills(
            &off,
            &RawTables::default(),
            7,
            &mut out,
            &mut pickup
        ));
        let state = enabled_state();
        assert!(!get_next_soul_npc_skills(
            &state,
            &RawTables::default(),
            7,
            &mut out,
            &mut pickup
        ));
        // A count of 4 in +884 means no pick. A failed pickup writes nothing.
        let none = brain_tables([1, 1, 1, 1], [4, 1, 1, 1, 1]);
        assert!(get_next_soul_npc_skills(&state, &none, 7, &mut out, &mut pickup));
        let failed = brain_tables([1, 1, 1, 1], [0, 2, 0, 0, 0]);
        assert!(get_next_soul_npc_skills(
            &state,
            &failed,
            7,
            &mut out,
            &mut pickup
        ));
        assert_eq!(out, [9; 4]);
    }

    struct Seams {
        quests: Vec<u16>,
        pc_level_max: i32,
        levels: Vec<(i8, u64)>,
        written: Vec<(u16, i8)>,
    }

    impl ExceedLevelSeams for Seams {
        fn has_quest(&self, quest_id: u16) -> bool {
            self.quests.contains(&quest_id)
        }
        fn set_quest_next_exceed_level(&mut self, quest_id: u16, next_level: i8) {
            self.written.push((quest_id, next_level));
        }
        fn pc_level_max(&self) -> i32 {
            self.pc_level_max
        }
        fn level_record(&self, level: i8) -> Option<u64> {
            self.levels.iter().find(|(l, _)| *l == level).map(|(_, v)| *v)
        }
    }

    fn seams() -> Seams {
        Seams {
            quests: vec![100, 101],
            pc_level_max: 60,
            levels: vec![(50, 1), (55, 0), (60, 0)],
            written: Vec::new(),
        }
    }

    fn list_state() -> ExceedLevelState {
        ExceedLevelState {
            exceed_level_data_list: Some(Vec::new()),
            exceed_level_first_level: 0,
        }
    }

    #[test]
    fn exceed_level_adds_and_tracks_the_first_level() {
        let mut dc = DebugChecker::default();
        let mut state = list_state();
        let mut s = seams();
        assert!(add_exceed_level_data(&mut dc, &mut state, &mut s, 52, 100, 50));
        assert!(add_exceed_level_data(&mut dc, &mut state, &mut s, 50, 101, 60));
        let list = state.exceed_level_data_list.as_ref().map(Vec::len);
        assert_eq!(list, Some(2));
        assert_eq!(state.exceed_level_first_level, 50);
        assert_eq!(s.written, vec![(100, 50), (101, 60)]);
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn exceed_level_fixes_a_wrong_previous_next_level() {
        let mut dc = DebugChecker::default();
        let mut state = list_state();
        let mut s = seams();
        assert!(add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 50));
        // The next entry must start at 50. It starts at 51: the previous entry is fixed.
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 51, 101, 60));
        let list = state.exceed_level_data_list.unwrap_or_default();
        assert_eq!(list.first().map(|e| e.next_exceed_level), Some(51));
        assert_eq!(list.len(), 2);
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    #[test]
    fn exceed_level_rejects_bad_input() {
        let mut dc = DebugChecker::default();
        let mut s = seams();
        let mut null = ExceedLevelState::default();
        assert!(!add_exceed_level_data(&mut dc, &mut null, &mut s, 40, 100, 50));
        let mut state = list_state();
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 999, 50));
        // The next level has no record.
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 51));
        // The next level 55 is below the max and its +160 is 0.
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 55));
        // A level outside 1 to 70 has no record.
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 0));
        assert_eq!(dc.data_validation_failure_count, 5);
        // A level above the pc max level gives true and adds nothing.
        assert!(add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 61));
        assert_eq!(state.exceed_level_data_list.as_ref().map(Vec::len), Some(0));
        assert!(s.written.is_empty());
    }

    #[test]
    fn exceed_level_list_is_full_at_70() {
        let mut dc = DebugChecker::default();
        let mut s = seams();
        let mut state = ExceedLevelState {
            exceed_level_data_list: Some(vec![ExceedLevelData::default(); EXCEED_LEVEL_DATA_MAX]),
            exceed_level_first_level: 0,
        };
        assert!(!add_exceed_level_data(&mut dc, &mut state, &mut s, 40, 100, 50));
        assert_eq!(dc.data_validation_failure_count, 1);
    }
}
