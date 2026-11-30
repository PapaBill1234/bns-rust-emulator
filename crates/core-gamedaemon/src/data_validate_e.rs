//! `DataManager.cpp` of card gd-11 (lift files `datamanager_cpp_2.cpp` and `datamanager_cpp_3.cpp`):
//! `Data::validate*` functions for jumping quest and teleport, mentoring, mileage plan, party match, PC, public
//! raid and event, random store, and simple field.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_jumping::QuestView;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_manager_weekly::{WeeklyTimeState, add_arena_daemon_persistent_zone};
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::geo_world::GeoWorld;

/// The loader index of the faction table.
const FACTION_LOADER_DEF: usize = 83;
/// The loader index of the grade benefits table.
const GRADE_BENEFITS_LOADER_DEF: usize = 97;
/// The loader index of the jumping quest table.
const JUMPING_QUEST_LOADER_DEF: usize = 137;
/// The loader index of the jumping teleport table.
const JUMPING_TELEPORT_LOADER_DEF: usize = 139;
/// The loader index of the mentoring table.
const MENTORING_LOADER_DEF: usize = 146;
/// The loader index of the mileage plan table.
const MILEAGE_PLAN_LOADER_DEF: usize = 148;
/// The loader index of the party match table.
const PARTY_MATCH_LOADER_DEF: usize = 158;
/// The loader index of the PC table.
const PC_LOADER_DEF: usize = 160;
/// The loader index of the PC skill3 table.
const PC_SKILL3_LOADER_DEF: usize = 163;
/// The loader index of the public raid table.
const PUBLIC_RAID_LOADER_DEF: usize = 165;
/// The loader index of the public raid event table.
const PUBLIC_RAID_EVENT_LOADER_DEF: usize = 166;
/// The loader index of the random store table.
const RANDOM_STORE_LOADER_DEF: usize = 172;
/// The loader index of the random store prob group table.
const RANDOM_STORE_PROB_GROUP_LOADER_DEF: usize = 176;
/// The loader index of the simple field table.
const SIMPLE_FIELD_LOADER_DEF: usize = 187;
/// The loader index of the teleport table.
const TELEPORT_LOADER_DEF: usize = 230;
/// The loader index of the zone PC spawn table (used at `_loaderDefs[258]` by `validateSimpleField`).
const ZONE_PC_SPAWN_LOADER_DEF: usize = 258;
/// The loader index of the zone rule table.
const ZONE_RULE_LOADER_DEF: usize = 260;

/// PDB: `Data::RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES` (GameDaemon rva 0xe9ace0).
// ❓ The PDB strings are not lifted; these 3 names match `datamanager_cpp_2.cpp`.
pub const RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES: [&str; 3] = ["NONE", "RANDOMSTORE_1", "RANDOMSTORE_2"];

/// Unpacks a packed item key (`id` in low 32 bits, signed `level` in byte 4).
fn unpack_item_key(packed: u64) -> (i32, i8) {
    let b = packed.to_le_bytes();
    let id = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let level = i8::from_le_bytes([b[4]]);
    (id, level)
}

/// Seams for [`validate_jumping_quest`] and [`validate_jumping_teleport`].
// ❓ `Data::JumpingCharacterData::addJumpingQuest` (0x617500) and `addJumpingTeleport` (0x617630) are `LIFT_STUB`
// in `bns-lift`, and `CreatureProperty::JOB_NAMES` is empty in the lift.
pub trait JumpingQuestTeleportSeams {
    /// PDB: `QuestTableImpl::GetQuest` (GameDaemon 0x6f86a0).
    fn get_quest(&self, quest_id: u16) -> Option<QuestView>;

    /// PDB: `CreatureProperty::JOB_NAMES`.
    // BUG(fixed): 0x654530 / 0x654760: the C++ indexes `JOB_NAMES[rec[8]]` with a signed byte and no range check.
    // Fix: delegate to the seam. Client sees: no daemon crash on invalid XML.
    fn job_name(&self, job: i8) -> String;

    /// PDB: `Data::JumpingCharacterData::addJumpingQuest` (GameDaemon 0x617500).
    fn add_jumping_quest(&mut self, job: i8, quest_id: i16) -> bool;

    /// PDB: `Data::JumpingCharacterData::addJumpingTeleport` (GameDaemon 0x617630).
    fn add_jumping_teleport(&mut self, job: i8, teleport_id: i16) -> bool;
}

/// PDB: `Data::validateJumpingQuest` (GameDaemon 0x654530).
///
/// Walks table 137 (`job` at +8, `quest_id` at +10). Requires an existing, non-retired quest whose acquisition job
/// condition list (if non-empty) includes `job`, then registers `(job, quest_id)` via `seams`. Returns 0 or 2.
pub fn validate_jumping_quest(
    dc: &mut DebugChecker,
    tables: &RawTables,
    seams: &mut impl JumpingQuestTeleportSeams,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(JUMPING_QUEST_LOADER_DEF) {
        let job = rec.i8_at(8);
        let qid_u16 = rec.u16_at(10);
        let qid_i16 = rec.i16_at(10);
        let Some(quest) = seams.get_quest(qid_u16) else {
            let jname = seams.job_name(job);
            fail(
                dc,
                format_args!(
                    "[data], validateJumpingQuest; cannot found quest, job:{jname}, questId:{qid_i16}"
                ),
            );
            ok = false;
            continue;
        };
        if quest.retired {
            let jname = seams.job_name(job);
            fail(
                dc,
                format_args!(
                    "[data], validateJumpingQuest; retired quest cannot set, job:{jname}, questId:{qid_i16}"
                ),
            );
            ok = false;
        }
        if let Some(conds) = quest.acquisition_job_conditions
            && conds[0] > 0
        {
            let matched = conds.into_iter().take_while(|&c| c > 0).any(|c| c == job);
            if !matched {
                let jname = seams.job_name(job);
                fail(
                    dc,
                    format_args!(
                        "[data], validateJumpingQuest; invalid quest acquisition job condition, job:{jname}, questId:{qid_i16}"
                    ),
                );
                ok = false;
            }
        }
        if !seams.add_jumping_quest(job, qid_i16) {
            ok = false;
        }
    }
    if ok { 0 } else { 2 }
}

/// PDB: `Data::validateJumpingTeleport` (GameDaemon 0x654760).
///
/// Walks table 139 (`job` at +8, `teleport_id` at +10). Requires a non-retired (+24 == 0) teleport record in
/// table 230 and registers `(job, teleport_id)` via `seams`. Returns 0 or 4.
pub fn validate_jumping_teleport(
    dc: &mut DebugChecker,
    tables: &RawTables,
    seams: &mut impl JumpingQuestTeleportSeams,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(JUMPING_TELEPORT_LOADER_DEF) {
        let job = rec.i8_at(8);
        let teleport_id = rec.i16_at(10);
        let tele_key = i64::from(teleport_id).cast_unsigned();
        let Some(tele) = tables.find(TELEPORT_LOADER_DEF, tele_key) else {
            let jname = seams.job_name(job);
            fail(
                dc,
                format_args!(
                    "[data], validateJumpingTeleport; cannot found teleport data, job:{jname}, teleportId:{teleport_id}"
                ),
            );
            ok = false;
            continue;
        };
        if tele.i8_at(24) != 0 {
            let jname = seams.job_name(job);
            fail(
                dc,
                format_args!(
                    "[data], validateJumpingTeleport; retired teleport cannot set, job:{jname}, teleportId:{teleport_id}"
                ),
            );
            ok = false;
        }
        if !seams.add_jumping_teleport(job, teleport_id) {
            ok = false;
        }
    }
    if ok { 0 } else { 4 }
}

/// PDB: `Data::validateMentoring` (GameDaemon 0x65a5b0).
///
/// Walks table 146. Every enabled record (+24 != 0) must have `version == mentoring_last_version` (+8), and at
/// most one record may be enabled. Returns 0 or `0x10_0000`.
pub fn validate_mentoring(dc: &mut DebugChecker, tables: &RawTables, mentoring_last_version: i16) -> u64 {
    let mut ok = true;
    let mut enable_count = 0_i32;
    for (_, rec) in tables.snapshot(MENTORING_LOADER_DEF) {
        if rec.u8_at(24) == 1 {
            enable_count += 1;
            let version = rec.i16_at(8);
            if version != mentoring_last_version {
                dm_crash(
                    dc,
                    format_args!(
                        "[datamanager], validate Mentoring; enable mentoring version is not the lastest version, version:{version}"
                    ),
                );
                ok = false;
            }
        }
    }
    if enable_count > 1 {
        dm_crash(
            dc,
            format_args!(
                "[datamanager], validate Mentoring; mentoring have to have only one enable data, enable count:{enable_count}"
            ),
        );
        ok = false;
    }
    if ok { 0 } else { 0x10_0000 }
}

/// PDB: `Data::validateMileagePlan` (GameDaemon 0x6533c0).
///
/// Walks usable (+16 != 0) records of table 148. Validates `gemstone` (+24, amount +32 > 0) and `abrasive` (+40)
/// as grocery (+2 == 2) items in table 114, `base_mileage != 0` (+52), and `bonus_mileage_scale` (+60 <= 1 or a
/// multiple of 10). Logs a crash summary on any failure. Returns 0 or `0x800_0000_0000_0000`.
pub fn validate_mileage_plan(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(MILEAGE_PLAN_LOADER_DEF) {
        if rec.u8_at(16) == 0 {
            continue;
        }
        let plan_id = rec.i16_at(8);
        let gem = rec.u64_at(24);
        let abr = rec.u64_at(40);
        if gem == 0 {
            fail(
                dc,
                format_args!(
                    "[data], invalid gemstone, mileagePlanId:{plan_id}, gemstoneId:0, gemstoneLevel:0"
                ),
            );
            ok = false;
        } else {
            let (gid, glvl) = unpack_item_key(gem);
            match tables.find(ITEM_LOADER_DEF, gem) {
                None => {
                    fail(
                        dc,
                        format_args!(
                            "[data], not found gemstone, mileagePlanId:{plan_id}, gemstoneId:{gid}, gemstoneLevel:{glvl}"
                        ),
                    );
                    ok = false;
                }
                Some(item) if item.i16_at(2) != 2 => {
                    fail(
                        dc,
                        format_args!(
                            "[data], invalid gemstone item type, mileagePlanId:{plan_id}, gemstoneId:{gid}, gemstoneLevel:{glvl}"
                        ),
                    );
                    ok = false;
                }
                Some(_) => {}
            }
            let gem_amount = rec.i16_at(32);
            if gem_amount <= 0 {
                fail(
                    dc,
                    format_args!(
                        "[data], invalid gemstone amount, mileagePlanId:{plan_id}, gemstoneId:{gid}, gemstoneLevel:{glvl}, amount:{gem_amount}"
                    ),
                );
                ok = false;
            }
        }
        if abr != 0 {
            let (aid, alvl) = unpack_item_key(abr);
            match tables.find(ITEM_LOADER_DEF, abr) {
                None => {
                    fail(
                        dc,
                        format_args!(
                            "[data], not found abrasive, mileagePlanId:{plan_id}, abrasiveId:{aid}, abrasiveLevel:{alvl}"
                        ),
                    );
                    ok = false;
                }
                Some(item) if item.i16_at(2) != 2 => {
                    fail(
                        dc,
                        format_args!(
                            "[data], invalid abrasive item type, mileagePlanId:{plan_id}, abrasiveId:{aid}, abrasiveLevel:{alvl}"
                        ),
                    );
                    ok = false;
                }
                Some(_) => {}
            }
        } else {
            fail(
                dc,
                format_args!(
                    "[data], invalid abrasive, mileagePlanId:{plan_id}, abrasiveId:0, abrasiveLevel:0"
                ),
            );
            ok = false;
        }
        if rec.i32_at(52) == 0 {
            fail(
                dc,
                format_args!("[data], base mileage is zero, mileagePlanId:{plan_id}"),
            );
            ok = false;
        }
        let scale = rec.i16_at(60);
        if scale > 1 && scale % 10 != 0 {
            fail(
                dc,
                format_args!("[data], invalid bonus mileage scale, mileagePlanId:{plan_id}"),
            );
            ok = false;
        }
    }
    if !ok {
        dm_crash(dc, format_args!("[data], invalid mileage plan data,"));
    }
    if ok { 0 } else { 0x800_0000_0000_0000 }
}

/// PDB: `Data::validatePartyMatch` (GameDaemon 0x651380).
///
/// Walks table 158. Any non-zero `main_faction` (+24) must exist in table 83 with `category == 1` (+32). Returns 0
/// or `0x40_0000_0000_0000`.
pub fn validate_party_match(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(PARTY_MATCH_LOADER_DEF) {
        let faction_key = rec.u64_at(24);
        if faction_key == 0 {
            continue;
        }
        if tables
            .find(FACTION_LOADER_DEF, faction_key)
            .is_none_or(|f| f.u8_at(32) != 1)
        {
            ok = false;
            fail(
                dc,
                format_args!(
                    "validate partymatch, invalid main faction, partymatch:{}, faction:{}",
                    wide_text(rec.alias()),
                    low_int(faction_key)
                ),
            );
        }
    }
    if ok { 0 } else { 0x40_0000_0000_0000 }
}

/// PDB: `Data::validatePc` (GameDaemon 0x65b480).
///
/// Walks table 160. For each of the 10 `pc_job_style_skill3` keys (+688) that finds a record in table 163,
/// requires `job_style` (+24) to equal the slot index `0..10`. Returns 0 or `0x2_0000_0000`.
// ❓ `CreatureProperty::RACE_NAMES` and `CreatureProperty::JOB_NAMES` are empty in the lift; closures are passed.
pub fn validate_pc(
    dc: &mut DebugChecker,
    tables: &RawTables,
    race_name: &impl Fn(i8) -> String,
    job_name: &impl Fn(i8) -> String,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(PC_LOADER_DEF) {
        let race = rec.i8_at(8);
        let job = rec.i8_at(9);
        let level = rec.i8_at(10);
        let contents_type = rec.i8_at(11);
        for i in 0..10_usize {
            let Some(pc_skill3) = tables.find(PC_SKILL3_LOADER_DEF, rec.u64_at(688 + 8 * i)) else {
                continue;
            };
            let js = pc_skill3.i8_at(24);
            let i_u32 = u32::try_from(i).unwrap_or(0);
            if i32::from(js).cast_unsigned() != i_u32 {
                let nth = i + 1;
                let rn = race_name(race);
                let jn = job_name(job);
                fail(
                    dc,
                    format_args!(
                        "validate pc, mismatch pc-job-style-skill3-{nth}, race:{rn}, job:{jn}, level:{level}, contents-type:{contents_type}, pcSkill3 job-style:{js}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x2_0000_0000 }
}

/// Config flags read by [`validate_public_raid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PublicRaidRules {
    /// PDB: `ContentsRuleConfig::_arenaPublicRaidEnable` (+0x2E4).
    pub arena_public_raid_enable: bool,
    /// PDB: `GamedConfig::_arenaEnabled` (+0xED).
    pub arena_enabled: bool,
    /// PDB: `GamedConfig::_arenaId` (+0xF8).
    pub arena_id: i32,
}

/// PDB: `Data::validatePublicRaid` (GameDaemon 0x657010).
///
/// When `rules.arena_public_raid_enable` is true, validates table 165 against zone table 247 and zone-rule table
/// 260, and registers subtype-2 zones with [`add_arena_daemon_persistent_zone`]. Returns 0 or `0x4000`.
// ❓ Two zone-type crash format strings (`aDataCrashPubli`, `aDataCrashPubli_4`) are not in the lift cache; the
// lift wordings are kept.
pub fn validate_public_raid(
    dc: &mut DebugChecker,
    weekly_state: &mut WeeklyTimeState,
    tables: &RawTables,
    rules: PublicRaidRules,
) -> u64 {
    if !rules.arena_public_raid_enable {
        return 0;
    }
    let mut ok = true;
    let mut round_bit_0 = 0_u64;
    for (_, rec) in tables.snapshot(PUBLIC_RAID_LOADER_DEF) {
        let r_type = rec.i16_at(2);
        let id = rec.i32_at(8);
        let alias = wide_text(rec.alias());
        let zone_key = rec.u64_at(24);
        let max_pc = rec.i8_at(32);
        let round = rec.i8_at(34);
        let weekly_time = rec.u64_at(72);
        let entrance_key = rec.u64_at(112);
        let mut skip = false;

        if r_type != 0 {
            if round != 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[public-raid], validatePublicRaid; invalid round_id, public-raid:{alias}, round-id:{round}"
                    ),
                );
                ok = false;
            }
        } else {
            if round <= 0 {
                dm_crash(
                    dc,
                    format_args!("[public-raid], validatePublicRaid; invalid round_id, public-raid:{alias}"),
                );
                ok = false;
            }
            let shift = u32::from_le_bytes((i32::from(round) - 1).to_le_bytes());
            let bit = 1_u64.wrapping_shl(shift);
            if (bit & round_bit_0) != 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[public-raid], validatePublicRaid; duplicate round_id, public-raid:{alias}"
                    ),
                );
                ok = false;
            }
            round_bit_0 |= bit;
            if rec.i8_at(176) != 0 {
                let f0 = f32::from_bits(rec.u32_at(180));
                let f1 = f32::from_bits(rec.u32_at(184));
                let f2 = f32::from_bits(rec.u32_at(188));
                let s0 = rec.i16_at(192);
                let s1 = rec.i16_at(194);
                let s2 = rec.i16_at(196);
                if f0 == 0.0 || f1 == 0.0 || f2 == 0.0 || s0 == 0 || s1 == 0 || s2 == 0 {
                    dm_crash(
                        dc,
                        format_args!(
                            "[public-raid], validatePublicRaid; public-raid-1 data is not properly set, dataId:{id}"
                        ),
                    );
                    ok = false;
                }
            }
        }

        if r_type == 1 && max_pc > 40 {
            // BUG: 0x657010: passes `(alias, round, type, maxPcCount, 40)` to 4 format specifiers. Kept.
            dm_crash(
                dc,
                format_args!(
                    "[public-raid], validatePublicRaid; battle royal field's max_pc_count is over max, public-raid:{alias}, subtype:{round}, max_pc_count:{r_type}, max:{max_pc}"
                ),
            );
            ok = false;
        }

        if weekly_time == 0 {
            dm_crash(
                dc,
                format_args!(
                    "[public-raid], validatePublicRaid; required_available_weekly_time empty, public-raid:{alias}"
                ),
            );
            ok = false;
        }

        let zone = tables.find(ZONE_LOADER_DEF, zone_key);
        if zone.is_none() {
            dm_crash(
                dc,
                format_args!(
                    "[public-raid], validatePublicRaid; cannot find public-raid-zone record, public-raid:{alias}, zone:{}",
                    zone_key.cast_signed()
                ),
            );
            ok = false;
            skip = true;
        } else if r_type != 2 {
            if entrance_key != 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[public-raid data], unnecessary arena_entrance_zone, public-raid-id:{id}, arena-entrance-zone:{}",
                        entrance_key.cast_signed()
                    ),
                );
                ok = false;
            }
            skip = true;
        }

        if !skip && let Some(zone) = zone {
            if let Some(arena) = tables.find(ZONE_LOADER_DEF, entrance_key) {
                let arena_type = arena.i8_at(40);
                if arena_type != 1 {
                    dm_crash(
                        dc,
                        format_args!(
                            "[public-raid data], invalid arena_entrance_zone type, public-raid-id:{id}, arena-entrance-zone:{}, type:{arena_type}",
                            entrance_key.cast_signed()
                        ),
                    );
                    ok = false;
                }
                let arena_id_u64 = u64::from(arena.u32_at(8));
                if let Some(ar) = tables.find(ZONE_RULE_LOADER_DEF, arena_id_u64)
                    && ar.i16_at(40) != 0
                {
                    let ar_zone = ar.i64_at(8);
                    let arena_id_i64 = arena_id_u64.cast_signed();
                    dm_crash(
                        dc,
                        format_args!(
                            "[zone-rule], invalid arena_entrance_zone max_persistent_channel_count, zone:{ar_zone}, zone:{arena_id_i64}"
                        ),
                    );
                    ok = false;
                }
                let z_type = zone.i8_at(40);
                if z_type != 1 {
                    dm_crash(
                        dc,
                        format_args!(
                            "[public-raid data], invalid zone type, public-raid-id:{id}, zone:{}, type:{z_type}",
                            zone_key.cast_signed()
                        ),
                    );
                    ok = false;
                }
                let min_ch = zone.i8_at(160);
                let max_ch = zone.i8_at(161);
                if max_ch != 1 || min_ch != 1 {
                    // BUG: 0x657010: swaps `maxChannel` and `minChannel` in the log arguments. Kept.
                    dm_crash(
                        dc,
                        format_args!(
                            "[public-raid data], invalid channel count, public-raid-id:{id}, zone:{}, min-channel:{max_ch} max-channel:{min_ch}",
                            zone_key.cast_signed()
                        ),
                    );
                    ok = false;
                }
                let zone_id_u32 = zone.u32_at(8);
                let zone_id_i32 = zone.i32_at(8);
                if tables
                    .find(ZONE_RULE_LOADER_DEF, u64::from(zone_id_u32))
                    .is_none_or(|zr| zr.i16_at(40) != 1)
                {
                    dm_crash(
                        dc,
                        format_args!("[zone-rule], invalid max_persistent_channel_count, zone:{zone_id_i32}"),
                    );
                    ok = false;
                }
                add_arena_daemon_persistent_zone(
                    weekly_state,
                    rules.arena_enabled,
                    rules.arena_id,
                    zone_id_i32,
                );
            } else {
                dm_crash(
                    dc,
                    format_args!(
                        "[public-raid data], cannot find arena_entrance_zone, public-raid-id:{id}, arena-entrance-zone:{}",
                        entrance_key.cast_signed()
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x4000 }
}

/// PDB: `Data::validatePublicRaidEvent` (GameDaemon 0x6579c0).
///
/// Walks subtype-0 (+2 == 0) records of table 166. Requires both `final_score[0..6]` (+38) and
/// `add_score_count[0..6]` (+540) to be non-decreasing (stopping at a zero after index 0). Returns 0 or `0x8000`.
pub fn validate_public_raid_event(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(PUBLIC_RAID_EVENT_LOADER_DEF) {
        if rec.i16_at(2) != 0 {
            continue;
        }
        let key = rec.i64_at(8);
        let mut prev = 0_i16;
        for i in 0..6_usize {
            let cur = rec.i16_at(38 + 2 * i);
            if i != 0 && cur == 0 {
                break;
            }
            if prev > cur {
                fail(
                    dc,
                    format_args!("validate PublicRaidEvent, invalid final_score. key:{key}, index:{i}"),
                );
                ok = false;
            }
            prev = cur;
        }
        let mut prev_count = 0_i16;
        for j in 0..6_usize {
            let cur = rec.i16_at(540 + 2 * j);
            if j != 0 && cur == 0 {
                break;
            }
            if prev_count > cur {
                fail(
                    dc,
                    format_args!("validate PublicRaidEvent, invalid add_score_count. key:{key}, index:{j}"),
                );
                ok = false;
            }
            prev_count = cur;
        }
    }
    if ok { 0 } else { 0x8000 }
}

/// `ContentsRuleConfig` flags read by [`validate_random_store`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomStoreRules {
    /// PDB: `ContentsRuleConfig::_randomStore1Enable` (+0x2C8).
    pub random_store_1_enable: bool,
    /// PDB: `ContentsRuleConfig::_randomStore2Enable` (+0x2C9).
    pub random_store_2_enable: bool,
}

/// PDB: `Data::validateRandomStore` (GameDaemon 0x645330).
///
/// Validates random store numbers 1 and 2 in table 172 against item table 114 and prob-group table 176, then
/// validates grade benefit type 37 (`levels 1..=10` in table 97) against table 176. Returns 0 or
/// `0x10_0000_0000_0000`.
// ❓ `Data::RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES` and `Data::GRADEBENEFITS_BENEFIT_TYPE_NAMES` are placeholders in
// `datamanager_cpp_2.cpp`; `benefit_type_name` is passed as a closure.
pub fn validate_random_store(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rules: RandomStoreRules,
    benefit_type_name: &impl Fn(i8) -> String,
) -> u64 {
    let mut ok = true;
    let mut premium_enable_by_store = [false; 3];
    for number in 1..=2_usize {
        let store_name = RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES
            .get(number)
            .copied()
            .unwrap_or("");
        let Some(rec) = tables.find(RANDOM_STORE_LOADER_DEF, number as u64) else {
            dm_crash(
                dc,
                format_args!(
                    "[data], validateRandomStore; there is no random store data, randomStoreNumber:{store_name}"
                ),
            );
            return 0x10_0000_0000_0000;
        };
        if (number == 1 && !rules.random_store_1_enable) || (number == 2 && !rules.random_store_2_enable) {
            continue;
        }
        let charge_item_key = rec.u64_at(40);
        if rec.i8_at(27) != 0 && tables.find(ITEM_LOADER_DEF, charge_item_key).is_none() {
            dm_crash(
                dc,
                format_args!(
                    "[data], validateRandomStore; cannot found charge of item draw data, randomStoreNumber:{store_name}, itemKey:{}",
                    charge_item_key.cast_signed()
                ),
            );
            return 0x10_0000_0000_0000;
        }
        let default_prob_key = rec.u64_at(96);
        let Some(prob) = tables.find(RANDOM_STORE_PROB_GROUP_LOADER_DEF, default_prob_key) else {
            dm_crash(
                dc,
                format_args!(
                    "[data], validateRandomStore; cannot found default prob group data, randomStoreNumber:{store_name}, defaultProbGroupKey:{}",
                    default_prob_key.cast_signed()
                ),
            );
            return 0x10_0000_0000_0000;
        };
        let premium_enable = rec.i8_at(112);
        if premium_enable != 0 {
            let total_cnt = prob.i8_at(1028);
            if total_cnt == 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], validateRandomStore; premium reward draw enable but premium draw reward group is empty, randomStoreNumber:{store_name}, probGroupId:{}, probGroupAlias:{}, premiumDrawRewardGroupTotalCount:{total_cnt}",
                        prob.i32_at(8),
                        wide_text(prob.alias())
                    ),
                );
                return 0x10_0000_0000_0000;
            }
            if let Some(slot) = premium_enable_by_store.get_mut(number) {
                *slot = true;
            }
        }
        if rec.i8_at(104) != 0 || premium_enable != 0 {
            let mut sum_a = 0_i32;
            let mut sum_b = 0_i32;
            for k in 0..5_usize {
                sum_a = sum_a.wrapping_add(i32::from(rec.i16_at(120 + 2 * k)));
                sum_b = sum_b.wrapping_add(i32::from(rec.i16_at(130 + 2 * k)));
            }
            if sum_a > 0 && sum_b != 100 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], validateRandomStore; premium/free reward draw enable but total draw add prob is mismatch 100, randomStoreNumber:{store_name}"
                    ),
                );
                return 0x10_0000_0000_0000;
            }
        }
        for off in [56_usize, 88_usize] {
            let instant_key = rec.u64_at(off);
            if instant_key.cast_signed() != 0 {
                match tables.find(ITEM_LOADER_DEF, instant_key) {
                    None => {
                        fail(
                            dc,
                            format_args!(
                                "[data], validateRandomStore; not found charge-of-item-instant-payment-draw. randomStoreNumber:{store_name}"
                            ),
                        );
                        ok = false;
                    }
                    Some(item) if item.i16_at(2) != 2 => {
                        fail(
                            dc,
                            format_args!(
                                "[data], validateRandomStore; charge-of-item-instant-payment-draw is not grocery. randomStoreNumber:{store_name}, itemAlias:{}",
                                wide_text(item.alias())
                            ),
                        );
                        ok = false;
                    }
                    Some(_) => {}
                }
            }
        }
    }

    for level in 1..=10_u8 {
        let grade_key = 37_u64 | (u64::from(level) << 8);
        let Some(grade) = tables.find(GRADE_BENEFITS_LOADER_DEF, grade_key) else {
            continue;
        };
        for index in 0..2_usize {
            let prob_key = grade.u64_at(48 + 8 * index);
            if prob_key == 0 {
                continue;
            }
            let store_num = index + 1;
            let Some(prob) = tables.find(RANDOM_STORE_PROB_GROUP_LOADER_DEF, prob_key) else {
                let bname = benefit_type_name(grade.i8_at(8));
                let glevel = grade.i8_at(9);
                dm_crash(
                    dc,
                    format_args!(
                        "[data], validateRandomStore; cannot found random store prob group, benefitType:{bname}, gradeLevel:{glevel}, index:{store_num}, probGroupKey:{}",
                        prob_key.cast_signed()
                    ),
                );
                return 0x10_0000_0000_0000;
            };
            let prem_on = premium_enable_by_store.get(store_num).copied().unwrap_or(false);
            let total_cnt = prob.i8_at(1028);
            if prem_on && total_cnt == 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[data], validateRandomStore; premium reward draw enable but premium draw reward group is empty, randomStoreNumber:{store_num}, probGroupId:{}, probGroupAlias:{}, premiumDrawRewardGroupTotalCount:{total_cnt}",
                        prob.i32_at(8),
                        wide_text(prob.alias())
                    ),
                );
                return 0x10_0000_0000_0000;
            }
        }
    }

    if ok { 0 } else { 0x10_0000_0000_0000 }
}

/// PDB: `Data::validateSimpleField` (GameDaemon 0x65a160).
///
/// Walks table 187. Requires `zone` (+24) in table 247, a live [`GeoWorld::get_geo_zone`] entry for `zone.id` (+8),
/// and a matching respawn record (+168 of the geo zone's zone record) in table 258 whose `zone` (+8) equals
/// `zone.id`. Returns 0 or `0x2000_0000`.
// ❓ Two respawn failure format strings at 0x65a160 are not in the lift cache; the lift wordings are kept.
pub fn validate_simple_field(dc: &mut DebugChecker, tables: &RawTables, geo_world: &GeoWorld) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(SIMPLE_FIELD_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        let zone_key = rec.u64_at(24);
        let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) else {
            dm_crash(
                dc,
                format_args!(
                    "[datamanager], validateSimpleField; cannot find simple-field-zone record, simple-field-alias:{alias}, zone:{}",
                    zone_key.cast_signed()
                ),
            );
            ok = false;
            continue;
        };
        let zone_id = zone.u32_at(8);
        let zone_id_i32 = zone.i32_at(8);
        let Some(geo_zone) = geo_world.get_geo_zone(zone_id) else {
            dm_crash(
                dc,
                format_args!(
                    "[datamanager], validateSimpleField; failed to GetGeoZone, simple-field-alias:{alias}, zone:{}",
                    zone_key.cast_signed()
                ),
            );
            ok = false;
            continue;
        };
        let respawn_key = geo_zone.zone_data.as_ref().map_or(0, |zr| zr.u64_at(168));
        match tables.find(ZONE_PC_SPAWN_LOADER_DEF, respawn_key) {
            None => {
                ok = false;
                fail(
                    dc,
                    format_args!("validateSimpleField; cannot find zone respawn record, zone:{zone_id_i32}"),
                );
            }
            Some(respawn) if respawn.i32_at(8) != zone_id_i32 => {
                ok = false;
                fail(
                    dc,
                    format_args!(
                        "validateSimpleField; zone of zone respawn record is different, zone:{zone_id_i32}"
                    ),
                );
            }
            Some(_) => {}
        }
    }
    if ok { 0 } else { 0x2000_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo_world::GeoZone;
    use crate::raw_record::RawRecord;
    use std::collections::BTreeMap;

    struct TestJqSeams {
        quests: BTreeMap<u16, QuestView>,
        add_ok: bool,
    }

    impl JumpingQuestTeleportSeams for TestJqSeams {
        fn get_quest(&self, quest_id: u16) -> Option<QuestView> {
            self.quests.get(&quest_id).copied()
        }
        fn job_name(&self, job: i8) -> String {
            format!("job{job}")
        }
        fn add_jumping_quest(&mut self, _job: i8, _quest_id: i16) -> bool {
            self.add_ok
        }
        fn add_jumping_teleport(&mut self, _job: i8, _teleport_id: i16) -> bool {
            self.add_ok
        }
    }

    #[test]
    fn validate_jumping_quest_and_teleport_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut conds = [0_i8; 14];
        conds[0] = 2;
        let mut seams = TestJqSeams {
            quests: [
                (
                    10,
                    QuestView {
                        retired: false,
                        acquisition_job_conditions: Some(conds),
                    },
                ),
                (
                    11,
                    QuestView {
                        retired: true,
                        acquisition_job_conditions: Some(conds),
                    },
                ),
            ]
            .into(),
            add_ok: true,
        };

        let mut jq_ok = RawRecord::zeroed(16);
        jq_ok.set_i8_at(8, 2);
        jq_ok.set_i16_at(10, 10);
        t.insert(JUMPING_QUEST_LOADER_DEF, [(1, jq_ok)].into());
        assert_eq!(validate_jumping_quest(&mut dc, &t, &mut seams), 0);

        let mut jq_missing = RawRecord::zeroed(16);
        jq_missing.set_i8_at(8, 2);
        jq_missing.set_i16_at(10, 99);
        let mut jq_retired_and_wrong_job = RawRecord::zeroed(16);
        jq_retired_and_wrong_job.set_i8_at(8, 3);
        jq_retired_and_wrong_job.set_i16_at(10, 11);
        t.insert(
            JUMPING_QUEST_LOADER_DEF,
            [(1, jq_missing), (2, jq_retired_and_wrong_job)].into(),
        );
        assert_eq!(validate_jumping_quest(&mut dc, &t, &mut seams), 2);

        // JumpingTeleport.
        let tele_ok = RawRecord::zeroed(32);
        let mut tele_ret = RawRecord::zeroed(32);
        tele_ret.set_i8_at(24, 1);
        t.insert(TELEPORT_LOADER_DEF, [(5, tele_ok), (6, tele_ret)].into());
        let mut jt = RawRecord::zeroed(16);
        jt.set_i8_at(8, 2);
        jt.set_i16_at(10, 5);
        t.insert(JUMPING_TELEPORT_LOADER_DEF, [(1, jt.clone())].into());
        assert_eq!(validate_jumping_teleport(&mut dc, &t, &mut seams), 0);

        jt.set_i16_at(10, 6);
        let mut jt_missing = RawRecord::zeroed(16);
        jt_missing.set_i16_at(10, 99);
        t.insert(JUMPING_TELEPORT_LOADER_DEF, [(1, jt), (2, jt_missing)].into());
        assert_eq!(validate_jumping_teleport(&mut dc, &t, &mut seams), 4);
    }

    #[test]
    fn validate_mentoring_mileage_party_match_and_pc() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        // Mentoring.
        let mut m1 = RawRecord::zeroed(32);
        m1.set_i16_at(8, 3);
        m1.set_u8_at(24, 1);
        t.insert(MENTORING_LOADER_DEF, [(1, m1.clone())].into());
        assert_eq!(validate_mentoring(&mut dc, &t, 3), 0);
        assert_eq!(validate_mentoring(&mut dc, &t, 2), 0x10_0000);
        t.insert(MENTORING_LOADER_DEF, [(1, m1.clone()), (2, m1)].into());
        assert_eq!(validate_mentoring(&mut dc, &t, 3), 0x10_0000);

        // MileagePlan.
        let mut groc = RawRecord::zeroed(16);
        groc.set_i16_at(2, 2);
        let mut weap = RawRecord::zeroed(16);
        weap.set_i16_at(2, 0);
        t.insert(ITEM_LOADER_DEF, [(10, groc), (20, weap)].into());

        let mut mp_ok = RawRecord::zeroed(64);
        mp_ok.set_u8_at(16, 1);
        mp_ok.set_u64_at(24, 10);
        mp_ok.set_i16_at(32, 1);
        mp_ok.set_u64_at(40, 10);
        mp_ok.set_i32_at(52, 5);
        mp_ok.set_i16_at(60, 20);
        t.insert(
            MILEAGE_PLAN_LOADER_DEF,
            [(1, mp_ok), (2, RawRecord::zeroed(64))].into(),
        );
        assert_eq!(validate_mileage_plan(&mut dc, &t), 0);

        let mut mp_bad1 = RawRecord::zeroed(64);
        mp_bad1.set_u8_at(16, 1); // gem == 0, abr == 0, base_mileage == 0
        mp_bad1.set_i16_at(60, 15); // non-multiple of 10
        let mut mp_bad2 = RawRecord::zeroed(64);
        mp_bad2.set_u8_at(16, 1);
        mp_bad2.set_u64_at(24, 20); // wrong item type, amount 0
        mp_bad2.set_u64_at(40, 999); // missing abrasive
        mp_bad2.set_i32_at(52, 1);
        t.insert(MILEAGE_PLAN_LOADER_DEF, [(1, mp_bad1), (2, mp_bad2)].into());
        assert_eq!(validate_mileage_plan(&mut dc, &t), 0x800_0000_0000_0000);

        // PartyMatch.
        let mut fac_main = RawRecord::zeroed(40);
        fac_main.set_u8_at(32, 1);
        t.insert(FACTION_LOADER_DEF, [(1, fac_main)].into());
        let mut pm = RawRecord::zeroed(32);
        pm.set_u64_at(24, 1);
        t.insert(PARTY_MATCH_LOADER_DEF, [(1, pm.clone())].into());
        assert_eq!(validate_party_match(&mut dc, &t), 0);
        pm.set_u64_at(24, 2);
        t.insert(PARTY_MATCH_LOADER_DEF, [(1, pm)].into());
        assert_eq!(validate_party_match(&mut dc, &t), 0x40_0000_0000_0000);

        // Pc.
        let mut s_ok = RawRecord::zeroed(32);
        s_ok.set_i8_at(24, 1);
        let mut s_bad = RawRecord::zeroed(32);
        s_bad.set_i8_at(24, 5);
        t.insert(PC_SKILL3_LOADER_DEF, [(100, s_ok), (101, s_bad)].into());
        let mut pc = RawRecord::zeroed(768);
        pc.set_u64_at(688 + 8, 100);
        t.insert(PC_LOADER_DEF, [(1, pc.clone())].into());
        let rn = |r: i8| format!("r{r}");
        let jn = |j: i8| format!("j{j}");
        assert_eq!(validate_pc(&mut dc, &t, &rn, &jn), 0);
        pc.set_u64_at(688 + 8, 101);
        t.insert(PC_LOADER_DEF, [(1, pc)].into());
        assert_eq!(validate_pc(&mut dc, &t, &rn, &jn), 0x2_0000_0000);
    }

    #[test]
    fn validate_public_raid_and_event_branches() {
        let mut dc = DebugChecker::default();
        let mut ws = WeeklyTimeState::default();
        let mut t = RawTables::default();
        assert_eq!(
            validate_public_raid(&mut dc, &mut ws, &t, PublicRaidRules::default()),
            0
        );

        let rules = PublicRaidRules {
            arena_public_raid_enable: true,
            arena_enabled: true,
            arena_id: 1,
        };
        let mut z_raid = RawRecord::zeroed(170);
        z_raid.set_u32_at(8, 10);
        z_raid.set_i8_at(40, 1);
        z_raid.set_i8_at(160, 1);
        z_raid.set_i8_at(161, 1);
        let mut z_ent = RawRecord::zeroed(170);
        z_ent.set_u32_at(8, 20);
        z_ent.set_i8_at(40, 1);
        t.insert(ZONE_LOADER_DEF, [(10, z_raid), (20, z_ent)].into());

        let mut zr_raid = RawRecord::zeroed(48);
        zr_raid.set_i16_at(40, 1);
        let zr_ent = RawRecord::zeroed(48);
        t.insert(ZONE_RULE_LOADER_DEF, [(10, zr_raid), (20, zr_ent)].into());

        let mut pr = RawRecord::zeroed(200);
        pr.set_i16_at(2, 2);
        pr.set_i32_at(8, 1);
        pr.set_u64_at(24, 10);
        pr.set_u64_at(72, 1);
        pr.set_u64_at(112, 20);
        t.insert(PUBLIC_RAID_LOADER_DEF, [(1, pr)].into());
        assert_eq!(validate_public_raid(&mut dc, &mut ws, &t, rules), 0);
        assert_eq!(ws.arena_daemon_persistent_zone_list, vec![10]);

        // Subtype 0 with duplicate round + bad floats, subtype 1 with maxPc > 40 + bad entrance.
        let mut pr_bad0 = RawRecord::zeroed(200);
        pr_bad0.set_i8_at(34, 1);
        pr_bad0.set_i8_at(176, 1);
        let mut pr_dup0 = RawRecord::zeroed(200);
        pr_dup0.set_i8_at(34, 1);
        let mut pr_bad1 = RawRecord::zeroed(200);
        pr_bad1.set_i16_at(2, 1);
        pr_bad1.set_u64_at(24, 10);
        pr_bad1.set_i8_at(32, 50);
        pr_bad1.set_i8_at(34, 2);
        pr_bad1.set_u64_at(112, 20);
        t.insert(
            PUBLIC_RAID_LOADER_DEF,
            [(1, pr_bad0), (2, pr_dup0), (3, pr_bad1)].into(),
        );
        assert_eq!(validate_public_raid(&mut dc, &mut ws, &t, rules), 0x4000);

        // PublicRaidEvent.
        let mut ev = RawRecord::zeroed(560);
        ev.set_i16_at(38, 10);
        ev.set_i16_at(40, 20);
        ev.set_i16_at(540, 5);
        ev.set_i16_at(542, 10);
        t.insert(PUBLIC_RAID_EVENT_LOADER_DEF, [(1, ev.clone())].into());
        assert_eq!(validate_public_raid_event(&mut dc, &t), 0);
        ev.set_i16_at(40, 5);
        ev.set_i16_at(542, 1);
        t.insert(PUBLIC_RAID_EVENT_LOADER_DEF, [(1, ev)].into());
        assert_eq!(validate_public_raid_event(&mut dc, &t), 0x8000);
    }

    #[test]
    fn validate_random_store_and_simple_field() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let bn = |b: i8| format!("b{b}");

        // Missing random store 1 crashes immediately.
        assert_eq!(
            validate_random_store(&mut dc, &t, RandomStoreRules::default(), &bn),
            0x10_0000_0000_0000
        );

        let mut groc = RawRecord::zeroed(32);
        groc.set_i16_at(2, 2);
        let mut weap = RawRecord::zeroed(32);
        weap.set_i16_at(2, 0);
        t.insert(ITEM_LOADER_DEF, [(10, groc), (20, weap)].into());

        let mut prob = RawRecord::zeroed(1040);
        prob.set_i8_at(1028, 3);
        t.insert(RANDOM_STORE_PROB_GROUP_LOADER_DEF, [(50, prob)].into());

        let mut rs1 = RawRecord::zeroed(150);
        rs1.set_i8_at(27, 1);
        rs1.set_u64_at(40, 10);
        rs1.set_u64_at(56, 10);
        rs1.set_u64_at(88, 10);
        rs1.set_u64_at(96, 50);
        rs1.set_i8_at(112, 1);
        rs1.set_i16_at(120, 1);
        rs1.set_i16_at(130, 100);
        let rs2 = RawRecord::zeroed(150);
        t.insert(
            RANDOM_STORE_LOADER_DEF,
            [(1, rs1.clone()), (2, rs2.clone())].into(),
        );

        let mut gb = RawRecord::zeroed(64);
        gb.set_u64_at(48, 50);
        t.insert(GRADE_BENEFITS_LOADER_DEF, [(37 | (1 << 8), gb)].into());

        let rules = RandomStoreRules {
            random_store_1_enable: true,
            random_store_2_enable: false,
        };
        assert_eq!(validate_random_store(&mut dc, &t, rules, &bn), 0);

        // Non-grocery instant-payment item fails ok flag without early return.
        rs1.set_u64_at(56, 20);
        t.insert(RANDOM_STORE_LOADER_DEF, [(1, rs1), (2, rs2)].into());
        assert_eq!(
            validate_random_store(&mut dc, &t, rules, &bn),
            0x10_0000_0000_0000
        );

        // SimpleField.
        let mut z = RawRecord::zeroed(180);
        z.set_i32_at(8, 5);
        z.set_u64_at(168, 70);
        t.insert(ZONE_LOADER_DEF, [(5, z.clone())].into());
        let mut resp = RawRecord::zeroed(16);
        resp.set_i32_at(8, 5);
        t.insert(ZONE_PC_SPAWN_LOADER_DEF, [(70, resp.clone())].into());
        let gw = GeoWorld {
            zone_index_count: 10,
            zone_indexes: vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0],
            zone_count: 2,
            zones: vec![
                None,
                Some(GeoZone {
                    zone_data: Some(z),
                    ..Default::default()
                }),
            ],
        };
        let mut sf = RawRecord::zeroed(32);
        sf.set_u64_at(24, 5);
        t.insert(SIMPLE_FIELD_LOADER_DEF, [(1, sf)].into());
        assert_eq!(validate_simple_field(&mut dc, &t, &gw), 0);

        resp.set_i32_at(8, 9);
        t.insert(ZONE_PC_SPAWN_LOADER_DEF, [(70, resp)].into());
        assert_eq!(validate_simple_field(&mut dc, &t, &gw), 0x2000_0000);
    }
}
