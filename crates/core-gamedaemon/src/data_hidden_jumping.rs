//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): the loaders of the jumping character
//! (version 2) tables: character, quest and teleport.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`]. The loaders call the 3
//! `Add*` methods of `Data::JumpingCharacterData2` and read the quest table, the geo world and the job names.
//! The port gives these to the loaders in [`JumpingSeams`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::RawTables;
use crate::data_manager::DebugChecker;
use crate::data_postproc::ITEM_LOADER_DEF;

/// The loader index of the jumping character 2 table.
const JUMPING_CHARACTER2_LOADER_DEF: usize = 134;
/// The loader index of the jumping quest 2 table.
const JUMPING_QUEST2_LOADER_DEF: usize = 136;
/// The loader index of the jumping teleport 2 table.
const JUMPING_TELEPORT2_LOADER_DEF: usize = 138;
/// The loader index of the teleport table.
const TELEPORT_LOADER_DEF: usize = 230;
/// The loader index of the zone PC spawn table.
const ZONE_PC_SPAWN_LOADER_DEF: usize = 258;

/// The number of job condition bytes of a quest acquisition record (+269).
const ACQUISITION_JOB_CONDITION_COUNT: usize = 14;

/// What the loaders read of a `Quest` (the lift has only the PDB offsets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestView {
    /// The byte at +73 of `Quest::_questRecord` is not 0: the quest is retired.
    pub retired: bool,
    /// The 14 job condition bytes at +269 of the acquisition record (`Quest::_acquisition`). `None` when the
    /// quest has no acquisition record.
    pub acquisition_job_conditions: Option<[i8; ACQUISITION_JOB_CONDITION_COUNT]>,
}

/// The objects that the jumping loaders use and that are not ported.
///
/// `Data::JumpingCharacterData2::Add*` have the body `LIFT_STUB` in the lift. The quest table, the geo world and
/// `CreatureProperty::JOB_NAMES` are not in `core-gamedaemon` yet.
// ❓ The bodies of `AddJumpingCharacterQuestsToComplete` (0x617b10), `AddJumpingQuest` (0x617f20) and
// `AddJumpingTeleport` (0x6181b0) are not in the lift. The seam gives their result (true: added).
pub trait JumpingSeams {
    /// PDB: `QuestTableImpl::GetQuest` (GameDaemon 0x6f86a0). `None`: no quest.
    fn get_quest(&self, quest_id: u16) -> Option<QuestView>;

    /// Seam for `GeoWorld::GetGeoZone`: the zone type (+40 of the zone record). `None`: no zone, or a zone with
    /// no record.
    fn geo_zone_type(&self, zone_id: u32) -> Option<i8>;

    /// PDB: `CreatureProperty::JOB_NAMES`. The text for a job id.
    // BUG: the original reads the name array with a signed job byte and no range check. The seam decides.
    fn job_name(&self, job: i8) -> String;

    /// PDB: `Data::JumpingCharacterData2::AddJumpingCharacterQuestsToComplete` (GameDaemon 0x617b10). The
    /// arguments are the keys of the quests that `get_quest` found (`None`: no quest).
    fn add_jumping_character_quests_to_complete(&mut self, preceding: Option<u16>, last: Option<u16>)
    -> bool;

    /// PDB: `Data::JumpingCharacterData2::AddJumpingQuest` (GameDaemon 0x617f20).
    fn add_jumping_quest(&mut self, job: i8, quest_id: i16) -> bool;

    /// PDB: `Data::JumpingCharacterData2::AddJumpingTeleport` (GameDaemon 0x6181b0).
    fn add_jumping_teleport(&mut self, teleport_id: i16) -> bool;
}

/// The 2 record pointers of `Data::JumpingCharacterData2` that the loader of the character sets.
///
/// The C++ keeps a pointer to the record. The port keeps the key of the record in its table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpingCharacterData2Ptrs {
    /// PDB: `Data::JumpingCharacterData2::_jumpingCharacterPtr` (+0). The key in table 134.
    pub jumping_character: Option<u64>,
    /// PDB: `Data::JumpingCharacterData2::_jumpingZonePcSpawnPtr` (+8). The key in table 258.
    pub jumping_zone_pc_spawn: Option<u64>,
}

/// PDB: `Data::DataManager::loadHiddenFieldFromJumpingCharacter2` (GameDaemon 0x63ef30).
///
/// Walks the jumping character 2 table (134). Each record needs the 2 quests (+24, +32), a persistent zone
/// for the PC spawn (+200, optional), the faction items (+208, +216, optional) and 4 reward items (+232, counts
/// +264). The record is the one jumping character (a second record is a failure). Gives 0 or 2048.
pub fn load_hidden_field_from_jumping_character2(
    dc: &mut DebugChecker,
    tables: &RawTables,
    ptrs: &mut JumpingCharacterData2Ptrs,
    seams: &mut impl JumpingSeams,
) -> u64 {
    let mut ok = true;
    for (key, rec) in tables.snapshot(JUMPING_CHARACTER2_LOADER_DEF) {
        let preceding_key = rec.u64_at(24);
        let last_key = rec.u64_at(32);
        // The C++ passes the low 16 bits to `GetQuest`.
        let preceding = seams.get_quest(rec.u16_at(24)).map(|_| rec.u16_at(24));
        if preceding.is_none() {
            fail(
                dc,
                format_args!(
                    "validateJumpingCharacter; cannot find required-preceding-epic-quest, questKey:{}",
                    preceding_key.cast_signed()
                ),
            );
            ok = false;
        }
        let last = seams.get_quest(rec.u16_at(32)).map(|_| rec.u16_at(32));
        if last.is_none() {
            fail(
                dc,
                format_args!(
                    "validateJumpingCharacter; cannot find last-eipc-quest-to-complete, questKey:{}",
                    last_key.cast_signed()
                ),
            );
            ok = false;
        }
        let spawn_key = rec.u64_at(200);
        if spawn_key != 0 {
            let spawn_text = spawn_key.cast_signed();
            if let Some(spawn) = tables.find(ZONE_PC_SPAWN_LOADER_DEF, spawn_key) {
                if let Some(zone_type) = seams.geo_zone_type(spawn.u32_at(8)) {
                    if zone_type == 1 {
                        // The inlined `JumpingCharacterData2::AddJumpingZonePcSpawn`.
                        if ptrs.jumping_zone_pc_spawn.is_some() {
                            fail(
                                dc,
                                format_args!(
                                    "Data::JumpingCharacterData2::AddJumpingZonePcSpawn; already set jumping ZONE PC SPAWN"
                                ),
                            );
                            ok = false;
                        } else {
                            ptrs.jumping_zone_pc_spawn = Some(spawn_key);
                        }
                    } else {
                        fail(
                            dc,
                            format_args!(
                                "validateJumpingCharacter; warp-to-pcspawn should be at persistant zone, zonePcSpawnKey:{spawn_text}"
                            ),
                        );
                        ok = false;
                    }
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "validateJumpingCharacter; cannot find warp-to-pcspawn data, zonePcSpawnKey:{spawn_text}"
                    ),
                );
                ok = false;
            }
        }
        for (off, name) in [(208_usize, "faction1"), (216, "faction2")] {
            let item_key = rec.u64_at(off);
            if item_key != 0 && tables.find(ITEM_LOADER_DEF, item_key).is_none() {
                fail(
                    dc,
                    format_args!(
                        "validateJumpingCharacter; cannot find {name}-item data, itemKey:{},",
                        item_key.cast_signed()
                    ),
                );
                ok = false;
            }
        }
        for i in 0..4_usize {
            let item_key = rec.u64_at(232 + 8 * i);
            if item_key == 0 {
                continue;
            }
            let text = item_key.cast_signed();
            if tables.find(ITEM_LOADER_DEF, item_key).is_none() {
                fail(
                    dc,
                    format_args!("validateJumpingCharacter; cannot find reward-item data, itemKey:{text}"),
                );
                ok = false;
            }
            if rec.i16_at(264 + 2 * i) == 0 {
                fail(
                    dc,
                    format_args!("validateJumpingCharacter; reward-item-count is zero, itemKey:{text}"),
                );
                ok = false;
            }
        }
        // The inlined `JumpingCharacterData2::AddJumpingCharacter`. The C++ `&` runs both sides.
        let added = if ptrs.jumping_character.is_some() {
            fail(
                dc,
                format_args!(
                    "Data::JumpingCharacterData2::AddJumpingCharacter; already set jumping character"
                ),
            );
            false
        } else {
            ptrs.jumping_character = Some(key);
            true
        };
        let quests_added = seams.add_jumping_character_quests_to_complete(preceding, last);
        ok &= added & quests_added;
    }
    if ok { 0 } else { 2048 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromJumpingQuest2` (GameDaemon 0x63f3c0).
///
/// Walks the jumping quest 2 table (136). A record has a job (+8) and a quest id (+10). The quest must exist,
/// must not be retired and must accept the job (the job conditions of its acquisition record). Then the quest
/// goes to the jumping data. Gives 0 or 4096.
pub fn load_hidden_field_from_jumping_quest2(
    dc: &mut DebugChecker,
    tables: &RawTables,
    seams: &mut impl JumpingSeams,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(JUMPING_QUEST2_LOADER_DEF) {
        let job = rec.i8_at(8);
        let quest_id = rec.i16_at(10);
        let job_name = seams.job_name(job);
        let Some(quest) = seams.get_quest(rec.u16_at(10)) else {
            fail(
                dc,
                format_args!("validateJumpingQuest2; cannot find quest, job:{job_name}, questId:{quest_id}"),
            );
            ok = false;
            continue;
        };
        if quest.retired {
            fail(
                dc,
                format_args!(
                    "validateJumpingQuest2; cannot set retired quest, job:{job_name}, questId:{quest_id}"
                ),
            );
            ok = false;
        }
        if let Some(conditions) = quest.acquisition_job_conditions
            && conditions.first().is_some_and(|first| *first > 0)
        {
            let found = conditions
                .iter()
                .take_while(|cond| **cond > 0)
                .any(|cond| *cond == job);
            if !found {
                fail(
                    dc,
                    format_args!(
                        "validateJumpingQuest2; invalid quest acquisition job condition, job:{job_name}, questId:{quest_id}"
                    ),
                );
                ok = false;
            }
        }
        ok &= seams.add_jumping_quest(job, quest_id);
    }
    if ok { 0 } else { 4096 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromJumpingTeleport2` (GameDaemon 0x63f5f0).
///
/// Walks the jumping teleport 2 table (138). A record names a teleport (+16, table 230). The teleport must
/// exist and must not be retired (+24). Then the teleport id (the low 16 bits of the key) goes to the jumping
/// data. Gives 0 or 0x2000.
pub fn load_hidden_field_from_jumping_teleport2(
    dc: &mut DebugChecker,
    tables: &RawTables,
    seams: &mut impl JumpingSeams,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(JUMPING_TELEPORT2_LOADER_DEF) {
        let teleport_key = rec.u64_at(16);
        // The C++ `static_cast<short>` takes the low 16 bits.
        let teleport_id = i16::from_le_bytes([teleport_key.to_le_bytes()[0], teleport_key.to_le_bytes()[1]]);
        let Some(teleport) = tables.find(TELEPORT_LOADER_DEF, teleport_key) else {
            fail(
                dc,
                format_args!("validateJumpingTeleport2; cannot find teleport data, teleportId:{teleport_id}"),
            );
            ok = false;
            continue;
        };
        if teleport.i8_at(24) != 0 {
            fail(
                dc,
                format_args!(
                    "validateJumpingTeleport2; cannot set retired teleport, teleportId:{teleport_id}"
                ),
            );
            ok = false;
        }
        ok &= seams.add_jumping_teleport(teleport_id);
    }
    if ok { 0 } else { 0x2000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    #[derive(Default)]
    struct Mock {
        quests: Vec<(u16, QuestView)>,
        zone_types: Vec<(u32, i8)>,
        add_result: bool,
        added_quests: Vec<(i8, i16)>,
        added_teleports: Vec<i16>,
        added_pairs: Vec<(Option<u16>, Option<u16>)>,
    }

    impl JumpingSeams for Mock {
        fn get_quest(&self, quest_id: u16) -> Option<QuestView> {
            self.quests
                .iter()
                .find(|(id, _)| *id == quest_id)
                .map(|(_, q)| *q)
        }

        fn geo_zone_type(&self, zone_id: u32) -> Option<i8> {
            self.zone_types
                .iter()
                .find(|(id, _)| *id == zone_id)
                .map(|(_, t)| *t)
        }

        fn job_name(&self, job: i8) -> String {
            format!("job{job}")
        }

        fn add_jumping_character_quests_to_complete(&mut self, p: Option<u16>, l: Option<u16>) -> bool {
            self.added_pairs.push((p, l));
            self.add_result
        }

        fn add_jumping_quest(&mut self, job: i8, quest_id: i16) -> bool {
            self.added_quests.push((job, quest_id));
            self.add_result
        }

        fn add_jumping_teleport(&mut self, teleport_id: i16) -> bool {
            self.added_teleports.push(teleport_id);
            self.add_result
        }
    }

    fn mock() -> Mock {
        Mock {
            add_result: true,
            ..Mock::default()
        }
    }

    fn character(preceding: u64, last: u64, spawn: u64) -> RawRecord {
        let mut r = RawRecord::zeroed(300);
        r.set_u64_at(24, preceding);
        r.set_u64_at(32, last);
        r.set_u64_at(200, spawn);
        r
    }

    fn tables(index: usize, records: Vec<(u64, RawRecord)>) -> RawTables {
        let mut t = RawTables::default();
        t.insert(index, records.into_iter().collect());
        t
    }

    fn spawn(zone: u32) -> RawRecord {
        let mut r = RawRecord::zeroed(40);
        r.set_u32_at(8, zone);
        r
    }

    #[test]
    fn character_sets_the_pointers_and_calls_the_quest_seam() {
        let mut t = tables(JUMPING_CHARACTER2_LOADER_DEF, vec![(5, character(1, 2, 9))]);
        t.insert(ZONE_PC_SPAWN_LOADER_DEF, [(9, spawn(33))].into());
        let mut m = mock();
        m.quests = vec![(1, QuestView::default()), (2, QuestView::default())];
        m.zone_types = vec![(33, 1)];
        let mut ptrs = JumpingCharacterData2Ptrs::default();
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
            0
        );
        assert_eq!(ptrs.jumping_character, Some(5));
        assert_eq!(ptrs.jumping_zone_pc_spawn, Some(9));
        assert_eq!(m.added_pairs, vec![(Some(1), Some(2))]);
        // A second run finds both pointers set.
        assert_eq!(
            load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
            2048
        );
        assert_eq!(dc.data_validation_failure_count, 2);
        assert_eq!(m.added_pairs.len(), 2);
    }

    #[test]
    fn character_reports_each_failure() {
        let mut m = mock();
        // No quests: 2 failures. The seam still gets the call with no quests.
        let t = tables(JUMPING_CHARACTER2_LOADER_DEF, vec![(1, character(1, 2, 0))]);
        let mut dc = DebugChecker::default();
        let mut ptrs = JumpingCharacterData2Ptrs::default();
        assert_eq!(
            load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
            2048
        );
        assert_eq!(dc.data_validation_failure_count, 2);
        assert_eq!(m.added_pairs, vec![(None, None)]);
        // A spawn key with no record, a spawn in a not persistent zone.
        m.quests = vec![(1, QuestView::default()), (2, QuestView::default())];
        m.zone_types = vec![(33, 2)];
        for (spawn_key, with_spawn) in [(9_u64, false), (9, true)] {
            let mut t = tables(
                JUMPING_CHARACTER2_LOADER_DEF,
                vec![(1, character(1, 2, spawn_key))],
            );
            if with_spawn {
                t.insert(ZONE_PC_SPAWN_LOADER_DEF, [(9, spawn(33))].into());
            }
            let mut dc = DebugChecker::default();
            let mut ptrs = JumpingCharacterData2Ptrs::default();
            assert_eq!(
                load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
                2048
            );
            assert_eq!(dc.data_validation_failure_count, 1);
            assert_eq!(ptrs.jumping_zone_pc_spawn, None);
        }
    }

    #[test]
    fn character_checks_the_items_and_the_seam_result() {
        let mut m = mock();
        m.quests = vec![(1, QuestView::default()), (2, QuestView::default())];
        let mut rec = character(1, 2, 0);
        rec.set_u64_at(208, 70);
        rec.set_u64_at(216, 71);
        rec.set_u64_at(232, 72);
        rec.set_i16_at(264, 1);
        rec.set_u64_at(240, 73);
        let mut t = tables(JUMPING_CHARACTER2_LOADER_DEF, vec![(1, rec)]);
        t.insert(ITEM_LOADER_DEF, [(72, RawRecord::zeroed(10))].into());
        let mut dc = DebugChecker::default();
        let mut ptrs = JumpingCharacterData2Ptrs::default();
        // Faction 1 and 2 items are missing, item 73 is missing and has count 0 (2 failures).
        assert_eq!(
            load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
            2048
        );
        assert_eq!(dc.data_validation_failure_count, 4);
        // The seam says false: failure with no message.
        let t = tables(JUMPING_CHARACTER2_LOADER_DEF, vec![(1, character(1, 2, 0))]);
        m.add_result = false;
        let mut dc = DebugChecker::default();
        let mut ptrs = JumpingCharacterData2Ptrs::default();
        assert_eq!(
            load_hidden_field_from_jumping_character2(&mut dc, &t, &mut ptrs, &mut m),
            2048
        );
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    fn jumping_quest(job: i8, quest_id: i16) -> RawRecord {
        let mut r = RawRecord::zeroed(40);
        r.set_i8_at(8, job);
        r.set_i16_at(10, quest_id);
        r
    }

    #[test]
    fn quest_checks_retired_and_job_conditions() {
        let mut jobs = [0_i8; ACQUISITION_JOB_CONDITION_COUNT];
        jobs[0] = 2;
        jobs[1] = 5;
        let mut m = mock();
        m.quests = vec![
            (10, QuestView::default()),
            (
                11,
                QuestView {
                    retired: true,
                    acquisition_job_conditions: Some(jobs),
                },
            ),
        ];
        let t = tables(
            JUMPING_QUEST2_LOADER_DEF,
            vec![
                (1, jumping_quest(3, 10)),
                (2, jumping_quest(5, 11)),
                (3, jumping_quest(4, 11)),
            ],
        );
        let mut dc = DebugChecker::default();
        // Quest 11: retired (2 records). Job 4 is not in the conditions (1 failure).
        assert_eq!(load_hidden_field_from_jumping_quest2(&mut dc, &t, &mut m), 4096);
        assert_eq!(dc.data_validation_failure_count, 3);
        assert_eq!(m.added_quests, vec![(3, 10), (5, 11), (4, 11)]);
        // A quest that does not exist.
        let t = tables(JUMPING_QUEST2_LOADER_DEF, vec![(1, jumping_quest(3, 99))]);
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_jumping_quest2(&mut dc, &t, &mut m), 4096);
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(m.added_quests.len(), 3);
    }

    #[test]
    fn quest_ok_gives_zero() {
        let mut m = mock();
        m.quests = vec![(10, QuestView::default())];
        let t = tables(JUMPING_QUEST2_LOADER_DEF, vec![(1, jumping_quest(3, 10))]);
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_jumping_quest2(&mut dc, &t, &mut m), 0);
    }

    #[test]
    fn teleport_checks_the_teleport_record() {
        let mut live = RawRecord::zeroed(40);
        let mut retired = RawRecord::zeroed(40);
        retired.set_i8_at(24, 1);
        live.set_i8_at(24, 0);
        let mut t = tables(
            JUMPING_TELEPORT2_LOADER_DEF,
            [1_u64, 2, 3]
                .into_iter()
                .map(|k| {
                    let mut r = RawRecord::zeroed(40);
                    r.set_u64_at(16, k);
                    (k, r)
                })
                .collect(),
        );
        t.insert(TELEPORT_LOADER_DEF, [(1, live), (2, retired)].into());
        let mut m = mock();
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_jumping_teleport2(&mut dc, &t, &mut m),
            0x2000
        );
        assert_eq!(dc.data_validation_failure_count, 2);
        assert_eq!(m.added_teleports, vec![1, 2]);
        let mut t = tables(JUMPING_TELEPORT2_LOADER_DEF, vec![(1, RawRecord::zeroed(40))]);
        t.insert(TELEPORT_LOADER_DEF, [(0, RawRecord::zeroed(40))].into());
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_jumping_teleport2(&mut dc, &t, &mut mock()),
            0
        );
    }
}
