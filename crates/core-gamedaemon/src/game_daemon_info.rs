//! `GameDaemon.cpp`: the server id, the log address, the random store state, the season contents test and the
//! names. Also `GetNPCustomProtocolStr` and `OpenQuest::getDaemonUpTimeSec`.

use crate::game_daemon::GameDaemon;

/// The `GameDaemon` fields that the functions of this module read.
// LIFT: `GameDaemon` is `Copy`. These fields have their own struct.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameDaemonWorld {
    /// PDB: `GameDaemonConfig::_allowClientIPAddressInLogs` (through `GameDaemon::config`).
    pub allow_client_ip_address_in_logs: bool,
    /// PDB: `GameDaemon::_worldClusterId` (+0x152D2).
    pub world_cluster_id: i16,
    /// PDB: `GameDaemon::_worldId` (+0x1533C).
    pub world_id: u32,
    /// PDB: `GameDaemon::_randomStoreServiceStates` (+0x15350). `None` is a null pointer.
    pub random_store_service_states: Option<[i32; 2]>,
    /// PDB: `SeasonContentsTypes::_typeList` (through `GameDaemon::seasonContentsTypes`), sorted. `None` is a
    /// null pointer.
    pub season_contents_types: Option<Vec<i8>>,
}

impl GameDaemonWorld {
    /// PDB: `GameDaemon::GetAddressStringWForLogs` (GameDaemon 0x343910).
    ///
    /// The dotted address. The config can hide the client address: then the text is `0.0.0.0`.
    // LIFT: the C++ tests `GamedInstance` and `config` for null. The port has the config always.
    pub fn get_address_string_w_for_logs(&self, addr: u32) -> String {
        let addr = if self.allow_client_ip_address_in_logs {
            addr
        } else {
            0
        };
        crate::daemon::address_string(addr)
    }

    /// PDB: `GameDaemon::GetRandomStoreServiceState` (GameDaemon 0x340e70). Store number 1 or 2, else 0.
    pub fn get_random_store_service_state(&self, random_store_number: i8) -> i32 {
        let Some(states) = self.random_store_service_states else {
            return 0;
        };
        match random_store_number {
            1 => states[0],
            2 => states[1],
            _ => 0,
        }
    }

    /// PDB: `GameDaemon::GetServerIdForDaemon` (GameDaemon 0x340ea0).
    ///
    /// An arena daemon gives `arena id + 10000`. Else the world cluster id.
    pub fn get_server_id_for_daemon(&self, daemon: &GameDaemon) -> i16 {
        if daemon.arena_enabled && daemon.arena_id != 0 {
            return arena_server_id(daemon.arena_id);
        }
        self.world_cluster_id
    }

    /// PDB: `GameDaemon::GetServerIdForNPChat` (GameDaemon 0x340ee0). The C++ does not read the server type.
    ///
    /// An arena daemon gives `arena id + 10000`. Else the world id.
    pub fn get_server_id_for_np_chat(&self, daemon: &GameDaemon, game_server_type: i8) -> i16 {
        let _ = game_server_type;
        if daemon.arena_enabled && daemon.arena_id != 0 {
            return arena_server_id(daemon.arena_id);
        }
        // PARITY: the C++ casts the world id to short.
        #[allow(clippy::cast_possible_truncation)]
        let id = self.world_id as i16;
        id
    }

    /// PDB: `GameDaemon::NotCheckToPlayInWeek` (GameDaemon 0x343650).
    ///
    /// True when the type (1..=15) is in the sorted list. The C++ inlines `SeasonContentsTypes::IsExist`
    /// (a binary search).
    pub fn not_check_to_play_in_week(&self, season_contents_type: i8) -> bool {
        let Some(list) = &self.season_contents_types else {
            return false;
        };
        if season_contents_type <= 0 || season_contents_type >= 16 {
            return false;
        }
        list.binary_search(&season_contents_type).is_ok()
    }
}

/// LIFT: the inline `arenaId + 10000` of the server id functions. The C++ cast to short wraps.
fn arena_server_id(arena_id: i32) -> i16 {
    #[allow(clippy::cast_possible_truncation)]
    let id = arena_id.wrapping_add(10_000) as i16;
    id
}

/// PDB: `GameDaemon::ServiceName` (GameDaemon 0x343030).
pub const fn game_daemon_service_name() -> &'static str {
    "BnS gamed"
}

/// PDB: `NPCustomProtocolType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum NpCustomProtocolType {
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_INVALID`.
    #[default]
    Invalid = 0,
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_GAME`.
    Game = 1,
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_WORLD`.
    World = 2,
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_GAMEWAREHOUSE`.
    GameWarehouse = 3,
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_AUCTION`.
    Auction = 4,
    /// PDB: `NP_CUSTOM_PROTOCOL_TYPE_GAMEGROUP`.
    GameGroup = 5,
}

/// PDB: `GetNPCustomProtocolStr` (GameDaemon 0x16f4e0).
pub fn get_np_custom_protocol_str(kind: NpCustomProtocolType) -> &'static str {
    match kind {
        NpCustomProtocolType::Game => "Srv2Game",
        NpCustomProtocolType::World => "Srv2World",
        NpCustomProtocolType::GameWarehouse => "Srv2GameWarehouse",
        NpCustomProtocolType::Auction => "Srv2GameAuction",
        NpCustomProtocolType::GameGroup => "Srv2GameGroup",
        NpCustomProtocolType::Invalid => "Invalid",
    }
}

/// PDB: `OpenQuest::getDaemonUpTimeSec` (GameDaemon 0x454d30).
///
/// `up_tick` is `GetTickCount64() - Daemon::StartSystemTick64` (ms).
pub fn open_quest_get_daemon_up_time_sec(up_tick: i64) -> i32 {
    // PARITY: the C++ casts the seconds to `long` (32 bits).
    #[allow(clippy::cast_possible_truncation)]
    let sec = (up_tick / 1000) as i32;
    sec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_for_logs_hides_when_not_allowed() {
        let addr = u32::from_le_bytes([10, 1, 2, 3]);
        let mut w = GameDaemonWorld {
            allow_client_ip_address_in_logs: true,
            ..GameDaemonWorld::default()
        };
        assert_eq!(w.get_address_string_w_for_logs(addr), "10.1.2.3");
        w.allow_client_ip_address_in_logs = false;
        assert_eq!(w.get_address_string_w_for_logs(addr), "0.0.0.0");
    }

    #[test]
    fn random_store_state_branches() {
        let mut w = GameDaemonWorld::default();
        assert_eq!(w.get_random_store_service_state(1), 0);
        w.random_store_service_states = Some([5, 6]);
        assert_eq!(w.get_random_store_service_state(1), 5);
        assert_eq!(w.get_random_store_service_state(2), 6);
        assert_eq!(w.get_random_store_service_state(0), 0);
        assert_eq!(w.get_random_store_service_state(3), 0);
    }

    #[test]
    fn server_ids_arena_and_world() {
        let w = GameDaemonWorld {
            world_cluster_id: 7,
            world_id: 0x1_0009,
            ..GameDaemonWorld::default()
        };
        let arena = GameDaemon {
            arena_enabled: true,
            arena_id: 3,
            ..GameDaemon::default()
        };
        let no_id = GameDaemon {
            arena_enabled: true,
            arena_id: 0,
            ..GameDaemon::default()
        };
        let world = GameDaemon {
            arena_enabled: false,
            arena_id: 3,
            ..GameDaemon::default()
        };
        assert_eq!(w.get_server_id_for_daemon(&arena), 10_003);
        assert_eq!(w.get_server_id_for_daemon(&no_id), 7);
        assert_eq!(w.get_server_id_for_daemon(&world), 7);
        assert_eq!(w.get_server_id_for_np_chat(&arena, 0), 10_003);
        assert_eq!(w.get_server_id_for_np_chat(&no_id, 0), 9);
        assert_eq!(w.get_server_id_for_np_chat(&world, 1), 9);
    }

    #[test]
    fn not_check_to_play_in_week_branches() {
        let mut w = GameDaemonWorld::default();
        assert!(!w.not_check_to_play_in_week(3));
        w.season_contents_types = Some(vec![1, 3, 15]);
        assert!(w.not_check_to_play_in_week(3));
        assert!(w.not_check_to_play_in_week(15));
        assert!(!w.not_check_to_play_in_week(4));
        assert!(!w.not_check_to_play_in_week(0));
        assert!(!w.not_check_to_play_in_week(16));
    }

    #[test]
    fn names_and_up_time() {
        assert_eq!(game_daemon_service_name(), "BnS gamed");
        let got: Vec<&str> = [
            NpCustomProtocolType::Invalid,
            NpCustomProtocolType::Game,
            NpCustomProtocolType::World,
            NpCustomProtocolType::GameWarehouse,
            NpCustomProtocolType::Auction,
            NpCustomProtocolType::GameGroup,
        ]
        .into_iter()
        .map(get_np_custom_protocol_str)
        .collect();
        assert_eq!(
            got,
            [
                "Invalid",
                "Srv2Game",
                "Srv2World",
                "Srv2GameWarehouse",
                "Srv2GameAuction",
                "Srv2GameGroup"
            ]
        );
        assert_eq!(open_quest_get_daemon_up_time_sec(12_999), 12);
    }
}
