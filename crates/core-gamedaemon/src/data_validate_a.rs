//! `DataManager.cpp` of card gd-10 (lift file `datamanager_cpp_3.cpp`): `Data::validate*` functions for
//! account post charge, attraction reward, badge synthesis recipe, battle field grade, battle royal field and
//! event, board gacha and reward, boss challenge, and boss NPC.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the account post charge table.
const ACCOUNT_POST_CHARGE_LOADER_DEF: usize = 2;
/// The loader index of the attraction reward table.
const ATTRACTION_REWARD_LOADER_DEF: usize = 9;
/// The loader index of the badge synthesis recipe table.
const BADGE_SYNTHESIS_RECIPE_LOADER_DEF: usize = 12;
/// The loader index of the battle field grade table.
const BATTLE_FIELD_GRADE_LOADER_DEF: usize = 13;
/// The loader index of the battle royal field table.
const BATTLE_ROYAL_FIELD_LOADER_DEF: usize = 14;
/// The loader index of the battle royal field event table.
const BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF: usize = 16;
/// The loader index of the board gacha table.
const BOARD_GACHA_LOADER_DEF: usize = 20;
/// The loader index of the board gacha reward table.
const BOARD_GACHA_REWARD_LOADER_DEF: usize = 21;
/// The loader index of the boss challenge table.
const BOSS_CHALLENGE_LOADER_DEF: usize = 23;
/// The loader index of the boss challenge round table.
const BOSS_CHALLENGE_ROUND_LOADER_DEF: usize = 24;
/// The loader index of the boss NPC table.
const BOSS_NPC_LOADER_DEF: usize = 26;
/// The loader index of the effect table.
const EFFECT_LOADER_DEF: usize = 75;
/// The loader index of the public raid table.
const PUBLIC_RAID_LOADER_DEF: usize = 165;
/// The loader index of the zone PC spawn table.
const ZONE_PC_SPAWN_LOADER_DEF: usize = 258;
/// The loader index of the zone respawn table.
const ZONE_RESPAWN_LOADER_DEF: usize = 259;

/// Truncates an `i32` to `i16` (`static_cast<short>`).
// PARITY: the C++ truncates `maxRadius` to `short` in `validateBattleRoyalFieldEvent` (0x658060).
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// PDB: `Data::validateAccountPostCharge` (GameDaemon 0x654ff0).
///
/// Walks table 2. Each of the first `charge_item_total_count` (+56) slots must have a non-zero item key (+32)
/// and amount (+48), and the item must exist in table 114. A bad slot logs a crash and stops checking that
/// record. Returns 0 or 8.
pub fn validate_account_post_charge(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ACCOUNT_POST_CHARGE_LOADER_DEF) {
        let count = usize::try_from(rec.i8_at(56)).unwrap_or(0);
        for i in 0..count {
            let item_key = rec.u64_at(32 + 8 * i);
            let amount = rec.i32_at(48 + 4 * i);
            if item_key == 0 || amount == 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid account post charge data, not found charge item, chargeItemIndex:{i}"
                    ),
                );
                ok = false;
                break;
            }
            if tables.find(ITEM_LOADER_DEF, item_key).is_none() {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid account post charge data, not found charge item, charge-alias:{}, chargeItemIndex:{i}",
                        wide_text(rec.alias())
                    ),
                );
                ok = false;
                break;
            }
        }
    }
    if ok { 0 } else { 8 }
}

/// PDB: `Data::validateAttractionReward` (GameDaemon 0x659220).
///
/// Walks table 9. For `key_type == 1` (+8), `key_id` (+10) must not exceed 20. Each non-zero reward item (+16,
/// up to 3) must exist in table 114 with a positive count (+40): grocery items (type 2 at +2) must not exceed
/// `max_stack_count` (+2002) and other items must have count 1. Returns 0 or `0x20_0000_0000`.
pub fn validate_attraction_reward(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ATTRACTION_REWARD_LOADER_DEF) {
        let key_type = rec.i8_at(8);
        let key_id = rec.i16_at(10);
        if key_type == 1 && key_id > 20 {
            fail(
                dc,
                format_args!(
                    "validateAttractionReward, invalid id when battle royal attraction reward, maxValue:20, id:{key_id}"
                ),
            );
            ok = false;
        }
        for i in 0..3_usize {
            let reward_item = rec.u64_at(16 + 8 * i);
            if reward_item == 0 {
                break;
            }
            let Some(item) = tables.find(ITEM_LOADER_DEF, reward_item) else {
                fail(
                    dc,
                    format_args!(
                        "validateAttractionReward, invalid reward item, key.type:{key_type}, key.id:{key_id}, rewardItemIndex:{i}"
                    ),
                );
                ok = false;
                continue;
            };
            let count = rec.i8_at(40 + i);
            if count <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validateAttractionReward, invalid reward item zero count, key.type:{key_type}, key.id:{key_id}, rewardItemIndex:{i}"
                    ),
                );
                ok = false;
            } else if item.i16_at(2) == 2 {
                let stack_count = item.i16_at(2002);
                if stack_count < i16::from(count) {
                    fail(
                        dc,
                        format_args!(
                            "validateAttractionReward, invalid reward item count, overflow stack count, key.type:{key_type}, key.id:{key_id}, rewardItemIndex:{i}, stackCount:{stack_count}, rewardCount:{count}"
                        ),
                    );
                    ok = false;
                }
            } else if count != 1 {
                fail(
                    dc,
                    format_args!(
                        "validateAttractionReward, reward count is not only one, key.type:{key_type}, key.id:{key_id}, rewardItemIndex:{i}, rewardCount:{count}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x20_0000_0000 }
}

/// PDB: `Data::validateBadgeSynthesisRecipe` (GameDaemon 0x65d1f0).
///
/// Walks table 12 and logs a crash for any record whose `category` (+8) is outside `45..=47`. Always returns 0.
pub fn validate_badge_synthesis_recipe(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    for (_, rec) in tables.snapshot(BADGE_SYNTHESIS_RECIPE_LOADER_DEF) {
        let category = rec.i8_at(8);
        if !(45..=47).contains(&category) {
            dm_crash(
                dc,
                format_args!(
                    "[data], validate badge synthesis recipe, invalid category, alias:{}, category:{category}",
                    wide_text(rec.alias())
                ),
            );
        }
    }
    0
}

/// PDB: `Data::validateBattleFieldGrade` (GameDaemon 0x655350).
///
/// Walks table 13 and writes a debug line per record, or an error log if the table is empty. Always returns 0.
pub fn validate_battle_field_grade(tables: &RawTables) -> u64 {
    let mut found = false;
    for (_, rec) in tables.snapshot(BATTLE_FIELD_GRADE_LOADER_DEF) {
        tracing::debug!(
            "[data], validateBattleFieldGrade, season-type:{}, grade:{}, score:{}, bonus-percent:{} ",
            rec.i8_at(8),
            rec.i8_at(9),
            rec.i32_at(16),
            rec.i16_at(20)
        );
        found = true;
    }
    if !found {
        tracing::error!("[data], validateBattleFieldGrade, BattleFieldGradeData is not found.");
    }
    0
}

/// Rule config values that [`validate_battle_royal_field`] reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleRoyalFieldRules {
    /// PDB: `RuleConfig::_battleRoyalFieldEnable`.
    pub battle_royal_field_enable: bool,
    /// PDB: `RuleConfig::_battleRoyalFieldPartyModeEnable`.
    pub battle_royal_field_party_mode_enable: bool,
    /// PDB: `RuleConfig::_battleRoyalFieldPartyModeMaxPcPerParty`.
    pub battle_royal_field_party_mode_max_pc_per_party: i32,
    /// PDB: `ContentsRuleConfig::_arenaBattleRoyalFieldMatchingEnable` (+0x339).
    pub arena_battle_royal_field_matching_enable: bool,
}

/// PDB: `Data::validateBattleRoyalField` (GameDaemon 0x657b70).
///
/// When `rules.battle_royal_field_enable` is true, validates each record of table 14 against public raid (165),
/// party mode limits, zone (247), finish respawn (259), event (16), standby duration (+60 >= 10000), and enter
/// PC spawn (258). Returns 0 or `0x20_0000`.
// ❓ The original format string for the `stand-by-duration < 10000` failure is not in the lift cache; the lift
// wording is kept.
pub fn validate_battle_royal_field(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rules: BattleRoyalFieldRules,
) -> u64 {
    if !rules.battle_royal_field_enable {
        return 0;
    }
    let mut ok = true;
    for (_, rec) in tables.snapshot(BATTLE_ROYAL_FIELD_LOADER_DEF) {
        let id = rec.i32_at(8);
        let alias = wide_text(rec.alias());
        let zone = rec.u64_at(24);
        let public_raid = rec.u64_at(32);
        let required_party = rec.i8_at(43);
        let stand_by = rec.i32_at(60);
        let finish_respawn = rec.u64_at(88);
        let enter_respawn = rec.u64_at(96);
        let event_alias = rec.u64_at(104);

        if tables.find(PUBLIC_RAID_LOADER_DEF, public_raid).is_none() {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField; cannot find public_raid record, alias:{alias}, id:{id}, public_raid:{}",
                    public_raid.cast_signed()
                ),
            );
            ok = false;
        }
        if rules.battle_royal_field_party_mode_enable {
            let max_pc = rules.battle_royal_field_party_mode_max_pc_per_party;
            if !(2..=6).contains(&max_pc) {
                fail(
                    dc,
                    format_args!(
                        "validate BattleRoyalField; invalid maxPcPerTeam, alias:{alias}, id:{id}, public_raid:{}, maxPcPerParty:{max_pc}",
                        public_raid.cast_signed()
                    ),
                );
                ok = false;
            }
        }
        if rules.arena_battle_royal_field_matching_enable && !(2..=20).contains(&required_party) {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField; invalid required_party_count_party_mode_matching, alias:{alias}, id:{id}, required_party_count_party_mode_matching:{required_party}"
                ),
            );
            ok = false;
        }
        if tables.find(ZONE_LOADER_DEF, zone).is_none() {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField; cannot find battle royal field zone record, alias:{alias}, id:{id}, zone:{}",
                    zone.cast_signed()
                ),
            );
            ok = false;
        }
        if finish_respawn == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, not found 'finish-pc-respawn' field, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        if tables.find(ZONE_RESPAWN_LOADER_DEF, finish_respawn).is_none() {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, invalid finish-pc-respawn data in ZoneRespawnData.xml. alias:{alias}, id:{id}, value:{}",
                    finish_respawn.cast_signed()
                ),
            );
            ok = false;
        }
        if event_alias == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, not found 'event-alias' field. alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        if tables
            .find(BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF, event_alias)
            .is_none()
        {
            fail(
                dc,
                format_args!("validate BattleRoyalField, event-alias is invalid. alias:{alias}, id:{id}"),
            );
            ok = false;
        }
        if stand_by == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, not found 'stand-by-duration' field.  alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        if stand_by < 10_000 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, invalid 'stand-by-duration' field. alias:{alias}, id:{id}, value:{stand_by}"
                ),
            );
            ok = false;
        }
        if tables.find(ZONE_PC_SPAWN_LOADER_DEF, enter_respawn).is_none() {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalField, invalid enter-pc-respawn data in ZoneRespawnData.xml. alias:{alias}, id:{id}, value:{}",
                    enter_respawn.cast_signed()
                ),
            );
            ok = false;
        } else if ok {
            tracing::debug!(
                "[DataManager] validateBattleRoyalField, validate success, alias:{alias}, id:{id}"
            );
        }
    }
    if ok { 0 } else { 0x20_0000 }
}

/// Checks one toxic effect array (`toxic-event-effect` at +232 or `toxic_event_effect2` at +312) of a battle
/// royal field event record.
fn check_toxic_effects(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rec: &RawRecord,
    off: usize,
    step_count: usize,
    field_name: &str,
    ok: &mut bool,
) {
    let id = rec.i32_at(8);
    let alias = wide_text(rec.alias());
    let count = (0..10_usize).filter(|&c| rec.u64_at(off + 8 * c) != 0).count();
    if count != step_count {
        fail(
            dc,
            format_args!(
                "validate BattleRoyalFieldEvent, invalid {field_name} count({count}), expected:{step_count}, alias:{alias}, id:{id}"
            ),
        );
        *ok = false;
    }
    for c in 0..step_count {
        let eff_key = rec.u64_at(off + 8 * c);
        if eff_key == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, not found {field_name}, alias:{alias}, id:{id}"
                ),
            );
            *ok = false;
        }
        if tables.find(EFFECT_LOADER_DEF, eff_key).is_none() {
            let eff_low = low_int(eff_key);
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid {field_name}. no matching effect data, alias:{alias}, id:{id}, effectId:{eff_low}"
                ),
            );
            *ok = false;
        }
    }
}

/// PDB: `Data::validateBattleRoyalFieldEvent` (GameDaemon 0x658060).
///
/// When `battle_royal_field_enable` is true, validates each record of table 16: map center (+24, +26), default
/// radius (+28), shrinking radii (+192), center range radii (+152), start times (+72), wait durations (+32),
/// shrink durations (+112), step divisibility, and toxic effects (+232, +312 in table 75). Returns 0 or
/// `0x80_0000`.
// ❓ Several failure format strings in 0x658060 are not in the lift cache; the lift wordings are kept.
// BUG: 0x658060: the event time overlap check logs a failure without clearing `ok`. Kept for return-mask parity.
pub fn validate_battle_royal_field_event(
    dc: &mut DebugChecker,
    tables: &RawTables,
    battle_royal_field_enable: bool,
) -> u64 {
    if !battle_royal_field_enable {
        return 0;
    }
    let mut ok = true;
    for (_, rec) in tables.snapshot(BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF) {
        let id = rec.i32_at(8);
        let alias = wide_text(rec.alias());
        let center_x = rec.i16_at(24);
        let center_y = rec.i16_at(26);
        let default_radius = rec.i32_at(28);
        let wait = |i: usize| rec.i32_at(32 + 4 * i);
        let start = |i: usize| rec.i32_at(72 + 4 * i);
        let shrink = |i: usize| rec.i32_at(112 + 4 * i);
        let center_range = |i: usize| rec.i32_at(152 + 4 * i);
        let radius = |i: usize| rec.i32_at(192 + 4 * i);

        if center_x == 0 || center_y == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid map-center-x or map-center-y, value:({center_x},{center_y}), alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        if default_radius == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid default-event-area-radius(value:0), alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        let mut event_count: usize = 0;
        for i in 0..10_usize {
            let r = radius(i);
            if r == 0 {
                event_count = i;
                break;
            }
            if i == 0 {
                if default_radius <= r {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, invalid radius, radius-1(value:{r}) >= default-event-area-radius(value:{default_radius}), alias:{alias}, id:{id}"
                        ),
                    );
                    ok = false;
                }
            } else if i + 1 < 10 {
                // BUG(fixed): 0x658060: at `i == 9` the C++ reads `radius[10]` out of bounds (into `toxic_event_effect`).
                // Fix: skip the pair check at `i == 9` (`last radius is not empty` below still rejects 10 non-zero radii).
                // Client sees: same.
                let next_r = radius(i + 1);
                if r <= next_r {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, invalid radius, radius-{}(value:{r}) <= radius-{}(value:{next_r}), alias:{alias}, id:{id}",
                            i + 1,
                            i + 2
                        ),
                    );
                    ok = false;
                }
            }
        }
        if event_count == 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid event count(value:0), alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        let step_count = event_count + 1;
        let center_count = (0..step_count).filter(|&c| center_range(c) != 0).count();
        if center_count != step_count {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid center-range-radius count({center_count}), expected:{step_count}, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        for c in 0..10_usize {
            let cr = center_range(c);
            if c == 0 {
                let max_radius = i32::from(low_i16(default_radius.wrapping_sub(radius(0))));
                if cr > max_radius {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, center-range-radius value is over max, error:center-range-radius-1(value:{cr}), max:{max_radius}(default radius - radius-1), alias:{alias}, id:{id}"
                        ),
                    );
                    ok = false;
                }
            } else {
                let max_radius = i32::from(low_i16(radius(c - 1).wrapping_sub(radius(c))));
                if cr > max_radius {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, center-range-radius value is over max. error:center-range-radius-{}(value:{cr}), max:{max_radius}(radius-{c} - radius-{}), alias:{alias}, id:{id}",
                            c + 1,
                            c + 1
                        ),
                    );
                    ok = false;
                }
            }
        }
        let start_count = (0..10_usize).filter(|&c| start(c) != 0).count();
        if start_count != step_count {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid start-time count({start_count}), expected:{step_count}, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        let wait_count = (0..10_usize).filter(|&c| wait(c) != 0).count();
        if wait_count != step_count {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid wait-duration count({wait_count}), expected:{step_count}, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        let shrink_count = (0..10_usize).filter(|&c| shrink(c) != 0).count();
        if shrink_count != step_count {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid shrink-duration count({shrink_count}), expected:{step_count}, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        for c in 0..step_count {
            if shrink(c) == 0 {
                fail(
                    dc,
                    format_args!(
                        "validate BattleRoyalFieldEvent, shrink-duration-{} is empty, event count:{step_count}, alias:{alias}, id:{id}",
                        c + 1
                    ),
                );
                ok = false;
            }
        }
        if event_count > 0 {
            for c in 0..event_count {
                if start(c) >= start(c + 1) {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, invalid start-time order, start-time-{}(value:{}), alias:{alias}, id:{id}",
                            c + 1,
                            start(c)
                        ),
                    );
                    ok = false;
                }
            }
            for c in 0..event_count {
                if start(c).wrapping_add(shrink(c)) > start(c + 1).wrapping_sub(wait(c + 1)) {
                    fail(
                        dc,
                        format_args!(
                            "validate BattleRoyalFieldEvent, invalid event time overlap, alias:{alias}, id:{id}"
                        ),
                    );
                }
            }
        }
        let radius_count = (0..10_usize).filter(|&c| radius(c) != 0).count();
        if radius_count != event_count {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, invalid radius count({radius_count}), expected:{step_count}, alias:{alias}, id:{id}"
                ),
            );
            ok = false;
        }
        if radius(event_count) != 0 {
            fail(
                dc,
                format_args!(
                    "validate BattleRoyalFieldEvent, last radius is not empty, alias:{alias}, id:{id}, radius-{step_count}"
                ),
            );
            ok = false;
        }
        for c in 0..=event_count {
            let diff = if c == 0 {
                default_radius.wrapping_sub(radius(0))
            } else {
                radius(c - 1).wrapping_sub(radius(c))
            };
            let step = shrink(c) / 1000;
            // BUG(fixed): 0x658060: the C++ computes `diff % step` and crashes with divide-by-zero when `shrink < 1000`.
            // Fix: treat `step == 0` (or overflow) as not divisible and log the failure. Client sees: no daemon crash.
            if diff.checked_rem(step) != Some(0) {
                fail(
                    dc,
                    format_args!(
                        "validate BattleRoyalFieldEvent, radius is not divisible by shrink seconds, radius-{}(value:{}), seconds:{step}, alias:{alias}, id:{id}",
                        c + 1,
                        radius(c)
                    ),
                );
                ok = false;
            }
            if diff % 2 != 0 {
                fail(
                    dc,
                    format_args!(
                        "validate BattleRoyalFieldEvent, radius difference is not even, radius-{}(value:{}), seconds:{step}, alias:{alias}, id:{id}",
                        c + 1,
                        radius(c)
                    ),
                );
                ok = false;
            }
        }
        check_toxic_effects(dc, tables, &rec, 232, step_count, "toxic-event-effect", &mut ok);
        check_toxic_effects(dc, tables, &rec, 312, step_count, "toxic_event_effect2", &mut ok);
    }
    if ok {
        tracing::debug!("[DataManager] validateBattleRoyalFieldEvent, validate success, totalEventCount:1");
        0
    } else {
        0x80_0000
    }
}

/// PDB: `Data::validateBoardGacha` (GameDaemon 0x65dc50).
///
/// Walks table 20 and passes each record to `set_board_gacha_record` (`Data::BoardGachaData::SetBoardGachaRecord`).
/// Returns 0 or `0x8000_0000_0000`.
// ❓ `Data::BoardGachaData::SetBoardGachaRecord` (0x662c10) is `LIFT_STUB` in the lift, and the failure format
// string is a lift guess. The port takes a seam closure.
pub fn validate_board_gacha(
    dc: &mut DebugChecker,
    tables: &RawTables,
    set_board_gacha_record: &mut impl FnMut(&RawRecord) -> bool,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(BOARD_GACHA_LOADER_DEF) {
        if !set_board_gacha_record(&rec) {
            fail(
                dc,
                format_args!(
                    "validate board gacha, set board gacha record failed, alias:{}",
                    wide_text(rec.alias())
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x8000_0000_0000 }
}

/// PDB: `Data::validateBoardGachaReward` (GameDaemon 0x65dd70).
///
/// Walks table 21. For `reward_type == 1` (+16), checks `rank_min <= rank_max` (+18, +20) and requires equal
/// bounds when either rank is 3 or below. Validates `reward_item` (+24, count +32) and the first
/// `lucky_reward_item_total_count` (+104) lucky items (+48, counts +88) against item stack counts in table 114.
/// Returns 0 or `0x1_0000_0000_0000`.
// ❓ The format string for the top-rank equality failure is not in the lift cache; the lift wording is kept.
pub fn validate_board_gacha_reward(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(BOARD_GACHA_REWARD_LOADER_DEF) {
        let key_signed = rec.i64_at(8);
        let reward_type = rec.i8_at(16);
        let rank_min = rec.i16_at(18);
        let rank_max = rec.i16_at(20);
        let participation = rec.i16_at(22);

        if reward_type == 1 {
            if rank_min > rank_max {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, invalid rank-min/max, key:{key_signed}, reward-type:1, rank-min:{rank_min}, rank-max:{rank_max}"
                    ),
                );
                ok = false;
            }
            if (rank_min <= 3 || rank_max <= 3) && rank_min != rank_max {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, rank-min and rank-max must be same under rank 3, key:{key_signed}, reward-type:{reward_type}, rank-min:{rank_min}, rank-max:{rank_max}"
                    ),
                );
                ok = false;
            }
        }
        let reward_item = rec.u64_at(24);
        if reward_item != 0
            && let Some(item) = tables.find(ITEM_LOADER_DEF, reward_item)
        {
            let max_stack = if item.i16_at(2) == 2 { item.i16_at(2002) } else { 1 };
            let item_count = rec.i16_at(32);
            if max_stack < item_count {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, reward-item-count overflow, key:{key_signed}, reward-type:{reward_type}, rank-min:{rank_min}, rank-max:{rank_max}, participation-count:{participation}, reward-item-count:{item_count}, maxStackCount:{max_stack}"
                    ),
                );
                ok = false;
            }
            if item_count <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, invalid reward-item-count, key:{key_signed}, reward-type:{reward_type}, rank-min:{rank_min}, rank-max:{rank_max}, participation-count:{participation}, reward-item-count:{item_count}"
                    ),
                );
                ok = false;
            }
        }
        let lucky_total = usize::try_from(rec.i8_at(104)).unwrap_or(0);
        for i in 0..lucky_total {
            let lucky_key = rec.u64_at(48 + 8 * i);
            let Some(item) = tables.find(ITEM_LOADER_DEF, lucky_key) else {
                continue;
            };
            let max_stack = if item.i16_at(2) == 2 { item.i16_at(2002) } else { 1 };
            let item_count = rec.i16_at(88 + 2 * i);
            let nth = i + 1;
            if max_stack < item_count {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, lucky-reward-item-count overflow, key:{key_signed}, reward-type:{reward_type}, lucky-reward-item-{nth}:{lucky_key:#x}, lucky_reward_item-count-{nth}:{item_count}, maxStackCount:{max_stack}"
                    ),
                );
                ok = false;
            }
            if item_count <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validate board gacha reward, invalid lucky-reward-item-count, key:{key_signed}, reward-type:{reward_type}, lucky-reward-item-{nth}:{lucky_key:#x}, lucky_reward_item-count-{nth}:{item_count}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x1_0000_0000_0000 }
}

/// Builds the 64-bit lookup key of `BossChallengeRoundRecord` (id in low 32 bits, round in bits 32..48).
fn boss_challenge_round_key(id: i32, round: i32) -> u64 {
    let round_u16 = u16::from_le_bytes([round.to_le_bytes()[0], round.to_le_bytes()[1]]);
    u64::from(id.cast_unsigned()) | (u64::from(round_u16) << 32)
}

/// PDB: `Data::validateBossChallenge` (GameDaemon 0x6523d0).
///
/// Walks table 23. Verifies that every round `1..=last_round` (+26) exists in table 24, and that each of the 3
/// effect NPC groups (+96, +120, +144) is populated if and only if at least one round has a corresponding killed
/// effect (+64, +96, +128) or positive total probability weight (+158, +160, +162). Stops on the first crash and
/// returns `0x200_0000_0000_0000`, else 0.
pub fn validate_boss_challenge(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    for (_, rec) in tables.snapshot(BOSS_CHALLENGE_LOADER_DEF) {
        let id = rec.i32_at(8);
        let last_round = i32::from(rec.i16_at(26));
        for i in 1..=last_round {
            if tables
                .find(BOSS_CHALLENGE_ROUND_LOADER_DEF, boss_challenge_round_key(id, i))
                .is_none()
            {
                dm_crash(
                    dc,
                    format_args!(
                        "[boss-challenge data], validateBossChallenge; not exist round, boss-challenge-id:{id}, round:{i}"
                    ),
                );
                return 0x200_0000_0000_0000;
            }
        }
        let mut exist_effect = [false; 3];
        for j in 1..=last_round {
            let Some(round) = tables.find(BOSS_CHALLENGE_ROUND_LOADER_DEF, boss_challenge_round_key(id, j))
            else {
                continue;
            };
            for (k, group_off) in [64_usize, 96, 128].into_iter().enumerate() {
                let has_killed = (0..3_usize).any(|n| round.u64_at(group_off + 8 * n) != 0);
                if (round.i16_at(158 + 2 * k) > 0 || has_killed)
                    && let Some(flag) = exist_effect.get_mut(k)
                {
                    *flag = true;
                }
            }
        }
        for (g, npc_off) in [96_usize, 120, 144].into_iter().enumerate() {
            let has_npc_group = (0..3_usize).any(|n| rec.u64_at(npc_off + 8 * n) != 0);
            let group_num = g + 1;
            let has_eff = exist_effect.get(g).copied().unwrap_or(false);
            if !has_npc_group && has_eff {
                dm_crash(
                    dc,
                    format_args!(
                        "[boss-challenge data], validateBossChallenge; not exist effect-npc-group{group_num}, exist effect-by-npc-killed-group{group_num} or probability"
                    ),
                );
                return 0x200_0000_0000_0000;
            }
            if has_npc_group && !has_eff {
                dm_crash(
                    dc,
                    format_args!(
                        "[boss-challenge data], validateBossChallenge; exist effect-npc-group{group_num}, not exist effect-by-npc-killed-group{group_num} or probability"
                    ),
                );
                return 0x200_0000_0000_0000;
            }
        }
    }
    0
}

/// PDB: `Data::validateBossNpc` (GameDaemon 0x652110).
///
/// Walks table 26. For each record with `use_second_gauge` (+160), checks `gp_section_cnt` (+186, unsigned
/// `<= 11`), checks that the 11 `gp_section` values (+164) are not all equal to `gp_section_defvalue`, and
/// checks that the first `gp_section_cnt` values strictly ascend. On any failure, logs a crash and returns
/// `0x100_0000_0000_0000`, else 0.
// ❓ `Data::BossNpcRecordAttrDefs` (`"gp-section"` `defvalue`) is not in the lift; the lift uses 0. The port
// takes `gp_section_defvalue` explicitly.
pub fn validate_boss_npc(dc: &mut DebugChecker, tables: &RawTables, gp_section_defvalue: i16) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(BOSS_NPC_LOADER_DEF) {
        if rec.u8_at(160) == 0 {
            continue;
        }
        let alias = wide_text(rec.alias());
        let cnt_signed = rec.i8_at(186);
        if cnt_signed.cast_unsigned() <= 11 {
            let all_default = (0..11_usize).all(|j| rec.i16_at(164 + 2 * j) == gp_section_defvalue);
            if all_default {
                fail(
                    dc,
                    format_args!(
                        "validate bossNpc, bossNpc:{alias}, all gp_section value is equal to default value. check gp_section data"
                    ),
                );
                ok = false;
            }
            for k in 0..10_usize {
                if i32::try_from(k).unwrap_or(0) >= i32::from(cnt_signed) - 1 {
                    break;
                }
                let before = rec.i16_at(164 + 2 * k);
                let after = rec.i16_at(164 + 2 * (k + 1));
                if before >= after {
                    fail(
                        dc,
                        format_args!(
                            "validate bossNpc, bossNpc:{alias}, gp_section value before is bigger then after. gp_section[{k}]:{before}, gp_section[{}]:{after}",
                            k + 1
                        ),
                    );
                    ok = false;
                }
            }
        } else {
            fail(
                dc,
                format_args!(
                    "validate bossNpc, bossNpc:{alias}, gp_section_cnt exceed. gp_section_cnt:{cnt_signed}"
                ),
            );
            ok = false;
        }
    }
    if !ok {
        dm_crash(dc, format_args!("[data], validate bossNpc, failed."));
        return 0x100_0000_0000_0000;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(subtype: i16, max_stack: i16) -> RawRecord {
        let mut r = RawRecord::zeroed(2010);
        r.set_i16_at(2, subtype);
        r.set_i16_at(2002, max_stack);
        r
    }

    #[test]
    fn validate_account_post_charge_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        t.insert(ITEM_LOADER_DEF, [(10_u64, item(0, 1))].into());
        let charge = |k0: u64, a0: i32, cnt: i8| {
            let mut r = RawRecord::zeroed(64).with_alias("c");
            r.set_u64_at(32, k0);
            r.set_i32_at(48, a0);
            r.set_i8_at(56, cnt);
            r
        };
        t.insert(ACCOUNT_POST_CHARGE_LOADER_DEF, [(1_u64, charge(10, 1, 1))].into());
        assert_eq!(validate_account_post_charge(&mut dc, &t), 0);

        t.insert(
            ACCOUNT_POST_CHARGE_LOADER_DEF,
            [(1_u64, charge(0, 1, 1)), (2, charge(99, 1, 1))].into(),
        );
        assert_eq!(validate_account_post_charge(&mut dc, &t), 8);
        assert_eq!(dc.data_validation_crash_count, 2);
    }

    #[test]
    fn validate_attraction_reward_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        t.insert(ITEM_LOADER_DEF, [(10_u64, item(2, 5)), (11, item(0, 1))].into());
        let reward = |kt: i8, kid: i16, items: &[(u64, i8)]| {
            let mut r = RawRecord::zeroed(48);
            r.set_i8_at(8, kt);
            r.set_i16_at(10, kid);
            for (i, &(k, c)) in items.iter().enumerate() {
                r.set_u64_at(16 + 8 * i, k);
                r.set_i8_at(40 + i, c);
            }
            r
        };
        t.insert(
            ATTRACTION_REWARD_LOADER_DEF,
            [(1_u64, reward(1, 20, &[(10, 5), (11, 1)]))].into(),
        );
        assert_eq!(validate_attraction_reward(&mut dc, &t), 0);

        // id > 20, missing item, zero count, stack overflow, non-grocery count != 1.
        t.insert(
            ATTRACTION_REWARD_LOADER_DEF,
            [
                (1_u64, reward(1, 21, &[(99, 1), (10, 0), (10, 6)])),
                (2, reward(2, 50, &[(11, 2)])),
            ]
            .into(),
        );
        assert_eq!(validate_attraction_reward(&mut dc, &t), 0x20_0000_0000);
        assert_eq!(dc.data_validation_failure_count, 5);
    }

    #[test]
    fn validate_badge_synthesis_recipe_and_battle_field_grade() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        // Empty battle field grade logs error and returns 0.
        assert_eq!(validate_battle_field_grade(&t), 0);
        let mut grade = RawRecord::zeroed(24);
        grade.set_i8_at(8, 1);
        grade.set_i8_at(9, 2);
        grade.set_i32_at(16, 1500);
        grade.set_i16_at(20, 10);
        t.insert(BATTLE_FIELD_GRADE_LOADER_DEF, [(1_u64, grade)].into());
        assert_eq!(validate_battle_field_grade(&t), 0);

        let recipe = |cat: i8| {
            let mut r = RawRecord::zeroed(24).with_alias("b");
            r.set_i8_at(8, cat);
            r
        };
        t.insert(
            BADGE_SYNTHESIS_RECIPE_LOADER_DEF,
            [(1_u64, recipe(45)), (2, recipe(44)), (3, recipe(48))].into(),
        );
        assert_eq!(validate_badge_synthesis_recipe(&mut dc, &t), 0);
        assert_eq!(dc.data_validation_crash_count, 2);
    }

    #[test]
    fn validate_battle_royal_field_disabled_ok_and_failures() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        assert_eq!(
            validate_battle_royal_field(&mut dc, &t, BattleRoyalFieldRules::default()),
            0
        );
        t.insert(PUBLIC_RAID_LOADER_DEF, [(1_u64, RawRecord::zeroed(16))].into());
        t.insert(ZONE_LOADER_DEF, [(2_u64, RawRecord::zeroed(16))].into());
        t.insert(ZONE_RESPAWN_LOADER_DEF, [(3_u64, RawRecord::zeroed(16))].into());
        t.insert(ZONE_PC_SPAWN_LOADER_DEF, [(4_u64, RawRecord::zeroed(16))].into());
        t.insert(
            BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF,
            [(5_u64, RawRecord::zeroed(16))].into(),
        );
        let mut good = RawRecord::zeroed(120).with_alias("br");
        good.set_i32_at(8, 7);
        good.set_u64_at(24, 2);
        good.set_u64_at(32, 1);
        good.set_i8_at(43, 10);
        good.set_i32_at(60, 10_000);
        good.set_u64_at(88, 3);
        good.set_u64_at(96, 4);
        good.set_u64_at(104, 5);
        t.insert(BATTLE_ROYAL_FIELD_LOADER_DEF, [(1_u64, good)].into());
        let ok_rules = BattleRoyalFieldRules {
            battle_royal_field_enable: true,
            battle_royal_field_party_mode_enable: true,
            battle_royal_field_party_mode_max_pc_per_party: 4,
            arena_battle_royal_field_matching_enable: true,
        };
        assert_eq!(validate_battle_royal_field(&mut dc, &t, ok_rules), 0);

        // All zero fields + bad party size -> hits all 11 failure branches.
        t.insert(
            BATTLE_ROYAL_FIELD_LOADER_DEF,
            [(1_u64, RawRecord::zeroed(120))].into(),
        );
        let bad_rules = BattleRoyalFieldRules {
            battle_royal_field_party_mode_max_pc_per_party: 1,
            ..ok_rules
        };
        assert_eq!(validate_battle_royal_field(&mut dc, &t, bad_rules), 0x20_0000);
        assert_eq!(dc.data_validation_failure_count, 11);
    }

    fn good_br_event() -> RawRecord {
        // 2 events (`event_count = 2`, `step_count = 3`):
        // default_radius = 1000, radius = [600, 200, 0, ...] -> diffs: 400, 400, 200 (all even, div by 10s).
        let mut r = RawRecord::zeroed(400).with_alias("ev");
        r.set_i32_at(8, 1);
        r.set_i16_at(24, 50);
        r.set_i16_at(26, 60);
        r.set_i32_at(28, 1000);
        for (i, (w, st, sh, cr)) in [
            (5_000, 10_000, 10_000, 100),
            (5_000, 30_000, 10_000, 100),
            (5_000, 50_000, 10_000, 50),
        ]
        .into_iter()
        .enumerate()
        {
            r.set_i32_at(32 + 4 * i, w);
            r.set_i32_at(72 + 4 * i, st);
            r.set_i32_at(112 + 4 * i, sh);
            r.set_i32_at(152 + 4 * i, cr);
            r.set_u64_at(232 + 8 * i, 10);
            r.set_u64_at(312 + 8 * i, 10);
        }
        r.set_i32_at(192, 600);
        r.set_i32_at(196, 200);
        r
    }

    #[test]
    fn validate_battle_royal_field_event_ok_overlap_and_errors() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        assert_eq!(validate_battle_royal_field_event(&mut dc, &t, false), 0);
        t.insert(EFFECT_LOADER_DEF, [(10_u64, RawRecord::zeroed(16))].into());
        t.insert(
            BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF,
            [(1_u64, good_br_event())].into(),
        );
        assert_eq!(validate_battle_royal_field_event(&mut dc, &t, true), 0);
        assert_eq!(dc.data_validation_failure_count, 0);

        // Overlap logs a failure without setting the error bit (C++ parity).
        let mut overlap = good_br_event();
        overlap.set_i32_at(36, 15_000); // wait[1] = 15000 -> start[0]+shrink[0]=20000 > 30000-15000=15000
        t.insert(BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF, [(1_u64, overlap)].into());
        assert_eq!(validate_battle_royal_field_event(&mut dc, &t, true), 0);
        assert_eq!(dc.data_validation_failure_count, 1);

        // Zeroed record (shrink = 0 -> step = 0 divide-by-zero fixed, no panic) + 10 non-zero radii (OOB fixed).
        let mut ten_radii = good_br_event();
        for i in 0..10_usize {
            ten_radii.set_i32_at(192 + 4 * i, 100);
        }
        t.insert(
            BATTLE_ROYAL_FIELD_EVENT_LOADER_DEF,
            [(1_u64, RawRecord::zeroed(400)), (2, ten_radii)].into(),
        );
        assert_eq!(validate_battle_royal_field_event(&mut dc, &t, true), 0x80_0000);
    }

    #[test]
    fn validate_board_gacha_and_reward_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        t.insert(
            BOARD_GACHA_LOADER_DEF,
            [(1_u64, RawRecord::zeroed(16).with_alias("bg"))].into(),
        );
        assert_eq!(validate_board_gacha(&mut dc, &t, &mut |_| true), 0);
        assert_eq!(
            validate_board_gacha(&mut dc, &t, &mut |_| false),
            0x8000_0000_0000
        );
        assert_eq!(dc.data_validation_failure_count, 1);

        t.insert(ITEM_LOADER_DEF, [(10_u64, item(2, 5)), (11, item(0, 1))].into());
        let mut ok_rew = RawRecord::zeroed(112);
        ok_rew.set_i8_at(16, 1);
        ok_rew.set_i16_at(18, 1);
        ok_rew.set_i16_at(20, 1);
        ok_rew.set_u64_at(24, 10);
        ok_rew.set_i16_at(32, 5);
        ok_rew.set_u64_at(48, 11);
        ok_rew.set_i16_at(88, 1);
        ok_rew.set_i8_at(104, 1);
        t.insert(BOARD_GACHA_REWARD_LOADER_DEF, [(1_u64, ok_rew)].into());
        assert_eq!(validate_board_gacha_reward(&mut dc, &t), 0);

        // rank_min > rank_max, top rank mismatch, reward overflow, reward <= 0, lucky overflow, lucky <= 0.
        let mut bad1 = RawRecord::zeroed(112);
        bad1.set_i8_at(16, 1);
        bad1.set_i16_at(18, 5);
        bad1.set_i16_at(20, 2);
        bad1.set_u64_at(24, 10);
        bad1.set_i16_at(32, 6);
        bad1.set_u64_at(48, 11);
        bad1.set_i16_at(88, 2);
        bad1.set_i8_at(104, 2);
        bad1.set_u64_at(56, 10);
        bad1.set_i16_at(90, 0);
        let mut bad2 = RawRecord::zeroed(112);
        bad2.set_u64_at(24, 11);
        bad2.set_i16_at(32, 0);
        t.insert(BOARD_GACHA_REWARD_LOADER_DEF, [(1_u64, bad1), (2, bad2)].into());
        assert_eq!(validate_board_gacha_reward(&mut dc, &t), 0x1_0000_0000_0000);
        assert_eq!(dc.data_validation_failure_count, 7);
    }

    #[test]
    fn validate_boss_challenge_branches() {
        let mut dc = DebugChecker::default();
        let mut ch = RawRecord::zeroed(210);
        ch.set_i32_at(8, 3);
        ch.set_i16_at(26, 1);
        ch.set_u64_at(96, 500); // npc group 1 present

        let mut rnd = RawRecord::zeroed(170);
        rnd.set_i16_at(158, 10); // prob weight group 1 > 0

        let mut t = RawTables::default();
        t.insert(BOSS_CHALLENGE_LOADER_DEF, [(3_u64, ch.clone())].into());
        // Missing round 1 -> crash.
        assert_eq!(validate_boss_challenge(&mut dc, &t), 0x200_0000_0000_0000);

        // Matching group 1 -> ok.
        let rkey = boss_challenge_round_key(3, 1);
        t.insert(BOSS_CHALLENGE_ROUND_LOADER_DEF, [(rkey, rnd.clone())].into());
        assert_eq!(validate_boss_challenge(&mut dc, &t), 0);

        // NPC group present, round effect absent -> crash.
        t.insert(
            BOSS_CHALLENGE_ROUND_LOADER_DEF,
            [(rkey, RawRecord::zeroed(170))].into(),
        );
        assert_eq!(validate_boss_challenge(&mut dc, &t), 0x200_0000_0000_0000);

        // NPC group absent, round killed effect present -> crash.
        let mut ch_no_npc = RawRecord::zeroed(210);
        ch_no_npc.set_i32_at(8, 3);
        ch_no_npc.set_i16_at(26, 1);
        let mut rnd_eff = RawRecord::zeroed(170);
        rnd_eff.set_u64_at(96, 77); // group 2 killed effect
        t.insert(BOSS_CHALLENGE_LOADER_DEF, [(3_u64, ch_no_npc)].into());
        t.insert(BOSS_CHALLENGE_ROUND_LOADER_DEF, [(rkey, rnd_eff)].into());
        assert_eq!(validate_boss_challenge(&mut dc, &t), 0x200_0000_0000_0000);
        assert_eq!(dc.data_validation_crash_count, 3);
    }

    #[test]
    fn validate_boss_npc_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut off_gauge = RawRecord::zeroed(192);
        off_gauge.set_i8_at(186, 20); // skipped because use_second_gauge == 0

        let mut ok_boss = RawRecord::zeroed(192).with_alias("ok");
        ok_boss.set_u8_at(160, 1);
        ok_boss.set_i8_at(186, 3);
        ok_boss.set_i16_at(164, 10);
        ok_boss.set_i16_at(166, 20);
        ok_boss.set_i16_at(168, 30);

        t.insert(BOSS_NPC_LOADER_DEF, [(1_u64, off_gauge), (2, ok_boss)].into());
        assert_eq!(validate_boss_npc(&mut dc, &t, 0), 0);

        // cnt > 11 (and negative cnt), all default, and non-ascending order.
        let mut exceed = RawRecord::zeroed(192).with_alias("ex");
        exceed.set_u8_at(160, 1);
        exceed.set_i8_at(186, 12);

        let mut all_def = RawRecord::zeroed(192).with_alias("def");
        all_def.set_u8_at(160, 1);
        all_def.set_i8_at(186, 1);

        let mut bad_order = RawRecord::zeroed(192).with_alias("ord");
        bad_order.set_u8_at(160, 1);
        bad_order.set_i8_at(186, 2);
        bad_order.set_i16_at(164, 30);
        bad_order.set_i16_at(166, 20);

        t.insert(
            BOSS_NPC_LOADER_DEF,
            [(1_u64, exceed), (2, all_def), (3, bad_order)].into(),
        );
        assert_eq!(validate_boss_npc(&mut dc, &t, 0), 0x100_0000_0000_0000);
        assert_eq!(dc.data_validation_failure_count, 3);
        assert_eq!(dc.data_validation_crash_count, 1);
    }
}
