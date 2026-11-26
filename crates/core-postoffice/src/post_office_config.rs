//! The daemon config. C++ source: `PostOfficeConfig` in `PostOfficeDaemon.cpp`.
//!
//! The config is plain data. The host reads the files and fills it.
//!
// LIFT: the ports, the paths, the thread counts and `cert-file` belong to
// the host. They are not in the core config. Never write the DSN; write `keyhere`.

use contract::ShardId;

use crate::world_config_manager::WorldConfig;

/// PDB: `PostOfficeConfig`. Only the fields that the core logic reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostOfficeConfig {
    /// PDB: `_relayTimeoutInterval` (`relay-timeout-interval`), seconds. 0 = no timeout.
    pub relay_timeout_interval: i32,
    /// PDB: `_pingInterval` (`ping-interval`), seconds.
    pub ping_interval: i32,
    /// PDB: `_deliveryRetryInterval` (`delivery-retry-interval`), seconds.
    pub delivery_retry_interval: i32,
    /// PDB: `_serviceWid` (`service-world-id`).
    pub service_wid: u16,
    /// The world list of `gamed-list.config.xml`. See `load_world_config`.
    pub worlds: Vec<WorldConfig>,
    // LIFT: the shard that owns the CacheGate link (ARCHITECTURE "Links").
    /// The home shard of the CacheGate link.
    pub link_home_shard: ShardId,
}

impl Default for PostOfficeConfig {
    /// The C++ default values.
    fn default() -> Self {
        Self {
            relay_timeout_interval: 15,
            ping_interval: 60,
            delivery_retry_interval: 5,
            service_wid: 1010,
            worlds: Vec::new(),
            link_home_shard: ShardId(0),
        }
    }
}

impl PostOfficeConfig {
    /// The checks of the core fields. The C++ logs "invalid configuration" on a failure.
    ///
    /// PDB: `PostOfficeConfig::CheckValidity`. ❓ The name is from the lift.
    #[must_use]
    pub const fn check_validity(&self) -> bool {
        self.relay_timeout_interval >= 0
            && self.ping_interval > 0
            && self.delivery_retry_interval > 0
            && self.service_wid != 0
    }

    pub(crate) fn seconds_to_ms(seconds: i32) -> u64 {
        u64::try_from(seconds).unwrap_or(0) * 1000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_validity_branches() {
        let ok = PostOfficeConfig::default();
        assert!(ok.check_validity());
        assert!(
            PostOfficeConfig {
                relay_timeout_interval: 0,
                ..ok.clone()
            }
            .check_validity()
        );
        assert!(
            !PostOfficeConfig {
                relay_timeout_interval: -1,
                ..ok.clone()
            }
            .check_validity()
        );
        assert!(
            !PostOfficeConfig {
                ping_interval: 0,
                ..ok.clone()
            }
            .check_validity()
        );
        assert!(
            !PostOfficeConfig {
                delivery_retry_interval: 0,
                ..ok.clone()
            }
            .check_validity()
        );
        assert!(!PostOfficeConfig { service_wid: 0, ..ok }.check_validity());
    }
}
