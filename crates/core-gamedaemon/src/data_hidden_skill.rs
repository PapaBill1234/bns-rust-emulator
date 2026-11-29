//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): the skill3 hidden field loader and its
//! stop-next-skill check.
//!
//! LIFT: the C++ reads the skill3 record (loader table 188) at raw byte offsets. The port uses [`RawRecord`].

use std::collections::BTreeMap;

use crate::data_manager::DebugChecker;
use crate::data_manager_load::{data_validation_failure, wide_text};
use crate::raw_record::RawRecord;

/// The `loadHiddenFieldFromSkill3` error bit.
pub const SKILL3_LOAD_ERROR: u64 = 32;

/// LIFT: `Data::SKILL_SKILL_TYPE_NAMES` (rva 0xE9A6C0). The lift keeps only `NONE` at index 0.
// ❓ The PDB strings of the skill type names are not in the lift. The port gives empty text for index 1 up.
fn skill_type_name(skill_type: i8) -> &'static str {
    if skill_type == 0 { "NONE" } else { "" }
}

/// The result of [`load_hidden_stop_next_skill`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopNextSkillResult {
    /// The C++ return value. False when the check failed.
    pub ok: bool,
    /// The C++ `outRelation` reference. 0 when the check failed before the relation test.
    pub relation: i8,
}

/// PDB: `Data::loadHiddenStopNextSkill` (GameDaemon 0x63d740).
///
/// Checks one stop-next-skill key of the skill3 record `parent`. `skills` is the skill3 table (index 188).
/// `result_str` names the hit kind for the log. The relation says how the parent skill type leads to the
/// target skill type (2, 3, 4, 5, 6 or 7). A key of 0 gives ok and relation 0.
pub fn load_hidden_stop_next_skill(
    dc: &mut DebugChecker,
    parent: &RawRecord,
    stop_next_skill_key: u64,
    result_str: &str,
    skills: &BTreeMap<u64, RawRecord>,
) -> StopNextSkillResult {
    let fail = |relation: i8| StopNextSkillResult { ok: false, relation };
    if stop_next_skill_key == 0 {
        return StopNextSkillResult {
            ok: true,
            relation: 0,
        };
    }
    let parent_alias = wide_text(parent.alias());
    let Some(target) = skills.get(&stop_next_skill_key) else {
        let low = stop_next_skill_key.to_le_bytes();
        let id = i32::from_le_bytes([low[0], low[1], low[2], low[3]]);
        let high = low[4].cast_signed();
        data_validation_failure(
            dc,
            format_args!(
                "[data], == DATA VALIDATION FAILURE ==, [skill3 data], validStopNextSkill fail, cannot find occur stop-next-skill-{result_str}. skill3:{parent_alias}, stop-next-skill-{result_str}:{id}/{high}"
            ),
        );
        return fail(0);
    };
    let target_alias = wide_text(target.alias());
    if target.i16_at(2) != 0 {
        data_validation_failure(
            dc,
            format_args!(
                "[data], == DATA VALIDATION FAILURE ==, [skill3 data], validStopNextSkill fail, invalid stop-next-skill-{result_str}'s sub-type. stop-next-skill have to active skill. skill3:{parent_alias}, stop-next-skill-{result_str}:{target_alias}"
            ),
        );
        return fail(0);
    }
    let parent_type = parent.i8_at(214);
    let target_type = target.i8_at(214);
    // LIFT: the C++ test is `type >= 5 && (type <= 9 || (unsigned char)(type - 11) <= 1)`.
    if parent_type >= 5 && (parent_type <= 9 || parent_type.wrapping_sub(11).cast_unsigned() <= 1) {
        data_validation_failure(
            dc,
            format_args!(
                "[data], == DATA VALIDATION FAILURE ==, [skill3 data], validStopNextSkill fail, invalid stop-next-skill-{result_str}. this skill cannot execute next skill. skill3:{parent_alias}, skill-type:{}, stop-next-skill-{result_str}:{target_alias}",
                skill_type_name(parent_type)
            ),
        );
        return fail(0);
    }
    let mut relation: i8 = 1;
    match parent_type {
        0 | 2 => match target_type {
            1 | 3 | 4 => relation = 6,
            2 => relation = 7,
            _ => {}
        },
        1 | 3 | 4 | 10 => match target_type {
            1 | 4 => relation = 3,
            3 => relation = 4,
            2 => relation = 5,
            _ => {}
        },
        _ => {}
    }
    if target_type == 0 || target_type == 5 {
        relation = 2;
    } else if target_type == 10 {
        relation = 3;
    }
    if relation != 1 {
        return StopNextSkillResult { ok: true, relation };
    }
    data_validation_failure(
        dc,
        format_args!(
            "[data], == DATA VALIDATION FAILURE ==, [skill3 data], validStopNextSkill fail, cannot use stop-next-skill-{result_str}. there is no association between parent and stop-next-skill's skill-type.skill3:{parent_alias}, skill-type:{}, stop-next-skill-{result_str}:{target_alias}, skill-type:{}",
            skill_type_name(parent_type),
            skill_type_name(target_type)
        ),
    );
    fail(1)
}

/// LIFT: the stop-skill result groups of a skill3 record: the name, the result flag offset, the key offset and
/// the relation offset. The C++ macro `DM_SKILL3_STOP` expands this once for each group, in this order.
const STOP_GROUPS: [(&str, usize, usize, usize); 8] = [
    ("hit", 1193, 1200, 1208),
    ("critical-hit", 1176, 1184, 1192),
    ("parry", 1209, 1216, 1224),
    ("perfect-parry", 1225, 1232, 1240),
    ("counter", 1241, 1248, 1256),
    ("bounce", 1257, 1264, 1272),
    ("miss", 1273, 1280, 1288),
    ("dodge", 1289, 1296, 1304),
];

/// The three attribute masks of a skill3 record: bits 1..64, 65..128 and 129..192.
fn attribute_masks(rec: &RawRecord) -> [i64; 3] {
    let mut masks = [0_i64; 3];
    for i in 0..8 {
        let v = rec.i16_at(498 + 2 * i);
        if v == 0 {
            continue;
        }
        let low = i32::from(v.to_le_bytes()[0]);
        // LIFT: the C++ shifts `1LL` by an `int`. The x86 `shl` masks the count to 6 bits, so does `wrapping_shl`.
        if v > 64 {
            if v > 128 {
                if v <= 192 {
                    masks[2] |= 1_i64.wrapping_shl((low + 127).cast_unsigned());
                }
            } else {
                masks[1] |= 1_i64.wrapping_shl((low - 65).cast_unsigned());
            }
        } else {
            masks[0] |= 1_i64.wrapping_shl((low - 1).cast_unsigned());
        }
    }
    masks
}

/// PDB: `Data::DataManager::loadHiddenFieldFromSkill3` (GameDaemon 0x63d9c0).
///
/// For each active skill3 record (subtype 0) it fills the attribute masks (+520, +528, +536). Then it checks
/// the eight stop-next-skill groups. A key with a result flag of 0 must be 0, else the loader clears the key and
/// fails. Gives 0 or 32.
pub fn load_hidden_field_from_skill3(dc: &mut DebugChecker, skills: &mut BTreeMap<u64, RawRecord>) -> u64 {
    let mut ok = true;
    let keys: Vec<u64> = skills.keys().copied().collect();
    for key in keys {
        let Some(mut rec) = skills.get(&key).cloned() else {
            continue;
        };
        if rec.i16_at(2) != 0 {
            continue;
        }
        let [lo, mid, hi] = attribute_masks(&rec);
        rec.set_i64_at(520, lo);
        rec.set_i64_at(528, mid);
        rec.set_i64_at(536, hi);
        for (name, result_off, key_off, relation_off) in STOP_GROUPS {
            let stop_key = rec.u64_at(key_off);
            if rec.i8_at(result_off) != 0 || stop_key == 0 {
                let result = load_hidden_stop_next_skill(dc, &rec, stop_key, name, skills);
                rec.set_i8_at(relation_off, result.relation);
                if !result.ok {
                    ok = false;
                }
            } else {
                data_validation_failure(
                    dc,
                    format_args!(
                        "[data], == DATA VALIDATION FAILURE ==, [skill3 data], loadHiddenFieldFromSkill3 fail, stop-skill-result-{name} is n. but occur stop-next-skill-{name}. skill3:{}",
                        wide_text(rec.alias())
                    ),
                );
                rec.set_u64_at(key_off, 0);
                ok = false;
            }
        }
        skills.insert(key, rec);
    }
    if ok { 0 } else { SKILL3_LOAD_ERROR }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(key: u64, skill_type: i8) -> (u64, RawRecord) {
        let mut rec = RawRecord::zeroed(1400).with_alias("s");
        rec.set_i8_at(214, skill_type);
        (key, rec)
    }

    fn table(items: &[(u64, i8)]) -> BTreeMap<u64, RawRecord> {
        items.iter().map(|&(k, t)| skill(k, t)).collect()
    }

    #[test]
    fn zero_key_is_ok_with_relation_zero() {
        let skills = table(&[(1, 0)]);
        let parent = RawRecord::zeroed(1400);
        let mut dc = DebugChecker::default();
        let r = load_hidden_stop_next_skill(&mut dc, &parent, 0, "hit", &skills);
        assert_eq!(
            r,
            StopNextSkillResult {
                ok: true,
                relation: 0
            }
        );
    }

    #[test]
    fn missing_target_and_passive_target_fail() {
        let mut skills = table(&[(1, 0)]);
        let parent = RawRecord::zeroed(1400);
        let mut dc = DebugChecker::default();
        let r = load_hidden_stop_next_skill(&mut dc, &parent, 9, "hit", &skills);
        assert_eq!(
            r,
            StopNextSkillResult {
                ok: false,
                relation: 0
            }
        );
        skills.entry(1).and_modify(|rec| rec.set_i16_at(2, 1));
        let r = load_hidden_stop_next_skill(&mut dc, &parent, 1, "hit", &skills);
        assert_eq!(
            r,
            StopNextSkillResult {
                ok: false,
                relation: 0
            }
        );
        assert_eq!(dc.data_validation_failure_count, 2);
    }

    #[test]
    fn parent_type_that_cannot_chain_fails() {
        let skills = table(&[(1, 0)]);
        for parent_type in [5, 7, 9, 11, 12] {
            let mut parent = RawRecord::zeroed(1400);
            parent.set_i8_at(214, parent_type);
            let mut dc = DebugChecker::default();
            let r = load_hidden_stop_next_skill(&mut dc, &parent, 1, "hit", &skills);
            assert_eq!(
                r,
                StopNextSkillResult {
                    ok: false,
                    relation: 0
                },
                "type {parent_type}"
            );
        }
    }

    #[test]
    fn relation_table() {
        let cases: [(i8, i8, i8); 11] = [
            (0, 1, 6),
            (2, 3, 6),
            (0, 2, 7),
            (1, 4, 3),
            (3, 3, 4),
            (4, 2, 5),
            (10, 10, 3),
            (1, 0, 2),
            (3, 5, 2),
            (0, 0, 2),
            (4, 10, 3),
        ];
        for (parent_type, target_type, expected) in cases {
            let skills = table(&[(1, target_type)]);
            let mut parent = RawRecord::zeroed(1400);
            parent.set_i8_at(214, parent_type);
            let mut dc = DebugChecker::default();
            let r = load_hidden_stop_next_skill(&mut dc, &parent, 1, "hit", &skills);
            assert_eq!(
                r,
                StopNextSkillResult {
                    ok: true,
                    relation: expected
                },
                "{parent_type}/{target_type}"
            );
        }
    }

    #[test]
    fn no_association_fails_with_relation_one() {
        // parent 0, target 6: no rule sets the relation.
        let skills = table(&[(1, 6)]);
        let mut parent = RawRecord::zeroed(1400);
        parent.set_i8_at(214, 0);
        let mut dc = DebugChecker::default();
        let r = load_hidden_stop_next_skill(&mut dc, &parent, 1, "hit", &skills);
        assert_eq!(
            r,
            StopNextSkillResult {
                ok: false,
                relation: 1
            }
        );
    }

    #[test]
    fn attribute_masks_split_into_three_words() {
        let mut rec = RawRecord::zeroed(1400);
        rec.set_i16_at(498, 1);
        rec.set_i16_at(500, 64);
        rec.set_i16_at(502, 65);
        rec.set_i16_at(504, 128);
        rec.set_i16_at(506, 129);
        rec.set_i16_at(508, 192);
        rec.set_i16_at(510, 193);
        let [lo, mid, hi] = attribute_masks(&rec);
        assert_eq!(lo, 1 | (1_i64 << 63));
        assert_eq!(mid, 1 | (1_i64 << 63));
        assert_eq!(hi, 1 | (1_i64 << 63));
    }

    #[test]
    fn loader_sets_masks_relation_and_clears_a_key_without_result_flag() {
        let mut skills = table(&[(1, 0), (2, 1)]);
        // Skill 1: attribute 3, hit result flag set, hit key = skill 2 (type 1; parent 0 gives relation 6).
        if let Some(rec) = skills.get_mut(&1) {
            rec.set_i16_at(498, 3);
            rec.set_i8_at(1193, 1);
            rec.set_u64_at(1200, 2);
            // The parry result flag is 0 but the key is set: the loader clears the key and fails.
            rec.set_u64_at(1216, 2);
        }
        let mut dc = DebugChecker::default();
        let r = load_hidden_field_from_skill3(&mut dc, &mut skills);
        assert_eq!(r, SKILL3_LOAD_ERROR);
        let rec = &skills[&1];
        assert_eq!(rec.i64_at(520), 4);
        assert_eq!(rec.i8_at(1208), 6);
        assert_eq!(rec.u64_at(1216), 0);
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    #[test]
    fn loader_skips_passive_skill_and_gives_zero_when_all_ok() {
        let mut skills = table(&[(1, 0), (2, 1)]);
        skills.entry(2).and_modify(|rec| rec.set_i16_at(2, 1));
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_skill3(&mut dc, &mut skills), 0);
        assert_eq!(dc.data_validation_failure_count, 0);
    }
}
