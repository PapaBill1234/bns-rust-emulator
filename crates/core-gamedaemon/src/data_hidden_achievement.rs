//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the achievement loaders.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::RawTables;
use crate::data_manager::{DataManager, DebugChecker};
use crate::data_manager_load::{SKILL3_LOADER_DEF, wide_text};
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the achievement table.
const ACHIEVEMENT_LOADER_DEF: usize = 3;
/// The loader index of the achievement register table.
const ACHIEVEMENT_REGISTER_LOADER_DEF: usize = 4;
/// The loader index of the effect table.
const EFFECT_LOADER_DEF: usize = 75;
/// The loader index of the table 85 (a record has 4 skill3 keys at +128).
const GROUP_LOADER_DEF: usize = 85;
/// The loader index of the skill table (the skill record has the event bits at +2218).
const SKILL_LOADER_DEF: usize = 154;
/// The loader index of the skill children table.
const SKILL_CHILDREN_LOADER_DEF: usize = 197;
/// The loader index of the table with the event bits at +60.
const EVENT_60_LOADER_DEF: usize = 230;
/// The loader index of the table with the event bits at +768.
const EVENT_768_LOADER_DEF: usize = 248;

/// The effect subtype "completed achievement".
const EFFECT_SUBTYPE_COMPLETED_ACHIEVEMENT: i16 = 620;
/// The register subtype that the client can count up (increment from client).
const REGISTER_SUBTYPE_INCREMENT_FROM_CLIENT: i16 = 56;

/// The text that the log lines of an achievement record share: `achievement-id`, `step`, `job` and `alias`.
fn achievement_head(rec: &RawRecord) -> String {
    format!(
        "achievement-id:{}, step:{}, job:{}, alias:{}",
        rec.i16_at(8),
        rec.i16_at(10),
        rec.i8_at(12),
        wide_text(rec.alias())
    )
}

/// PDB: `Data::DataManager::loadHiddenFieldFromAchievement` (GameDaemon 0x6301e0).
///
/// Table 3 (achievement). It skips a record with +24 not 0. For each other record it checks the completed
/// effect (+176, effect table 75: the effect must have the subtype 620), and it sets the reward kind (+138):
/// 2 for a money reward (+128 above 0 and not a test server), 3 for a +136 above 0, 1 for a reward item. It
/// merges the 2 reward items (+104, counts +120) into the keys at +144 and the counts at +160. A grocery item
/// (+2 is 2) merges when the stack count (+2002) allows. A second reward kind is a failure that gives 4.
/// The other failures only keep the later records from `ok` (the original quirk: `ok = all` per record).
///
/// `test_server_enable` is `GameDaemon::GamedInstance->config->_testServerEnable`. `effect_subtype_name`
/// gives the name of an effect subtype for the log (`Data::EffectRecordSubDefs`).
// ❓ `Data::EffectRecordSubDefs` is not in the lift. The lift prints the placeholder `SUBTYPE`. The port keeps
// the closure.
// BUG: the original sets `ok = all` for each record. A failure of an earlier record (not a duplicate reward)
// does not make the result 4 when the last record is good. The port keeps this.
// ❓ The log line "completed-effect is invalid" has 7 arguments in the format and 5 in the lift. The port prints
// an empty effect alias and the subtype 0 for the 2 missing arguments.
pub fn load_hidden_field_from_achievement(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    test_server_enable: bool,
    effect_subtype_name: &dyn Fn(i16) -> String,
) -> u64 {
    let mut ok = true;
    let mut all = true;
    for (key, mut b) in tables.snapshot(ACHIEVEMENT_LOADER_DEF) {
        if b.u8_at(24) != 0 {
            continue;
        }
        let head = achievement_head(&b);
        let effect_key = b.u64_at(176);
        if effect_key != 0 {
            match tables.find(EFFECT_LOADER_DEF, effect_key) {
                None => {
                    fail(
                        dc,
                        format_args!(
                            "[data], loadHiddenFieldFromAchievement, completed-effect is invalid, {head}, completed-effect:{}, effect alias:, subtype:0",
                            effect_key.cast_signed()
                        ),
                    );
                    all = false;
                }
                Some(effect) if effect.i16_at(2) != EFFECT_SUBTYPE_COMPLETED_ACHIEVEMENT => {
                    fail(
                        dc,
                        format_args!(
                            "[data], loadHiddenFieldFromAchievement, completed-effect required subtype is completed-achievement, achievement-id:{}, step:{}, job:{}, alias:{}, effect alias:{}, subtype:{}",
                            b.i16_at(8),
                            b.i16_at(10),
                            b.i8_at(12),
                            wide_text(b.alias()),
                            wide_text(effect.alias()),
                            effect_subtype_name(effect.i16_at(2))
                        ),
                    );
                    all = false;
                }
                Some(_) => {}
            }
        }
        b.set_u8_at(138, 0);
        let mut rewards = 0_i32;
        if !test_server_enable && b.i64_at(128) > 0 {
            b.set_u8_at(138, 2);
            rewards = 1;
        }
        if b.i16_at(136) > 0 {
            b.set_u8_at(138, 3);
            rewards += 1;
        }
        let mut merged_key = [0_u64; 2];
        let mut merged_count = [0_i16; 2];
        let mut count = 0_usize;
        for i in 0..2_usize {
            let item_key = b.u64_at(104 + 8 * i);
            if item_key == 0 {
                continue;
            }
            let item_count = b.i16_at(120 + 2 * i);
            if item_count == 0 {
                fail(
                    dc,
                    format_args!("loadHiddenFieldFromAchievement, reward item count zero, {head}, index:{i}"),
                );
                all = false;
                continue;
            }
            let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) else {
                fail(
                    dc,
                    format_args!(
                        "loadHiddenFieldFromAchievement, invalid item, {head}, index:{i}, item:{}",
                        item_key.cast_signed()
                    ),
                );
                all = false;
                continue;
            };
            if item.i16_at(2) == 2 {
                let mut merged = false;
                for j in 0..count {
                    let (Some(mk), Some(mc)) = (merged_key.get_mut(j), merged_count.get_mut(j)) else {
                        continue;
                    };
                    if *mk == item.u64_at(8)
                        && i32::from(item.i16_at(2002)) >= i32::from(*mc) + i32::from(item_count)
                    {
                        *mc = mc.wrapping_add(item_count);
                        merged = true;
                        break;
                    }
                }
                if merged {
                    continue;
                }
            } else if item_count != 1 {
                fail(
                    dc,
                    format_args!(
                        "loadHiddenFieldFromAchievement, this item is not grocery but item count more than 2, {head}, index:{i}, item:{}",
                        item_key.cast_signed()
                    ),
                );
                all = false;
                continue;
            }
            if let (Some(mk), Some(mc)) = (merged_key.get_mut(count), merged_count.get_mut(count)) {
                *mk = item.u64_at(8);
                *mc = item_count;
            }
            count += 1;
        }
        if count > 0 {
            b.set_u8_at(138, 1);
            for k in 0..count {
                let (Some(&mk), Some(&mc)) = (merged_key.get(k), merged_count.get(k)) else {
                    continue;
                };
                // BUG: the original does not check the item for null here. The port skips a missing item.
                let Some(item) = tables.find(ITEM_LOADER_DEF, mk) else {
                    continue;
                };
                if item.i16_at(2) == 2 && item.i16_at(2002) < mc {
                    fail(
                        dc,
                        format_args!(
                            "loadHiddenFieldFromAchievement, reward item count over max stack count, {head}, index:{k}, item:{}, count:{mc}, stack-count:{}",
                            wide_text(item.alias()),
                            item.i16_at(2002)
                        ),
                    );
                    all = false;
                }
            }
            rewards += 1;
        }
        for (z, (mk, mc)) in merged_key.iter().zip(merged_count).enumerate() {
            b.set_u64_at(144 + 8 * z, *mk);
            b.set_i16_at(160 + 2 * z, mc);
        }
        if rewards > 1 {
            fail(
                dc,
                format_args!("loadHiddenFieldFromAchievement, duplicate reward, {head}"),
            );
            ok = false;
            all = false;
        } else {
            ok = all;
        }
        tables.put(ACHIEVEMENT_LOADER_DEF, key, b);
    }
    if ok { 0 } else { 4 }
}

impl DataManager {
    /// PDB: `Data::DataManager::loadHiddenFieldFromAchievementRegister` (GameDaemon 0x630840).
    ///
    /// Fills the skill children map (table 197: key +16, value +8) and the skill variation map (table 188:
    /// key and value from +8). Then it walks the achievement register table (4). For each record with a
    /// subtype (+2) of 0 or more, it keeps the "increment from client" flag (+34) only for the subtype 56. Then
    /// it sets event bits in the skill, skill3, effect and other tables by the subtype. Gives 0.
    // ❓ The log line of the invalid subtype takes the id at +8 (not visible in the pseudocode of the lift).
    pub fn load_hidden_field_from_achievement_register(&mut self, tables: &mut RawTables) -> u64 {
        for (_, rec) in tables.snapshot(SKILL_CHILDREN_LOADER_DEF) {
            self.skill_children_map
                .entry(rec.i32_at(16))
                .or_default()
                .push(rec.i32_at(8));
        }
        for (_, rec) in tables.snapshot(SKILL3_LOADER_DEF) {
            self.skill_variation_map
                .entry(rec.i32_at(8))
                .or_default()
                .push(rec.u64_at(8));
        }
        for (key, mut rec) in tables.snapshot(ACHIEVEMENT_REGISTER_LOADER_DEF) {
            let subtype = rec.i16_at(2);
            if subtype < 0 {
                continue;
            }
            if subtype == REGISTER_SUBTYPE_INCREMENT_FROM_CLIENT {
                rec.set_u8_at(34, 1);
            } else if rec.u8_at(34) != 0 {
                tracing::error!(
                    "[datamanager], cannot set increment-from-client; invalid subtype, alias:{}, id:{}, subtype:{subtype}",
                    wide_text(rec.alias()),
                    rec.i16_at(8)
                );
                rec.set_u8_at(34, 0);
            }
            match subtype {
                1 => {
                    if let Some(sk) = tables.find_mut(SKILL_LOADER_DEF, rec.u64_at(48))
                        && sk.u64_at(40) != 0
                    {
                        let bit = if rec.u8_at(56) == 1 { 0x10 } else { 1 };
                        or_u16(sk, 2218, bit);
                    }
                }
                2 => or_each_key(tables, SKILL_LOADER_DEF, &rec, 48, 8, 2218, 2),
                0xA => {
                    self.add_skill_achievement_event(tables, &ints_at(&rec, 48), &flags_at(&rec, 80), 1);
                    or_each_key(tables, SKILL_LOADER_DEF, &rec, 88, 4, 2218, 4);
                }
                0xB => {
                    let shift = match rec.u8_at(96) {
                        0 => 1,
                        1 => 2,
                        2 => 3,
                        _ => {
                            tables.put(ACHIEVEMENT_REGISTER_LOADER_DEF, key, rec);
                            continue;
                        }
                    };
                    let Some(sk) = tables.find_mut(SKILL3_LOADER_DEF, rec.u64_at(48)) else {
                        tables.put(ACHIEVEMENT_REGISTER_LOADER_DEF, key, rec);
                        continue;
                    };
                    let bit = 1_i16 << shift;
                    or_u16(sk, 204, bit.cast_unsigned());
                    self.add_skill_achievement_event(tables, &ints_at(&rec, 56), &flags_at(&rec, 88), bit);
                }
                0xE => {
                    let skill3_keys: Vec<u64> = tables
                        .find(GROUP_LOADER_DEF, rec.u64_at(48))
                        .map(|grp| (0..4).map(|n| grp.u64_at(128 + 8 * n)).collect())
                        .unwrap_or_default();
                    for k in skill3_keys {
                        if let Some(sk) = tables.find_mut(SKILL3_LOADER_DEF, k) {
                            or_u16(sk, 204, 1);
                        }
                    }
                    if let Some(sk) = tables.find_mut(SKILL_LOADER_DEF, rec.u64_at(56)) {
                        or_u16(sk, 2218, 4);
                    }
                }
                0x14 => or_each_key(tables, EVENT_768_LOADER_DEF, &rec, 48, 8, 768, 1),
                0x16 => {
                    if let Some(e) = tables.find_mut(EVENT_60_LOADER_DEF, rec.u64_at(48)) {
                        or_u16(e, 60, 1);
                    }
                }
                0x19 | 0x1A => or_each_key(tables, SKILL_LOADER_DEF, &rec, 48, 8, 2218, 8),
                _ => {}
            }
            tables.put(ACHIEVEMENT_REGISTER_LOADER_DEF, key, rec);
        }
        0
    }
}

/// Sets `bits` in the 16 bit field at `off` of a record.
fn or_u16(rec: &mut RawRecord, off: usize, bits: u16) {
    let value = rec.u16_at(off) | bits;
    rec.set_u16_at(off, value);
}

/// For `n` keys at `keys_off` of `rec`: sets `bits` at `field_off` in the record of the table `index`.
fn or_each_key(
    tables: &mut RawTables,
    index: usize,
    rec: &RawRecord,
    keys_off: usize,
    n: usize,
    field_off: usize,
    bits: u16,
) {
    for i in 0..n {
        if let Some(target) = tables.find_mut(index, rec.u64_at(keys_off + 8 * i)) {
            or_u16(target, field_off, bits);
        }
    }
}

/// The 8 skill ids (`int[8]`) at `off`.
fn ints_at(rec: &RawRecord, off: usize) -> [i32; 8] {
    core::array::from_fn(|i| rec.i32_at(off + 4 * i))
}

/// The 8 include flags (`bool[8]`) at `off`.
fn flags_at(rec: &RawRecord, off: usize) -> [bool; 8] {
    core::array::from_fn(|i| rec.u8_at(off + i) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subtype_name(subtype: i16) -> String {
        format!("sub{subtype}")
    }

    fn achievement() -> RawRecord {
        let mut r = RawRecord::zeroed(184).with_alias("ach");
        r.set_i16_at(8, 1);
        r
    }

    fn item(kind: i16, key: u64, stack: i16) -> RawRecord {
        let mut r = RawRecord::zeroed(2100).with_alias("item");
        r.set_i16_at(2, kind);
        r.set_u64_at(8, key);
        r.set_i16_at(2002, stack);
        r
    }

    fn tables_with(ach: RawRecord) -> RawTables {
        let mut t = RawTables::default();
        t.insert(ACHIEVEMENT_LOADER_DEF, [(1_u64, ach)].into_iter().collect());
        t.insert(
            ITEM_LOADER_DEF,
            [(10_u64, item(2, 10, 5)), (11, item(0, 11, 1))]
                .into_iter()
                .collect(),
        );
        let mut effect = RawRecord::zeroed(32).with_alias("eff");
        effect.set_i16_at(2, EFFECT_SUBTYPE_COMPLETED_ACHIEVEMENT);
        let mut bad = RawRecord::zeroed(32).with_alias("bad");
        bad.set_i16_at(2, 5);
        t.insert(
            EFFECT_LOADER_DEF,
            [(20_u64, effect), (21, bad)].into_iter().collect(),
        );
        t
    }

    fn run(ach: RawRecord, test_server: bool) -> (u64, DebugChecker, RawRecord) {
        let mut tables = tables_with(ach);
        let mut dc = DebugChecker::default();
        let result = load_hidden_field_from_achievement(&mut dc, &mut tables, test_server, &subtype_name);
        let rec = tables
            .find(ACHIEVEMENT_LOADER_DEF, 1)
            .cloned()
            .unwrap_or_default();
        (result, dc, rec)
    }

    #[test]
    fn achievement_merges_grocery_items_and_sets_the_reward_kind() {
        let mut a = achievement();
        a.set_u64_at(104, 10);
        a.set_u64_at(112, 10);
        a.set_i16_at(120, 2);
        a.set_i16_at(122, 3);
        a.set_u64_at(176, 20);
        let (result, dc, rec) = run(a, false);
        assert_eq!(result, 0);
        assert_eq!(dc.data_validation_failure_count, 0);
        assert_eq!(rec.u8_at(138), 1);
        assert_eq!(rec.u64_at(144), 10);
        assert_eq!(rec.i16_at(160), 5);
        assert_eq!(rec.u64_at(152), 0);
    }

    #[test]
    fn achievement_money_and_test_server() {
        let mut a = achievement();
        a.set_i64_at(128, 5);
        assert_eq!(run(a.clone(), false).2.u8_at(138), 2);
        assert_eq!(run(a, true).2.u8_at(138), 0);
    }

    #[test]
    fn achievement_fails_on_a_second_reward_kind() {
        let mut a = achievement();
        a.set_i64_at(128, 5);
        a.set_i16_at(136, 1);
        let (result, dc, rec) = run(a, false);
        assert_eq!(result, 4);
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(rec.u8_at(138), 3);
    }

    #[test]
    fn achievement_item_and_effect_failures_keep_the_original_quirk() {
        let mut a = achievement();
        a.set_u64_at(176, 21);
        a.set_u64_at(104, 11);
        a.set_i16_at(120, 2);
        a.set_u64_at(112, 99);
        a.set_i16_at(122, 1);
        let (result, dc, _) = run(a, false);
        // 3 failures: the effect subtype, the non grocery count and the missing item. `ok = all` gives 4.
        assert_eq!(dc.data_validation_failure_count, 3);
        assert_eq!(result, 4);
        let mut zero = achievement();
        zero.set_u64_at(104, 10);
        let (result, dc, _) = run(zero, false);
        assert_eq!((result, dc.data_validation_failure_count), (4, 1));
        let mut skipped = achievement();
        skipped.set_u8_at(24, 1);
        skipped.set_u64_at(176, 77);
        assert_eq!(run(skipped, false).0, 0);
        let mut missing = achievement();
        missing.set_u64_at(176, 77);
        assert_eq!(run(missing, false).1.data_validation_failure_count, 1);
    }

    #[test]
    fn achievement_stack_overflow_is_a_failure() {
        let mut a = achievement();
        a.set_u64_at(104, 10);
        a.set_i16_at(120, 9);
        let (result, dc, rec) = run(a, false);
        assert_eq!((result, dc.data_validation_failure_count), (4, 1));
        assert_eq!(rec.u8_at(138), 1);
    }

    fn register_tables(rec: RawRecord) -> RawTables {
        let mut t = RawTables::default();
        t.insert(
            ACHIEVEMENT_REGISTER_LOADER_DEF,
            [(1_u64, rec)].into_iter().collect(),
        );
        let mut skill = RawRecord::zeroed(2300);
        skill.set_u64_at(40, 1);
        t.insert(
            SKILL_LOADER_DEF,
            [(5_u64, skill.clone()), (6, skill)].into_iter().collect(),
        );
        let mut s3 = RawRecord::zeroed(220);
        s3.set_i32_at(8, 5);
        t.insert(SKILL3_LOADER_DEF, [(5_u64, s3)].into_iter().collect());
        let mut child = RawRecord::zeroed(24);
        child.set_i32_at(16, 5);
        child.set_i32_at(8, 6);
        t.insert(SKILL_CHILDREN_LOADER_DEF, [(1_u64, child)].into_iter().collect());
        t
    }

    fn register(subtype: i16) -> RawRecord {
        let mut r = RawRecord::zeroed(128).with_alias("reg");
        r.set_i16_at(2, subtype);
        r
    }

    #[test]
    fn register_fills_the_maps_and_sets_the_flag() {
        let mut dm = DataManager::default();
        let mut t = register_tables(register(56));
        assert_eq!(dm.load_hidden_field_from_achievement_register(&mut t), 0);
        assert_eq!(dm.skill_children_map.get(&5), Some(&vec![6]));
        assert_eq!(dm.skill_variation_map.get(&5), Some(&vec![5_u64]));
        assert_eq!(
            t.find(ACHIEVEMENT_REGISTER_LOADER_DEF, 1).map(|r| r.u8_at(34)),
            Some(1)
        );
        // A flag on another subtype is cleared.
        let mut other = register(3);
        other.set_u8_at(34, 1);
        let mut t = register_tables(other);
        assert_eq!(dm.load_hidden_field_from_achievement_register(&mut t), 0);
        assert_eq!(
            t.find(ACHIEVEMENT_REGISTER_LOADER_DEF, 1).map(|r| r.u8_at(34)),
            Some(0)
        );
    }

    #[test]
    fn register_sets_the_event_bits_by_subtype() {
        let mut dm = DataManager::default();
        let mut one = register(1);
        one.set_u64_at(48, 5);
        one.set_u8_at(56, 1);
        let mut t = register_tables(one);
        dm.load_hidden_field_from_achievement_register(&mut t);
        assert_eq!(t.find(SKILL_LOADER_DEF, 5).map(|r| r.u16_at(2218)), Some(0x10));
        let mut two = register(2);
        two.set_u64_at(48, 5);
        two.set_u64_at(56, 6);
        let mut t = register_tables(two);
        dm.load_hidden_field_from_achievement_register(&mut t);
        assert_eq!(t.find(SKILL_LOADER_DEF, 6).map(|r| r.u16_at(2218)), Some(2));
        // Subtype 0xB: shift 2 for +96 equal to 1. The skill3 record 5 gets bit 4 and the variation map
        // of the skill id in +56 gets it too.
        let mut b = register(0xB);
        b.set_u64_at(48, 5);
        b.set_u8_at(96, 1);
        b.set_i32_at(56, 5);
        let mut t = register_tables(b);
        dm.load_hidden_field_from_achievement_register(&mut t);
        assert_eq!(t.find(SKILL3_LOADER_DEF, 5).map(|r| r.u16_at(204)), Some(4));
        // Subtype 0xA: bit 1 for the skill id, bit 4 for the skills at +88.
        let mut a = register(0xA);
        a.set_i32_at(48, 5);
        a.set_u64_at(88, 6);
        let mut t = register_tables(a);
        dm.load_hidden_field_from_achievement_register(&mut t);
        assert_eq!(t.find(SKILL3_LOADER_DEF, 5).map(|r| r.u16_at(204)), Some(1));
        assert_eq!(t.find(SKILL_LOADER_DEF, 6).map(|r| r.u16_at(2218)), Some(4));
        // A subtype 0xB with +96 above 2 does nothing.
        let mut c = register(0xB);
        c.set_u64_at(48, 5);
        c.set_u8_at(96, 3);
        let mut t = register_tables(c);
        dm.load_hidden_field_from_achievement_register(&mut t);
        assert_eq!(t.find(SKILL3_LOADER_DEF, 5).map(|r| r.u16_at(204)), Some(0));
    }
}
