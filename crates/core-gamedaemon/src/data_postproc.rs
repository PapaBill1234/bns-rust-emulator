//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the `Data::postproc*` functions. Each one
//! runs once for each record after its table is loaded. It checks the record and fills the derived fields.
//!
//! LIFT: the C++ reads and writes the record at raw byte offsets (the lift has no PDB field names). The port
//! uses [`RawRecord`] with the same offsets. `DrDataTable::Find` is the [`RecordTable`] seam. The loader table
//! index in each function is in the doc line of the function. The function that fails the load gives `false`.

use crate::data_load::RecordTable;
use crate::data_manager::DebugChecker;
use crate::data_manager_load::{data_validation_failure, wide_text};
use crate::raw_record::RawRecord;

/// LIFT: the `Data::DataManager::_loaderDefs` index of the item table (the C++ uses it in `postprocReward`).
// ❓ The PDB name of the record type of table 114 is not in the lift.
pub const ITEM_LOADER_DEF: usize = 114;

/// The longest drop weapon duration of an npc brain parameter record.
const DROP_WEAPON_DURATION_MAX: i32 = 30000;

/// LIFT: adds `delta` to the signed byte at `off` (the C++ `++b[off]`).
fn bump_i8(rec: &mut RawRecord, off: usize, delta: i8) {
    rec.set_i8_at(off, rec.i8_at(off).wrapping_add(delta));
}

/// LIFT: adds `delta` to the int at `off` (the C++ `*(int *)(b + off) += delta`).
fn add_i32(rec: &mut RawRecord, off: usize, delta: i32) {
    rec.set_i32_at(off, rec.i32_at(off).wrapping_add(delta));
}

/// LIFT: the crash branch of `postprocItem` (`LIFT_ITEM_CRASH`). The debug checker mode text differs from the
/// text of `data_crash`.
fn item_crash(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    dc.data_validation_crash_count = dc.data_validation_crash_count.wrapping_add(1);
    if dc.mode {
        crate::data_manager::write_data_validation_failure_log(format_args!(
            "[data], == CRASH ==, postprocItem.{body}"
        ));
    } else {
        tracing::error!("== CRASH == postprocItem.{body}");
    }
}

/// PDB: `Data::postprocNpcBrainParameters` (GameDaemon 0x62c980).
///
/// The npc brain parameter record names a drop weapon item (table 85, key at +616). A drop weapon duration
/// (+24) above 30000 is an error. The function logs it and sets the duration to 30000. Gives true.
pub fn postproc_npc_brain_parameters(el: &RawRecord, drop_weapons: &mut impl RecordTable<RawRecord>) -> bool {
    if let Some(rec) = drop_weapons.find_mut(el.u64_at(616)) {
        let duration = rec.i32_at(24);
        if duration > DROP_WEAPON_DURATION_MAX {
            tracing::error!(
                "[data], postprocNpc; invalid drop weapon remain duration; npc:{}, drop-weapon-item(fielditem):{}, max-duration:{DROP_WEAPON_DURATION_MAX}, current-duration:{duration}",
                wide_text(el.alias()),
                wide_text(rec.alias()),
            );
            rec.set_i32_at(24, DROP_WEAPON_DURATION_MAX);
        }
    }
    true
}

/// The tables and the rule config that `postprocItem` reads.
pub struct PostprocItemTables<
    'a,
    E: RecordTable<RawRecord>,
    G: RecordTable<RawRecord>,
    C: RecordTable<RawRecord>,
> {
    /// Table 75: the equip effect table.
    pub equip_effects: &'a E,
    /// Table 77: the equip gem piece table.
    pub equip_gem_pieces: &'a G,
    /// Table 39: the closet table. The function writes into it.
    pub closets: &'a mut C,
    /// PDB: `GameDaemon::RuleConfig::_applyUnsealRenewal`.
    pub apply_unseal_renewal: bool,
    /// PDB: `GameDaemon::RuleConfig::_applyWeaponExpansionGemSlot`.
    pub apply_weapon_expansion_gem_slot: bool,
}

/// PDB: `Data::postprocItem` (GameDaemon 0x62ca10).
///
/// Checks the equip effects, counts the filled slots of the item lists, sums the unseal, gem piece and decompose
/// weights, checks the gem slot levels and writes the closet size of the item into the closet record. A crash
/// error in the gem piece branch fails the load (false). The other errors log and go on.
// LIFT: the C++ writes the sort of the 4 bytes at +127 as the last step. A false result skips it.
pub fn postproc_item<E, G, C>(
    dc: &mut DebugChecker,
    el: &mut RawRecord,
    tables: &mut PostprocItemTables<'_, E, G, C>,
) -> bool
where
    E: RecordTable<RawRecord>,
    G: RecordTable<RawRecord>,
    C: RecordTable<RawRecord>,
{
    let item_id = el.u32_at(8);
    let item_level = i32::from(el.i8_at(12));
    let subtype = el.subtype();
    let mut size_high = 0_i8;
    let mut size_low = 0_i8;
    let mut closet_key = 0_u64;
    for i in 0..4 {
        let key = el.u64_at(88 + 8 * i);
        if key == 0 {
            continue;
        }
        match tables.equip_effects.find(key) {
            Some(rec) => {
                if rec.i32_at(28) == 0 {
                    continue;
                }
                tracing::error!(
                    "postprocItem.<item id='{item_id}' level='{item_level}'>: invalid Equip Effect Duration [{}]. Duration have to be 0",
                    rec.i32_at(28)
                );
            }
            None => tracing::error!(
                "postprocItem.<item id='{item_id}' level='{item_level}'>: invalid Equip Effect Id [{}].",
                key.cast_signed()
            ),
        }
    }
    for (base, count_at) in [(168, 224), (360, 430), (432, 502)] {
        for j in 0..7 {
            if el.u64_at(base + 8 * j) == 0 {
                break;
            }
            bump_i8(el, count_at, 1);
        }
    }
    if tables.apply_unseal_renewal && subtype == 2 && el.i8_at(2000) == 7 {
        el.set_i8_at(2332, 0);
        el.set_i32_at(2328, 0);
        for j in 0..0x14 {
            if el.u64_at(2128 + 8 * j) == 0 {
                break;
            }
            bump_i8(el, 2332, 1);
            add_i32(el, 2328, i32::from(el.i16_at(2288 + 2 * j)));
        }
        let total_weight = el.i32_at(2328);
        if total_weight <= 0 || el.i8_at(2332) <= 0 {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid Unseal Acquire Item, unseal_acquire_item_total_count:{}, unseal_acquire_item_total_prob_weight:{total_weight}",
                    el.i8_at(2332)
                ),
            );
        }
        for j in 0..4 {
            if el.u64_at(2336 + 8 * j) == 0 {
                break;
            }
            bump_i8(el, 2376, 1);
        }
    }
    if subtype == 3 && !postproc_item_gem_pieces(dc, el, tables.equip_gem_pieces, item_id, item_level) {
        return false;
    }
    for j in 0..4 {
        if el.i32_at(1712 + 4 * j) <= 0 {
            break;
        }
        bump_i8(el, 1736, 1);
        add_i32(el, 1740, i32::from(el.i16_at(1728 + 2 * j)));
    }
    if subtype == 2 {
        let is_random_box = el.i8_at(2000) == 3;
        let sum = (0..5).fold(0_i32, |sum, k| {
            sum.wrapping_add(i32::from(el.i16_at(2112 + 2 * k)))
        });
        el.set_i32_at(2124, sum);
        if is_random_box && el.i8_at(352) > 16 {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid decompose_max for random-box item, decompose-max:{}",
                    el.i8_at(352)
                ),
            );
        }
    }
    let mut closet_id = 0_i32;
    if subtype == 0 {
        let default_gem_level = el.i16_at(2002);
        let max_gem_slot_level = el.i16_at(2004);
        if default_gem_level > max_gem_slot_level {
            tracing::error!(
                "[data], postprocItem, <item id='{item_id}' level='{item_level}'>:, default-gem-level exceeds max-gem-slot-level, default-gem-level:{default_gem_level}, max-gem-slot-level:{max_gem_slot_level}"
            );
        }
        let slot_sum = if tables.apply_weapon_expansion_gem_slot {
            (0..5).fold(0_i32, |sum, k| {
                sum.wrapping_add(i32::from(el.i16_at(2170 + 2 * k)))
            })
        } else {
            i32::from(el.i16_at(2170))
        };
        closet_id = el.i32_at(2424);
        let base = (0..4).fold(0_i32, |sum, k| {
            sum.wrapping_add(i32::from(el.i16_at(2162 + 2 * k)))
        });
        el.set_i32_at(2180, base.wrapping_add(slot_sum));
        if closet_id <= 0 {
            closet_id = 0;
        } else {
            size_high = el.i8_at(131);
            size_low = el.i8_at(132);
            closet_key = u64::from(closet_id.cast_unsigned());
        }
    }
    if subtype == 4 && el.i32_at(2116) > 0 {
        size_high = el.i8_at(131);
        size_low = el.i8_at(132);
        closet_id = el.i32_at(2116);
        closet_key = u64::from(closet_id.cast_unsigned());
    }
    if subtype == 1 && el.i32_at(2004) > 0 {
        size_high = el.i8_at(131);
        size_low = el.i8_at(132);
        closet_id = el.i32_at(2004);
        closet_key = u64::from(closet_id.cast_unsigned());
    }
    if closet_id > 0
        && let Some(rec) = tables.closets.find_mut(closet_key)
    {
        let current = rec.i8_at(32);
        if current != 0 || rec.i8_at(33) != 0 {
            if current != size_high || rec.i8_at(33) != size_low {
                rec.set_i8_at(34, 0);
            }
        } else {
            rec.set_i8_at(32, size_high);
            rec.set_i8_at(33, size_low);
        }
    }
    el.sort_i8_desc(127, 4);
    true
}

/// LIFT: the `subtype == 3` branch of `postprocItem` (0x62ca10): the attach equip gem piece list. Gives false
/// for a crash error.
fn postproc_item_gem_pieces(
    dc: &mut DebugChecker,
    el: &mut RawRecord,
    gem_pieces: &impl RecordTable<RawRecord>,
    item_id: u32,
    item_level: i32,
) -> bool {
    let mut ability = 0_i32;
    for idx in 0..10 {
        let gem_key = el.u64_at(2120 + 8 * idx);
        if gem_key == 0 {
            break;
        }
        let weight = el.i16_at(2200 + 2 * idx);
        if weight <= 0 {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid attach equip gem piece prop weight:{weight}, index:{idx}"
                ),
            );
            return false;
        }
        let Some(rec) = gem_pieces.find(gem_key) else {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid attach equip gem piece:{}, index:{idx}",
                    gem_key.cast_signed()
                ),
            );
            return false;
        };
        let item_ability = rec.i8_at(24);
        if item_ability == 1 || rec.u8_at(24) > 0x21 {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid equip-gem-piece ability type (not use random-stats), equip gem piece:{}, index:{idx}, item-ability:{item_ability}",
                    gem_key.cast_signed()
                ),
            );
            return false;
        }
        if ability == 0 {
            ability = i32::from(item_ability);
        } else if ability != i32::from(item_ability) {
            item_crash(
                dc,
                format_args!(
                    "<item id='{item_id}' level='{item_level}'>: invalid item ability, equip gem piece:{}, index:{idx}",
                    gem_key.cast_signed()
                ),
            );
            return false;
        }
        bump_i8(el, 2224, 1);
        add_i32(el, 2220, i32::from(weight));
    }
    true
}

/// LIFT: the crash branch of `postprocReward` (`LIFT_REWARD_CRASH`). The text equals `data_crash`.
fn reward_crash(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    crate::data_manager_load::data_crash(dc, format_args!("postprocReward, {body}"));
}

/// LIFT: the failure branch of `postprocReward` (`LIFT_REWARD_FAIL`).
fn reward_fail(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    data_validation_failure(dc, format_args!("[data], == DATA VALIDATION FAILURE ==, {body}"));
}

/// LIFT: counts the filled keys (8 bytes each, at most `max`) from `keys_at`. The C++ adds each one to the
/// byte at `count_at`.
fn count_keys(el: &mut RawRecord, keys_at: usize, max: usize, count_at: usize) {
    for i in 0..max {
        if el.u64_at(keys_at + 8 * i) == 0 {
            break;
        }
        bump_i8(el, count_at, 1);
    }
}

/// PDB: `Data::postprocReward` (GameDaemon 0x62d390).
///
/// Fills the digit multiplier (+32), the weight sums and the item counts of the reward groups. It checks the
/// fixed item min and max, the item of each fixed key (table 114), the assured counts and the rare item. The
/// function gives true.
// BUG: the original reads the item record after the null check without a guard (`item + 2`). The C++ crashes
// then. The port logs the crash error and skips the min and max check of that key.
// BUG: the original compares the addresses of two fields in the group 4 and group 5 min and max checks
// (`b + 692 > b + 732`). The test never fires. The port keeps it so: it has no such check.
pub fn postproc_reward(
    dc: &mut DebugChecker,
    el: &mut RawRecord,
    items: &impl RecordTable<RawRecord>,
) -> bool {
    let alias = wide_text(el.alias());
    let mut mult = 1_i32;
    el.set_i32_at(32, 1);
    let mut digits = 0_i8;
    while digits < el.i8_at(28) {
        digits = digits.wrapping_add(1);
        mult = mult.wrapping_mul(10);
        el.set_i32_at(32, mult);
    }
    for i in 0..8 {
        let key = el.u64_at(40 + 8 * i);
        if key == 0 {
            break;
        }
        let min_count = el.i16_at(104 + 2 * i);
        let max_count = el.i16_at(120 + 2 * i);
        if min_count > max_count {
            crate::data_manager::write_data_load_error_log(format_args!(
                "[data], postprocReward, invalid fixed item min/max, alias:{alias}, min:{min_count}, max:{max_count}"
            ));
        }
        let Some(item) = items.find(key) else {
            reward_crash(
                dc,
                format_args!("invalid fixed item data, alias:{alias}, item-key:{key:x}"),
            );
            continue;
        };
        if item.i16_at(2) != 2 && (min_count > 1 || max_count > 1) {
            reward_crash(
                dc,
                format_args!(
                    "invalid fixed item min/max, alias:{alias}, item-alias:{}, min:{min_count}, max:{max_count}",
                    wide_text(item.alias())
                ),
            );
        }
    }
    el.set_i32_at(
        348,
        i32::from(el.i16_at(138)).wrapping_add(i32::from(el.i16_at(242))),
    );
    count_keys(el, 144, 12, 241);
    if el.i8_at(241) < el.i8_at(240) {
        reward_fail(
            dc,
            format_args!(
                "postprocReward, alias:{alias}, invalid group_1_assured_count:{}, totalCount:{}",
                el.i8_at(240),
                el.i8_at(241)
            ),
        );
        el.set_i8_at(240, 0);
    }
    count_keys(el, 248, 12, 345);
    if el.i8_at(345) < el.i8_at(344) {
        reward_fail(
            dc,
            format_args!(
                "postprocReward, alias:{alias}, invalid group_2_assured_count:{}, totalCount:{}",
                el.i8_at(344),
                el.i8_at(345)
            ),
        );
        el.set_i8_at(344, 0);
    }
    el.set_i8_at(604, 0);
    el.set_i32_at(600, 0);
    for i in 0..24 {
        if el.u64_at(360 + 8 * i) == 0 {
            break;
        }
        bump_i8(el, 604, 1);
        add_i32(el, 600, i32::from(el.i16_at(552 + 2 * i)));
    }
    // Group 4: keys at +608 (10), count at +772, selected count at +688.
    el.set_i8_at(772, 0);
    count_keys(el, 608, 10, 772);
    if el.i8_at(772) < el.i8_at(688) {
        reward_fail(
            dc,
            format_args!(
                "postprocReward, alias:{alias}, invalid group_4_selected_count:{}, totalCount:{}",
                el.i8_at(688),
                el.i8_at(772)
            ),
        );
        el.set_i8_at(688, 0);
    }
    // Group 5: keys at +776 (10), count at +940, selected count at +856.
    el.set_i8_at(940, 0);
    count_keys(el, 776, 10, 940);
    if el.i8_at(940) < el.i8_at(856) {
        reward_fail(
            dc,
            format_args!(
                "postprocReward, alias:{alias}, invalid group_5_selected_count:{}, totalCount:{}",
                el.i8_at(856),
                el.i8_at(940)
            ),
        );
        el.set_i8_at(856, 0);
    }
    postproc_reward_rare_items(dc, el, items, &alias);
    true
}

/// LIFT: the rare item loop at the end of `postprocReward` (0x62d390). The keys are at +944 (16), the count is
/// at +1104. The first key has the min (+1106) and max (+1108) check.
fn postproc_reward_rare_items(
    dc: &mut DebugChecker,
    el: &mut RawRecord,
    items: &impl RecordTable<RawRecord>,
    alias: &str,
) {
    el.set_i8_at(1104, 0);
    for i in 0..16 {
        let rare_key = el.u64_at(944 + 8 * i);
        if rare_key == 0 {
            break;
        }
        if i == 0 {
            let rare_max = el.i16_at(1108);
            let rare_min = el.i16_at(1106);
            if rare_min > rare_max || rare_min < 1 || rare_max < 1 {
                reward_fail(
                    dc,
                    format_args!(
                        "[data], postprocReward, alias:{alias}, invalid rare_item_1_min:{rare_min} rare_item_1_max:{rare_max}"
                    ),
                );
            }
            match items.find(rare_key) {
                None => reward_crash(dc, format_args!("invalid rare item data, alias:{alias}")),
                Some(rare) => {
                    if rare.i16_at(2) != 2 && (rare_min > 1 || rare_max > 1) {
                        reward_crash(
                            dc,
                            format_args!(
                                "invalid rare item min/max, alias:{alias}, item-alias:{}, min:{rare_min}, max:{rare_max}",
                                wide_text(rare.alias())
                            ),
                        );
                    }
                }
            }
        }
        bump_i8(el, 1104, 1);
    }
}

/// PDB: `Data::postprocItemTransformUpgradeItem` (GameDaemon 0x62da90).
///
/// Walks the upgrade item keys (+32, at most 4) and counts the valid ones in +68. An upgrade item must exist in
/// the item table (114) and have subtype 2. The type (+24) 0 needs the transform change group option (item +2380).
/// The type 1 needs a transform add probability (item +2378). The other types count at once. Gives true.
pub fn postproc_item_transform_upgrade_item(el: &mut RawRecord, items: &impl RecordTable<RawRecord>) -> bool {
    let alias = wide_text(el.alias());
    for n in 0..4 {
        let key = el.u64_at(32 + 8 * n);
        if key == 0 {
            break;
        }
        match items.find(key) {
            Some(rec) if rec.i16_at(2) == 2 => match el.i8_at(24) {
                0 => {
                    if rec.i8_at(2380) != 0 {
                        bump_i8(el, 68, 1);
                    } else {
                        tracing::error!(
                            "[data], postprocItemTransformUpgradeItem, invalid upgrade option, transform-change-group option is not enabled, alias:{alias}, item-alias:{}",
                            wide_text(rec.alias())
                        );
                    }
                }
                1 if rec.i16_at(2378) == 0 => tracing::error!(
                    "[data], postprocItemTransformUpgradeItem, invalid upgrade option, transform-add-probability is zero, alias:{alias}, item-alias:{}",
                    wide_text(rec.alias())
                ),
                _ => bump_i8(el, 68, 1),
            },
            _ => tracing::error!(
                "[data], postprocItemTransformUpgradeItem, invalid upgrade-item, alias:{alias}, upgrade-item-key:{key:x}"
            ),
        }
    }
    true
}

/// PDB: `Data::postprocExpandInventoryData` (GameDaemon 0x62dba0).
///
/// The type (+24) 0 or 2 needs a required item (+32). The count (+40) says how many times the C++ tests it. A
/// missing key logs one line for each count. Gives true.
pub fn postproc_expand_inventory_data(el: &RawRecord) -> bool {
    let kind = el.i8_at(24);
    if kind == 0 || kind == 2 {
        for _ in 0..el.i8_at(40).max(0) {
            if el.u64_at(32) == 0 {
                tracing::error!(
                    "[data], postprocExpandInventoryData, [inventory-type:{}, inventory-size:{}] required-item not exist",
                    el.i8_at(8),
                    el.i8_at(9)
                );
            }
        }
    }
    true
}

/// LIFT: the effect type that a grade effect record must have (`postprocGrade`).
const GRADE_EFFECT_TYPE: i16 = 605;

/// PDB: `Data::postprocGrade` (GameDaemon 0x62dc50).
///
/// A grade (+32 effect key) names an effect in table 75. The effect must exist and have the type 605. Each
/// failure is a crash error. Gives true.
// BUG: the original reads the effect type after the null check without a guard. The C++ crashes then. The port
// logs the crash error and skips the type check.
pub fn postproc_grade(dc: &mut DebugChecker, el: &RawRecord, effects: &impl RecordTable<RawRecord>) -> bool {
    let effect_key = el.u64_at(32);
    if effect_key == 0 {
        return true;
    }
    let grade_key = el.i32_at(16);
    let grade_level = el.i8_at(9);
    let Some(effect) = effects.find(effect_key) else {
        crate::data_manager_load::data_crash(
            dc,
            format_args!(
                "postprocGrade; invalid grade effect data; game-grade-key:{grade_key}, grade-level:{grade_level}, effect-key:{effect_key:x}"
            ),
        );
        return true;
    };
    if effect.i16_at(2) != GRADE_EFFECT_TYPE {
        crate::data_manager_load::data_crash(
            dc,
            format_args!(
                "postprocGrade; invalid grade effect-type; game-grade-key:{grade_key}, grade-level:{grade_level}, effect-key:{effect_key:x}, required-effect-type:{GRADE_EFFECT_TYPE}, current-effect-type:{}",
                effect.i16_at(2)
            ),
        );
    }
    true
}

/// PDB: `Data::postprocNpcConvoy` (GameDaemon 0x62ddf0).
///
/// An arrived brain (+72, short) or a failed brain (+88, byte) of the value 4 (follow brain) is not valid. The
/// function logs it and sets the brain to 0 (none). Gives true.
pub fn postproc_npc_convoy(el: &mut RawRecord) -> bool {
    let alias = wide_text(el.alias());
    if el.i16_at(72) == 4 {
        el.set_i16_at(72, 0);
        tracing::error!(
            "[data], postprocNpcConvoy; arrived-brain cannot be follow brain; set to NONE brain, alias:{alias}"
        );
    }
    if el.i8_at(88) == 4 {
        el.set_i8_at(88, 0);
        tracing::error!(
            "[data], postprocNpcConvoy; failed-brain cannot be follow brain; set to NONE brain, alias:{alias}"
        );
    }
    true
}

/// LIFT: `Data::RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES` has no PDB symbol. The strings are log text only.
// ❓ The original strings are not known. These are placeholders for the log text (as in the lift).
const RANDOM_STORE_NUMBER_NAMES: [&str; 3] = ["NONE", "RANDOMSTORE_1", "RANDOMSTORE_2"];

/// LIFT: the log name of a random store number. The C++ indexes the 3 name array without a check.
// ❓ A number above 2 reads outside the C++ array. The port gives an empty text.
fn random_store_number_name(number: i8) -> &'static str {
    usize::try_from(number)
        .ok()
        .and_then(|n| RANDOM_STORE_NUMBER_NAMES.get(n))
        .copied()
        .unwrap_or_default()
}

/// The contents rule config bools that `postprocRandomStore` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomStoreRules {
    /// LIFT: `ContentsRuleConfig::Config` +0x2C8 (`_randomStore1Enable`).
    pub random_store1_enable: bool,
    /// LIFT: `ContentsRuleConfig::Config` +0x2C9 (`_randomStore2Enable`).
    pub random_store2_enable: bool,
}

/// The highest limit level of a random store.
const RANDOM_STORE_MAX_LEVEL: i8 = 70;

/// PDB: `Data::postprocRandomStore` (GameDaemon 0x62de60).
///
/// A random store (number +8) must have a number. When its store is on, the limit level (+24) is at most 70, a
/// charge of item draw (+27) needs an item key (+40), a charge of money draw (+28) needs a positive charge (+48)
/// and the default prob group (+96) is set. A crash error gives false.
pub fn postproc_random_store(dc: &mut DebugChecker, el: &RawRecord, rules: RandomStoreRules) -> bool {
    let number = el.i8_at(8);
    let alias = wide_text(el.alias());
    let fail = |dc: &mut DebugChecker, line: core::fmt::Arguments<'_>| {
        crate::data_manager_load::data_crash(dc, line);
        false
    };
    if number == 0 {
        return fail(
            dc,
            format_args!(
                "postprocRandomStore; invalid random store number, randomStoreNumber:{}, randomStoreAlias:{alias}",
                random_store_number_name(0)
            ),
        );
    }
    let store_on = (number != 1 || rules.random_store1_enable) && (number != 2 || rules.random_store2_enable);
    if !store_on {
        return true;
    }
    let name = random_store_number_name(number);
    let limit_level = el.i8_at(24);
    if limit_level > RANDOM_STORE_MAX_LEVEL {
        return fail(
            dc,
            format_args!(
                "postprocRandomStore; invalid limit level, randomStoreNumber:{name}, randomStoreAlias:{alias}, limitLevel:{limit_level}, maxLevel:{RANDOM_STORE_MAX_LEVEL}"
            ),
        );
    }
    if el.i8_at(27) != 0 && el.u64_at(40) == 0 {
        return fail(
            dc,
            format_args!(
                "postprocRandomStore; invalid charge of item draw, randomStoreNumber:{name}, randomStoreAlias:{alias}, itemKey:0"
            ),
        );
    }
    if el.i8_at(28) != 0 {
        let charge = el.i64_at(48);
        if charge <= 0 {
            return fail(
                dc,
                format_args!(
                    "postprocRandomStore; invalid charge of money draw, randomStoreNumber:{name}, randomStoreAlias:{alias}, charge:{charge}"
                ),
            );
        }
    }
    if el.u64_at(96) == 0 {
        return fail(
            dc,
            format_args!(
                "postprocRandomStore; invalid default prob group, randomStoreNumber:{name}, randomStoreAlias:{alias}, defaultProbGroup:0"
            ),
        );
    }
    true
}

/// PDB: `Data::postprocRandomStoreItem` (GameDaemon 0x62e260).
///
/// A goods record (+8 id, +36 price money, +40 price item key, +48 price item amount) must have a price. A
/// price item key needs an amount of 1 or more. No key needs amount 0 and a price money above 0. `None` is the
/// C++ null record. A crash error gives false.
pub fn postproc_random_store_item(dc: &mut DebugChecker, el: Option<&RawRecord>) -> bool {
    use crate::data_manager_load::data_crash;
    let Some(el) = el else {
        data_crash(dc, format_args!("postprocRandomStoreItem; goods data is NULL"));
        return false;
    };
    let goods_id = el.i32_at(8);
    let alias = wide_text(el.alias());
    let key = el.i64_at(40);
    let amount = el.i16_at(48);
    if key != 0 {
        if amount <= 0 {
            data_crash(
                dc,
                format_args!(
                    "postprocRandomStoreItem; item price item amount is less than 1, goodsId:{goods_id}, goodsAlias:{alias}, itemPriceItemKey:{key}, itemPriceItemAmount:{amount}"
                ),
            );
            return false;
        }
        return true;
    }
    if amount != 0 {
        data_crash(
            dc,
            format_args!(
                "postprocRandomStoreItem; invalid item price item amount, goodsId:{goods_id}, goodsAlias:{alias}, itemPriceItemKey:0, itemPriceItemAmount:{amount}"
            ),
        );
        return false;
    }
    let money = el.i32_at(36);
    if money > 0 {
        return true;
    }
    data_crash(
        dc,
        format_args!(
            "postprocRandomStoreItem; neither price-money nor price-item is set, goodsId:{goods_id}, goodsAlias:{alias}, itemPriceItemMoney:{money}"
        ),
    );
    false
}

/// PDB: `Data::postprocRandomStoreItemGroup` (GameDaemon 0x62e4e0).
///
/// An item group has 1 to 8 goods keys (+24). Each key must be in the random store item table (174). A group
/// with no key or with an unknown key is a crash error and gives false.
pub fn postproc_random_store_item_group(
    dc: &mut DebugChecker,
    el: &RawRecord,
    goods: &impl RecordTable<RawRecord>,
) -> bool {
    use crate::data_manager_load::data_crash;
    let group_id = el.i32_at(8);
    let alias = wide_text(el.alias());
    // The C++ stops at the first zero key (`i` is its index) or after 8 keys.
    let mut index = 0_usize;
    while index < 8 {
        let key = el.u64_at(24 + 8 * index);
        if key == 0 {
            data_crash(
                dc,
                format_args!(
                    "postprocRandomStoreItemGroup; randomStoreItem cannot be empty, itemGroupId:{group_id}, itemGroupAlias:{alias}, index:{}",
                    index + 1
                ),
            );
            return false;
        }
        if goods.find(key).is_none() {
            data_crash(
                dc,
                format_args!(
                    "postprocRandomStoreItemGroup; cannot found randomStoreItem data, itemGroupId:{group_id}, itemGroupAlias:{alias}, index:{}, randomStoreItemKey:{}",
                    index + 1,
                    key.cast_signed()
                ),
            );
            return false;
        }
        index += 1;
    }
    true
}

/// LIFT: the limit of the total prob weight of a random store prob group.
const PROB_WEIGHT_MAX: i32 = 10000;

/// PDB: `Data::postprocRandomStoreProbGroup` (GameDaemon 0x62e6f0).
///
/// The premium draw group: keys at +24 and weights at +824 (100 entries; the total goes to +1024 and the count
/// to +1028). The rare group: keys at +1032 (20), free and premium prob at +1192 and +1232, redice counts at
/// +1272 and +1292, count at +1312. The normal group: keys at +1320 (100), free and premium weights at +2120
/// and +2320, totals at +2520 and +2524, count at +2528. A zero weight, a total above 10000 or a rare prob that
/// is too high is a crash error and gives false.
pub fn postproc_random_store_prob_group(dc: &mut DebugChecker, el: &mut RawRecord) -> bool {
    use crate::data_manager_load::data_crash;
    let id = el.i32_at(8);
    let alias = wide_text(el.alias());
    let name = "postprocRandomStoreProbGroup";
    for idx in 0..100 {
        if el.u64_at(24 + 8 * idx) == 0 {
            break;
        }
        let weight = el.i16_at(824 + 2 * idx);
        if weight == 0 {
            data_crash(
                dc,
                format_args!(
                    "{name}; invalid premium draw reward item group prob weight, probGroupId:{id}, probGroupAlias:{alias}, index:{}, probWeight:{weight}",
                    idx + 1
                ),
            );
            return false;
        }
        bump_i8(el, 1028, 1);
        add_i32(el, 1024, i32::from(weight));
    }
    let total = el.i32_at(1024);
    if total > PROB_WEIGHT_MAX {
        data_crash(
            dc,
            format_args!(
                "{name}; premium draw reward group total prob weight exceeded max prob weight(10000), probGroupId:{id}, probGroupAlias:{alias}, totalProbWeight:{total}"
            ),
        );
        return false;
    }
    // (type text, prob offset, redice count offset)
    let rare_types = [("free", 1192_usize, 1272_usize), ("premium", 1232, 1292)];
    for n in 0..20 {
        if el.u64_at(1032 + 8 * n) == 0 {
            break;
        }
        for (kind, prob_at, redice_at) in rare_types {
            let prob = el.i16_at(prob_at + 2 * n);
            if prob == 0 {
                data_crash(
                    dc,
                    format_args!(
                        "{name}; invalid rare group prob, probGroupId:{id}, probGroupAlias:{alias}, rareType:{kind}, index:{}, prob:{prob}",
                        n + 1
                    ),
                );
                return false;
            }
            let p = i64::from(prob);
            let mut denominator = 1000_i64;
            let mut numerator = p;
            let redice = i32::from(el.i8_at(redice_at + n));
            // PARITY: the C++ loop counts an unsigned int (`redice - 1`) and multiplies without an overflow check.
            for _ in 1..redice.max(1) {
                numerator = numerator.wrapping_mul(p);
                denominator = denominator.wrapping_mul(1000);
            }
            numerator = numerator.wrapping_mul(10000);
            if numerator > denominator {
                data_crash(
                    dc,
                    format_args!(
                        "{name}; invalid rare group prob, probGroupId:{id}, probGroupAlias:{alias}, rareType:{kind}, index:{}, rareProbNumerator:{numerator}, rareProbDenominator:{denominator}",
                        n + 1
                    ),
                );
                return false;
            }
        }
        bump_i8(el, 1312, 1);
    }
    for k in 0..100 {
        if el.u64_at(1320 + 8 * k) == 0 {
            break;
        }
        let free_weight = el.i16_at(2120 + 2 * k);
        if free_weight == 0 {
            data_crash(
                dc,
                format_args!(
                    "{name}; invalid normal group free prob weight, probGroupId:{id}, probGroupAlias:{alias}, index:{}, probWeight:{free_weight}",
                    k + 1
                ),
            );
            return false;
        }
        let premium_weight = el.i16_at(2320 + 2 * k);
        if premium_weight == 0 {
            data_crash(
                dc,
                format_args!(
                    "{name}; invalid normal group premium prob weight, probGroupId:{id}, probGroupAlias:{alias}, index:{}, probWeight:{premium_weight}",
                    k + 1
                ),
            );
            return false;
        }
        bump_i8(el, 2528, 1);
        add_i32(el, 2520, i32::from(free_weight));
        add_i32(el, 2524, i32::from(premium_weight));
    }
    let free_total = el.i32_at(2520);
    if free_total > PROB_WEIGHT_MAX {
        data_crash(
            dc,
            format_args!(
                "{name}; normal group total free prob weight exceeded max prob weight(10000), probGroupId:{id}, probGroupAlias:{alias}, totalProbWeight:{free_total}"
            ),
        );
        return false;
    }
    let premium_total = el.i32_at(2524);
    if premium_total > PROB_WEIGHT_MAX {
        data_crash(
            dc,
            format_args!(
                "{name}; normal group total premium prob weight exceeded max prob weight(10000), probGroupId:{id}, probGroupAlias:{alias}, totalProbWeight:{premium_total}"
            ),
        );
        return false;
    }
    true
}

/// PDB: `Data::postprocRankingPvEStage` (GameDaemon 0x62ef50).
///
/// Finds the lowest and the highest npc grade of the stage (keys +24, grades +144; results +204 and +208). Each
/// npc max time (100 * the time at +164) must be below `ranking_time_attack_max_time`
/// (PDB: `GameDaemon::GamedConfig::_rankingTimeAttackMaxTime`). The grades must be set and in order. A crash
/// error gives false.
pub fn postproc_ranking_pv_e_stage(
    dc: &mut DebugChecker,
    el: &mut RawRecord,
    ranking_time_attack_max_time: i32,
) -> bool {
    use crate::data_manager_load::data_crash;
    let alias = wide_text(el.alias());
    el.set_u64_at(204, 0x7FFF_FFFF);
    for i in 0..10 {
        if el.u64_at(24 + 8 * i) == 0 {
            break;
        }
        let grade = i32::from(el.i16_at(144 + 2 * i));
        if grade < el.i32_at(204) {
            el.set_i32_at(204, grade);
        }
        if grade > el.i32_at(208) {
            el.set_i32_at(208, grade);
        }
        let npc_max_time = 100_i64.wrapping_mul(i64::from(el.i32_at(164 + 4 * i)));
        if npc_max_time >= i64::from(ranking_time_attack_max_time) {
            data_crash(
                dc,
                format_args!(
                    "postprocRankingPvEStage; invalid npc max time, alias:{alias}, RankingTimeAttackMaxTime:{ranking_time_attack_max_time}, npcMaxTime:{npc_max_time}"
                ),
            );
            return false;
        }
    }
    let min_grade = el.i32_at(204);
    let max_grade = el.i32_at(208);
    if min_grade != 0x7FFF_FFFF && max_grade != 0 && min_grade <= max_grade {
        return true;
    }
    data_crash(
        dc,
        format_args!(
            "postprocRankingPvEStage; invalid npc min/max grade, alias:{alias}, min:{min_grade}, max:{max_grade}"
        ),
    );
    false
}

/// PDB: `Data::postprocExpandRandomStore` (GameDaemon 0x62f140).
///
/// An expand record needs a random store number (+8) and a required item key (+16). A crash error gives false.
pub fn postproc_expand_random_store(dc: &mut DebugChecker, el: &RawRecord) -> bool {
    let number = el.i8_at(8);
    let slot = el.i8_at(9);
    if number != 0 {
        if el.u64_at(16) != 0 {
            return true;
        }
        crate::data_manager_load::data_crash(
            dc,
            format_args!(
                "postprocExpandRandomStore; invalid required item, randomStoreNumber:{}, slotIndex:{slot}",
                random_store_number_name(number)
            ),
        );
        return false;
    }
    crate::data_manager_load::data_crash(
        dc,
        format_args!(
            "postprocExpandRandomStore; invalid random store number, randomStoreNumber:{}, slotIndex:{slot}",
            random_store_number_name(0)
        ),
    );
    false
}

/// PDB: `Data::postprocZoneTriggerEventStage` (GameDaemon 0x62f2b0).
///
/// A stage has 2 next cond keys (+32, flags +48) and 3 fail cond keys (+80). Each key names a record of the
/// zone trigger event cond table (264). The function sets the byte at +24 of the cond record (the next flag, or
/// 1 for a fail cond). A stage of subtype 4 (record +2) does not support a weekly event cond (cond subtype 0).
/// The fail conds apply to subtype 4 only. A crash error gives false.
pub fn postproc_zone_trigger_event_stage(
    dc: &mut DebugChecker,
    el: &RawRecord,
    conds: &mut impl RecordTable<RawRecord>,
) -> bool {
    use crate::data_manager_load::data_crash;
    let alias = wide_text(el.alias());
    let name = "postprocZoneTriggerEventStage";
    let stage_subtype = el.i16_at(2);
    for i in 0..2_usize {
        let key = el.u64_at(32 + 8 * i);
        if key == 0 {
            continue;
        }
        let Some(rec) = conds.find_mut(key) else {
            data_crash(
                dc,
                format_args!(
                    "{name}, invalid next event-cond(ZoneTriggerEventCond) data, alias:{alias}, next-cond sequence:{i}"
                ),
            );
            return false;
        };
        if stage_subtype == 4 && rec.i16_at(2) == 0 {
            data_crash(
                dc,
                format_args!(
                    "{name}, invalid next event-cond(ZoneTriggerEventCond) data, sub-type stage does not support weekly-event, alias:{alias}, next-cond sequence:{i}"
                ),
            );
            return false;
        }
        rec.set_i8_at(24, el.i8_at(48 + i));
    }
    if stage_subtype != 4 {
        return true;
    }
    for j in 0..3_usize {
        let key = el.u64_at(80 + 8 * j);
        if key == 0 {
            continue;
        }
        let Some(rec) = conds.find_mut(key) else {
            data_crash(
                dc,
                format_args!(
                    "{name}, invalid fail event-cond(ZoneTriggerEventCond) data, alias:{alias}, fail-cond sequence:{j}"
                ),
            );
            return false;
        };
        if rec.i16_at(2) == 0 {
            data_crash(
                dc,
                format_args!(
                    "{name}, invalid fail event-cond(ZoneTriggerEventCond) data, sub-type stage does not support weekly-event, alias:{alias}, fail-cond sequence:{j}"
                ),
            );
            return false;
        }
        rec.set_i8_at(24, 1);
    }
    true
}

/// LIFT: `CreatureProperty::RACE_NAMES` (rva 0xE8F060) is not declared in the lift headers. The strings are log
/// text only.
// ❓ The original strings are not known. These are placeholders for the log text (as in the lift).
fn creature_race_name(race: i8) -> String {
    if (0..16).contains(&race) {
        format!("RACE_{race}")
    } else {
        // ❓ A race outside 0..16 reads outside the C++ array.
        String::new()
    }
}

/// LIFT: the log prefix of the crash branch `LIFT_DMGR_CRASH` (`[data manager]` instead of `[data]`).
fn data_manager_crash(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    dc.data_validation_crash_count = dc.data_validation_crash_count.wrapping_add(1);
    if dc.mode {
        crate::data_manager::write_data_validation_failure_log(format_args!(
            "[data], == CRASH ==, [data manager], {body}"
        ));
    } else {
        tracing::error!("== CRASH == [data manager], {body}");
    }
}

/// LIFT: the creature race that a summoned designer preset must have.
const SUMMONED_PRESET_RACE: i8 = 10;

/// PDB: `Data::postprocSummonedDesignerPreset` (GameDaemon 0x62f600).
///
/// The preset race (+12) must be 10. Any other race is a crash error and gives false.
pub fn postproc_summoned_designer_preset(dc: &mut DebugChecker, el: &RawRecord) -> bool {
    let race = el.i8_at(12);
    if race == SUMMONED_PRESET_RACE {
        return true;
    }
    data_manager_crash(
        dc,
        format_args!(
            "postprocSummonedDesignerPreset; invalid summoned preset race, alias:{}, race:{}",
            wide_text(el.alias()),
            creature_race_name(race)
        ),
    );
    false
}

/// PDB: `Data::postprocAchievement` (GameDaemon 0x62f6c0).
///
/// An achievement id (+8, short) in 1..=1100 (normal) or 2001..=2100 (live) is valid at once. The id in
/// 10001..=11000 is a grade achievement: it needs step (+10) 1, job (+12) 0, no complete-from-client (+25) and
/// no register fields (+32 keys, +72, +80). Any other id or a break of those rules is a crash error. It gives
/// false.
pub fn postproc_achievement(dc: &mut DebugChecker, el: &RawRecord) -> bool {
    let id = el.i16_at(8);
    // PARITY: the C++ tests `(unsigned short)(id - 1) <= 0x44B` and `(unsigned short)(id - 2001) <= 0x63`.
    if matches!(id, 1..=1100) || matches!(id, 2001..=2100) {
        return true;
    }
    let alias = wide_text(el.alias());
    if !matches!(id, 10001..=11000) {
        data_manager_crash(
            dc,
            format_args!(
                "postprocAchievement; invalid achievement id, only allow range normal[1,1100], live[2001,2100], grade[10001,11000], alias:{alias}, id:{id}"
            ),
        );
        return false;
    }
    let step = el.i16_at(10);
    if step != 1 || el.i8_at(12) != 0 {
        data_manager_crash(
            dc,
            format_args!(
                "postprocAchievement; invalid grade achievement key, only allow step 1 and job none, alias:{alias}, id:{id}, step:{step}, job:{}",
                el.i8_at(12)
            ),
        );
        return false;
    }
    let from_client = el.u8_at(25);
    if from_client != 0 {
        data_manager_crash(
            dc,
            format_args!(
                "postprocAchievement; complete-from-client for grade achievement must be not used, alias:{alias}, complete-from-client:{from_client}"
            ),
        );
        return false;
    }
    for i in 0..5 {
        if el.u64_at(32 + 8 * i) != 0 || el.i8_at(72 + i) != 0 || el.i32_at(80 + 4 * i) != 0 {
            data_manager_crash(
                dc,
                format_args!(
                    "postprocAchievement; register- fields for grade achievement must be not used, alias:{alias}, index:{}",
                    i + 1
                ),
            );
            return false;
        }
    }
    true
}

/// PDB: `Data::postprocNewbieCare` (GameDaemon 0x62fa00).
///
/// A newbie care record needs the achievement register (+24), the default reward (+32) and the 3 difficulty
/// rewards (+40, +48, +56). A zero key writes one line to the data load error log. Gives true.
pub fn postproc_newbie_care(el: &RawRecord) -> bool {
    let keys = [24, 32, 40, 48, 56].map(|off| el.u64_at(off));
    if keys.contains(&0) {
        crate::data_manager::write_data_load_error_log(format_args!(
            "[data], postprocNewbieCare, invalid reward, id:{}, alias:{}, data->achievement_register:0x{:x}, data->reward_default:0x{:x}, data->reward_difficulty-type-1:0x{:x}, data->reward_difficulty-type-2:0x{:x} , data->reward_difficulty-type-3:0x{:x}",
            el.i8_at(8),
            wide_text(el.alias()),
            keys[0],
            keys[1],
            keys[2],
            keys[3],
            keys[4]
        ));
    }
    true
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    type Table = BTreeMap<u64, RawRecord>;

    fn rec(size: usize) -> RawRecord {
        RawRecord::zeroed(size)
    }

    fn crashes(dc: &DebugChecker) -> i32 {
        dc.data_validation_crash_count
    }

    #[test]
    fn npc_brain_clamps_a_long_drop_weapon_duration() {
        let mut item = rec(32).with_alias("drop");
        item.set_i32_at(24, 40000);
        let mut table = Table::from([(9, item)]);
        let mut npc = rec(640).with_alias("npc");
        npc.set_u64_at(616, 9);
        assert!(postproc_npc_brain_parameters(&npc, &mut table));
        assert_eq!(table.get(&9).map(|r| r.i32_at(24)), Some(30000));
        table.entry(9).and_modify(|r| r.set_i32_at(24, 100));
        assert!(postproc_npc_brain_parameters(&npc, &mut table));
        assert_eq!(table.get(&9).map(|r| r.i32_at(24)), Some(100));
        npc.set_u64_at(616, 10);
        assert!(postproc_npc_brain_parameters(&npc, &mut table));
    }

    struct ItemSetup {
        effects: Table,
        gems: Table,
        closets: Table,
    }

    fn item_setup() -> ItemSetup {
        ItemSetup {
            effects: Table::new(),
            gems: Table::new(),
            closets: Table::new(),
        }
    }

    fn run_item(
        dc: &mut DebugChecker,
        el: &mut RawRecord,
        s: &mut ItemSetup,
        unseal: bool,
        expansion: bool,
    ) -> bool {
        let mut tables = PostprocItemTables {
            equip_effects: &s.effects,
            equip_gem_pieces: &s.gems,
            closets: &mut s.closets,
            apply_unseal_renewal: unseal,
            apply_weapon_expansion_gem_slot: expansion,
        };
        postproc_item(dc, el, &mut tables)
    }

    fn item(size_subtype: i16) -> RawRecord {
        let mut el = rec(2500);
        el.set_subtype(size_subtype);
        el
    }

    #[test]
    fn item_counts_the_filled_slots_and_sorts_the_bytes() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        let mut el = item(5);
        el.set_u64_at(168, 1);
        el.set_u64_at(176, 1);
        el.set_u64_at(360, 1);
        el.set_u64_at(432, 1);
        el.set_u64_at(440, 1);
        el.set_u64_at(448, 1);
        el.set_i32_at(1712, 5);
        el.set_i16_at(1728, 7);
        el.set_i32_at(1716, 6);
        el.set_i16_at(1730, 8);
        for (k, v) in [3_i8, -1, 9, 4].into_iter().enumerate() {
            el.set_i8_at(127 + k, v);
        }
        assert!(run_item(&mut dc, &mut el, &mut s, false, false));
        assert_eq!((el.i8_at(224), el.i8_at(430), el.i8_at(502)), (2, 1, 3));
        assert_eq!((el.i8_at(1736), el.i32_at(1740)), (2, 15));
        assert_eq!(el.slice_at(127, 4), &[9, 4, 3, 255]);
        assert_eq!(dc, DebugChecker::default());
    }

    #[test]
    fn item_equip_effect_errors_go_to_the_log_only() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        let mut long = rec(32);
        long.set_i32_at(28, 5);
        s.effects.insert(1, long);
        s.effects.insert(2, rec(32));
        let mut el = item(5);
        for (k, key) in [1_u64, 2, 3, 0].into_iter().enumerate() {
            el.set_u64_at(88 + 8 * k, key);
        }
        assert!(run_item(&mut dc, &mut el, &mut s, false, false));
        assert_eq!(crashes(&dc), 0);
    }

    #[test]
    fn item_unseal_renewal_sums_the_weights_and_crashes_on_zero() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        let mut el = item(2);
        el.set_i8_at(2000, 7);
        el.set_u64_at(2128, 1);
        el.set_u64_at(2136, 1);
        el.set_i16_at(2288, 30);
        el.set_i16_at(2290, 12);
        el.set_u64_at(2336, 5);
        assert!(run_item(&mut dc, &mut el, &mut s, true, false));
        assert_eq!((el.i8_at(2332), el.i32_at(2328), el.i8_at(2376)), (2, 42, 1));
        assert_eq!(crashes(&dc), 0);
        let mut empty = item(2);
        empty.set_i8_at(2000, 7);
        assert!(run_item(&mut dc, &mut empty, &mut s, true, false));
        assert_eq!(crashes(&dc), 1);
        let mut off = item(2);
        off.set_i8_at(2000, 7);
        assert!(run_item(&mut dc, &mut off, &mut s, false, false));
        assert_eq!(crashes(&dc), 1);
    }

    #[test]
    fn item_gem_piece_branches() {
        let mut s = item_setup();
        let mut ok = rec(32);
        ok.set_i8_at(24, 5);
        let mut other = rec(32);
        other.set_i8_at(24, 6);
        let mut one = rec(32);
        one.set_i8_at(24, 1);
        let mut high = rec(32);
        high.set_u8_at(24, 0x22);
        s.gems.extend([(1, ok), (2, other), (3, one), (4, high)]);
        let make = |keys: &[(u64, i16)]| {
            let mut el = item(3);
            for (k, (key, weight)) in keys.iter().enumerate() {
                el.set_u64_at(2120 + 8 * k, *key);
                el.set_i16_at(2200 + 2 * k, *weight);
            }
            el
        };
        let mut dc = DebugChecker::default();
        let mut good = make(&[(1, 10), (1, 20)]);
        assert!(run_item(&mut dc, &mut good, &mut s, false, false));
        assert_eq!((good.i8_at(2224), good.i32_at(2220)), (2, 30));
        for (keys, n) in [
            (vec![(1_u64, 0_i16)], 1),
            (vec![(9, 1)], 2),
            (vec![(3, 1)], 3),
            (vec![(4, 1)], 4),
            (vec![(1, 1), (2, 1)], 5),
        ] {
            let mut el = make(&keys);
            assert!(!run_item(&mut dc, &mut el, &mut s, false, false));
            assert_eq!(crashes(&dc), n);
        }
    }

    #[test]
    fn item_random_box_and_decompose_max() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        let mut el = item(2);
        el.set_i8_at(2000, 3);
        el.set_i8_at(352, 17);
        for (k, v) in [1_i16, 2, 3, 4, 5].into_iter().enumerate() {
            el.set_i16_at(2112 + 2 * k, v);
        }
        assert!(run_item(&mut dc, &mut el, &mut s, false, false));
        assert_eq!((el.i32_at(2124), crashes(&dc)), (15, 1));
    }

    #[test]
    fn item_weapon_sets_the_gem_slot_total_and_the_closet_size() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        s.closets.insert(77, rec(40));
        let mut el = item(0);
        el.set_i16_at(2002, 9);
        el.set_i16_at(2004, 3);
        for (k, v) in [1_i16, 2, 3, 4, 5, 6, 7, 8, 9].into_iter().enumerate() {
            el.set_i16_at(2162 + 2 * k, v);
        }
        el.set_i32_at(2424, 77);
        el.set_i8_at(131, 2);
        el.set_i8_at(132, 3);
        assert!(run_item(&mut dc, &mut el, &mut s, false, false));
        // 1+2+3+4 + 5 (the first slot only)
        assert_eq!(el.i32_at(2180), 15);
        assert_eq!(
            s.closets
                .get(&77)
                .map(|c| (c.i8_at(32), c.i8_at(33), c.i8_at(34))),
            Some((2, 3, 0))
        );
        let mut el2 = el.clone();
        assert!(run_item(&mut dc, &mut el2, &mut s, false, true));
        // 1+2+3+4 + 5+6+7+8+9
        assert_eq!(el2.i32_at(2180), 45);
        // The same closet size keeps the flag. A different one clears it.
        s.closets.entry(77).and_modify(|c| c.set_i8_at(34, 1));
        let mut same = el.clone();
        assert!(run_item(&mut dc, &mut same, &mut s, false, false));
        assert_eq!(s.closets.get(&77).map(|c| c.i8_at(34)), Some(1));
        let mut diff = el.clone();
        diff.set_i8_at(131, 4);
        assert!(run_item(&mut dc, &mut diff, &mut s, false, false));
        assert_eq!(s.closets.get(&77).map(|c| c.i8_at(34)), Some(0));
    }

    #[test]
    fn item_subtype_4_and_1_use_their_closet_fields() {
        let mut dc = DebugChecker::default();
        let mut s = item_setup();
        s.closets.insert(5, rec(40));
        s.closets.insert(6, rec(40));
        let mut four = item(4);
        four.set_i32_at(2116, 5);
        four.set_i8_at(131, 1);
        four.set_i8_at(132, 2);
        assert!(run_item(&mut dc, &mut four, &mut s, false, false));
        let mut one = item(1);
        one.set_i32_at(2004, 6);
        one.set_i8_at(131, 3);
        one.set_i8_at(132, 4);
        assert!(run_item(&mut dc, &mut one, &mut s, false, false));
        assert_eq!(
            s.closets.get(&5).map(|c| (c.i8_at(32), c.i8_at(33))),
            Some((1, 2))
        );
        assert_eq!(
            s.closets.get(&6).map(|c| (c.i8_at(32), c.i8_at(33))),
            Some((3, 4))
        );
    }

    fn reward_items() -> Table {
        let mut t = Table::new();
        let mut single = rec(2400).with_alias("single");
        single.set_i16_at(2, 2);
        let mut stack = rec(2400).with_alias("stack");
        stack.set_i16_at(2, 1);
        t.insert(1, single);
        t.insert(2, stack);
        t
    }

    #[test]
    fn reward_multiplier_and_counts() {
        let mut dc = DebugChecker::default();
        let items = reward_items();
        let mut el = rec(1120).with_alias("r");
        el.set_i8_at(28, 3);
        el.set_i16_at(138, 4);
        el.set_i16_at(242, 5);
        el.set_u64_at(144, 1);
        el.set_u64_at(152, 1);
        el.set_u64_at(248, 1);
        el.set_u64_at(360, 1);
        el.set_u64_at(368, 1);
        el.set_i16_at(552, 10);
        el.set_i16_at(554, 20);
        el.set_u64_at(608, 1);
        el.set_u64_at(776, 1);
        el.set_u64_at(944, 1);
        el.set_i16_at(1106, 1);
        el.set_i16_at(1108, 1);
        assert!(postproc_reward(&mut dc, &mut el, &items));
        assert_eq!(el.i32_at(32), 1000);
        assert_eq!(el.i32_at(348), 9);
        assert_eq!((el.i8_at(241), el.i8_at(345)), (2, 1));
        assert_eq!((el.i8_at(604), el.i32_at(600)), (2, 30));
        assert_eq!((el.i8_at(772), el.i8_at(940), el.i8_at(1104)), (1, 1, 1));
        assert_eq!(dc, DebugChecker::default());
    }

    #[test]
    fn reward_assured_and_selected_counts_fail_and_reset() {
        let mut dc = DebugChecker::default();
        let items = reward_items();
        let mut el = rec(1120).with_alias("r");
        el.set_i8_at(240, 3);
        el.set_i8_at(344, 2);
        el.set_i8_at(688, 1);
        el.set_i8_at(856, 1);
        el.set_u64_at(1000, 0);
        assert!(postproc_reward(&mut dc, &mut el, &items));
        assert_eq!(dc.data_validation_failure_count, 4);
        assert_eq!(
            (el.i8_at(240), el.i8_at(344), el.i8_at(688), el.i8_at(856)),
            (0, 0, 0, 0)
        );
    }

    #[test]
    fn reward_fixed_and_rare_item_crashes() {
        let mut dc = DebugChecker::default();
        let items = reward_items();
        let mut el = rec(1120).with_alias("r");
        // Fixed item 2 is a stack item (subtype 1) with min 5: a crash. Key 99 is missing: a crash.
        el.set_u64_at(40, 2);
        el.set_i16_at(104, 5);
        el.set_i16_at(120, 5);
        el.set_u64_at(48, 99);
        el.set_u64_at(56, 1);
        el.set_i16_at(108, 9);
        el.set_i16_at(124, 2);
        assert!(postproc_reward(&mut dc, &mut el, &items));
        assert_eq!(crashes(&dc), 2);
        // Rare item: min above max (a failure), a missing item (a crash).
        let mut rare = rec(1120).with_alias("r");
        rare.set_u64_at(944, 99);
        rare.set_i16_at(1106, 5);
        rare.set_i16_at(1108, 1);
        let mut dc2 = DebugChecker::default();
        assert!(postproc_reward(&mut dc2, &mut rare, &items));
        assert_eq!((dc2.data_validation_failure_count, crashes(&dc2)), (1, 1));
        // A rare stack item with max 5 is a crash.
        let mut stack = rec(1120).with_alias("r");
        stack.set_u64_at(944, 2);
        stack.set_i16_at(1106, 1);
        stack.set_i16_at(1108, 5);
        let mut dc3 = DebugChecker::default();
        assert!(postproc_reward(&mut dc3, &mut stack, &items));
        assert_eq!(crashes(&dc3), 1);
    }

    #[test]
    fn transform_upgrade_item_counts_the_valid_keys() {
        let mut items = Table::new();
        let mut ok0 = rec(2400).with_alias("a");
        ok0.set_i16_at(2, 2);
        ok0.set_i8_at(2380, 1);
        let mut bad0 = rec(2400).with_alias("b");
        bad0.set_i16_at(2, 2);
        let mut ok1 = rec(2400).with_alias("c");
        ok1.set_i16_at(2, 2);
        ok1.set_i16_at(2378, 4);
        let mut bad1 = rec(2400).with_alias("d");
        bad1.set_i16_at(2, 2);
        items.extend([(1, ok0), (2, bad0), (3, ok1), (4, bad1), (5, rec(2400))]);
        let mut el = rec(80).with_alias("t");
        el.set_u64_at(32, 1);
        el.set_u64_at(40, 2);
        el.set_u64_at(48, 9);
        el.set_u64_at(56, 5);
        assert!(postproc_item_transform_upgrade_item(&mut el, &items));
        assert_eq!(el.i8_at(68), 1);
        let mut el1 = rec(80);
        el1.set_i8_at(24, 1);
        for (k, key) in [3_u64, 4].into_iter().enumerate() {
            el1.set_u64_at(32 + 8 * k, key);
        }
        assert!(postproc_item_transform_upgrade_item(&mut el1, &items));
        assert_eq!(el1.i8_at(68), 1);
        let mut el2 = rec(80);
        el2.set_i8_at(24, 2);
        el2.set_u64_at(32, 4);
        assert!(postproc_item_transform_upgrade_item(&mut el2, &items));
        assert_eq!(el2.i8_at(68), 1);
    }

    #[test]
    fn expand_inventory_always_gives_true() {
        let mut el = rec(48);
        el.set_i8_at(40, 2);
        assert!(postproc_expand_inventory_data(&el));
        el.set_i8_at(24, 1);
        assert!(postproc_expand_inventory_data(&el));
    }

    #[test]
    fn grade_checks_the_effect() {
        let mut dc = DebugChecker::default();
        let mut effects = Table::new();
        let mut good = rec(32);
        good.set_i16_at(2, 605);
        effects.insert(1, good);
        effects.insert(2, rec(32));
        let mut el = rec(48);
        assert!(postproc_grade(&mut dc, &el, &effects));
        assert_eq!(crashes(&dc), 0);
        el.set_u64_at(32, 1);
        assert!(postproc_grade(&mut dc, &el, &effects));
        assert_eq!(crashes(&dc), 0);
        el.set_u64_at(32, 2);
        assert!(postproc_grade(&mut dc, &el, &effects));
        assert_eq!(crashes(&dc), 1);
        el.set_u64_at(32, 3);
        assert!(postproc_grade(&mut dc, &el, &effects));
        assert_eq!(crashes(&dc), 2);
    }

    #[test]
    fn npc_convoy_resets_the_follow_brain() {
        let mut el = rec(96).with_alias("c");
        el.set_i16_at(72, 4);
        el.set_i8_at(88, 4);
        assert!(postproc_npc_convoy(&mut el));
        assert_eq!((el.i16_at(72), el.i8_at(88)), (0, 0));
        el.set_i16_at(72, 3);
        assert!(postproc_npc_convoy(&mut el));
        assert_eq!(el.i16_at(72), 3);
    }

    #[test]
    fn random_store_branches() {
        let on = RandomStoreRules {
            random_store1_enable: true,
            random_store2_enable: true,
        };
        let make = |number: i8| {
            let mut el = rec(112).with_alias("rs");
            el.set_i8_at(8, number);
            el.set_u64_at(96, 7);
            el
        };
        let mut dc = DebugChecker::default();
        assert!(!postproc_random_store(&mut dc, &make(0), on));
        assert!(postproc_random_store(&mut dc, &make(1), on));
        // A store that is off checks nothing.
        let mut bad = make(2);
        bad.set_i8_at(24, 100);
        assert!(postproc_random_store(&mut dc, &bad, RandomStoreRules::default()));
        assert_eq!(crashes(&dc), 1);
        assert!(!postproc_random_store(&mut dc, &bad, on));
        let mut item_draw = make(1);
        item_draw.set_i8_at(27, 1);
        assert!(!postproc_random_store(&mut dc, &item_draw, on));
        item_draw.set_u64_at(40, 1);
        assert!(postproc_random_store(&mut dc, &item_draw, on));
        let mut money = make(1);
        money.set_i8_at(28, 1);
        assert!(!postproc_random_store(&mut dc, &money, on));
        money.set_i64_at(48, 5);
        assert!(postproc_random_store(&mut dc, &money, on));
        let mut group = make(1);
        group.set_u64_at(96, 0);
        assert!(!postproc_random_store(&mut dc, &group, on));
        assert_eq!(crashes(&dc), 5);
    }

    #[test]
    fn random_store_item_branches() {
        let mut dc = DebugChecker::default();
        assert!(!postproc_random_store_item(&mut dc, None));
        let mut el = rec(64).with_alias("g");
        el.set_i64_at(40, 5);
        el.set_i16_at(48, 0);
        assert!(!postproc_random_store_item(&mut dc, Some(&el)));
        el.set_i16_at(48, 2);
        assert!(postproc_random_store_item(&mut dc, Some(&el)));
        el.set_i64_at(40, 0);
        assert!(!postproc_random_store_item(&mut dc, Some(&el)));
        el.set_i16_at(48, 0);
        assert!(!postproc_random_store_item(&mut dc, Some(&el)));
        el.set_i32_at(36, 100);
        assert!(postproc_random_store_item(&mut dc, Some(&el)));
        assert_eq!(crashes(&dc), 4);
    }

    #[test]
    fn random_store_item_group_branches() {
        let mut dc = DebugChecker::default();
        let goods = Table::from([(1, rec(8)), (2, rec(8))]);
        let mut el = rec(96).with_alias("ig");
        assert!(!postproc_random_store_item_group(&mut dc, &el, &goods));
        el.set_u64_at(24, 1);
        el.set_u64_at(32, 9);
        assert!(!postproc_random_store_item_group(&mut dc, &el, &goods));
        el.set_u64_at(32, 2);
        assert!(!postproc_random_store_item_group(&mut dc, &el, &goods));
        assert_eq!(crashes(&dc), 3);
        for k in 0..8 {
            el.set_u64_at(24 + 8 * k, 1);
        }
        assert!(postproc_random_store_item_group(&mut dc, &el, &goods));
    }

    fn prob_group() -> RawRecord {
        let mut el = rec(2540).with_alias("pg");
        el.set_u64_at(24, 1);
        el.set_i16_at(824, 100);
        el.set_u64_at(1032, 1);
        el.set_i16_at(1192, 1);
        el.set_i16_at(1232, 1);
        el.set_i8_at(1272, 2);
        el.set_i8_at(1292, 2);
        el.set_u64_at(1320, 1);
        el.set_i16_at(2120, 50);
        el.set_i16_at(2320, 60);
        el
    }

    #[test]
    fn prob_group_sums_and_counts() {
        let mut dc = DebugChecker::default();
        let mut el = prob_group();
        assert!(postproc_random_store_prob_group(&mut dc, &mut el));
        assert_eq!((el.i32_at(1024), el.i8_at(1028), el.i8_at(1312)), (100, 1, 1));
        assert_eq!((el.i32_at(2520), el.i32_at(2524), el.i8_at(2528)), (50, 60, 1));
        assert_eq!(crashes(&dc), 0);
    }

    #[test]
    fn prob_group_crash_branches() {
        // 0x7FFF is the highest weight. The first group has 1 key: 32767 > 10000.
        let cases: [fn(&mut RawRecord); 8] = [
            |e| e.set_i16_at(824, 0),
            |e| e.set_i16_at(824, 0x7FFF),
            |e| e.set_i16_at(1192, 0),
            |e| e.set_i16_at(1232, 0),
            |e| e.set_i16_at(1192, 100),
            |e| e.set_i16_at(2120, 0),
            |e| e.set_i16_at(2320, 0),
            |e| e.set_i16_at(2120, 0x7FFF),
        ];
        for (k, change) in cases.iter().enumerate() {
            let mut dc = DebugChecker::default();
            let mut el = prob_group();
            change(&mut el);
            assert!(!postproc_random_store_prob_group(&mut dc, &mut el), "case {k}");
            assert_eq!(crashes(&dc), 1, "case {k}");
        }
    }

    #[test]
    fn prob_group_premium_total_above_max_crashes() {
        let mut dc = DebugChecker::default();
        let mut el = prob_group();
        // The weight is a short (at most 32767): 2 keys pass 10000.
        el.set_i16_at(2320, 9000);
        el.set_u64_at(1328, 1);
        el.set_i16_at(2122, 1);
        el.set_i16_at(2322, 2000);
        assert!(!postproc_random_store_prob_group(&mut dc, &mut el));
        assert_eq!(crashes(&dc), 1);
    }

    #[test]
    fn prob_group_redice_raises_the_rare_prob_power() {
        let mut dc = DebugChecker::default();
        // prob 1, redice 1: 1 * 10000 > 1000. A crash.
        let mut one = prob_group();
        one.set_i8_at(1272, 1);
        assert!(!postproc_random_store_prob_group(&mut dc, &mut one));
        // prob 1, redice 2: 1 * 1 * 10000 <= 1_000_000. Ok (the default group).
        let mut ok = prob_group();
        assert!(postproc_random_store_prob_group(&mut dc, &mut ok));
        // A redice count of 0 or less has no power loop: the same as redice 1.
        let mut zero = prob_group();
        zero.set_i8_at(1292, 0);
        assert!(!postproc_random_store_prob_group(&mut dc, &mut zero));
    }

    #[test]
    fn ranking_pv_e_stage_checks_time_and_grades() {
        let mut dc = DebugChecker::default();
        let make = |time: i32, grade: i16| {
            let mut el = rec(220).with_alias("stage");
            el.set_u64_at(24, 1);
            el.set_i16_at(144, grade);
            el.set_i32_at(164, time);
            el
        };
        let mut ok = make(10, 3);
        assert!(postproc_ranking_pv_e_stage(&mut dc, &mut ok, 5000));
        assert_eq!((ok.i32_at(204), ok.i32_at(208)), (3, 3));
        let mut slow = make(60, 3);
        assert!(!postproc_ranking_pv_e_stage(&mut dc, &mut slow, 5000));
        assert_eq!(crashes(&dc), 1);
        let mut no_grade = make(10, 0);
        assert!(!postproc_ranking_pv_e_stage(&mut dc, &mut no_grade, 5000));
        let mut none = rec(220).with_alias("stage");
        assert!(!postproc_ranking_pv_e_stage(&mut dc, &mut none, 5000));
        assert_eq!(crashes(&dc), 3);
    }

    #[test]
    fn expand_random_store_branches() {
        let mut dc = DebugChecker::default();
        let mut el = rec(32);
        assert!(!postproc_expand_random_store(&mut dc, &el));
        el.set_i8_at(8, 1);
        assert!(!postproc_expand_random_store(&mut dc, &el));
        el.set_u64_at(16, 5);
        assert!(postproc_expand_random_store(&mut dc, &el));
        assert_eq!(crashes(&dc), 2);
    }

    #[test]
    fn zone_trigger_event_stage_branches() {
        let cond = |subtype: i16| {
            let mut r = rec(32);
            r.set_i16_at(2, subtype);
            r
        };
        let stage = |subtype: i16| {
            let mut el = rec(112).with_alias("zt");
            el.set_i16_at(2, subtype);
            el
        };
        let mut dc = DebugChecker::default();
        let mut conds = Table::from([(1, cond(1)), (2, cond(0))]);
        let mut el = stage(1);
        el.set_u64_at(32, 1);
        el.set_u64_at(40, 2);
        el.set_i8_at(48, 1);
        el.set_i8_at(49, 1);
        assert!(postproc_zone_trigger_event_stage(&mut dc, &el, &mut conds));
        assert_eq!(conds.get(&1).map(|c| c.i8_at(24)), Some(1));
        // A missing next cond.
        el.set_u64_at(40, 9);
        assert!(!postproc_zone_trigger_event_stage(&mut dc, &el, &mut conds));
        // A stage of subtype 4 does not support a weekly cond.
        let mut four = stage(4);
        four.set_u64_at(32, 2);
        assert!(!postproc_zone_trigger_event_stage(&mut dc, &four, &mut conds));
        // Fail conds.
        let mut fail = stage(4);
        fail.set_u64_at(80, 1);
        assert!(postproc_zone_trigger_event_stage(&mut dc, &fail, &mut conds));
        fail.set_u64_at(88, 9);
        assert!(!postproc_zone_trigger_event_stage(&mut dc, &fail, &mut conds));
        let mut weekly = stage(4);
        weekly.set_u64_at(96, 2);
        assert!(!postproc_zone_trigger_event_stage(&mut dc, &weekly, &mut conds));
        assert_eq!(crashes(&dc), 4);
    }

    #[test]
    fn summoned_designer_preset_needs_race_10() {
        let mut dc = DebugChecker::default();
        let mut el = rec(32).with_alias("p");
        el.set_i8_at(12, 10);
        assert!(postproc_summoned_designer_preset(&mut dc, &el));
        el.set_i8_at(12, 3);
        assert!(!postproc_summoned_designer_preset(&mut dc, &el));
        el.set_i8_at(12, 40);
        assert!(!postproc_summoned_designer_preset(&mut dc, &el));
        assert_eq!(crashes(&dc), 2);
    }

    #[test]
    fn achievement_branches() {
        let make = |id: i16| {
            let mut el = rec(112).with_alias("ach");
            el.set_i16_at(8, id);
            el
        };
        let mut dc = DebugChecker::default();
        assert!(postproc_achievement(&mut dc, &make(1)));
        assert!(postproc_achievement(&mut dc, &make(1100)));
        assert!(postproc_achievement(&mut dc, &make(2001)));
        assert!(postproc_achievement(&mut dc, &make(2100)));
        assert_eq!(crashes(&dc), 0);
        for bad in [0_i16, 1101, 2000, 2101, 10000, 11001] {
            assert!(!postproc_achievement(&mut dc, &make(bad)), "id {bad}");
        }
        assert_eq!(crashes(&dc), 6);
        let mut grade = make(10001);
        grade.set_i16_at(10, 1);
        assert!(postproc_achievement(&mut dc, &grade));
        let mut step = grade.clone();
        step.set_i16_at(10, 2);
        assert!(!postproc_achievement(&mut dc, &step));
        let mut job = grade.clone();
        job.set_i8_at(12, 1);
        assert!(!postproc_achievement(&mut dc, &job));
        let mut client = grade.clone();
        client.set_i8_at(25, 1);
        assert!(!postproc_achievement(&mut dc, &client));
        let mut register = grade.clone();
        register.set_i32_at(88, 1);
        assert!(!postproc_achievement(&mut dc, &register));
        assert_eq!(crashes(&dc), 10);
    }

    #[test]
    fn newbie_care_always_gives_true() {
        let mut el = rec(64).with_alias("n");
        assert!(postproc_newbie_care(&el));
        for off in [24, 32, 40, 48, 56] {
            el.set_u64_at(off, 1);
        }
        assert!(postproc_newbie_care(&el));
    }
}
