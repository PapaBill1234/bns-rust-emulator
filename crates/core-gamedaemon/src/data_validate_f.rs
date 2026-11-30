//! `DataManager.cpp` of card gd-11 (lift file `datamanager_cpp_3.cpp`): `Data::validate*` functions for
//! skill3, skill build-up, skill skin, skill systematization, skill training room group, skill trait (and per-job
//! helper), slate scroll, slate scroll stone, and slate stone.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use std::collections::BTreeSet;

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, low_int};
use crate::data_load::SlateRelationCache;
use crate::data_manager::{DataManager, DebugChecker};
use crate::data_manager_load::wide_text;

/// The loader index of the skill3 table.
const SKILL3_LOADER_DEF: usize = 188;
/// The loader index of the skill build-up table.
const SKILL_BUILD_UP_LOADER_DEF: usize = 190;
/// The loader index of the skill systematization parent table.
const SKILL_SYSTEMATIZATION_PARENT_LOADER_DEF: usize = 197;
/// The loader index of the skill modify info table.
const SKILL_MODIFY_INFO_LOADER_DEF: usize = 200;
/// The loader index of the skill skin table.
const SKILL_SKIN_LOADER_DEF: usize = 204;
/// The loader index of the skill training room group table.
const SKILL_TRAINING_ROOM_GROUP_LOADER_DEF: usize = 209;
/// The loader index of the skill training room subject table.
const SKILL_TRAINING_ROOM_SUBJECT_LOADER_DEF: usize = 210;
/// The loader index of the skill trait table.
const SKILL_TRAIT_LOADER_DEF: usize = 211;
/// The loader index of the slate scroll table.
const SLATE_SCROLL_LOADER_DEF: usize = 212;
/// The loader index of the slate scroll stone table.
const SLATE_SCROLL_STONE_LOADER_DEF: usize = 213;
/// The loader index of the slate stone table.
const SLATE_STONE_LOADER_DEF: usize = 214;

/// `SKILL_FLOW_TYPE_DIRECTLY_SIMSLOT` in `Data::SkillFlowType`.
const SKILL_FLOW_TYPE_DIRECTLY_SIMSLOT: i8 = 3;

/// PDB: `Data::SKILL_FLOW_TYPE_NAMES` (GameDaemon rva 0xe9a688).
// ❓ The PDB strings are not lifted; these 4 names follow `Data::SkillFlowType` in `datamanager_cpp_3.cpp`.
pub const SKILL_FLOW_TYPE_NAMES: [&str; 4] = [
    "keep-mainslot",
    "leave-caster",
    "transfer-simslot",
    "directly-simslot",
];

/// PDB: `Data::Skill3RecordSubDefs` (GameDaemon rva 0x77ef70).
// ❓ The PDB data is not lifted; these 3 placeholder names match `datamanager_cpp_3.cpp`.
pub const SKILL3_RECORD_SUB_DEFS: [&str; 3] = ["active-skill", "sub-1", "sub-2"];

/// Formats a `u64` like MSVC `%#I64x` (`"0"` for zero, `"0x<hex>"` otherwise).
fn fmt_alt_hex(value: u64) -> String {
    if value == 0 {
        "0".to_owned()
    } else {
        format!("0x{value:x}")
    }
}

/// Safe lookup in `Data::SKILL_SKILL_TYPE_NAMES` (`"NONE"` for 0, empty otherwise).
// ❓ Only index 0 (`"NONE"`) is populated in the lift (`rva 0xe9a6c0`).
fn skill_type_name(skill_type: i8) -> &'static str {
    if skill_type == 0 { "NONE" } else { "" }
}

/// Safe lookup in [`SKILL_FLOW_TYPE_NAMES`].
fn flow_type_name(flow_type: i8) -> &'static str {
    usize::try_from(flow_type)
        .ok()
        .and_then(|i| SKILL_FLOW_TYPE_NAMES.get(i))
        .copied()
        .unwrap_or("")
}

/// Safe lookup in [`SKILL3_RECORD_SUB_DEFS`].
fn skill3_sub_name(sub_type: i16) -> &'static str {
    usize::try_from(sub_type)
        .ok()
        .and_then(|i| SKILL3_RECORD_SUB_DEFS.get(i))
        .copied()
        .unwrap_or("")
}

/// PDB: `Data::validateSkill3` (GameDaemon 0x65b120).
///
/// Walks active skills (+2 == 0) of table 188. Checks `flow_repeat >= expanded_flow_repeat_start_flow_step` (+783,
/// +785) when `expanded_flow_repeat_count > 0` (+784), and checks each of the 4 `children_skill` keys (+360) for
/// active subtype (+2 == 0), skill type in `0..=2` (+214), and `directly-simslot` flow type (+213 == 3). Returns 0
/// or `0x4000_0000`.
pub fn validate_skill3(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SKILL3_LOADER_DEF) {
        if rec.i16_at(2) != 0 {
            continue;
        }
        let alias = wide_text(rec.alias());
        let expanded_count = rec.i8_at(784);
        if expanded_count > 0 {
            let flow_repeat = rec.i8_at(783);
            let start_step = rec.i8_at(785);
            if flow_repeat < start_step {
                // BUG(fixed): 0x65b120: the C++ format string has 4 specifiers (`%s`, `%d`, `%d`, `%d`) and passes
                // only 3 values `(alias, expandedCount, flowRepeat)`. Fix: pass `0` for the trailing `%d` instead
                // of reading stack garbage. Client sees: no undefined stack read.
                fail(
                    dc,
                    format_args!(
                        "validateSkill3, expanded-flow-repeat-start-flow-step should not be bigger than flow-repeat, skill3:{alias}, id:{expanded_count}, expanded-flow-repeat-start-flow-step:{flow_repeat}, flow-repeat:0"
                    ),
                );
                ok = false;
            }
        }
        for i in 0..4_usize {
            let child_key = rec.u64_at(360 + 8 * i);
            if child_key == 0 {
                continue;
            }
            let nth = i + 1;
            let Some(child) = tables.find(SKILL3_LOADER_DEF, child_key) else {
                fail(
                    dc,
                    format_args!("validateSkill3, cannot found children-skill-{nth}. skill3:{alias}"),
                );
                ok = false;
                continue;
            };
            let child_alias = wide_text(child.alias());
            let sub_type = child.i16_at(2);
            if sub_type != 0 {
                // BUG(fixed): 0x65b120: the C++ passes `Skill3RecordSubDefs[subType]` by value to `%s` instead of
                // `.name`, and does not bounds-check `subType`. Fix: format the range-checked sub-def name. Client
                // sees: no daemon crash on invalid XML.
                let sub_name = skill3_sub_name(sub_type);
                fail(
                    dc,
                    format_args!(
                        "validateSkill3, children-skill's sub-type is not active-skill. skill3:{alias}, children-skill-{nth}:{child_alias}, sub-type:{sub_name}"
                    ),
                );
                ok = false;
                continue;
            }
            let skill_type = child.i8_at(214);
            if !(0..=2).contains(&skill_type) {
                let st_name = skill_type_name(skill_type);
                fail(
                    dc,
                    format_args!(
                        "validateSkill3, invalid children-skill's skill-type. skill3:{alias}, children-skill-{nth}:{child_alias}, skill-type:{st_name}"
                    ),
                );
                ok = false;
                continue;
            }
            let flow_type = child.i8_at(213);
            if flow_type != SKILL_FLOW_TYPE_DIRECTLY_SIMSLOT {
                let ft_name = flow_type_name(flow_type);
                fail(
                    dc,
                    format_args!(
                        "validateSkill3, children-skill's flowtype is not directly-simslot. skill3:{alias}, children-skill-{nth}:{child_alias}, flowtype:{ft_name}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x4000_0000 }
}

/// PDB: `Data::validateSkillBuildUp` (GameDaemon 0x65b630).
///
/// Walks table 190. Checks `parent_skill3_id != 0` (+8), `required_build_up_point[0..max_level]` (+25) and
/// `skill_modify_info[0..max_level]` (+56) against table 200 (subtype 0 at +2), and verifies that all parent and
/// child variations returned by [`DataManager::find_skill3_keys`] and [`DataManager::find_skill_children`] have
/// active subtype 0 in table 188. Returns 0 or `0x4_0000_0000`.
pub fn validate_skill_build_up(dc: &mut DebugChecker, dm: &DataManager, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SKILL_BUILD_UP_LOADER_DEF) {
        let parent_id = rec.i32_at(8);
        let alias = wide_text(rec.alias());
        if parent_id == 0 {
            fail(
                dc,
                format_args!(
                    "validate skill-build-up, invalid parent-skill3-id, alias:{alias}, parent-skill3-id:0"
                ),
            );
            ok = false;
        }
        // BUG(fixed): 0x65b630: iterates `0..max_level` without clamping `max_level <= 15`. Fix: cap at 15. Client
        // sees: no out-of-bounds read on invalid XML.
        let max_level = usize::try_from(rec.i8_at(24)).unwrap_or(0).min(15);
        for i in 0..max_level {
            let nth = i + 1;
            if rec.i8_at(25 + i) <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validate skill-build-up, check max-level and required-build-up-point-{nth}, alias:{alias}, parent-skill3-id:{parent_id}"
                    ),
                );
                ok = false;
            }
            if tables
                .find(SKILL_MODIFY_INFO_LOADER_DEF, rec.u64_at(56 + 8 * i))
                .is_none()
            {
                fail(
                    dc,
                    format_args!(
                        "validate skill-build-up, can not find skill-modify-info-{nth}, alias:{alias}, parent-skill3-id:{parent_id}"
                    ),
                );
                ok = false;
            }
        }

        for key in dm.find_skill3_keys(parent_id, |tbl, k| tables.find(tbl, k).is_some()) {
            if let Some(skill3) = tables.find(SKILL3_LOADER_DEF, key)
                && skill3.i16_at(2) != 0
            {
                let sid = skill3.i32_at(8);
                let var = skill3.i8_at(12);
                fail(
                    dc,
                    format_args!(
                        "validate skill-build-up, not active skill, alias:{alias}, parent-skill3-id:{sid}, skill-variation-id:{var}"
                    ),
                );
                ok = false;
            }
        }

        for child_id in dm.find_skill_children(parent_id) {
            for ckey in dm.find_skill3_keys(child_id, |tbl, k| tables.find(tbl, k).is_some()) {
                if let Some(skill3) = tables.find(SKILL3_LOADER_DEF, ckey)
                    && skill3.i16_at(2) != 0
                {
                    let sid = skill3.i32_at(8);
                    let var = skill3.i8_at(12);
                    fail(
                        dc,
                        format_args!(
                            "validate skill-build-up, not active skill, alias:{alias}, parent-skill3-id:{parent_id}, child-skill-id:{sid}, child-skill-variation-id:{var}"
                        ),
                    );
                    ok = false;
                }
            }
        }

        for i in 0..max_level {
            let nth = i + 1;
            let mod_key = rec.u64_at(56 + 8 * i);
            if mod_key != 0 && rec.i8_at(25 + i) == 0 {
                fail(
                    dc,
                    format_args!(
                        "validate skill-build-up, required-build-up-point-{nth} is zero, alias:{alias}, parent-skill3-id:{parent_id}"
                    ),
                );
                ok = false;
            }
            if mod_key != 0 {
                match tables.find(SKILL_MODIFY_INFO_LOADER_DEF, mod_key) {
                    None => {
                        fail(
                            dc,
                            format_args!(
                                "validate skill-build-up, cannot find skill-modify-info, alias:{alias}, skill-modify-info-{nth}:0x{mod_key:x}"
                            ),
                        );
                        ok = false;
                    }
                    Some(modify) if modify.i16_at(2) != 0 => {
                        let mod_alias = wide_text(modify.alias());
                        fail(
                            dc,
                            format_args!(
                                "validate skill-build-up, skill-modify-info sub-type is not normal, alias:{alias}, skill-modify-info-{nth}:0x{mod_key:x}, skill-modify-info alias:{mod_alias}"
                            ),
                        );
                        ok = false;
                    }
                    Some(_) => {}
                }
            }
        }
    }
    if ok { 0 } else { 0x4_0000_0000 }
}

/// PDB: `Data::validateSkillSkin` (GameDaemon 0x65a3f0).
///
/// Walks table 204. Requires `id` (+8) in `1..=1000` for `skill_skin_type == 1` (+24), `1001..=2000` for type 2,
/// `2001..=3000` for type 3, and rejects other types. Returns 0 or `0x1_0000`.
pub fn validate_skill_skin(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SKILL_SKIN_LOADER_DEF) {
        let id = rec.i16_at(8);
        match rec.i8_at(24) {
            1 => {
                if !(1..=1000).contains(&id) {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-skin, use-grocery type skill skin must have id within range [1, 1000]"
                        ),
                    );
                    ok = false;
                }
            }
            2 => {
                if !(1001..=2000).contains(&id) {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-skin, equip-item type skill skin must have id within range [1001, 2000]"
                        ),
                    );
                    ok = false;
                }
            }
            3 => {
                if !(2001..=3000).contains(&id) {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-skin, equip-set-item type skill skin must have id within range [2001, 3000]"
                        ),
                    );
                    ok = false;
                }
            }
            _ => {
                fail(
                    dc,
                    format_args!("validate skill-skin, skill skin must have id within range [1, 3000]"),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x1_0000 }
}

/// PDB: `Data::validateSkillSystematization` (GameDaemon 0x65d660).
///
/// Walks table 188. For every skill whose `id` (+8) appears in parent table 197 (`parent_skill_id` at +16),
/// requires `(parent_skill_id, variation_id)` (+12) in table 188 and requires every non-zero `systematization`
/// (+56, up to 16) of the parent to appear on the child. Returns 0 or `0x800_0000_0000`.
// ❓ Two failure format strings (`aDataDataValida_458`, `aDataDataValida_113`) are not in the lift cache; the lift
// wordings are kept.
pub fn validate_skill_systematization(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SKILL3_LOADER_DEF) {
        let id = rec.i32_at(8);
        let variation = rec.i8_at(12);
        let id_key = u64::from(id.cast_unsigned());
        let Some(parent_def) = tables.find(SKILL_SYSTEMATIZATION_PARENT_LOADER_DEF, id_key) else {
            continue;
        };
        let parent_id = parent_def.i32_at(16);
        let parent_key = u64::from(parent_id.cast_unsigned()) | (u64::from(variation.cast_unsigned()) << 32);
        let Some(parent) = tables.find(SKILL3_LOADER_DEF, parent_key) else {
            fail(
                dc,
                format_args!(
                    "validate skill systematization, not found parent skill, skill-id:{id}, variation-id:{variation}, parent-skill-id:{parent_id}"
                ),
            );
            ok = false;
            continue;
        };
        for i in 0..16_usize {
            let p_sys = parent.u64_at(56 + 8 * i);
            if p_sys == 0 {
                break;
            }
            let has_sys = (0..16_usize)
                .map(|n| rec.u64_at(56 + 8 * n))
                .take_while(|&v| v != 0)
                .any(|v| v == p_sys);
            if !has_sys {
                let nth = i + 1;
                let pk_hex = fmt_alt_hex(p_sys);
                fail(
                    dc,
                    format_args!(
                        "validate skill systematization, child skill has no systematization of parent skill, skill-id:{id}, variation-id:{variation}, parent-skill-id:{parent_id}, parent systematization-{nth}:{pk_hex}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x800_0000_0000 }
}

/// PDB: `Data::validateSkillTrainingRoomGroup` (GameDaemon 0x655e70).
///
/// Walks table 209. Validates up to 8 `subject` keys (+24) against table 210 (`subtype` at +2) according to
/// `has_reward` (+17), `group_id` (+8 <= 2000 vs > 2000), and `has_job` (+16). Returns 0 or 128.
pub fn validate_skill_training_room_group(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SKILL_TRAINING_ROOM_GROUP_LOADER_DEF) {
        let group_id = rec.i32_at(8);
        let has_job = rec.i8_at(16);
        let has_reward = rec.i8_at(17);
        let mut subject_count = 0_i8;
        for i in 0..8_usize {
            let subj_key = rec.u64_at(24 + 8 * i);
            if subj_key == 0 {
                continue;
            }
            // BUG(fixed): 0x655e70: dereferences null `subject` when `Find` returns null. Fix: skip the missing
            // subject as the lift does. Client sees: no daemon crash.
            let Some(subject) = tables.find(SKILL_TRAINING_ROOM_SUBJECT_LOADER_DEF, subj_key) else {
                let subj_id = low_int(subj_key);
                fail(
                    dc,
                    format_args!(
                        "validate skill-training-room-group, invalid subject data, group data id:{group_id}, subject data id:{subj_id}"
                    ),
                );
                ok = false;
                continue;
            };
            subject_count = subject_count.wrapping_add(1);
            let subtype = subject.i16_at(2);
            if has_reward == 0 {
                if group_id <= 2000 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, invalid group data id, has-reward:no, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
                if subj_key <= 0x7D0 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, invalid subject data id, has-reward:no, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
                if subtype != 1 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, class training mode only can have reward, has-reward:no, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
            } else {
                if group_id > 2000 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, invalid group data id, has-reward:yes, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
                if subj_key > 0x7D0 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, invalid subject data id, has-reward:yes, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
                if subtype != 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, class training mode only can have reward,  has-reward:yes, group data id:{group_id}, subtype:{subtype}"
                        ),
                    );
                    ok = false;
                }
                if has_job == 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-training-room-group, do not exist job field, group data id:{group_id}"
                        ),
                    );
                    ok = false;
                }
            }
            if subject_count == 0 {
                fail(
                    dc,
                    format_args!(
                        "validate skill-training-room-group, do not exist subject data, group data id:{group_id}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 128 }
}

/// Packed `(id, variation_id)` entry stored by [`validate_skill_trait_each_job`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Skill3TraitKey {
    key: u64,
    id: u32,
    variation_id: i8,
}

/// PDB: `Data::validateSkillTraitEachJob` (GameDaemon 0x65bc60).
///
/// Validates all table-211 skill trait records for `job` (`fixed_skill3_id[64]` at +24, `variable_skill3_id[32]`
/// at +280, `variable_skill3_variation_id[32]` at +408) and checks every odd positive combination sum across tiers
/// `0..6` against table 188 and [`DataManager::find_skill_children`].
// ❓ `CreatureProperty::JOB_NAMES` is empty in the lift (`job_name` closure is passed), and the array member names
// of `Data::SkillTraitRecord` in `datamanager_cpp_3.cpp` are lift names.
// BUG(fixed): 0x65bc60: indexes `fixedSkillList[jobStyle]`, `variableSkillIdList[jobStyle]`, and
// `variableSkills[jobStyle][tier][tierVariation]` without range checks, and leaves `fixedSkillIds[64]`
// uninitialized at entry. Fix: zero-init `fixed_skill_ids` and range-guard `job_style` (`0..10`), `tier` (`0..6`),
// and `tier_variation` (`0..4`). Client sees: no daemon crash on out-of-range XML.
pub fn validate_skill_trait_each_job(
    dc: &mut DebugChecker,
    dm: &DataManager,
    tables: &RawTables,
    job: i32,
    job_name: &impl Fn(i32) -> String,
) -> bool {
    let mut ok = true;
    let mut fixed_skill_list: [BTreeSet<u32>; 10] = std::array::from_fn(|_| BTreeSet::new());
    let mut variable_skill_id_list: [BTreeSet<u32>; 10] = std::array::from_fn(|_| BTreeSet::new());
    let mut fixed_skill_ids = [0_u32; 64];
    let mut variable_skills = vec![[[[Skill3TraitKey::default(); 32]; 4]; 6]; 10];

    for (_, rec) in tables.snapshot(SKILL_TRAIT_LOADER_DEF) {
        if i32::from(rec.i8_at(8)) != job {
            continue;
        }
        let job_style = rec.i8_at(9);
        let tier = rec.i8_at(10);
        let tier_variation = rec.i8_at(11);
        let alias = wide_text(rec.alias());
        if tier == 0 && tier_variation != 1 {
            fail(
                dc,
                format_args!(
                    "validate skill-trait-for-each, invalid tier 0, alias:{alias}, tier:0, tierVariation:{tier_variation}"
                ),
            );
            ok = false;
            continue;
        }
        let js_idx = usize::try_from(job_style).ok().filter(|&v| v < 10);

        for i in 0..64_usize {
            let fixed_id = rec.u32_at(24 + 4 * i);
            if fixed_id == 0 {
                continue;
            }
            let mut duplicated = false;
            for (j, &prev_id) in fixed_skill_ids.iter().take(i).enumerate() {
                if prev_id == fixed_id {
                    let j1 = j + 1;
                    let i1 = i + 1;
                    fail(
                        dc,
                        format_args!(
                            "validate skill-trait, duplicated fixed-skill3-id, alias:{alias}, fixed-skill3-id-{j1}:{prev_id}, fixed-skill3-id-{i1}:{fixed_id}"
                        ),
                    );
                    ok = false;
                    duplicated = true;
                }
            }
            if duplicated {
                continue;
            }

            let mut children_ok = true;
            for child_id in dm.find_skill_children(fixed_id.cast_signed()) {
                let child_key = u64::from(child_id.cast_unsigned()) | 0x1_0000_0000;
                if tables.find(SKILL3_LOADER_DEF, child_key).is_none() {
                    let fid_i32 = fixed_id.cast_signed();
                    fail(
                        dc,
                        format_args!(
                            "validate skill-trait, not found fixed-skill3, fixed-skill3-id:{fid_i32}, variation-id:1, child-skill3:{child_id}"
                        ),
                    );
                    ok = false;
                    children_ok = false;
                }
            }

            let fixed_key = u64::from(fixed_id) | 0x1_0000_0000;
            if tables.find(SKILL3_LOADER_DEF, fixed_key).is_some() {
                if children_ok {
                    if let Some(slot) = fixed_skill_ids.get_mut(i) {
                        *slot = fixed_id;
                    }
                    if let Some(js) = js_idx
                        && let Some(set) = fixed_skill_list.get_mut(js)
                    {
                        set.insert(fixed_id);
                    }
                }
            } else {
                let fid_i32 = fixed_id.cast_signed();
                fail(
                    dc,
                    format_args!(
                        "validate skill-trait, not found fixed-skill3, fixed-skill3-id:{fid_i32}, variation-id:1"
                    ),
                );
                ok = false;
            }
        }

        for i in 0..32_usize {
            let var_id = rec.u32_at(280 + 4 * i);
            let var_variation = rec.i8_at(408 + i);
            let nth = i + 1;
            let vid_i32 = var_id.cast_signed();
            if var_id != 0 {
                if var_variation == 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate skill-trait, invalid variable-skill3, alias:{alias}, variable-skill3-id-{nth}:{vid_i32}, variable-skill3-variation-id-{nth}:0"
                        ),
                    );
                    ok = false;
                    continue;
                }
            } else {
                if var_variation == 0 {
                    continue;
                }
                fail(
                    dc,
                    format_args!(
                        "validate skill-trait, invalid variable-skill3, alias:{alias}, variable-skill3-id-{nth}:0, variable-skill3-variation-id-{nth}:{var_variation}"
                    ),
                );
                ok = false;
                continue;
            }

            if js_idx
                .and_then(|js| fixed_skill_list.get(js))
                .is_some_and(|set| set.contains(&var_id))
            {
                fail(
                    dc,
                    format_args!(
                        "validate skill-trait, duplicated fixed/variable-skill3-id, alias:{alias}, variable-skill3-id-{nth}:{vid_i32}"
                    ),
                );
                ok = false;
                continue;
            }

            let variation_i32 = i32::from(var_variation);
            if ((variation_i32.wrapping_sub(1)) & variation_i32) != 0 || variation_i32 > 64 {
                fail(
                    dc,
                    format_args!(
                        "validate skill-trait, invalid variable-skill3-variation-id, alias:{alias}, variable-skill3-variation-id-{nth}:{variation_i32}"
                    ),
                );
                ok = false;
                continue;
            }

            let entry = Skill3TraitKey {
                key: u64::from(var_id) | (u64::from(var_variation.cast_unsigned()) << 32),
                id: var_id,
                variation_id: var_variation,
            };

            if let Some(js) = js_idx
                && let Some(js_grid) = variable_skills.get_mut(js)
            {
                for (other_tier, tier_grid) in js_grid.iter().enumerate() {
                    if i32::try_from(other_tier).ok() == Some(i32::from(tier)) {
                        continue;
                    }
                    for other_tier_var in 1..4_usize {
                        if let Some(slots) = tier_grid.get(other_tier_var)
                            && slots.iter().any(|s| s.key == entry.key)
                        {
                            fail(
                                dc,
                                format_args!(
                                    "validate skill-trait, duplicated variable-skill3-id/variation-id, alias:{alias}, otherTier:{other_tier}, otherTierVar:{other_tier_var}, variable-skill3-id-{nth}:{vid_i32}, variable-skill3-variation-id-{nth}:{variation_i32}"
                                ),
                            );
                            ok = false;
                        }
                    }
                }
                if let Ok(t_idx) = usize::try_from(tier)
                    && let Ok(tv_idx) = usize::try_from(tier_variation)
                    && let Some(slot) = js_grid
                        .get_mut(t_idx)
                        .and_then(|tg| tg.get_mut(tv_idx))
                        .and_then(|arr| arr.get_mut(i))
                {
                    *slot = entry;
                }
                if let Some(vset) = variable_skill_id_list.get_mut(js) {
                    vset.insert(var_id);
                }
            }
        }
    }

    let mut prev_sum = Vec::new();
    for job_style in 0..10_usize {
        let Some(vset) = variable_skill_id_list.get(job_style) else {
            continue;
        };
        let Some(js_grid) = variable_skills.get(job_style) else {
            continue;
        };
        for &skill3_id in vset {
            let skill3_id_i32 = skill3_id.cast_signed();
            prev_sum.clear();
            let children = dm.find_skill_children(skill3_id_i32);
            let s0 = 1_usize;
            for s1 in 1..4_usize {
                for s2 in 1..4_usize {
                    for s3 in 1..4_usize {
                        for s4 in 1..4_usize {
                            for s5 in 1..4_usize {
                                let picks = [s0, s1, s2, s3, s4, s5];
                                let mut selected_vars = [0_i8; 6];
                                for t in 0..6_usize {
                                    let tv = picks[t];
                                    if let Some(slots) = js_grid.get(t).and_then(|tg| tg.get(tv)) {
                                        for entry in slots {
                                            if entry.key != 0 && entry.id == skill3_id {
                                                selected_vars[t] = entry.variation_id;
                                                break;
                                            }
                                        }
                                    }
                                }
                                let sum_var = selected_vars.iter().fold(0_i8, |acc, &v| acc.wrapping_add(v));
                                if sum_var <= 0 || sum_var % 2 != 1 || prev_sum.contains(&sum_var) {
                                    continue;
                                }
                                prev_sum.push(sum_var);
                                let sum_u64 = u64::from(sum_var.cast_unsigned()) << 32;
                                let jname = job_name(job);
                                for &child_id in &children {
                                    let child_key = u64::from(child_id.cast_unsigned()) | sum_u64;
                                    if tables.find(SKILL3_LOADER_DEF, child_key).is_none() {
                                        fail(
                                            dc,
                                            format_args!(
                                                "validate skill-trait, not found skill3 data, job:{jname}, job-style:{job_style}, skill3-id:{skill3_id_i32}, sumVariationId:{sum_var}, selected:[{s0},{s1},{s2},{s3},{s4},{s5}], child-skill3-id:{child_id}"
                                            ),
                                        );
                                        ok = false;
                                    }
                                }
                                let skill_key = u64::from(skill3_id) | sum_u64;
                                if tables.find(SKILL3_LOADER_DEF, skill_key).is_none() {
                                    fail(
                                        dc,
                                        format_args!(
                                            "validate skill-trait, not found skill3 data, job:{jname}, job-style:{job_style}, skill3-id:{skill3_id_i32}, sumVariationId:{sum_var}, selected:[{s0},{s1},{s2},{s3},{s4},{s5}]"
                                        ),
                                    );
                                    ok = false;
                                }
                                tracing::debug!(
                                    "[data], validate skill-trait, job:{jname}, job-style:{job_style}, skill3-id:{skill3_id_i32}, sumVariationId:{sum_var}, selectedValue:[{},{},{},{},{},{}], selected:[{s0},{s1},{s2},{s3},{s4},{s5}]",
                                    selected_vars[0],
                                    selected_vars[1],
                                    selected_vars[2],
                                    selected_vars[3],
                                    selected_vars[4],
                                    selected_vars[5]
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    ok
}

/// PDB: `Data::validateSkillTrait` (GameDaemon 0x65ccb0).
///
/// Runs [`validate_skill_trait_each_job`] across jobs `1..15` and logs completion with `elapsed_ms`. Returns 0 or
/// `0x8_0000_0000`.
pub fn validate_skill_trait(
    dc: &mut DebugChecker,
    dm: &DataManager,
    tables: &RawTables,
    elapsed_ms: i64,
    job_name: &impl Fn(i32) -> String,
) -> u64 {
    let mut ok = true;
    for job in 1..15_i32 {
        if !validate_skill_trait_each_job(dc, dm, tables, job, job_name) {
            ok = false;
        }
    }
    tracing::debug!("[data], validateSkillTrait, Complete, {elapsed_ms}ms");
    if ok { 0 } else { 0x8_0000_0000 }
}

/// PDB: `Data::validateSlateScroll` (GameDaemon 0x65e3d0).
///
/// Walks table 212. Validates up to 5 `ingredient_item` slots (+24, counts +64 > 0) and optional `secondary_cash`
/// (+80) against item table 114, `ingredient_money >= 0` (+72), and at least one cost (`item[0] != 0`, `money > 0`,
/// or `cash != 0`), then initializes `slate_cache` with the row count. Returns 0 or `0x4_0000_0000_0000`.
pub fn validate_slate_scroll(
    dc: &mut DebugChecker,
    tables: &RawTables,
    slate_cache: &mut SlateRelationCache,
) -> u64 {
    let mut ok = true;
    let mut rowcnt = 0_i64;
    for (_, rec) in tables.snapshot(SLATE_SCROLL_LOADER_DEF) {
        let key = rec.i64_at(8);
        let alias = wide_text(rec.alias());
        for i in 0..5_usize {
            let item_key = rec.u64_at(24 + 8 * i);
            if item_key == 0 {
                break;
            }
            let seq = i + 1;
            if tables
                .find(crate::data_postproc::ITEM_LOADER_DEF, item_key)
                .is_none()
            {
                fail(
                    dc,
                    format_args!(
                        "validateSlateScroll; cannot found ingredient item data, key:{key}, alias:{alias}, seq:{seq}, itemKey:{}",
                        item_key.cast_signed()
                    ),
                );
                ok = false;
            }
            let count = rec.i8_at(64 + i);
            if count <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validateSlateScroll; invalid ingredient item count, key:{key}, alias:{alias}, seq:{seq}, itemCount:{count}"
                    ),
                );
                ok = false;
            }
        }
        let money = rec.i32_at(72);
        if money < 0 {
            fail(
                dc,
                format_args!(
                    "validateSlateScroll; invalid ingredient money, key:{key}, alias:{alias}, money:{money}"
                ),
            );
            ok = false;
        }
        let cash = rec.u64_at(80);
        if cash != 0 && tables.find(crate::data_postproc::ITEM_LOADER_DEF, cash).is_none() {
            fail(
                dc,
                format_args!(
                    "validateSlateScroll; cannot found cash item data, key:{key}, alias:{alias}, itemKey:{}",
                    cash.cast_signed()
                ),
            );
            ok = false;
        }
        if rec.u64_at(24) == 0 && money <= 0 && cash == 0 {
            fail(
                dc,
                format_args!("validateSlateScroll; no costs, key:{key}, alias:{alias}"),
            );
            ok = false;
        }
        rowcnt = rowcnt.wrapping_add(1);
    }
    slate_cache.init(rowcnt);
    if ok { 0 } else { 0x4_0000_0000_0000 }
}

/// PDB: `Data::validateSlateScrollStone` (GameDaemon 0x65e6e0).
///
/// Walks table 213. Requires `scroll` (+16) in table 212 and `stone` (+24) in table 214, and adds valid pairs to
/// `slate_cache`. Returns 0 or `0x8_0000_0000_0000`.
pub fn validate_slate_scroll_stone(
    dc: &mut DebugChecker,
    tables: &RawTables,
    slate_cache: &mut SlateRelationCache,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SLATE_SCROLL_STONE_LOADER_DEF) {
        let key = rec.i64_at(8);
        let scroll_key = rec.u64_at(16);
        let stone_key = rec.u64_at(24);
        let scroll = tables.find(SLATE_SCROLL_LOADER_DEF, scroll_key);
        if scroll.is_none() {
            fail(
                dc,
                format_args!(
                    "validateSlateScrollStone; cannot found scroll data, key:{key}, scroll-id:{}",
                    scroll_key.cast_signed()
                ),
            );
            ok = false;
        }
        let stone = tables.find(SLATE_STONE_LOADER_DEF, stone_key);
        if stone.is_none() {
            // BUG(fixed): 0x65e6e0: the original dereferences `scroll->alias` even when `scroll` is null. Fix:
            // format `"(null)"` when `scroll` is missing, matching the lift guard. Client sees: no daemon crash.
            let scroll_alias = scroll.map_or_else(|| "(null)".to_owned(), |s| wide_text(s.alias()));
            fail(
                dc,
                format_args!(
                    "validateSlateScrollStone; cannot found stone data, key:{key}, scroll-alias:{scroll_alias}, stone-id:{}",
                    stone_key.cast_signed()
                ),
            );
            ok = false;
        }
        if let (Some(_), Some(st)) = (scroll, stone) {
            slate_cache.add_stone_cache(scroll_key.cast_signed(), st.i16_at(8), st.i8_at(24));
        }
    }
    if ok { 0 } else { 0x8_0000_0000_0000 }
}

/// PDB: `Data::validateSlateStone` (GameDaemon 0x65e8c0).
///
/// Walks table 214. Each non-zero `modify_ability` (+26..+30, terminated by 0) must be in `1..30`. Returns 0 or
/// `0x10_0000_0000_0000`.
pub fn validate_slate_stone(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SLATE_STONE_LOADER_DEF) {
        let key = rec.i64_at(8);
        let alias = wide_text(rec.alias());
        for i in 0..4_usize {
            let ability = rec.i8_at(26 + i);
            if ability == 0 {
                break;
            }
            if !(1..30).contains(&ability) {
                let seq = i + 1;
                fail(
                    dc,
                    format_args!(
                        "validateSlateStone; cannot found modify ability sequence, key:{key}, alias:{alias}, seq:{seq}, modifyAbility:{ability}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x10_0000_0000_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_postproc::ITEM_LOADER_DEF;
    use crate::raw_record::RawRecord;

    #[test]
    fn validate_skill3_build_up_skin_systematization_and_training_room() {
        let mut dc = DebugChecker::default();
        let mut dm = DataManager::default();
        let mut t = RawTables::default();

        // Skill3: valid parent + child.
        let mut child_ok = RawRecord::zeroed(800);
        child_ok.set_i16_at(2, 0);
        child_ok.set_i32_at(8, 200);
        child_ok.set_i8_at(12, 1);
        child_ok.set_i8_at(213, 3);
        child_ok.set_i8_at(214, 1);
        child_ok.set_u64_at(56, 7);

        let mut parent_ok = RawRecord::zeroed(800);
        parent_ok.set_i16_at(2, 0);
        parent_ok.set_i32_at(8, 100);
        parent_ok.set_i8_at(12, 1);
        parent_ok.set_u64_at(56, 7);
        parent_ok.set_u64_at(360, 200 | (1 << 32));
        parent_ok.set_i8_at(783, 3);
        parent_ok.set_i8_at(784, 1);
        parent_ok.set_i8_at(785, 2);
        t.insert(
            SKILL3_LOADER_DEF,
            [
                (100 | (1 << 32), parent_ok.clone()),
                (200 | (1 << 32), child_ok.clone()),
            ]
            .into(),
        );
        assert_eq!(validate_skill3(&mut dc, &t), 0);

        let mut child_sub = child_ok.clone();
        child_sub.set_i16_at(2, 1);
        let mut child_st = child_ok.clone();
        child_st.set_i8_at(214, 5);
        let mut child_ft = child_ok;
        child_ft.set_i8_at(213, 0);
        parent_ok.set_i8_at(783, 1);
        parent_ok.set_u64_at(360, 999);
        parent_ok.set_u64_at(368, 201);
        parent_ok.set_u64_at(376, 202);
        parent_ok.set_u64_at(384, 203);
        t.insert(
            SKILL3_LOADER_DEF,
            [
                (100 | (1 << 32), parent_ok),
                (201, child_sub),
                (202, child_st),
                (203, child_ft),
            ]
            .into(),
        );
        assert_eq!(validate_skill3(&mut dc, &t), 0x4000_0000);

        // SkillBuildUp.
        let mut active_skill = RawRecord::zeroed(32);
        active_skill.set_i32_at(8, 100);
        active_skill.set_i8_at(12, 1);
        t.insert(SKILL3_LOADER_DEF, [(100 | (1 << 32), active_skill)].into());
        dm.skill_variation_map.insert(100, [100 | (1 << 32)].into());
        let mod_ok = RawRecord::zeroed(32);
        t.insert(SKILL_MODIFY_INFO_LOADER_DEF, [(50, mod_ok)].into());
        let mut bu = RawRecord::zeroed(180);
        bu.set_i32_at(8, 100);
        bu.set_i8_at(24, 1);
        bu.set_i8_at(25, 2);
        bu.set_u64_at(56, 50);
        t.insert(SKILL_BUILD_UP_LOADER_DEF, [(1, bu)].into());
        assert_eq!(validate_skill_build_up(&mut dc, &dm, &t), 0);

        let mut mod_bad = RawRecord::zeroed(32);
        mod_bad.set_i16_at(2, 1);
        t.insert(SKILL_MODIFY_INFO_LOADER_DEF, [(51, mod_bad)].into());
        let mut passive = RawRecord::zeroed(32);
        passive.set_i16_at(2, 1);
        t.insert(SKILL3_LOADER_DEF, [(100 | (1 << 32), passive)].into());
        let mut bu_bad = RawRecord::zeroed(180);
        bu_bad.set_i8_at(24, 2);
        bu_bad.set_u64_at(56, 51);
        bu_bad.set_u64_at(64, 999);
        t.insert(SKILL_BUILD_UP_LOADER_DEF, [(1, bu_bad)].into());
        assert_eq!(validate_skill_build_up(&mut dc, &dm, &t), 0x4_0000_0000);

        // SkillSkin.
        let mk_skin = |id: i16, ty: i8| {
            let mut r = RawRecord::zeroed(32);
            r.set_i16_at(8, id);
            r.set_i8_at(24, ty);
            r
        };
        t.insert(
            SKILL_SKIN_LOADER_DEF,
            [(1, mk_skin(1, 1)), (2, mk_skin(1500, 2)), (3, mk_skin(2500, 3))].into(),
        );
        assert_eq!(validate_skill_skin(&mut dc, &t), 0);
        t.insert(
            SKILL_SKIN_LOADER_DEF,
            [
                (1, mk_skin(2000, 1)),
                (2, mk_skin(1, 2)),
                (3, mk_skin(1, 3)),
                (4, mk_skin(1, 9)),
            ]
            .into(),
        );
        assert_eq!(validate_skill_skin(&mut dc, &t), 0x1_0000);

        // SkillSystematization.
        let mut p_skill = RawRecord::zeroed(200);
        p_skill.set_i32_at(8, 10);
        p_skill.set_i8_at(12, 1);
        p_skill.set_u64_at(56, 42);
        let mut c_skill = RawRecord::zeroed(200);
        c_skill.set_i32_at(8, 20);
        c_skill.set_i8_at(12, 1);
        c_skill.set_u64_at(56, 42);
        t.insert(
            SKILL3_LOADER_DEF,
            [(10 | (1 << 32), p_skill), (20 | (1 << 32), c_skill.clone())].into(),
        );
        let mut p_def = RawRecord::zeroed(24);
        p_def.set_i32_at(16, 10);
        t.insert(SKILL_SYSTEMATIZATION_PARENT_LOADER_DEF, [(20, p_def)].into());
        assert_eq!(validate_skill_systematization(&mut dc, &t), 0);
        c_skill.set_u64_at(56, 99);
        t.insert(SKILL3_LOADER_DEF, [(20 | (1 << 32), c_skill)].into());
        assert_eq!(validate_skill_systematization(&mut dc, &t), 0x800_0000_0000);

        // SkillTrainingRoomGroup.
        let mut subj0 = RawRecord::zeroed(16);
        subj0.set_i16_at(2, 0);
        let mut subj1 = RawRecord::zeroed(16);
        subj1.set_i16_at(2, 1);
        t.insert(
            SKILL_TRAINING_ROOM_SUBJECT_LOADER_DEF,
            [(100, subj0), (2001, subj1)].into(),
        );
        let mut grp_yes = RawRecord::zeroed(96);
        grp_yes.set_i32_at(8, 10);
        grp_yes.set_i8_at(16, 1);
        grp_yes.set_i8_at(17, 1);
        grp_yes.set_u64_at(24, 100);
        let mut grp_no = RawRecord::zeroed(96);
        grp_no.set_i32_at(8, 2001);
        grp_no.set_u64_at(24, 2001);
        t.insert(
            SKILL_TRAINING_ROOM_GROUP_LOADER_DEF,
            [(1, grp_yes), (2, grp_no)].into(),
        );
        assert_eq!(validate_skill_training_room_group(&mut dc, &t), 0);

        let mut grp_bad = RawRecord::zeroed(96);
        grp_bad.set_i32_at(8, 3000);
        grp_bad.set_i8_at(17, 1);
        grp_bad.set_u64_at(24, 2001);
        grp_bad.set_u64_at(32, 9999);
        t.insert(SKILL_TRAINING_ROOM_GROUP_LOADER_DEF, [(1, grp_bad)].into());
        assert_eq!(validate_skill_training_room_group(&mut dc, &t), 128);
    }

    #[test]
    fn validate_skill_trait_and_slate_tables() {
        let mut dc = DebugChecker::default();
        let mut dm = DataManager::default();
        let mut t = RawTables::default();
        let jn = |j: i32| format!("j{j}");

        // Valid fixed + variable skill trait on job 1, style 0, tier 0, var 1 -> sumVar = 1.
        t.insert(
            SKILL3_LOADER_DEF,
            [
                (10 | (1 << 32), RawRecord::zeroed(16)),
                (20 | (1 << 32), RawRecord::zeroed(16)),
                (21 | (1 << 32), RawRecord::zeroed(16)),
            ]
            .into(),
        );
        dm.skill_children_map.insert(20, [21].into());
        let mut tr = RawRecord::zeroed(450);
        tr.set_i8_at(8, 1);
        tr.set_i8_at(9, 0);
        tr.set_i8_at(10, 0);
        tr.set_i8_at(11, 1);
        tr.set_u32_at(24, 10);
        tr.set_u32_at(280, 20);
        tr.set_i8_at(408, 1);
        t.insert(SKILL_TRAIT_LOADER_DEF, [(1, tr.clone())].into());
        assert_eq!(validate_skill_trait(&mut dc, &dm, &t, 5, &jn), 0);

        // Invalid tier 0 variation, duplicate fixed id, non-power-of-two variable variation, missing child skill.
        let mut tr_bad_tier = RawRecord::zeroed(450);
        tr_bad_tier.set_i8_at(8, 1);
        tr_bad_tier.set_i8_at(11, 2);
        tr.set_u32_at(28, 10); // duplicate fixed
        tr.set_u32_at(284, 30);
        tr.set_i8_at(409, 3); // non-power-of-two
        t.insert(
            SKILL3_LOADER_DEF,
            [(10 | (1 << 32), RawRecord::zeroed(16))].into(),
        );
        t.insert(SKILL_TRAIT_LOADER_DEF, [(1, tr_bad_tier), (2, tr)].into());
        assert_eq!(validate_skill_trait(&mut dc, &dm, &t, 5, &jn), 0x8_0000_0000);

        // SlateScroll, SlateScrollStone, SlateStone.
        t.insert(ITEM_LOADER_DEF, [(100, RawRecord::zeroed(16))].into());
        let mut scroll = RawRecord::zeroed(88);
        scroll.set_i64_at(8, 1);
        scroll.set_u64_at(24, 100);
        scroll.set_i8_at(64, 1);
        t.insert(SLATE_SCROLL_LOADER_DEF, [(1, scroll)].into());

        let mut stone = RawRecord::zeroed(80);
        stone.set_i16_at(8, 7);
        stone.set_i8_at(24, 2);
        stone.set_i8_at(26, 5);
        t.insert(SLATE_STONE_LOADER_DEF, [(10, stone.clone())].into());

        let mut ss = RawRecord::zeroed(32);
        ss.set_i64_at(8, 1);
        ss.set_u64_at(16, 1);
        ss.set_u64_at(24, 10);
        t.insert(SLATE_SCROLL_STONE_LOADER_DEF, [(1, ss)].into());

        let mut cache = SlateRelationCache::default();
        assert_eq!(validate_slate_scroll(&mut dc, &t, &mut cache), 0);
        assert_eq!(cache.scrollcnt, 1);
        assert_eq!(validate_slate_scroll_stone(&mut dc, &t, &mut cache), 0);
        assert_eq!(cache.scrolls.as_ref().map(|v| v[0].stones.len()), Some(1));
        assert_eq!(validate_slate_stone(&mut dc, &t), 0);

        // Error branches on all three slate tables.
        let mut scroll_bad = RawRecord::zeroed(88);
        scroll_bad.set_i32_at(72, -1);
        scroll_bad.set_u64_at(80, 999);
        let scroll_empty = RawRecord::zeroed(88);
        t.insert(
            SLATE_SCROLL_LOADER_DEF,
            [(1, scroll_bad), (2, scroll_empty)].into(),
        );
        assert_eq!(validate_slate_scroll(&mut dc, &t, &mut cache), 0x4_0000_0000_0000);

        let mut ss_bad = RawRecord::zeroed(32);
        ss_bad.set_u64_at(16, 999);
        ss_bad.set_u64_at(24, 999);
        t.insert(SLATE_SCROLL_STONE_LOADER_DEF, [(1, ss_bad)].into());
        assert_eq!(
            validate_slate_scroll_stone(&mut dc, &t, &mut cache),
            0x8_0000_0000_0000
        );

        stone.set_i8_at(26, 30);
        t.insert(SLATE_STONE_LOADER_DEF, [(10, stone)].into());
        assert_eq!(validate_slate_stone(&mut dc, &t), 0x10_0000_0000_0000);
    }
}
