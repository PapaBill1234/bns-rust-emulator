//! `DataManager.cpp` of card gd-9 (lift files `datamanager_cpp_1.cpp` and `datamanager_cpp_2.cpp`): the
//! loaders of the NPC brain parameters and the field item drops, and the skill achievement event setters.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::RawTables;
use crate::data_manager::DataManager;
use crate::data_manager::DebugChecker;
use crate::data_manager_load::{SKILL3_LOADER_DEF, wide_text};
use crate::raw_record::RawRecord;

/// The loader index of the NPC brain parameters table.
const NPC_BRAIN_PARAMETERS_LOADER_DEF: usize = 152;
/// The loader index of the field item drop table.
const FIELDITEM_DROP_LOADER_DEF: usize = 86;

/// The 3 attribute masks of 4 effect attribute ids: the ids 1 to 64, 65 to 128 and 129 to 192 set one bit each.
///
/// An id of 0 sets no bit. An id above 192 sets no bit.
// LIFT: the C++ shifts `1LL` by an `int`. The x86 `shl` masks the count to 6 bits, so does `wrapping_shl`. A
// negative id (below 1) goes to the first mask with a wrapped shift count.
fn effect_attribute_masks(attributes: [i16; 4]) -> [i64; 3] {
    let mut masks = [0_i64; 3];
    for attr in attributes.map(i32::from) {
        if attr == 0 {
            continue;
        }
        let (slot, base) = if attr <= 64 {
            (0, 1)
        } else if attr <= 128 {
            (1, 65)
        } else if attr <= 192 {
            (2, 129)
        } else {
            continue;
        };
        if let Some(mask) = masks.get_mut(slot) {
            *mask |= 1_i64.wrapping_shl((attr - base).cast_unsigned());
        }
    }
    masks
}

/// Reads the 4 attribute ids at `ids_off` of a record and writes their 3 masks at `masks_off`.
fn set_masks_at(rec: &mut RawRecord, ids_off: usize, masks_off: usize) {
    let ids = [0, 1, 2, 3].map(|i| rec.i16_at(ids_off + 2 * i));
    for (i, mask) in effect_attribute_masks(ids).into_iter().enumerate() {
        rec.set_i64_at(masks_off + 8 * i, mask);
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromNpcBrainParameters` (GameDaemon 0x624e70).
///
/// Walks the NPC brain parameters table (152). For each record:
///
/// | Step | Offsets |
/// | --- | --- |
/// | Invoke effect attribute masks | ids +0x338, masks +0x340 |
/// | Invoked effect attribute masks | ids +0x318, masks +0x320 |
/// | Targeting type outside 0 and 1 | set to 1, period +0x37A set to 0, a data validation failure |
/// | Count of the soul NPC skill categories | categories +0x370 (4 bytes), counts +0x374 (5 bytes) |
///
/// Gives 0.
pub fn load_hidden_field_from_npc_brain_parameters(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    for (key, mut rec) in tables.snapshot(NPC_BRAIN_PARAMETERS_LOADER_DEF) {
        set_masks_at(&mut rec, 0x338, 0x340);
        set_masks_at(&mut rec, 0x318, 0x320);
        let targeting_type = rec.i8_at(0x379);
        if !(0..=1).contains(&targeting_type) {
            rec.set_i8_at(0x379, 1);
            rec.set_i16_at(0x37A, 0);
            fail(
                dc,
                format_args!(
                    "[data], npc-brain-parameters, alias:{}, targeting-type is neither hate-top nor hate-tour. so targeting-type and period-bind-cur-target-sec set default.",
                    wide_text(rec.alias())
                ),
            );
        }
        for i in 0..5_usize {
            rec.set_i8_at(0x374 + i, 0);
        }
        for k in 0..4_usize {
            let category = rec.i8_at(0x370 + k);
            if (0..5).contains(&category)
                && let Ok(slot) = usize::try_from(category)
            {
                let at = 0x374 + slot;
                rec.set_i8_at(at, rec.i8_at(at).wrapping_add(1));
            }
        }
        tables.put(NPC_BRAIN_PARAMETERS_LOADER_DEF, key, rec);
    }
    0
}

/// PDB: `Data::DataManager::loadHiddenFieldFromFielditemDrop` (GameDaemon 0x6251b0).
///
/// Walks the field item drop table (86). A record with the sub-type 0 gets the 3 effect attribute masks
/// (+0x48) of its 4 effect attribute ids (+0x3A). Gives 0.
pub fn load_hidden_field_from_fielditem_drop(tables: &mut RawTables) -> u64 {
    for (key, mut rec) in tables.snapshot(FIELDITEM_DROP_LOADER_DEF) {
        if rec.subtype() == 0 {
            set_masks_at(&mut rec, 0x3A, 0x48);
            tables.put(FIELDITEM_DROP_LOADER_DEF, key, rec);
        }
    }
    0
}

/// The offset of the achievement event bit set in a skill3 record.
const SKILL3_ACHIEVEMENT_EVENT_BITSET: usize = 204;
/// The number of skill ids in one call of `addSkillAchievementEvent` (the C++ loop count).
pub const SKILL_ACHIEVEMENT_EVENT_SKILL_COUNT: usize = 8;

impl DataManager {
    /// PDB: `Data::DataManager::addSkillVariationAchievementEvent` (GameDaemon 0x633960).
    ///
    /// Sets the event bits (+204, 16 bits, bit or) of each skill3 record that the skill variation map names
    /// for the skill id. A key that is not in the skill3 table (188) does nothing.
    pub fn add_skill_variation_achievement_event(
        &self,
        tables: &mut RawTables,
        skill_id: i32,
        event_bitset: i16,
    ) {
        for &key in self.skill_variation_map.get(&skill_id).into_iter().flatten() {
            if let Some(skill3) = tables.find_mut(SKILL3_LOADER_DEF, key) {
                let bits = skill3.u16_at(SKILL3_ACHIEVEMENT_EVENT_BITSET) | event_bitset.cast_unsigned();
                skill3.set_u16_at(SKILL3_ACHIEVEMENT_EVENT_BITSET, bits);
            }
        }
    }

    /// PDB: `Data::DataManager::addSkillAchievementEvent` (GameDaemon 0x633710).
    ///
    /// For each of the 8 skill ids that is not 0: sets the event bits in its skill3 records (see
    /// [`DataManager::add_skill_variation_achievement_event`]). When the include flag of the id is set, the
    /// same happens for each child skill of the id.
    // LIFT: the PDB lists an unused `skill_count`. The build drops it and the loop count is the constant 8
    // (GameDaemon 0x633710).
    pub fn add_skill_achievement_event(
        &self,
        tables: &mut RawTables,
        skill_id: &[i32; SKILL_ACHIEVEMENT_EVENT_SKILL_COUNT],
        skill_include_children: &[bool; SKILL_ACHIEVEMENT_EVENT_SKILL_COUNT],
        event_bitset: i16,
    ) {
        for (&id, &include_children) in skill_id.iter().zip(skill_include_children) {
            if id == 0 {
                continue;
            }
            self.add_skill_variation_achievement_event(tables, id, event_bitset);
            if include_children {
                for &child in self.skill_children_map.get(&id).into_iter().flatten() {
                    self.add_skill_variation_achievement_event(tables, child, event_bitset);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(index: usize, records: Vec<(u64, RawRecord)>) -> RawTables {
        let mut t = RawTables::default();
        t.insert(index, records.into_iter().collect());
        t
    }

    #[test]
    fn masks_split_the_ids_in_three_words() {
        assert_eq!(effect_attribute_masks([1, 64, 0, 0]), [1 | (1_i64 << 63), 0, 0]);
        assert_eq!(effect_attribute_masks([65, 128, 0, 0]), [0, 1 | (1_i64 << 63), 0]);
        assert_eq!(
            effect_attribute_masks([129, 192, 193, 0]),
            [0, 0, 1 | (1_i64 << 63)]
        );
        // A negative id wraps the shift count like the x86 `shl`.
        assert_eq!(
            effect_attribute_masks([-1, 0, 0, 0]),
            [1_i64.wrapping_shl((-2_i32).cast_unsigned()), 0, 0]
        );
    }

    fn brain(targeting: i8, categories: [i8; 4]) -> RawRecord {
        let mut r = RawRecord::zeroed(0x380).with_alias("brain");
        r.set_i16_at(0x338, 1);
        r.set_i16_at(0x33A, 70);
        r.set_i16_at(0x318, 130);
        r.set_i8_at(0x379, targeting);
        r.set_i16_at(0x37A, 9);
        for (i, c) in categories.into_iter().enumerate() {
            r.set_i8_at(0x370 + i, c);
        }
        // An old count: the loader clears it.
        r.set_i8_at(0x374, 7);
        r
    }

    #[test]
    fn npc_brain_parameters_sets_masks_targeting_and_counts() {
        let mut t = tables(
            NPC_BRAIN_PARAMETERS_LOADER_DEF,
            vec![(1, brain(1, [1, 1, 4, 5])), (2, brain(2, [0, -1, 0, 3]))],
        );
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_npc_brain_parameters(&mut dc, &mut t), 0);
        let a = t
            .find(NPC_BRAIN_PARAMETERS_LOADER_DEF, 1)
            .cloned()
            .unwrap_or_default();
        assert_eq!(a.i64_at(0x340), 1);
        assert_eq!(a.i64_at(0x348), 1 << 5);
        assert_eq!(a.i64_at(0x350), 0);
        assert_eq!(a.i64_at(0x320), 0);
        assert_eq!(a.i64_at(0x328), 0);
        assert_eq!(a.i64_at(0x330), 1 << 1);
        assert_eq!(a.i8_at(0x379), 1);
        assert_eq!(a.i16_at(0x37A), 9);
        assert_eq!([0, 1, 2, 3, 4].map(|i| a.i8_at(0x374 + i)), [0, 2, 0, 0, 1]);
        assert_eq!(dc.data_validation_failure_count, 1);
        let b = t
            .find(NPC_BRAIN_PARAMETERS_LOADER_DEF, 2)
            .cloned()
            .unwrap_or_default();
        assert_eq!(b.i8_at(0x379), 1);
        assert_eq!(b.i16_at(0x37A), 0);
        assert_eq!([0, 1, 2, 3, 4].map(|i| b.i8_at(0x374 + i)), [2, 0, 0, 1, 0]);
    }

    #[test]
    fn fielditem_drop_sets_masks_for_subtype_zero_only() {
        let mut zero = RawRecord::zeroed(0x70);
        zero.set_i16_at(0x3A, 2);
        zero.set_i16_at(0x3C, 66);
        let mut one = zero.clone();
        one.set_subtype(1);
        let mut t = tables(FIELDITEM_DROP_LOADER_DEF, vec![(1, zero), (2, one)]);
        assert_eq!(load_hidden_field_from_fielditem_drop(&mut t), 0);
        let a = t.find(FIELDITEM_DROP_LOADER_DEF, 1).cloned().unwrap_or_default();
        assert_eq!([0x48, 0x50, 0x58].map(|o| a.i64_at(o)), [2, 2, 0]);
        let b = t.find(FIELDITEM_DROP_LOADER_DEF, 2).cloned().unwrap_or_default();
        assert_eq!([0x48, 0x50, 0x58].map(|o| b.i64_at(o)), [0, 0, 0]);
    }

    fn skill3(bits: u16) -> RawRecord {
        let mut r = RawRecord::zeroed(260);
        r.set_u16_at(SKILL3_ACHIEVEMENT_EVENT_BITSET, bits);
        r
    }

    fn bits(t: &RawTables, key: u64) -> Option<u16> {
        t.find(SKILL3_LOADER_DEF, key)
            .map(|r| r.u16_at(SKILL3_ACHIEVEMENT_EVENT_BITSET))
    }

    #[test]
    fn skill_achievement_event_sets_bits_for_variations_and_children() {
        let mut dm = DataManager::default();
        dm.skill_variation_map.insert(10, vec![100, 101, 999]);
        dm.skill_variation_map.insert(20, vec![200]);
        dm.skill_children_map.insert(10, vec![20]);
        let mut t = tables(
            SKILL3_LOADER_DEF,
            vec![
                (100, skill3(1)),
                (101, skill3(0)),
                (200, skill3(0)),
                (300, skill3(0)),
            ],
        );
        dm.add_skill_variation_achievement_event(&mut t, 10, 4);
        assert_eq!(
            (bits(&t, 100), bits(&t, 101), bits(&t, 200)),
            (Some(5), Some(4), Some(0))
        );
        // No children flag: the child skill 20 stays.
        let mut ids = [0; SKILL_ACHIEVEMENT_EVENT_SKILL_COUNT];
        ids[3] = 10;
        let mut flags = [false; SKILL_ACHIEVEMENT_EVENT_SKILL_COUNT];
        dm.add_skill_achievement_event(&mut t, &ids, &flags, 8);
        assert_eq!((bits(&t, 100), bits(&t, 200)), (Some(13), Some(0)));
        flags[3] = true;
        dm.add_skill_achievement_event(&mut t, &ids, &flags, 2);
        assert_eq!(
            (bits(&t, 100), bits(&t, 200), bits(&t, 300)),
            (Some(15), Some(2), Some(0))
        );
    }
}
