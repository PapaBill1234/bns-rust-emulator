//! `LogNetwork.cpp` (lift file `source_lognetwork.cpp`): the table of the sessions that receive the log lines.
//!
//! LIFT: the C++ keeps one global `LogNetwork::instance` with a critical section and 16 `Session` pointers. The
//! port has no global and no lock (STYLE R5). The caller owns the struct. The session reference counts
//! (`addReferenceCount`, `removeReferenceCount`) are Rust ownership: the table holds a `SessionId`, and the
//! runtime owns the session. The inlined lock asserts of `Lock.h` need no code.
//! The log line writer (`LogNetwork::write`) sends text to these sessions. The core has no socket, thus the
//! host does that with [`LogNetwork::sessions`].

use contract::SessionId;

#[cfg(test)]
use contract::ShardId;

/// LIFT: the size of the `LogNetwork::session` array (the C++ loops `i < 16`).
pub const LOG_NETWORK_SESSION_MAX: usize = 16;

/// PDB: `LogNetwork`. Only the session table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogNetwork {
    /// PDB: `LogNetwork::session`.
    session: [Option<SessionId>; LOG_NETWORK_SESSION_MAX],
    /// PDB: `LogNetwork::count`.
    count: i32,
}

impl LogNetwork {
    /// PDB: `LogNetwork::Stop` (GameDaemon 0x6a0870).
    ///
    /// Sets the count to 0 and clears all 16 slots.
    pub fn stop(&mut self) {
        self.count = 0;
        self.session = [None; LOG_NETWORK_SESSION_MAX];
    }

    /// PDB: `LogNetwork::AddSession` (GameDaemon 0x6a09d0).
    ///
    /// A null session gives false. A session that is in the table already gives true and changes nothing. Else
    /// the session takes the first free slot and the count grows. A full table gives false.
    pub fn add_session(&mut self, session: Option<SessionId>) -> bool {
        let Some(session) = session else {
            return false;
        };
        let mut free_slot = None;
        for (i, slot) in self.session.iter().enumerate() {
            if free_slot.is_none() && slot.is_none() {
                free_slot = Some(i);
            }
            if *slot == Some(session) {
                return true;
            }
        }
        match free_slot {
            Some(i) => {
                self.count += 1;
                self.session[i] = Some(session);
                true
            }
            None => false,
        }
    }

    /// PDB: `LogNetwork::RemoveSession` (GameDaemon 0x6a0c90).
    ///
    /// Clears each slot that holds the session and lowers the count for each one. A null session does nothing.
    pub fn remove_session(&mut self, session: Option<SessionId>) {
        let Some(session) = session else {
            return;
        };
        for slot in &mut self.session {
            if *slot == Some(session) {
                *slot = None;
                self.count -= 1;
            }
        }
    }

    /// PDB: `LogNetwork::count`.
    pub fn count(&self) -> i32 {
        self.count
    }

    /// LIFT: the sessions that `LogNetwork::write` sends to, in slot order.
    pub fn sessions(&self) -> impl Iterator<Item = SessionId> + '_ {
        self.session.iter().flatten().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sid(n: u64) -> SessionId {
        SessionId::new(ShardId(0), u32::try_from(n).unwrap_or(0), 1).expect("generation 1")
    }

    #[test]
    fn add_session_cases() {
        let mut net = LogNetwork::default();
        assert!(!net.add_session(None));
        assert!(net.add_session(Some(sid(1))));
        assert!(net.add_session(Some(sid(1))), "a known session gives true");
        assert_eq!(net.count(), 1);
        assert!(net.add_session(Some(sid(2))));
        assert_eq!(net.sessions().collect::<Vec<_>>(), vec![sid(1), sid(2)]);
    }

    #[test]
    fn add_session_full_table_gives_false() {
        let mut net = LogNetwork::default();
        for n in 1..=16 {
            assert!(net.add_session(Some(sid(n))));
        }
        assert!(!net.add_session(Some(sid(17))));
        assert_eq!(net.count(), 16);
    }

    #[test]
    fn add_session_takes_the_first_free_slot() {
        let mut net = LogNetwork::default();
        for n in 1..=3 {
            net.add_session(Some(sid(n)));
        }
        net.remove_session(Some(sid(2)));
        net.add_session(Some(sid(9)));
        assert_eq!(net.sessions().collect::<Vec<_>>(), vec![sid(1), sid(9), sid(3)]);
    }

    #[test]
    fn remove_session_cases() {
        let mut net = LogNetwork::default();
        net.add_session(Some(sid(1)));
        net.remove_session(None);
        assert_eq!(net.count(), 1);
        net.remove_session(Some(sid(5)));
        assert_eq!(net.count(), 1);
        net.remove_session(Some(sid(1)));
        assert_eq!(net.count(), 0);
        assert_eq!(net.sessions().count(), 0);
    }

    #[test]
    fn stop_clears_all() {
        let mut net = LogNetwork::default();
        net.add_session(Some(sid(1)));
        net.add_session(Some(sid(2)));
        net.stop();
        assert_eq!(net.count(), 0);
        assert_eq!(net.sessions().count(), 0);
    }
}
