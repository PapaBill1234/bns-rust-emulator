//! The `[daemon]` section of `smartcoupon.toml`.
//!
//! PDB: `SmartCouponConfig::_Def` (bns-lift `src/Server/SmartCouponDaemon/SmartCouponDaemon.cpp`). Each field is one row of
//! the C++ table: the PDB member name in Rust case, the C++ key as the TOML key and
//! the C++ default. The doc line gives the C++ description text.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// PDB: `SmartCouponConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmartCouponSection {
    // ---- path ----
    /// PDB: `SmartCouponConfig::_rootPath`. C++ text: "full root path".
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `SmartCouponConfig::_logPath`. C++ text: "full log path".
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `SmartCouponConfig::_configPath`. C++ text: "full config path".
    #[serde(rename = "config-path")]
    pub config_path: PathBuf,
    // ---- certification ----
    /// PDB: `SmartCouponConfig::_certFile`. C++ text: "certification file path".
    #[serde(rename = "cert-file")]
    pub cert_file: String,
    // ---- system configuration ----
    /// PDB: `SmartCouponConfig::_workerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `SmartCouponConfig::_gameEventWorkerThreadCount`. C++ text: "0 is system recommend".
    #[serde(rename = "game-event-worker-thread")]
    pub game_event_worker_thread_count: i32,
    /// PDB: `SmartCouponConfig::_maxDaemonSessionCount`. C++ text: "0 is default = 1000".
    #[serde(rename = "max-world")]
    pub max_daemon_session_count: i32,
    /// PDB: `SmartCouponConfig::_dumpType`. C++ text: "0: no dump, 1: minimal dump(default), 2: full dump".
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `SmartCouponConfig::_initJobCount`. C++ text: "job initial object pool size. 0 means no preparance".
    #[serde(rename = "init-job-count")]
    pub init_job_count: i32,
    /// PDB: `SmartCouponConfig::_reuseWaitTime`. C++ text: "msec. for debugging. 0 means pool object be reused immediately. caution, in service mode, pool object do not".
    #[serde(rename = "wait-time-for-reuse-pool-object")]
    pub reuse_wait_time: i32,
    /// PDB: `SmartCouponConfig::_jobHashCount`. C++ text: "job hash count. 0 means system default.".
    #[serde(rename = "job-hash-count")]
    pub job_hash_count: i32,
    // ---- network configuration ----
    /// PDB: `SmartCouponConfig::_npEnabled`. C++ text: "work with next-platform".
    #[serde(rename = "np-enabled")]
    pub np_enabled: bool,
    /// PDB: `SmartCouponConfig::_npAddress`. C++ text: "next-platform address".
    #[serde(rename = "np-address")]
    pub np_address: Ipv4Addr,
    /// PDB: `SmartCouponConfig::_npPort`. C++ text: "next-platform access port".
    #[serde(rename = "np-port")]
    pub np_port: i32,
    /// PDB: `SmartCouponConfig::_manageListenPort`. C++ text: "management listen port".
    #[serde(rename = "manage-listen-port")]
    pub manage_listen_port: i32,
    /// PDB: `SmartCouponConfig::_daemonListenPort`. C++ text: "daemon listen port".
    #[serde(rename = "daemon-listen-port")]
    pub daemon_listen_port: i32,
    // ---- smart coupon service configuration ----
    /// PDB: `SmartCouponConfig::_serviceWid`. C++ text: "service world id".
    #[serde(rename = "service-world-id")]
    pub service_wid: i32,
    /// PDB: `SmartCouponConfig::_npRewardChangeoverEnable`. C++ text: "np reward changeover enable. nshop np".
    #[serde(rename = "np-reward-changeover-enable")]
    pub np_reward_changeover_enable: bool,
}

impl Default for SmartCouponSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            config_path: PathBuf::new(),
            cert_file: String::new(),
            worker_thread_count: 0,
            game_event_worker_thread_count: 0,
            max_daemon_session_count: 0,
            dump_type: 1,
            init_job_count: 0,
            reuse_wait_time: 0,
            job_hash_count: 0,
            np_enabled: false,
            np_address: Ipv4Addr::LOCALHOST,
            np_port: 6_601,
            manage_listen_port: 32_000,
            daemon_listen_port: 22_000,
            service_wid: 1,
            np_reward_changeover_enable: false,
        }
    }
}
