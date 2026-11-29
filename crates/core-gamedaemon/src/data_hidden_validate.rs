//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): the `Data::validate*` functions that
//! check the zone links of the content tables (zone attraction, arena portal, cave, field zone, jackpot boss
//! zone).
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::DebugChecker;

/// PDB: `Data::ZONE_ZONE_TYPE2_NAMES` (GameDaemon rva 0xE8F4C0). The lift knows 4 of the 8 names.
// ❓ The names of the zone types 4 to 7 are not in the lift. The port has empty texts.
pub const ZONE_ZONE_TYPE2_NAMES: [&str; 8] = ["NONE", "PERSISTENT", "SINGLE", "INSTANT", "", "", "", ""];

/// The name of a zone type. A type outside of the array gives an empty text.
// BUG: the original reads the name array without a range check for a type below 0 or above 7 (cave, field
// zone and jackpot boss zone validators). The port gives an empty text.
fn zone_type_name(zone_type: i8) -> &'static str {
    usize::try_from(zone_type)
        .ok()
        .and_then(|index| ZONE_ZONE_TYPE2_NAMES.get(index))
        .copied()
        .unwrap_or("")
}

/// PDB: `Data::validateZoneAttraction` (GameDaemon 0x63fc00).
///
/// Walks the zone table (247). A zone without attraction (+48) is reported. The report is a debug text for a
/// deprecated zone (+24 equal to 1) or a persistent zone (type 1). Else it is a data validation failure. Gives
/// 0 or 256.
pub fn validate_zone_attraction(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, zone) in tables.snapshot(ZONE_LOADER_DEF) {
        if zone.i16_at(48) != 0 {
            continue;
        }
        let zone_type = zone.i8_at(40);
        let name = match zone_type {
            1..=3 => zone_type_name(zone_type),
            _ => "",
        };
        let alias = String::from_utf16_lossy(zone.alias());
        let id = zone.i32_at(8);
        if zone.i8_at(24) == 1 {
            tracing::debug!(
                "deprecated empty zone attraction, geoZoneId:{id}, zone-type2:{zone_type}, attraction:0, alias:{alias}, zone-type2-str:{name}"
            );
        } else if zone_type == 1 {
            tracing::debug!(
                "empty zone attraction, geoZoneId:{id}, zone-type2:{zone_type}, attraction:0, alias:{alias}, zone-type2-str:{name}"
            );
        } else {
            fail(
                dc,
                format_args!(
                    "empty zone attraction, geoZoneId:{id}, zone-type2:{zone_type}, attraction:0, alias:{alias}, zone-type2-str:{name}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 256 }
}

/// The rule config values that `validateArenaPortal` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaPortalRules {
    /// PDB: `ContentsRuleConfig::_arenaPublicRaidEnable`.
    pub arena_public_raid_enable: bool,
    /// PDB: `RuleConfig::_battleRoyalFieldPartyModeEnable`.
    pub battle_royal_field_party_mode_enable: bool,
}

/// PDB: `Data::validateArenaPortal` (GameDaemon 0x63fdb0).
///
/// Walks the arena portal table (7). A record of kind 2 (+2) is a public raid portal. When its +96 byte is 2,
/// it is a party portal too. A rule that needs a portal, with no portal in the table, is a crash. Gives 0 or 2.
// ❓ The original text of the 2 crash messages is not in the lift cache. The wording is the lift guess. The
// first message has the zone -2 and an empty alias.
pub fn validate_arena_portal(dc: &mut DebugChecker, tables: &RawTables, rules: ArenaPortalRules) -> u64 {
    let mut ok = true;
    let (mut has_public_raid, mut has_party_portal) = (false, false);
    for (_, rec) in tables.snapshot(7) {
        if rec.i16_at(2) == 2 {
            has_public_raid = true;
            if rec.i8_at(96) == 2 {
                has_party_portal = true;
            }
        }
    }
    if rules.arena_public_raid_enable && !has_public_raid {
        ok = false;
        dm_crash(
            dc,
            format_args!("arena portal, cannot find public raid portal, zone:-2, alias:(null)"),
        );
    }
    if rules.battle_royal_field_party_mode_enable && !has_party_portal {
        ok = false;
        dm_crash(
            dc,
            format_args!("arena portal, cannot find party-mode battle royal portal"),
        );
    }
    if ok { 0 } else { 2 }
}

/// PDB: `Data::validateCave` (GameDaemon 0x63ff90).
///
/// Walks the cave table (32). Each of the 40 zone keys (+24) must find a zone of type 2 or 3. A missing zone is
/// a data validation failure. A zone of another type logs an error. Both clear the key. Gives 0.
pub fn validate_cave(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    for (key, mut cave) in tables.snapshot(32) {
        for i in 0..40_usize {
            let zone_key = cave.u64_at(24 + 8 * i);
            if zone_key == 0 {
                continue;
            }
            let cave_id = cave.i16_at(8);
            if let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) {
                let zone_type = zone.i8_at(40);
                if zone_type == 3 || zone_type == 2 {
                    continue;
                }
                let (zone_id, name) = (zone.i32_at(8), zone_type_name(zone_type));
                tracing::error!(
                    "[cave data], invalid zone-type, cave:{cave_id}, zone:{zone_id}, zone-type:{name}"
                );
            } else {
                let zone_id = low_int(zone_key);
                fail(dc, format_args!("invalid zone, cave:{cave_id}, zone:{zone_id}"));
            }
            cave.set_u64_at(24 + 8 * i, 0);
        }
        tables.put(32, key, cave);
    }
    0
}

/// PDB: `Data::validateFieldZone` (GameDaemon 0x640140).
///
/// Walks the field zone table (87). Each of the 30 zone keys (+24) must find a persistent zone (type 1). Else
/// the loader logs an error and clears the key. Gives 0.
pub fn validate_field_zone(tables: &mut RawTables) -> u64 {
    for (key, mut field_zone) in tables.snapshot(87) {
        for i in 0..30_usize {
            let zone_key = field_zone.u64_at(24 + 8 * i);
            if zone_key == 0 {
                continue;
            }
            let field_zone_id = field_zone.i16_at(8);
            let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) else {
                let zone_id = low_int(zone_key);
                tracing::error!("[fieldZone data], invalid zone, fieldZone:{field_zone_id}, zone:{zone_id}");
                field_zone.set_u64_at(24 + 8 * i, 0);
                continue;
            };
            let zone_type = zone.i8_at(40);
            if zone_type != 1 {
                let (zone_id, name) = (zone.i32_at(8), zone_type_name(zone_type));
                tracing::error!(
                    "[fieldZone data], invalid zone-type, fieldZone:{field_zone_id}, zone:{zone_id}, zone-type:{name}"
                );
                field_zone.set_u64_at(24 + 8 * i, 0);
            }
        }
        tables.put(87, key, field_zone);
    }
    0
}

/// PDB: `Data::validateJackpotBossZone` (GameDaemon 0x6402e0).
///
/// Walks the jackpot boss zone table (131). The zone key (+24) must find a persistent zone (type 1). Else the
/// loader logs an error and clears the key. Gives 0.
pub fn validate_jackpot_boss_zone(tables: &mut RawTables) -> u64 {
    for (key, mut rec) in tables.snapshot(131) {
        let zone_key = rec.u64_at(24);
        let id = rec.i16_at(8);
        if let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) {
            if zone.i8_at(40) == 1 {
                continue;
            }
            let (zone_id, name) = (zone.i32_at(8), zone_type_name(zone.i8_at(40)));
            tracing::error!(
                "[jackpotBossZone data], invalid zone-type, jackpotBossZone:{id}, zone:{zone_id}, zone-type:{name}"
            );
        } else {
            let zone_id = low_int(zone_key);
            tracing::error!("[jackpotBossZone data], invalid zone, jackpotBossZone:{id}, zone:{zone_id}");
        }
        rec.set_u64_at(24, 0);
        tables.put(131, key, rec);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw_record::RawRecord;

    fn zone(zone_type: i8, attraction: i16, deprecated: i8) -> RawRecord {
        let mut z = RawRecord::zeroed(100).with_alias("z");
        z.set_i8_at(40, zone_type);
        z.set_i16_at(48, attraction);
        z.set_i8_at(24, deprecated);
        z.set_i32_at(8, 3);
        z
    }

    fn tables(zones: Vec<(u64, RawRecord)>) -> RawTables {
        let mut t = RawTables::default();
        t.insert(ZONE_LOADER_DEF, zones.into_iter().collect());
        t
    }

    #[test]
    fn zone_attraction_reports_empty_zones() {
        let mut dc = DebugChecker::default();
        let t = tables(vec![(1, zone(1, 0, 0)), (2, zone(2, 5, 0)), (3, zone(3, 0, 1))]);
        assert_eq!(validate_zone_attraction(&mut dc, &t), 0);
        assert_eq!(dc.data_validation_failure_count, 0);
        let t = tables(vec![(1, zone(2, 0, 0)), (2, zone(0, 0, 0))]);
        assert_eq!(validate_zone_attraction(&mut dc, &t), 256);
        assert_eq!(dc.data_validation_failure_count, 2);
    }

    #[test]
    fn arena_portal_needs_portals_for_the_rules() {
        let mut t = RawTables::default();
        let mut portal = RawRecord::zeroed(100);
        portal.set_i16_at(2, 2);
        t.insert(7, [(1, portal.clone())].into());
        let mut dc = DebugChecker::default();
        let both = ArenaPortalRules {
            arena_public_raid_enable: true,
            battle_royal_field_party_mode_enable: true,
        };
        assert_eq!(validate_arena_portal(&mut dc, &t, both), 2);
        assert_eq!(dc.data_validation_crash_count, 1);
        portal.set_i8_at(96, 2);
        t.insert(7, [(1, portal)].into());
        assert_eq!(validate_arena_portal(&mut dc, &t, both), 0);
        let none = RawTables::default();
        assert_eq!(
            validate_arena_portal(&mut dc, &none, ArenaPortalRules::default()),
            0
        );
        assert_eq!(validate_arena_portal(&mut dc, &none, both), 2);
        assert_eq!(dc.data_validation_crash_count, 3);
    }

    #[test]
    fn cave_clears_bad_zone_keys() {
        let mut dc = DebugChecker::default();
        let mut t = tables(vec![(1, zone(2, 0, 0)), (2, zone(1, 0, 0)), (3, zone(3, 0, 0))]);
        let mut cave = RawRecord::zeroed(360);
        cave.set_u64_at(24, 1);
        cave.set_u64_at(32, 2);
        cave.set_u64_at(40, 77);
        cave.set_u64_at(48, 3);
        t.insert(32, [(1, cave)].into());
        assert_eq!(validate_cave(&mut dc, &mut t), 0);
        let cave = t.find(32, 1).expect("cave");
        let keys: Vec<u64> = (0..4).map(|i| cave.u64_at(24 + 8 * i)).collect();
        assert_eq!(keys, vec![1, 0, 0, 3]);
        assert_eq!(dc.data_validation_failure_count, 1);
    }

    #[test]
    fn field_zone_and_jackpot_boss_zone_keep_persistent_zones_only() {
        let mut t = tables(vec![(1, zone(2, 0, 0)), (2, zone(1, 0, 0))]);
        let mut field_zone = RawRecord::zeroed(300);
        field_zone.set_u64_at(24, 1);
        field_zone.set_u64_at(32, 2);
        field_zone.set_u64_at(40, 9);
        t.insert(87, [(1, field_zone)].into());
        assert_eq!(validate_field_zone(&mut t), 0);
        let f = t.find(87, 1).expect("field zone");
        assert_eq!((f.u64_at(24), f.u64_at(32), f.u64_at(40)), (0, 2, 0));
        let mut boss = RawRecord::zeroed(40);
        boss.set_u64_at(24, 1);
        let mut boss_ok = RawRecord::zeroed(40);
        boss_ok.set_u64_at(24, 2);
        t.insert(131, [(1, boss), (2, boss_ok)].into());
        assert_eq!(validate_jackpot_boss_zone(&mut t), 0);
        assert_eq!(t.find(131, 1).map(|r| r.u64_at(24)), Some(0));
        assert_eq!(t.find(131, 2).map(|r| r.u64_at(24)), Some(2));
    }

    #[test]
    fn zone_type_names_have_no_range_panic() {
        assert_eq!(
            (
                zone_type_name(1),
                zone_type_name(-1),
                zone_type_name(9),
                zone_type_name(3)
            ),
            ("PERSISTENT", "", "", "INSTANT")
        );
    }
}
