//! The state of each cache daemon. C++ source: `CachedWatchdog.cpp`, `PingGenerator.cpp`.
//!
//! | C++ | Port |
//! | --- | --- |
//! | `_containerList[bucket][index]` (33 buckets of 1000) | one `BTreeMap` by wid |
//! | `PingGenerator` timer object | the timer `ping_timer(wid)` |
//! | `CachedWatchdog::addTimer` | `PostOfficeDaemon::add_timer` |

use std::collections::BTreeMap;

use tracing::{debug, error, info};

use crate::post_office_config::PostOfficeConfig;
use crate::post_office_daemon::{PoCx, PostOfficeDaemon, ping_timer};

/// The largest `wid / 1000` plus one. PDB: the bucket count of `CachedWatchdogManager`.
pub(crate) const WID_BUCKETS: u16 = 33;
/// PDB: the array size of each bucket.
pub(crate) const ARRAY_SIZE: u16 = 1000;

/// PDB: `CachedWatchdog` with its `PingGenerator`.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct CachedWatchdog {
    /// PDB: `_serviceState`. True = `SERVICE_STATE_AVAILABLE`.
    pub(crate) available: bool,
    /// PDB: `PingGenerator::_pingSeq`.
    pub(crate) ping_seq: u64,
}

impl CachedWatchdog {
    /// PDB: `CachedWatchdog::CachedWatchdog` (PostOfficeDaemon 0x3d20). The state is
    /// `SERVICE_STATE_UNAVAILABLE`. The `PingGenerator` is the field `ping_seq`.
    fn new() -> Self {
        Self::default()
    }
}

/// PDB: `CachedWatchdogManager`. Holds the worlds that this shard owns.
#[derive(Debug, Default)]
pub(crate) struct CachedWatchdogManager {
    watchdogs: BTreeMap<u16, CachedWatchdog>,
}

fn state_name(available: bool) -> &'static str {
    if available { "available" } else { "unavailable" }
}

impl CachedWatchdogManager {
    /// PDB: `CachedWatchdogManager::initWatchdogManager` (PostOfficeDaemon 0x3f00). Puts each
    /// new wid in `added`. The caller adds the startup timer of each (`addTimer(true)`).
    pub(crate) fn init_watchdog_manager(&mut self, wids: &[u16], added: &mut Vec<u16>) -> bool {
        for &wid in wids {
            let bucket = wid / ARRAY_SIZE;
            let index = wid % ARRAY_SIZE;
            if bucket >= WID_BUCKETS {
                error!(
                    "[cached-watchdog], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
                );
                return false;
            }
            if self.watchdogs.contains_key(&wid) {
                error!(
                    "[cached-watchdog], cached watchdog already exists, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
            if !self.add_cached_watchdog(wid, added) {
                error!(
                    "== CRASH == [cached-watchdog], failed to add cached watchdog, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
        }
        true
    }

    /// PDB: `CachedWatchdogManager::updateWorldList` (PostOfficeDaemon 0x4310). Adds the new
    /// wids only. A wid that is no more in the list keeps its watchdog (as in the C++).
    pub(crate) fn update_world_list(&mut self, wids: &[u16], added: &mut Vec<u16>) -> bool {
        for &wid in wids {
            let bucket = wid / ARRAY_SIZE;
            let index = wid % ARRAY_SIZE;
            if bucket >= WID_BUCKETS {
                error!(
                    "[cached-watchdog], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
                );
                return false;
            }
            if !self.watchdogs.contains_key(&wid) && !self.add_cached_watchdog(wid, added) {
                error!(
                    "== CRASH == [cached-watchdog], failed to add cached watchdog, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
        }
        debug!("[cached-watchdog], succeeded to update world list of cached watchdog manager");
        true
    }

    /// PDB: `CachedWatchdogManager::addCachedWatchdog` (PostOfficeDaemon 0x46b0).
    // LIFT: the C++ adds the startup timer here (`addTimer(true)`). The manager has no context, so
    // it puts the wid in `added` and the caller adds the timer. The timer cannot fail in the port.
    fn add_cached_watchdog(&mut self, wid: u16, added: &mut Vec<u16>) -> bool {
        let bucket = wid / ARRAY_SIZE;
        let index = wid % ARRAY_SIZE;
        if wid == 0 || bucket >= WID_BUCKETS {
            error!(
                "== CRASH == [cached-watchdog], invalid parameter, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
            );
            return false;
        }
        self.watchdogs.insert(wid, CachedWatchdog::new());
        added.push(wid);
        debug!(
            "[cached-watchdog], succeeded to add cached watchdog, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
        );
        true
    }

    /// PDB: `CachedWatchdogManager::getCachedWatchdog` (PostOfficeDaemon 0x48b0).
    pub(crate) fn get_cached_watchdog(&mut self, wid: u16) -> Option<&mut CachedWatchdog> {
        if !self.has_container(wid) {
            return None;
        }
        self.watchdogs.get_mut(&wid)
    }

    /// The checks of `getCachedWatchdog` before the look-up. Logs as the C++ does.
    fn has_container(&self, wid: u16) -> bool {
        if wid == 0 {
            error!("[cached-watchdog], invalid parameter, wid:{wid}");
            return false;
        }
        let bucket = wid / ARRAY_SIZE;
        if bucket >= WID_BUCKETS {
            error!(
                "[cached-watchdog], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
            );
            return false;
        }
        // The C++ makes the bucket array at the first wid of the bucket.
        let first = bucket * ARRAY_SIZE;
        if self.watchdogs.range(first..first + ARRAY_SIZE).next().is_none() {
            error!("[cached-watchdog], no such container list, wid:{wid}, bucketIndex:{bucket}");
            return false;
        }
        true
    }

    /// PDB: `CachedWatchdogManager::SetServiceState` (PostOfficeDaemon 0x49d0).
    pub(crate) fn set_service_state(&mut self, wid: u16, available: bool) {
        let Some(watchdog) = self.get_cached_watchdog(wid) else {
            error!("[cached-watchdog], no such cached watchdog, wid:{wid}, cachedWatchdog:0x0");
            return;
        };
        Self::set_watchdog_state(wid, watchdog, available);
    }

    /// PDB: `CachedWatchdog::setServiceState` (PostOfficeDaemon 0x3e80). Logs only a change.
    fn set_watchdog_state(wid: u16, watchdog: &mut CachedWatchdog, available: bool) {
        if watchdog.available != available {
            watchdog.available = available;
            info!(
                "[cached-watchdog], [wid:{wid}] current cached service state:{}",
                state_name(available)
            );
        }
    }

    /// PDB: `CachedWatchdogManager::SetAllServiceState`.
    pub(crate) fn set_all_service_state(&mut self, available: bool) {
        for (&wid, watchdog) in &mut self.watchdogs {
            Self::set_watchdog_state(wid, watchdog, available);
        }
        info!(
            "[cached-watchdog], [all] current cached service state:{}",
            state_name(available)
        );
    }

    /// True when the watchdog is there and `AVAILABLE`. Logs as the C++ does.
    // LIFT: `CachedWatchdogManager::IsServiceAvailable` is inlined in
    // `PostOfficeDaemon::checkDestinationServiceState` (0x147d0). The name comes from the log text.
    pub(crate) fn is_available(&self, wid: u16) -> bool {
        let found = if self.has_container(wid) {
            self.watchdogs.get(&wid)
        } else {
            None
        };
        match found {
            None => {
                error!("[cached-watchdog], no such cached watchdog, wid:{wid}, cachedWatchdog:0x0");
                false
            }
            Some(w) => w.available,
        }
    }
}

impl PostOfficeDaemon {
    /// PDB: `CachedWatchdog::addTimer` (PostOfficeDaemon 0x3dc0). The first ping comes after
    /// 1 s. The next pings come after the ping interval.
    // LIFT: the C++ returns at once in a stop state. The port gets no timer after `Event::Stop`.
    pub(crate) fn add_timer(&self, cx: &mut PoCx<'_>, wid: u16, startup: bool) {
        let elapse = if startup {
            1000
        } else {
            PostOfficeConfig::seconds_to_ms(self.cfg.ping_interval)
        };
        cx.set_timer_in(ping_timer(wid), elapse);
    }

    /// PDB: `CachedWatchdogManager::AddNextPing` (PostOfficeDaemon 0x4b60).
    pub(crate) fn add_next_ping(&mut self, cx: &mut PoCx<'_>, wid: u16) -> bool {
        if self.watchdogs.get_cached_watchdog(wid).is_none() {
            error!("[cached-watchdog], no such cached watchdog, wid:{wid}, cachedWatchdog:0x0");
            return false;
        }
        self.add_timer(cx, wid, false);
        true
    }
}
