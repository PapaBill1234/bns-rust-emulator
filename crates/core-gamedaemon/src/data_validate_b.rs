//! `DataManager.cpp` of card gd-10 (lift files `datamanager_cpp_2.cpp` and `datamanager_cpp_3.cpp`):
//! `Data::validate*` functions for bot scoring condition and level, challenge list and party, closet group,
//! collecting, contents reset, cost group, craft case recipe, and default rating score group.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, dm_crash, low_int};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::{low_word, wide_text};
use crate::data_manager_weekly::{
    ChallengeWeekResetRules, WeeklyTimeClock, WeeklyTimeState, set_challenge_list_week_start_date_time,
};
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the bot scoring condition table.
const BOT_SCORING_CONDITION_LOADER_DEF: usize = 27;
/// The loader index of the bot scoring level table.
const BOT_SCORING_LEVEL_LOADER_DEF: usize = 29;
/// The loader index of the challenge list table.
const CHALLENGE_LIST_LOADER_DEF: usize = 33;
/// The loader index of the challenge list reward table.
const CHALLENGE_LIST_REWARD_LOADER_DEF: usize = 34;
/// The loader index of the challenge party table.
const CHALLENGE_PARTY_LOADER_DEF: usize = 35;
/// The loader index of the closet group table.
const CLOSET_GROUP_LOADER_DEF: usize = 39;
/// The loader index of the collecting table.
const COLLECTING_LOADER_DEF: usize = 40;
/// The loader index of the contents reset table.
const CONTENTS_RESET_LOADER_DEF: usize = 44;
/// The loader index of the cost group table.
const COST_GROUP_LOADER_DEF: usize = 46;
/// The loader index of the craft case recipe table.
const CRAFT_CASE_RECIPE_LOADER_DEF: usize = 47;
/// The loader index of the craft group recipe table.
const CRAFT_GROUP_RECIPE_LOADER_DEF: usize = 48;
/// The loader index of the default rating score group table.
const DEFAULT_RATING_SCORE_GROUP_LOADER_DEF: usize = 55;
/// The loader index of the NPC table.
const NPC_LOADER_DEF: usize = 154;
/// The loader index of the raid dungeon table.
const RAID_DUNGEON_LOADER_DEF: usize = 170;

/// PDB: `Data::CHALLENGELIST_CHALLENGE_TYPE_NAMES`.
// ❓ The PDB string table is not lifted; these 18 names match the lift array in `datamanager_cpp_3.cpp`.
pub const CHALLENGELIST_CHALLENGE_TYPE_NAMES: [&str; 18] = [
    "NONE", "SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT", "WEEK1", "WEEK2", "WEEK3", "WEEK4", "WEEK5",
    "WEEK6", "WEEK7", "WEEK8", "WEEK9", "WEEK10",
];

/// Returns the challenge type name, or an empty string when `challenge_type` is outside `0..18`.
// BUG(fixed): 0x6527c0: the C++ indexes `CHALLENGELIST_CHALLENGE_TYPE_NAMES[type]` with no bounds check.
// Fix: return `""` out of range. Client sees: no daemon crash on invalid XML.
fn challenge_type_name(challenge_type: i8) -> &'static str {
    usize::try_from(challenge_type)
        .ok()
        .and_then(|idx| CHALLENGELIST_CHALLENGE_TYPE_NAMES.get(idx))
        .copied()
        .unwrap_or("")
}

/// PDB: `Data::validateBotScoringCondition` (GameDaemon 0x654910).
///
/// Walks table 27. Validates `duration_sec` (+20), `condition_value[3]` (+24) and `score[3]` (+36) according to
/// `condition_type` (+8: 0, `1..=4`, `5..=7`, or out of range). Returns 0 or 4.
pub fn validate_bot_scoring_condition(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(BOT_SCORING_CONDITION_LOADER_DEF) {
        let cond_type = rec.i8_at(8);
        let duration_sec = rec.i32_at(20);
        let values = [rec.i32_at(24), rec.i32_at(28), rec.i32_at(32)];
        let scores = [rec.i32_at(36), rec.i32_at(40), rec.i32_at(44)];
        if cond_type == 0 {
            if duration_sec != 0 {
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, duration-sec is must zero, condition-type:0, duration-sec:{duration_sec}"
                    ),
                );
                ok = false;
            }
            if values[0] <= 0 {
                let v0 = values[0];
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, invalid condition-value-1, condition-type:{cond_type}, condition-value-1:{v0}"
                    ),
                );
                ok = false;
            }
            if scores[0] <= 0 {
                let s0 = scores[0];
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, invalid score-1, condition-type:{cond_type}, score-1:{s0}"
                    ),
                );
                ok = false;
            }
        } else if !(1..=7).contains(&cond_type) {
            ok = false;
        } else if cond_type <= 4 {
            if duration_sec == 0 {
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, invalid duration-sec, condition-type:{cond_type}, duration-sec:0"
                    ),
                );
                ok = false;
            }
            let mut sum = 0_i32;
            for j in 0..2_usize {
                if values[j + 1] != 0 && values[j] >= values[j + 1] {
                    fail(
                        dc,
                        format_args!(
                            "validate bot scoring condition, invalid duration-sec, condition-type:{cond_type}, duration-sec:{duration_sec}"
                        ),
                    );
                    ok = false;
                }
                sum = sum.wrapping_add(values[j]);
            }
            if sum.wrapping_add(values[2]) <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, all condition-values are zero, condition-type:{cond_type}"
                    ),
                );
                ok = false;
            }
            let score_sum = scores[0].wrapping_add(scores[1]).wrapping_add(scores[2]);
            if score_sum <= 0 {
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, all scores are zero, condition-type:{cond_type}"
                    ),
                );
                ok = false;
            }
        } else {
            if duration_sec != 0 {
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, duration-sec is must zero, condition-type:{cond_type}, duration-sec:{duration_sec}"
                    ),
                );
                ok = false;
            }
            if scores[0] <= 0 {
                let s0 = scores[0];
                fail(
                    dc,
                    format_args!(
                        "validate bot scoring condition, invalid score-1, condition-type:{cond_type}, score-1:{s0}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 4 }
}

/// PDB: `Data::validateBotScoringLevel` (GameDaemon 0x654c70).
///
/// Walks table 29. Checks `level > 0` (+8), checks that the 6 reduction fields (+34..=+44) are in `1..=1000`,
/// and checks that `require_bot_score` (+16) strictly ascends across levels 1 to 5. Returns 0 or 8.
pub fn validate_bot_scoring_level(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    const REDUCE_FIELDS: [(usize, &str); 6] = [
        (34, "reduce_defensive_power"),
        (36, "reduce_attack_power"),
        (38, "reduce_acquire_money"),
        (40, "reduce_acquire_exp"),
        (42, "reduce_acquire_duel_point"),
        (44, "reduce_acquire_partybattle_point"),
    ];
    let mut ok = true;
    let mut check_score = [0_i32; 5];
    for (_, rec) in tables.snapshot(BOT_SCORING_LEVEL_LOADER_DEF) {
        let level = rec.i8_at(8);
        if level <= 0 {
            fail(dc, format_args!("validate scoring level, level:{level}"));
            ok = false;
            continue;
        }
        // BUG(fixed): 0x654c70: the original writes `checkScore[level - 1]` without an upper bound on `level`.
        // Fix: guard `level <= 5` as the lift does. Client sees: same.
        if let Ok(idx) = usize::try_from(level - 1)
            && let Some(slot) = check_score.get_mut(idx)
        {
            *slot = rec.i32_at(16);
        }
        for (off, name) in REDUCE_FIELDS {
            let val = rec.i16_at(off);
            if !(1..=1000).contains(&val) {
                fail(
                    dc,
                    format_args!("validate bot scoring level, invalid {name}, level:{level}, {name}:{val}"),
                );
                ok = false;
            }
        }
    }
    for n in 0..4_usize {
        if check_score[n] >= check_score[n + 1] {
            let cur = check_score[n];
            let next = check_score[n + 1];
            let next_n = n + 1;
            fail(
                dc,
                format_args!(
                    "validate bot scoring level, invalid bot score, level:{n}[{cur}], level:{next_n}[{next}]"
                ),
            );
            ok = false;
            break;
        }
    }
    if ok { 0 } else { 8 }
}

/// One acquisition case of a quest inspected by [`validate_challenge_list`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeQuestCaseInfo {
    /// `QuestCase::_caseCategory` (+0).
    pub case_category: i32,
    /// `QuestCase::_caseRecord->subtype` (+2).
    pub case_subtype: i16,
    /// `static_cast<char>(QuestCase::_caseRecord[2].subtype)` (+14). Checked for basic quests only.
    pub basic_flag: i8,
}

/// Quest view returned by the `get_quest` seam of [`validate_challenge_list`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChallengeQuestInfo {
    /// `Quest::_questRecord[5].type` (+30): 1 for daily, 2 for weekly.
    pub reset_type: i8,
    /// `Quest::_missionStepRecordArray[0] != nullptr`.
    pub has_mission_step: bool,
    /// Acquisition cases (`None` = null `_caseRecord`).
    pub cases: Vec<Option<ChallengeQuestCaseInfo>>,
}

/// Validates one quest slot (`challenge-quest-basic` when `is_basic` is true, else `challenge-quest-expansion`).
fn check_challenge_quest(
    dc: &mut DebugChecker,
    rec_subtype: i16,
    (challenge_type, type_name): (i8, &str),
    quest_key: u64,
    is_basic: bool,
    get_quest: &impl Fn(u16) -> Option<ChallengeQuestInfo>,
    ok: &mut bool,
) {
    let kind = if is_basic {
        "challenge-quest-basic"
    } else {
        "challenge-quest-expansion"
    };
    let qid = low_word(quest_key);
    let Some(quest) = get_quest(qid) else {
        fail(
            dc,
            format_args!(
                "validateChallengeList, {kind}, invalid quest data, challengeType:{challenge_type}({type_name}), quest:{qid}"
            ),
        );
        *ok = false;
        return;
    };
    if rec_subtype == 0 && quest.reset_type != 1 {
        fail(
            dc,
            format_args!(
                "validateChallengeList, {kind}, not daily, challengeType:{challenge_type}({type_name}), quest:{qid}"
            ),
        );
        *ok = false;
        return;
    }
    if rec_subtype == 1 && quest.reset_type != 2 {
        fail(
            dc,
            format_args!(
                "validateChallengeList, {kind}, not weekly, challengeType:{challenge_type}({type_name}), quest:{qid}"
            ),
        );
        *ok = false;
        return;
    }
    if !quest.has_mission_step {
        fail(
            dc,
            format_args!(
                "validateChallengeList, {kind}, mission empty, challengeType:{challenge_type}({type_name}), quest:{qid}"
            ),
        );
        *ok = false;
    }
    for (c, qcase) in quest.cases.iter().enumerate() {
        match qcase {
            Some(info) => {
                let flag_ok = !is_basic || info.basic_flag != 0;
                if flag_ok && info.case_category == 0 && (info.case_subtype == 0 || info.case_subtype == 2) {
                    return;
                }
            }
            None => {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, {kind}, invalid quest case data, challengeType:{challenge_type}({type_name}), quest:{qid}, acquisition-caseindex:{c}"
                    ),
                );
                *ok = false;
            }
        }
    }
    // Keep original typo `acquisiton`.
    fail(
        dc,
        format_args!(
            "validateChallengeList, {kind}, invalid acquisiton case type, challengeType:{challenge_type}({type_name}), quest:{qid}"
        ),
    );
    *ok = false;
}

/// PDB: `Data::validateChallengeList` (GameDaemon 0x6527c0).
///
/// Walks table 33. Validates basic (+24) and expansion (+184) quests via `get_quest`, NPC kills (+368,
/// difficulties +346, table 154), total count `<= 20`, reward thresholds (+529) and rewards (+552, table 34),
/// day-of-week (`1..=7` for subtype 0) or week (`8..18` for subtype 1, week 8 start time at +712 via
/// [`set_challenge_list_week_start_date_time`], predecessor weeks in table 33), and stores `week_count` when
/// positive. Returns 0 or `0x400_0000_0000_0000`.
pub fn validate_challenge_list(
    dc: &mut DebugChecker,
    state: &mut WeeklyTimeState,
    tables: &RawTables,
    clock: &impl WeeklyTimeClock,
    rules: ChallengeWeekResetRules,
    get_quest: &impl Fn(u16) -> Option<ChallengeQuestInfo>,
) -> u64 {
    let mut ok = true;
    let mut week_count = 0_i32;
    for (_, rec) in tables.snapshot(CHALLENGE_LIST_LOADER_DEF) {
        let subtype = rec.i16_at(2);
        let challenge_type = rec.i8_at(8);
        let type_name = challenge_type_name(challenge_type);
        if rec.u64_at(24) == 0 && rec.u64_at(184) == 0 {
            fail(
                dc,
                format_args!(
                    "validateChallengeList, challenge-quest data empty, challengeType:{challenge_type}({type_name})"
                ),
            );
            ok = false;
        }
        let mut basic_count: i8 = 0;
        for i in 0..20_usize {
            let basic_key = rec.u64_at(24 + 8 * i);
            let exp_key = rec.u64_at(184 + 8 * i);
            if basic_key != 0 {
                basic_count = basic_count.wrapping_add(1);
                check_challenge_quest(
                    dc,
                    subtype,
                    (challenge_type, type_name),
                    basic_key,
                    true,
                    get_quest,
                    &mut ok,
                );
            } else if exp_key == 0 {
                break;
            }
            if exp_key != 0 {
                check_challenge_quest(
                    dc,
                    subtype,
                    (challenge_type, type_name),
                    exp_key,
                    false,
                    get_quest,
                    &mut ok,
                );
            }
        }
        let mut npc_count = 0_i32;
        for n in 0..20_usize {
            let npc_key = rec.u64_at(368 + 8 * n);
            if npc_key == 0 {
                break;
            }
            let difficulty = rec.i8_at(346 + n);
            if difficulty >= 4 {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, challenge-npc-difficulty, invalid type, challengeType:{challenge_type}({type_name}), index:{n}, values:{difficulty}"
                    ),
                );
                ok = false;
            }
            if tables.find(NPC_LOADER_DEF, npc_key).is_none() {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, challenge-npc-killed, invalid npc, challengeType:{challenge_type}({type_name}), index:{n}"
                    ),
                );
                ok = false;
            }
            npc_count += 1;
        }
        let combined = npc_count.wrapping_add(i32::from(basic_count));
        if combined.cast_unsigned() > 20 {
            fail(
                dc,
                format_args!(
                    "validateChallengeList, invalid challenge count, challengeType:{challenge_type}({type_name}), questBasicCount:20, questExpansionCount:20, npcCount:{combined}"
                ),
            );
            ok = false;
        }
        let mut prev_count: i8 = 0;
        let mut seen_reward = [false; 20];
        for r in 0..20_usize {
            let count = rec.i8_at(529 + r);
            if count <= 0 {
                break;
            }
            if count.cast_unsigned() > 20 {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, invalid challenge count for reward, challengeType:{challenge_type}({type_name}), index:{r}, count:{count}"
                    ),
                );
                ok = false;
            }
            if tables
                .find(CHALLENGE_LIST_REWARD_LOADER_DEF, rec.u64_at(552 + 8 * r))
                .is_none()
            {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, invalid challenge reward, challengeType:{challenge_type}({type_name}), index:{r}"
                    ),
                );
                ok = false;
            }
            if prev_count >= count {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, invalid challenge count order, challengeType:{challenge_type}({type_name}), preRewardCount:{prev_count}, index:{r}, currRewardCount:{count}"
                    ),
                );
                ok = false;
            } else {
                prev_count = count;
            }
            // BUG(fixed): 0x6527c0: the original indexes `bReward[count - 1]` with `count` up to 127.
            // Fix: guard `count <= 20` via `seen_reward.get_mut`. Client sees: same.
            if let Ok(idx) = usize::try_from(count - 1)
                && let Some(slot) = seen_reward.get_mut(idx)
            {
                if *slot {
                    fail(
                        dc,
                        format_args!(
                            "validateChallengeList, duplicate challenge reward count, challengeType:{challenge_type}({type_name}), index:{r}, count:{count}"
                        ),
                    );
                    ok = false;
                } else {
                    *slot = true;
                }
            }
        }
        if subtype == 0 {
            if !(1..=7).contains(&challenge_type) {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, not dayofweek, challengeType:{challenge_type}({type_name})"
                    ),
                );
                ok = false;
            }
        } else if subtype == 1 {
            if !(8..18).contains(&challenge_type) {
                fail(
                    dc,
                    format_args!(
                        "validateChallengeList, not week, challengeType:{challenge_type}({type_name})"
                    ),
                );
                ok = false;
            }
            if challenge_type == 8 {
                ok &= set_challenge_list_week_start_date_time(dc, state, clock, rules, rec.i64_at(712));
            } else if challenge_type > 8 {
                let prev_week_key = u64::from(challenge_type.wrapping_sub(1).cast_unsigned());
                if tables.find(CHALLENGE_LIST_LOADER_DEF, prev_week_key).is_none() {
                    fail(
                        dc,
                        format_args!(
                            "validateChallengeList, prev week null, challengeType:{challenge_type}({type_name})"
                        ),
                    );
                    ok = false;
                }
            }
            week_count += 1;
        }
    }
    if week_count > 0 {
        state.challenge_list_week_count = week_count;
        tracing::debug!("[data], validateChallengeList, week count, count:{week_count}");
    }
    if ok { 0 } else { 0x400_0000_0000_0000 }
}

/// PDB: `Data::validateChallengeParty` (GameDaemon 0x647cb0).
///
/// Walks table 35. For each of the 8 score pattern sections (`section 1` at +328, `section 2` at +360,
/// `section 3` at +392) that is not all zero, requires `0 != s1 < s2 < s3`. Returns 0 or `0x4_0000`.
pub fn validate_challenge_party(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(CHALLENGE_PARTY_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        for i in 0..8_usize {
            let s1 = rec.i32_at(328 + 4 * i);
            let s2 = rec.i32_at(360 + 4 * i);
            let s3 = rec.i32_at(392 + 4 * i);
            if s1 != 0 || s2 != 0 || s3 != 0 {
                if s2 >= s3 {
                    fail(
                        dc,
                        format_args!(
                            "validate ChallengeParty, invalid section data, alias:{alias}, score-pattern-section-2-{i}:{s2}, score-pattern-section-3-{i}:{s3}"
                        ),
                    );
                    ok = false;
                }
                if s1 >= s2 {
                    fail(
                        dc,
                        format_args!(
                            "validate ChallengeParty, invalid section data, alias:{alias}, score-pattern-section-1-{i}:{s1}, score-pattern-section-2-{i}:{s2}"
                        ),
                    );
                    ok = false;
                }
                if s1 == 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate ChallengeParty, invalid section data, alias:{alias}, score-pattern-section-1-{i}:0"
                        ),
                    );
                    ok = false;
                }
            }
        }
    }
    if ok { 0 } else { 0x4_0000 }
}

/// PDB: `Data::validateClosetGroup` (GameDaemon 0x65d330).
///
/// Walks table 39. Requires `charge_of_item_for_instant_payment` (+16) and `item_to_be_paid` (+24) to be either
/// both zero or both valid items in table 114: `charge` must have type 2 (+2), and `paid` must have type 0
/// (`closet_group_id` at +2424), 1 (+2004), or 4 (+2116) matching `id` (+8). Returns 0 or `0x400_0000_0000`.
// BUG: 0x65d330: when either item is missing, both `(y)`/`(n)` log marks test `charge != nullptr`. Kept.
pub fn validate_closet_group(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(CLOSET_GROUP_LOADER_DEF) {
        let id = rec.i32_at(8);
        let charge_key = rec.u64_at(16);
        let paid_key = rec.u64_at(24);
        if charge_key == 0 && paid_key != 0 {
            let paid_low = low_int(paid_key);
            fail(
                dc,
                format_args!(
                    "validate closet group, charge-of-item-for-instant-payment is null, but item-to-be-paid is not null, closetGroupId:{id}, item-to-be-paid:{paid_key:#x}, item-to-be-paid'id:{paid_low}"
                ),
            );
            ok = false;
            continue;
        }
        if charge_key != 0 && paid_key == 0 {
            let charge_low = low_int(charge_key);
            fail(
                dc,
                format_args!(
                    "validate closet group, item-to-be-paid is null, but charge-of-item-for-instant-payment is not null, closetGroupId:{id}, charge-of-item-for-instant-payment:{charge_key:#x}, charge-of-item-for-instant-payment'id:{charge_low}"
                ),
            );
            ok = false;
            continue;
        }
        if charge_key == 0 || paid_key == 0 {
            continue;
        }
        let charge = tables.find(ITEM_LOADER_DEF, charge_key);
        let paid = tables.find(ITEM_LOADER_DEF, paid_key);
        let (Some(charge), Some(paid)) = (charge, paid) else {
            let mark = if charge.is_some() { "y" } else { "n" };
            fail(
                dc,
                format_args!(
                    "validate closet group, not found item-to-be-paid or charge-of-item-for-instant-payment in Item Data, closetGroupId:{id}, charge-of-item-for-instant-payment:{charge_key:#x}({mark}), item-to-be-paid:{paid_key:#x}({mark})"
                ),
            );
            ok = false;
            continue;
        };
        if charge.i16_at(2) != 2 {
            let alias = wide_text(charge.alias());
            fail(
                dc,
                format_args!(
                    "validate closet group, invalid charge-of-item-for-instant-payment sub-type. only costume, closetGroupId:{id}, charge-of-item-for-instant-payment:{charge_key:#x}, alias:{alias}"
                ),
            );
            ok = false;
        }
        let closet_group_id = match paid.i16_at(2) {
            0 => paid.i32_at(2424),
            1 => paid.i32_at(2004),
            4 => paid.i32_at(2116),
            _ => {
                let paid_id = paid.i32_at(8);
                let alias = wide_text(paid.alias());
                fail(
                    dc,
                    format_args!(
                        "validate closet group, invalid item-to-be-paid sub-type. only costume or accessory or weapon, closetGroupId:{id}, item-to-be-paid:{paid_id}, alias:{alias}"
                    ),
                );
                ok = false;
                continue;
            }
        };
        if id != closet_group_id {
            let alias = wide_text(paid.alias());
            fail(
                dc,
                format_args!(
                    "validate closet group, mismatch closet-group-id, closetGroupId:{id}, item-to-be-paid:{paid_key:#x}, alias:{alias}, closet-group-id:{closet_group_id}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x400_0000_0000 }
}

/// Validates one closet group reference (`collect-closet`, `collect-closet-replace`, or
/// `collect-closet-subreplace`) in [`validate_collecting`].
fn check_collecting_closet_ref(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rec: &RawRecord,
    i: usize,
    ref_key: u64,
    field_label: &str,
    ok: &mut bool,
) {
    let rec_id = rec.i32_at(8);
    // PARITY: the C++ passes `static_cast<int>(ref_key)` to `Find(unsigned __int64)` (0x65a950).
    let find_key = i64::from(low_int(ref_key)).cast_unsigned();
    let Some(group) = tables.find(CLOSET_GROUP_LOADER_DEF, find_key) else {
        let raw_signed = ref_key.cast_signed();
        fail(
            dc,
            format_args!(
                "validate collecting, cannot find closet-group of {field_label}-{i}, collecting:{rec_id}, {field_label}-{i}:{raw_signed}"
            ),
        );
        *ok = false;
        return;
    };
    let group_id = group.i32_at(8);
    let group_sex = group.i8_at(0x20);
    let group_race = group.i8_at(0x21);
    if group_sex != 0 && group_race != 0 {
        let rec_sex = rec.i8_at(0x161);
        if rec_sex != group_sex {
            fail(
                dc,
                format_args!(
                    "validate collecting, equip-sex mismatch, collecting:{rec_id}, equip-sex:{rec_sex}, {field_label}-{i}, closet-group:{group_id}, equip-sex:{group_sex}"
                ),
            );
            *ok = false;
        }
        let rec_race = rec.i8_at(0x162);
        if rec_race != group_race {
            fail(
                dc,
                format_args!(
                    "validate collecting, equip-race mismatch, collecting:{rec_id}, equip-race:{rec_race}, {field_label}-{i}, closet-group:{group_id}, equip-race:{group_race}"
                ),
            );
            *ok = false;
        }
    } else {
        // BUG: 0x65a950: logs a failure when `equip_sex` or `equip_race` is 0 without clearing `ok`. Kept.
        fail(
            dc,
            format_args!(
                "validate collecting, closet-group has no equip-sex or equip-race, collecting:{rec_id}, collect-closet-{i}, closet-group:{group_id}"
            ),
        );
    }
    if group.u8_at(0x22) == 0 {
        fail(
            dc,
            format_args!(
                "validate collecting, check-equip-characteristics of closet-group is false, collecting:{rec_id}, collect-closet-{i}, closet-group:{group_id}"
            ),
        );
        *ok = false;
    }
}

/// PDB: `Data::validateCollecting` (GameDaemon 0x65a950).
///
/// Walks table 40 for closet collecting records (subtype 0 at +2). Checks contiguous `collect_closet[8]` (+0x20)
/// and `collect_skill_skin[4]` (+0xE0), checks closet group references in table 39 when `can_not_used` (+0x160)
/// is false, caps total collect entries at 8, and requires positive `reward_item_count` (+0x130) for each
/// `reward_item` (+0x100). Returns 0 or `0x200_0000`.
// ❓ The failure format strings of 0x65a950 are not in the lift cache; the lift wordings are kept.
pub fn validate_collecting(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(COLLECTING_LOADER_DEF) {
        if rec.i16_at(2) != 0 {
            continue;
        }
        let rec_id = rec.i32_at(8);
        let can_use = rec.u8_at(0x160) == 0;
        let mut collect_count = 0_i32;
        for i in 0..8_usize {
            let closet = rec.u64_at(0x20 + 8 * i);
            if closet != 0 {
                collect_count += 1;
                if i > 0 {
                    let prev = rec.u64_at(0x20 + 8 * (i - 1));
                    if prev == 0 {
                        fail(
                            dc,
                            format_args!(
                                "validate collecting, collect-closet-{i} is set but the previous one is empty, collecting:{rec_id}, collect-closet-{i}:0"
                            ),
                        );
                        ok = false;
                    }
                }
                if can_use {
                    check_collecting_closet_ref(dc, tables, &rec, i, closet, "collect-closet", &mut ok);
                }
            }
            if can_use {
                let replace = rec.u64_at(0x60 + 8 * i);
                if replace != 0 {
                    check_collecting_closet_ref(
                        dc,
                        tables,
                        &rec,
                        i,
                        replace,
                        "collect-closet-replace",
                        &mut ok,
                    );
                }
                let subreplace = rec.u64_at(0xA0 + 8 * i);
                if subreplace != 0 {
                    check_collecting_closet_ref(
                        dc,
                        tables,
                        &rec,
                        i,
                        subreplace,
                        "collect-closet-subreplace",
                        &mut ok,
                    );
                }
            }
        }
        for i in 0..4_usize {
            if rec.u64_at(0xE0 + 8 * i) != 0 {
                collect_count += 1;
                if i > 0 && rec.u64_at(0xE0 + 8 * (i - 1)) == 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate collecting, collect-skill-skin-{i} is set but the previous one is empty, collecting:{rec_id}, collect-skill-skin-{i}:0"
                        ),
                    );
                    ok = false;
                }
            }
        }
        if collect_count > 8 {
            fail(
                dc,
                format_args!("validate collecting, too many collect items, count:{collect_count}"),
            );
            ok = false;
        }
        for i in 0..6_usize {
            if rec.u64_at(0x100 + 8 * i) != 0 {
                let count = rec.i16_at(0x130 + 2 * i);
                if count <= 0 {
                    let nth = i + 1;
                    fail(
                        dc,
                        format_args!(
                            "validate collecting, invalid reward-item-count, collecting:{rec_id}, reward-item-{nth}, count:{count}"
                        ),
                    );
                    ok = false;
                }
            }
        }
    }
    if ok { 0 } else { 0x200_0000 }
}

/// Result of looking up a quest in [`validate_contents_reset`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentsResetQuestState {
    /// `QuestTable::GetQuest` returned null.
    NoQuest,
    /// `Quest::_questRecord` is null.
    NoRecord,
    /// Both quest and `_questRecord` exist.
    Valid,
}

/// PDB: `Data::validateContentsReset` (GameDaemon 0x65e190).
///
/// When `enable_contents_reset_system` (+0x7E1) is true, walks table 44 and validates `reset_target` (`table`
/// at +16, `key` at +24): table 167 checks `quest_state`, table 170 checks table 170, and any other table fails.
/// Returns 0 or `0x2_0000_0000_0000`.
// ❓ The format string for an invalid `reset_target.table` is not in the lift cache; the lift wording is kept.
pub fn validate_contents_reset(
    dc: &mut DebugChecker,
    tables: &RawTables,
    enable_contents_reset_system: bool,
    quest_state: &impl Fn(u16) -> ContentsResetQuestState,
) -> u64 {
    if !enable_contents_reset_system {
        return 0;
    }
    let mut ok = true;
    for (_, rec) in tables.snapshot(CONTENTS_RESET_LOADER_DEF) {
        let key = rec.i64_at(8);
        let target_table = rec.i16_at(16);
        let target_key = rec.u64_at(24);
        match target_table {
            167 => {
                let qid = low_word(target_key);
                let printed = qid.cast_signed();
                // BUG(fixed): 0x65e190: the original dereferences `quest->_questRecord` even when `quest` is null.
                // Fix: skip the record check on `NoQuest`, as the lift does. Client sees: no daemon crash.
                match quest_state(qid) {
                    ContentsResetQuestState::Valid => {}
                    ContentsResetQuestState::NoQuest => {
                        fail(
                            dc,
                            format_args!(
                                "failed to validate ContentsReset data, invalid Quest data. key:{key}, questId:{printed}"
                            ),
                        );
                        ok = false;
                    }
                    ContentsResetQuestState::NoRecord => {
                        fail(
                            dc,
                            format_args!(
                                "failed to validate ContentsReset data, quest record is null, key:{key}, questId:{printed}"
                            ),
                        );
                        ok = false;
                    }
                }
            }
            170 => {
                if tables.find(RAID_DUNGEON_LOADER_DEF, target_key).is_none() {
                    let raid = low_int(target_key);
                    fail(
                        dc,
                        format_args!(
                            "failed to validate ContentsReset data, invalid RaidDungeon record. key:{key}, raidDungeonId:{raid}"
                        ),
                    );
                    ok = false;
                }
            }
            _ => {
                fail(
                    dc,
                    format_args!(
                        "failed to validate ContentsReset data, invalid reset-target table. key:{key}, table:{target_table}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x2_0000_0000_0000 }
}

/// PDB: `Data::validateCostGroup` (GameDaemon 0x65f0d0).
///
/// Walks table 46. Checks each of the 8 item slots (`item` at +24, `item_amount` at +88): a zero item must not
/// have a positive amount, a non-zero item must not have a zero amount, and positive-amount items must not
/// duplicate an earlier slot. Returns 0 or `0x80_0000_0000_0000`.
pub fn validate_cost_group(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(COST_GROUP_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        for i in 0..8_usize {
            let item = rec.u64_at(24 + 8 * i);
            let amount = rec.i16_at(88 + 2 * i);
            let nth = i + 1;
            if item == 0 {
                if amount > 0 {
                    fail(
                        dc,
                        format_args!(
                            "validate cost-group, invalid item, data:{alias}, item-{nth} is null, but item-amount-{nth}={amount}."
                        ),
                    );
                    ok = false;
                }
            } else if amount == 0 {
                let item_id = low_int(item);
                let item_level = item.to_le_bytes()[4].cast_signed();
                fail(
                    dc,
                    format_args!(
                        "validate cost-group, invalid item, data:{alias}, item-{nth}={item_id}.{item_level}, but item-amount-{nth}=0."
                    ),
                );
                ok = false;
            } else if amount > 0 {
                for j in 0..i {
                    if item == rec.u64_at(24 + 8 * j) {
                        let first = j + 1;
                        // Keep original typo `dupilicate`.
                        fail(
                            dc,
                            format_args!(
                                "validate cost-group, dupilicate invalid item, data:{alias}, item-{first} and item-{nth}."
                            ),
                        );
                        ok = false;
                    }
                }
            }
        }
    }
    if ok { 0 } else { 0x80_0000_0000_0000 }
}

/// PDB: `Data::validateCraftCaseRecipe` (GameDaemon 0x656200).
///
/// Walks table 47 for active recipes (`use_state == 2` at +0x24). Validates the craft group in table 48 (+0x18),
/// union type (`1..=6`), sub-type (`1..=4`), duration (+0x20), required exp (+0x26), cost materials (+0x38,
/// condition +0xB8, amount +0xC0) and money (+0x30), craft exp rewards (+0xD2, +0xD8 against
/// `max_production_exp`), and reward items (+0xE0, min +0x108, max +0x11C, dist +0x130 in table 114). Writes
/// `cost_material_count` (+0xD0) and `reward_item_count` (+0x158). Logs a failure if no active recipe had a
/// group. Returns 0 or 512.
// ❓ The decompiler folded part of the grocery random-distribution check at 0x656200; the port follows the lift.
pub fn validate_craft_case_recipe(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    max_production_exp: i32,
) -> u64 {
    let mut ok = true;
    let mut found = false;
    for (key, mut rec) in tables.snapshot(CRAFT_CASE_RECIPE_LOADER_DEF) {
        if rec.i8_at(0x24) != 2 {
            continue;
        }
        let id = rec.i32_at(0x8);
        let Some(group) = tables
            .find(CRAFT_GROUP_RECIPE_LOADER_DEF, rec.u64_at(0x18))
            .cloned()
        else {
            dm_crash(
                dc,
                format_args!("[data], invalid craft group alias, craftCaseRecipeId:{id}"),
            );
            ok = false;
            continue;
        };
        let group_alias = wide_text(group.alias());
        let union_type = group.i8_at(0x18);
        if union_type <= 0 || union_type >= 15 {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid craft union type, craftCaseRecipeId:{id}, craftGroupRecipeAlias:{group_alias}"
                ),
            );
            ok = false;
        }
        let sub_type = group.i8_at(0x19);
        if sub_type <= 0 || sub_type >= 5 {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid craft union sub type, craftCaseRecipeId:{id}, craftGroupRecipeAlias:{group_alias}"
                ),
            );
            ok = false;
        }
        if union_type.wrapping_sub(7).cast_unsigned() <= 7 {
            dm_crash(
                dc,
                format_args!(
                    "[data], deprecated craft union type, craftCaseRecipeId:{id}, craftGroupRecipeAlias:{group_alias}, unionType:{union_type}"
                ),
            );
            ok = false;
        }
        let duration = rec.i32_at(0x20);
        if duration <= 0 {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid craft duration, craftCaseRecipeId:{id}, craftDuration:{duration}"
                ),
            );
            ok = false;
        }
        let case_exp = rec.i16_at(0x26);
        let group_exp = group.i16_at(0x1A);
        if case_exp < group_exp {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid required craft exp, group exp > case exp, craftCaseRecipeId:{id}, craftGroupRecipeAlias:{group_alias}, caseExp:{case_exp}, groupExp:{group_exp}"
                ),
            );
            ok = false;
        }
        let mut cost_count: i8 = 0;
        for i in 0..8_usize {
            let mat_table = rec.i16_at(0x38 + 16 * i);
            if mat_table == 0 {
                break;
            }
            let mat_amount = rec.i16_at(0xC0 + 2 * i);
            let mat_cond = rec.i8_at(0xB8 + i);
            if mat_table == 114 && mat_amount <= 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid normal cost material amount, , craftCaseRecipeId:{id}, costMaterialIndex:{i}, costMaterialAmount:{mat_amount}"
                    ),
                );
                ok = false;
            } else if mat_table == 112 && !(mat_cond > 0 && mat_cond < 49 && mat_amount > 0) {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid brand cost material data, craftCaseRecipeId:{id}, costMaterialIndex:{i}, costMaterialConditionType:{mat_cond}, costMaterialAmount:{mat_amount}"
                    ),
                );
                ok = false;
            }
            cost_count = cost_count.wrapping_add(1);
        }
        rec.set_i8_at(0xD0, cost_count);
        let cost_money = rec.i32_at(0x30);
        if cost_count == 0 && cost_money == 0 {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid cost data, craftCaseRecipeId:{id}, costMoney:{cost_money}, costMaterialCount:0"
                ),
            );
            ok = false;
        }
        let reward_exp = i32::from(rec.i16_at(0xD2));
        if reward_exp < 0 || max_production_exp < reward_exp {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid reward craft exp, craftCaseRecipeId:{id}, rewardCraftExp:{reward_exp}"
                ),
            );
            ok = false;
        }
        let bonus_exp = i32::from(rec.i16_at(0xD8));
        if bonus_exp < 0 || max_production_exp < bonus_exp {
            dm_crash(
                dc,
                format_args!(
                    "[data], invalid reward craft bonus exp, craftCaseRecipeId:{id}, rewardCraftExp:{bonus_exp}"
                ),
            );
            ok = false;
        }
        let mut reward_count: i8 = 0;
        for r in 0..5_usize {
            let item_key = rec.u64_at(0xE0 + 8 * r);
            let mn = rec.i32_at(0x108 + 4 * r);
            let mx = rec.i32_at(0x11C + 4 * r);
            let dist = if rec.u64_at(0x130 + 8 * r) != 0 {
                "true"
            } else {
                "false"
            };
            if r == 0 && !(item_key != 0 && mn > 0) {
                dm_crash(
                    dc,
                    format_args!("[data], must be exist first reward index, craftCaseRecipeId:{id}"),
                );
                ok = false;
                break;
            }
            if item_key == 0 {
                break;
            }
            let Some(item) = tables.find(ITEM_LOADER_DEF, item_key) else {
                dm_crash(
                    dc,
                    format_args!("[data], invalid reward data, craftCaseRecipeId:{id}, rewardItemIndex:{r}"),
                );
                ok = false;
                continue;
            };
            if item.i16_at(2) == 2 {
                let max_stack = i32::from(item.i16_at(2002));
                if mn < 0 || max_stack < mx || mn > mx || (mn < mx && rec.u64_at(0x130 + 8 * r) == 0) {
                    dm_crash(
                        dc,
                        format_args!(
                            "[data], invalid reward grocery data, craftCaseRecipeId:{id}, rewardItemIndex:{r}, min:{mn}, max:{mx}, isExistRandomDistribution:{dist}"
                        ),
                    );
                    ok = false;
                } else {
                    reward_count = reward_count.wrapping_add(1);
                }
            } else if mn != 1 || mx != 1 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], invalid reward data amount, craftCaseRecipeId:{id}, rewardItemIndex:{r}, min:{mn}, max:{mx}, isExistRandomDistribution:{dist}"
                    ),
                );
                ok = false;
            } else {
                reward_count = reward_count.wrapping_add(1);
            }
        }
        if reward_count == 0 {
            dm_crash(dc, format_args!("[data], nothing reward, craftCaseRecipeId:{id}"));
            ok = false;
        }
        rec.set_i8_at(0x158, reward_count);
        tables.put(CRAFT_CASE_RECIPE_LOADER_DEF, key, rec);
        found = true;
    }
    if !found {
        // PARITY: logs a data validation failure without clearing `ok` (0x656200).
        fail(
            dc,
            format_args!(
                "validate CraftCaseRecipe, not exist or empty file. please check [CraftCaseRecipeData.xml]"
            ),
        );
    }
    if ok { 0 } else { 512 }
}

/// Builds the 64-bit lookup key of `DefaultRatingScoreGroupRecord` (season in byte 0, group id in bytes 2..4).
fn rating_group_key(season_contents_type: i8, group_id: i16) -> u64 {
    u64::from(season_contents_type.cast_unsigned()) | (u64::from(group_id.cast_unsigned()) << 16)
}

/// PDB: `Data::validateDefaultRatingScoreGroup` (GameDaemon 0x655900).
///
/// Walks table 55. Checks `season_contents_type` (`1..=15` at +8) and `group_id` (`1..=10` at +10), requires
/// `min_rating_score == 0` (+16) for group 1 and a predecessor group for `group_id > 1`, rejects negative
/// scores (+16, +20, +24), and checks monotonicity against `group_id + 1`. Returns 0 or 64.
pub fn validate_default_rating_score_group(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(DEFAULT_RATING_SCORE_GROUP_LOADER_DEF) {
        let season = rec.i8_at(8);
        let group_id = rec.i16_at(10);
        let min_score = rec.i32_at(16);
        let max_score = rec.i32_at(20);
        let def_score = rec.i32_at(24);

        if !(1..=15).contains(&season) || !(1..=10).contains(&group_id) {
            fail(
                dc,
                format_args!(
                    "validate default-rating-score-group, season-contents-type or group-id is invalid, seasonContentsType:{season}, groupId:{group_id}"
                ),
            );
            ok = false;
        }
        if group_id == 1 {
            if min_score != 0 {
                fail(
                    dc,
                    format_args!(
                        "validate default-rating-score-group, min-rating-score must be 0 when group-id is 1, seasonContentsType:{season}, groupId:1, minRatingScore:{min_score}"
                    ),
                );
                ok = false;
            }
        } else if group_id > 1 {
            let prev_id = group_id.wrapping_sub(1);
            if tables
                .find(
                    DEFAULT_RATING_SCORE_GROUP_LOADER_DEF,
                    rating_group_key(season, prev_id),
                )
                .is_none()
            {
                fail(
                    dc,
                    format_args!(
                        "validate default-rating-score-group, group-id is missing, seasonContentsType:{season}, missingGroupId:{prev_id}"
                    ),
                );
                ok = false;
            }
        }
        if min_score < 0 || max_score < 0 || def_score < 0 {
            fail(
                dc,
                format_args!(
                    "validate default-rating-score-group, rating scores cannot be negative, seasonContentsType:{season}, groupId:{group_id}, minRatingScore:{min_score}, maxRatingScore:{max_score}, defaultRatingScore:{def_score}"
                ),
            );
            ok = false;
        }
        let next_key = rating_group_key(season, group_id.wrapping_add(1));
        if let Some(next) = tables.find(DEFAULT_RATING_SCORE_GROUP_LOADER_DEF, next_key) {
            let next_group = next.i16_at(10);
            let next_min = next.i32_at(16);
            let next_def = next.i32_at(24);
            if min_score >= next_min {
                fail(
                    dc,
                    format_args!(
                        "validate default-rating-score-group, record with greater group-id must have greater min-rating-score, seasonContentsType:{season}, firstGroupId:{group_id}, firstMinRatingScore:{min_score}, secondGroupId:{next_group}, secondMinRatingScore:{next_min}"
                    ),
                );
                ok = false;
            }
            if def_score > next_def {
                fail(
                    dc,
                    format_args!(
                        "validate default-rating-score-group, record with greater group-id must have greater or equal default-rating-score, seasonContentsType:{season}, firstGroupId:{group_id}, firstDefaultRatingScore:{def_score}, secondGroupId:{next_group}, secondDefaultRatingScore:{next_def}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_manager_weekly::FixedOffsetClock;

    #[test]
    fn validate_bot_scoring_condition_all_type_ranges() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let cond = |ty: i8, dur: i32, vals: [i32; 3], scores: [i32; 3]| {
            let mut r = RawRecord::zeroed(64);
            r.set_i8_at(8, ty);
            r.set_i32_at(20, dur);
            for (i, v) in vals.into_iter().enumerate() {
                r.set_i32_at(24 + 4 * i, v);
            }
            for (i, s) in scores.into_iter().enumerate() {
                r.set_i32_at(36 + 4 * i, s);
            }
            r
        };
        t.insert(
            BOT_SCORING_CONDITION_LOADER_DEF,
            [
                (1_u64, cond(0, 0, [5, 0, 0], [10, 0, 0])),
                (2, cond(2, 60, [1, 2, 3], [5, 0, 0])),
                (3, cond(6, 0, [0, 0, 0], [5, 0, 0])),
            ]
            .into(),
        );
        assert_eq!(validate_bot_scoring_condition(&mut dc, &t), 0);

        t.insert(
            BOT_SCORING_CONDITION_LOADER_DEF,
            [
                (1_u64, cond(-1, 0, [0; 3], [0; 3])),
                (2, cond(8, 0, [0; 3], [0; 3])),
                (3, cond(0, 5, [0; 3], [0; 3])),
                (4, cond(1, 0, [5, 3, -8], [0; 3])),
                (5, cond(5, 5, [0; 3], [0; 3])),
            ]
            .into(),
        );
        assert_eq!(validate_bot_scoring_condition(&mut dc, &t), 4);
        assert_eq!(dc.data_validation_failure_count, 10);
    }

    #[test]
    fn validate_bot_scoring_level_ok_and_failures() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let lvl = |level: i8, score: i32, red: i16| {
            let mut r = RawRecord::zeroed(56);
            r.set_i8_at(8, level);
            r.set_i32_at(16, score);
            for off in [34_usize, 36, 38, 40, 42, 44] {
                r.set_i16_at(off, red);
            }
            r
        };
        t.insert(
            BOT_SCORING_LEVEL_LOADER_DEF,
            (1_i8..=5)
                .map(|l| (u64::from(l.cast_unsigned()), lvl(l, i32::from(l) * 100, 50)))
                .collect(),
        );
        assert_eq!(validate_bot_scoring_level(&mut dc, &t), 0);

        // Level 0, level 6 (safe no OOB), bad reduce (0), and missing/non-ascending checkScore.
        t.insert(
            BOT_SCORING_LEVEL_LOADER_DEF,
            [(1_u64, lvl(0, 10, 50)), (2, lvl(6, 10, 0))].into(),
        );
        assert_eq!(validate_bot_scoring_level(&mut dc, &t), 8);
        assert_eq!(dc.data_validation_failure_count, 8);
    }

    #[test]
    fn validate_challenge_list_daily_weekly_and_failures() {
        let clock = FixedOffsetClock { offset_secs: 0 };
        let rules = ChallengeWeekResetRules {
            quest_weekly_reset_day_of_week: 3,
            quest_weekly_reset_time: 6,
        };
        let wed_06 = 6 * 86_400 + 6 * 3600;
        let mut dc = DebugChecker::default();
        let mut state = WeeklyTimeState::default();
        let mut t = RawTables::default();
        t.insert(NPC_LOADER_DEF, [(100_u64, RawRecord::zeroed(16))].into());
        t.insert(
            CHALLENGE_LIST_REWARD_LOADER_DEF,
            [(200_u64, RawRecord::zeroed(16))].into(),
        );

        let mut day1 = RawRecord::zeroed(720);
        day1.set_i16_at(2, 0);
        day1.set_i8_at(8, 1);
        day1.set_u64_at(24, 10);
        day1.set_u64_at(368, 100);
        day1.set_i8_at(346, 2);
        day1.set_i8_at(529, 2);
        day1.set_u64_at(552, 200);

        let mut week8 = RawRecord::zeroed(720);
        week8.set_i16_at(2, 1);
        week8.set_i8_at(8, 8);
        week8.set_u64_at(184, 20);
        week8.set_i64_at(712, wed_06);

        t.insert(CHALLENGE_LIST_LOADER_DEF, [(1_u64, day1), (8, week8)].into());
        let quest_fn = |qid: u16| match qid {
            10 => Some(ChallengeQuestInfo {
                reset_type: 1,
                has_mission_step: true,
                cases: vec![Some(ChallengeQuestCaseInfo {
                    case_category: 0,
                    case_subtype: 0,
                    basic_flag: 1,
                })],
            }),
            20 => Some(ChallengeQuestInfo {
                reset_type: 2,
                has_mission_step: true,
                cases: vec![Some(ChallengeQuestCaseInfo {
                    case_category: 0,
                    case_subtype: 2,
                    basic_flag: 0,
                })],
            }),
            _ => None,
        };
        assert_eq!(
            validate_challenge_list(&mut dc, &mut state, &t, &clock, rules, &quest_fn),
            0
        );
        assert_eq!(state.challenge_list_week_count, 1);
        assert_eq!(state.challenge_list_week_start_date_time, wed_06);

        // Failure cases: empty quests, bad dayofweek, week 9 missing prev week 8, reward > 20 (OOB guarded).
        let mut bad = RawRecord::zeroed(720);
        bad.set_i16_at(2, 1);
        bad.set_i8_at(8, 9);
        bad.set_i8_at(529, 25);
        t.insert(CHALLENGE_LIST_LOADER_DEF, [(9_u64, bad)].into());
        assert_eq!(
            validate_challenge_list(&mut dc, &mut state, &t, &clock, rules, &quest_fn),
            0x400_0000_0000_0000
        );
    }

    #[test]
    fn validate_challenge_party_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut good = RawRecord::zeroed(430).with_alias("cp");
        good.set_i32_at(328, 10);
        good.set_i32_at(360, 20);
        good.set_i32_at(392, 30);
        t.insert(CHALLENGE_PARTY_LOADER_DEF, [(1_u64, good)].into());
        assert_eq!(validate_challenge_party(&mut dc, &t), 0);

        let mut bad = RawRecord::zeroed(430).with_alias("cp");
        bad.set_i32_at(328, 0);
        bad.set_i32_at(360, 20);
        bad.set_i32_at(392, 10);
        t.insert(CHALLENGE_PARTY_LOADER_DEF, [(1_u64, bad)].into());
        assert_eq!(validate_challenge_party(&mut dc, &t), 0x4_0000);
        assert_eq!(dc.data_validation_failure_count, 2);
    }

    #[test]
    fn validate_closet_group_and_collecting_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut charge_item = RawRecord::zeroed(2500).with_alias("ci");
        charge_item.set_i16_at(2, 2);
        let mut paid_weapon = RawRecord::zeroed(2500).with_alias("pw");
        paid_weapon.set_i16_at(2, 0);
        paid_weapon.set_i32_at(2424, 5);
        t.insert(ITEM_LOADER_DEF, [(10_u64, charge_item), (11, paid_weapon)].into());

        let mut cg = RawRecord::zeroed(0x28);
        cg.set_i32_at(8, 5);
        cg.set_u64_at(16, 10);
        cg.set_u64_at(24, 11);
        cg.set_i8_at(0x20, 1);
        cg.set_i8_at(0x21, 2);
        cg.set_u8_at(0x22, 1);
        t.insert(CLOSET_GROUP_LOADER_DEF, [(5_u64, cg)].into());
        assert_eq!(validate_closet_group(&mut dc, &t), 0);

        let mut col = RawRecord::zeroed(0x168);
        col.set_i32_at(8, 1);
        col.set_u64_at(0x20, 5);
        col.set_u64_at(0x100, 10);
        col.set_i16_at(0x130, 1);
        col.set_i8_at(0x161, 1);
        col.set_i8_at(0x162, 2);
        t.insert(COLLECTING_LOADER_DEF, [(1_u64, col)].into());
        assert_eq!(validate_collecting(&mut dc, &t), 0);

        // Failure branches in both validators.
        let mut cg_bad = RawRecord::zeroed(0x28);
        cg_bad.set_i32_at(8, 9);
        cg_bad.set_u64_at(16, 10);
        cg_bad.set_u64_at(24, 11); // mismatch closet_group_id (9 != 5)
        let mut cg_half = RawRecord::zeroed(0x28);
        cg_half.set_u64_at(24, 11); // charge == 0, paid != 0
        t.insert(CLOSET_GROUP_LOADER_DEF, [(9_u64, cg_bad), (10, cg_half)].into());
        assert_eq!(validate_closet_group(&mut dc, &t), 0x400_0000_0000);

        let mut col_bad = RawRecord::zeroed(0x168);
        col_bad.set_u64_at(0x28, 99); // slot 1 with slot 0 empty + missing group 99
        col_bad.set_u64_at(0x100, 10); // reward count 0
        t.insert(COLLECTING_LOADER_DEF, [(1_u64, col_bad)].into());
        assert_eq!(validate_collecting(&mut dc, &t), 0x200_0000);
    }

    #[test]
    fn validate_contents_reset_and_cost_group_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        assert_eq!(
            validate_contents_reset(&mut dc, &t, false, &|_| ContentsResetQuestState::NoQuest),
            0
        );
        t.insert(RAID_DUNGEON_LOADER_DEF, [(7_u64, RawRecord::zeroed(16))].into());
        let reset = |tbl: i16, k: u64| {
            let mut r = RawRecord::zeroed(0x50);
            r.set_i16_at(16, tbl);
            r.set_u64_at(24, k);
            r
        };
        t.insert(
            CONTENTS_RESET_LOADER_DEF,
            [(1_u64, reset(167, 1)), (2, reset(170, 7))].into(),
        );
        assert_eq!(
            validate_contents_reset(&mut dc, &t, true, &|_| ContentsResetQuestState::Valid),
            0
        );
        t.insert(
            CONTENTS_RESET_LOADER_DEF,
            [
                (1_u64, reset(167, 1)),
                (2, reset(167, 2)),
                (3, reset(170, 99)),
                (4, reset(5, 1)),
            ]
            .into(),
        );
        assert_eq!(
            validate_contents_reset(&mut dc, &t, true, &|q| if q == 1 {
                ContentsResetQuestState::NoQuest
            } else {
                ContentsResetQuestState::NoRecord
            }),
            0x2_0000_0000_0000
        );

        let mut ok_cost = RawRecord::zeroed(0x70).with_alias("cg");
        ok_cost.set_u64_at(24, 10);
        ok_cost.set_i16_at(88, 2);
        t.insert(COST_GROUP_LOADER_DEF, [(1_u64, ok_cost)].into());
        assert_eq!(validate_cost_group(&mut dc, &t), 0);

        let mut bad_cost = RawRecord::zeroed(0x70).with_alias("cg");
        bad_cost.set_i16_at(88, 1); // null item, amount > 0
        bad_cost.set_u64_at(32, 10); // item, amount == 0
        bad_cost.set_u64_at(40, 20);
        bad_cost.set_i16_at(92, 1);
        bad_cost.set_u64_at(48, 20); // duplicate item 20
        bad_cost.set_i16_at(94, 1);
        t.insert(COST_GROUP_LOADER_DEF, [(1_u64, bad_cost)].into());
        assert_eq!(validate_cost_group(&mut dc, &t), 0x80_0000_0000_0000);
    }

    #[test]
    fn validate_craft_case_recipe_and_default_rating_score_group_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        // Empty craft recipe logs failure but returns 0 (parity).
        assert_eq!(validate_craft_case_recipe(&mut dc, &mut t, 100), 0);
        assert_eq!(dc.data_validation_failure_count, 1);

        let mut grp = RawRecord::zeroed(0x28).with_alias("grp");
        grp.set_i8_at(0x18, 2);
        grp.set_i8_at(0x19, 1);
        grp.set_i16_at(0x1A, 10);
        t.insert(CRAFT_GROUP_RECIPE_LOADER_DEF, [(1_u64, grp)].into());
        let mut groc = RawRecord::zeroed(2010);
        groc.set_i16_at(2, 2);
        groc.set_i16_at(2002, 10);
        t.insert(ITEM_LOADER_DEF, [(50_u64, groc)].into());

        let mut rec = RawRecord::zeroed(0x160);
        rec.set_i32_at(0x8, 1);
        rec.set_u64_at(0x18, 1);
        rec.set_i32_at(0x20, 1000);
        rec.set_i8_at(0x24, 2);
        rec.set_i16_at(0x26, 10);
        rec.set_i16_at(0x38, 114);
        rec.set_i16_at(0xC0, 2);
        rec.set_i16_at(0xD2, 50);
        rec.set_i16_at(0xD8, 50);
        rec.set_u64_at(0xE0, 50);
        rec.set_i32_at(0x108, 3);
        rec.set_i32_at(0x11C, 3);
        t.insert(CRAFT_CASE_RECIPE_LOADER_DEF, [(1_u64, rec)].into());
        assert_eq!(validate_craft_case_recipe(&mut dc, &mut t, 100), 0);
        let saved = t
            .find(CRAFT_CASE_RECIPE_LOADER_DEF, 1)
            .cloned()
            .unwrap_or_default();
        assert_eq!((saved.i8_at(0xD0), saved.i8_at(0x158)), (1, 1));

        // Bad craft case recipe -> 512.
        let mut bad_rec = RawRecord::zeroed(0x160);
        bad_rec.set_i8_at(0x24, 2);
        t.insert(CRAFT_CASE_RECIPE_LOADER_DEF, [(1_u64, bad_rec)].into());
        assert_eq!(validate_craft_case_recipe(&mut dc, &mut t, 100), 512);

        // DefaultRatingScoreGroup: valid 2-group chain, then invalid chain.
        let rating = |season: i8, gid: i16, mn: i32, mx: i32, def: i32| {
            let mut r = RawRecord::zeroed(0x20);
            r.set_i8_at(8, season);
            r.set_i16_at(10, gid);
            r.set_i32_at(16, mn);
            r.set_i32_at(20, mx);
            r.set_i32_at(24, def);
            (rating_group_key(season, gid), r)
        };
        t.insert(
            DEFAULT_RATING_SCORE_GROUP_LOADER_DEF,
            [rating(1, 1, 0, 999, 1000), rating(1, 2, 1000, 2000, 1200)].into(),
        );
        assert_eq!(validate_default_rating_score_group(&mut dc, &t), 0);
        t.insert(
            DEFAULT_RATING_SCORE_GROUP_LOADER_DEF,
            [
                rating(1, 1, 50, -1, 1500),
                rating(1, 2, 10, 100, 1200),
                rating(1, 4, 200, 300, 1300),
            ]
            .into(),
        );
        assert_eq!(validate_default_rating_score_group(&mut dc, &t), 64);
    }
}
