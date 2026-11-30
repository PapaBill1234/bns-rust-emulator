//! `DataManager.cpp` of card gd-10 (lift files `datamanager_cpp_2.cpp` and `datamanager_cpp_3.cpp`):
//! `Data::validate*` functions for difficulty type and modify, duel bot, duel bot training room reward, duel
//! member display skill, effect, env, fish, fishing field, and formula constant.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, dm_crash};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;

/// The loader index of the content quota table.
const CONTENT_QUOTA_LOADER_DEF: usize = 42;
/// The loader index of the difficulty type table.
const DIFFICULTY_TYPE_LOADER_DEF: usize = 56;
/// The loader index of the difficulty type modify table.
const DIFFICULTY_TYPE_MODIFY_LOADER_DEF: usize = 57;
/// The loader index of the duel bot table.
const DUEL_BOT_LOADER_DEF: usize = 64;
/// The loader index of the duel bot training room reward table.
const DUEL_BOT_TRAINING_ROOM_REWARD_LOADER_DEF: usize = 69;
/// The loader index of the duel member display skill table.
const DUEL_MEMBER_DISPLAY_SKILL_LOADER_DEF: usize = 73;
/// The loader index of the effect table.
const EFFECT_LOADER_DEF: usize = 75;
/// The loader index of the field item table.
const FIELDITEM_LOADER_DEF: usize = 85;
/// The loader index of the field item drop table.
const FIELDITEM_DROP_LOADER_DEF: usize = 86;
/// The loader index of the fish table.
const FISH_LOADER_DEF: usize = 89;
/// The loader index of the fishing field table.
const FISHING_FIELD_LOADER_DEF: usize = 90;
/// The loader index of the formula constant table.
const FORMULA_CONSTANT_LOADER_DEF: usize = 92;
/// The loader index of the NPC table.
const NPC_LOADER_DEF: usize = 154;
/// The loader index of the random distribution table.
const RANDOM_DISTRIBUTION_LOADER_DEF: usize = 171;
/// The loader index of the skill trait table.
const SKILL_TRAIT_LOADER_DEF: usize = 211;
/// The loader index of the zone env2 table.
const ZONE_ENV2_LOADER_DEF: usize = 248;
/// The loader index of the zone env2 spawn table.
const ZONE_ENV2_SPAWN_LOADER_DEF: usize = 250;
/// The loader index of the zone NPC spawn table.
const ZONE_NPC_SPAWN_LOADER_DEF: usize = 254;

/// `PRODUCT_TYPE_REMASTER` (`GameDaemon::_pType` value checked by [`validate_formula_constant`]).
pub const PRODUCT_TYPE_REMASTER: i16 = 2;

/// Members of `Data::DataManager` that [`validate_difficulty_type`] sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DifficultyTypeState {
    /// PDB: `Data::DataManager::_pvpDifficultyTypePtr` (+0x85C8). Key in table 56.
    pub pvp_difficulty_type_key: Option<u64>,
    /// PDB: `Data::DataManager::_defaultDifficultyTypePtr` (+0x85D0). Key in table 56.
    pub default_difficulty_type_key: Option<u64>,
    /// PDB: `Data::DataManager::_defaultDifficultyTypeId` (+0x85D8).
    pub default_difficulty_type_id: i8,
    /// PDB: `Data::DataManager::_defaultDifficultyTypeDataIdx` (+0x85DC).
    pub default_difficulty_type_data_idx: i32,
}

/// PDB: `Data::validateDifficultyType` (GameDaemon 0x655c80).
///
/// Walks table 56. Tracks the default (+25) and PvP (+26) records in `state`, clamps `max_party_member_count`
/// (+24) at 6 on overflow, requires exactly one default and one PvP record, and falls back to default id 2 /
/// data index 1 when the table is empty. Returns 0 or 256.
pub fn validate_difficulty_type(
    dc: &mut DebugChecker,
    state: &mut DifficultyTypeState,
    tables: &mut RawTables,
) -> u64 {
    let mut ok = true;
    let mut any = false;
    let mut default_count = 0_i32;
    let mut pvp_count = 0_i32;
    for (key, mut rec) in tables.snapshot(DIFFICULTY_TYPE_LOADER_DEF) {
        if rec.u8_at(25) != 0 {
            let id = rec.i8_at(8);
            state.default_difficulty_type_key = Some(key);
            state.default_difficulty_type_id = id;
            state.default_difficulty_type_data_idx = i32::from(id) - 1;
            default_count += 1;
        }
        if rec.u8_at(26) != 0 {
            state.pvp_difficulty_type_key = Some(key);
            pvp_count += 1;
        }
        any = true;
        let max_party = rec.i8_at(24);
        if max_party > 6 {
            fail(
                dc,
                format_args!(
                    "validate difficulty-type, invalid max-party-member-count, count:{max_party}, max:6"
                ),
            );
            rec.set_i8_at(24, 6);
            tables.put(DIFFICULTY_TYPE_LOADER_DEF, key, rec);
            ok = false;
        }
    }
    if default_count != 1 || pvp_count != 1 {
        fail(
            dc,
            format_args!(
                "validate difficulty-type, defaultRecordCount:{default_count}, isPvpRecordCount:{pvp_count}"
            ),
        );
        ok = false;
    }
    if !any {
        fail(
            dc,
            format_args!(
                "validate difficulty-type, not exist or empty file. please check [DifficultyTypeData.xml]"
            ),
        );
        ok = false;
        state.default_difficulty_type_id = 2;
        state.default_difficulty_type_data_idx = 1;
    }
    if ok { 0 } else { 256 }
}

/// PDB: `Data::validateDifficultyTypeModify` (GameDaemon 0x65daa0).
///
/// Walks table 57. For each of the 3 `mysterious_store_spawn_difficulty_type` keys (+40) that finds a spawn in
/// table 254 and an NPC (+24) in table 154, requires `is_mysterious_store` (+0x8B8) to be non-zero. Returns 0 or
/// `0x10_0000_0000_0000`.
pub fn validate_difficulty_type_modify(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(DIFFICULTY_TYPE_MODIFY_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        for i in 0..3_usize {
            let spawn_key = rec.u64_at(40 + 8 * i);
            if spawn_key == 0 {
                continue;
            }
            let Some(spawn) = tables.find(ZONE_NPC_SPAWN_LOADER_DEF, spawn_key) else {
                continue;
            };
            let Some(npc) = tables.find(NPC_LOADER_DEF, spawn.u64_at(24)) else {
                continue;
            };
            if npc.u8_at(0x8B8) == 0 {
                ok = false;
                fail(
                    dc,
                    format_args!(
                        "validate difficulty type modify, DifficultyTypeModify:{alias}, invalid mysterious_store_spawn_difficulty_type[{i}]:{}, spawn npc:{}",
                        wide_text(spawn.alias()),
                        wide_text(npc.alias())
                    ),
                );
            }
        }
    }
    if ok { 0 } else { 0x10_0000_0000_0000 }
}

/// PDB: `Data::validateDuelBot` (GameDaemon 0x655200).
///
/// Walks table 64 and requires non-zero `ability` (+64) and `equipped_item` (+72). Returns 0 or 16.
pub fn validate_duel_bot(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(DUEL_BOT_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        if rec.u64_at(64) == 0 {
            fail(dc, format_args!("validateDuelBot, data->ability, alias:{alias}"));
            ok = false;
        }
        if rec.u64_at(72) == 0 {
            fail(
                dc,
                format_args!("validateDuelBot, data->equipped_item, alias:{alias}"),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 16 }
}

/// Attribute maxima from `Data::DuelBotTrainingRoomRewardRecordAttrDefs` read by
/// [`validate_duel_bot_training_room_reward`].
// ❓ `Data::DuelBotTrainingRoomRewardRecordAttrDefs` is not lifted; the lift uses placeholders 0x7F and 0x7FFF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuelBotTrainingRewardAttrMax {
    /// `max` of `"reward-item-count"` (0 if attribute is missing).
    pub max_item_count: i64,
    /// `max` of `"reward-exp"` (0 if attribute is missing).
    pub max_exp: i64,
}

impl Default for DuelBotTrainingRewardAttrMax {
    fn default() -> Self {
        Self {
            max_item_count: 0x7F,
            max_exp: 0x7FFF,
        }
    }
}

/// PDB: `Data::validateDuelBotTrainingRoomReward` (GameDaemon 0x655460).
///
/// Checks `attr_max` (both non-zero), then walks table 69. Rejects exp-only records (`item[0] == 0` at +16 with
/// `exp > 0` at +44), checks each of the 3 reward items (+16, counts +40) against table 114 (`stack_count` at
/// +2002 for grocery subtype 2 at +2, count 1 otherwise, and `attr_max.max_item_count`), and checks `exp` against
/// `attr_max.max_exp`. Returns 0 or 32.
// LIFT: `ItemRecordGrocery::stack_count` is at PDB offset +2002 (`0x7D2` in `types.h`).
pub fn validate_duel_bot_training_room_reward(
    dc: &mut DebugChecker,
    tables: &RawTables,
    attr_max: DuelBotTrainingRewardAttrMax,
) -> u64 {
    let mut ok = true;
    if attr_max.max_item_count == 0 {
        fail(
            dc,
            format_args!(
                "validate duelbot-training-room-reward, not found field name, field name:reward-item-count"
            ),
        );
        ok = false;
    }
    if attr_max.max_exp == 0 {
        fail(
            dc,
            format_args!(
                "validate duelbot-training-room-reward, not found field name, field name:reward-exp"
            ),
        );
        ok = false;
    }
    for (_, rec) in tables.snapshot(DUEL_BOT_TRAINING_ROOM_REWARD_LOADER_DEF) {
        let job = rec.i8_at(8);
        let grade = rec.i16_at(10);
        let achievement = rec.i8_at(12);
        let exp = rec.i32_at(44);
        if rec.u64_at(16) == 0 && exp > 0 {
            fail(
                dc,
                format_args!(
                    "validate duelbot-training-room-reward, only have exp, job:{job}, grade:{grade}, achievement:{achievement}, exp:{exp}"
                ),
            );
            ok = false;
        }
        for i in 0..3_usize {
            let item_key = rec.u64_at(16 + 8 * i);
            if item_key == 0 {
                continue;
            }
            let item_signed = item_key.cast_signed();
            let count = rec.i8_at(40 + i);
            // BUG(fixed): 0x655460: the original dereferences `item` when `Find` returns null.
            // Fix: skip item type and stack checks when missing, as the lift does. Client sees: no daemon crash.
            if let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) {
                let item_type = item.i16_at(2);
                if item_type != 2 && count != 1 {
                    fail(
                        dc,
                        format_args!(
                            "validate duelbot-training-room-reward, non-stackable item, job:{job}, grade:{grade}, achievement:{achievement}, item:{item_signed}, rewardItemCount:{count}"
                        ),
                    );
                    ok = false;
                }
                if item_type == 2 {
                    if item.i16_at(2002) < i16::from(count) {
                        fail(
                            dc,
                            format_args!(
                                "validate duelbot-training-room-reward, out of range the stack count, job:{job}, grade:{grade}, achievement:{achievement}, item:{item_signed}, rewardItemCount:{count}"
                            ),
                        );
                        ok = false;
                    }
                    if attr_max.max_item_count == i64::from(count) {
                        fail(
                            dc,
                            format_args!(
                                "validate duelbot-training-room-reward, out of range the max count, job:{job}, grade:{grade}, achievement:{achievement}, item:{item_signed}, rewardItemCount:{count}"
                            ),
                        );
                        ok = false;
                    }
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "validate duelbot-training-room-reward, cannot find item data, job:{job}, grade:{grade}, achievement:{achievement}, item:{item_signed}"
                    ),
                );
                ok = false;
            }
            if count == 0 {
                // PARITY: the C++ prints `itemCount[1]` (+41) for every slot on this line (0x655460).
                let slot1 = rec.i8_at(41);
                fail(
                    dc,
                    format_args!(
                        "validate duelbot-training-room-reward, itemcount is zero, job:{job}, grade:{grade}, achievement:{achievement}, item:{item_signed}, rewardItemCount:{slot1}"
                    ),
                );
                ok = false;
            }
        }
        if attr_max.max_exp == i64::from(exp) {
            fail(
                dc,
                format_args!(
                    "validate duelbot-training-room-reward, out of range the rewardExp, job:{job}, grade:{grade}, achievement:{achievement}, rewardExp:{exp}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 32 }
}

/// Class enable flags read by [`validate_duel_member_display_skill`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelMemberDisplaySkillRules {
    /// Job 4 (`_shooterEnable`).
    pub shooter_enable: bool,
    /// Job 11 (`_warriorEnable`).
    pub warrior_enable: bool,
    /// Job 12 (`_archerEnable`).
    pub archer_enable: bool,
    /// Job 13 (`_spearMasterEnable`).
    pub spear_master_enable: bool,
    /// Job 14 (`_thundererEnable`).
    pub thunderer_enable: bool,
}

/// PDB: `Data::validateDuelMemberDisplaySkill` (GameDaemon 0x656e00).
///
/// Iterates jobs `1..15` (skipping disabled classes in `rules`) and styles `0..10`. Whenever table 211 contains
/// `job | (style << 8) | (256 << 16)`, requires a matching record in table 73 (`job | (style << 8)`) with 4
/// non-zero `u32` skill ids at +16. Returns 0 or 2048.
// ❓ `CreatureProperty::JOB_NAMES` and `Data::SKILLTRAIT_JOB_STYLE_NAMES` are empty placeholders in the lift;
// the port takes name closures for log output.
pub fn validate_duel_member_display_skill(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rules: DuelMemberDisplaySkillRules,
    job_name: &impl Fn(i32) -> String,
    style_name: &impl Fn(i32) -> String,
) -> u64 {
    let mut ok = true;
    for job in 1..15_i32 {
        let disabled = match job {
            4 => !rules.shooter_enable,
            11 => !rules.warrior_enable,
            12 => !rules.archer_enable,
            13 => !rules.spear_master_enable,
            14 => !rules.thunderer_enable,
            _ => false,
        };
        if disabled {
            continue;
        }
        let job_byte = u32::from(job.to_le_bytes()[0]);
        for style in 0..10_i32 {
            let style_byte = u32::from(style.to_le_bytes()[0]);
            let trait_key = u64::from(job_byte | (style_byte << 8) | (256_u32 << 16));
            if tables.find(SKILL_TRAIT_LOADER_DEF, trait_key).is_none() {
                continue;
            }
            let display_key = u64::from(job_byte | (style_byte << 8));
            let jname = job_name(job);
            let sname = style_name(style);
            if let Some(rec) = tables.find(DUEL_MEMBER_DISPLAY_SKILL_LOADER_DEF, display_key) {
                for n in 0..4_usize {
                    if rec.u32_at(16 + 4 * n) == 0 {
                        let nth = n + 1;
                        fail(
                            dc,
                            format_args!(
                                "validate DuelMemberDisplaySkill, invalid skill_id. job:{jname}, job-style:{sname}, skill-id-{nth}"
                            ),
                        );
                        ok = false;
                    }
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "validate DuelMemberDisplaySkill, job/job-style data not exist. job:{jname}, job-style:{sname}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 2048 }
}

/// Returns the `power-percent` min field byte offset (`632` or `640`) for effect types in the range check table.
fn effect_power_percent_offset(eff_type: i16) -> Option<usize> {
    match eff_type {
        5..=16 | 31 | 32 | 49 | 95..=100 => Some(632),
        20 | 56 | 115 | 116 | 125 | 127..=132 | 585..=588 | 594..=597 | 600 => Some(640),
        _ => None,
    }
}

/// PDB: `Data::validateEffect` (GameDaemon 0x645b80).
///
/// Walks table 75. Validates effect subtype (+2 != 0), instant buff eligibility (+56 == 0), 8 ability modifiers
/// (+496, +512 via `field_def`), passive explosion fields (+625, +626), accumulated damage type (+640 for types
/// `2..=4`), buff-type 6 rules (types `639..=640`), passive duration formula (+171, +28), subtype-specific
/// rules (51 -> table 42, 620 -> complete-achievement, 628 -> 16 mastery modifiers at +632/+664), and power
/// percent range `<= 30000`. Returns 0 or 512.
// ❓ `CreatureProperty::fieldDefine` and the effect subtype/buff name tables are not populated in the lift; the
// port takes `field_def(field_id) -> (max_val, field_name)`.
pub fn validate_effect(
    dc: &mut DebugChecker,
    tables: &RawTables,
    field_def: &impl Fn(u16) -> (i64, String),
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(EFFECT_LOADER_DEF) {
        let eff_type = rec.i16_at(2);
        let id = rec.i32_at(8);
        if eff_type == 0 {
            fail(
                dc,
                format_args!("validateEffect, invalid effect type, effectId:{id}, type:none"),
            );
            ok = false;
            continue;
        }
        let alias = wide_text(rec.alias());
        let buff_type = rec.i8_at(56);
        let mut instant_bad = false;
        if buff_type == 0 {
            if eff_type > 584
                && !matches!(
                    eff_type,
                    593 | 596 | 597 | 606 | 608 | 623 | 626 | 631 | 634 | 638
                )
            {
                instant_bad = true;
            }
            if eff_type < 583
                && !matches!(
                    eff_type,
                    5..=23 | 25..=53 | 115 | 117 | 120 | 130 | 131 | 132
                )
            {
                instant_bad = true;
            }
        }
        if instant_bad {
            fail(
                dc,
                format_args!(
                    "validateEffect, this type should not be instant buff-type, effect:{alias}, sub-type:"
                ),
            );
            ok = false;
            continue;
        }
        for i in 0..8_usize {
            let fid = rec.u16_at(496 + 2 * i);
            if fid != 0 {
                let fval = rec.i64_at(512 + 8 * i);
                let (max_val, fname) = field_def(fid);
                if max_val < fval {
                    fail(
                        dc,
                        format_args!(
                            "validateEffect, overflow modify-ability-diff value, effect:{alias}, fieldName:{fname}, defineMax:{max_val}, dataValue:{fval}"
                        ),
                    );
                    ok = false;
                }
            }
        }
        if buff_type != 0 {
            if rec.i8_at(625) != 0 {
                fail(
                    dc,
                    format_args!(
                        "validateEffect, passive effect can not use accumulated-damage-explosion-target-slot, effect:{alias}, sub-type:, accumulated-damage-explosion-target-slot:"
                    ),
                );
                ok = false;
            }
            if rec.i8_at(626) != 0 {
                fail(
                    dc,
                    format_args!(
                        "validateEffect, passive effect can not use accumulated-damage-explosion-use-type, effect:{alias}, sub-type:, accumulated-damage-explosion-use-type:"
                    ),
                );
                ok = false;
            }
        }
        if matches!(eff_type, 2..=4) && !matches!(rec.i8_at(640), 1 | 2) {
            fail(
                dc,
                format_args!(
                    "validateEffect, accumulated-damage-type field must be FAO or FSO, effect:{alias}, sub-type:, accumulated-damage-type:"
                ),
            );
            ok = false;
        }
        if matches!(eff_type, 639 | 640) {
            if buff_type != 6 {
                fail(
                    dc,
                    format_args!(
                        "validateEffect, this effect must be a buff-type 6, effect:{alias}, sub-type:, buff-type:"
                    ),
                );
                ok = false;
            }
            if rec.i8_at(192) == 0 {
                fail(
                    dc,
                    format_args!(
                        "validateEffect, this effect needs a value in the field at +192, effect:{alias}, sub-type:"
                    ),
                );
                ok = false;
            }
        }
        let duration = rec.i32_at(28);
        if rec.i8_at(171) == 1 && duration >= 1_000_000 {
            fail(
                dc,
                format_args!(
                    "validateEffect, over flow passive-duration(1000sec) for apply-duration-formula, effectId:{id}, passive-duration:{duration}msec"
                ),
            );
            ok = false;
        }
        match eff_type {
            51 => {
                if buff_type != 0 {
                    fail(
                        dc,
                        format_args!("validateEffect, this effect must not be passive, effectId:{id}"),
                    );
                    ok = false;
                }
                let quota_id = rec.i32_at(632);
                // PARITY: the C++ passes `*reinterpret_cast<int *>(rec + 632)` to `Find(unsigned __int64)` (0x645b80).
                let quota_key = i64::from(quota_id).cast_unsigned();
                if tables.find(CONTENT_QUOTA_LOADER_DEF, quota_key).is_none() {
                    fail(
                        dc,
                        format_args!(
                            "validateEffect, cannot find the linked record, effectId:{id}, key:{quota_id}"
                        ),
                    );
                    ok = false;
                }
            }
            620 => {
                if duration != 0
                    || rec.i32_at(32) != 0
                    || rec.i32_at(36) != 0
                    || rec.i8_at(40) != 0
                    || rec.i8_at(27) != 0
                    || rec.i8_at(192) != 0
                    || rec.i8_at(26) != 0
                    || buff_type != 1
                {
                    fail(
                        dc,
                        format_args!(
                            "validateEffect, check fail complete-achievement effect requirement, effectId:{id}"
                        ),
                    );
                    ok = false;
                }
            }
            628 => {
                for j in 0..16_usize {
                    let mid = rec.u16_at(632 + 2 * j);
                    if mid != 0 {
                        let mval = rec.i64_at(664 + 8 * j);
                        let (max_val, fname) = field_def(mid);
                        if max_val < mval {
                            fail(
                                dc,
                                format_args!(
                                    "validateEffect, overflow modify-ability-diff-for-mastery value, effect:{alias}, fieldName:{fname}, defineMax:{max_val}, dataValue:{mval}"
                                ),
                            );
                            ok = false;
                        }
                    }
                }
            }
            _ => {}
        }
        if let Some(off) = effect_power_percent_offset(eff_type) {
            let mn = rec.i32_at(off);
            let mx = rec.i32_at(off + 4);
            if mx.wrapping_sub(mn) > 30_000 {
                fail(
                    dc,
                    format_args!(
                        "validateEffect, power-percent-max({mx}) minus power-percent-min({mn}) is greater than the power-percent range limit(30000), effectId:{id}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 512 }
}

/// PDB: `Data::validateEnv` (GameDaemon 0x646bf0).
///
/// Walks table 250 (`ZoneEnv2Spawn`) and validates its linked env record (+24 in table 248): oceanic/fall spawn
/// types (13/14 vs +12), fielditem drop links (+48 in table 86 and 3 keys at +24 in table 85, clearing bad links
/// and clamping required levels), policy count on subtype 7 (+800, +808, +816), zone checks on subtype 11 via
/// `geo_zone_attraction`, and fishing field checks on subtype 17 (+792 in table 90) when `enable_fish_system` is
/// true. Returns 0 or 1024.
// ❓ Several log strings of 0x646bf0 are placeholders in `datamanager_cpp_2.cpp`; the port keeps them.
// BUG: 0x646bf0: invalid fish grade order logs a failure without clearing `ok`. Kept.
pub fn validate_env(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    enable_fish_system: bool,
    geo_zone_attraction: &impl Fn(u32) -> Option<i16>,
) -> u64 {
    let mut ok = true;
    for (_, spawn) in tables.snapshot(ZONE_ENV2_SPAWN_LOADER_DEF) {
        let env_key = spawn.u64_at(24);
        let Some(mut env) = tables.find(ZONE_ENV2_LOADER_DEF, env_key).cloned() else {
            continue;
        };
        let mut env_changed = false;
        let spawn_alias = wide_text(spawn.alias());
        let spawn_type = spawn.i16_at(12);
        let env_type = env.i16_at(2);

        if env_type == 13 && spawn_type != 127 {
            tracing::error!("[env data], oceanic env2spawn must use type 127, env2spawn-alias:{spawn_alias}");
        } else if env_type == 14 && spawn_type != 126 {
            tracing::error!(
                "[env data], fall type env2spawn must use type 126, env2spawn-alias:{spawn_alias}"
            );
        }

        let drop_key = env.u64_at(48);
        if drop_key != 0 {
            if matches!(env_type, 0 | 15 | 16 | 17) {
                fail(
                    dc,
                    format_args!("[env data], invalid env type for env2spawn, alias:{spawn_alias}"),
                );
                env.set_u64_at(48, 0);
                env_changed = true;
            } else if let Some(sub) = tables.find(FIELDITEM_DROP_LOADER_DEF, drop_key).cloned() {
                let t = sub.i16_at(2);
                if t != 1 && t != 2 {
                    tracing::error!("[env data], invalid env type, env2spawn-alias:{spawn_alias}");
                    env.set_u64_at(48, 0);
                    env_changed = true;
                }
                let level = env.i32_at(144);
                for n in 0..3_usize {
                    let k = sub.u64_at(24 + 8 * n);
                    // BUG(fixed): 0x646bf0: the original dereferences `ref` without a null check when a key in
                    // table 86 is absent from table 85. Fix: skip missing records. Client sees: no daemon crash.
                    if k != 0
                        && let Some(ref_rec) = tables.find_mut(FIELDITEM_LOADER_DEF, k)
                    {
                        let req_level = ref_rec.i32_at(24);
                        if level != 0 && level < req_level {
                            let ref_id = ref_rec.i32_at(8);
                            fail(
                                dc,
                                format_args!(
                                    "[env data], level of env is lower than required {req_level}, level:{level}, env2spawn-alias:{spawn_alias}, id:{ref_id}"
                                ),
                            );
                            ref_rec.set_i32_at(24, level);
                        }
                    }
                }
            }
        }
        if env_changed {
            tables.put(ZONE_ENV2_LOADER_DEF, env_key, env.clone());
        }

        if env_type == 7 {
            let p_flag = env.i8_at(816) != 0;
            let p_a = env.u64_at(800) != 0;
            let p_b = env.u64_at(808) != 0;
            if !p_flag && !p_a && !p_b {
                dm_crash(
                    dc,
                    format_args!("[env data], env data policy is empty, env2spawn-alias:{spawn_alias}"),
                );
                ok = false;
            }
            let count = i32::from(p_flag) + i32::from(p_a) + i32::from(p_b);
            if count > 1 {
                dm_crash(
                    dc,
                    format_args!("[env data], env data policy is duplicated, env2spawn-alias:{spawn_alias}"),
                );
                ok = false;
            }
        }

        if env_type == 11 {
            let zone_id = spawn.u32_at(8);
            let zone_id_signed = spawn.i32_at(8);
            match geo_zone_attraction(zone_id) {
                None => {
                    fail(
                        dc,
                        format_args!(
                            "[env data], invalid zone data. zone-id:{zone_id_signed}, env2spawn-alias:{spawn_alias}"
                        ),
                    );
                    ok = false;
                }
                Some(157) => {
                    let v = env.i32_at(36);
                    if v > 0 {
                        fail(
                            dc,
                            format_args!("[env data], invalid value {v}, env2spawn-alias:{spawn_alias}"),
                        );
                        ok = false;
                    }
                }
                Some(_) => {
                    let v = env.i32_at(144);
                    if v > 0 {
                        fail(
                            dc,
                            format_args!("[env data], invalid level {v}, env2spawn-alias:{spawn_alias}"),
                        );
                        ok = false;
                    }
                }
            }
        }

        if env_type == 17 && enable_fish_system {
            let zone_id = spawn.u32_at(8);
            let zone_id_signed = spawn.i32_at(8);
            let _ = geo_zone_attraction(zone_id);
            if let Some(fish) = tables.find(FISHING_FIELD_LOADER_DEF, env.u64_at(792)) {
                let fish_id = fish.i16_at(8);
                let grade_sum = i32::from(fish.i8_at(825))
                    + i32::from(fish.i8_at(827))
                    + i32::from(fish.i8_at(824))
                    + i32::from(fish.i8_at(826))
                    + i32::from(fish.i8_at(828));
                if grade_sum <= 0 {
                    fail(
                        dc,
                        format_args!(
                            "[env data], fish zone:{zone_id_signed}, env2spawn-alias:{spawn_alias}, no fish grade, fish:{fish_id}"
                        ),
                    );
                    ok = false;
                }
                let bad_order = (fish.i8_at(824) > 0 && fish.i32_at(1252) <= fish.i32_at(1256))
                    || (fish.i8_at(825) > 0 && fish.i32_at(1256) <= fish.i32_at(1260))
                    || (fish.i8_at(826) > 0 && fish.i32_at(1260) <= fish.i32_at(1264))
                    || (fish.i8_at(827) > 0 && fish.i32_at(1264) <= fish.i32_at(1268));
                if bad_order {
                    fail(
                        dc,
                        format_args!(
                            "[env data], fish zone:{zone_id_signed}, env2spawn-alias:{spawn_alias}, invalid fish grade order, fish:{fish_id}"
                        ),
                    );
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "[env data], invalid fish data, zone:{zone_id_signed}, env2spawn-alias:{spawn_alias}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 1024 }
}

/// PDB: `Data::validateFish` (GameDaemon 0x65cd50).
///
/// When `enable_fish_system` (+0x789) is true, walks table 89 and checks `size_min < size_max` (+24, +28),
/// `hookset_available_time_min <= hookset_available_time_max` (+40, +42), positive life contents point (+44) and
/// CQ reduction (+46), and `distribution_type` (+32) in table 171. Returns 0 or `0x10_0000_0000`.
pub fn validate_fish(dc: &mut DebugChecker, tables: &RawTables, enable_fish_system: bool) -> u64 {
    if !enable_fish_system {
        return 0;
    }
    let mut ok = true;
    for (_, rec) in tables.snapshot(FISH_LOADER_DEF) {
        let id = rec.i16_at(8);
        let size_min = rec.i32_at(24);
        let size_max = rec.i32_at(28);
        if size_min >= size_max {
            fail(
                dc,
                format_args!(
                    "validate Fish, size is invalid, fish-id:{id}, size-min:{size_min} > size-max:{size_max}"
                ),
            );
            ok = false;
        }
        let hook_min = rec.i16_at(40);
        let hook_max = rec.i16_at(42);
        if hook_min > hook_max {
            fail(
                dc,
                format_args!(
                    "validate Fish, hookset available time is invalid, fish-id:{id}, hookset-available-time-min:{hook_min} > hookset-available-time-max:{hook_max}"
                ),
            );
            ok = false;
        }
        let acquire_point = rec.i16_at(44);
        let reduce_cq = rec.i8_at(46);
        if acquire_point <= 0 || reduce_cq <= 0 {
            fail(
                dc,
                format_args!(
                    "validate Fish,fishId:{id}, acquireLifeContentsPoint(cur:{acquire_point}) <= 0 or reduceLifeContentsCqAmount(cur:{reduce_cq}) <= 0, "
                ),
            );
            ok = false;
        }
        if tables
            .find(RANDOM_DISTRIBUTION_LOADER_DEF, rec.u64_at(32))
            .is_none()
        {
            fail(
                dc,
                format_args!("validate Fish, invalid distribution-type, fish-id:{id}"),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x10_0000_0000 }
}

/// PDB: `Data::validateFishingField` (GameDaemon 0x65cf80).
///
/// When `enable_fish_system` (+0x789) is true, walks table 90 and requires `waiting_time_min` (+1272) to be at
/// least `bonus_reduce_waiting_time_amount` (+1292). Returns 0 or `0x2000_0000_0000_0000`.
pub fn validate_fishing_field(dc: &mut DebugChecker, tables: &RawTables, enable_fish_system: bool) -> u64 {
    if !enable_fish_system {
        return 0;
    }
    let mut ok = true;
    for (_, rec) in tables.snapshot(FISHING_FIELD_LOADER_DEF) {
        let wait_min = rec.i16_at(1272);
        let reduce = rec.i16_at(1292);
        if wait_min < reduce {
            ok = false;
            fail(
                dc,
                format_args!(
                    "validate fishing field, must reduce waiting time less than wait time min, bonus_reduce_waiting_time_amount:{reduce}, waiting_time_min:{wait_min}"
                ),
            );
        }
    }
    if ok { 0 } else { 0x2000_0000_0000_0000 }
}

/// PDB: `Data::validateFormulaConstant` (GameDaemon 0x65f910).
///
/// Does nothing when `product_type != PRODUCT_TYPE_REMASTER` (2). Otherwise walks table 92 and stores the sole
/// record key in `formula_constant_record_key`, failing on duplicates or an empty table. Returns 0 or
/// `0x800_0000_0000_0000`.
// ❓ The 2 failure format strings of 0x65f910 are not in the lift cache; the lift wordings are kept.
pub fn validate_formula_constant(
    dc: &mut DebugChecker,
    tables: &RawTables,
    product_type: i16,
    formula_constant_record_key: &mut Option<u64>,
) -> u64 {
    if product_type != PRODUCT_TYPE_REMASTER {
        return 0;
    }
    let mut ok = true;
    for (key, rec) in tables.snapshot(FORMULA_CONSTANT_LOADER_DEF) {
        if formula_constant_record_key.is_some() {
            let rec_key = rec.i64_at(8);
            tracing::error!(
                "[datamanager], Data::FormulaConstantData::SetFormulaConstantRecord, failed to set FormulaConstant Data, already exist, key:{rec_key}"
            );
            fail(
                dc,
                format_args!(
                    "validate formula-constant, failed to set formula-constant record, key:{rec_key}"
                ),
            );
            ok = false;
        } else {
            *formula_constant_record_key = Some(key);
        }
    }
    if formula_constant_record_key.is_none() {
        fail(
            dc,
            format_args!("validate formula-constant, formula-constant record not exist"),
        );
        ok = false;
    }
    if ok { 0 } else { 0x800_0000_0000_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    #[test]
    fn validate_difficulty_type_and_modify_branches() {
        let mut dc = DebugChecker::default();
        let mut state = DifficultyTypeState::default();
        let mut t = RawTables::default();
        // Empty table -> fallback default id 2 / idx 1, returns 256.
        assert_eq!(validate_difficulty_type(&mut dc, &mut state, &mut t), 256);
        assert_eq!(
            (
                state.default_difficulty_type_id,
                state.default_difficulty_type_data_idx
            ),
            (2, 1)
        );

        let diff = |id: i8, max_p: i8, is_def: bool, is_pvp: bool| {
            let mut r = RawRecord::zeroed(32);
            r.set_i8_at(8, id);
            r.set_i8_at(24, max_p);
            r.set_u8_at(25, u8::from(is_def));
            r.set_u8_at(26, u8::from(is_pvp));
            r
        };
        t.insert(
            DIFFICULTY_TYPE_LOADER_DEF,
            [(1_u64, diff(3, 6, true, false)), (2, diff(4, 6, false, true))].into(),
        );
        assert_eq!(validate_difficulty_type(&mut dc, &mut state, &mut t), 0);
        assert_eq!(state.default_difficulty_type_key, Some(1));
        assert_eq!(state.pvp_difficulty_type_key, Some(2));
        assert_eq!(
            (
                state.default_difficulty_type_id,
                state.default_difficulty_type_data_idx
            ),
            (3, 2)
        );

        // max_party > 6 clamps to 6 and returns 256.
        t.insert(
            DIFFICULTY_TYPE_LOADER_DEF,
            [(1_u64, diff(3, 8, true, true))].into(),
        );
        assert_eq!(validate_difficulty_type(&mut dc, &mut state, &mut t), 256);
        assert_eq!(
            t.find(DIFFICULTY_TYPE_LOADER_DEF, 1).map(|r| r.i8_at(24)),
            Some(6)
        );

        // DifficultyTypeModify: valid mysterious store NPC vs non-store NPC.
        let mut spawn = RawRecord::zeroed(32).with_alias("sp");
        spawn.set_u64_at(24, 100);
        t.insert(ZONE_NPC_SPAWN_LOADER_DEF, [(10_u64, spawn)].into());
        let mut npc = RawRecord::zeroed(0x8C0).with_alias("npc");
        npc.set_u8_at(0x8B8, 1);
        t.insert(NPC_LOADER_DEF, [(100_u64, npc.clone())].into());
        let mut dtm = RawRecord::zeroed(0x48).with_alias("dtm");
        dtm.set_u64_at(40, 10);
        t.insert(DIFFICULTY_TYPE_MODIFY_LOADER_DEF, [(1_u64, dtm)].into());
        assert_eq!(validate_difficulty_type_modify(&mut dc, &t), 0);

        npc.set_u8_at(0x8B8, 0);
        t.insert(NPC_LOADER_DEF, [(100_u64, npc)].into());
        assert_eq!(validate_difficulty_type_modify(&mut dc, &t), 0x10_0000_0000_0000);
    }

    #[test]
    fn validate_duel_bot_reward_and_display_skill_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut bot = RawRecord::zeroed(80).with_alias("db");
        bot.set_u64_at(64, 1);
        bot.set_u64_at(72, 2);
        t.insert(DUEL_BOT_LOADER_DEF, [(1_u64, bot)].into());
        assert_eq!(validate_duel_bot(&mut dc, &t), 0);
        t.insert(DUEL_BOT_LOADER_DEF, [(1_u64, RawRecord::zeroed(80))].into());
        assert_eq!(validate_duel_bot(&mut dc, &t), 16);

        // DuelBotTrainingRoomReward: ok, then missing attr defs + exp-only + missing item + stack overflow + maxExp.
        let mut groc = RawRecord::zeroed(2010);
        groc.set_i16_at(2, 2);
        groc.set_i16_at(2002, 5);
        t.insert(ITEM_LOADER_DEF, [(10_u64, groc)].into());
        let mut rew = RawRecord::zeroed(56);
        rew.set_u64_at(16, 10);
        rew.set_i8_at(40, 5);
        rew.set_i32_at(44, 100);
        t.insert(DUEL_BOT_TRAINING_ROOM_REWARD_LOADER_DEF, [(1_u64, rew)].into());
        assert_eq!(
            validate_duel_bot_training_room_reward(&mut dc, &t, DuelBotTrainingRewardAttrMax::default()),
            0
        );
        let mut bad_rew = RawRecord::zeroed(56);
        bad_rew.set_u64_at(24, 99); // item[0] == 0 with exp > 0, item[1] missing & count 0
        bad_rew.set_u64_at(32, 10);
        bad_rew.set_i8_at(42, 6); // stack overflow + equals max_item_count
        bad_rew.set_i32_at(44, 500);
        t.insert(
            DUEL_BOT_TRAINING_ROOM_REWARD_LOADER_DEF,
            [(1_u64, bad_rew)].into(),
        );
        assert_eq!(
            validate_duel_bot_training_room_reward(
                &mut dc,
                &t,
                DuelBotTrainingRewardAttrMax {
                    max_item_count: 0,
                    max_exp: 0,
                }
            ),
            32
        );

        // DuelMemberDisplaySkill: disabled job skipped, present trait with valid vs missing/zero skill.
        let trait_key = u64::from(1_u32 | (2_u32 << 8) | (256_u32 << 16));
        let disp_key = u64::from(1_u32 | (2_u32 << 8));
        let disabled_trait = u64::from(4_u32 | (256_u32 << 16));
        t.insert(
            SKILL_TRAIT_LOADER_DEF,
            [
                (trait_key, RawRecord::zeroed(16)),
                (disabled_trait, RawRecord::zeroed(16)),
            ]
            .into(),
        );
        let mut disp = RawRecord::zeroed(32);
        for n in 0..4_usize {
            disp.set_u32_at(16 + 4 * n, 100);
        }
        t.insert(DUEL_MEMBER_DISPLAY_SKILL_LOADER_DEF, [(disp_key, disp)].into());
        assert_eq!(
            validate_duel_member_display_skill(
                &mut dc,
                &t,
                DuelMemberDisplaySkillRules::default(),
                &|j| format!("J{j}"),
                &|s| format!("S{s}")
            ),
            0
        );
        t.insert(
            DUEL_MEMBER_DISPLAY_SKILL_LOADER_DEF,
            [(disp_key, RawRecord::zeroed(32))].into(),
        );
        assert_eq!(
            validate_duel_member_display_skill(
                &mut dc,
                &t,
                DuelMemberDisplaySkillRules {
                    shooter_enable: true,
                    ..DuelMemberDisplaySkillRules::default()
                },
                &|j| format!("J{j}"),
                &|s| format!("S{s}")
            ),
            2048
        );
    }

    #[test]
    fn validate_effect_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        t.insert(CONTENT_QUOTA_LOADER_DEF, [(7_u64, RawRecord::zeroed(16))].into());

        // Valid instant subtype 51 (linked quota 7) and valid complete-achievement subtype 620.
        let mut e51 = RawRecord::zeroed(800);
        e51.set_i16_at(2, 51);
        e51.set_i32_at(632, 7);
        let mut e620 = RawRecord::zeroed(800);
        e620.set_i16_at(2, 620);
        e620.set_i8_at(56, 1);
        t.insert(EFFECT_LOADER_DEF, [(1_u64, e51), (2, e620)].into());
        assert_eq!(validate_effect(&mut dc, &t, &|_| (100, "f".to_owned())), 0);

        // Type 0, disallowed instant (type 2), passive explosion + acc-damage + formula + 628 overflow + power range.
        let mut bad_passive = RawRecord::zeroed(800).with_alias("bp");
        bad_passive.set_i16_at(2, 2);
        bad_passive.set_i8_at(56, 1);
        bad_passive.set_u16_at(496, 1);
        bad_passive.set_i64_at(512, 200);
        bad_passive.set_i8_at(625, 1);
        bad_passive.set_i8_at(626, 1);
        bad_passive.set_i8_at(171, 1);
        bad_passive.set_i32_at(28, 1_000_000);

        let mut bad_639 = RawRecord::zeroed(800);
        bad_639.set_i16_at(2, 639);
        bad_639.set_i8_at(56, 1);

        let mut bad_range = RawRecord::zeroed(800);
        bad_range.set_i16_at(2, 5);
        bad_range.set_i32_at(632, 0);
        bad_range.set_i32_at(636, 40_000);

        let mut bad_51 = RawRecord::zeroed(800);
        bad_51.set_i16_at(2, 51);
        bad_51.set_i8_at(56, 1);
        bad_51.set_i32_at(632, 999);

        let mut bad_628 = RawRecord::zeroed(800).with_alias("m628");
        bad_628.set_i16_at(2, 628);
        bad_628.set_i8_at(56, 1);
        bad_628.set_u16_at(632, 1);
        bad_628.set_i64_at(664, 500);

        t.insert(
            EFFECT_LOADER_DEF,
            [
                (1_u64, RawRecord::zeroed(800)),
                (2, {
                    let mut r = RawRecord::zeroed(800);
                    r.set_i16_at(2, 2);
                    r
                }),
                (3, bad_passive),
                (4, bad_639),
                (5, bad_range),
                (6, bad_51),
                (7, bad_628),
            ]
            .into(),
        );
        assert_eq!(validate_effect(&mut dc, &t, &|_| (100, "f".to_owned())), 512);
    }

    #[test]
    fn validate_env_fish_fishing_field_and_formula_constant_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        // Env: oceanic/fall logs, drop level clamping (missing ref safe), dup policy, zone 157/other, fish grade order.
        let mut drop = RawRecord::zeroed(64);
        drop.set_i16_at(2, 3); // clears env +48
        drop.set_u64_at(24, 50);
        drop.set_u64_at(32, 999); // missing in 85: safely skipped
        t.insert(FIELDITEM_DROP_LOADER_DEF, [(20_u64, drop)].into());
        let mut fi = RawRecord::zeroed(40);
        fi.set_i32_at(24, 30);
        t.insert(FIELDITEM_LOADER_DEF, [(50_u64, fi)].into());
        let mut fish_field = RawRecord::zeroed(1300);
        fish_field.set_i8_at(824, 1);
        fish_field.set_i32_at(1252, 10);
        fish_field.set_i32_at(1256, 20); // bad grade order (logs without clearing ok)
        t.insert(FISHING_FIELD_LOADER_DEF, [(80_u64, fish_field)].into());
        let mut env17_ok = RawRecord::zeroed(830);
        env17_ok.set_i16_at(2, 17);
        env17_ok.set_u64_at(792, 80);
        let mut env13_drop = RawRecord::zeroed(830);
        env13_drop.set_i16_at(2, 13);
        env13_drop.set_u64_at(48, 20);
        env13_drop.set_i32_at(144, 15); // clamps fi +24 from 30 to 15
        let mut s_a = RawRecord::zeroed(40).with_alias("a");
        s_a.set_u64_at(24, 1);
        let mut s_b = RawRecord::zeroed(40).with_alias("b");
        s_b.set_u64_at(24, 2);
        t.insert(ZONE_ENV2_LOADER_DEF, [(1_u64, env17_ok), (2, env13_drop)].into());
        t.insert(ZONE_ENV2_SPAWN_LOADER_DEF, [(1_u64, s_a), (2, s_b)].into());
        assert_eq!(validate_env(&mut dc, &mut t, true, &|_| Some(1)), 0);
        assert_eq!(t.find(FIELDITEM_LOADER_DEF, 50).map(|f| f.i32_at(24)), Some(15));
        assert_eq!(t.find(ZONE_ENV2_LOADER_DEF, 2).map(|e| e.u64_at(48)), Some(0));

        // Env: subtype 7 valid (one policy), then subtype 7 empty + subtype 11 missing zone + subtype 17 missing fish.
        let mut env_ok = RawRecord::zeroed(830);
        env_ok.set_i16_at(2, 7);
        env_ok.set_i8_at(816, 1);
        let mut sp = RawRecord::zeroed(40).with_alias("sp");
        sp.set_i32_at(8, 10);
        sp.set_u64_at(24, 1);
        t.insert(ZONE_ENV2_LOADER_DEF, [(1_u64, env_ok)].into());
        t.insert(ZONE_ENV2_SPAWN_LOADER_DEF, [(1_u64, sp.clone())].into());
        assert_eq!(validate_env(&mut dc, &mut t, true, &|_| Some(157)), 0);

        let mut env_bad7 = RawRecord::zeroed(830);
        env_bad7.set_i16_at(2, 7);
        let mut env_bad11 = RawRecord::zeroed(830);
        env_bad11.set_i16_at(2, 11);
        let mut env_bad17 = RawRecord::zeroed(830);
        env_bad17.set_i16_at(2, 17);
        env_bad17.set_u64_at(48, 99); // cleared to 0
        let mut sp2 = sp.clone();
        sp2.set_u64_at(24, 2);
        let mut sp3 = sp.clone();
        sp3.set_u64_at(24, 3);
        t.insert(
            ZONE_ENV2_LOADER_DEF,
            [(1_u64, env_bad7), (2, env_bad11), (3, env_bad17)].into(),
        );
        t.insert(
            ZONE_ENV2_SPAWN_LOADER_DEF,
            [(1_u64, sp), (2, sp2), (3, sp3)].into(),
        );
        assert_eq!(validate_env(&mut dc, &mut t, true, &|_| None), 1024);
        assert_eq!(t.find(ZONE_ENV2_LOADER_DEF, 3).map(|e| e.u64_at(48)), Some(0));

        // Fish and FishingField: disabled returns 0, valid returns 0, invalid returns error bit.
        assert_eq!(validate_fish(&mut dc, &t, false), 0);
        assert_eq!(validate_fishing_field(&mut dc, &t, false), 0);
        t.insert(
            RANDOM_DISTRIBUTION_LOADER_DEF,
            [(5_u64, RawRecord::zeroed(16))].into(),
        );
        let mut fish_ok = RawRecord::zeroed(48);
        fish_ok.set_i32_at(24, 10);
        fish_ok.set_i32_at(28, 20);
        fish_ok.set_u64_at(32, 5);
        fish_ok.set_i16_at(40, 100);
        fish_ok.set_i16_at(42, 200);
        fish_ok.set_i16_at(44, 1);
        fish_ok.set_i8_at(46, 1);
        t.insert(FISH_LOADER_DEF, [(1_u64, fish_ok)].into());
        assert_eq!(validate_fish(&mut dc, &t, true), 0);
        t.insert(FISH_LOADER_DEF, [(1_u64, RawRecord::zeroed(48))].into());
        assert_eq!(validate_fish(&mut dc, &t, true), 0x10_0000_0000);

        let mut ff = RawRecord::zeroed(1300);
        ff.set_i16_at(1272, 10);
        ff.set_i16_at(1292, 5);
        t.insert(FISHING_FIELD_LOADER_DEF, [(1_u64, ff.clone())].into());
        assert_eq!(validate_fishing_field(&mut dc, &t, true), 0);
        ff.set_i16_at(1292, 20);
        t.insert(FISHING_FIELD_LOADER_DEF, [(1_u64, ff)].into());
        assert_eq!(validate_fishing_field(&mut dc, &t, true), 0x2000_0000_0000_0000);

        // FormulaConstant: non-remaster skips, empty fails, single succeeds, duplicate fails.
        let mut fc_key = None;
        assert_eq!(validate_formula_constant(&mut dc, &t, 1, &mut fc_key), 0);
        assert_eq!(
            validate_formula_constant(&mut dc, &t, PRODUCT_TYPE_REMASTER, &mut fc_key),
            0x800_0000_0000_0000
        );
        t.insert(
            FORMULA_CONSTANT_LOADER_DEF,
            [(7_u64, RawRecord::zeroed(16))].into(),
        );
        assert_eq!(
            validate_formula_constant(&mut dc, &t, PRODUCT_TYPE_REMASTER, &mut fc_key),
            0
        );
        assert_eq!(fc_key, Some(7));
        assert_eq!(
            validate_formula_constant(&mut dc, &t, PRODUCT_TYPE_REMASTER, &mut fc_key),
            0x800_0000_0000_0000
        );
    }
}
