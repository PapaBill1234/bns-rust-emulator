//! `NpcSpawn.h`, `GeoWorld.cpp` and `WarFieldManager.cpp`: the record reads of the npc spawn, the geo zone and
//! the war field group.

/// PDB: `Data::ZoneNpcSpawnRecord` (the fields that the ported functions read).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneNpcSpawnRecord {
    /// PDB: `Data::ZoneNpcSpawnRecord::alias` (+0x10).
    pub alias: Vec<u16>,
    /// PDB: `Data::ZoneNpcSpawnRecord::act_social` (+0x88).
    pub act_social: [u64; 3],
    /// PDB: `Data::ZoneNpcSpawnRecord::act_detect` (+0xA0).
    pub act_detect: [i8; 2],
}

/// PDB: `Data::ZoneNpcRandomSpawnRecord` (the fields that the ported functions read).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneNpcRandomSpawnRecord {
    /// PDB: `Data::ZoneNpcRandomSpawnRecord::alias` (+0x10).
    pub alias: Vec<u16>,
    /// PDB: `Data::ZoneNpcRandomSpawnRecord::act_detect` (+0x88).
    pub act_detect: Vec<i8>,
}

/// PDB: `NpcSpawnInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NpcSpawnInfo {
    /// PDB: `NpcSpawnInfo::_spawnData` (+0x0). `None` is a null pointer.
    pub spawn_data: Option<ZoneNpcSpawnRecord>,
    /// PDB: `NpcSpawnInfo::_npcRandomSpawnData` (+0x8). `None` is a null pointer.
    pub npc_random_spawn_data: Option<ZoneNpcRandomSpawnRecord>,
    /// PDB: `NpcSpawnInfo::_npcAlias` (+0x10). `None` is a null pointer.
    pub npc_alias: Option<Vec<u16>>,
    /// PDB: `NpcSpawnInfo::_npcRepeatIdx` (+0x1C).
    pub npc_repeat_idx: i32,
}

impl NpcSpawnInfo {
    /// LIFT: the C++ reads `random + 0x88 + _npcRepeatIdx` with no range check. The port gives 0 outside the list.
    fn random_act_detect(random: &ZoneNpcRandomSpawnRecord, repeat_idx: i32) -> i8 {
        usize::try_from(repeat_idx)
            .ok()
            .and_then(|i| random.act_detect.get(i).copied())
            .unwrap_or(0)
    }

    /// PDB: `NpcSpawnInfo::GetActDetect` (GameDaemon 0x34f070).
    ///
    /// The spawn record value (index 0 or 1), else the random record value at the repeat index, else 1.
    pub fn get_act_detect(&self, index: i32) -> i32 {
        if let Some(record) = &self.spawn_data {
            if let Some(&v) = usize::try_from(index).ok().and_then(|i| record.act_detect.get(i)) {
                return i32::from(v);
            }
        } else if let Some(random) = &self.npc_random_spawn_data {
            return i32::from(Self::random_act_detect(random, self.npc_repeat_idx));
        }
        1
    }

    /// PDB: `NpcSpawnInfo::GetActSocial` (GameDaemon 0x34f0b0).
    ///
    /// The spawn record value (index 0 to 2), else the random record value at the repeat index, else 0.
    // BUG: ❓ the random record branch reads +0x88 (`act_detect`, a char), sign-extended. It is not
    // `act_social`.
    pub fn get_act_social(&self, index: i32) -> u64 {
        if let Some(record) = &self.spawn_data {
            if let Some(&v) = usize::try_from(index).ok().and_then(|i| record.act_social.get(i)) {
                return v;
            }
        } else if let Some(random) = &self.npc_random_spawn_data {
            return i64::from(Self::random_act_detect(random, self.npc_repeat_idx)).cast_unsigned();
        }
        0
    }

    /// PDB: `NpcSpawnInfo::GetAlias` (GameDaemon 0x1edf00).
    ///
    /// The spawn record alias, else the random record alias, else `_npcAlias`, else the empty string.
    pub fn get_alias(&self) -> &[u16] {
        if let Some(record) = &self.spawn_data {
            return &record.alias;
        }
        if let Some(random) = &self.npc_random_spawn_data {
            return &random.alias;
        }
        self.npc_alias.as_deref().unwrap_or(&[])
    }
}

/// PDB: `Data::ZoneRecord` (the fields that the geo zone functions read).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneRecord {
    /// PDB: `Data::ZoneRecord::respawn`.
    pub respawn: u64,
    /// PDB: `Data::ZoneRecord::respawn_by_activated_faction`.
    pub respawn_by_activated_faction: [u64; 2],
    /// PDB: `Data::ZoneRecord::respawn_by_activated_faction_required_faction`.
    pub respawn_by_activated_faction_required_faction: [i8; 2],
    /// PDB: `Data::ZoneRecord::zone_type2`.
    pub zone_type2: i8,
    /// PDB: `Data::ZoneRecord::attraction` (the table index of the reference).
    pub attraction_table: i32,
}

/// PDB: `GeoZone` (only the zone record).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoZone {
    /// The zone record of the geo zone.
    pub record: ZoneRecord,
}

impl GeoZone {
    /// PDB: `GeoZone::GetRespawn` (GameDaemon 0xdf0e0).
    ///
    /// A faction gives the first activated faction respawn with that required faction. Else the respawn.
    pub fn get_respawn(&self, faction_id: i8) -> u64 {
        let r = &self.record;
        if faction_id <= 0 {
            return r.respawn;
        }
        for i in 0..2 {
            if r.respawn_by_activated_faction[i] != 0
                && faction_id == r.respawn_by_activated_faction_required_faction[i]
            {
                return r.respawn_by_activated_faction[i];
            }
        }
        r.respawn
    }

    /// PDB: `GeoZone::IsTeamPartyZone` (GameDaemon 0xdf6d0).
    ///
    /// Zone type 2 is 3 and the attraction table is a team party table.
    // LIFT: 23, 31, 35, 74 and 170 are attraction table ids of the team party zones (data loader index).
    pub fn is_team_party_zone(&self) -> bool {
        self.record.zone_type2 == 3 && matches!(self.record.attraction_table, 23 | 31 | 35 | 74 | 170)
    }
}

/// PDB: `WarFieldGroup` (only the data key).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarFieldGroup {
    /// PDB: `Data::WarFieldRecord::key` of `WarFieldGroup::_data`. `None` is a null record.
    pub data_key: Option<u64>,
}

impl WarFieldGroup {
    /// PDB: `WarFieldGroup::getDataKey` (GameDaemon 0x226d70). A null record gives 0 and a crash log.
    // LIFT: the C++ also calls `AlertSender::Write` with the same text. The core has no alert sender.
    pub fn get_data_key(&self) -> u64 {
        if let Some(key) = self.data_key {
            return key;
        }
        tracing::error!("== CRASH == [war-field], WarFieldGroup::getDataKey; Invalid data");
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn() -> ZoneNpcSpawnRecord {
        ZoneNpcSpawnRecord {
            alias: vec![97],
            act_social: [10, 11, 12],
            act_detect: [-2, 3],
        }
    }

    fn random() -> ZoneNpcRandomSpawnRecord {
        ZoneNpcRandomSpawnRecord {
            alias: vec![98],
            act_detect: vec![5, -1],
        }
    }

    #[test]
    fn act_detect_branches() {
        let mut s = NpcSpawnInfo {
            spawn_data: Some(spawn()),
            ..NpcSpawnInfo::default()
        };
        assert_eq!(s.get_act_detect(0), -2);
        assert_eq!(s.get_act_detect(1), 3);
        assert_eq!(s.get_act_detect(2), 1);
        assert_eq!(s.get_act_detect(-1), 1);
        s.spawn_data = None;
        s.npc_random_spawn_data = Some(random());
        s.npc_repeat_idx = 1;
        assert_eq!(s.get_act_detect(7), -1);
        s.npc_random_spawn_data = None;
        assert_eq!(s.get_act_detect(0), 1);
    }

    #[test]
    fn act_social_branches() {
        let mut s = NpcSpawnInfo {
            spawn_data: Some(spawn()),
            ..NpcSpawnInfo::default()
        };
        assert_eq!(s.get_act_social(2), 12);
        assert_eq!(s.get_act_social(3), 0);
        assert_eq!(s.get_act_social(-1), 0);
        s.spawn_data = None;
        s.npc_random_spawn_data = Some(random());
        s.npc_repeat_idx = 1;
        assert_eq!(s.get_act_social(0), u64::MAX);
        s.npc_repeat_idx = 0;
        assert_eq!(s.get_act_social(0), 5);
        s.npc_random_spawn_data = None;
        assert_eq!(s.get_act_social(0), 0);
    }

    #[test]
    fn alias_branches() {
        let mut s = NpcSpawnInfo {
            spawn_data: Some(spawn()),
            npc_random_spawn_data: Some(random()),
            npc_alias: Some(vec![99]),
            npc_repeat_idx: 0,
        };
        assert_eq!(s.get_alias(), &[97]);
        s.spawn_data = None;
        assert_eq!(s.get_alias(), &[98]);
        s.npc_random_spawn_data = None;
        assert_eq!(s.get_alias(), &[99]);
        s.npc_alias = None;
        assert!(s.get_alias().is_empty());
    }

    #[test]
    fn geo_zone_respawn_branches() {
        let z = GeoZone {
            record: ZoneRecord {
                respawn: 1,
                respawn_by_activated_faction: [0, 30],
                respawn_by_activated_faction_required_faction: [2, 2],
                ..ZoneRecord::default()
            },
        };
        assert_eq!(z.get_respawn(0), 1);
        assert_eq!(z.get_respawn(2), 30);
        assert_eq!(z.get_respawn(1), 1);
    }

    #[test]
    fn team_party_zone_branches() {
        let mut z = GeoZone::default();
        z.record.attraction_table = 23;
        assert!(!z.is_team_party_zone());
        z.record.zone_type2 = 3;
        for t in [23, 31, 35, 74, 170] {
            z.record.attraction_table = t;
            assert!(z.is_team_party_zone());
        }
        z.record.attraction_table = 24;
        assert!(!z.is_team_party_zone());
    }

    #[test]
    fn war_field_data_key() {
        assert_eq!(WarFieldGroup { data_key: Some(77) }.get_data_key(), 77);
        assert_eq!(WarFieldGroup::default().get_data_key(), 0);
    }
}
