//! The idle watch. PDB: `IdleWatcher`, `IdleStateTable` (`source\IdleWatcher.cpp`).
//!
//! The C++ server has one watcher thread. It sleeps 5000 ms, then scans the
//! state table of each port. Here `Stack::tick` drives the scan and each
//! session keeps its own state.

use crate::config::IDLE_SCAN_INTERVAL_MS;
use contract::time::Millis;

/// PDB: the unnamed enum in `IdleStateTable` (2 bits for each session).
///
// BUG(fixed): 0x24CD0: `IdleStateTable::Create` writes to a null table when Alloc fails. Fix: the
// state is a field of the session, so no table allocation exists. Client sees: same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IdleState(u8);

impl IdleState {
    /// No watch: the port has no table, or the scan gave its result.
    pub(crate) const NOT_AVAILABLE: Self = Self(0);
    /// Bytes came after the last scan.
    pub(crate) const BUSY: Self = Self(1);
    /// One scan saw no bytes.
    pub(crate) const IDLE: Self = Self(2);
    /// The idle time was over at one scan. The next scan closes the session.
    pub(crate) const CLOSE_CANDIDATE: Self = Self(3);

    /// One scan step for one session. Returns true when the session is idle
    /// for too long (close it or write the log line).
    ///
    /// PDB: `IdleStateTable::scan` (LobbyGate 0x24DF0). The compare is `<`:
    /// a session at the exact limit stays.
    pub(crate) fn scan(&mut self, last_recv_time: Millis, now: Millis, max_idle_time_ms: u64) -> bool {
        let expired = last_recv_time.0.saturating_add(max_idle_time_ms) < now.0;
        if *self == Self::BUSY {
            *self = Self::IDLE;
        } else if *self == Self::IDLE {
            if expired {
                *self = Self::CLOSE_CANDIDATE;
            }
        } else if *self == Self::CLOSE_CANDIDATE && expired {
            *self = Self::NOT_AVAILABLE;
            return true;
        }
        false
    }
}

/// PDB: `IdleWatcher`. It keeps the time of the last scan.
#[derive(Debug, Default)]
pub(crate) struct IdleWatcher {
    /// PDB: `IdleWatcher::_lastExecuted`. `None` before the first tick.
    last_executed: Option<Millis>,
}

impl IdleWatcher {
    /// Returns true when a scan is due. PDB: the wait in `IdleWatcher::run`
    /// (LobbyGate 0x24FF0). The first scan comes 5000 ms after the first call.
    pub(crate) fn run(&mut self, now: Millis) -> bool {
        match self.last_executed {
            None => {
                self.last_executed = Some(now);
                false
            }
            Some(last) if now.since(last) >= IDLE_SCAN_INTERVAL_MS => {
                self.last_executed = Some(now);
                true
            }
            Some(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_busy_to_close_takes_three_scans() {
        let mut state = IdleState::BUSY;
        assert!(!state.scan(Millis(0), Millis(100_000), 60_000));
        assert_eq!(state, IdleState::IDLE);
        assert!(!state.scan(Millis(0), Millis(100_000), 60_000));
        assert_eq!(state, IdleState::CLOSE_CANDIDATE);
        assert!(state.scan(Millis(0), Millis(100_000), 60_000));
        assert_eq!(state, IdleState::NOT_AVAILABLE);
        assert!(!state.scan(Millis(0), Millis(100_000), 60_000));
    }

    #[test]
    fn scan_exact_limit_stays() {
        let mut state = IdleState::IDLE;
        assert!(!state.scan(Millis(1000), Millis(61_000), 60_000));
        assert_eq!(state, IdleState::IDLE);
        assert!(!state.scan(Millis(1000), Millis(61_001), 60_000));
        assert_eq!(state, IdleState::CLOSE_CANDIDATE);
    }

    #[test]
    fn run_waits_5000_ms() {
        let mut watcher = IdleWatcher::default();
        assert!(!watcher.run(Millis(10)));
        assert!(!watcher.run(Millis(5009)));
        assert!(watcher.run(Millis(5010)));
        assert!(!watcher.run(Millis(5011)));
        assert!(watcher.run(Millis(10_010)));
    }
}
