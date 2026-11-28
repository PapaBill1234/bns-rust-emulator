//! `ArenaLobbyCommon.cpp` (lift file `arenalobbycommon.cpp`): the arena game mode checks of `ArenaLobbyRoomUtil`.

/// PDB: `ArenaLobbyRoomUtil`. A class with static functions only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaLobbyRoomUtil;

impl ArenaLobbyRoomUtil {
    /// PDB: `ArenaLobbyRoomUtil::IsDungeonGameMode` (GameDaemon 0x49390).
    // ❓ The PDB enumerator names of the arena dungeon game modes are not looked up. 1 to 3 are dungeon modes.
    pub fn is_dungeon_game_mode(arena_dungeon_game_mode: i8) -> bool {
        arena_dungeon_game_mode > 0 && arena_dungeon_game_mode <= 3
    }

    /// PDB: `ArenaLobbyRoomUtil::IsPartyBattleFieldGameMode` (GameDaemon 0x493a0).
    // ❓ 4 to 6 are the party battle field modes (enumerator names not looked up).
    pub fn is_party_battle_field_game_mode(arena_dungeon_game_mode: i8) -> bool {
        (4..=6).contains(&arena_dungeon_game_mode)
    }

    /// PDB: `ArenaLobbyRoomUtil::IsPublicRaidGameMode` (GameDaemon 0x493b0).
    // ❓ 7, 8 and 10 are the public raid modes (enumerator names not looked up).
    pub fn is_public_raid_game_mode(arena_dungeon_game_mode: i8) -> bool {
        arena_dungeon_game_mode >= 7 && (arena_dungeon_game_mode <= 8 || arena_dungeon_game_mode == 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_dungeon_game_mode_cases() {
        let yes: Vec<i8> = (-2..=12)
            .filter(|m| ArenaLobbyRoomUtil::is_dungeon_game_mode(*m))
            .collect();
        assert_eq!(yes, vec![1, 2, 3]);
    }

    #[test]
    fn is_party_battle_field_game_mode_cases() {
        let yes: Vec<i8> = (-2..=12)
            .filter(|m| ArenaLobbyRoomUtil::is_party_battle_field_game_mode(*m))
            .collect();
        assert_eq!(yes, vec![4, 5, 6]);
    }

    #[test]
    fn is_public_raid_game_mode_cases() {
        let yes: Vec<i8> = (-2..=12)
            .filter(|m| ArenaLobbyRoomUtil::is_public_raid_game_mode(*m))
            .collect();
        assert_eq!(yes, vec![7, 8, 10]);
    }
}
