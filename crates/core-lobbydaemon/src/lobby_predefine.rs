//! Shared values of the daemon. C++ file: `LobbyPredefine.cpp`, and the state values of `CliSession::_state`.

use core::fmt;

/// PDB: `CliSession::_state` (an `int`). The high word is the group, the low word is the step.
///
/// LIFT: the PDB has no enum for the values. The constant names give the value. The doc of each constant gives
/// the evidence from the jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CliState(pub i32);

impl CliState {
    /// 1.1: the session has an anonymous lobby-gate presence (`KickJob::kick`, 0x865e0).
    pub const S1_1: Self = Self(0x1_0001);
    /// 1.2: the session has a lobby-gate presence (`KickJob::kick`).
    pub const S1_2: Self = Self(0x1_0002);
    /// 1.3: as 1.2. `CliSession::FetchCharacterInfoList` (0x379b0) accepts it.
    pub const S1_3: Self = Self(0x1_0003);
    /// 2.0: the session is in the lobby (`StartCliSessionWlobbyTokenJob::start`, 0x77910).
    pub const S2_0: Self = Self(0x2_0000);
    /// 3.1: lobby-gate presence, on the way to a game world (`LogoutJob::logout`, 0x97d30).
    pub const S3_1: Self = Self(0x3_0001);
    /// 3.2: as 3.1, with a service location to leave.
    pub const S3_2: Self = Self(0x3_0002);
    /// 3.3: "L2W ok". The logout is absorbed (`LogoutJob::logout`).
    pub const S3_3: Self = Self(0x3_0003);
    /// 4.0: the character plays in a game world (`KickJob::kick`).
    pub const S4_0: Self = Self(0x4_0000);
    /// 5.1: game-world presence; the session can come back with a lobby token
    /// (`InitCliSessionWlobbyTokenJob::init`, 0x54c00).
    pub const S5_1: Self = Self(0x5_0001);
    /// 5.2: "respawned": anonymous lobby-gate presence after a lobby token (`InitCliSessionWlobbyTokenJob::initOk`).
    pub const S5_2: Self = Self(0x5_0002);
    /// 5.3: lobby-gate presence (`KickJob::kick`).
    pub const S5_3: Self = Self(0x5_0003);
    /// 6.0: the session is finished.
    pub const S6_0: Self = Self(0x6_0000);

    /// The high word. PDB: `HIWORD(_state)` in the log calls.
    #[must_use]
    pub const fn group(self) -> i32 {
        (self.0 >> 16) & 0xFFFF
    }

    /// The low word. PDB: `LOWORD(_state)` in the log calls.
    #[must_use]
    pub const fn step(self) -> i32 {
        self.0 & 0xFFFF
    }
}

/// The C++ logs print the state as `%d.%d`.
impl fmt::Display for CliState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.group(), self.step())
    }
}

/// PDB: `GetLobbyGateKickReason` (LobbyDaemon 0x96480). Maps a kick reason to the lobby-gate kick reason.
#[must_use]
pub const fn get_lobby_gate_kick_reason(reason: i32) -> i8 {
    match reason {
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        6 => 6,
        7 => 7,
        8 => 8,
        10 => 9,
        11 => 10,
        12 => 11,
        _ => 0,
    }
}

/// PDB: `GetGameWorldKickReason` (LobbyDaemon 0x96500). Maps a kick reason to the game-world kick reason.
#[must_use]
pub const fn get_game_world_kick_reason(reason: i32) -> i8 {
    match reason {
        1..=12 => {
            // The range holds only small values.
            #[allow(clippy::cast_possible_truncation)]
            let r = reason as i8;
            r
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_state_display_is_group_dot_step() {
        assert_eq!(CliState::S5_2.to_string(), "5.2");
        assert_eq!(CliState::S6_0.to_string(), "6.0");
    }

    #[test]
    fn get_lobby_gate_kick_reason_skips_nine() {
        assert_eq!(get_lobby_gate_kick_reason(8), 8);
        assert_eq!(get_lobby_gate_kick_reason(9), 0);
        assert_eq!(get_lobby_gate_kick_reason(10), 9);
        assert_eq!(get_lobby_gate_kick_reason(12), 11);
        assert_eq!(get_lobby_gate_kick_reason(13), 0);
    }

    #[test]
    fn get_game_world_kick_reason_keeps_range() {
        assert_eq!(get_game_world_kick_reason(9), 9);
        assert_eq!(get_game_world_kick_reason(0), 0);
        assert_eq!(get_game_world_kick_reason(13), 0);
    }
}
