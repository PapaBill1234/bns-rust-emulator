//! `ArenaRoomManager.cpp` and `GameArenaLobbyManager.cpp`: the otp, the session timer, the disconnected
//! session and the lobby manager constructor.

use crate::arena_room_manager::ArenaPublicRaidRoom;
use crate::wide::wcsncpy;
use contract::wire::{DecodeError, Reader};

impl ArenaPublicRaidRoom {
    /// PDB: `ArenaPublicRaidRoom::GetPcContentsType` (GameDaemon 0x4a500).
    ///
    /// Modes 1 to 4 give 4 (battle royal), else 1 (normal).
    // ❓ the PDB enumerator names of the public raid mode and of `PcContentsTypeType` are not looked up.
    pub fn get_pc_contents_type(&self) -> i8 {
        if (1..=4).contains(&self.arena_portal_public_raid_mode_type) {
            4
        } else {
            1
        }
    }
}

/// PDB: `ArenaRoomManager` (only the otp seed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaRoomManagerOtp {
    /// PDB: `ArenaRoomManager::_otpSeed`.
    pub otp_seed: u64,
}

impl ArenaRoomManagerOtp {
    /// PDB: `ArenaRoomManager::IssueOtp` (GameDaemon 0x4a900).
    ///
    /// The next seed. The value 0 (`ArenaRoom::INVALID_OTP`) is skipped with an error log.
    // LIFT: the C++ uses `_InterlockedIncrement64`. The caller holds `&mut`.
    pub fn issue_otp(&mut self) -> u64 {
        self.otp_seed = self.otp_seed.wrapping_add(1);
        let mut otp = self.otp_seed;
        if otp == 0 {
            self.otp_seed = self.otp_seed.wrapping_add(1);
            otp = self.otp_seed;
            tracing::error!("[arena-room-manager], otp overflow");
        }
        otp
    }
}

/// PDB: `ArenaSessionTimer::State`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ArenaSessionTimerState {
    /// PDB: `ArenaSessionTimer::STATE_NONE`.
    #[default]
    None = 0,
    /// PDB: `ArenaSessionTimer::STATE_DST`.
    Dst = 1,
    /// PDB: `ArenaSessionTimer::STATE_RDST`.
    Rdst = 2,
}

/// PDB: `ArenaSessionTimer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArenaSessionTimer {
    /// PDB: `ArenaSessionTimer::_touchTime`.
    pub touch_time: i64,
    /// PDB: `ArenaSessionTimer::_pcDbId`.
    pub pc_db_id: i64,
    /// PDB: `ArenaSessionTimer::_reserveKey`.
    pub reserve_key: i64,
    /// PDB: `ArenaSessionTimer::_state`.
    pub state: ArenaSessionTimerState,
    /// PDB: `ArenaSessionTimer::_name`.
    pub name: [u16; 33],
}

impl ArenaSessionTimer {
    /// PDB: `ArenaSessionTimer::ArenaSessionTimer` (GameDaemon 0x4ac20).
    ///
    /// `now` is `_time64(nullptr)`. A null name gives an empty name.
    pub fn new(now: i64, pc_db_id: i64, reserve_key: i64, name: Option<&[u16]>) -> Self {
        let mut timer = Self {
            touch_time: now,
            pc_db_id,
            reserve_key,
            state: ArenaSessionTimerState::Dst,
            name: [0; 33],
        };
        if let Some(name) = name {
            wcsncpy(&mut timer.name, name);
        }
        timer
    }
}

/// PDB: `DisconnectedArenaSessionInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisconnectedArenaSessionInfo {
    /// PDB: `DisconnectedArenaSessionInfo::_disconnectedTime`.
    pub disconnected_time: i64,
    /// PDB: `DisconnectedArenaSessionInfo::_pcDbId`.
    pub pc_db_id: u64,
    /// PDB: `DisconnectedArenaSessionInfo::_teamId`.
    pub team_id: u64,
    /// PDB: `DisconnectedArenaSessionInfo::_partyId`.
    pub party_id: u64,
    /// PDB: `DisconnectedArenaSessionInfo::_reserveKey`.
    pub reserve_key: u64,
    /// PDB: `DisconnectedArenaSessionInfo::_worldId`.
    pub world_id: i32,
    /// PDB: `DisconnectedArenaSessionInfo::_arenaId`.
    pub arena_id: i32,
    /// PDB: `DisconnectedArenaSessionInfo::_zoneId`.
    pub zone_id: u64,
    /// PDB: `DisconnectedArenaSessionInfo::_geoZoneId`.
    pub geo_zone_id: u32,
    /// PDB: `DisconnectedArenaSessionInfo::_moveType`.
    pub move_type: i8,
    /// PDB: `DisconnectedArenaSessionInfo::_gameMode`.
    pub game_mode: i8,
    /// PDB: `DisconnectedArenaSessionInfo::_name`.
    pub name: [u16; 33],
}

impl Default for DisconnectedArenaSessionInfo {
    fn default() -> Self {
        Self {
            disconnected_time: 0,
            pc_db_id: 0,
            team_id: 0,
            party_id: 0,
            reserve_key: 0,
            world_id: 0,
            arena_id: 0,
            zone_id: 0,
            geo_zone_id: 0,
            move_type: 0,
            game_mode: 0,
            name: [0; 33],
        }
    }
}

impl DisconnectedArenaSessionInfo {
    /// PDB: `DisconnectedArenaSessionInfo::Init` (GameDaemon 0x4acd0). A null source changes nothing.
    pub fn init(&mut self, session_info: Option<&Self>) {
        let Some(src) = session_info else {
            return;
        };
        self.disconnected_time = src.disconnected_time;
        self.pc_db_id = src.pc_db_id;
        self.team_id = src.team_id;
        self.party_id = src.party_id;
        self.reserve_key = src.reserve_key;
        self.world_id = src.world_id;
        self.arena_id = src.arena_id;
        self.zone_id = src.zone_id;
        self.geo_zone_id = src.geo_zone_id;
        self.move_type = src.move_type;
        self.game_mode = src.game_mode;
        wcsncpy(&mut self.name, &src.name);
    }

    /// PDB: `DisconnectedArenaSessionInfo::Decompose` (GameDaemon 0x4ae50). It reads the 13 fields of the
    /// session and gives `true` when the packet decompose used 1 byte or more.
    ///
    /// The field order: `_disconnectedTime`, `_pcDbId`, `_name` (33 units with the 0), `_teamId`, `_partyId`,
    /// `_reserveKey`, `_worldId`, `_arenaId`, `_zoneId`, `_geoZoneId`, `_moveType`, `_gameMode`, then a byte that
    /// the C++ reads into a local and does not use.
    // LIFT: `Packet::Decompose` is `contract::wire::Reader` (rules of card r4-shared). As in the C++, the fields
    // before a bad field stay set.
    // ❓ The format string comes from the caller (no lifted caller). The port reads the field types of the C++
    // arguments: `q`, `q`, `s`, `q`, `q`, `q`, `d`, `d`, `q`, `d`, `c`, `c`, `c`.
    pub fn decompose(&mut self, r: &mut Reader<'_>) -> bool {
        let start = r.pos();
        let ok = self.decompose_fields(r).is_ok();
        ok && r.pos() > start
    }

    /// LIFT: the field reads of `decompose` in turn. The first bad field stops the reads.
    fn decompose_fields(&mut self, r: &mut Reader<'_>) -> Result<(), DecodeError> {
        self.disconnected_time = r.i64()?;
        self.pc_db_id = r.u64()?;
        let name: Vec<u16> = r.wstr_max(self.name.len() - 1)?.units().collect();
        wcsncpy(&mut self.name, &name);
        self.team_id = r.u64()?;
        self.party_id = r.u64()?;
        self.reserve_key = r.u64()?;
        self.world_id = r.i32()?;
        self.arena_id = r.i32()?;
        self.zone_id = r.u64()?;
        self.geo_zone_id = r.u32()?;
        self.move_type = r.i8()?;
        self.game_mode = r.i8()?;
        let _attraction = r.i8()?;
        Ok(())
    }
}

/// PDB: `GameArenaLobbyManager` (the fields that the constructor sets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameArenaLobbyManager {
    /// PDB: `GameArenaLobbyManager::_worldIdCount`.
    pub world_id_count: i16,
    /// PDB: `GameArenaLobbyManager::_channels`. False is a null pointer.
    // LIFT: the channel objects come with a later card. Only the null state is kept.
    pub has_channels: bool,
    /// PDB: `GameArenaLobbyManager::_connectedArenaLobbyId`.
    pub connected_arena_lobby_id: u32,
    /// PDB: `GameArenaLobbyManager::_isInitializeGuildInfo`.
    pub is_initialize_guild_info: bool,
    /// PDB: `GameArenaLobbyManager::_worldIds`.
    pub world_ids: [i16; 50],
    /// PDB: `GameArenaLobbyManager::_connectedWorld`.
    pub connected_world: [bool; 50],
}

impl GameArenaLobbyManager {
    /// PDB: `GameArenaLobbyManager::GameArenaLobbyManager` (GameDaemon 0xd3000). All fields are 0.
    pub const fn new() -> Self {
        Self {
            world_id_count: 0,
            has_channels: false,
            connected_arena_lobby_id: 0,
            is_initialize_guild_info: false,
            world_ids: [0; 50],
            connected_world: [false; 50],
        }
    }
}

impl Default for GameArenaLobbyManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    #[test]
    fn pc_contents_type_branches() {
        let mut room = ArenaPublicRaidRoom::default();
        assert_eq!(room.get_pc_contents_type(), 1);
        for mode in 1..=4 {
            room.arena_portal_public_raid_mode_type = mode;
            assert_eq!(room.get_pc_contents_type(), 4);
        }
        room.arena_portal_public_raid_mode_type = 5;
        assert_eq!(room.get_pc_contents_type(), 1);
    }

    #[test]
    fn issue_otp_skips_zero() {
        let mut m = ArenaRoomManagerOtp { otp_seed: 4 };
        assert_eq!(m.issue_otp(), 5);
        m.otp_seed = u64::MAX;
        assert_eq!(m.issue_otp(), 1);
        assert_eq!(m.otp_seed, 1);
    }

    #[test]
    fn session_timer_name_and_null() {
        let t = ArenaSessionTimer::new(100, 1, 2, Some(&utf16("pc")));
        assert_eq!((t.touch_time, t.pc_db_id, t.reserve_key), (100, 1, 2));
        assert_eq!(t.state, ArenaSessionTimerState::Dst);
        assert_eq!(&t.name[..3], &[112, 99, 0]);
        let t = ArenaSessionTimer::new(0, 0, 0, None);
        assert_eq!(t.name[0], 0);
    }

    #[test]
    fn disconnected_init_copies_or_keeps() {
        let mut src = DisconnectedArenaSessionInfo {
            disconnected_time: 9,
            pc_db_id: 1,
            team_id: 2,
            party_id: 3,
            reserve_key: 4,
            world_id: 5,
            arena_id: 6,
            zone_id: 7,
            geo_zone_id: 8,
            move_type: 1,
            game_mode: 2,
            ..DisconnectedArenaSessionInfo::default()
        };
        wcsncpy(&mut src.name, &utf16("n"));
        let mut dst = DisconnectedArenaSessionInfo::default();
        dst.init(None);
        assert_eq!(dst, DisconnectedArenaSessionInfo::default());
        dst.init(Some(&src));
        assert_eq!(dst, src);
    }

    #[test]
    fn disconnected_decompose_reads_fields() {
        let mut buf = Vec::new();
        let mut w = contract::wire::Writer::new(&mut buf, 4000);
        w.i64(-5)
            .and_then(|w| w.u64(7))
            .and_then(|w| w.wstr_from_str("kim"))
            .unwrap();
        w.u64(1).and_then(|w| w.u64(2)).and_then(|w| w.u64(3)).unwrap();
        w.i32(4).and_then(|w| w.i32(5)).and_then(|w| w.u64(6)).unwrap();
        w.u32(8)
            .and_then(|w| w.i8(1))
            .and_then(|w| w.i8(2))
            .and_then(|w| w.i8(9))
            .unwrap();
        let mut info = DisconnectedArenaSessionInfo::default();
        assert!(info.decompose(&mut Reader::new(&buf)));
        assert_eq!((info.disconnected_time, info.pc_db_id, info.team_id), (-5, 7, 1));
        assert_eq!((info.party_id, info.reserve_key, info.world_id), (2, 3, 4));
        assert_eq!((info.arena_id, info.zone_id, info.geo_zone_id), (5, 6, 8));
        assert_eq!((info.move_type, info.game_mode), (1, 2));
        assert_eq!(&info.name[..4], &[107, 105, 109, 0]);
        // A cut packet fails. The fields before the cut stay set.
        let mut cut = DisconnectedArenaSessionInfo::default();
        assert!(!cut.decompose(&mut Reader::new(&buf[..20])));
        assert_eq!((cut.disconnected_time, cut.pc_db_id, cut.team_id), (-5, 7, 0));
    }

    #[test]
    fn lobby_manager_is_zero() {
        let m = GameArenaLobbyManager::default();
        assert_eq!(m.world_id_count, 0);
        assert!(!m.has_channels && !m.is_initialize_guild_info);
        assert_eq!(m.connected_arena_lobby_id, 0);
        assert!(m.world_ids.iter().all(|&w| w == 0));
        assert!(m.connected_world.iter().all(|&c| !c));
    }
}
