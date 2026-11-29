//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): hidden field loaders of content tables
//! (craft recipe, tencent quest, arena portal, duel, battle field zones, mastery level, message by item
//! district).
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::{DebugChecker, write_data_load_error_log};
use crate::data_manager_load::{data_validation_failure, wide_text};
use crate::raw_record::RawRecord;

/// LIFT: the loader table index of the item table.
const ITEM_TABLE: usize = crate::data_postproc::ITEM_LOADER_DEF;

/// LIFT: the `DM_FAIL` macro: one data validation failure with the usual prefix.
pub(crate) fn fail(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    data_validation_failure(dc, format_args!("[data], == DATA VALIDATION FAILURE ==, {body}"));
}

/// The craft recipe step output item category for an item subtype (the switch of the C++ loader).
fn craft_category(subtype: i16) -> Option<i8> {
    match subtype {
        0 => Some(2),
        1 => Some(3),
        2 => Some(6),
        3 => Some(5),
        4 => Some(4),
        _ => None,
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromCraftRecipe` (GameDaemon 0x6353f0).
///
/// Table 49 (craft recipe) with the recipe steps (table 50) and the items (table 114). A recipe with +217 equal
/// to 1 is skipped. The loader checks the 5 materials (+40, amounts +80) and the 5 brand materials (+96,
/// amounts +142, condition types +136), then the 4 steps (+184). It sets the recipe category (+216). Gives 0
/// or 0x2000_0000_0000.
///
/// `check_item_cond_type(item, cond_type)` is `Inventory::CheckItemCondType`.
// ❓ `Inventory::CheckItemCondType` has no Rust item yet. The port has a seam for it.
// LIFT: the original passes an unset register for `brand-material` in the duplicated brand message
// (rva 0x6353f0). The port logs the brand key as the lift does.
pub fn load_hidden_field_from_craft_recipe(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    check_item_cond_type: &impl Fn(&RawRecord, i8) -> bool,
) -> u64 {
    let mut ok = true;
    for (key, mut recipe) in tables.snapshot(49) {
        if recipe.i8_at(217) == 1 {
            continue;
        }
        let name = wide_text(recipe.alias());
        for m in 0..5_usize {
            let material = recipe.u64_at(40 + 8 * m);
            if material == 0 {
                continue;
            }
            let material_text = material.cast_signed();
            if recipe.i16_at(80 + 2 * m) <= 0 {
                fail(
                    dc,
                    format_args!(
                        "[craft-recipe-data], invalid craft recipe amount. recipe:{name}, material:{material_text}"
                    ),
                );
                ok = false;
                continue;
            }
            let Some(item) = tables.find(ITEM_TABLE, material) else {
                fail(
                    dc,
                    format_args!(
                        "[craft-recipe-data], invalid craft recipe material. recipe:{name}, material:{material_text}"
                    ),
                );
                ok = false;
                continue;
            };
            for b in 0..5_usize {
                let brand = recipe.u64_at(96 + 8 * b);
                if brand == 0 {
                    continue;
                }
                let brand_text = brand.cast_signed();
                let brand_amount = recipe.i16_at(142 + 2 * b);
                if brand_amount <= 0 {
                    fail(
                        dc,
                        format_args!(
                            "[craft-recipe-data], invalid craft recipe brand amount. recipe:{name}, brand-material:{brand_text}"
                        ),
                    );
                    ok = false;
                } else if item.u64_at(24) == brand && check_item_cond_type(item, recipe.i8_at(136 + b)) {
                    fail(
                        dc,
                        format_args!(
                            "[craft-recipe-data], invalid craft recipe duplicated brandid. recipe:{name}, material:{material_text}, brand-material:{brand_text}"
                        ),
                    );
                    ok = false;
                }
            }
        }
        let mut category: i8 = 0;
        for s in 0..4_usize {
            let step_key = recipe.u64_at(184 + 8 * s);
            if step_key == 0 {
                continue;
            }
            let Some(step) = tables.find(50, step_key) else {
                continue;
            };
            let step_name = wide_text(step.alias());
            let mut subtype: i16 = 6;
            for j in 0..3_usize {
                let out_off = 32 + 8 * j;
                if step.u64_at(out_off) == 0 {
                    continue;
                }
                let out_key = (1_u64 << 32) | u64::from(step.u32_at(out_off));
                let Some(out) = tables.find(ITEM_TABLE, out_key) else {
                    continue;
                };
                let out_subtype = out.i16_at(2);
                if subtype == 6 {
                    subtype = out_subtype;
                } else if subtype != out_subtype {
                    fail(
                        dc,
                        format_args!(
                            "[craft-recipe-data], craftRecipeStep's output list must have unique item subtype. recipe:{name}, recipeStep:{step_name}, previous:{subtype}, current:{out_subtype}"
                        ),
                    );
                    ok = false;
                }
            }
            if subtype == 6 {
                fail(
                    dc,
                    format_args!(
                        "[craft-recipe-data], craftRecipeStep has no output list. recipe:{name}, recipeStep:{step_name}"
                    ),
                );
                ok = false;
                continue;
            }
            let Some(step_category) = craft_category(subtype) else {
                fail(
                    dc,
                    format_args!(
                        "[craft-recipe-data], craftRecipeStep has no output data. recipe:{name}, recipeStep:{step_name}"
                    ),
                );
                ok = false;
                continue;
            };
            if category == 0 {
                category = step_category;
            } else if step_category != category {
                fail(
                    dc,
                    format_args!(
                        "[craft-recipe-data], craftRecipe's step has different output item category. recipe:{name}, recipeStep:{step_name}, previous:{category}, current:{step_category}"
                    ),
                );
                ok = false;
            }
        }
        if category == 0 {
            fail(
                dc,
                format_args!(
                    "[craft-recipe-data], craftRecipe has no output item and category. recipe:{name}"
                ),
            );
            ok = false;
        }
        recipe.set_i8_at(216, category);
        tables.put(49, key, recipe);
    }
    if ok { 0 } else { 0x2000_0000_0000 }
}

/// What the quest seam of [`load_hidden_field_from_tencent_quest`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TencentQuestSlot {
    /// `QuestTable::GetQuest` gave no quest. The loader goes on.
    NoQuest,
    /// The quest has no quest record (`_questRecord` is null). A crash.
    NoRecord,
    /// The seam wrote the flag into the quest record.
    Written,
}

/// PDB: `Data::DataManager::loadHiddenFieldFromTencentQuest` (GameDaemon 0x635990).
///
/// Table 231 (tencent quest): the quest id (u16 at +8) finds the quest. The byte at +16 goes to the quest
/// record (`questRecord[31].subtype`). `write_flag(quest_id, flag)` is that step. A quest with no record is a
/// crash and the loader stops. Gives 0 or 0x2_0000_0000_0000.
// ❓ The PDB name of the quest record field `questRecord[31].subtype` is not in the lift.
pub fn load_hidden_field_from_tencent_quest(
    dc: &mut DebugChecker,
    tables: &RawTables,
    write_flag: &mut impl FnMut(u16, i8) -> TencentQuestSlot,
) -> u64 {
    for (_, rec) in tables.snapshot(231) {
        let quest_id = rec.u16_at(8);
        if write_flag(quest_id, rec.i8_at(16)) == TencentQuestSlot::NoRecord {
            dm_crash(
                dc,
                format_args!(
                    "[data manager], tencent quest record cannot ref quest record, id:{}",
                    rec.i16_at(8)
                ),
            );
            return 0x2_0000_0000_0000;
        }
    }
    0
}

/// LIFT: one map list of an arena portal: 4 duel keys (u64) at `off`. Each key must find a duel (table 71). The
/// duel gets the flag +984. A bad key is a crash and ends the list. Gives false after a crash.
fn arena_portal_duel_list(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    rec: &RawRecord,
    off: usize,
    name: &str,
) -> bool {
    for i in 0..4_usize {
        let key = rec.u64_at(off + 8 * i);
        if key == 0 {
            dm_crash(
                dc,
                format_args!("[arena portal data], empty duel({name}) map exist, index:{i}"),
            );
            return false;
        }
        let Some(duel) = tables.find_mut(71, key) else {
            dm_crash(
                dc,
                format_args!(
                    "[arena portal data], cannot find {name} match duel record, duel:{}",
                    low_int(key)
                ),
            );
            return false;
        };
        duel.set_i8_at(984, 1);
    }
    true
}

/// LIFT: one map list that the arena portal loader only tests for a zero key.
fn arena_portal_zero_check(dc: &mut DebugChecker, rec: &RawRecord, off: usize, name: &str) -> bool {
    for i in 0..4_usize {
        if rec.u64_at(off + 8 * i) == 0 {
            dm_crash(
                dc,
                format_args!("[arena portal data], empty duel({name}) map exist, index:{i}"),
            );
            return false;
        }
    }
    true
}

/// PDB: `Data::DataManager::loadHiddenFieldFromArenaPortal` (GameDaemon 0x635b10).
///
/// Table 7 (arena portal). A record with a subtype other than 0 is skipped. The death match list (+128) and
/// the tag match list (+192) need 4 duels (table 71) each. The duel gets the flag +984. The 1vs1 list (+96)
/// and the 3vs3 list (+160) need 4 keys. A failed list is a crash and the loader goes on with the next list.
/// Gives 0 or 0x4000_0000_0000.
pub fn load_hidden_field_from_arena_portal(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(7) {
        if rec.i16_at(2) != 0 {
            continue;
        }
        ok &= arena_portal_duel_list(dc, tables, &rec, 128, "death-match-unrated");
        ok &= arena_portal_duel_list(dc, tables, &rec, 192, "tag-match-unrated");
        ok &= arena_portal_zero_check(dc, &rec, 96, "1vs1");
        ok &= arena_portal_zero_check(dc, &rec, 160, "3vs3");
    }
    if ok { 0 } else { 0x4000_0000_0000 }
}

/// LIFT: the loop of `loadHiddenFieldFromDuel`, `FactionBattleFieldZone`, `GuildBattleFieldZone` and
/// `PartyBattleFieldZone`. Each record of `table_index` has a zone key at `key_off`. A zone with no attraction
/// gets `table_index` and the record key. A zone with an attraction is a crash (named `name`). With
/// `stop_on_crash` the loader stops. `per_record` runs for each record after the tag (the guild loader uses
/// it). Gives true when no record crashed.
fn tag_battle_zones(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    (table_index, key_off): (usize, usize),
    name: &str,
    stop_on_crash: bool,
    per_record: &mut dyn FnMut(&mut RawTables, u64, &mut RawRecord),
) -> bool {
    let mut ok = true;
    let tag = i16::try_from(table_index).unwrap_or(0);
    for (key, mut rec) in tables.snapshot(table_index) {
        if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, rec.u64_at(key_off)) {
            let attraction = zone.i16_at(48);
            if attraction != 0 {
                let zone_id = zone.i32_at(8);
                dm_crash(
                    dc,
                    format_args!(
                        "[{name} data], zone already has attraction, zone:{zone_id}, table:{attraction}"
                    ),
                );
                ok = false;
                if stop_on_crash {
                    break;
                }
            } else {
                zone.set_i16_at(48, tag);
                zone.set_u64_at(56, rec.u64_at(8));
            }
        }
        per_record(tables, key, &mut rec);
        tables.put(table_index, key, rec);
    }
    ok
}

/// PDB: `Data::DataManager::loadHiddenFieldFromDuel` (GameDaemon 0x635f50).
///
/// Table 71 (duel): the zone key at +64 gets attraction 71. A crash stops the loader. Gives 0 or 512.
pub fn load_hidden_field_from_duel(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    if tag_battle_zones(dc, tables, (71, 64), "duel", true, &mut |_, _, _| {}) {
        0
    } else {
        512
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromFactionBattleFieldZone` (GameDaemon 0x6361b0).
///
/// Table 82: the zone key at +24 gets attraction 82. The crash text says `[duel data]` as in the original. A
/// crash stops the loader. Gives 0 or 2048.
pub fn load_hidden_field_from_faction_battle_field_zone(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
) -> u64 {
    if tag_battle_zones(dc, tables, (82, 24), "duel", true, &mut |_, _, _| {}) {
        0
    } else {
        2048
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromGuildBattleFieldZone` (GameDaemon 0x636350).
///
/// Table 100: the zone key at +24 gets attraction 100 (crash text `[duel data]`; a crash stops the loader).
/// The 6 reward keys (+208) find records in table 250. Each gets the record key at +64. The byte at +204 counts
/// the non-zero slots of the u16 list at +192 (up to the first zero). Gives 0 or 4096.
pub fn load_hidden_field_from_guild_battle_field_zone(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut per_record = |tables: &mut RawTables, _key: u64, rec: &mut RawRecord| {
        for i in 0..6_usize {
            if let Some(reward) = tables.find_mut(250, rec.u64_at(208 + 8 * i)) {
                reward.set_u64_at(64, rec.u64_at(8));
            }
        }
        let count = (0..6_usize).take_while(|j| rec.u16_at(192 + 2 * j) != 0).count();
        rec.set_i8_at(204, i8::try_from(count).unwrap_or(0));
    };
    if tag_battle_zones(dc, tables, (100, 24), "duel", true, &mut per_record) {
        0
    } else {
        4096
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromPartyBattleFieldZone` (GameDaemon 0x636a40).
///
/// Table 157: the zone key at +24 gets attraction 157. A crash does not stop the loader. Gives 0 or 0x8000.
pub fn load_hidden_field_from_party_battle_field_zone(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let ok = tag_battle_zones(
        dc,
        tables,
        (157, 24),
        "party-battle-field-zone",
        false,
        &mut |_, _, _| {},
    );
    if ok { 0 } else { 0x8000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromMasteryLevel` (GameDaemon 0x636570).
///
/// Table 143 (mastery level). The first pass reads the level (i8 at +8; 1 to 50), the tp (+42) and the skill
/// build up point (+24) of each record. A level outside 1..50 is a crash and ends the first pass. Both values
/// are summed over the levels. The second pass writes the sums into +46 and +26. Gives 0 or
/// 0x4_0000_0000_0000.
// ❓ The second pass reads the sums at the level of each record. A level outside 1..50 reads outside the C++
// arrays (51 entries). The port reads 0.
pub fn load_hidden_field_from_mastery_level(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut ok = true;
    let mut acquire_tp = [0_i8; 51];
    let mut build_up = [0_i16; 51];
    let records = tables.snapshot(143);
    for (_, rec) in &records {
        let level = rec.i8_at(8);
        let Ok(index) = usize::try_from(level) else {
            dm_crash(
                dc,
                format_args!("[mastery level data], mastery level is outranged, masteryLevel:{level}"),
            );
            ok = false;
            break;
        };
        if !(1..=50).contains(&index) {
            dm_crash(
                dc,
                format_args!("[mastery level data], mastery level is outranged, masteryLevel:{level}"),
            );
            ok = false;
            break;
        }
        acquire_tp[index] = rec.i8_at(42);
        build_up[index] = rec.i16_at(24);
    }
    for i in 1..=50_usize {
        acquire_tp[i] = acquire_tp[i].wrapping_add(acquire_tp[i - 1]);
        build_up[i] = build_up[i].wrapping_add(build_up[i - 1]);
    }
    for (key, mut rec) in records {
        let index = usize::try_from(rec.i8_at(8)).unwrap_or(usize::MAX);
        rec.set_i16_at(46, i16::from(acquire_tp.get(index).copied().unwrap_or(0)));
        rec.set_i16_at(26, build_up.get(index).copied().unwrap_or(0));
        tables.put(143, key, rec);
    }
    if ok { 0 } else { 0x4_0000_0000_0000 }
}

/// LIFT: one district list of `loadHiddenFieldFromMessageByItemDistrict`. The C++ loop counts from 1 to 127
/// while the key pointer starts at the list start. Thus entry `i - 1` is the zone with the index `i`.
fn message_by_item_district_list(tables: &mut RawTables, rec: &RawRecord, list_off: usize) {
    let key = rec.u64_at(8);
    for i in 1..128_u32 {
        let zone_id = rec.u64_at(list_off + 8 * usize::try_from(i - 1).unwrap_or(0));
        if zone_id == 0 {
            continue;
        }
        match tables.find_mut(ZONE_LOADER_DEF, zone_id) {
            None => write_data_load_error_log(format_args!(
                "[data], loadHiddenFieldFromMessageByItemDistrict; cannot find zone, key:{}, zone-index:{i}, zone-id:{}",
                key.cast_signed(),
                zone_id.cast_signed()
            )),
            Some(zone) if zone.u64_at(1272) != 0 => write_data_load_error_log(format_args!(
                "[data], loadHiddenFieldFromMessageByItemDistrict; duplicate messageByItemDistrict of zone, key:{}, zone-index:{i}, zone-id:{}",
                key.cast_signed(),
                zone_id.cast_signed()
            )),
            Some(zone) => zone.set_u64_at(1272, key),
        }
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromMessageByItemDistrict` (GameDaemon 0x636830).
///
/// Table 147: two lists of 127 zone keys (at +24 and at +1040). Each zone gets the record key at +1272. A
/// missing zone and a zone that has a key already go to the data load error log. Gives 0.
// LIFT: the loop counter starts at 1 and the key pointer at the list start. The port keeps this: entry 127 of
// the list is not read.
pub fn load_hidden_field_from_message_by_item_district(tables: &mut RawTables) -> u64 {
    for (_, rec) in tables.snapshot(147) {
        message_by_item_district_list(tables, &rec, 24);
        message_by_item_district_list(tables, &rec, 1040);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(size: usize) -> RawRecord {
        RawRecord::zeroed(size)
    }

    fn zones(keys: &[u64]) -> RawTables {
        let mut t = RawTables::default();
        t.insert(ZONE_LOADER_DEF, keys.iter().map(|&k| (k, rec(1300))).collect());
        t
    }

    fn item(subtype: i16, brand: u64) -> RawRecord {
        let mut i = rec(100);
        i.set_i16_at(2, subtype);
        i.set_u64_at(24, brand);
        i
    }

    /// A craft recipe table: recipe 1 with one material (item 10), one step (key 20, output item 30).
    fn craft_tables(output_subtype: i16) -> RawTables {
        let mut t = RawTables::default();
        let mut recipe = rec(240).with_alias("r");
        recipe.set_u64_at(40, 10);
        recipe.set_i16_at(80, 3);
        recipe.set_u64_at(184, 20);
        t.insert(49, [(1, recipe)].into());
        let mut step = rec(100).with_alias("s");
        step.set_u32_at(32, 30);
        step.set_u32_at(36, 0);
        step.set_u64_at(32, 30);
        t.insert(50, [(20, step)].into());
        t.insert(
            ITEM_TABLE,
            [(10, item(0, 0)), ((1 << 32) | 30, item(output_subtype, 0))].into(),
        );
        t
    }

    #[test]
    fn craft_recipe_sets_category_from_the_output_subtype() {
        for (subtype, category) in [(0, 2), (1, 3), (2, 6), (3, 5), (4, 4)] {
            let mut t = craft_tables(subtype);
            let mut dc = DebugChecker::default();
            assert_eq!(
                load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
                0
            );
            assert_eq!(
                t.find(49, 1).map(|r| r.i8_at(216)),
                Some(category),
                "subtype {subtype}"
            );
        }
    }

    #[test]
    fn craft_recipe_failures() {
        let error = 0x2000_0000_0000;
        let mut dc = DebugChecker::default();
        // Output subtype 5 has no category.
        let mut t = craft_tables(5);
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            error
        );
        assert_eq!(t.find(49, 1).map(|r| r.i8_at(216)), Some(0));
        // Amount 0, then a missing material.
        let mut t = craft_tables(0);
        if let Some(r) = t.find_mut(49, 1) {
            r.set_i16_at(80, 0);
        }
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            error
        );
        let mut t = craft_tables(0);
        if let Some(r) = t.find_mut(49, 1) {
            r.set_u64_at(48, 99);
        }
        if let Some(r) = t.find_mut(49, 1) {
            r.set_i16_at(82, 1);
        }
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            error
        );
        // A recipe with +217 equal to 1 is skipped.
        let mut t = craft_tables(5);
        if let Some(r) = t.find_mut(49, 1) {
            r.set_i8_at(217, 1);
        }
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            0
        );
        assert_eq!(dc.data_validation_failure_count, 4);
    }

    #[test]
    fn craft_recipe_brand_checks_and_step_rules() {
        let error = 0x2000_0000_0000;
        let mut dc = DebugChecker::default();
        // Brand 77 with amount 0: failure. With amount 1 and the same brand on the material: duplicate when the
        // condition seam says yes.
        let mut t = craft_tables(0);
        if let Some(r) = t.find_mut(49, 1) {
            r.set_u64_at(96, 77);
        }
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| true),
            error
        );
        if let Some(r) = t.find_mut(49, 1) {
            r.set_i16_at(142, 1);
        }
        if let Some(i) = t.find_mut(ITEM_TABLE, 10) {
            i.set_u64_at(24, 77);
        }
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, c| c == 0),
            error
        );
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            0
        );
        // Two outputs with different subtypes fail. A second step with another category fails.
        let mut t = craft_tables(0);
        if let Some(s) = t.find_mut(50, 20) {
            s.set_u64_at(40, 31);
        }
        t.insert(
            ITEM_TABLE,
            [
                (10, item(0, 0)),
                ((1 << 32) | 30, item(0, 0)),
                ((1 << 32) | 31, item(1, 0)),
            ]
            .into(),
        );
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            error
        );
        let mut t = craft_tables(0);
        if let Some(r) = t.find_mut(49, 1) {
            r.set_u64_at(192, 21);
        }
        let mut s2 = rec(100);
        s2.set_u64_at(32, 31);
        t.insert(
            50,
            [(20, t.find(50, 20).cloned().unwrap_or_default()), (21, s2)].into(),
        );
        t.insert(
            ITEM_TABLE,
            [
                (10, item(0, 0)),
                ((1 << 32) | 30, item(0, 0)),
                ((1 << 32) | 31, item(1, 0)),
            ]
            .into(),
        );
        assert_eq!(
            load_hidden_field_from_craft_recipe(&mut dc, &mut t, &|_, _| false),
            error
        );
        assert_eq!(t.find(49, 1).map(|r| r.i8_at(216)), Some(2));
    }

    #[test]
    fn tencent_quest_writes_flag_and_stops_on_a_missing_record() {
        let mut t = RawTables::default();
        let mut a = rec(40);
        a.set_u16_at(8, 5);
        a.set_i8_at(16, 3);
        let mut b = rec(40);
        b.set_u16_at(8, 6);
        let mut c = rec(40);
        c.set_u16_at(8, 7);
        t.insert(231, [(1, a), (2, b), (3, c)].into());
        let mut seen = Vec::new();
        let mut dc = DebugChecker::default();
        let r = load_hidden_field_from_tencent_quest(&mut dc, &t, &mut |id, flag| {
            seen.push((id, flag));
            match id {
                6 => TencentQuestSlot::NoQuest,
                7 => TencentQuestSlot::NoRecord,
                _ => TencentQuestSlot::Written,
            }
        });
        assert_eq!(r, 0x2_0000_0000_0000);
        assert_eq!(seen, vec![(5, 3), (6, 0), (7, 0)]);
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn arena_portal_flags_duels_and_checks_lists() {
        let mut t = RawTables::default();
        t.insert(71, (1..=8).map(|k| (k, rec(1000))).collect());
        let mut portal = rec(260);
        for i in 0..4 {
            portal.set_u64_at(128 + 8 * i, 1 + u64::try_from(i).unwrap_or(0));
            portal.set_u64_at(192 + 8 * i, 5 + u64::try_from(i).unwrap_or(0));
            portal.set_u64_at(96 + 8 * i, 1);
            portal.set_u64_at(160 + 8 * i, 1);
        }
        t.insert(7, [(1, portal.clone())].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_arena_portal(&mut dc, &mut t), 0);
        assert_eq!(t.find(71, 8).map(|d| d.i8_at(984)), Some(1));
        // A zero in the death match list, a missing duel in the tag list, a zero in 1vs1 and in 3vs3.
        for (off, key) in [(128 + 16, 0_u64), (192 + 8, 99), (96 + 24, 0), (160, 0)] {
            let mut p = portal.clone();
            p.set_u64_at(off, key);
            t.insert(7, [(1, p)].into());
            assert_eq!(
                load_hidden_field_from_arena_portal(&mut dc, &mut t),
                0x4000_0000_0000,
                "off {off}"
            );
        }
        // A portal with subtype 1 is skipped.
        let mut p = portal;
        p.set_i16_at(2, 1);
        p.set_u64_at(96, 0);
        t.insert(7, [(1, p)].into());
        assert_eq!(load_hidden_field_from_arena_portal(&mut dc, &mut t), 0);
    }

    #[test]
    fn battle_zone_loaders_tag_and_crash() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[5, 6]);
        let mut duel = rec(1000);
        duel.set_u64_at(8, 1);
        duel.set_u64_at(64, 5);
        t.insert(71, [(1, duel)].into());
        assert_eq!(load_hidden_field_from_duel(&mut dc, &mut t), 0);
        assert_eq!(
            t.find(ZONE_LOADER_DEF, 5).map(|z| (z.i16_at(48), z.u64_at(56))),
            Some((71, 1))
        );
        // Faction on the same zone: crash. Faction on a free zone: tag 82.
        let mut f = rec(100);
        f.set_u64_at(8, 2);
        f.set_u64_at(24, 5);
        t.insert(82, [(2, f.clone())].into());
        assert_eq!(
            load_hidden_field_from_faction_battle_field_zone(&mut dc, &mut t),
            2048
        );
        f.set_u64_at(24, 6);
        t.insert(82, [(2, f)].into());
        assert_eq!(
            load_hidden_field_from_faction_battle_field_zone(&mut dc, &mut t),
            0
        );
        assert_eq!(t.find(ZONE_LOADER_DEF, 6).map(|z| z.i16_at(48)), Some(82));
        // Party: a crash does not stop the loader.
        let mut p1 = rec(100);
        p1.set_u64_at(24, 5);
        let mut p2 = rec(100);
        p2.set_u64_at(8, 9);
        p2.set_u64_at(24, 7);
        let mut t = zones(&[5, 7]);
        if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 5) {
            z.set_i16_at(48, 1);
        }
        t.insert(157, [(1, p1), (2, p2)].into());
        assert_eq!(
            load_hidden_field_from_party_battle_field_zone(&mut dc, &mut t),
            0x8000
        );
        assert_eq!(
            t.find(ZONE_LOADER_DEF, 7).map(|z| (z.i16_at(48), z.u64_at(56))),
            Some((157, 9))
        );
    }

    #[test]
    fn guild_battle_field_zone_sets_rewards_and_slot_count() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[5]);
        let mut g = rec(260);
        g.set_u64_at(8, 4);
        g.set_u64_at(24, 5);
        g.set_u16_at(192, 1);
        g.set_u16_at(194, 2);
        g.set_u16_at(198, 3); // after a zero: not counted
        g.set_u64_at(208, 50);
        g.set_u64_at(216, 51);
        t.insert(100, [(4, g)].into());
        t.insert(250, [(50, rec(100)), (51, rec(100))].into());
        assert_eq!(load_hidden_field_from_guild_battle_field_zone(&mut dc, &mut t), 0);
        assert_eq!(t.find(100, 4).map(|g| g.i8_at(204)), Some(2));
        assert_eq!(t.find(250, 51).map(|r| r.u64_at(64)), Some(4));
        assert_eq!(t.find(ZONE_LOADER_DEF, 5).map(|z| z.i16_at(48)), Some(100));
        // The record is not tagged twice: the same zone again crashes.
        assert_eq!(
            load_hidden_field_from_guild_battle_field_zone(&mut dc, &mut t),
            4096
        );
    }

    #[test]
    fn mastery_level_sums_over_the_levels() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut recs = Vec::new();
        for level in 1..=3_i8 {
            let mut r = rec(60);
            r.set_i8_at(8, level);
            r.set_i8_at(42, level);
            r.set_i16_at(24, 100 * i16::from(level));
            recs.push((u64::from(level.cast_unsigned()), r));
        }
        t.insert(143, recs.into_iter().collect());
        assert_eq!(load_hidden_field_from_mastery_level(&mut dc, &mut t), 0);
        let r = t.find(143, 3);
        assert_eq!(r.map(|r| (r.i16_at(46), r.i16_at(26))), Some((6, 600)));
        // A level outside 1..50 ends the first pass.
        let mut bad = rec(60);
        bad.set_i8_at(8, 51);
        t.insert(143, [(1, bad)].into());
        assert_eq!(
            load_hidden_field_from_mastery_level(&mut dc, &mut t),
            0x4_0000_0000_0000
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn message_by_item_district_sets_zone_and_logs_duplicates() {
        let mut t = zones(&[5, 6]);
        let mut d = rec(2100);
        d.set_u64_at(8, 11);
        d.set_u64_at(24, 5);
        d.set_u64_at(32, 99); // no zone: logged
        d.set_u64_at(1040, 6);
        let mut d2 = rec(2100);
        d2.set_u64_at(8, 12);
        d2.set_u64_at(24, 5); // zone 5 has a district already: logged
        t.insert(147, [(11, d), (12, d2)].into());
        assert_eq!(load_hidden_field_from_message_by_item_district(&mut t), 0);
        assert_eq!(t.find(ZONE_LOADER_DEF, 5).map(|z| z.u64_at(1272)), Some(11));
        assert_eq!(t.find(ZONE_LOADER_DEF, 6).map(|z| z.u64_at(1272)), Some(11));
    }
}
