//! `DataManager.cpp` of card gd-11 (lift files `datamanager_cpp_2.cpp` and `datamanager_cpp_3.cpp`):
//! `Data::validate*` functions for soul mask set, summoned level, train skill version, war field, weapon
//! appearance change cost, zone area group, zone cell attribute, zone NPC random spawn, zone NPC spawn (with
//! `Data::isValidArea`), zone NPC squad, and zone rule.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use std::collections::BTreeSet;

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::data_validate_d::JobEnableRules;
use crate::geo_world::{GeoBox16, GeoCell, GeoDataTerrain, GeoVector16, GeoWorld, GeoZone};

/// The loader index of the field item table.
const FIELDITEM_LOADER_DEF: usize = 85;
/// The loader index of the field item drop table.
const FIELDITEM_DROP_LOADER_DEF: usize = 86;
/// The loader index of the NPC table.
const NPC_LOADER_DEF: usize = 154;
/// The loader index of the soul mask set table.
const SOUL_MASK_SET_LOADER_DEF: usize = 216;
/// The loader index of the summoned level table.
const SUMMONED_LEVEL_LOADER_DEF: usize = 226;
/// The loader index of the train skill version table.
const TRAIN_SKILL_VERSION_LOADER_DEF: usize = 234;
/// The loader index of the war field table.
const WAR_FIELD_LOADER_DEF: usize = 236;
/// The loader index of the weapon appearance change cost table.
const WEAPON_APPEARANCE_CHANGE_COST_LOADER_DEF: usize = 237;
/// The loader index of the weekly time table.
const WEEKLY_TIME_TABLE_LOADER_DEF: usize = 240;
/// The loader index of the zone area table.
const ZONE_AREA_LOADER_DEF: usize = 241;
/// The loader index of the zone area group table.
const ZONE_AREA_GROUP_LOADER_DEF: usize = 242;
/// The loader index of the zone cell attribute table.
const ZONE_CELL_ATTRIBUTE_LOADER_DEF: usize = 245;
/// The loader index of the zone NPC random spawn table.
const ZONE_NPC_RANDOM_SPAWN_LOADER_DEF: usize = 253;
/// The loader index of the zone NPC spawn table.
const ZONE_NPC_SPAWN_LOADER_DEF: usize = 254;
/// The loader index of the zone NPC squad table.
const ZONE_NPC_SQUAD_LOADER_DEF: usize = 256;
/// The loader index of the zone rule table.
const ZONE_RULE_LOADER_DEF: usize = 260;

/// Action subtype `movearound-for-randomspawn` checked by [`validate_zone_npc_random_spawn`].
const MOVE_AROUND_FOR_RANDOM_SPAWN: i16 = 6;

/// Truncates an `i32` to `i16` (`static_cast<short>`).
// PARITY: matches C++ narrowing casts in `validateZoneAreaGroup` (0x65f360) and `isValidArea` (0x6472b0).
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// PDB: `Data::validateSoulMaskSet` (GameDaemon 0x65ea20).
///
/// Walks table 216. Rejects `(0, 0)` keys (+8, +9), and when both `soul_mask_id_1` and `soul_mask_id_2` are
/// non-zero requires `(id1, 0)` and `(0, id2)` to exist in table 216. Returns 0 or `0x20_0000_0000_0000`.
// ❓ Three failure format strings (`aDataDataValida_442`, `aDataDataValida_13`, `aDataDataValida_703`) are not in
// the lift cache; the lift wordings are kept.
pub fn validate_soul_mask_set(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SOUL_MASK_SET_LOADER_DEF) {
        let id1 = rec.i8_at(8);
        let id2 = rec.i8_at(9);
        let alias = wide_text(rec.alias());
        if id1 == 0 && id2 == 0 {
            fail(
                dc,
                format_args!("validateSoulMaskSet; invalid soul mask id, alias:{alias}"),
            );
            ok = false;
        }
        if id1 != 0 && id2 != 0 {
            let key1 = u64::from(id1.cast_unsigned());
            if tables.find(SOUL_MASK_SET_LOADER_DEF, key1).is_none() {
                fail(
                    dc,
                    format_args!(
                        "validateSoulMaskSet; cannot found soul mask set data, soul-mask-id:{id1}, alias:{alias}, soul-mask-id-1:{id1}, soul-mask-id-2:{id2}"
                    ),
                );
                ok = false;
            }
            let key2 = u64::from(id2.cast_unsigned()) << 8;
            if tables.find(SOUL_MASK_SET_LOADER_DEF, key2).is_none() {
                fail(
                    dc,
                    format_args!(
                        "validateSoulMaskSet; cannot found soul mask set data, soul-mask-id:{id2}, alias:{alias}, soul-mask-id-1:{id1}, soul-mask-id-2:{id2}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x20_0000_0000_0000 }
}

/// `RuleConfig` flags read by [`validate_summoned_level`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonedLevelRules {
    /// PDB: `RuleConfig::_usePcContentsTypeDungeonEnable`.
    pub use_pc_contents_type_dungeon_enable: bool,
    /// PDB: `RuleConfig::_battleRoyalFieldEnable`.
    pub battle_royal_field_enable: bool,
}

/// PDB: `Data::validateSummonedLevel` (GameDaemon 0x6594b0).
///
/// Checks `contents_type` `1..=4` (skipping 3 and 4 when disabled in `rules`) for `(race=10, job=16, level=1,
/// contents_type, is_duelbot_summoned=false)` in table 226. Returns 0 or `0x4_0000_0000`.
pub fn validate_summoned_level(dc: &mut DebugChecker, tables: &RawTables, rules: SummonedLevelRules) -> u64 {
    let mut ok = true;
    for c_type in 1..5_i32 {
        if c_type == 3 && !rules.use_pc_contents_type_dungeon_enable {
            continue;
        }
        if c_type == 4 && !rules.battle_royal_field_enable {
            continue;
        }
        let ct_byte = c_type.to_le_bytes()[0];
        let key = u64::from_le_bytes([10, 16, 1, ct_byte, 0, 0, 0, 0]);
        if tables.find(SUMMONED_LEVEL_LOADER_DEF, key).is_none() {
            ok = false;
            fail(
                dc,
                format_args!(
                    "[data], PcContentsTypeType is exist. but not in SummonedLevel data, pc_contents_type:{c_type}"
                ),
            );
        }
    }
    if ok { 0 } else { 0x4_0000_0000 }
}

/// PDB: `Data::validateTrainSkillVersion` (GameDaemon 0x6504e0).
///
/// Requires every enabled job in `1..15` (`rules`) to have a record in table 234. Returns 0 or `0x4000_0000`.
pub fn validate_train_skill_version(dc: &mut DebugChecker, tables: &RawTables, rules: JobEnableRules) -> u64 {
    let mut ok = true;
    for job in 1..15_i32 {
        if !rules.is_job_enabled(job) {
            continue;
        }
        let key = u64::from(job.to_le_bytes()[0]);
        if tables.find(TRAIN_SKILL_VERSION_LOADER_DEF, key).is_none() {
            fail(
                dc,
                format_args!("check train skill version, invalid skill version , job:{job}"),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x4000_0000 }
}

/// PDB: `Data::validateWarField` (GameDaemon 0x6595a0).
///
/// When `war_field_enable` (`RuleConfig::_warFieldEnable`) is true, checks every record of table 236 against
/// weekly time table 240 (`weekly_time_table_for_signal_state` at +176, `enable` at +24, `minute == 0xFF` at +95)
/// and requires at least one valid record. Returns 0 or `0x400_0000`.
pub fn validate_war_field(dc: &mut DebugChecker, tables: &RawTables, war_field_enable: bool) -> u64 {
    if !war_field_enable {
        return 0;
    }
    let mut ok = true;
    let mut exist = false;
    for (_, rec) in tables.snapshot(WAR_FIELD_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        let wt_key = rec.u64_at(176);
        let wt_signed = wt_key.cast_signed();
        match tables.find(WEEKLY_TIME_TABLE_LOADER_DEF, wt_key) {
            None => {
                dm_crash(
                    dc,
                    format_args!(
                        "validateWarField, invalid weekly_time_table_for_signal_state:{wt_signed}; alias:{alias}, "
                    ),
                );
                ok = false;
            }
            Some(tt) if tt.u8_at(24) == 0 => {
                dm_crash(
                    dc,
                    format_args!(
                        "validateWarField, weekly_time_table_for_signal_state({wt_signed}) must enable; alias:{alias}, "
                    ),
                );
                ok = false;
            }
            Some(tt) if tt.u8_at(95) == 0xFF => {
                exist = true;
            }
            Some(_) => {
                dm_crash(
                    dc,
                    format_args!(
                        "validateWarField, weekly_time_table_for_signal_state({wt_signed}) do not allow minute setting; alias:{alias}, "
                    ),
                );
                ok = false;
            }
        }
    }
    if !exist {
        dm_crash(
            dc,
            format_args!("validateWarField, not exist or empty file. please check [WarFieldData.xml]"),
        );
        ok = false;
    }
    if ok { 0 } else { 0x400_0000 }
}

/// PDB: `Data::validateWeaponAppearanceChangeCost` (GameDaemon 0x6537e0).
///
/// Walks table 237. Checks positive `(item_grade, growth_efficient_level)` (+8, +9), non-duplicate and non-empty
/// apply/remove costs (+16/+36, +48/+68), grocery item type (+2 == 2) and stack count (+2002) in table 114 for
/// apply/remove items, and stack count for up to 4 `cost_remove_and_apply_item` entries (+80, amounts +112).
/// Returns 0 or `0x1000_0000_0000_0000`.
pub fn validate_weapon_appearance_change_cost(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(WEAPON_APPEARANCE_CHANGE_COST_LOADER_DEF) {
        let grade = rec.i8_at(8);
        let level = rec.i8_at(9);
        if grade <= 0 || level <= 0 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, invalid key, itemGrade:{grade}, growthEfficientLevel:{level}"
                ),
            );
            ok = false;
        }
        let apply0 = rec.u64_at(16);
        let apply1 = rec.u64_at(24);
        if apply0 != 0 && apply0 == apply1 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, duplicated apply cost item, itemGrade:{grade}, growthEfficientLevel:{level}"
                ),
            );
            ok = false;
        }
        let remove0 = rec.u64_at(48);
        let remove1 = rec.u64_at(56);
        if remove0 != 0 && remove0 == remove1 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, duplicated remove cost item, itemGrade:{grade}, growthEfficientLevel:{level}"
                ),
            );
            ok = false;
        }
        let apply_money = rec.i32_at(36);
        let remove_money = rec.i32_at(68);
        if apply0 == 0 && apply_money == 0 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, apply cost is empty, itemGrade:{grade}, growthEfficientLevel:{level}"
                ),
            );
            ok = false;
        }
        if remove0 == 0 && remove_money == 0 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, remove cost is empty, itemGrade:{grade}, growthEfficientLevel:{level}"
                ),
            );
            ok = false;
        }
        if apply_money < 0 || remove_money < 0 {
            fail(
                dc,
                format_args!(
                    "validateWeaponAppearanceChangeCost, invalid cost money, itemGrade:{grade}, growthEfficientLevel:{level}, costApplyMoney:{apply_money}, costRemoveMoney:{remove_money}"
                ),
            );
            ok = false;
        }

        for i in 0..2_usize {
            let item_key = rec.u64_at(16 + 8 * i);
            if item_key == 0 {
                break;
            }
            let idx = i + 1;
            let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) else {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid apply cost item, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}"
                    ),
                );
                ok = false;
                break;
            };
            let item_alias = wide_text(item.alias());
            let item_type = item.i16_at(2);
            if item_type != 2 {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, apply cost item is not grocery, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, itemAlias:{item_alias}, itemType:{item_type}"
                    ),
                );
                ok = false;
                break;
            }
            let amount = rec.i16_at(32 + 2 * i);
            if amount <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid apply cost item amount, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, costApplyItemAmount:{amount}, itemAlias:{item_alias}"
                    ),
                );
                ok = false;
            }
            let stack = item.i16_at(2002);
            if stack < amount {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid apply cost item amount, exceed grcoery stack count, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, costApplyItemAmount:{amount}, stackCount:{stack}, itemAlias:{item_alias}"
                    ),
                );
                ok = false;
            }
        }

        for i in 0..2_usize {
            let item_key = rec.u64_at(48 + 8 * i);
            if item_key == 0 {
                break;
            }
            let idx = i + 1;
            let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) else {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid remove cost item, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}"
                    ),
                );
                ok = false;
                break;
            };
            let item_alias = wide_text(item.alias());
            let item_type = item.i16_at(2);
            if item_type != 2 {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, remove cost item is not grocery type, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, itemAlias:{item_alias}, itemType:{item_type}"
                    ),
                );
                ok = false;
                break;
            }
            let amount = rec.i16_at(64 + 2 * i);
            if amount <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid remove cost item amount, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, costRemoveItemAmount:{amount}, itemAlias:{item_alias}"
                    ),
                );
                ok = false;
            }
            let stack = item.i16_at(2002);
            if stack < amount {
                fail(
                    dc,
                    format_args!(
                        "validateWeaponAppearanceChangeCost, invalid remove cost item amount, exceed grcoery stack count, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, costRemoveItemAmount:{amount}, stackCount:{stack}, itemAlias:{item_alias}"
                    ),
                );
                ok = false;
            }
        }

        for j in 0..4_usize {
            let item_key = rec.u64_at(80 + 8 * j);
            if item_key == 0 {
                break;
            }
            // BUG(fixed): 0x6537e0: dereferences `item` without a null check on `cost_remove_and_apply_item[j]`.
            // Fix: skip the stack check when `item` is missing from table 114. Client sees: no daemon crash.
            if let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) {
                let amount = rec.i16_at(112 + 2 * j);
                let stack = item.i16_at(2002);
                if stack < amount {
                    let idx = j + 1;
                    let item_alias = wide_text(item.alias());
                    fail(
                        dc,
                        format_args!(
                            "validateWeaponAppearanceChangeCost, invalid remove-and-apply cost item amount, exceed grcoery stack count, itemGrade:{grade}, growthEfficientLevel:{level}, index:{idx}, costRemoveAndApplyItemAmount:{amount}, stackCount:{stack}, itemAlias:{item_alias}"
                        ),
                    );
                    ok = false;
                }
            }
        }
    }
    if ok { 0 } else { 0x1000_0000_0000_0000 }
}

/// PDB: `Data::validateZoneAreaGroup` (GameDaemon 0x65f360).
///
/// Walks table 242. For each of the 3 `(area_id_min, area_id_max)` ranges (+24, +30) with both bounds non-zero,
/// requires every `(zone, id)` in `min..=max` to exist in table 241. Returns 0 or `0x100_0000_0000_0000`.
pub fn validate_zone_area_group(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ZONE_AREA_GROUP_LOADER_DEF) {
        let zone = rec.i32_at(8);
        let group_id = rec.i16_at(12);
        let zone_low = u64::from(zone.cast_unsigned());
        for j in 0..3_usize {
            let min_id = rec.i16_at(24 + 2 * j);
            let max_id = rec.i16_at(30 + 2 * j);
            if min_id != 0 && max_id != 0 {
                for i in i32::from(min_id)..=i32::from(max_id) {
                    let area_id_u16 = low_i16(i).cast_unsigned();
                    let area_key = zone_low | (u64::from(area_id_u16) << 32);
                    if tables.find(ZONE_AREA_LOADER_DEF, area_key).is_none() {
                        fail(
                            dc,
                            format_args!(
                                "validate zone-area-group, zoneId:{zone}, groupId:{group_id}, repeatIdx:{j}, areaId:{i}"
                            ),
                        );
                        ok = false;
                    }
                }
            }
        }
    }
    if ok { 0 } else { 0x100_0000_0000_0000 }
}

/// PDB: `Data::validateZoneCellAttribute` (GameDaemon 0x659ae0).
///
/// Two-pass validator on table 245. Pass 1 checks `zone` (+24) in table 247, `pos_count >= 3` (+32),
/// `z_pos_start < z_pos_end` (+196, +200), and `cell_attribute == 1` (+204) with `enable_pvp` (+25) in zone-rule
/// table 260. When pass 1 succeeds, pass 2 calls `create_zone_cell_attribute(zone_id, record_key)` for each record.
/// Returns 0 or `0x800_0000`.
// ❓ Two zone-rule crash format strings at 0x659ae0 are not in the lift cache; `ZoneCellAttributeManager::Create`
// is passed as a seam so cards do not contend on zone cell attribute state.
pub fn validate_zone_cell_attribute(
    dc: &mut DebugChecker,
    tables: &RawTables,
    create_zone_cell_attribute: &mut impl FnMut(i32, u64) -> bool,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ZONE_CELL_ATTRIBUTE_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        let zone_key = rec.u64_at(24);
        let zone_signed = zone_key.cast_signed();
        if tables.find(ZONE_LOADER_DEF, zone_key).is_none() {
            ok = false;
            dm_crash(
                dc,
                format_args!(
                    "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, invalid zone({zone_signed})"
                ),
            );
        }
        let pos_count = rec.i8_at(32);
        if pos_count < 3 {
            ok = false;
            dm_crash(
                dc,
                format_args!(
                    "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, invalid pos_count({pos_count})"
                ),
            );
        }
        let z_start = rec.i32_at(196);
        let z_end = rec.i32_at(200);
        if z_start >= z_end {
            ok = false;
            dm_crash(
                dc,
                format_args!(
                    "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, invalid z_pos(start:{z_start},end:{z_end})"
                ),
            );
        }
        let cell_attr = rec.i8_at(204);
        if cell_attr == 1 {
            match tables.find(ZONE_RULE_LOADER_DEF, zone_key) {
                Some(zr) => {
                    if zr.u8_at(25) == 0 {
                        ok = false;
                        dm_crash(
                            dc,
                            format_args!(
                                "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, enable-pvp of zone-rule is false, zone({zone_signed})"
                            ),
                        );
                    }
                }
                None => {
                    ok = false;
                    dm_crash(
                        dc,
                        format_args!(
                            "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, cannot find zone-rule"
                        ),
                    );
                }
            }
        } else {
            ok = false;
            dm_crash(
                dc,
                format_args!(
                    "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, invalid cell_attribute:{cell_attr}"
                ),
            );
        }
    }

    if ok {
        for (key, rec) in tables.snapshot(ZONE_CELL_ATTRIBUTE_LOADER_DEF) {
            let alias = wide_text(rec.alias());
            let zone_key = rec.u64_at(24);
            if let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) {
                if !create_zone_cell_attribute(zone.i32_at(8), key) {
                    ok = false;
                    dm_crash(
                        dc,
                        format_args!(
                            "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, failed to Create"
                        ),
                    );
                }
            } else {
                ok = false;
                dm_crash(
                    dc,
                    format_args!(
                        "[zone-cell], Data::validateZoneCellAttribute, alias:{alias}, invalid zone({})",
                        zone_key.cast_signed()
                    ),
                );
            }
        }
    }

    if ok { 0 } else { 0x800_0000 }
}

/// View of one `ActActionSeq` entry inspected by [`validate_zone_npc_random_spawn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActActionSeqEntry {
    /// PDB: `ActActionSeq::children_count` (+0x18).
    pub children_count: i16,
    /// `ActActionSeq::children[0].action->subtype` (+2), or `None` when `children` or `action` is null.
    pub first_child_action_subtype: Option<i16>,
}

/// PDB: `Data::validateZoneNpcRandomSpawn` (GameDaemon 0x65f520).
///
/// Walks table 253. For each record whose `act_sequence` (+80) is in `1..=seq_count` of `act_seqs` (`_seq`),
/// requires `children_count <= 1` and `first_child_action_subtype` (if `Some`) to equal 6
/// (`movearound-for-randomspawn`). Returns 0 or `0x200_0000_0000_0000`.
// BUG(fixed): 0x65f520: dereferences `seq->children->action` without checking `seq->children != nullptr` when
// `children_count == 0`. Fix: represent a missing `children` or `action` as `None`. Client sees: no daemon crash.
pub fn validate_zone_npc_random_spawn(
    dc: &mut DebugChecker,
    tables: &RawTables,
    act_seqs: Option<&[ActActionSeqEntry]>,
    seq_count: i32,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ZONE_NPC_RANDOM_SPAWN_LOADER_DEF) {
        let id = rec.u64_at(80);
        let seq = act_seqs.and_then(|seqs| {
            if id != 0 && seq_count >= 0 && id <= u64::from(seq_count.cast_unsigned()) {
                usize::try_from(id).ok().and_then(|idx| seqs.get(idx))
            } else {
                None
            }
        });
        if let Some(seq) = seq
            && (seq.children_count > 1
                || seq
                    .first_child_action_subtype
                    .is_some_and(|st| st != MOVE_AROUND_FOR_RANDOM_SPAWN))
        {
            let zone = rec.i32_at(8);
            let spawn_id = rec.i16_at(12);
            fail(
                dc,
                format_args!(
                    "validate zone-npc-random-spawn, act sequence can only have movearound-for-randomspawn, zoneId:{zone}, randomspawnId:{spawn_id}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x200_0000_0000_0000 }
}

/// PDB: `Data::isValidArea` (GameDaemon 0x6472b0).
///
/// Checks every terrain cell covered by `box_in` using `find_cell(cx, cy, l.z, u.z + 8)`. Returns `Err(error_box)`
/// on the first missing cell.
// ❓ `GeoZone::FindCell` (0xdeeb0) is `LIFT_STUB` in `bns-lift`; `find_cell` is passed as a seam.
pub fn is_valid_area(
    terrain: &GeoDataTerrain,
    box_in: GeoBox16,
    find_cell: &impl Fn(i16, i16, i16, i16) -> Option<GeoCell>,
) -> Result<(), GeoBox16> {
    let gt = crate::geo_world::GeoTerrain { terrain };
    let end_y = low_i16(gt.y_to_cell_y(box_in.u.y));
    let end_x = low_i16(gt.x_to_cell_x(box_in.u.x));
    let begin_x = low_i16(gt.x_to_cell_x(box_in.l.x));
    let begin_y = low_i16(gt.y_to_cell_y(box_in.l.y));
    let z_upper = box_in.u.z.wrapping_add(8);
    let mut cell_y = begin_y;
    while cell_y <= end_y {
        let mut cell_x = begin_x;
        while cell_x <= end_x {
            if find_cell(cell_x, cell_y, box_in.l.z, z_upper).is_none() {
                let x = low_i16(8 * i32::from(cell_x) + i32::from(terrain.boundary.l.x) + 4);
                let y = low_i16(8 * i32::from(cell_y) + i32::from(terrain.boundary.l.y) + 4);
                return Err(GeoBox16 {
                    l: GeoVector16 { x, y, z: box_in.l.z },
                    u: GeoVector16 { x, y, z: z_upper },
                });
            }
            if cell_x == i16::MAX {
                break;
            }
            cell_x += 1;
        }
        if cell_y == i16::MAX {
            break;
        }
        cell_y += 1;
    }
    Ok(())
}

/// PDB: `Data::validateZoneNpcSpawn` (GameDaemon 0x647410).
///
/// Walks table 254. Validates the area record (+32) in table 241, the live [`GeoZone`] in `geo_world`, the area
/// bounds via `check_area`, the NPC (+24) in table 154 (including single-per-zone distribution pouch check at
/// +245, env drop links `npc[87]` / `npc[88]` at +696 / +704 against tables 86 and 85, and non-dungeon drop checks
/// at +280..+304 / +488..+512 against zone table 247). Returns 0 or `0x2000`.
// ❓ Several failure format strings in `datamanager_cpp_2.cpp` (0x647410) are placeholders where full strings were
// not in the pseudocode.
pub fn validate_zone_npc_spawn(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    geo_world: &GeoWorld,
    check_area: &impl Fn(&GeoZone, GeoBox16) -> Result<(), GeoBox16>,
) -> u64 {
    let mut crash = false;
    let mut distribution_fail = false;
    let mut distribution_pouch_zones = BTreeSet::new();

    for (_, spawn) in tables.snapshot(ZONE_NPC_SPAWN_LOADER_DEF) {
        let spawn_alias = wide_text(spawn.alias());
        let spawn_zone = spawn.i32_at(8);
        let spawn_id = spawn.i16_at(12);
        let area_key = spawn.u64_at(32);

        let Some(zone_area) = tables.find(ZONE_AREA_LOADER_DEF, area_key).cloned() else {
            crash = true;
            fail(
                dc,
                format_args!(
                    "[zonenpcspawn], npc not found, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}"
                ),
            );
            continue;
        };
        let area_zone = zone_area.i32_at(8);
        let area_id = zone_area.i16_at(12);
        let area_alias = wide_text(zone_area.alias());
        if spawn_zone != area_zone {
            crash = true;
            fail(
                dc,
                format_args!(
                    "[zonenpcspawn], zone mismatch, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}, npc-alias:{area_alias}, npc-zone:{area_zone}, npc-id:{area_id}"
                ),
            );
            continue;
        }
        let Some(geo_zone) = geo_world.get_geo_zone(spawn_zone.cast_unsigned()) else {
            crash = true;
            tracing::error!(
                "[zonenpcspawn], no geo zone, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}"
            );
            continue;
        };
        let box_in = GeoBox16 {
            l: GeoVector16 {
                x: zone_area.i16_at(24),
                y: zone_area.i16_at(26),
                z: zone_area.i16_at(28),
            },
            u: GeoVector16 {
                x: zone_area.i16_at(30),
                y: zone_area.i16_at(32),
                z: zone_area.i16_at(34),
            },
        };
        if let Err(err_box) = check_area(geo_zone, box_in) {
            crash = true;
            tracing::error!(
                "[zonenpcspawn], invalid area, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}, area-alias:{area_alias}, x:{}, y:{}, lz:{}, uz:{}",
                err_box.l.x,
                err_box.l.y,
                err_box.l.z,
                err_box.u.z
            );
            continue;
        }

        let npc_key = spawn.u64_at(24);
        let Some(mut npc) = tables.find(NPC_LOADER_DEF, npc_key).cloned() else {
            crash = true;
            fail(
                dc,
                format_args!(
                    "[zonenpcspawn], npc data not found, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}"
                ),
            );
            continue;
        };
        let npc_alias = wide_text(npc.alias());
        if npc.i8_at(264) != 0 {
            fail(
                dc,
                format_args!(
                    "[zonenpcspawn], invalid npc, spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}, npc-alias:{npc_alias}"
                ),
            );
            crash = true;
            continue;
        }

        if npc.i8_at(245) != 0 {
            let gz_id = geo_zone.get_id();
            if !distribution_pouch_zones.insert(gz_id) {
                fail(
                    dc,
                    format_args!(
                        "[zonenpcspawn], npc which can drop distribution pouch can be spawn ONLY ONE per zone. spawn-alias:{spawn_alias}, spawn-zone:{spawn_zone}, spawn-id:{spawn_id}, npc-alias:{npc_alias}"
                    ),
                );
                crash = true;
                continue;
            }
        }

        let mut npc_dirty = false;
        let env87 = npc.u64_at(696);
        if env87 != 0 {
            if let Some(sub) = tables.find(FIELDITEM_DROP_LOADER_DEF, env87).cloned() {
                let sub_t = sub.i16_at(2);
                if sub_t != 0 && sub_t != 2 {
                    tracing::error!("[zonenpcspawn], npc invalid env type, npc-alias:{npc_alias}");
                    npc.set_u64_at(696, 0);
                    npc_dirty = true;
                }
                if spawn.i8_at(53) != 0 {
                    let spawn_lvl = spawn.i32_at(56);
                    for n in 0..3_usize {
                        let ref_key = sub.u64_at(24 + 8 * n);
                        if ref_key == 0 {
                            continue;
                        }
                        // BUG(fixed): 0x647410: dereferences `ref` without a null check when `ref_key` is absent
                        // from table 85. Fix: skip missing records. Client sees: no daemon crash.
                        if let Some(ref_rec) = tables.find_mut(FIELDITEM_LOADER_DEF, ref_key) {
                            let req_lvl = ref_rec.i32_at(24);
                            if spawn_lvl < req_lvl {
                                let ref_id = ref_rec.i32_at(8);
                                tracing::error!(
                                    "[zonenpcspawn], first level lower than required {req_lvl}, level:{spawn_lvl}, npc-alias:{npc_alias}, id:{ref_id}"
                                );
                                ref_rec.set_i32_at(24, spawn_lvl);
                            }
                        }
                    }
                }
            }
            let env88 = npc.u64_at(704);
            if env88 != 0
                && let Some(sub2) = tables.find(FIELDITEM_DROP_LOADER_DEF, env88)
                && sub2.i16_at(2) != 3
            {
                tracing::error!("[zonenpcspawn], npc invalid dead env type, npc-alias:{npc_alias}");
                npc.set_u64_at(704, 0);
                npc_dirty = true;
            }
        }
        if npc_dirty {
            tables.put(NPC_LOADER_DEF, npc_key, npc.clone());
        }

        let drops = [
            npc.u64_at(280),
            npc.u64_at(288),
            npc.u64_at(296),
            npc.u64_at(488),
            npc.u64_at(496),
            npc.u64_at(504),
        ];
        if drops.iter().any(|&d| d != 0)
            && let Some(zone_rec) = tables.find(ZONE_LOADER_DEF, u64::from(spawn_zone.cast_unsigned()))
        {
            let attraction = zone_rec.i16_at(48);
            if attraction != 74 {
                let deprecated = zone_rec.i8_at(24);
                // BUG: 0x647410: assigns `distributionFail = (zoneRec[24] != 1)` instead of `|=`, so a later
                // deprecated zone clears an earlier failure. Kept for return-mask parity.
                distribution_fail = deprecated != 1;
                let (d0, d1, d2, d3, d4, d5) = (
                    drops[0].cast_signed(),
                    drops[1].cast_signed(),
                    drops[2].cast_signed(),
                    drops[3].cast_signed(),
                    drops[4].cast_signed(),
                    drops[5].cast_signed(),
                );
                if deprecated == 1 {
                    tracing::error!(
                        "[zonenpcspawn], npc with drop in non-field zone, zone:{spawn_zone}, zone-type:{attraction}, spawn-alias:{spawn_alias}, npc-alias:{npc_alias}, drop:{d0} {d1} {d2} {d3} {d4} {d5}"
                    );
                } else {
                    fail(
                        dc,
                        format_args!(
                            "[zonenpcspawn], npc with drop in non-field zone, zone:{spawn_zone}, zone-type:{attraction}, spawn-alias:{spawn_alias}, npc-alias:{npc_alias}, drop:{d0} {d1} {d2} {d3} {d4} {d5}"
                        ),
                    );
                }
            }
        }
    }

    let mut ok = true;
    if distribution_fail {
        fail(
            dc,
            format_args!("[zonenpcspawn], npc with drop is spawned in a wrong zone"),
        );
        ok = false;
    }
    // PARITY: 0x647410: `crash` logs a crash without clearing `ok`; only `distributionFail` returns `0x2000`.
    if crash {
        dm_crash(dc, format_args!("[zonenpcspawn], invalid data"));
    }
    if ok { 0 } else { 0x2000 }
}

/// PDB: `Data::validateZoneNpcSquad` (GameDaemon 0x65a780).
///
/// Walks table 256. Damage-transfer squads (+216 != 0) must have `leader == 1` (+36) and `group_move == false`
/// (+200); normal squads may have at most 15 non-zero `spawn` entries (+40..+200). Returns 0 or `0x2_0000`.
pub fn validate_zone_npc_squad(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ZONE_NPC_SQUAD_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        if rec.u8_at(216) != 0 {
            if rec.i8_at(36) != 1 {
                fail(
                    dc,
                    format_args!(
                        "validate ZoneNpcSquad, damage transfer squad leader must be in 1 position. squad alias:{alias}"
                    ),
                );
                ok = false;
            }
            if rec.u8_at(200) == 1 {
                fail(
                    dc,
                    format_args!(
                        "validate ZoneNpcSquad, damage transfer squad cannot use group move. squad alias:{alias}"
                    ),
                );
                ok = false;
            }
        } else {
            let mut spawn_count = 0_i32;
            for i in 0..20_usize {
                if rec.u64_at(40 + 8 * i) != 0 {
                    spawn_count += 1;
                }
                if spawn_count > 15 {
                    fail(
                        dc,
                        format_args!(
                            "validate ZoneNpcSquad,  squad alias:{alias}, normal squad cannot exceed 15, use group move."
                        ),
                    );
                    ok = false;
                }
            }
        }
    }
    if ok { 0 } else { 0x2_0000 }
}

/// PDB: `Data::validateZoneRule` (GameDaemon 0x659880).
///
/// Walks table 260. Requires `zone` (+8) in table 247, `apply_content_ban_id` (+27) in `{0, 8}`, and
/// `zone_type2 == 1` (+40 of zone) whenever `max_persistent_channel_count > 0` (+40). Returns 0 or `0x1000_0000`.
pub fn validate_zone_rule(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ZONE_RULE_LOADER_DEF) {
        let zone_key = rec.u64_at(8);
        let zone_signed = zone_key.cast_signed();
        let zone = tables.find(ZONE_LOADER_DEF, zone_key);
        if zone.is_none() {
            ok = false;
            dm_crash(
                dc,
                format_args!("[zone-rule], validateZoneRule, invalid zone({zone_signed})"),
            );
        } else {
            tracing::debug!(
                "[zone-rule], validateZoneRule, zone({zone_signed}),enable-infinite-hyper-energy({}),enable-reset-combat-mode({}),enable-co-ownership-pouch({}),enable-pvp({}),apply-content-ban-id({})",
                i32::from(rec.u8_at(16) != 0),
                i32::from(rec.u8_at(17) != 0),
                i32::from(rec.u8_at(24) != 0),
                i32::from(rec.u8_at(25) != 0),
                rec.i8_at(27)
            );
        }
        let ban_id = rec.i8_at(27);
        if ban_id != 0 && ban_id != 8 {
            ok = false;
            fail(
                dc,
                format_args!(
                    "[zone-rule], validateZoneRule, zone({zone_signed}), invalid apply-content-ban-id({ban_id})"
                ),
            );
        }
        // BUG(fixed): 0x659880: dereferences `zone->zone_type2` when `zone` is null and
        // `max_persistent_channel_count > 0`. Fix: skip the `zone_type2` check when `zone` is missing (`ok` is
        // already false). Client sees: no daemon crash.
        if rec.i16_at(40) > 0
            && let Some(zone) = zone
        {
            let z_type = zone.i8_at(40);
            if z_type != 1 {
                ok = false;
                fail(
                    dc,
                    format_args!(
                        "[zone-rule], validateZoneRule, zone({zone_signed}), invalid zone_type2:{z_type}"
                    ),
                );
            }
        }
    }
    if ok { 0 } else { 0x1000_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    #[test]
    fn validate_soul_mask_summoned_train_war_and_wac() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        // SoulMaskSet.
        let mut sm1 = RawRecord::zeroed(32);
        sm1.set_i8_at(8, 1);
        let mut sm2 = RawRecord::zeroed(32);
        sm2.set_i8_at(9, 2);
        let mut sm12 = RawRecord::zeroed(32);
        sm12.set_i8_at(8, 1);
        sm12.set_i8_at(9, 2);
        t.insert(
            SOUL_MASK_SET_LOADER_DEF,
            [(1, sm1), (2 << 8, sm2), (1 | (2 << 8), sm12)].into(),
        );
        assert_eq!(validate_soul_mask_set(&mut dc, &t), 0);

        let sm0 = RawRecord::zeroed(32);
        let mut sm_missing = RawRecord::zeroed(32);
        sm_missing.set_i8_at(8, 3);
        sm_missing.set_i8_at(9, 4);
        t.insert(SOUL_MASK_SET_LOADER_DEF, [(0, sm0), (99, sm_missing)].into());
        assert_eq!(validate_soul_mask_set(&mut dc, &t), 0x20_0000_0000_0000);

        // SummonedLevel.
        let mk_sl_key = |ct: u8| u64::from_le_bytes([10, 16, 1, ct, 0, 0, 0, 0]);
        t.insert(
            SUMMONED_LEVEL_LOADER_DEF,
            [
                (mk_sl_key(1), RawRecord::zeroed(16)),
                (mk_sl_key(2), RawRecord::zeroed(16)),
            ]
            .into(),
        );
        assert_eq!(
            validate_summoned_level(&mut dc, &t, SummonedLevelRules::default()),
            0
        );
        assert_eq!(
            validate_summoned_level(
                &mut dc,
                &t,
                SummonedLevelRules {
                    use_pc_contents_type_dungeon_enable: true,
                    battle_royal_field_enable: true,
                }
            ),
            0x4_0000_0000
        );

        // TrainSkillVersion.
        let mut tsv_map = std::collections::BTreeMap::new();
        for job in [1_u64, 2, 3, 5, 6, 7] {
            tsv_map.insert(job, RawRecord::zeroed(16));
        }
        t.insert(TRAIN_SKILL_VERSION_LOADER_DEF, tsv_map);
        assert_eq!(
            validate_train_skill_version(&mut dc, &t, JobEnableRules::default()),
            0
        );
        assert_eq!(
            validate_train_skill_version(
                &mut dc,
                &t,
                JobEnableRules {
                    shooter_enable: true,
                    ..Default::default()
                }
            ),
            0x4000_0000
        );

        // WarField.
        assert_eq!(validate_war_field(&mut dc, &t, false), 0);
        assert_eq!(validate_war_field(&mut dc, &t, true), 0x400_0000);
        let mut tt_ok = RawRecord::zeroed(100);
        tt_ok.set_u8_at(24, 1);
        tt_ok.set_u8_at(95, 0xFF);
        let mut tt_dis = RawRecord::zeroed(100);
        tt_dis.set_u8_at(95, 0xFF);
        let mut tt_min = RawRecord::zeroed(100);
        tt_min.set_u8_at(24, 1);
        tt_min.set_u8_at(95, 30);
        t.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [(1, tt_ok), (2, tt_dis), (3, tt_min)].into(),
        );
        let mut wf = RawRecord::zeroed(184);
        wf.set_u64_at(176, 1);
        t.insert(WAR_FIELD_LOADER_DEF, [(1, wf.clone())].into());
        assert_eq!(validate_war_field(&mut dc, &t, true), 0);

        let mut wf2 = RawRecord::zeroed(184);
        wf2.set_u64_at(176, 2);
        let mut wf3 = RawRecord::zeroed(184);
        wf3.set_u64_at(176, 3);
        let mut wf4 = RawRecord::zeroed(184);
        wf4.set_u64_at(176, 99);
        t.insert(
            WAR_FIELD_LOADER_DEF,
            [(1, wf), (2, wf2), (3, wf3), (4, wf4)].into(),
        );
        assert_eq!(validate_war_field(&mut dc, &t, true), 0x400_0000);

        // WeaponAppearanceChangeCost.
        let mut groc = RawRecord::zeroed(2010);
        groc.set_i16_at(2, 2);
        groc.set_i16_at(2002, 10);
        let mut weap = RawRecord::zeroed(2010);
        weap.set_i16_at(2, 0);
        t.insert(ITEM_LOADER_DEF, [(10, groc), (20, weap)].into());

        let mut wac = RawRecord::zeroed(128);
        wac.set_i8_at(8, 1);
        wac.set_i8_at(9, 1);
        wac.set_u64_at(16, 10);
        wac.set_i16_at(32, 5);
        wac.set_u64_at(48, 10);
        wac.set_i16_at(64, 5);
        wac.set_u64_at(80, 10);
        wac.set_i16_at(112, 5);
        t.insert(WEAPON_APPEARANCE_CHANGE_COST_LOADER_DEF, [(1, wac)].into());
        assert_eq!(validate_weapon_appearance_change_cost(&mut dc, &t), 0);

        let mut wac_bad = RawRecord::zeroed(128);
        wac_bad.set_i32_at(36, -1);
        wac_bad.set_u64_at(16, 20);
        wac_bad.set_u64_at(24, 20);
        wac_bad.set_u64_at(48, 10);
        wac_bad.set_i16_at(64, 50);
        wac_bad.set_u64_at(80, 10);
        wac_bad.set_i16_at(112, 50);
        t.insert(WEAPON_APPEARANCE_CHANGE_COST_LOADER_DEF, [(1, wac_bad)].into());
        assert_eq!(
            validate_weapon_appearance_change_cost(&mut dc, &t),
            0x1000_0000_0000_0000
        );
    }

    #[test]
    fn validate_zone_area_cell_random_spawn_npc_spawn_squad_and_rule() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        // ZoneAreaGroup.
        t.insert(
            ZONE_AREA_LOADER_DEF,
            [
                (5 | (1 << 32), RawRecord::zeroed(40)),
                (5 | (2 << 32), RawRecord::zeroed(40)),
            ]
            .into(),
        );
        let mut zag = RawRecord::zeroed(96);
        zag.set_i32_at(8, 5);
        zag.set_i16_at(12, 1);
        zag.set_i16_at(24, 1);
        zag.set_i16_at(30, 2);
        t.insert(ZONE_AREA_GROUP_LOADER_DEF, [(1, zag.clone())].into());
        assert_eq!(validate_zone_area_group(&mut dc, &t), 0);
        zag.set_i16_at(30, 3);
        t.insert(ZONE_AREA_GROUP_LOADER_DEF, [(1, zag)].into());
        assert_eq!(validate_zone_area_group(&mut dc, &t), 0x100_0000_0000_0000);

        // ZoneCellAttribute + ZoneRule.
        let mut z = RawRecord::zeroed(64);
        z.set_i32_at(8, 5);
        z.set_i8_at(40, 1);
        z.set_i16_at(48, 74);
        t.insert(ZONE_LOADER_DEF, [(5, z.clone())].into());

        let mut zr = RawRecord::zeroed(48);
        zr.set_u64_at(8, 5);
        zr.set_u8_at(25, 1);
        zr.set_i16_at(40, 1);
        t.insert(ZONE_RULE_LOADER_DEF, [(5, zr)].into());
        assert_eq!(validate_zone_rule(&mut dc, &t), 0);

        let mut zca = RawRecord::zeroed(210);
        zca.set_u64_at(24, 5);
        zca.set_i8_at(32, 4);
        zca.set_i32_at(196, 0);
        zca.set_i32_at(200, 10);
        zca.set_i8_at(204, 1);
        t.insert(ZONE_CELL_ATTRIBUTE_LOADER_DEF, [(1, zca.clone())].into());
        let mut created = 0;
        assert_eq!(
            validate_zone_cell_attribute(&mut dc, &t, &mut |_, _| {
                created += 1;
                true
            }),
            0
        );
        assert_eq!(created, 1);
        assert_eq!(
            validate_zone_cell_attribute(&mut dc, &t, &mut |_, _| false),
            0x800_0000
        );
        zca.set_i8_at(32, 2);
        zca.set_i8_at(204, 9);
        t.insert(ZONE_CELL_ATTRIBUTE_LOADER_DEF, [(1, zca)].into());
        assert_eq!(
            validate_zone_cell_attribute(&mut dc, &t, &mut |_, _| true),
            0x800_0000
        );

        // ZoneRule error branches.
        let mut zr_bad = RawRecord::zeroed(48);
        zr_bad.set_u64_at(8, 999);
        zr_bad.set_i8_at(27, 3);
        zr_bad.set_i16_at(40, 1);
        t.insert(ZONE_RULE_LOADER_DEF, [(999, zr_bad)].into());
        assert_eq!(validate_zone_rule(&mut dc, &t), 0x1000_0000);

        // ZoneNpcRandomSpawn.
        let mut znrs = RawRecord::zeroed(144);
        znrs.set_i32_at(8, 5);
        znrs.set_i16_at(12, 1);
        znrs.set_u64_at(80, 1);
        t.insert(ZONE_NPC_RANDOM_SPAWN_LOADER_DEF, [(1, znrs)].into());
        let seqs_ok = [
            ActActionSeqEntry::default(),
            ActActionSeqEntry {
                children_count: 1,
                first_child_action_subtype: Some(6),
            },
        ];
        assert_eq!(validate_zone_npc_random_spawn(&mut dc, &t, Some(&seqs_ok), 1), 0);
        let seqs_bad = [
            ActActionSeqEntry::default(),
            ActActionSeqEntry {
                children_count: 2,
                first_child_action_subtype: Some(1),
            },
        ];
        assert_eq!(
            validate_zone_npc_random_spawn(&mut dc, &t, Some(&seqs_bad), 1),
            0x200_0000_0000_0000
        );

        // isValidArea + ZoneNpcSpawn.
        let terrain = GeoDataTerrain::default();
        let box_in = GeoBox16 {
            l: GeoVector16 { x: 0, y: 0, z: 0 },
            u: GeoVector16 { x: 7, y: 7, z: 10 },
        };
        assert!(is_valid_area(&terrain, box_in, &|_, _, _, _| Some(GeoCell::default())).is_ok());
        assert!(is_valid_area(&terrain, box_in, &|_, _, _, _| None).is_err());

        let mut area = RawRecord::zeroed(40);
        area.set_i32_at(8, 5);
        area.set_i16_at(12, 1);
        t.insert(ZONE_AREA_LOADER_DEF, [(100, area)].into());

        let mut fi = RawRecord::zeroed(32);
        fi.set_i32_at(24, 50);
        t.insert(FIELDITEM_LOADER_DEF, [(300, fi)].into());

        let mut drop_rec = RawRecord::zeroed(48);
        drop_rec.set_i16_at(2, 5); // invalid env type -> cleared
        drop_rec.set_u64_at(24, 300);
        let mut dead_rec = RawRecord::zeroed(48);
        dead_rec.set_i16_at(2, 1); // != 3 -> cleared
        t.insert(
            FIELDITEM_DROP_LOADER_DEF,
            [(200, drop_rec), (201, dead_rec)].into(),
        );

        let mut npc = RawRecord::zeroed(720);
        npc.set_i8_at(245, 1);
        npc.set_u64_at(280, 1);
        npc.set_u64_at(696, 200);
        npc.set_u64_at(704, 201);
        t.insert(NPC_LOADER_DEF, [(50, npc)].into());

        let gw = GeoWorld {
            zone_index_count: 10,
            zone_indexes: vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0],
            zone_count: 2,
            zones: vec![
                None,
                Some(GeoZone {
                    zone_data: Some(z.clone()),
                    ..Default::default()
                }),
            ],
        };

        let mut sp = RawRecord::zeroed(64);
        sp.set_i32_at(8, 5);
        sp.set_i16_at(12, 1);
        sp.set_u64_at(24, 50);
        sp.set_u64_at(32, 100);
        sp.set_i8_at(53, 1);
        sp.set_i32_at(56, 10);
        t.insert(ZONE_NPC_SPAWN_LOADER_DEF, [(1, sp.clone())].into());
        assert_eq!(validate_zone_npc_spawn(&mut dc, &mut t, &gw, &|_, _| Ok(())), 0);
        assert_eq!(t.find(FIELDITEM_LOADER_DEF, 300).map(|r| r.i32_at(24)), Some(10));
        assert_eq!(t.find(NPC_LOADER_DEF, 50).map(|r| r.u64_at(696)), Some(0));
        assert_eq!(t.find(NPC_LOADER_DEF, 50).map(|r| r.u64_at(704)), Some(0));

        // Non-dungeon non-deprecated zone with drop -> returns 0x2000.
        z.set_i16_at(48, 87);
        t.insert(ZONE_LOADER_DEF, [(5, z)].into());
        assert_eq!(
            validate_zone_npc_spawn(&mut dc, &mut t, &gw, &|_, _| Ok(())),
            0x2000
        );

        // ZoneNpcSquad.
        let mut sq_ok = RawRecord::zeroed(224);
        sq_ok.set_i8_at(36, 1);
        sq_ok.set_u8_at(216, 1);
        t.insert(ZONE_NPC_SQUAD_LOADER_DEF, [(1, sq_ok)].into());
        assert_eq!(validate_zone_npc_squad(&mut dc, &t), 0);

        let mut sq_bad1 = RawRecord::zeroed(224);
        sq_bad1.set_u8_at(200, 1);
        sq_bad1.set_u8_at(216, 1);
        let mut sq_bad2 = RawRecord::zeroed(224);
        for i in 0..16_usize {
            sq_bad2.set_u64_at(40 + 8 * i, 1);
        }
        t.insert(ZONE_NPC_SQUAD_LOADER_DEF, [(1, sq_bad1), (2, sq_bad2)].into());
        assert_eq!(validate_zone_npc_squad(&mut dc, &t), 0x2_0000);
    }
}
