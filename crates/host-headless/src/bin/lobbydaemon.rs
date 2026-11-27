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
//! | `np-port` | `NP_GAME_SERVICE_LINK` | raw | port 2, `RawPacketBufferHandler` |
//!
//! C++ source: `src/Server/LobbyDaemon/LobbyDaemon.cpp`.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use core_lobbydaemon::lobby_db::LobbyDbRunner;
use core_lobbydaemon::{
    ACCOUNT_INVENTORY_LINK, Config, GAMED_LISTENER, LOBBY_GATE_LISTENER, LOBBY_INFO_GATE_LISTENER,
    MANAGE_LISTENER, NP_GAME_SERVICE_LINK, POST_OFFICE_LINK,
};
use host_headless::config::lobbydaemon::LobbyDaemonSection;
use host_headless::config::{bad, short};
use host_headless::crypt::{raw, trusted};
use host_headless::exe::LobbyDaemon;
use host_headless::no_db::NoLobbyDb;
use host_headless::{Error, StackLauncher};

type Core = core_lobbydaemon::LobbyDaemon;

/// Makes the core config from the `[daemon]` section.
fn make_config(file: &LobbyDaemonSection) -> Result<Config, Error> {
    // PDB: `LobbyConfig::Check` (LobbyDaemon 0x98980). The C++ calls it after the load.
    // ❓ The host does not load `ContentsRuleConfig`. `_useBotPriorityQueue` keeps its C++ default (false).
    // LIFT: no core part reads the two lists of the check yet.
    let mut d = file.clone();
    d.check(false).map_err(|reason| Error::Launch(reason.into()))?;
    let d = &d;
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
        enable_auction_escrow_service: d.enable_auction_escrow_service,
        np_game_service_link: NP_GAME_SERVICE_LINK,
        use_info_gate: d.use_info_gate,
        reserved_min_info_gate_wid_range: short(
            "reserved-info-gate-wid-range-min",
            d.reserved_min_info_gate_wid_range,
        )?,
        reserved_max_info_gate_wid_range: short(
            "reserved-info-gate-wid-range-max",
            d.reserved_max_info_gate_wid_range,
        )?,
        // LIFT: the host does not load the daemon info file yet. The table is empty, so each info gate hello
        // fails with `LOBBYINFOGATE_HELLOFAIL_NO_SUCH_INFO_GATE`.
        daemon_info_table: core_lobbydaemon::bl_daemon_info::BLDaemonInfoTable::default(),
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
        grade_level_group_id: d.grade_level_group_id,
        game_grade_key_for_get_level: d.game_grade_key_for_get_level,
        lobby_token_life_time: u64::try_from(d.lobby_token_life_time)
            .map_err(|_| bad("lobby-token-life-time", d.lobby_token_life_time))?,
        // LIFT: the host has no STS codec yet (StsMsgSrv64.dll). The NP channel stays off.
        np: None,
        use_account_inventory: d.use_account_inventory,
        lobby_job_transaction_life_time: d.lobby_job_transaction_life_time,
        world_id: short("lobby-world-id", d.world_id)?,
        timer_interval: u64::try_from(d.timer_interval)
            .map_err(|_| bad("timer-interval", d.timer_interval))?,
        // LIFT: the host has no lobby database (`NoLobbyDb`). The world registry stays empty.
        game_worlds: None,
        world_info_list_update_period: d.world_info_list_update_period,
        game_mileage_effective_duration_in_days: d.game_mileage_effective_duration_in_days,
    })
}

fn main() -> ExitCode {
    let launcher = StackLauncher::<Core, _>::new(|_| LobbyDbRunner { store: NoLobbyDb })
        .listener_crypt(LOBBY_GATE_LISTENER, trusted())
        .listener_crypt(GAMED_LISTENER, trusted())
        .listener_crypt(LOBBY_INFO_GATE_LISTENER, trusted())
        .listener_crypt(MANAGE_LISTENER, trusted())
        .link_crypt(POST_OFFICE_LINK, trusted())
        .link_crypt(ACCOUNT_INVENTORY_LINK, trusted())
        // PDB: port 2 has a `RawPacketBufferHandler` (`LobbyDaemon::initNetwork`). The core does
        // not connect this link and closes each session on it.
        .link_crypt(NP_GAME_SERVICE_LINK, raw());
    host_headless::run::<LobbyDaemon, _>(|file| make_config(&file.daemon), |_, _| Ok(launcher))
}
