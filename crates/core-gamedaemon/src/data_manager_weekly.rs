//! `DataManager.cpp` of card gd-10 (lift file `datamanager_cpp_3.cpp`): the weekly time table queries and
//! checks, the challenge list week start setter, the quest mission skill list getter, the main faction id
//! builder, the weapon gem slot check, the battle royal effect pouch validator, and the arena persistent zone
//! list helper.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`]. State that
//! `Data::DataManager` owns for these functions lives in [`WeeklyTimeState`] and [`DroppedPouchPosInfo`] so
//! parallel cards do not contend on `data_manager.rs`.

use std::collections::BTreeMap;

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, dm_crash};
use crate::data_manager::{DataManager, DebugChecker};
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the battle royal field effect pouch table.
const BATTLE_ROYAL_FIELD_EFFECT_POUCH_LOADER_DEF: usize = 15;
/// The loader index of the battle royal field item spawn position table.
const BATTLE_ROYAL_FIELD_ITEM_SPAWN_POSITION_LOADER_DEF: usize = 17;
/// The loader index of the effect table.
const EFFECT_LOADER_DEF: usize = 75;
/// The loader index of the faction table.
const FACTION_LOADER_DEF: usize = 83;
/// The loader index of the item brand table.
const ITEM_BRAND_LOADER_DEF: usize = 112;
/// The loader index of the weekly time table.
const WEEKLY_TIME_TABLE_LOADER_DEF: usize = 240;

/// The byte length of one weekly hour bitmask: 7 days * 24 hours / 8 bits = 21 bytes.
pub const WEEKLY_TIME_BYTES: usize = 21;

/// The hours in one week: 7 days * 24 hours.
const HOURS_PER_WEEK: i32 = 168;

/// The position capacity of [`DroppedPouchPosInfo`].
pub const DROPPED_POUCH_POS_MAX: usize = 1000;

/// The slot count of `Data::DataManager::_droppedPouchPos`.
pub const DROPPED_POUCH_GRADE_SLOTS: usize = 10;

/// Broken-down local time (`struct tm` of `_localtime64_s` and `_mktime64`).
// LIFT: replaces C `struct tm` so the core does not read the OS time zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalTm {
    /// Seconds after the minute (`0..=60`).
    pub tm_sec: i32,
    /// Minutes after the hour (`0..=59`).
    pub tm_min: i32,
    /// Hours since midnight (`0..=23`).
    pub tm_hour: i32,
    /// Day of the month (`1..=31`). [`WeeklyTimeClock::mktime`] normalizes out-of-range values.
    pub tm_mday: i32,
    /// Months since January (`0..=11`).
    pub tm_mon: i32,
    /// Years since 1900.
    pub tm_year: i32,
    /// Days since Sunday (`0..=6`).
    pub tm_wday: i32,
}

/// Seam for `_localtime64_s`, `_mktime64` and `_wctime64_s`. The core has no host clock or time zone.
// LIFT: replaces CRT local calendar calls in IsInWeeklyTime (0x6612a0), GetNearbyWeeklyTime (0x661460) and
// SetChallengeListWeekStartDateTime (0x653180).
pub trait WeeklyTimeClock {
    /// Converts Unix seconds into broken-down local time (`_localtime64_s`).
    fn localtime(&self, time: i64) -> LocalTm;
    /// Converts broken-down local time into Unix seconds (`_mktime64`), normalizing out-of-range fields.
    fn mktime(&self, tm: LocalTm) -> i64;
    /// Formats Unix seconds for log output (`_wctime64_s`).
    fn format_ctime(&self, time: i64) -> String;
}

/// Pure civil-calendar implementation of [`WeeklyTimeClock`] with a fixed east-of-UTC offset in seconds.
// LIFT: deterministic helper for tests and hosts with a fixed time zone bias.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedOffsetClock {
    /// Seconds east of UTC (for example `9 * 3600` for KST).
    pub offset_secs: i64,
}

impl FixedOffsetClock {
    /// Converts days since 1970-01-01 to `(year, month 1..=12, day 1..=31)`.
    fn civil_from_days(days: i64) -> (i32, i32, i32) {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        (
            i32::try_from(year).unwrap_or(0),
            i32::try_from(m).unwrap_or(1),
            i32::try_from(d).unwrap_or(1),
        )
    }

    /// Converts `(year, month 1..=12, day 1)` to days since 1970-01-01.
    fn days_from_civil_first(year: i64, month: i64) -> i64 {
        let y = if month <= 2 { year - 1 } else { year };
        let m = if month <= 2 { month + 9 } else { month - 3 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let doy = (153 * m + 2) / 5;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
}

impl WeeklyTimeClock for FixedOffsetClock {
    fn localtime(&self, time: i64) -> LocalTm {
        let local = time.wrapping_add(self.offset_secs);
        let days = local.div_euclid(86_400);
        let sod = local.rem_euclid(86_400);
        let (year, month, mday) = Self::civil_from_days(days);
        // 1970-01-01 was Thursday (4).
        let wday = i32::try_from((days + 4).rem_euclid(7)).unwrap_or(0);
        LocalTm {
            tm_sec: i32::try_from(sod % 60).unwrap_or(0),
            tm_min: i32::try_from((sod / 60) % 60).unwrap_or(0),
            tm_hour: i32::try_from(sod / 3600).unwrap_or(0),
            tm_mday: mday,
            tm_mon: month - 1,
            tm_year: year - 1900,
            tm_wday: wday,
        }
    }

    fn mktime(&self, tm: LocalTm) -> i64 {
        let total_months = i64::from(tm.tm_year) * 12 + i64::from(tm.tm_mon);
        let year = 1900 + total_months.div_euclid(12);
        let month = total_months.rem_euclid(12) + 1;
        let first_day = Self::days_from_civil_first(year, month);
        let days = first_day + i64::from(tm.tm_mday) - 1;
        let local =
            days * 86_400 + i64::from(tm.tm_hour) * 3600 + i64::from(tm.tm_min) * 60 + i64::from(tm.tm_sec);
        local.wrapping_sub(self.offset_secs)
    }

    fn format_ctime(&self, time: i64) -> String {
        let tm = self.localtime(time);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

/// Members of `Data::DataManager` that the weekly time, challenge week, persistent zone and main faction
/// helpers read or write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeeklyTimeState {
    /// PDB: `Data::DataManager::_weeklyTimeTableList` (+0x7320). Each entry holds 21 bytes (168 hour bits).
    pub weekly_time_table_list: BTreeMap<u64, [u8; WEEKLY_TIME_BYTES]>,
    /// PDB: `Data::DataManager::_weeklyTimeMinuteTableList` (+0x7340). `(start_minute, end_minute)`.
    pub weekly_time_minute_table_list: BTreeMap<u64, (i32, i32)>,
    /// PDB: `Data::DataManager::_arenaDaemonPersistentZoneList` (+0x7378).
    pub arena_daemon_persistent_zone_list: Vec<i32>,
    /// PDB: `Data::DataManager::_mainFactionIds` (+0x7288) with `_mainFactionCount` (+0x7280).
    pub main_faction_ids: Vec<i8>,
    /// PDB: `Data::DataManager::_challengeListWeekStartDateTime` (+0x72F0).
    pub challenge_list_week_start_date_time: i64,
    /// PDB: `Data::DataManager::_challengeListWeekCount` (+0x72F8).
    pub challenge_list_week_count: i32,
}

/// Rule config values that [`set_challenge_list_week_start_date_time`] reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeWeekResetRules {
    /// PDB: `RuleConfig::_questWeeklyResetDayOfWeek`.
    pub quest_weekly_reset_day_of_week: i32,
    /// PDB: `RuleConfig::_questWeeklyResetTime`.
    pub quest_weekly_reset_time: i32,
}

/// PDB: `Data::AcquireSkillByQuestMission` (size 0x160).
///
/// LIFT: `data_load::AcquireSkillByQuestMission` was an empty placeholder before `GameDaemonFwd.h` added the
/// PDB layout. This node holds the full PDB fields including `next`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AcquireSkillByQuestMissionNode {
    /// PDB: `Data::AcquireSkillByQuestMission::next` (+0x0).
    pub next: Option<Box<AcquireSkillByQuestMissionNode>>,
    /// PDB: `Data::AcquireSkillByQuestMission::missionId` (+0x8).
    pub mission_id: u16,
    /// PDB: `Data::AcquireSkillByQuestMission::jobStyleSkills` (+0x10).
    pub job_style_skills: [[u64; 4]; 10],
    /// PDB: `Data::AcquireSkillByQuestMission::jobStyleSkillCount` (+0x150).
    pub job_style_skill_count: [i8; 10],
}

/// Map type of `Data::DataManager::_skillByQuestMissionList` (+0x7300) with full node layout.
pub type SkillByQuestMissionMap = BTreeMap<u16, Box<AcquireSkillByQuestMissionNode>>;

/// PDB: `Data::DataManager::DroppedPouchPosInfo` (size 0x7D2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedPouchPosInfo {
    /// PDB: `Data::DataManager::DroppedPouchPosInfo::posCount` (+0x0).
    pub pos_count: i16,
    /// PDB: `Data::DataManager::DroppedPouchPosInfo::pos` (+0x2).
    pub pos: [i16; DROPPED_POUCH_POS_MAX],
}

impl Default for DroppedPouchPosInfo {
    fn default() -> Self {
        Self {
            pos_count: 0,
            pos: [0; DROPPED_POUCH_POS_MAX],
        }
    }
}

/// Tests whether bit `hour` is set in a 21-byte weekly hour bitmask.
fn hour_bit_is_set(bits: &[u8; WEEKLY_TIME_BYTES], hour: u8) -> bool {
    let byte = bits.get(usize::from(hour >> 3)).copied().unwrap_or(0);
    (byte & (1_u8 << (hour & 7))) != 0
}

/// PDB: `Data::DataManager::AddArenaDaemonPersistentZone` (GameDaemon 0x6618b0).
///
/// When `arena_enabled` (`GamedConfig::_arenaEnabled`, +0xED) is true and `arena_id` (`GamedConfig::_arenaId`,
/// +0xF8) is non-zero (unsigned `> 0`), appends `geo_zone_id` to `_arenaDaemonPersistentZoneList` if it is not
/// already in the list.
pub fn add_arena_daemon_persistent_zone(
    state: &mut WeeklyTimeState,
    arena_enabled: bool,
    arena_id: i32,
    geo_zone_id: i32,
) {
    // PARITY: the C++ tests `static_cast<unsigned int>(config->_arenaId) > 0` (`jbe`), so any non-zero i32 passes (0x6618b0).
    if arena_enabled
        && arena_id.cast_unsigned() > 0
        && !state.arena_daemon_persistent_zone_list.contains(&geo_zone_id)
    {
        state.arena_daemon_persistent_zone_list.push(geo_zone_id);
        tracing::debug!(
            "[datamanager], Data::DataManager::AddArenaDaemonPersistentZone, geoZoneId:{geo_zone_id}"
        );
    }
}

/// PDB: `Data::DataManager::IsInWeeklyTime` (GameDaemon 0x6612a0).
///
/// Checks table 240 (`enable` at +24), `_weeklyTimeTableList`, and optional minute bounds in
/// `_weeklyTimeMinuteTableList` against `now` (`_time64`) in local time (`clock`).
pub fn is_in_weekly_time(
    state: &WeeklyTimeState,
    tables: &RawTables,
    clock: &impl WeeklyTimeClock,
    now: i64,
    weekly_time_table: u64,
) -> bool {
    let Some(data) = tables.find(WEEKLY_TIME_TABLE_LOADER_DEF, weekly_time_table) else {
        return false;
    };
    let Some(bits) = state.weekly_time_table_list.get(&weekly_time_table) else {
        return false;
    };
    if data.u8_at(24) == 0 {
        return false;
    }
    let tm_now = clock.localtime(now);
    // PARITY: the C++ truncates `tm_hour + 24 * tm_wday` to `unsigned char` (0x6612a0).
    let hour = tm_now
        .tm_hour
        .wrapping_add(24_i32.wrapping_mul(tm_now.tm_wday))
        .to_le_bytes()[0];
    let mut result = hour_bit_is_set(bits, hour);
    if result
        && let Some(&(start_min, end_min)) = state.weekly_time_minute_table_list.get(&weekly_time_table)
        && (start_min > tm_now.tm_min || end_min < tm_now.tm_min)
    {
        result = false;
    }
    result
}

/// PDB: `Data::DataManager::GetNearbyWeeklyTime` (GameDaemon 0x661460).
///
/// Scans up to 168 hours from the current hour of the week (`tm_hour + 24 * tm_wday`) without wrapping into the
/// next week. Returns the Unix timestamp of the nearest active slot, or 0 when disabled, missing, or no slot
/// remains in the current week.
pub fn get_nearby_weekly_time(
    state: &WeeklyTimeState,
    tables: &RawTables,
    clock: &impl WeeklyTimeClock,
    now: i64,
    weekly_time_table: u64,
) -> i64 {
    let Some(data) = tables.find(WEEKLY_TIME_TABLE_LOADER_DEF, weekly_time_table) else {
        return 0;
    };
    let Some(bits) = state.weekly_time_table_list.get(&weekly_time_table) else {
        return 0;
    };
    if data.u8_at(24) == 0 {
        return 0;
    }
    let tm_now = clock.localtime(now);
    let now_hour = tm_now.tm_hour.wrapping_add(24_i32.wrapping_mul(tm_now.tm_wday));
    for i in 0..HOURS_PER_WEEK {
        let hour = now_hour.wrapping_add(i);
        if hour >= HOURS_PER_WEEK {
            break;
        }
        let idx = hour.to_le_bytes()[0];
        if hour_bit_is_set(bits, idx) {
            let hour_time = 3600_i64.wrapping_mul(now.wrapping_add(3600_i64 * i64::from(i)) / 3600);
            let Some(&(start_min, end_min)) = state.weekly_time_minute_table_list.get(&weekly_time_table)
            else {
                return hour_time;
            };
            if tm_now.tm_min <= start_min {
                return hour_time.wrapping_add(60 * i64::from(start_min));
            }
            if tm_now.tm_min < end_min {
                return hour_time.wrapping_add(60 * i64::from(tm_now.tm_min));
            }
            // PARITY: when `tm_min == end_min`, the C++ returns `hourTime` with no minute offset (0x661460).
            if tm_now.tm_min <= end_min {
                return hour_time;
            }
            if i != 0 {
                return hour_time.wrapping_add(60 * i64::from(start_min));
            }
        }
    }
    0
}

/// PDB: `Data::DataManager::checkDuplicatedWeeklyTimeTable` (GameDaemon 0x6616e0).
///
/// Checks the first `count` keys in `weekly_time_table`. Zero keys and disabled records (`+24 == 0`) are
/// skipped. Missing records in table 240, missing bitmasks in `_weeklyTimeTableList`, and overlapping hour bits
/// log a data validation failure and return false.
pub fn check_duplicated_weekly_time_table(
    dc: &mut DebugChecker,
    state: &WeeklyTimeState,
    tables: &RawTables,
    attraction_alias: &[u16],
    weekly_time_table: &[u64],
    count: i32,
) -> bool {
    let mut sum_time = [0_u8; WEEKLY_TIME_BYTES];
    let limit = usize::try_from(count).unwrap_or(0);
    let alias = wide_text(attraction_alias);
    for i in 0..limit {
        let key = weekly_time_table.get(i).copied().unwrap_or(0);
        if key == 0 {
            continue;
        }
        let Some(data) = tables.find(WEEKLY_TIME_TABLE_LOADER_DEF, key) else {
            fail(
                dc,
                format_args!(
                    "[datamanager], validateWeeklyTimeTable; cannot find weekly_time_table from Data, attraction:{alias}, idx:{i}, weekly_time_table:{key:X}"
                ),
            );
            return false;
        };
        if data.u8_at(24) == 0 {
            continue;
        }
        let Some(time_table) = state.weekly_time_table_list.get(&key) else {
            fail(
                dc,
                format_args!(
                    "[datamanager], validateWeeklyTimeTable; cannot find weekly_time_table from weekly time table, attraction:{alias}, idx:{i}, weekly_time_table:{key:X}"
                ),
            );
            return false;
        };
        for (sum, &bits) in sum_time.iter_mut().zip(time_table) {
            if (*sum & bits) != 0 {
                fail(
                    dc,
                    format_args!(
                        "[datamanager], validateWeeklyTimeTable; duplicate weekly time table time range, attraction:{alias}"
                    ),
                );
                return false;
            }
            *sum |= bits;
        }
    }
    true
}

/// PDB: `Data::DataManager::SetChallengeListWeekStartDateTime` (GameDaemon 0x653180).
///
/// Validates `week_start_date_time` against the weekly reset day and hour in `rules`. A non-positive time fails
/// without updating `state`. A time with the wrong weekday, hour, minute, or second logs a failure, normalizes
/// the timestamp to the configured reset slot via `clock`, stores the remade time, and returns false.
pub fn set_challenge_list_week_start_date_time(
    dc: &mut DebugChecker,
    state: &mut WeeklyTimeState,
    clock: &impl WeeklyTimeClock,
    rules: ChallengeWeekResetRules,
    week_start_date_time: i64,
) -> bool {
    if week_start_date_time <= 0 {
        fail(
            dc,
            format_args!("validateChallengeList, invalid week-start-date-time, time:{week_start_date_time}"),
        );
        return false;
    }
    let mut tm = clock.localtime(week_start_date_time);
    let mut changed = false;
    if tm.tm_wday != rules.quest_weekly_reset_day_of_week {
        changed = true;
        tm.tm_mday = tm
            .tm_mday
            .wrapping_add(rules.quest_weekly_reset_day_of_week.wrapping_sub(tm.tm_wday));
    }
    if tm.tm_hour != rules.quest_weekly_reset_time {
        tm.tm_hour = rules.quest_weekly_reset_time;
        changed = true;
    }
    if tm.tm_min != 0 || tm.tm_sec != 0 {
        tm.tm_sec = 0;
        tm.tm_min = 0;
        changed = true;
    }
    let text = clock.format_ctime(week_start_date_time);
    if changed {
        fail(
            dc,
            format_args!(
                "validateChallengeList, invalid week-start-date-time, time:{week_start_date_time}({text})"
            ),
        );
        let remade = clock.mktime(tm);
        state.challenge_list_week_start_date_time = remade;
        let remade_text = clock.format_ctime(remade);
        tracing::debug!(
            "[data], validateChallengeList, remake week-start-date-time, time:{week_start_date_time}({text}) -> {remade}({remade_text})"
        );
        false
    } else {
        state.challenge_list_week_start_date_time = week_start_date_time;
        tracing::debug!(
            "[data], validateChallengeList, set week-start-date-time, time:{week_start_date_time}({text})"
        );
        true
    }
}

/// PDB: `Data::DataManager::getAcquireSkillByQuestMission` (GameDaemon 0x65fd10).
///
/// Finds the entry for `(quest_id, mission_id)` in `_skillByQuestMissionList`, or allocates a zeroed node and
/// links it at the end of the quest's chain.
pub fn get_acquire_skill_by_quest_mission(
    list: &mut SkillByQuestMissionMap,
    quest_id: u16,
    mission_id: u16,
) -> &mut AcquireSkillByQuestMissionNode {
    let head = list.entry(quest_id).or_insert_with(|| {
        Box::new(AcquireSkillByQuestMissionNode {
            mission_id,
            ..AcquireSkillByQuestMissionNode::default()
        })
    });
    let mut cur: &mut AcquireSkillByQuestMissionNode = head;
    loop {
        if cur.mission_id == mission_id {
            return cur;
        }
        cur = cur.next.get_or_insert_with(|| {
            Box::new(AcquireSkillByQuestMissionNode {
                mission_id,
                ..AcquireSkillByQuestMissionNode::default()
            })
        });
    }
}

/// PDB: `Data::DataManager::constructMainFactionId` (GameDaemon 0x65fe60).
///
/// Collects the `id` (+8) of every faction record in table 83 with `category == 1` (+32) into
/// `state.main_faction_ids`. Returns true.
pub fn construct_main_faction_id(state: &mut WeeklyTimeState, tables: &RawTables) -> bool {
    state.main_faction_ids.clear();
    for (_, rec) in tables.snapshot(FACTION_LOADER_DEF) {
        if rec.i8_at(32) == 1 {
            state.main_faction_ids.push(rec.i8_at(8));
        }
    }
    tracing::debug!(
        "[faction data], constructMainFactionId, main-faction count:{}",
        state.main_faction_ids.len()
    );
    true
}

impl DataManager {
    /// PDB: `Data::DataManager::checkKeepWeaponGemSlot` (GameDaemon 0x6604f0).
    ///
    /// Computes the output maximum gem slot count across `rare_item[0]` (+296), `normal_item[0]` (+480),
    /// `premium_item[0]` (+664) and `random_item[0]` (+848) via `get_max_weapon_gem_slot`, then validates the
    /// `main_ingredient` (`dr_tref` at +40):
    /// - Table 114 (item): must exist, have weapon subtype 0 (+2), and match `max_gem_slot_count` (+0x888).
    /// - Table 112 (item brand): must exist; when `max_gem_slot_count > 0`, inserts or matches the value in
    ///   `_weaponBrandMaxGemSlotCountMap`.
    /// - Any other table returns true.
    // ❓ `Data::DataManager::getMaxWeaponGemSlot` (0x660020) is `LIFT_STUB` in the lift. The port takes a seam
    // closure `((table, key), recipe_alias, current_max) -> i8`.
    pub fn check_keep_weapon_gem_slot(
        &mut self,
        dc: &mut DebugChecker,
        tables: &RawTables,
        recipe: &RawRecord,
        get_max_weapon_gem_slot: &mut impl FnMut((u64, u64), &[u16], i8) -> i8,
    ) -> bool {
        let mut max_gem_slot_count: i8 = 0;
        for off in [296_usize, 480, 664, 848] {
            let item_key = recipe.u64_at(off + 8);
            if item_key > 0 {
                max_gem_slot_count = get_max_weapon_gem_slot(
                    (recipe.u64_at(off), item_key),
                    recipe.alias(),
                    max_gem_slot_count,
                );
            }
        }
        let table = recipe.i16_at(40);
        let key = recipe.u64_at(48);
        let recipe_alias = wide_text(recipe.alias());
        if table == 114 {
            let Some(item) = tables.find(ITEM_LOADER_DEF, key) else {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid main-ingredient item, alias:{recipe_alias}, item-key:0x{key:x}"
                    ),
                );
                return false;
            };
            let item_alias = wide_text(item.alias());
            if item.i16_at(2) != 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], if keep-main-ingredient-weapon-gem-slot option is enabled, main-ingredient item must be a weapon, recipe-alias:{recipe_alias}, item alias:{item_alias}"
                    ),
                );
                return false;
            }
            if max_gem_slot_count != item.i8_at(0x888) {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], max-gem-slot-count mismatch between main-ingredient and output item, recipe-alias:{recipe_alias}, item alias:{item_alias}"
                    ),
                );
                return false;
            }
            return true;
        }
        if table != 112 {
            return true;
        }
        if tables.find(ITEM_BRAND_LOADER_DEF, key).is_none() {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid main-ingredient item-brand, recipe-alias:{recipe_alias}, item-key:0x{key:x}"
                ),
            );
            return false;
        }
        if max_gem_slot_count <= 0 {
            return true;
        }
        match self.weapon_brand_max_gem_slot_count_map.get(&key).copied() {
            None => {
                self.weapon_brand_max_gem_slot_count_map
                    .insert(key, max_gem_slot_count);
                true
            }
            Some(current) if current == max_gem_slot_count => true,
            Some(current) => {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid main-ingredient item-brand, invalid max-gem-slot-count, recipe-alias:{recipe_alias}, item-brand-key:0x{key:x}, required-max-gem-slot-count:{current}, current-item-brand-max-gem-slot-count:{max_gem_slot_count}"
                    ),
                );
                false
            }
        }
    }
}

/// PDB: `Data::DataManager::validateBattleRoyalFieldEffectPouch` (GameDaemon 0x658bb0).
///
/// Validates table 15 (effect pouches), links non-dispel effects (table 75, subtypes outside `40..=43`) at
/// +616 to the pouch key (+8), populates `dropped_pouch_pos` from table 17 (spawn positions), and checks that
/// each grade has enough spawn positions. Returns 0 or `0x40_0000`.
pub fn validate_battle_royal_field_effect_pouch(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    dropped_pouch_pos: &mut [DroppedPouchPosInfo; DROPPED_POUCH_GRADE_SLOTS],
) -> u64 {
    let mut ok = true;
    let mut total_pouch_count = [0_i16; 2];
    let mut max_pouch_count_per_grade = [[0_i16; 9]; 2];
    for (_, rec) in tables.snapshot(BATTLE_ROYAL_FIELD_EFFECT_POUCH_LOADER_DEF) {
        let id = i32::from(rec.i16_at(8));
        let grade = rec.i8_at(24);
        if grade <= 0 || grade >= 10 {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, invalid grade, id:{id}, grade:{grade}"
                ),
            );
            ok = false;
            continue;
        }
        let category = rec.i8_at(67);
        if category <= 0 || category >= 3 {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, invalid category, id:{id}, category:{category}"
                ),
            );
            ok = false;
            continue;
        }
        let group = rec.i8_at(66);
        if category == 1 {
            if group <= 0 || group >= 5 {
                fail(
                    dc,
                    format_args!(
                        "validate battle royal field effect pouch, invalid group, id:{id}, category:{category}, group:{group}"
                    ),
                );
                ok = false;
                continue;
            }
        } else if group <= 0 || group >= 6 {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, invalid group, id:{id}, category:{category}, group:{group}"
                ),
            );
            ok = false;
            continue;
        }
        let min_count = rec.i16_at(26);
        let max_count = rec.i16_at(28);
        let (Ok(cat_idx), Ok(grade_idx)) = (usize::try_from(category - 1), usize::try_from(grade - 1)) else {
            continue;
        };
        let cur_grade = max_pouch_count_per_grade
            .get(cat_idx)
            .and_then(|row| row.get(grade_idx))
            .copied()
            .unwrap_or(0);
        if min_count >= max_count
            || min_count > 1000
            || max_count > 1000
            || i32::from(max_count) + i32::from(cur_grade) > 1000
        {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, invalid min / max count and overflow total count per grade, id:{id}, min:{min_count}, max:{max_count}"
                ),
            );
            ok = false;
            continue;
        }
        if let Some(slot) = max_pouch_count_per_grade
            .get_mut(cat_idx)
            .and_then(|row| row.get_mut(grade_idx))
        {
            *slot = slot.wrapping_add(max_count);
        }
        if let Some(total) = total_pouch_count.get_mut(cat_idx) {
            *total = total.wrapping_add(max_count);
        }
        let mut has_effect = false;
        for i in 0..4_usize {
            let eff_key = rec.u64_at(32 + 8 * i);
            if eff_key == 0 {
                break;
            }
            let Some(effect) = tables.find_mut(EFFECT_LOADER_DEF, eff_key) else {
                fail(
                    dc,
                    format_args!(
                        "validate battle royal field effect pouch, invalid effect, id:{id}, effectId:{}, index:{i}",
                        eff_key.cast_signed()
                    ),
                );
                ok = false;
                break;
            };
            let subtype = effect.i16_at(2);
            if !(40..=43).contains(&subtype) {
                if effect.u64_at(616) != 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate battle royal field effect pouch, can not reuse effect, id:{id}, effectId:{}, index:{i}",
                            eff_key.cast_signed()
                        ),
                    );
                    ok = false;
                } else {
                    effect.set_u64_at(616, rec.u64_at(8));
                    tracing::debug!(
                        "validate battle royal field effect pouch, set pouch id to effect data, effectId:{}, pouchId:{id}",
                        effect.i32_at(8)
                    );
                    has_effect = true;
                }
            }
        }
        if !has_effect {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, exist only dispel type effect, id:{id}"
                ),
            );
            ok = false;
            break;
        }
    }
    for (c, &total) in total_pouch_count.iter().enumerate() {
        if total > 1000 {
            fail(
                dc,
                format_args!(
                    "validate battle royal field effect pouch, over dropped pouch total count, totalPouchCount:{total}, category:{}",
                    c + 1
                ),
            );
            ok = false;
        }
    }
    for (_, spawn) in tables.snapshot(BATTLE_ROYAL_FIELD_ITEM_SPAWN_POSITION_LOADER_DEF) {
        let spawn_id = spawn.i16_at(8);
        let pos_grade = spawn.i8_at(30);
        if pos_grade <= 0 || pos_grade >= 10 {
            fail(
                dc,
                format_args!(
                    "validate battle royal field item spawn position, invalid position grade, id:{spawn_id}, posGrade:{pos_grade}"
                ),
            );
            ok = false;
        } else if let Some(info) = usize::try_from(pos_grade - 1)
            .ok()
            .and_then(|idx| dropped_pouch_pos.get_mut(idx))
        {
            // BUG(fixed): 0x658bb0: the C++ writes `info.pos[info.posCount++]` with no bound check on `pos[1000]`.
            // Fix: skip out-of-range array writes while keeping `pos_count`. Client sees: same.
            if let Some(slot) = usize::try_from(info.pos_count)
                .ok()
                .and_then(|idx| info.pos.get_mut(idx))
            {
                *slot = spawn_id;
            }
            info.pos_count = info.pos_count.wrapping_add(1);
        }
    }
    for (c, row) in max_pouch_count_per_grade.iter().enumerate() {
        for (g, &pouch_count) in row.iter().enumerate() {
            let pos_count = dropped_pouch_pos.get(g).map_or(0, |info| info.pos_count);
            if pouch_count > 0 && pouch_count > pos_count {
                fail(
                    dc,
                    format_args!(
                        "validate battle royal field effect pouch, less spawn position count, grade:{}, category:{}, totalPouchCount:{pouch_count}, totalPositionCount:{pos_count}",
                        g + 1,
                        c + 1
                    ),
                );
                ok = false;
            } else if ok {
                tracing::debug!(
                    "[DataManager] BattleRoyalFieldEffectPouch & ItemSpawnPosition, validate ok, grade:{}, category:{}, totalPouchCount:{pouch_count}, totalPositionCount:{pos_count}",
                    g + 1,
                    c + 1
                );
            }
        }
    }
    if ok { 0 } else { 0x40_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weekly_rec(enable: bool) -> RawRecord {
        let mut r = RawRecord::zeroed(32);
        r.set_u8_at(24, u8::from(enable));
        r
    }

    fn alias(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn add_arena_daemon_persistent_zone_guards_and_deduplicates() {
        let mut state = WeeklyTimeState::default();
        add_arena_daemon_persistent_zone(&mut state, false, 1, 10);
        add_arena_daemon_persistent_zone(&mut state, true, 0, 10);
        assert!(state.arena_daemon_persistent_zone_list.is_empty());
        add_arena_daemon_persistent_zone(&mut state, true, 1, 10);
        add_arena_daemon_persistent_zone(&mut state, true, 1, 10);
        add_arena_daemon_persistent_zone(&mut state, true, -1, 20);
        assert_eq!(state.arena_daemon_persistent_zone_list, vec![10, 20]);
    }

    #[test]
    fn is_in_weekly_time_checks_enable_hour_and_minutes() {
        let clock = FixedOffsetClock { offset_secs: 0 };
        // 1970-01-04 00:00:00 UTC is Sunday (`tm_wday = 0`). Add 5 hours + 30 min.
        let sun_05_30 = 3 * 86_400 + 5 * 3600 + 30 * 60;
        let mut tables = RawTables::default();
        tables.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [(1_u64, weekly_rec(true)), (2, weekly_rec(false))].into(),
        );
        let mut state = WeeklyTimeState::default();
        let mut bits = [0_u8; WEEKLY_TIME_BYTES];
        bits[0] = 1 << 5;
        state.weekly_time_table_list.insert(1, bits);
        state.weekly_time_table_list.insert(2, bits);
        // Missing in table, missing in list, disabled, wrong hour, ok.
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30, 99));
        tables.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [
                (1_u64, weekly_rec(true)),
                (2, weekly_rec(false)),
                (3, weekly_rec(true)),
            ]
            .into(),
        );
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30, 3));
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30, 2));
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30 + 3600, 1));
        assert!(is_in_weekly_time(&state, &tables, &clock, sun_05_30, 1));
        // Minute window [10, 40]: 30 is inside; [31, 40] and [10, 29] exclude 30.
        state.weekly_time_minute_table_list.insert(1, (10, 40));
        assert!(is_in_weekly_time(&state, &tables, &clock, sun_05_30, 1));
        state.weekly_time_minute_table_list.insert(1, (31, 40));
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30, 1));
        state.weekly_time_minute_table_list.insert(1, (10, 29));
        assert!(!is_in_weekly_time(&state, &tables, &clock, sun_05_30, 1));
    }

    #[test]
    fn get_nearby_weekly_time_all_minute_and_week_end_branches() {
        let clock = FixedOffsetClock { offset_secs: 0 };
        let sun_base = 3 * 86_400; // Sunday 00:00 UTC (hour 0)
        let mut tables = RawTables::default();
        tables.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [(1_u64, weekly_rec(true)), (2, weekly_rec(false))].into(),
        );
        let mut state = WeeklyTimeState::default();
        let mut bits = [0_u8; WEEKLY_TIME_BYTES];
        bits[0] = (1 << 0) | (1 << 2); // Sunday 00:00 and 02:00
        state.weekly_time_table_list.insert(1, bits);
        state.weekly_time_table_list.insert(2, bits);
        assert_eq!(get_nearby_weekly_time(&state, &tables, &clock, sun_base, 99), 0);
        assert_eq!(get_nearby_weekly_time(&state, &tables, &clock, sun_base, 2), 0);
        // No minute table: returns start of active hour.
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 15 * 60, 1),
            sun_base
        );
        // With minute table (10, 40):
        state.weekly_time_minute_table_list.insert(1, (10, 40));
        // tm_min <= start (5 <= 10): hourTime + 60 * start
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 5 * 60, 1),
            sun_base + 10 * 60
        );
        // start < tm_min < end (25): hourTime + 60 * tm_min
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 25 * 60, 1),
            sun_base + 25 * 60
        );
        // tm_min == end (40): parity branch returns hourTime!
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 40 * 60, 1),
            sun_base
        );
        // tm_min > end (50) at i == 0 skips hour 0 and picks hour 2 + 60 * start!
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 50 * 60, 1),
            sun_base + 2 * 3600 + 10 * 60
        );
        // Past hour 2 (e.g. Sunday 03:00): no more bits in week -> 0.
        assert_eq!(
            get_nearby_weekly_time(&state, &tables, &clock, sun_base + 3 * 3600, 1),
            0
        );
    }

    #[test]
    fn check_duplicated_weekly_time_table_cases() {
        let mut dc = DebugChecker::default();
        let mut tables = RawTables::default();
        tables.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [
                (1_u64, weekly_rec(true)),
                (2, weekly_rec(true)),
                (3, weekly_rec(false)),
                (4, weekly_rec(true)),
            ]
            .into(),
        );
        let mut state = WeeklyTimeState::default();
        let mut a = [0_u8; WEEKLY_TIME_BYTES];
        a[0] = 0b0011;
        let mut b = [0_u8; WEEKLY_TIME_BYTES];
        b[0] = 0b1100;
        let mut overlap = [0_u8; WEEKLY_TIME_BYTES];
        overlap[0] = 0b0010;
        state.weekly_time_table_list.insert(1, a);
        state.weekly_time_table_list.insert(2, b);
        state.weekly_time_table_list.insert(5, overlap);
        tables.insert(
            WEEKLY_TIME_TABLE_LOADER_DEF,
            [
                (1_u64, weekly_rec(true)),
                (2, weekly_rec(true)),
                (3, weekly_rec(false)),
                (4, weekly_rec(true)),
                (5, weekly_rec(true)),
            ]
            .into(),
        );
        let name = alias("attr");
        // Zero and disabled keys skipped, disjoint ranges pass.
        assert!(check_duplicated_weekly_time_table(
            &mut dc,
            &state,
            &tables,
            &name,
            &[0, 1, 3, 2],
            4
        ));
        // Missing from Data (key 99).
        assert!(!check_duplicated_weekly_time_table(
            &mut dc,
            &state,
            &tables,
            &name,
            &[99],
            1
        ));
        // Missing from _weeklyTimeTableList (key 4).
        assert!(!check_duplicated_weekly_time_table(
            &mut dc,
            &state,
            &tables,
            &name,
            &[4],
            1
        ));
        // Overlapping bitmasks (keys 1 and 5).
        assert!(!check_duplicated_weekly_time_table(
            &mut dc,
            &state,
            &tables,
            &name,
            &[1, 5],
            2
        ));
        assert_eq!(dc.data_validation_failure_count, 3);
    }

    #[test]
    fn set_challenge_list_week_start_date_time_valid_invalid_and_remake() {
        let clock = FixedOffsetClock { offset_secs: 0 };
        let rules = ChallengeWeekResetRules {
            quest_weekly_reset_day_of_week: 3, // Wednesday
            quest_weekly_reset_time: 6,        // 06:00:00
        };
        let mut dc = DebugChecker::default();
        let mut state = WeeklyTimeState::default();
        // <= 0 fails and leaves state untouched.
        assert!(!set_challenge_list_week_start_date_time(
            &mut dc, &mut state, &clock, rules, 0
        ));
        assert_eq!(state.challenge_list_week_start_date_time, 0);
        assert_eq!(dc.data_validation_failure_count, 1);

        // 1970-01-07 06:00:00 UTC is Wednesday 06:00:00 (`6 * 86400 + 6 * 3600`).
        let wed_06 = 6 * 86_400 + 6 * 3600;
        assert!(set_challenge_list_week_start_date_time(
            &mut dc, &mut state, &clock, rules, wed_06
        ));
        assert_eq!(state.challenge_list_week_start_date_time, wed_06);
        assert_eq!(dc.data_validation_failure_count, 1);

        // Wrong day/hour/min/sec (Thursday 08:15:03) remakes back to Wednesday 06:00:00 and returns false.
        let thu_bad = 7 * 86_400 + 8 * 3600 + 15 * 60 + 3;
        assert!(!set_challenge_list_week_start_date_time(
            &mut dc, &mut state, &clock, rules, thu_bad
        ));
        assert_eq!(state.challenge_list_week_start_date_time, wed_06);
        assert_eq!(dc.data_validation_failure_count, 2);
    }

    #[test]
    fn get_acquire_skill_by_quest_mission_inserts_and_reuses_chain_nodes() {
        let mut map = SkillByQuestMissionMap::default();
        get_acquire_skill_by_quest_mission(&mut map, 10, 1).job_style_skill_count[0] = 3;
        get_acquire_skill_by_quest_mission(&mut map, 10, 2).job_style_skill_count[0] = 7;
        assert_eq!(
            get_acquire_skill_by_quest_mission(&mut map, 10, 1).job_style_skill_count[0],
            3
        );
        assert_eq!(
            get_acquire_skill_by_quest_mission(&mut map, 10, 2).job_style_skill_count[0],
            7
        );
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn construct_main_faction_id_filters_category_one() {
        let mut tables = RawTables::default();
        let faction = |id: i8, cat: i8| {
            let mut r = RawRecord::zeroed(40);
            r.set_i8_at(8, id);
            r.set_i8_at(32, cat);
            r
        };
        tables.insert(
            FACTION_LOADER_DEF,
            [(1_u64, faction(1, 1)), (2, faction(2, 0)), (3, faction(5, 1))].into(),
        );
        let mut state = WeeklyTimeState {
            main_faction_ids: vec![99],
            ..WeeklyTimeState::default()
        };
        assert!(construct_main_faction_id(&mut state, &tables));
        assert_eq!(state.main_faction_ids, vec![1, 5]);
    }

    #[test]
    fn check_keep_weapon_gem_slot_item_and_brand_branches() {
        let mut dm = DataManager::default();
        let mut dc = DebugChecker::default();
        let mut tables = RawTables::default();
        let mut weapon = RawRecord::zeroed(0x890).with_alias("wep");
        weapon.set_i16_at(2, 0);
        weapon.set_i8_at(0x888, 4);
        let mut armor = RawRecord::zeroed(0x890).with_alias("arm");
        armor.set_i16_at(2, 1);
        tables.insert(ITEM_LOADER_DEF, [(10_u64, weapon), (11, armor)].into());
        tables.insert(ITEM_BRAND_LOADER_DEF, [(20_u64, RawRecord::zeroed(16))].into());

        let make_recipe = |table: i16, key: u64, out_slots: i8| {
            let mut r = RawRecord::zeroed(900).with_alias("rec");
            r.set_i16_at(40, table);
            r.set_u64_at(48, key);
            if out_slots > 0 {
                r.set_u64_at(296, 114);
                r.set_u64_at(304, u64::from(out_slots.cast_unsigned()));
            }
            r
        };
        let mut seam = |(_tbl, key): (u64, u64), _alias: &[u16], cur: i8| i8::try_from(key).unwrap_or(cur);

        // Weapon match, missing item, non-weapon, slot mismatch.
        assert!(dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(114, 10, 4), &mut seam));
        assert!(!dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(114, 99, 4), &mut seam));
        assert!(!dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(114, 11, 4), &mut seam));
        assert!(!dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(114, 10, 3), &mut seam));
        assert_eq!(dc.data_validation_crash_count, 3);

        // Other table returns true.
        assert!(dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(50, 1, 4), &mut seam));

        // Brand missing, brand with 0 slots, brand insert, brand match, brand mismatch.
        assert!(!dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(112, 99, 4), &mut seam));
        assert!(dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(112, 20, 0), &mut seam));
        assert!(dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(112, 20, 4), &mut seam));
        assert!(dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(112, 20, 4), &mut seam));
        assert!(!dm.check_keep_weapon_gem_slot(&mut dc, &tables, &make_recipe(112, 20, 6), &mut seam));
        assert_eq!(dm.get_weapon_brand_max_gem_slot_count(20), 4);
        assert_eq!(dc.data_validation_crash_count, 5);
    }

    fn pouch(id: i16, grade: i8, category: i8, group: i8, min_c: i16, max_c: i16, eff: u64) -> RawRecord {
        let mut r = RawRecord::zeroed(80);
        r.set_u64_at(8, u64::from(id.cast_unsigned()));
        r.set_i8_at(24, grade);
        r.set_i16_at(26, min_c);
        r.set_i16_at(28, max_c);
        r.set_u64_at(32, eff);
        r.set_i8_at(66, group);
        r.set_i8_at(67, category);
        r
    }

    fn effect(id: i32, subtype: i16) -> RawRecord {
        let mut r = RawRecord::zeroed(640);
        r.set_i16_at(2, subtype);
        r.set_i32_at(8, id);
        r
    }

    fn spawn_pos(id: i16, grade: i8) -> RawRecord {
        let mut r = RawRecord::zeroed(40);
        r.set_i16_at(8, id);
        r.set_i8_at(30, grade);
        r
    }

    #[test]
    fn validate_battle_royal_field_effect_pouch_ok_and_links_effect() {
        let mut dc = DebugChecker::default();
        let mut tables = RawTables::default();
        tables.insert(
            BATTLE_ROYAL_FIELD_EFFECT_POUCH_LOADER_DEF,
            [(1_u64, pouch(1, 1, 1, 1, 1, 2, 50))].into(),
        );
        tables.insert(EFFECT_LOADER_DEF, [(50_u64, effect(50, 10))].into());
        tables.insert(
            BATTLE_ROYAL_FIELD_ITEM_SPAWN_POSITION_LOADER_DEF,
            [(1_u64, spawn_pos(101, 1)), (2, spawn_pos(102, 1))].into(),
        );
        let mut pos = core::array::from_fn(|_| DroppedPouchPosInfo::default());
        assert_eq!(
            validate_battle_royal_field_effect_pouch(&mut dc, &mut tables, &mut pos),
            0
        );
        assert_eq!(tables.find(EFFECT_LOADER_DEF, 50).map(|e| e.u64_at(616)), Some(1));
        assert_eq!(pos[0].pos_count, 2);
        assert_eq!((pos[0].pos[0], pos[0].pos[1]), (101, 102));
    }

    #[test]
    fn validate_battle_royal_field_effect_pouch_failure_branches() {
        let mut dc = DebugChecker::default();
        let mut tables = RawTables::default();
        tables.insert(
            BATTLE_ROYAL_FIELD_EFFECT_POUCH_LOADER_DEF,
            [
                (1_u64, pouch(1, 0, 1, 1, 1, 2, 50)), // bad grade
                (2, pouch(2, 1, 3, 1, 1, 2, 50)),     // bad category
                (3, pouch(3, 1, 1, 5, 1, 2, 50)),     // bad group cat 1
                (4, pouch(4, 1, 2, 6, 1, 2, 50)),     // bad group cat 2
                (5, pouch(5, 1, 1, 1, 3, 2, 50)),     // min >= max
                (6, pouch(6, 1, 1, 1, 1, 600, 50)),   // ok, sets effect 50
                (7, pouch(7, 2, 1, 1, 1, 600, 50)),   // reused effect 50 -> !has_effect -> breaks loop!
            ]
            .into(),
        );
        tables.insert(EFFECT_LOADER_DEF, [(50_u64, effect(50, 10))].into());
        tables.insert(
            BATTLE_ROYAL_FIELD_ITEM_SPAWN_POSITION_LOADER_DEF,
            [(1_u64, spawn_pos(101, 0)), (2, spawn_pos(102, 1))].into(), // bad grade 0, and only 1 pos for 600 pouches
        );
        let mut pos = core::array::from_fn(|_| DroppedPouchPosInfo::default());
        assert_eq!(
            validate_battle_royal_field_effect_pouch(&mut dc, &mut tables, &mut pos),
            0x40_0000
        );
        // 5 pouch skips + 1 reuse + 1 only-dispel/no-effect + 1 total>1000 + 1 bad spawn grade + 2 less-spawn-pos = 11
        assert_eq!(dc.data_validation_failure_count, 11);

        // Missing effect and dispel-only effect (subtype 42).
        pos[0].pos_count = 2;
        let mut dc2 = DebugChecker::default();
        let mut t2 = RawTables::default();
        t2.insert(
            BATTLE_ROYAL_FIELD_EFFECT_POUCH_LOADER_DEF,
            [(1_u64, pouch(1, 1, 1, 1, 1, 2, 999))].into(),
        );
        assert_eq!(
            validate_battle_royal_field_effect_pouch(&mut dc2, &mut t2, &mut pos),
            0x40_0000
        );
        assert_eq!(dc2.data_validation_failure_count, 2);

        let mut dc3 = DebugChecker::default();
        t2.insert(EFFECT_LOADER_DEF, [(999_u64, effect(999, 42))].into());
        assert_eq!(
            validate_battle_royal_field_effect_pouch(&mut dc3, &mut t2, &mut pos),
            0x40_0000
        );
        assert_eq!(dc3.data_validation_failure_count, 1);
    }
}
