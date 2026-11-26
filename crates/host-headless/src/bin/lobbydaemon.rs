//! The LobbyDaemon exe. PDB: `LobbyDaemon::Main`.
//!
//! The binary loads `lobbydaemon.toml`, makes the core config and runs the core
//! `core_lobbydaemon::LobbyDaemon` on `runtime` and `net`.
//!
//! | Socket | Id | First crypt | C++ source (`LobbyDaemon::initNetwork`) |
//! | --- | --- | --- | --- |
//! | `lobby-gate-port` | `LOBBY_GATE_LISTENER` | trusted | port 4, `TrustedPacketBufferHandler` |
//! | `world-port` | `GAMED_LISTENER` | trusted | port 5, `TrustedPacketBufferHandler` |
//! | `info-gate-port` | `LOBBY_INFO_GATE_LISTENER` | trusted | port 6, `TrustedPacketBufferHandler` |
//! | `manage-port` | `MANAGE_LISTENER` | trusted | port 1, `TrustedPacketBufferHandler` |
//! | `post-office-port` | `POST_OFFICE_LINK` | trusted | port 7, `TrustedPacketBufferHandler` |
//! | `account-inventory-port` | `ACCOUNT_INVENTORY_LINK` | trusted | port 3, `TrustedPacketBufferHandler` |
//! | `np-port` | `NP_GAME_SERVICE_LINK` | trusted, see the `// ❓` below | port 2, `RawPacketBufferHandler` |
//!
//! C++ source: `src/Server/LobbyDaemon/LobbyDaemon.cpp`.
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::sync::Arc;

use contract::PacketCrypt;
use core_lobbydaemon::id128::Id128;
use core_lobbydaemon::lobby_db::{LobbyDbRunner, LobbyStore, StoreError};
use core_lobbydaemon::{
    ACCOUNT_INVENTORY_LINK, Config, GAMED_LISTENER, LOBBY_GATE_LISTENER, LOBBY_INFO_GATE_LISTENER,
    MANAGE_LISTENER, NP_GAME_SERVICE_LINK, POST_OFFICE_LINK,
};
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::lobbydaemon::LobbyDaemonSection;
use host_headless::exe::LobbyDaemon;
use host_headless::{Error, StackLauncher};
use net::CryptFactory;

type Core = core_lobbydaemon::LobbyDaemon;

// LIFT: host seam. The host has no database client. Each call gives the C++ `false` result
// of a `LobbyDB` function (`StoreError::Call`). Replace it with the store over the game database.
/// A store with no database.
#[derive(Clone, Copy, Debug)]
struct NoDbStore;

impl LobbyStore for NoDbStore {
    fn update_last_logout(&mut self, _game_account_id: &Id128, _bot_score: i32) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    fn update_last_play_end(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }
}

/// The crypt of a daemon link. PDB: `TrustedPacketBufferHandler`.
fn trusted() -> CryptFactory {
    Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>)
}

/// Changes a C++ `CFG_INT` value to the C++ `short` that the core uses.
///
/// PDB: `LobbyDaemon::initNetwork` gives the wid ranges as `static_cast<short>`.
// BUG(fixed): the C++ cast wraps a value out of range. Fix: such a value is a config error.
// Client sees: same.
fn short(key: &'static str, value: i32) -> Result<i16, Error> {
    i16::try_from(value).map_err(|_| Error::ConfigValue {
        key,
        value: i64::from(value),
    })
}

/// Makes the core config from the `[daemon]` section.
fn make_config(d: &LobbyDaemonSection) -> Result<Config, Error> {
    // LIFT: one warning for each host seam.
    tracing::warn!("[lobbyd], no database in this host: each db call gives the fail result");
    // LIFT: host seam. PDB: `LobbyDaemon::SetTimeZoneBias` reads `GetTimeZoneInformation`.
    // `std` has no time zone call, thus the bias is 0 (UTC).
    tracing::warn!("[lobbyd], SetTimeZoneBias, the host has no time zone source: bias(minutes):0");
    Ok(Config {
        lobby_gate_listener: LOBBY_GATE_LISTENER,
        gamed_listener: GAMED_LISTENER,
        lobby_info_gate_listener: LOBBY_INFO_GATE_LISTENER,
        manage_listener: MANAGE_LISTENER,
        account_inventory_link: ACCOUNT_INVENTORY_LINK,
        post_office_link: POST_OFFICE_LINK,
        np_game_service_link: NP_GAME_SERVICE_LINK,
        reserved_min_lobby_gate_wid_range: short(
            "reserved-lobby-gate-wid-range-min",
            d.reserved_min_lobby_gate_wid_range,
        )?,
        reserved_max_lobby_gate_wid_range: short(
            "reserved-lobby-gate-wid-range-max",
            d.reserved_max_lobby_gate_wid_range,
        )?,
        reserved_min_game_world_wid_range: short(
            "reserved-game-world-wid-range-min",
            d.reserved_min_game_world_wid_range,
        )?,
        reserved_max_game_world_wid_range: short(
            "reserved-game-world-wid-range-max",
            d.reserved_max_game_world_wid_range,
        )?,
        time_zone_bias: 0,
        use_grade: d.use_grade,
        use_grade_level: d.use_grade_level,
        enable_reload_grade_while_return_to_lobby: d.enable_reload_grade_while_return_to_lobby,
        lobby_token_life_time: u64::try_from(d.lobby_token_life_time).map_err(|_| Error::ConfigValue {
            key: "lobby-token-life-time",
            value: i64::from(d.lobby_token_life_time),
        })?,
    })
}

fn main() -> ExitCode {
    let launcher = StackLauncher::<Core, _>::new(|_| LobbyDbRunner { store: NoDbStore })
        .listener_crypt(LOBBY_GATE_LISTENER, trusted())
        .listener_crypt(GAMED_LISTENER, trusted())
        .listener_crypt(LOBBY_INFO_GATE_LISTENER, trusted())
        .listener_crypt(MANAGE_LISTENER, trusted())
        .link_crypt(POST_OFFICE_LINK, trusted())
        .link_crypt(ACCOUNT_INVENTORY_LINK, trusted())
        // ❓ The C++ NP port has a `RawPacketBufferHandler`. The `crypto` crate has no such
        // crypt. The core does not connect this link and closes each session on it.
        .link_crypt(NP_GAME_SERVICE_LINK, trusted());
    host_headless::run::<LobbyDaemon, _>(|file| make_config(&file.daemon), |_, _| Ok(launcher))
}
