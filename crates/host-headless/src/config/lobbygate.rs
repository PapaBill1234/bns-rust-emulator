//! The `[daemon]` section of `lobbygate.toml`.
//!
//! PDB: `LobbyGateConfig::_Def` (bns-lift `src/Server/LobbyGate/LobbyGateConfig.cpp`). Each field is one row of
//! the C++ table: the PDB member name in Rust case, the C++ key as the TOML key and
//! the C++ default. The doc line gives the C++ description text.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use proto::client::DialectId;
use serde::{Deserialize, Serialize};

/// The value of `client_dialect`: the client wire of the client port.
// LIFT: not a C++ key. The C++ server has one client build. Plan: `docs/plan/client-167-target.md` step 4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientDialectName {
    /// `"kr167"`: the 2016 KR client 0.0.167.5864. The default.
    #[default]
    Kr167,
    /// `"r2019"`: the client wire of the 2019 server lift. The test reference.
    R2019,
}

impl ClientDialectName {
    /// Gives the dialect id of the core config.
    #[must_use]
    pub const fn id(self) -> DialectId {
        match self {
            Self::Kr167 => DialectId::Kr167,
            Self::R2019 => DialectId::R2019,
        }
    }
}

/// PDB: `LobbyGateConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LobbyGateSection {
    // ---- path ----
    /// PDB: `LobbyGateConfig::_rootPath`. C++ text: "full root path".
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `LobbyGateConfig::_logPath`. C++ text: "full log path".
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `LobbyGateConfig::_configPath`. C++ text: "full config path".
    #[serde(rename = "config-path")]
    pub config_path: PathBuf,
    // ---- certification ----
    /// PDB: `LobbyGateConfig::_certFile`. C++ text: "certification file path".
    #[serde(rename = "cert")]
    pub cert_file: String,
    // ---- system configuration ----
    /// PDB: `LobbyGateConfig::_workerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `LobbyGateConfig::_maxClientSession`. C++ text: "0 is default = 200000".
    #[serde(rename = "max-client")]
    pub max_client_session: i32,
    /// PDB: `LobbyGateConfig::_dumpType`. C++ text: "0: no dump, 1: minimal dump(default), 2: full dump".
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `LobbyGateConfig::_timerInterval`. C++ text: "interval of timer(msec)".
    #[serde(rename = "timer-interval")]
    pub timer_interval: i32,
    /// PDB: `LobbyGateConfig::_timerMaxTime`. C++ text: "max time of timer(sec)".
    #[serde(rename = "timer-max-time")]
    pub timer_max_time: i32,
    /// PDB: `LobbyGateConfig::_initCliSessionCount`. C++ text: "0 means no preparance of client session".
    #[serde(rename = "init-client-session-count")]
    pub init_cli_session_count: i32,
    /// PDB: `LobbyGateConfig::_cliSessionHashCount`. C++ text: "client session hash count".
    #[serde(rename = "client-session-hash-count")]
    pub cli_session_hash_count: i32,
    /// PDB: `LobbyGateConfig::_predefinedWorldId`. C++ text: "predefined world id".
    #[serde(rename = "predefined-world-id")]
    pub predefined_world_id: i32,
    /// PDB: `LobbyGateConfig::_closeTimeout`. C++ text: "client session close timeout(msec). 0 means no timeout".
    #[serde(rename = "client-close-timeout")]
    pub close_timeout: i32,
    // ---- network configuration ----
    /// PDB: `LobbyGateConfig::_internalPort`. C++ text: "lobbygate access port".
    #[serde(rename = "internal-port")]
    pub internal_port: i32,
    /// PDB: `LobbyGateConfig::_clientPort`. C++ text: "client port".
    #[serde(rename = "client-port")]
    pub client_port: i32,
    /// The client wire of the client port: `"kr167"` (default) or `"r2019"`.
    /// Not a C++ key. Another value is a config error.
    pub client_dialect: ClientDialectName,
    /// PDB: `LobbyGateConfig::_lobbyAddr`. C++ text: "lobby daemon ip address".
    #[serde(rename = "lobby-daemon-addr")]
    pub lobby_addr: Ipv4Addr,
    /// PDB: `LobbyGateConfig::_lobbyPort`. C++ text: "lobby daemon port".
    #[serde(rename = "lobby-daemon-port")]
    pub lobby_port: i32,
    /// PDB: `LobbyGateConfig::_maxIdleTimeEnable`. C++ text: "max idle time enable / disable".
    #[serde(rename = "max-idle-time-enable")]
    pub max_idle_time_enable: bool,
    /// PDB: `LobbyGateConfig::_disconnectAfterIdleTime`. C++ text: "disconnect after idle time".
    #[serde(rename = "disconnect-after-idle-time")]
    pub disconnect_after_idle_time: bool,
    /// PDB: `LobbyGateConfig::_maxIdleTime`. C++ text: "max idle time".
    #[serde(rename = "max-idle-time")]
    pub max_idle_time: i32,
    /// PDB: `LobbyGateConfig::_useChannelDelayedRelease`. C++ text: "session-channel binding releases after some delay(10sec) default:no".
    #[serde(rename = "use-channel-delayed-release")]
    pub use_channel_delayed_release: bool,
    /// PDB: `LobbyGateConfig::_alertSendAddress`. C++ text: "alert log send address (ip:port)".
    #[serde(rename = "alert-send-address")]
    pub alert_send_address: String,
    /// PDB: `LobbyGateConfig::_cooldownCompleteDelay`. C++ text: "cooldown".
    #[serde(rename = "cooldown-complete-delay")]
    pub cooldown_complete_delay: i32,
    // ---- Configuration for logs ----
    /// PDB: `LobbyGateConfig::_allowClientIPAddressInLogs`. C++ text: "allow client ip address in logs".
    #[serde(rename = "allow-client-ip-address-in-logs")]
    pub allow_client_ip_address_in_logs: bool,
}

impl Default for LobbyGateSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            config_path: PathBuf::new(),
            cert_file: String::new(),
            worker_thread_count: 0,
            max_client_session: 200_000,
            dump_type: 1,
            timer_interval: 1_000,
            timer_max_time: 20,
            init_cli_session_count: 0,
            cli_session_hash_count: 1,
            predefined_world_id: 4_001,
            close_timeout: 0,
            internal_port: 20_900,
            client_port: 10_900,
            client_dialect: ClientDialectName::Kr167,
            lobby_addr: Ipv4Addr::LOCALHOST,
            lobby_port: 21_801,
            max_idle_time_enable: true,
            disconnect_after_idle_time: false,
            max_idle_time: 300,
            use_channel_delayed_release: false,
            alert_send_address: String::new(),
            cooldown_complete_delay: 180,
            allow_client_ip_address_in_logs: true,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<LobbyGateSection, toml::de::Error> {
        toml::from_str(text)
    }

    #[test]
    fn client_dialect_default_is_kr167() {
        assert_eq!(parse("").unwrap().client_dialect, ClientDialectName::Kr167);
        assert_eq!(ClientDialectName::default().id(), DialectId::Kr167);
    }

    #[test]
    fn client_dialect_values() {
        let d = parse("client_dialect = \"kr167\"").unwrap().client_dialect;
        assert_eq!(d.id(), DialectId::Kr167);
        let d = parse("client_dialect = \"r2019\"").unwrap().client_dialect;
        assert_eq!(d.id(), DialectId::R2019);
    }

    #[test]
    fn client_dialect_bad_value_is_an_error() {
        for text in [
            "client_dialect = \"kr381\"",
            "client_dialect = \"KR167\"",
            "client_dialect = 167",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
