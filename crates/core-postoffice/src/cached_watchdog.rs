//! The state of each cache daemon. C++ source: `CachedWatchdog.cpp`, `PingGenerator.cpp`.

use std::collections::BTreeMap;

use tracing::{error, info};

/// The largest `wid / 1000` plus one. PDB: the bucket count of `CachedWatchdogManager`.
const WID_BUCKETS: u16 = 33;

/// PDB: `CachedWatchdog` with its `PingGenerator`.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct CachedWatchdog {
    /// PDB: `_serviceState`. True = `AVAILABLE`.
    pub(crate) available: bool,
    /// PDB: `PingGenerator::_pingSeq`.
    pub(crate) ping_seq: u64,
}

/// PDB: `CachedWatchdogManager`. Holds the worlds that this shard owns.
#[derive(Debug, Default)]
pub(crate) struct CachedWatchdogManager {
    watchdogs: BTreeMap<u16, CachedWatchdog>,
}

fn state_name(available: bool) -> &'static str {
    if available { "AVAILABLE" } else { "UNAVAILABLE" }
}

impl CachedWatchdogManager {
    /// Adds a watchdog in the `UNAVAILABLE` state.
    pub(crate) fn add(&mut self, wid: u16) -> bool {
        if wid / 1000 >= WID_BUCKETS {
            error!("[cached-watchdog], wid out of range, wid:{wid}");
            return false;
        }
        self.watchdogs.insert(wid, CachedWatchdog::default());
        true
    }

    pub(crate) fn get(&mut self, wid: u16) -> Option<&mut CachedWatchdog> {
        self.watchdogs.get_mut(&wid)
    }

    /// PDB: `CachedWatchdog::setServiceState`.
    pub(crate) fn set_service_state(&mut self, wid: u16, available: bool) {
        if let Some(w) = self.watchdogs.get_mut(&wid)
            && w.available != available
        {
            w.available = available;
            info!(
                "[cached-watchdog], [wid:{wid}] current cached service state:{}",
                state_name(available)
            );
        }
    }

    /// PDB: `CachedWatchdogManager::SetAllServiceState`.
    pub(crate) fn set_all_service_state(&mut self, available: bool) {
        for w in self.watchdogs.values_mut() {
            w.available = available;
        }
        info!(
            "[cached-watchdog], [all] current cached service state:{}",
            state_name(available)
        );
    }

    /// True when the watchdog is there and `AVAILABLE`. Logs as the C++ does.
    pub(crate) fn is_available(&self, wid: u16) -> bool {
        match self.watchdogs.get(&wid) {
            None => {
                error!("[cached-watchdog], no such cached watchdog, wid:{wid}");
                false
            }
            Some(w) => w.available,
        }
    }
}
