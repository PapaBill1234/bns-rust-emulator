//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): the loaders of the fishing paste, the
//! badge set item, the badge synthesis cost and recipe, the item fusion, and the badge synthesis result packet.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`]. The loaders write
//! some members of the `Data::DataManager` object. The port keeps them in [`BadgeFusionState`].

use proto::field::FieldSink;
use proto::fragment::FragmentPacket;
use proto::game_client::{GameClientDialect, GameEncodeError, GameFragmentKind};

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, dm_crash};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the fishing paste table.
const FISHING_PASTE_LOADER_DEF: usize = 91;
/// The loader index of the badge set item table.
const BADGE_SET_ITEM_LOADER_DEF: usize = 10;
/// The loader index of the badge synthesis cost table.
const BADGE_SYNTHESIS_COST_LOADER_DEF: usize = 11;
/// The loader index of the badge synthesis recipe table.
const BADGE_SYNTHESIS_RECIPE_LOADER_DEF: usize = 12;
/// The loader index of the item fusion table.
const ITEM_FUSION_LOADER_DEF: usize = 117;

/// The `max` of the `score` attribute of `Data::BadgeSynthesisCostRecordAttrDefs`,
/// `Data::BadgeSynthesisRecipeRecordAttrDefs` and `Data::ItemFusionRecordAttrDefs`.
// ❓ The table attribute data is not in the lift. The lift has the placeholder 0x7FFF for the 3 tables. The C++
// loop variable is a `short`, so the real max must be below 0x7FFF (else the original loops for ever).
pub const SCORE_MAX: i16 = 0x7FFF;

/// The size of `Data::DataManager::_maxItemFusionScores` (the C++ allocates 160 bytes, 40 `int`).
const MAX_ITEM_FUSION_SCORE_COUNT: usize = 40;

/// Members of `Data::DataManager` that the loaders of this file write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadgeFusionState {
    /// PDB: `Data::DataManager::_badgeSetItemScoreUnitSize` (+0xD5A0).
    pub badge_set_item_score_unit_size: i32,
    /// PDB: `Data::DataManager::_badgeSynthesisScoreUnitSize` (+0xD5A4).
    pub badge_synthesis_score_unit_size: i32,
    /// PDB: `Data::DataManager::_maxBadge1SynthesisScore` (+0xD6A0).
    pub max_badge1_synthesis_score: i32,
    /// PDB: `Data::DataManager::_maxBadge2SynthesisScore` (+0xD6A4).
    pub max_badge2_synthesis_score: i32,
    /// PDB: `Data::DataManager::_maxBadge3SynthesisScore` (+0xD6A8).
    pub max_badge3_synthesis_score: i32,
    /// PDB: `Data::DataManager::_itemFusionScoreUnitSize` (+0xD6D8).
    pub item_fusion_score_unit_size: i32,
    /// PDB: `Data::DataManager::_maxItemFusionScores` (+0xD6E0). 40 entries, one for each fusion category.
    pub max_item_fusion_scores: Vec<i32>,
}

impl Default for BadgeFusionState {
    fn default() -> Self {
        Self {
            badge_set_item_score_unit_size: 0,
            badge_synthesis_score_unit_size: 0,
            max_badge1_synthesis_score: 0,
            max_badge2_synthesis_score: 0,
            max_badge3_synthesis_score: 0,
            item_fusion_score_unit_size: 0,
            max_item_fusion_scores: vec![0; MAX_ITEM_FUSION_SCORE_COUNT],
        }
    }
}

/// The difference of two scores, as the C++ `abs(a - b)` computes it.
fn score_distance(a: i32, b: i32) -> i32 {
    a.wrapping_sub(b).wrapping_abs()
}

/// PDB: `Data::DataManager::loadHiddenFieldFromFishingPaste` (GameDaemon 0x63df10).
///
/// Walks the fishing paste table (91). Each paste names an item (table 114). The item must be a grocery
/// (sub-type 2) of the grocery type 15 and must have no paste yet. The loader writes the paste key (8 bytes at
/// +8 of the paste) to the item (+2464). Gives 0 or 0x4000.
///
/// `enable_fish_system` is `ContentsRuleConfig::_enableFishSystem`. When it is false, the loader does nothing.
// LIFT: the lift reads the rule config at offset 0x789 (PDB `ContentsRuleConfig::_enableFishSystem`).
// ❓ The `item-alias:%d` argument is the low 32 bits of the alias text pointer in the original. The port writes
// the alias text.
pub fn load_hidden_field_from_fishing_paste(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    enable_fish_system: bool,
) -> u64 {
    if !enable_fish_system {
        return 0;
    }
    let mut ok = true;
    for (_, paste) in tables.snapshot(FISHING_PASTE_LOADER_DEF) {
        let paste_id = i32::from(paste.i16_at(8));
        let Some(item) = tables.find_mut(ITEM_LOADER_DEF, paste.u64_at(24)) else {
            dm_crash(
                dc,
                format_args!("[fishing-paste data], cannot find item, fishing-paste-id:{paste_id}"),
            );
            ok = false;
            continue;
        };
        let alias = wide_text(item.alias());
        if item.subtype() != 2 {
            dm_crash(
                dc,
                format_args!(
                    "[fishing-paste data], item sub-type is not grocery, fishing-paste-id:{paste_id}, item-alias:{alias}, item-sub-type:{}",
                    item.subtype()
                ),
            );
            ok = false;
        } else if item.i8_at(2000) != 15 {
            dm_crash(
                dc,
                format_args!(
                    "[fishing-paste data], item grocery-type is not fishing paste, fishing-paste-id:{paste_id}, item-alias:{alias}, item-grocery-type:{}",
                    item.i8_at(2000)
                ),
            );
            ok = false;
        } else if item.u64_at(2464) != 0 {
            dm_crash(
                dc,
                format_args!(
                    "[fishing-paste data], duplicate item, fishing-paste-id:{paste_id}, item-alias:{alias}"
                ),
            );
            ok = false;
        } else {
            item.set_u64_at(2464, paste.u64_at(8));
        }
    }
    if ok { 0 } else { 0x4000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromBadgeSetItem` (GameDaemon 0x63e470).
///
/// Walks the badge set item table (10). The first score (+8) is the score unit. Each next record must have a
/// score that is one unit from the score of the record before it. A record that fails is not the "before"
/// record for the next one. Gives 0 or 256.
pub fn load_hidden_field_from_badge_set_item(
    dc: &mut DebugChecker,
    tables: &RawTables,
    state: &mut BadgeFusionState,
) -> u64 {
    let mut ok = true;
    let mut prev: Option<RawRecord> = None;
    for (_, rec) in tables.snapshot(BADGE_SET_ITEM_LOADER_DEF) {
        if state.badge_set_item_score_unit_size == 0 {
            state.badge_set_item_score_unit_size = rec.i32_at(8);
        }
        let score = rec.i32_at(8);
        let unit = state.badge_set_item_score_unit_size;
        match &prev {
            Some(before) if unit != score_distance(score, before.i32_at(8)) => {
                fail(
                    dc,
                    format_args!(
                        "[data], validate badge set item, invalid unit of score, alias:{}, score:{score}, prev-data-score:{}, unit:{unit}",
                        wide_text(rec.alias()),
                        before.i32_at(8)
                    ),
                );
                ok = false;
            }
            _ => prev = Some(rec),
        }
    }
    if ok { 0 } else { 256 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromBadgeSynthesisCost` (GameDaemon 0x63e5d0).
///
/// Walks the scores 1 to [`SCORE_MAX`] and finds the cost record (table 11, key = score). The first score
/// (+8) is the score unit. Each next record must be one unit from the record before it. Gives 0 or 512.
pub fn load_hidden_field_from_badge_synthesis_cost(
    dc: &mut DebugChecker,
    tables: &RawTables,
    state: &mut BadgeFusionState,
) -> u64 {
    let mut ok = true;
    let mut prev: Option<&RawRecord> = None;
    for score in 1..=SCORE_MAX {
        let key = u64::from(score.cast_unsigned());
        let Some(rec) = tables.find(BADGE_SYNTHESIS_COST_LOADER_DEF, key) else {
            continue;
        };
        if state.badge_synthesis_score_unit_size == 0 {
            state.badge_synthesis_score_unit_size = rec.i32_at(8);
        }
        if let Some(before) = prev {
            let unit = state.badge_synthesis_score_unit_size;
            if unit != score_distance(rec.i32_at(8), before.i32_at(8)) {
                fail(
                    dc,
                    format_args!(
                        "BadgeSynthesisCost, invalid unit of score, alias:{}, score:{}, prev-data-score:{}, unit:{unit}",
                        wide_text(rec.alias()),
                        rec.i32_at(8),
                        before.i32_at(8)
                    ),
                );
                ok = false;
            }
        }
        prev = Some(rec);
    }
    if ok { 0 } else { 512 }
}

/// The result item count of a badge synthesis recipe and of an item fusion record.
const RESULT_ITEM_COUNT: usize = 80;

/// PDB: `Data::DataManager::loadHiddenFieldFromBadgeSynthesisRecipe` (GameDaemon 0x63e720).
///
/// For each badge category 45 to 47 and each score 1 to [`SCORE_MAX`], finds the recipe (table 12). The key
/// has the category in byte 0 and the score in bytes 2 and 3. The loader checks the score unit (+12), keeps
/// the highest score of the category, then sums the result item rates (+664) in the total (+824) and in the
/// rate of the item grade (+828, 4 bytes for each grade 1 to 8). The total must be 10000. Gives 0 or 1024.
///
/// `check_item_cond_type(item, category)` is `Inventory::CheckItemCondType`. A false result is a crash.
// ❓ `Inventory::CheckItemCondType` has no Rust item yet. The port has a seam for it.
// ❓ The lift guesses the text of the grade failure (the original format string is not in the cache).
// BUG: the original zeroes only the total (+824), not the 8 grade rates (+828). A second call adds to the old
// rates. The port keeps this. A grade below 1 writes before +828 (into the total or the fields before it): the
// port keeps this too, and writes nothing when the offset is outside the record.
pub fn load_hidden_field_from_badge_synthesis_recipe(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut BadgeFusionState,
    check_item_cond_type: &impl Fn(&RawRecord, i8) -> bool,
) -> u64 {
    let mut ok = true;
    for category in 45_i8..=47 {
        let mut prev: Option<RawRecord> = None;
        for score in 1..=SCORE_MAX {
            let key = u64::from(category.cast_unsigned()) | (u64::from(score.cast_unsigned()) << 16);
            let Some(mut rec) = tables.find(BADGE_SYNTHESIS_RECIPE_LOADER_DEF, key).cloned() else {
                continue;
            };
            if state.badge_synthesis_score_unit_size == 0 {
                state.badge_synthesis_score_unit_size = rec.i32_at(12);
            }
            let unit = state.badge_synthesis_score_unit_size;
            let name = wide_text(rec.alias());
            let rec_category = rec.i8_at(8);
            let rec_score = rec.i32_at(12);
            if let Some(before) = &prev
                && before.i8_at(8) == rec_category
                && unit != score_distance(rec_score, before.i32_at(12))
            {
                fail(
                    dc,
                    format_args!(
                        "BadgeSynthesisRecipe, invalid unit of score, alias:{name}, category:{rec_category}, score:{rec_score}, prev-data-score:{}, unit:{unit}",
                        before.i32_at(12)
                    ),
                );
                ok = false;
            }
            prev = Some(rec.clone());
            match category {
                45 => state.max_badge1_synthesis_score = rec_score,
                46 => state.max_badge2_synthesis_score = rec_score,
                _ => state.max_badge3_synthesis_score = rec_score,
            }
            rec.set_i32_at(824, 0);
            for n in 0..RESULT_ITEM_COUNT {
                let result_key = rec.u64_at(24 + 8 * n);
                let Some(item) = tables.find(ITEM_LOADER_DEF, result_key) else {
                    continue;
                };
                if !check_item_cond_type(item, rec_category) {
                    dm_crash(
                        dc,
                        format_args!(
                            "[data], badge synthesis recipe, invalid result item condition type , alias:{name}, category:{rec_category}, score:{rec_score}, result-item-key:{result_key:x}"
                        ),
                    );
                }
                let rate = i32::from(rec.i16_at(664 + 2 * n));
                rec.set_i32_at(824, rec.i32_at(824).wrapping_add(rate));
                let grade = item.i8_at(136);
                if grade > 8 {
                    fail(
                        dc,
                        format_args!(
                            "badge synthesis recipe, invalid result item grade, alias:{name}, category:{rec_category}, score:{rec_score}, max-grade:8, grade:{grade}"
                        ),
                    );
                    ok = false;
                } else if let Ok(off) = usize::try_from(4 * (i32::from(grade) - 1) + 828) {
                    rec.set_i32_at(off, rec.i32_at(off).wrapping_add(rate));
                }
            }
            if rec.i32_at(824) != 10000 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], badge synthesis recipe, invalid result item total rate, alias:{name}, total-result-item-rate:{}",
                        rec.i32_at(824)
                    ),
                );
            }
            tables.put(BADGE_SYNTHESIS_RECIPE_LOADER_DEF, key, rec);
        }
    }
    if ok { 0 } else { 1024 }
}

/// PDB: `Data::DataManager::makeBadgeSynthesisResultDataPacket` (GameDaemon 0x63eb40).
///
/// Builds the fragment packet with the format `hiCciCci;;`: a repeat block of the recipes (table 12). Each
/// recipe gives its category (`c`), its score (`i`) and a repeat block of the 8 grade rates (`c` grade, `i`
/// rate, from +828). The packet command comes from the dialect. The original builds the packet once and keeps
/// it in `_badgeSynthesisResultDataPacket`. The caller keeps `packet` the same way.
///
/// # Errors
///
/// [`GameEncodeError::NoFragmentPath`] when the client build has no command for the packet (the 167 build).
/// [`GameEncodeError::Wire`] when a field does not fit.
// ❓ The original ends with `Packet::Encrypt` with the broadcast crypt of the game daemon (+0xC08). The port
// leaves the encryption to the send side (the net layer).
pub fn make_badge_synthesis_result_data_packet(
    dialect: &dyn GameClientDialect,
    tables: &RawTables,
    packet: &mut FragmentPacket,
) -> Result<(), GameEncodeError> {
    let cmd = dialect.fragment_command(GameFragmentKind::BadgeSynthesisResultData)?;
    packet.reset(cmd);
    packet.allocate();
    packet.start_repeat()?;
    for (_, rec) in tables.snapshot(BADGE_SYNTHESIS_RECIPE_LOADER_DEF) {
        packet.reserve(5);
        packet.field(&rec.i8_at(8))?;
        packet.field(&rec.i32_at(12))?;
        packet.start_repeat()?;
        for grade in 1_u8..=8 {
            packet.reserve(5);
            packet.field(&grade.cast_signed())?;
            packet.field(&rec.i32_at(828 + 4 * usize::from(grade - 1)))?;
            packet.inc_repeat_count()?;
        }
        packet.pop_repeat_count()?;
        packet.inc_repeat_count()?;
    }
    packet.pop_repeat_count()?;
    Ok(())
}

/// PDB: `Data::DataManager::loadHiddenFieldFromItemFusion` (GameDaemon 0x63f9b0).
///
/// For each fusion category 1 to 39 and each score 1 to [`SCORE_MAX`], finds the record (table 117). The key
/// has the category in the low 16 bits and the score in the high 32 bits. The loader checks the score unit
/// (+12), keeps the highest score of the category, and sums the rates (+672) of the result items (+32) that
/// are in the item table (114) in the total (+832). Gives 0 or 0x400000.
pub fn load_hidden_field_from_item_fusion(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut BadgeFusionState,
) -> u64 {
    let mut ok = true;
    for category in 1_i16..40 {
        let mut prev: Option<RawRecord> = None;
        for score in 1..=SCORE_MAX {
            let key =
                u64::from(category.cast_unsigned()) | (u64::from(i32::from(score).cast_unsigned()) << 32);
            let Some(mut rec) = tables.find(ITEM_FUSION_LOADER_DEF, key).cloned() else {
                continue;
            };
            if state.item_fusion_score_unit_size == 0 {
                state.item_fusion_score_unit_size = rec.i32_at(12);
            }
            let unit = state.item_fusion_score_unit_size;
            if let Some(before) = &prev
                && before.i16_at(8) == rec.i16_at(8)
                && score_distance(rec.i32_at(12), before.i32_at(12)) != unit
            {
                fail(
                    dc,
                    format_args!(
                        "[data], ItemFusion, invalid score unit size, alias:{}, score:{}, prev-data-score:{}, unit size:{unit}",
                        wide_text(rec.alias()),
                        rec.i32_at(12),
                        before.i32_at(12)
                    ),
                );
                ok = false;
            }
            prev = Some(rec.clone());
            if let Some(slot) = usize::try_from(category)
                .ok()
                .and_then(|i| state.max_item_fusion_scores.get_mut(i))
            {
                *slot = rec.i32_at(12);
            }
            rec.set_i32_at(832, 0);
            for n in 0..RESULT_ITEM_COUNT {
                if tables.find(ITEM_LOADER_DEF, rec.u64_at(32 + 8 * n)).is_some() {
                    let rate = i32::from(rec.i16_at(672 + 2 * n));
                    rec.set_i32_at(832, rec.i32_at(832).wrapping_add(rate));
                }
            }
            tables.put(ITEM_FUSION_LOADER_DEF, key, rec);
        }
    }
    if ok { 0 } else { 0x40_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::client::DialectId;
    use proto::game_client::game_dialect;

    fn tables(index: usize, records: Vec<(u64, RawRecord)>) -> RawTables {
        let mut t = RawTables::default();
        t.insert(index, records.into_iter().collect());
        t
    }

    fn item(grocery_type: i8, subtype: i16, paste: u64) -> RawRecord {
        let mut r = RawRecord::zeroed(2500).with_alias("item");
        r.set_subtype(subtype);
        r.set_i8_at(2000, grocery_type);
        r.set_u64_at(2464, paste);
        r
    }

    fn paste(id: i16, item_key: u64) -> RawRecord {
        let mut r = RawRecord::zeroed(40);
        r.set_i16_at(8, id);
        r.set_u64_at(24, item_key);
        r
    }

    #[test]
    fn fishing_paste_writes_the_paste_key_into_the_item() {
        let mut t = tables(FISHING_PASTE_LOADER_DEF, vec![(1, paste(7, 100))]);
        t.insert(ITEM_LOADER_DEF, [(100, item(15, 2, 0))].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_fishing_paste(&mut dc, &mut t, false), 0);
        assert_eq!(t.find(ITEM_LOADER_DEF, 100).map(|i| i.u64_at(2464)), Some(0));
        assert_eq!(load_hidden_field_from_fishing_paste(&mut dc, &mut t, true), 0);
        assert_eq!(t.find(ITEM_LOADER_DEF, 100).map(|i| i.u64_at(2464)), Some(7));
        assert_eq!(dc.data_validation_crash_count, 0);
        // A second run finds the paste on the item: duplicate.
        assert_eq!(
            load_hidden_field_from_fishing_paste(&mut dc, &mut t, true),
            0x4000
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn fishing_paste_fails_for_a_bad_item() {
        let cases = [(None, 0), (Some(item(15, 3, 0)), 1), (Some(item(14, 2, 0)), 2)];
        for (rec, _) in cases {
            let mut t = tables(FISHING_PASTE_LOADER_DEF, vec![(1, paste(7, 100))]);
            if let Some(rec) = rec {
                t.insert(ITEM_LOADER_DEF, [(100, rec.clone())].into());
            }
            let mut dc = DebugChecker::default();
            assert_eq!(
                load_hidden_field_from_fishing_paste(&mut dc, &mut t, true),
                0x4000
            );
            assert_eq!(dc.data_validation_crash_count, 1);
            assert_eq!(
                t.find(ITEM_LOADER_DEF, 100).map(|i| i.u64_at(2464)).unwrap_or(0),
                0
            );
        }
    }

    fn scored(score: i32) -> RawRecord {
        let mut r = RawRecord::zeroed(40).with_alias("score");
        r.set_i32_at(8, score);
        r
    }

    #[test]
    fn badge_set_item_checks_the_score_unit() {
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        let t = tables(
            BADGE_SET_ITEM_LOADER_DEF,
            vec![(1, scored(5)), (2, scored(10)), (3, scored(15))],
        );
        assert_eq!(load_hidden_field_from_badge_set_item(&mut dc, &t, &mut state), 0);
        assert_eq!(state.badge_set_item_score_unit_size, 5);
        // The record 3 fails and does not become the record before. The record 4 is 5 from the record 2.
        let t = tables(
            BADGE_SET_ITEM_LOADER_DEF,
            vec![(1, scored(5)), (2, scored(10)), (3, scored(17)), (4, scored(15))],
        );
        let mut state = BadgeFusionState::default();
        assert_eq!(
            load_hidden_field_from_badge_set_item(&mut dc, &t, &mut state),
            256
        );
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    #[test]
    fn badge_synthesis_cost_checks_the_score_unit() {
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        let t = tables(
            BADGE_SYNTHESIS_COST_LOADER_DEF,
            vec![(1, scored(10)), (2, scored(20)), (3, scored(30))],
        );
        assert_eq!(
            load_hidden_field_from_badge_synthesis_cost(&mut dc, &t, &mut state),
            0
        );
        assert_eq!(state.badge_synthesis_score_unit_size, 10);
        let t = tables(
            BADGE_SYNTHESIS_COST_LOADER_DEF,
            vec![(1, scored(10)), (2, scored(20)), (3, scored(35))],
        );
        let mut state = BadgeFusionState::default();
        assert_eq!(
            load_hidden_field_from_badge_synthesis_cost(&mut dc, &t, &mut state),
            512
        );
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    fn result_item(grade: i8) -> RawRecord {
        let mut r = RawRecord::zeroed(200).with_alias("result");
        r.set_i8_at(136, grade);
        r
    }

    fn recipe(category: i8, score: i32, results: &[(u64, i16)]) -> (u64, RawRecord) {
        let mut r = RawRecord::zeroed(900).with_alias("recipe");
        r.set_i8_at(8, category);
        r.set_i32_at(12, score);
        for (n, (key, rate)) in results.iter().enumerate() {
            r.set_u64_at(24 + 8 * n, *key);
            r.set_i16_at(664 + 2 * n, *rate);
        }
        let key = u64::from(category.cast_unsigned()) | (u64::from(u16::try_from(score).unwrap_or(0)) << 16);
        (key, r)
    }

    fn recipe_tables(recipes: Vec<(u64, RawRecord)>, items: Vec<(u64, RawRecord)>) -> RawTables {
        let mut t = tables(BADGE_SYNTHESIS_RECIPE_LOADER_DEF, recipes);
        t.insert(ITEM_LOADER_DEF, items.into_iter().collect());
        t
    }

    #[test]
    fn badge_synthesis_recipe_sums_the_rates_by_grade() {
        let mut t = recipe_tables(
            vec![
                recipe(45, 1, &[(1, 6000), (2, 4000)]),
                recipe(45, 2, &[(1, 10000)]),
            ],
            vec![(1, result_item(1)), (2, result_item(3))],
        );
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        let result = load_hidden_field_from_badge_synthesis_recipe(&mut dc, &mut t, &mut state, &|_, _| true);
        assert_eq!(result, 0);
        assert_eq!(dc.data_validation_crash_count, 0);
        let (key, _) = recipe(45, 1, &[]);
        let rec = t
            .find(BADGE_SYNTHESIS_RECIPE_LOADER_DEF, key)
            .cloned()
            .unwrap_or_default();
        assert_eq!(rec.i32_at(824), 10000);
        assert_eq!(rec.i32_at(828), 6000);
        assert_eq!(rec.i32_at(836), 4000);
        assert_eq!(state.max_badge1_synthesis_score, 2);
        assert_eq!(state.badge_synthesis_score_unit_size, 1);
        assert_eq!(state.max_badge2_synthesis_score, 0);
    }

    #[test]
    fn badge_synthesis_recipe_reports_each_branch() {
        let items = vec![(1, result_item(1)), (9, result_item(9))];
        // The condition type check and the total rate are crashes. The result stays 0.
        let mut t = recipe_tables(vec![recipe(46, 1, &[(1, 5000)])], items.clone());
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_badge_synthesis_recipe(&mut dc, &mut t, &mut state, &|_, _| false),
            0
        );
        assert_eq!(dc.data_validation_crash_count, 2);
        assert_eq!(state.max_badge2_synthesis_score, 1);
        // A grade above 8 is a failure.
        let mut t = recipe_tables(vec![recipe(47, 1, &[(9, 10000)])], items.clone());
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_badge_synthesis_recipe(&mut dc, &mut t, &mut state, &|_, _| true),
            1024
        );
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(state.max_badge3_synthesis_score, 1);
        // A wrong score unit is a failure.
        let mut t = recipe_tables(
            vec![
                recipe(45, 1, &[(1, 10000)]),
                recipe(45, 2, &[(1, 10000)]),
                recipe(45, 5, &[(1, 10000)]),
            ],
            items,
        );
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_badge_synthesis_recipe(&mut dc, &mut t, &mut state, &|_, _| true),
            1024
        );
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    #[test]
    fn badge_synthesis_result_packet_has_the_rates_by_grade() {
        let mut t = recipe_tables(
            vec![recipe(45, 1, &[(1, 6000), (2, 4000)])],
            vec![(1, result_item(1)), (2, result_item(3))],
        );
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        let _ = load_hidden_field_from_badge_synthesis_recipe(&mut dc, &mut t, &mut state, &|_, _| true);
        let mut packet = FragmentPacket::new(0);
        let d2019 = game_dialect(DialectId::R2019);
        assert_eq!(
            make_badge_synthesis_result_data_packet(d2019, &t, &mut packet),
            Ok(())
        );
        assert_eq!(packet.command(), 1113);
        let frames: Vec<Vec<u8>> = packet
            .frames()
            .map(|f| f.map(<[u8]>::to_vec).collect())
            .unwrap_or_default();
        assert_eq!(frames.len(), 1);
        let mut want = Vec::new();
        want.extend_from_slice(&1113_u16.to_le_bytes());
        want.extend_from_slice(&49_i32.to_le_bytes());
        want.extend_from_slice(&1_u16.to_le_bytes());
        want.push(45);
        want.extend_from_slice(&1_i32.to_le_bytes());
        want.extend_from_slice(&8_u16.to_le_bytes());
        for grade in 1_u8..=8 {
            want.push(grade);
            let rate: i32 = match grade {
                1 => 6000,
                3 => 4000,
                _ => 0,
            };
            want.extend_from_slice(&rate.to_le_bytes());
        }
        assert_eq!(frames.first(), Some(&want));
        // The 167 build has no path.
        let d167 = game_dialect(DialectId::Kr167);
        assert_eq!(
            make_badge_synthesis_result_data_packet(d167, &t, &mut packet),
            Err(GameEncodeError::NoFragmentPath(
                GameFragmentKind::BadgeSynthesisResultData
            ))
        );
    }

    fn fusion(category: i16, score: i32, results: &[(u64, i16)]) -> (u64, RawRecord) {
        let mut r = RawRecord::zeroed(900).with_alias("fusion");
        r.set_i16_at(8, category);
        r.set_i32_at(12, score);
        for (n, (key, rate)) in results.iter().enumerate() {
            r.set_u64_at(32 + 8 * n, *key);
            r.set_i16_at(672 + 2 * n, *rate);
        }
        let key = u64::from(category.cast_unsigned()) | (u64::from(score.cast_unsigned()) << 32);
        (key, r)
    }

    #[test]
    fn item_fusion_sums_the_rates_of_known_items() {
        let mut t = tables(
            ITEM_FUSION_LOADER_DEF,
            vec![fusion(3, 1, &[(1, 700), (2, 300)]), fusion(3, 2, &[(1, 100)])],
        );
        t.insert(ITEM_LOADER_DEF, [(1, result_item(1))].into());
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_item_fusion(&mut dc, &mut t, &mut state), 0);
        let (key, _) = fusion(3, 1, &[]);
        assert_eq!(
            t.find(ITEM_FUSION_LOADER_DEF, key).map(|r| r.i32_at(832)),
            Some(700)
        );
        assert_eq!(state.max_item_fusion_scores.get(3), Some(&2));
        assert_eq!(state.item_fusion_score_unit_size, 1);
    }

    #[test]
    fn item_fusion_fails_for_a_wrong_score_unit() {
        let mut t = tables(
            ITEM_FUSION_LOADER_DEF,
            vec![
                fusion(1, 1, &[]),
                fusion(1, 2, &[]),
                fusion(1, 5, &[]),
                fusion(2, 7, &[]),
            ],
        );
        let mut state = BadgeFusionState::default();
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_item_fusion(&mut dc, &mut t, &mut state),
            0x40_0000
        );
        // Only the record (1, 5) fails. The first record of the category 2 has no record before it.
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(state.max_item_fusion_scores.get(2), Some(&7));
    }
}
