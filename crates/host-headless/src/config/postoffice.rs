//! The `[daemon]` section of `postoffice.toml`.
//!
//! PDB: `PostOfficeConfig::_Def` (bns-lift `src/Server/Economy/PostOfficeDaemon/PostOfficeDaemon.cpp`). Each field is one row of
//! the C++ table: the PDB member name in Rust case, the C++ key as the TOML key and
//! the C++ default. The doc line gives the C++ description text.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// PDB: `PostOfficeConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PostOfficeSection {
    // ---- path ----
    /// PDB: `PostOfficeConfig::_rootPath`. C++ text: "full root path".
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `PostOfficeConfig::_logPath`. C++ text: "full log path".
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `PostOfficeConfig::_configPath`. C++ text: "full config path".
    #[serde(rename = "config-path")]
    pub config_path: PathBuf,
    // ---- certification ----
    /// PDB: `PostOfficeConfig::_certFile`. C++ text: "certification file path".
    #[serde(rename = "cert-file")]
    pub cert_file: String,
    // ---- system configuration ----
    /// PDB: `PostOfficeConfig::_workerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `PostOfficeConfig::_maxAgentSessionCount`. C++ text: "0 is default".
    #[serde(rename = "max-agent-session-count")]
    pub max_agent_session_count: i32,
    /// PDB: `PostOfficeConfig::_maxWorldSessionCount`. C++ text: "0 is default".
    #[serde(rename = "max-world-session-count")]
    pub max_world_session_count: i32,
    /// PDB: `PostOfficeConfig::_dumpType`. C++ text: "0: no dump, 1: minimal dump(default), 2: full dump".
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `PostOfficeConfig::_relayTimeoutInterval`. C++ text: "relay timeout interval(sec). default = 15".
    #[serde(rename = "relay-timeout-interval")]
    pub relay_timeout_interval: i32,
    /// PDB: `PostOfficeConfig::_pingInterval`. C++ text: "ping interval with cached(sec). default = 60".
    #[serde(rename = "ping-interval")]
    pub ping_interval: i32,
    /// PDB: `PostOfficeConfig::_deliveryRetryInterval`. C++ text: "delivery retry interval(sec). default = 5".
    #[serde(rename = "delivery-retry-interval")]
    pub delivery_retry_interval: i32,
    // ---- network configuration ----
    /// PDB: `PostOfficeConfig::_agentListenPort`. C++ text: "agent listen port".
    #[serde(rename = "agent-listen-port")]
    pub agent_listen_port: i32,
    /// PDB: `PostOfficeConfig::_worldListenPort`. C++ text: "world listen port".
    #[serde(rename = "world-listen-port")]
    pub world_listen_port: i32,
    /// PDB: `PostOfficeConfig::_managePort`. C++ text: "daemon debug port".
    #[serde(rename = "manage-port")]
    pub manage_port: i32,
    // ---- cachegate configuration ----
    /// PDB: `PostOfficeConfig::_cachegateIpAddr`. C++ text: "cachegate ip address".
    #[serde(rename = "cachegate-ip-address")]
    pub cachegate_ip_addr: Ipv4Addr,
    /// PDB: `PostOfficeConfig::_cachegateListenPort`. C++ text: "cachegate listen port".
    #[serde(rename = "cachegate_listen-port")]
    pub cachegate_listen_port: i32,
    // ---- economy service configuration ----
    /// PDB: `PostOfficeConfig::_serviceWid`. C++ text: "service world id".
    #[serde(rename = "service-world-id")]
    pub service_wid: i32,
}

impl Default for PostOfficeSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            config_path: PathBuf::new(),
            cert_file: String::new(),
            worker_thread_count: 0,
            max_agent_session_count: 0,
            max_world_session_count: 0,
            dump_type: 2,
            relay_timeout_interval: 15,
            ping_interval: 60,
            delivery_retry_interval: 5,
            agent_listen_port: 20_500,
            world_listen_port: 20_501,
            manage_port: 30_500,
            cachegate_ip_addr: Ipv4Addr::LOCALHOST,
            cachegate_listen_port: 20_800,
            service_wid: 1_010,
        }
    }
}
