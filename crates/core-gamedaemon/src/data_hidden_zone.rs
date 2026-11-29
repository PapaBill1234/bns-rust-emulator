//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): the hidden field loaders that tag zones
//! with the content that owns them (cave, field zone, dungeon, raid dungeon and others).
//!
//! LIFT: the C++ reads the records of `_loaderDefs[n].table` at raw byte offsets (the lift has no PDB field
//! names). The port keeps the tables in [`RawTables`] by the same index `n` and uses [`RawRecord`] with the same
//! offsets. A table iteration (`DrElIter`) runs in key order. ❓ The order of `DrDataTable` is not in the lift.

use std::collections::BTreeMap;

use crate::data_manager::{DebugChecker, write_data_validation_failure_log};
use crate::raw_record::RawRecord;

/// One data table: records by key.
pub type RawTable = BTreeMap<u64, RawRecord>;

/// LIFT: the loader table index of the geo zone table (`_loaderDefs[247]`).
pub const ZONE_LOADER_DEF: usize = 247;

/// The data tables by loader index (`Data::DataManager::_loaderDefs[n].table`). A missing table is empty.
#[derive(Clone, Debug, Default)]
pub struct RawTables {
    tables: BTreeMap<usize, RawTable>,
}

impl RawTables {
    /// Sets the table of the loader index `index`.
    pub fn insert(&mut self, index: usize, table: RawTable) {
        self.tables.insert(index, table);
    }

    /// Finds a record. PDB: `DrDataTable::Find`.
    pub fn find(&self, index: usize, key: u64) -> Option<&RawRecord> {
        self.tables.get(&index)?.get(&key)
    }

    /// Finds a record to change it.
    pub fn find_mut(&mut self, index: usize, key: u64) -> Option<&mut RawRecord> {
        self.tables.get_mut(&index)?.get_mut(&key)
    }

    /// A copy of all records of a table in key order (a `DrElIter` walk). The loader writes the changed
    /// record back with [`RawTables::put`].
    pub fn snapshot(&self, index: usize) -> Vec<(u64, RawRecord)> {
        self.tables
            .get(&index)
            .map(|table| table.iter().map(|(key, rec)| (*key, rec.clone())).collect())
            .unwrap_or_default()
    }

    /// Writes a record back into its table (only when the key is in the table).
    pub fn put(&mut self, index: usize, key: u64, rec: RawRecord) {
        if let Some(slot) = self.find_mut(index, key) {
            *slot = rec;
        }
    }
}

/// LIFT: the `DM_CRASH` macro of `datamanager_cpp_2.cpp`. It counts a crash. In the debug checker mode it
/// writes the data validation failure log. Else it writes the error log (`Log::Write` and `AlertSender::Write`
/// have the same text; `tracing` replaces them). `body` follows `== CRASH ==`.
pub(crate) fn dm_crash(dc: &mut DebugChecker, body: core::fmt::Arguments<'_>) {
    dc.data_validation_crash_count = dc.data_validation_crash_count.wrapping_add(1);
    if dc.mode {
        write_data_validation_failure_log(format_args!("[data], == CRASH ==, {body}"));
    } else {
        tracing::error!("== CRASH == {body}");
    }
}

/// LIFT: a `%d` argument that the C++ gets from an `unsigned __int64`. The call reads the low 32 bits.
pub(crate) fn low_int(value: u64) -> i32 {
    let b = value.to_le_bytes();
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// The result of [`tag_zone`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ZoneTag {
    /// The key finds no zone. The loader goes on.
    NoZone,
    /// The zone got the tag.
    Tagged,
    /// The zone has a tag already. The loader logged a crash.
    Crash,
}

/// LIFT: the shared code of the loaders that tag a zone: when the zone has no attraction (+48 is 0), set the
/// attraction table (`tag`) and the attraction key (+56, the key of the owner record). Else log a crash.
fn tag_zone(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    zone_key: u64,
    tag: i16,
    owner_key: u64,
    name: &str,
) -> ZoneTag {
    let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) else {
        return ZoneTag::NoZone;
    };
    let attraction = zone.i16_at(48);
    if attraction == 0 {
        zone.set_i16_at(48, tag);
        zone.set_u64_at(56, owner_key);
        return ZoneTag::Tagged;
    }
    let zone_id = zone.i32_at(8);
    dm_crash(
        dc,
        format_args!("[{name} data], zone already has attraction, zone:{zone_id}, table:{attraction}"),
    );
    ZoneTag::Crash
}

/// LIFT: the loop of `loadHiddenFieldFromCave2`, `FieldZone` and `ClassicFieldZone`. Each record has `count`
/// zone keys from `keys_off`. The loop of a record ends at the first crash. The loader goes on with the next
/// record. Gives true when no record crashed.
fn tag_zone_lists(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    (table_index, keys_off, count): (usize, usize, usize),
    name: &str,
) -> bool {
    let mut ok = true;
    for (_, rec) in tables.snapshot(table_index) {
        let owner = rec.u64_at(8);
        for i in 0..count {
            let zone_key = rec.u64_at(keys_off + 8 * i);
            if zone_key == 0 {
                continue;
            }
            match tag_zone(dc, tables, zone_key, tag_of(table_index), owner, name) {
                ZoneTag::Crash => {
                    ok = false;
                    break;
                }
                ZoneTag::NoZone | ZoneTag::Tagged => {}
            }
        }
    }
    ok
}

/// LIFT: the attraction table of a loader is the loader index of its own table.
fn tag_of(table_index: usize) -> i16 {
    i16::try_from(table_index).unwrap_or(0)
}

/// PDB: `Data::DataManager::loadHiddenFieldFromCave2` (GameDaemon 0x633a80).
///
/// Table 31 (cave2) holds 16 zone keys at +32. A zone with no attraction gets attraction 31 and the cave key.
/// A zone with an attraction is a crash. Gives 0 or 16.
pub fn load_hidden_field_from_cave2(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    if tag_zone_lists(dc, tables, (31, 32, 16), "cave2") {
        0
    } else {
        16
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromFieldZone` (GameDaemon 0x633c40).
///
/// Table 87 (field zone) holds 30 zone keys at +24. Same rule as cave2 with attraction 87. Gives 0 or 64.
pub fn load_hidden_field_from_field_zone(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    if tag_zone_lists(dc, tables, (87, 24, 30), "field-zone") {
        0
    } else {
        64
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromClassicFieldZone` (GameDaemon 0x633fa0).
///
/// Table 37 (classic field zone) holds 2 zone keys at +24. Same rule as cave2 with attraction 37. Gives 0 or
/// 32.
pub fn load_hidden_field_from_classic_field_zone(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    if tag_zone_lists(dc, tables, (37, 24, 2), "classic-field-zone") {
        0
    } else {
        32
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromJackpotBossZone` (GameDaemon 0x633e00).
///
/// Table 131 (jackpot boss zone) holds one zone key at +24. A zone with an attraction is a crash and the loader
/// stops (the other loaders go on with the next record). Gives 0 or 128.
pub fn load_hidden_field_from_jackpot_boss_zone(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    for (_, rec) in tables.snapshot(131) {
        let zone_key = rec.u64_at(24);
        if zone_key == 0 {
            continue;
        }
        if tag_zone(dc, tables, zone_key, 131, rec.u64_at(8), "jackpot-boss-zone") == ZoneTag::Crash {
            return 128;
        }
    }
    0
}

/// LIFT: `Data::ZONE_ZONE_TYPE2_NAMES` has no definition in the lift. The names are local.
// ❓ The PDB strings of the zone type names are not in the lift. The lift uses these four names.
fn zone_type_name(zone_type: i8) -> &'static str {
    match zone_type {
        0 => "NONE",
        1 => "PERSISTENT",
        2 => "SINGLE",
        3 => "INSTANT",
        _ => "?",
    }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromDungeon` (GameDaemon 0x634160).
///
/// Table 74 (dungeon): 9 zone keys at +56 with the mission steps (i8) at +128, then 2 neutral zone keys at +40.
/// The first zone sets the single flag (+753) and the type and sextet party values. Each other zone must have
/// the same values. A zone with no attraction gets attraction 74, the dungeon key and the mission step (zone
/// +1178). The quest keys (3 at +496) go to `set_dungeon_in_quest(quest_key, dungeon_key, index)`. Gives 0 or
/// 256.
// BUG: the neutral zone loop clears `zoneKeys[i]` (+56+8*i) and not the neutral key (+40+8*i). The port keeps it.
// ❓ `Data::setDungeonInQuest` (GameDaemon 0x620f50) is a stub in the lift. The port has a seam for it.
pub fn load_hidden_field_from_dungeon(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    set_dungeon_in_quest: &mut impl FnMut(u64, u64, i8),
) -> u64 {
    let mut ok = true;
    for (key, mut dungeon) in tables.snapshot(74) {
        let dungeon_id = i32::from(dungeon.i16_at(8));
        let mut sextet: i8 = 0;
        let mut first_type: i8 = 0;
        for i in 0..9_usize {
            let zone_key = dungeon.u64_at(56 + 8 * i);
            if zone_key == 0 {
                continue;
            }
            let step = dungeon.i8_at(128 + i);
            let (zone_id, zone_type, zone_sextet) = match tables.find(ZONE_LOADER_DEF, zone_key) {
                Some(zone) => (zone.i32_at(8), zone.i8_at(40), zone.i8_at(188)),
                None => {
                    tracing::error!(
                        "[dungeon data], invalid zone, dungeon:{dungeon_id}, zone:{}",
                        low_int(zone_key)
                    );
                    dungeon.set_u64_at(56 + 8 * i, 0);
                    continue;
                }
            };
            if zone_type != 3 && zone_type != 2 {
                tracing::error!(
                    "[dungeon data], invalid zone-type, dungeon:{dungeon_id}, zone:{zone_id}, zone-type:{}",
                    zone_type_name(zone_type)
                );
                dungeon.set_u64_at(56 + 8 * i, 0);
                continue;
            }
            if step == 0 {
                tracing::error!(
                    "[dungeon data], invalid zone-mission-step, dungeon:{dungeon_id}, zone:{zone_id}, zone-mission-step:0"
                );
                dungeon.set_u64_at(56 + 8 * i, 0);
                continue;
            }
            if i == 0 {
                sextet = zone_sextet;
                first_type = zone_type;
                dungeon.set_i8_at(753, i8::from(zone_type == 2));
            } else if sextet != zone_sextet {
                dm_crash(
                    dc,
                    format_args!(
                        "[dungeon data], invalid available-sextet-party, dungeon:{dungeon_id}, zone:{zone_id}, zone-mission-step:{step}"
                    ),
                );
                ok = false;
                break;
            } else if first_type != zone_type {
                dm_crash(
                    dc,
                    format_args!(
                        "[dungeon data], different zone-type, dungeon:{dungeon_id}, zone-1 zone-type:{first_type}, zone-{}:{zone_id}, zone-type:{zone_type}",
                        i + 1
                    ),
                );
                ok = false;
                break;
            } else if dungeon.i8_at(753) != 0 && zone_type != 2 {
                dm_crash(
                    dc,
                    format_args!(
                        "[dungeon data], single dungeon. but zone type is not single, dungeon:{dungeon_id}, zone-1 zone-type:{first_type}, zone-{}:{zone_id}, zone-type:{zone_type}",
                        i + 1
                    ),
                );
                ok = false;
                break;
            }
            if !tag_dungeon_zone(dc, tables, zone_key, dungeon.u64_at(8), step) {
                ok = false;
                break;
            }
        }
        for i in 0..2_usize {
            let zone_key = dungeon.u64_at(40 + 8 * i);
            if zone_key == 0 {
                continue;
            }
            let (zone_id, zone_type, zone_sextet) = match tables.find(ZONE_LOADER_DEF, zone_key) {
                Some(zone) => (zone.i32_at(8), zone.i8_at(40), zone.i8_at(188)),
                None => {
                    tracing::error!(
                        "[dungeon data], invalid neutral zone, dungeon:{dungeon_id}, zone:{}",
                        low_int(zone_key)
                    );
                    dungeon.set_u64_at(56 + 8 * i, 0);
                    continue;
                }
            };
            if zone_type != 3 && zone_type != 2 {
                tracing::error!(
                    "[dungeon data], invalid zone-type, dungeon:{dungeon_id}, zone:{zone_id}, zone-type:{}",
                    zone_type_name(zone_type)
                );
                dungeon.set_u64_at(56 + 8 * i, 0);
                continue;
            }
            if sextet != zone_sextet {
                let step = dungeon.i8_at(128 + i);
                dm_crash(
                    dc,
                    format_args!(
                        "[dungeon data], invalid available-sextet-party, dungeon:{dungeon_id}, zone:{zone_id}, zone-mission-step:{step}"
                    ),
                );
                ok = false;
                break;
            }
            if first_type != zone_type {
                dm_crash(
                    dc,
                    format_args!(
                        "[dungeon data], different zone-type, dungeon:{dungeon_id}, zone-1 zone-type:{first_type}, zone-{}:{zone_id}, zone-type:{zone_type}",
                        i + 1
                    ),
                );
                ok = false;
                break;
            }
            if !tag_dungeon_zone(dc, tables, zone_key, dungeon.u64_at(8), 0) {
                ok = false;
                break;
            }
        }
        for i in 0..3_usize {
            let quest_key = dungeon.u64_at(496 + 8 * i);
            if quest_key != 0 {
                set_dungeon_in_quest(quest_key, dungeon.u64_at(8), i8::try_from(i + 1).unwrap_or(0));
            }
        }
        tables.put(74, key, dungeon);
    }
    if ok { 0 } else { 256 }
}

/// LIFT: the attraction tag of a dungeon zone. A zone with an attraction is a crash (false). Else it gets
/// attraction 74, the dungeon key and the mission step at +1178.
fn tag_dungeon_zone(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    zone_key: u64,
    owner: u64,
    step: i8,
) -> bool {
    if tag_zone(dc, tables, zone_key, 74, owner, "dungeon") == ZoneTag::Crash {
        return false;
    }
    if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) {
        zone.set_i8_at(1178, step);
    }
    true
}

/// LIFT: one step of the raid dungeon loader. Gives false after a crash.
fn raid_dungeon_step(dc: &mut DebugChecker, tables: &mut RawTables, dungeon: &RawRecord, i: usize) -> bool {
    let dungeon_id = dungeon.i32_at(8);
    let step = i32::try_from(i + 1).unwrap_or(0);
    let step_byte = i8::try_from(i + 1).unwrap_or(0);
    let zone_key = dungeon.u64_at(240 + 8 * i);
    if zone_key == 0 {
        dm_crash(
            dc,
            format_args!("[raid dungeon data], invalid geo zone id, dungeonId:{dungeon_id}, step:{step}"),
        );
        return false;
    }
    let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) else {
        dm_crash(
            dc,
            format_args!(
                "[raid dungeon data], cannot find zone, dungeonId:{dungeon_id}, step:{step}, zone:{}",
                low_int(zone_key)
            ),
        );
        return false;
    };
    let attraction = zone.i16_at(48);
    if attraction != 0 {
        // BUG: the original passes the address of the zone key array slot for `zone:%d`. The lift and the port
        // pass the key.
        dm_crash(
            dc,
            format_args!(
                "[raid dungeon data], duplicate zone attraction!, id:{dungeon_id}, zone:{}, attraction:{attraction}",
                low_int(zone_key)
            ),
        );
        return false;
    }
    zone.set_i16_at(48, 170);
    zone.set_u64_at(56, dungeon.u64_at(8));
    zone.set_i8_at(1178, step_byte);
    let zone_data_id = zone.i32_at(8);
    tracing::debug!(
        "[raid dungeon data], DataManager::loadHiddenFieldFromRaidDungeon(), zone->attraction.table:170, zone->attraction.key:{}",
        dungeon.u64_at(8)
    );
    let npc_key = dungeon.u64_at(312 + 8 * i);
    if npc_key == 0 {
        dm_crash(
            dc,
            format_args!("[raid dungeon data], invalid boss npc id, dungeonId:{dungeon_id}, step:{step}"),
        );
        return false;
    }
    let Some(npc_alias_key) = tables.find(154, npc_key).map(|npc| npc.u64_at(40)) else {
        dm_crash(
            dc,
            format_args!(
                "[raid dungeon data], cannot find npc, dungeonId:{dungeon_id}, step:{step}, npc:{}",
                low_int(npc_key)
            ),
        );
        return false;
    };
    let Some(boss) = tables.find_mut(26, npc_alias_key) else {
        dm_crash(
            dc,
            format_args!(
                "[raid dungeon data], cannot find boss npc, dungeonId:{dungeon_id}, step:{step}, npc:{}",
                low_int(npc_key)
            ),
        );
        return false;
    };
    boss.set_i8_at(129, 1);
    boss.set_i8_at(130, step_byte);
    tracing::debug!(
        "[raid dungeon data], DataManager::loadHiddenFieldFromRaidDungeon(), dungeonId:{dungeon_id}, step:{step_byte}, npcAlias:{}, zoneDataId:{zone_data_id}",
        crate::data_manager_load::wide_text(boss.alias())
    );
    true
}

/// PDB: `Data::DataManager::loadHiddenFieldFromRaidDungeon` (GameDaemon 0x634980).
///
/// Table 170 (raid dungeon): the step count (i8) at +232, a zone key for each step at +240 and a boss npc key
/// for each step at +312. Each zone gets attraction 170, the dungeon key and the step. The boss npc (table 154,
/// alias table 26) gets the boss flag (+129) and the step (+130). A failed step ends the steps of the
/// dungeon. Gives 0 or 0x2000.
pub fn load_hidden_field_from_raid_dungeon(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut ok = true;
    for (_, dungeon) in tables.snapshot(170) {
        let steps = usize::try_from(dungeon.i8_at(232)).unwrap_or(0);
        for i in 0..steps {
            if !raid_dungeon_step(dc, tables, &dungeon, i) {
                ok = false;
                break;
            }
        }
    }
    if ok { 0 } else { 0x2000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromBossChallenge` (GameDaemon 0x634f50).
///
/// Table 23 (boss challenge): a zone key at +16 gets attraction 23 and the challenge key. A zero key, a missing
/// zone and a zone with an attraction are crashes and end the first pass. Then table 24 (boss challenge round):
/// each round finds its challenge (the id at +8) and adds the three weights of each of the three groups (+88,
/// +120, +152) to the sums at +158, +160 and +162. The challenge keeps the highest round (+26). A crash ends the
/// second pass. Gives 0 or 0x4000.
pub fn load_hidden_field_from_boss_challenge(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(23) {
        let id = rec.i32_at(8);
        let zone_key = rec.u64_at(16);
        if zone_key == 0 {
            dm_crash(
                dc,
                format_args!("[boss-challenge data], invalid geo zone id(0), boss-challenge-id:{id}"),
            );
            ok = false;
            break;
        }
        let Some(attraction) = tables.find(ZONE_LOADER_DEF, zone_key).map(|zone| zone.i16_at(48)) else {
            dm_crash(
                dc,
                format_args!(
                    "[boss-challenge data], cannot find zone, boss-challenge-id:{id}, zone:{}",
                    low_int(zone_key)
                ),
            );
            ok = false;
            break;
        };
        if attraction != 0 {
            dm_crash(
                dc,
                format_args!(
                    "[boss-challenge data], duplicate zone attraction!, boss-challenge-id:{id}, zone:{}, attraction:{attraction}",
                    low_int(zone_key)
                ),
            );
            ok = false;
            break;
        }
        if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) {
            zone.set_i16_at(48, 23);
            zone.set_u64_at(56, rec.u64_at(8));
        }
    }
    for (key, mut rec) in tables.snapshot(24) {
        let round = rec.i16_at(12);
        let challenge_id = rec.u32_at(8);
        if challenge_id == 0 {
            dm_crash(
                dc,
                format_args!("[boss-challenge-round data], invalid boss-challenge id(0), round:{round}"),
            );
            ok = false;
            break;
        }
        if tables.find(23, u64::from(challenge_id)).is_none() {
            dm_crash(
                dc,
                format_args!(
                    "[boss-challenge-round data], cannot find boss-challenge, boss-challenge-id:{}, round:{round}",
                    rec.i32_at(8)
                ),
            );
            ok = false;
            break;
        }
        for (g, group_off) in [88_usize, 120, 152].into_iter().enumerate() {
            let sum_off = 158 + 2 * g;
            let mut sum = rec.i16_at(sum_off);
            for n in 0..3 {
                sum = sum.wrapping_add(rec.i16_at(group_off + 2 * n));
                rec.set_i16_at(sum_off, sum);
            }
        }
        if let Some(challenge) = tables.find_mut(23, u64::from(challenge_id))
            && round > challenge.i16_at(26)
        {
            challenge.set_i16_at(26, round);
        }
        tables.put(24, key, rec);
    }
    if ok { 0 } else { 0x4000 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(id: i32) -> RawRecord {
        let mut z = RawRecord::zeroed(1200);
        z.set_i32_at(8, id);
        z.set_i8_at(40, 2);
        z
    }

    fn tables_with_zones(ids: &[u64]) -> RawTables {
        let mut t = RawTables::default();
        t.insert(
            ZONE_LOADER_DEF,
            ids.iter()
                .map(|&k| (k, zone(i32::try_from(k).unwrap_or(0))))
                .collect(),
        );
        t
    }

    fn rec(size: usize) -> RawRecord {
        RawRecord::zeroed(size)
    }

    #[test]
    fn cave2_tags_zones_and_crashes_on_a_second_owner() {
        let mut t = tables_with_zones(&[100, 101]);
        let mut cave = rec(200);
        cave.set_u64_at(8, 7);
        cave.set_u64_at(32, 100);
        cave.set_u64_at(40, 999); // no such zone: skipped
        cave.set_u64_at(48, 101);
        t.insert(31, [(7, cave)].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_cave2(&mut dc, &mut t), 0);
        assert_eq!(
            t.find(ZONE_LOADER_DEF, 100).map(|z| (z.i16_at(48), z.u64_at(56))),
            Some((31, 7))
        );
        // A second cave with zone 100 crashes. The loader still gives the error bit.
        let mut cave2 = rec(200);
        cave2.set_u64_at(8, 8);
        cave2.set_u64_at(32, 100);
        t.insert(31, [(8, cave2)].into());
        assert_eq!(load_hidden_field_from_cave2(&mut dc, &mut t), 16);
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn field_and_classic_zone_use_their_own_tag() {
        let mut t = tables_with_zones(&[5, 6]);
        let mut a = rec(300);
        a.set_u64_at(8, 1);
        a.set_u64_at(24 + 8 * 29, 5);
        t.insert(87, [(1, a)].into());
        let mut b = rec(100);
        b.set_u64_at(8, 2);
        b.set_u64_at(24 + 8, 6);
        t.insert(37, [(2, b)].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_field_zone(&mut dc, &mut t), 0);
        assert_eq!(load_hidden_field_from_classic_field_zone(&mut dc, &mut t), 0);
        assert_eq!(t.find(ZONE_LOADER_DEF, 5).map(|z| z.i16_at(48)), Some(87));
        assert_eq!(t.find(ZONE_LOADER_DEF, 6).map(|z| z.i16_at(48)), Some(37));
        // The classic loader sees the tag of the field loader on zone 5.
        if let Some(r) = t.find_mut(37, 2) {
            r.set_u64_at(24, 5);
        }
        assert_eq!(load_hidden_field_from_classic_field_zone(&mut dc, &mut t), 32);
    }

    #[test]
    fn jackpot_boss_zone_stops_at_the_first_crash() {
        let mut t = tables_with_zones(&[5, 6]);
        let mut a = rec(100);
        a.set_u64_at(8, 1);
        a.set_u64_at(24, 5);
        let mut b = rec(100);
        b.set_u64_at(8, 2);
        b.set_u64_at(24, 5);
        let mut c = rec(100);
        c.set_u64_at(8, 3);
        c.set_u64_at(24, 6);
        t.insert(131, [(1, a), (2, b), (3, c)].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_jackpot_boss_zone(&mut dc, &mut t), 128);
        assert_eq!(
            t.find(ZONE_LOADER_DEF, 5).map(|z| (z.i16_at(48), z.u64_at(56))),
            Some((131, 1))
        );
        // The loop ended: record 3 did not tag zone 6.
        assert_eq!(t.find(ZONE_LOADER_DEF, 6).map(|z| z.i16_at(48)), Some(0));
    }

    fn dungeon_record(zones: &[(u64, i8)]) -> RawRecord {
        let mut d = rec(800);
        d.set_u64_at(8, 55);
        d.set_i16_at(8, 55);
        for (i, (key, step)) in zones.iter().enumerate() {
            d.set_u64_at(56 + 8 * i, *key);
            d.set_i8_at(128 + i, *step);
        }
        d
    }

    #[test]
    fn dungeon_sets_single_flag_tags_zones_and_calls_the_quest_seam() {
        let mut t = tables_with_zones(&[10, 11]);
        let mut d = dungeon_record(&[(10, 1), (11, 2)]);
        d.set_u64_at(496, 900);
        d.set_u64_at(512, 901);
        t.insert(74, [(55, d)].into());
        let mut calls = Vec::new();
        let mut dc = DebugChecker::default();
        let r = load_hidden_field_from_dungeon(&mut dc, &mut t, &mut |q, d, i| calls.push((q, d, i)));
        assert_eq!(r, 0);
        assert_eq!(calls, vec![(900, 55, 1), (901, 55, 3)]);
        assert_eq!(t.find(74, 55).map(|d| d.i8_at(753)), Some(1));
        let z = t.find(ZONE_LOADER_DEF, 11);
        assert_eq!(z.map(|z| (z.i16_at(48), z.i8_at(1178))), Some((74, 2)));
    }

    #[test]
    fn dungeon_clears_bad_zone_keys_and_crashes_on_a_type_mismatch() {
        let mut t = tables_with_zones(&[10, 11, 12]);
        // Zone 11 is a type 3 zone, zone 10 is type 2: different zone-type crash.
        if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 11) {
            z.set_i8_at(40, 3);
        }
        // Zone 12 has type 0: invalid zone-type, the key is cleared. Key 99 has no zone.
        if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 12) {
            z.set_i8_at(40, 0);
        }
        let d = dungeon_record(&[(10, 1), (12, 2), (99, 3), (11, 4)]);
        t.insert(74, [(55, d)].into());
        let mut dc = DebugChecker::default();
        let r = load_hidden_field_from_dungeon(&mut dc, &mut t, &mut |_, _, _| {});
        assert_eq!(r, 256);
        let d = t.find(74, 55);
        assert_eq!(d.map(|d| (d.u64_at(64), d.u64_at(72))), Some((0, 0)));
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn dungeon_step_zero_and_neutral_zone_bug() {
        let mut t = tables_with_zones(&[10, 20]);
        let mut d = dungeon_record(&[(10, 0)]);
        // A neutral zone (+40) that does not exist: the original clears +56 and not +40.
        d.set_u64_at(40, 77);
        t.insert(74, [(55, d)].into());
        let mut dc = DebugChecker::default();
        assert_eq!(
            load_hidden_field_from_dungeon(&mut dc, &mut t, &mut |_, _, _| {}),
            0
        );
        let d = t.find(74, 55);
        // Step 0 cleared +56. The neutral key at +40 stays.
        assert_eq!(d.map(|d| (d.u64_at(56), d.u64_at(40))), Some((0, 77)));
    }

    #[test]
    fn raid_dungeon_tags_the_zone_and_the_boss() {
        let mut t = tables_with_zones(&[30]);
        let mut d = rec(400);
        d.set_i32_at(8, 3);
        d.set_i8_at(232, 1);
        d.set_u64_at(240, 30);
        d.set_u64_at(312, 400);
        t.insert(170, [(3, d)].into());
        let mut npc = rec(100);
        npc.set_u64_at(40, 500);
        t.insert(154, [(400, npc)].into());
        t.insert(26, [(500, rec(200).with_alias("boss"))].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_raid_dungeon(&mut dc, &mut t), 0);
        assert_eq!(
            t.find(ZONE_LOADER_DEF, 30).map(|z| (z.i16_at(48), z.i8_at(1178))),
            Some((170, 1))
        );
        assert_eq!(
            t.find(26, 500).map(|b| (b.i8_at(129), b.i8_at(130))),
            Some((1, 1))
        );
    }

    #[test]
    fn raid_dungeon_crashes() {
        let mut dc = DebugChecker::default();
        let base = |zone: u64, npc: u64| {
            let mut d = rec(400);
            d.set_i32_at(8, 3);
            d.set_i8_at(232, 1);
            d.set_u64_at(240, zone);
            d.set_u64_at(312, npc);
            d
        };
        // zone key 0, zone missing, boss npc key 0, npc missing, alias missing: five crashes.
        for (zone, npc) in [(0, 0), (31, 0), (30, 0), (30, 401), (30, 400)] {
            let mut t = tables_with_zones(&[30]);
            t.insert(170, [(3, base(zone, npc))].into());
            t.insert(154, [(400, rec(100))].into());
            assert_eq!(
                load_hidden_field_from_raid_dungeon(&mut dc, &mut t),
                0x2000,
                "{zone}/{npc}"
            );
        }
        assert_eq!(dc.data_validation_crash_count, 5);
        // A zone with an attraction is a crash.
        let mut t = tables_with_zones(&[30]);
        if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 30) {
            z.set_i16_at(48, 4);
        }
        t.insert(170, [(3, base(30, 400))].into());
        assert_eq!(load_hidden_field_from_raid_dungeon(&mut dc, &mut t), 0x2000);
    }

    #[test]
    fn boss_challenge_tags_zone_and_sums_round_weights() {
        let mut t = tables_with_zones(&[40]);
        let mut c = rec(100);
        c.set_i32_at(8, 9);
        c.set_u64_at(16, 40);
        t.insert(23, [(9, c)].into());
        let mut r = rec(200);
        r.set_i32_at(8, 9);
        r.set_i16_at(12, 5);
        for (n, v) in [1_i16, 2, 3].into_iter().enumerate() {
            r.set_i16_at(88 + 2 * n, v);
            r.set_i16_at(120 + 2 * n, 10 * v);
            r.set_i16_at(152 + 2 * n, 100 * v);
        }
        t.insert(24, [(1, r)].into());
        let mut dc = DebugChecker::default();
        assert_eq!(load_hidden_field_from_boss_challenge(&mut dc, &mut t), 0);
        assert_eq!(t.find(ZONE_LOADER_DEF, 40).map(|z| z.i16_at(48)), Some(23));
        assert_eq!(
            t.find(24, 1)
                .map(|r| (r.i16_at(158), r.i16_at(160), r.i16_at(162))),
            Some((6, 60, 600))
        );
        assert_eq!(t.find(23, 9).map(|c| c.i16_at(26)), Some(5));
    }

    #[test]
    fn boss_challenge_crashes() {
        let mut dc = DebugChecker::default();
        for (zone_key, attraction) in [(0_u64, 0_i16), (41, 0), (40, 3)] {
            let mut t = tables_with_zones(&[40]);
            if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 40) {
                z.set_i16_at(48, attraction);
            }
            let mut c = rec(100);
            c.set_i32_at(8, 9);
            c.set_u64_at(16, zone_key);
            t.insert(23, [(9, c)].into());
            assert_eq!(load_hidden_field_from_boss_challenge(&mut dc, &mut t), 0x4000);
        }
        // A round with id 0 and a round with no challenge.
        for id in [0_i32, 8] {
            let mut t = RawTables::default();
            let mut r = rec(200);
            r.set_i32_at(8, id);
            t.insert(24, [(1, r)].into());
            assert_eq!(load_hidden_field_from_boss_challenge(&mut dc, &mut t), 0x4000);
        }
        assert_eq!(dc.data_validation_crash_count, 5);
    }
}
