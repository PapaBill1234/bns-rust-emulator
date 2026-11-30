//! `RaidDungeon.cpp`: the occupying object of a raid dungeon, the constructors of the manager and the
//! property container, and the DB fetch of an unbind property entry.

use std::collections::BTreeMap;

use crate::property_sync::SyncBuffer;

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

/// PDB: `RaidDungeonUnbindPropertyEntry` (size 0x58). Only `Property::buffer[0]` of `_prop` is needed by
/// [`Self::fetch_db`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RaidDungeonUnbindPropertyEntry<'a> {
    /// PDB: `Property::buffer[0]` (the DB sync buffer of `_prop`, +0x08). `None` is a null pointer.
    pub db_sync: Option<SyncBuffer<'a>>,
}

impl RaidDungeonUnbindPropertyEntry<'_> {
    /// PDB: `RaidDungeonUnbindPropertyEntry::FetchDb` (GameDaemon 0x1ab1d0).
    ///
    /// Copies the DB sync buffer (`buffer[0]`) to `buffer` and clears it when `cur_size <= buffer_size`. Returns
    /// the copied byte count, or -1 on a null or small buffer.
    // LIFT: `&mut self` because `SyncBuffer::Copy` with `clear = true` clears `buffer[0]` (C++ mutates through the
    // pointer in a `const` method). ICF folds `SkillEntry::FetchDb` into this body.
    pub fn fetch_db(&mut self, buffer: Option<&mut [u8]>, buffer_size: i16) -> i16 {
        // BUG(fixed): 0x1ab1d0: the C++ reads `sync->curSize` with no null check on `buffer[0]`. Fix: return -1.
        // Client sees: same.
        let Some(sync) = self.db_sync.as_mut() else {
            return -1;
        };
        if sync.cur_size > buffer_size {
            return -1;
        }
        sync.copy(buffer, i64::from(buffer_size).cast_unsigned(), None, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::property_sync::{SyncDef, SyncField};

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

    #[test]
    fn unbind_property_entry_fetch_db_branches() {
        let mut empty_entry = RaidDungeonUnbindPropertyEntry::default();
        let mut out = [0u8; 8];
        assert_eq!(empty_entry.fetch_db(Some(&mut out), 8), -1, "null buffer[0]");

        let def = SyncDef {
            r#type: 1,
            db: true,
            dynamic: true,
            init_update: false,
            init_size: 0,
            init_count: 0,
            max_size: 16,
            fcount: 1,
            field: vec![SyncField::default()],
        };
        let mut sync = SyncBuffer::default();
        assert!(sync.initialize(Some(&def)));
        sync.cur_size = 4;
        sync.cur_count = 1;
        sync.buffer[..4].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);

        let mut entry = RaidDungeonUnbindPropertyEntry { db_sync: Some(sync) };
        assert_eq!(entry.fetch_db(Some(&mut out), 3), -1, "buffer_size too small");
        assert_eq!(entry.db_sync.as_ref().map(|s| s.cur_size), Some(4));
        assert_eq!(entry.fetch_db(None, 8), -1, "null output buffer");
        assert_eq!(entry.db_sync.as_ref().map(|s| s.cur_size), Some(4));

        assert_eq!(entry.fetch_db(Some(&mut out), 8), 4);
        assert_eq!(&out[..4], &[0x11, 0x22, 0x33, 0x44]);
        assert_eq!(entry.db_sync.as_ref().map(|s| s.cur_size), Some(0));
    }
}
