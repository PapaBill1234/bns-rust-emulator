//! `ArenaRoomManager_h.cpp` (lift file `arenaroommanager_h.cpp`): the getters of the arena rooms.

/// PDB: `ArenaRoom`. Only the constant getter of the base class is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaRoom;

impl ArenaRoom {
    /// PDB: `ArenaRoom::GetArenaPortalPublicRaidModeType` (GameDaemon 0x27b20).
    // ❓ The PDB enumerator name is not looked up. 6 is the value of the original.
    pub fn get_arena_portal_public_raid_mode_type(&self) -> i8 {
        6
    }
}

/// PDB: `ArenaDungeonRoom`. Only the constant getter is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaDungeonRoom;

impl ArenaDungeonRoom {
    /// PDB: `ArenaDungeonRoom::GetArenaAttraction` (GameDaemon 0x66a1a0).
    // ❓ The PDB enumerator name is not looked up. 2 is the value of the original.
    pub fn get_arena_attraction(&self) -> i8 {
        2
    }
}

/// LIFT: by-value copy of the `Data::InterDungeonListRecord` fields that the ported code reads. The C++ keeps a
/// `Data::InterDungeonListRecordPtr`. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InterDungeonListRecord {
    /// PDB: `Data::InterDungeonListRecord::public_raid` (+0x30).
    pub public_raid: u64,
}

/// PDB: `ArenaPublicRaidRoom`.
///
/// LIFT: only the fields that the ported functions use. The other fields (base `ArenaDungeonRoom`) come with
/// later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaPublicRaidRoom {
    /// PDB: `ArenaPublicRaidRoom::_reservePcCount`.
    ///
    /// LIFT: the C++ uses `_InterlockedCompareExchange`. One shard owns the room, thus a plain field is enough.
    pub reserve_pc_count: i32,
    /// PDB: `ArenaDungeonRoom::_interDungeonList` (+0xD378). `None` is a null record pointer.
    pub inter_dungeon_list: Option<InterDungeonListRecord>,
    /// PDB: `ArenaPublicRaidRoom::_arenaPortalPublicRaidModeType` (+0xD380).
    pub arena_portal_public_raid_mode_type: i8,
}

impl ArenaPublicRaidRoom {
    /// PDB: `ArenaPublicRaidRoom::SetPublicRaidReservePcCount` (GameDaemon 0x27b30).
    ///
    /// The compare and exchange writes `count` only when the current value is 0.
    pub fn set_public_raid_reserve_pc_count(&mut self, count: i32) {
        if self.reserve_pc_count == 0 {
            self.reserve_pc_count = count;
        }
    }

    /// PDB: `ArenaPublicRaidRoom::IsSetPublicRaidReservePcCount` (GameDaemon 0x27b40).
    pub fn is_set_public_raid_reserve_pc_count(&self) -> bool {
        self.reserve_pc_count != 0
    }

    /// PDB: `ArenaPublicRaidRoom::GetPublicRaidKey` (GameDaemon 0x27b80). A null record gives 0.
    pub fn get_public_raid_key(&self) -> u64 {
        match &self.inter_dungeon_list {
            Some(record) => record.public_raid,
            None => 0,
        }
    }

    /// PDB: `ArenaPublicRaidRoom::GetArenaPortalPublicRaidModeType` (GameDaemon 0x27ba0).
    pub fn get_arena_portal_public_raid_mode_type(&self) -> i8 {
        self.arena_portal_public_raid_mode_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_arena_portal_public_raid_mode_type_value() {
        assert_eq!(ArenaRoom.get_arena_portal_public_raid_mode_type(), 6);
    }

    #[test]
    fn get_arena_attraction_value() {
        assert_eq!(ArenaDungeonRoom.get_arena_attraction(), 2);
    }

    #[test]
    fn set_public_raid_reserve_pc_count_when_zero() {
        let mut room = ArenaPublicRaidRoom::default();
        assert!(!room.is_set_public_raid_reserve_pc_count());
        room.set_public_raid_reserve_pc_count(12);
        assert_eq!(room.reserve_pc_count, 12);
        assert!(room.is_set_public_raid_reserve_pc_count());
    }

    #[test]
    fn set_public_raid_reserve_pc_count_when_set_keeps_value() {
        let mut room = ArenaPublicRaidRoom {
            reserve_pc_count: 5,
            ..ArenaPublicRaidRoom::default()
        };
        room.set_public_raid_reserve_pc_count(12);
        assert_eq!(room.reserve_pc_count, 5);
    }

    #[test]
    fn get_public_raid_key_null_record() {
        assert_eq!(ArenaPublicRaidRoom::default().get_public_raid_key(), 0);
    }

    #[test]
    fn get_public_raid_key_record() {
        let room = ArenaPublicRaidRoom {
            inter_dungeon_list: Some(InterDungeonListRecord {
                public_raid: 0x1_0000_0002,
            }),
            ..ArenaPublicRaidRoom::default()
        };
        assert_eq!(room.get_public_raid_key(), 0x1_0000_0002);
    }

    #[test]
    fn get_arena_portal_public_raid_mode_type_field() {
        let room = ArenaPublicRaidRoom {
            arena_portal_public_raid_mode_type: 3,
            ..ArenaPublicRaidRoom::default()
        };
        assert_eq!(room.get_arena_portal_public_raid_mode_type(), 3);
    }
}
