//! The `[daemon]` section of `cachegate.toml`.
//!
//! PDB: `CacheGateConfig::_Def` (bns-lift `src/Server/Economy/CacheGate/CacheGate.cpp`). Each field is one row of
//! the C++ table: the PDB member name in Rust case, the C++ key as the TOML key and
//! the C++ default. The doc line gives the C++ description text.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// PDB: `CacheGateConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CacheGateSection {
    // ---- path ----
    /// PDB: `CacheGateConfig::_rootPath`. C++ text: "full root path".
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `CacheGateConfig::_logPath`. C++ text: "full log path".
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `CacheGateConfig::_configPath`. C++ text: "full config path".
    #[serde(rename = "config-path")]
    pub config_path: PathBuf,
    // ---- system configuration ----
    /// PDB: `CacheGateConfig::_workerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `CacheGateConfig::_dumpType`. C++ text: "0: no dump, 1: minimal dump(default), 2: full dump".
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `CacheGateConfig::_maxCachedSessionCount`. C++ text: "max session count for connect to cached. 0 is system default.".
    #[serde(rename = "max-cached-session-count")]
    pub max_cached_session_count: i32,
    /// PDB: `CacheGateConfig::_maxPublicSessionCount`. C++ text: "max session count for public port. 0 is system default.".
    #[serde(rename = "max-public-session-count")]
    pub max_public_session_count: i32,
    // ---- network configuration ----
    /// PDB: `CacheGateConfig::_publicPort`. C++ text: "daemon public access port".
    #[serde(rename = "public-port")]
    pub public_port: i32,
    // ---- economy service configuration ----
    /// PDB: `CacheGateConfig::_wid`. C++ text: "cachegate wid".
    #[serde(rename = "wid")]
    pub wid: i32,
}

impl Default for CacheGateSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            config_path: PathBuf::new(),
            worker_thread_count: 0,
            dump_type: 1,
            max_cached_session_count: 0,
            max_public_session_count: 0,
            public_port: 20_800,
            wid: 0,
        }
    }
}
