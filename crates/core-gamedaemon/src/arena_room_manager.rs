//! `ArenaRoomManager_h.cpp` (lift file `arenaroommanager_h.cpp`): the constant getters of the arena rooms.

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
}
