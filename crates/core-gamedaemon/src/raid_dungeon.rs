//! `RaidDungeon.cpp`: the occupying object of a raid dungeon and the constructors of the manager and the
//! property container.

use std::collections::BTreeMap;

/// PDB: `RaidDungeon` (only the fields that the ported functions use).
// LIFT: `_raidDungeonCS` is a no-op. The caller holds `&self`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaidDungeon {
    /// PDB: `RaidDungeon::_occupyingObjectId`.
    pub occupying_object_id: u64,
    /// PDB: `RaidDungeon::_dbId` (+0x20).
    pub db_id: u64,
    /// PDB: `RaidDungeon::_waitConfirm` (+0x29).
    pub wait_confirm: bool,
}

impl RaidDungeon {
    /// PDB: `RaidDungeon::IsBound` (GameDaemon 0x1a94a0).
    ///
    /// True when the dungeon waits for a confirm or has a database id.
    pub fn is_bound(&self) -> bool {
        self.wait_confirm || self.db_id != 0
    }

    /// PDB: `RaidDungeon::GetOccupyingObjectId` (GameDaemon 0x1a8360).
    pub fn get_occupying_object_id(&self) -> u64 {
        self.occupying_object_id
    }
}

/// PDB: `RaidDungeonManager`. `D` is the raid dungeon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaidDungeonManager<D> {
    /// PDB: `RaidDungeonManager::_raidDungeonCount`.
    pub raid_dungeon_count: i32,
    /// PDB: `RaidDungeonManager::_raidDungeonCapacity`.
    pub raid_dungeon_capacity: i32,
    /// PDB: `RaidDungeonManager::_raidDungeonList`. Empty is a null pointer.
    pub raid_dungeon_list: Vec<D>,
    /// PDB: `RaidDungeonManager::_boundRaidDungeonlist` (the bound key to the list index).
    pub bound_raid_dungeonlist: BTreeMap<u64, usize>,
    /// PDB: `RaidDungeonManager::_expirationTime`.
    pub expiration_time: i64,
    /// PDB: `RaidDungeonManager::_lastIssuedId`.
    pub last_issued_id: i64,
}

impl<D> RaidDungeonManager<D> {
    /// PDB: `RaidDungeonManager::RaidDungeonManager` (GameDaemon 0x1aa220). All counts 0 and empty lists.
    pub const fn new() -> Self {
        Self {
            raid_dungeon_count: 0,
            raid_dungeon_capacity: 0,
            raid_dungeon_list: Vec::new(),
            bound_raid_dungeonlist: BTreeMap::new(),
            expiration_time: 0,
            last_issued_id: 0,
        }
    }
}

impl<D> Default for RaidDungeonManager<D> {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `RaidDungeonPropertyContainer`. `B` and `U` are the bind and unbind entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaidDungeonPropertyContainer<B, U> {
    /// PDB: `RaidDungeonPropertyContainer::_bindList`.
    pub bind_list: BTreeMap<i64, B>,
    /// PDB: `RaidDungeonPropertyContainer::_unbindList`.
    pub unbind_list: BTreeMap<i32, U>,
    /// PDB: `RaidDungeonPropertyContainer::_owner` (the pc id). `None` is a null pointer.
    pub owner: Option<u64>,
}

impl<B, U> RaidDungeonPropertyContainer<B, U> {
    /// PDB: `RaidDungeonPropertyContainer::RaidDungeonPropertyContainer` (GameDaemon 0x1ab2e0). Empty lists and
    /// no owner.
    pub const fn new() -> Self {
        Self {
            bind_list: BTreeMap::new(),
            unbind_list: BTreeMap::new(),
            owner: None,
        }
    }
}

impl<B, U> Default for RaidDungeonPropertyContainer<B, U> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_bound_branches() {
        let mut d = RaidDungeon::default();
        assert!(!d.is_bound());
        d.wait_confirm = true;
        assert!(d.is_bound(), "wait confirm");
        d.wait_confirm = false;
        d.db_id = 5;
        assert!(d.is_bound(), "db id");
    }

    #[test]
    fn occupying_object_id() {
        assert_eq!(
            RaidDungeon {
                occupying_object_id: 42,
                ..RaidDungeon::default()
            }
            .get_occupying_object_id(),
            42
        );
    }

    #[test]
    fn constructors_are_empty() {
        let m: RaidDungeonManager<RaidDungeon> = RaidDungeonManager::default();
        assert_eq!(
            (
                m.raid_dungeon_count,
                m.raid_dungeon_capacity,
                m.expiration_time,
                m.last_issued_id
            ),
            (0, 0, 0, 0)
        );
        assert!(m.raid_dungeon_list.is_empty() && m.bound_raid_dungeonlist.is_empty());
        let c: RaidDungeonPropertyContainer<u8, u8> = RaidDungeonPropertyContainer::default();
        assert!(c.bind_list.is_empty() && c.unbind_list.is_empty() && c.owner.is_none());
    }
}
