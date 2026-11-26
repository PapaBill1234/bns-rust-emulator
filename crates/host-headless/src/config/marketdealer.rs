//! The `[daemon]` section of `marketdealer.toml`.
//!
//! PDB: `MarketDealerConfig` (bns-lift `src/Server/Economy/MarketDealerDaemon/MarketDealerDaemon.h`).
//! The lift has the struct but not the `_Def` table yet. So the fields are the
//! PDB members in Rust case, and the TOML keys and defaults are not from the C++.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// PDB: `MarketDealerConfig`.
// ❓ The C++ keys and defaults: the lift has no `MarketDealerConfig::_Def` yet. The keys
// here follow the key style of `PostOfficeConfig::_Def`. All defaults are 0 or empty,
// except the two ports (see `Default`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MarketDealerSection {
    /// PDB: `MarketDealerConfig::_rootPath`.
    #[serde(rename = "root-path")]
    pub root_path: PathBuf,
    /// PDB: `MarketDealerConfig::_logPath`.
    #[serde(rename = "log-path")]
    pub log_path: PathBuf,
    /// PDB: `MarketDealerConfig::_dataPath`.
    #[serde(rename = "data-path")]
    pub data_path: PathBuf,
    /// PDB: `MarketDealerConfig::_certFile`.
    #[serde(rename = "cert-file")]
    pub cert_file: String,
    /// PDB: `MarketDealerConfig::_workerThreadCount`.
    #[serde(rename = "worker-thread")]
    pub worker_thread_count: i32,
    /// PDB: `MarketDealerConfig::_maxAgentSessionCount`.
    #[serde(rename = "max-agent-session-count")]
    pub max_agent_session_count: i32,
    /// PDB: `MarketDealerConfig::_dumpType`.
    #[serde(rename = "dump-type")]
    pub dump_type: i32,
    /// PDB: `MarketDealerConfig::_timeoutCheckInterval`.
    #[serde(rename = "timeout-check-interval")]
    pub timeout_check_interval: i32,
    /// PDB: `MarketDealerConfig::_deliveryCheckInterval`.
    #[serde(rename = "delivery-check-interval")]
    pub delivery_check_interval: i32,
    /// PDB: `MarketDealerConfig::_agentListenPort`.
    #[serde(rename = "agent-listen-port")]
    pub agent_listen_port: i32,
    /// PDB: `MarketDealerConfig::_managerListenPort`.
    #[serde(rename = "manager-listen-port")]
    pub manager_listen_port: i32,
    /// PDB: `MarketDealerConfig::_serviceWorldId`.
    #[serde(rename = "service-world-id")]
    pub service_world_id: i32,
    /// PDB: `MarketDealerConfig::_ruleResetTime`.
    #[serde(rename = "rule-reset-time")]
    pub rule_reset_time: i32,
    /// PDB: `MarketDealerConfig::_concurrentSaleCount`.
    #[serde(rename = "concurrent-sale-count")]
    pub concurrent_sale_count: i32,
    /// PDB: `MarketDealerConfig::_accumulatedSaleCount`.
    #[serde(rename = "accumulated-sale-count")]
    pub accumulated_sale_count: i32,
    /// PDB: `MarketDealerConfig::_concurrentBidCount`.
    #[serde(rename = "concurrent-bid-count")]
    pub concurrent_bid_count: i32,
    /// PDB: `MarketDealerConfig::_bidPriceUnitRatio`.
    #[serde(rename = "bid-price-unit-ratio")]
    pub bid_price_unit_ratio: i32,
    /// PDB: `MarketDealerConfig::_searchPageSize`.
    #[serde(rename = "search-page-size")]
    pub search_page_size: i32,
}

// LIFT: placeholder ports. The lift does not give the C++ defaults. The values are
// free ports next to the PostOffice ports (20500, 30500), so a default config can start.
const PLACEHOLDER_AGENT_LISTEN_PORT: i32 = 20_600;
const PLACEHOLDER_MANAGER_LISTEN_PORT: i32 = 30_600;

impl Default for MarketDealerSection {
    fn default() -> Self {
        Self {
            root_path: PathBuf::new(),
            log_path: PathBuf::new(),
            data_path: PathBuf::new(),
            cert_file: String::new(),
            worker_thread_count: 0,
            max_agent_session_count: 0,
            dump_type: 1,
            timeout_check_interval: 0,
            delivery_check_interval: 0,
            agent_listen_port: PLACEHOLDER_AGENT_LISTEN_PORT,
            manager_listen_port: PLACEHOLDER_MANAGER_LISTEN_PORT,
            service_world_id: 0,
            rule_reset_time: 0,
            concurrent_sale_count: 0,
            accumulated_sale_count: 0,
            concurrent_bid_count: 0,
            bid_price_unit_ratio: 0,
            search_page_size: 0,
        }
    }
}
