//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the hidden field loaders that bind NPC
//! spawns to a convoy or a squad.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`].

use std::collections::BTreeMap;

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;

/// The loader index of the convoy table.
const CONVOY_LOADER_DEF: usize = 246;
/// The loader index of the NPC squad table.
const NPC_SQUAD_LOADER_DEF: usize = 256;
/// The loader index of the NPC spawn table.
const NPC_SPAWN_LOADER_DEF: usize = 254;
/// The loader index of the NPC squad skill table.
const NPC_SQUAD_SKILL_LOADER_DEF: usize = 156;

/// PDB: `Data::DataManager::loadHiddenFieldZoneConvoy` (GameDaemon 0x62fad0).
///
/// Table 246 (convoy). Each convoy has 4 NPC spawn keys (+32). The loader binds each spawn (table 254) to the
/// convoy: it sets the table index 246 (+168) and the convoy key (+8 of the convoy) in the spawn (+176). A spawn
/// that has a binding already is a failure. The failure ends the 4 keys of that convoy. Gives 0 or
/// 0x80_0000_0000.
///
/// `table_name(index)` gives the name of the table of a loader index (`_loaderDefs[index].tabledef->name`).
// ❓ The table names are not in `core-gamedaemon` (`Data::TableDefs`). The port has a closure for them.
pub fn load_hidden_field_zone_convoy(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    table_name: &dyn Fn(i16) -> String,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(CONVOY_LOADER_DEF) {
        for i in 0..4_usize {
            let key = rec.u64_at(32 + 8 * i);
            if key == 0 {
                continue;
            }
            let Some(mut spawn) = tables.find(NPC_SPAWN_LOADER_DEF, key).cloned() else {
                continue;
            };
            if spawn.i16_at(168) != 0 {
                fail(
                    dc,
                    format_args!(
                        "[data], loadHiddenFieldZoneConvoy; spawn already bound other npc-party, table:{}, key:{}",
                        table_name(spawn.i16_at(168)),
                        spawn.i64_at(176)
                    ),
                );
                ok = false;
                break;
            }
            spawn.set_i16_at(168, i16::try_from(CONVOY_LOADER_DEF).unwrap_or_default());
            spawn.set_u64_at(176, rec.u64_at(8));
            tables.put(NPC_SPAWN_LOADER_DEF, key, spawn);
        }
    }
    if ok { 0 } else { 0x80_0000_0000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldZoneNpcSquad` (GameDaemon 0x62fc90).
///
/// Table 256 (NPC squad). Each squad has a zone id (+8) and 20 NPC spawn keys (+40). For each spawn (table
/// 254) it checks the zone (table 247), counts the spawns of the zone against the zone NPC maximum (+86 of the
/// zone), and binds the spawn to the squad (+168 table index 256, +176 squad zone id). When the squad has a
/// skill record (table 156, +208), the spawn gets the value (+184) of the skill slot (+24, 1 based). Gives 0 or
/// 0x100_0000_0000.
///
/// `table_name(index)` gives the name of the table of a loader index.
// ❓ The table names are not in `core-gamedaemon` (`Data::TableDefs`). The port has a closure for them.
// LIFT: the original counts in an array of 30000 `u16` (60000 bytes) and a zone id above 29999 writes outside
// it. The port counts in a map.
// ❓ The log line "zone does not exist" has the alias at the %s and the zone id at +8 as `int` (the lift).
pub fn load_hidden_field_zone_npc_squad(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    table_name: &dyn Fn(i16) -> String,
) -> u64 {
    let mut ok = true;
    let mut zone_count: BTreeMap<i32, u16> = BTreeMap::new();
    for (_, rec) in tables.snapshot(NPC_SQUAD_LOADER_DEF) {
        let skill = tables.find(NPC_SQUAD_SKILL_LOADER_DEF, rec.u64_at(208)).cloned();
        let zone_id = rec.i32_at(8);
        for i in 0..20_usize {
            let key = rec.u64_at(40 + 8 * i);
            if key == 0 {
                continue;
            }
            let Some(mut spawn) = tables.find(NPC_SPAWN_LOADER_DEF, key).cloned() else {
                continue;
            };
            let Some(zone) = tables.find(ZONE_LOADER_DEF, i64::from(zone_id).cast_unsigned()) else {
                fail(
                    dc,
                    format_args!(
                        "loadHiddendFieldZoneNpcSquad; zone does not exist, alias:{}, zone-id:{zone_id}",
                        wide_text(rec.alias())
                    ),
                );
                ok = false;
                continue;
            };
            let npc_max = zone.i16_at(86);
            let count = zone_count.entry(zone_id).or_default();
            *count = count.wrapping_add(1);
            let total = count.cast_signed();
            if npc_max < total {
                fail(
                    dc,
                    format_args!(
                        "loadHiddendFieldZoneNpcSquad; npc squad spawn total count({total}) exceeds zone npc-max({npc_max}), zone-id:{zone_id}"
                    ),
                );
                ok = false;
            }
            if spawn.i16_at(168) != 0 {
                fail(
                    dc,
                    format_args!(
                        "loadHiddendFieldZoneNpcSquad; spawn already bound other npc-party, table:{}, key:{}, spawn-alias:{}",
                        table_name(spawn.i16_at(168)),
                        spawn.i64_at(176),
                        wide_text(spawn.alias())
                    ),
                );
                ok = false;
                continue;
            }
            spawn.set_i16_at(168, i16::try_from(NPC_SQUAD_LOADER_DEF).unwrap_or_default());
            spawn.set_u64_at(176, rec.u64_at(8));
            if let Some(skill) = &skill {
                for j in 0..20_usize {
                    let slot = skill.i8_at(24 + j);
                    if slot <= 0 {
                        break;
                    }
                    if usize::from(slot.cast_unsigned()) == i + 1 {
                        spawn.set_u8_at(184, skill.u8_at(44 + j));
                        break;
                    }
                }
            }
            tables.put(NPC_SPAWN_LOADER_DEF, key, spawn);
        }
    }
    if ok { 0 } else { 0x100_0000_0000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    fn name(index: i16) -> String {
        format!("T{index}")
    }

    fn spawn() -> RawRecord {
        RawRecord::zeroed(200).with_alias("spawn")
    }

    #[test]
    fn convoy_binds_the_spawns() {
        let mut tables = RawTables::default();
        let mut convoy = RawRecord::zeroed(64);
        convoy.set_u64_at(8, 77);
        convoy.set_u64_at(32, 1);
        convoy.set_u64_at(48, 2);
        convoy.set_u64_at(56, 99);
        tables.insert(CONVOY_LOADER_DEF, [(1_u64, convoy)].into_iter().collect());
        tables.insert(
            NPC_SPAWN_LOADER_DEF,
            [(1_u64, spawn()), (2_u64, spawn())].into_iter().collect(),
        );
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_zone_convoy(&mut dc, &mut tables, &name), 0);
        let s = tables.find(NPC_SPAWN_LOADER_DEF, 2).cloned().unwrap_or_default();
        assert_eq!(s.i16_at(168), 246);
        assert_eq!(s.u64_at(176), 77);
        // A second run finds the binding: one failure for the convoy, and the loop ends.
        assert_eq!(
            load_hidden_field_zone_convoy(&mut dc, &mut tables, &name),
            0x80_0000_0000
        );
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    fn squad_tables(npc_max: i16, spawns: u64) -> RawTables {
        let mut tables = RawTables::default();
        let mut squad = RawRecord::zeroed(220).with_alias("squad");
        squad.set_i32_at(8, 5);
        squad.set_u64_at(208, 9);
        for i in 0..spawns {
            squad.set_u64_at(40 + 8 * usize::try_from(i).unwrap_or(0), i + 1);
        }
        tables.insert(NPC_SQUAD_LOADER_DEF, [(1_u64, squad)].into_iter().collect());
        tables.insert(NPC_SPAWN_LOADER_DEF, (1..=spawns).map(|k| (k, spawn())).collect());
        let mut zone = RawRecord::zeroed(100);
        zone.set_i16_at(86, npc_max);
        tables.insert(ZONE_LOADER_DEF, [(5_u64, zone)].into_iter().collect());
        let mut skill = RawRecord::zeroed(80);
        skill.set_i8_at(24, 2);
        skill.set_u8_at(44, 11);
        skill.set_u8_at(45, 12);
        tables.insert(NPC_SQUAD_SKILL_LOADER_DEF, [(9_u64, skill)].into_iter().collect());
        tables
    }

    #[test]
    fn npc_squad_binds_and_copies_the_skill_value() {
        let mut tables = squad_tables(3, 2);
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_zone_npc_squad(&mut dc, &mut tables, &name), 0);
        let first = tables.find(NPC_SPAWN_LOADER_DEF, 1).cloned().unwrap_or_default();
        let second = tables.find(NPC_SPAWN_LOADER_DEF, 2).cloned().unwrap_or_default();
        assert_eq!(first.i16_at(168), 256);
        assert_eq!(first.u64_at(176), 5);
        // The skill slot 2 is the spawn index 1 (i + 1 == 2).
        assert_eq!(first.u8_at(184), 0);
        assert_eq!(second.u8_at(184), 11);
        assert_eq!(dc.data_validation_failure_count, 0);
    }

    #[test]
    fn npc_squad_fails_on_the_zone_maximum_and_a_bound_spawn() {
        let mut tables = squad_tables(1, 2);
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_zone_npc_squad(&mut dc, &mut tables, &name),
            0x100_0000_0000
        );
        // The second spawn is over the maximum (2 > 1). It is still bound (no `continue`).
        assert_eq!(dc.data_validation_failure_count, 1);
        assert_eq!(
            tables.find(NPC_SPAWN_LOADER_DEF, 2).map(|s| s.i16_at(168)),
            Some(256)
        );
        // A second run: the 2 spawns are bound already.
        assert_eq!(
            load_hidden_field_zone_npc_squad(&mut dc, &mut tables, &name),
            0x100_0000_0000
        );
        assert_eq!(dc.data_validation_failure_count, 4);
    }

    #[test]
    fn npc_squad_fails_without_a_zone() {
        let mut tables = squad_tables(3, 1);
        tables.insert(ZONE_LOADER_DEF, Default::default());
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_zone_npc_squad(&mut dc, &mut tables, &name),
            0x100_0000_0000
        );
        assert_eq!(dc.data_validation_failure_count, 1);
    }
}
