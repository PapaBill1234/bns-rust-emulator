//! `ClientManager.cpp`: the table of client sessions by world id.
//!
//! Shard model: every shard has one `ClientManager`. The copy on
//! `ShardInfo::owner_of(wid)` decides (add, duplicate, release). The other
//! copies are read-only routes, kept up to date by `Msg::ClientRoute`.
//! So a relay finds its target with one local lookup.

use contract::SessionId;
use std::collections::BTreeMap;

/// PDB: `ClientManager` (CacheGate PDB).
///
/// PDB: `_idIndexMap` (session id to wid) is not here. It is the field
/// `hello_wid` of the per-session state on the home shard of the session.
#[derive(Debug, Default)]
pub(crate) struct ClientManager {
    /// PDB: `_clientMap` (`SessionMap`, wid to session).
    client_map: BTreeMap<u16, SessionId>,
}

impl ClientManager {
    /// PDB: `ClientManager::GetSession` (CacheGate 0x6050).
    pub(crate) fn get_session(&self, wid: u16) -> Option<SessionId> {
        self.client_map.get(&wid).copied()
    }

    /// PDB: `ClientManager::AddSession` (CacheGate 0x6120).
    ///
    /// Returns `false` when the wid has a session already. The C++ also
    /// fails when the session id is in `_idIndexMap`; the caller checks that
    /// (`indexed` in `Msg::AddSession`).
    ///
    /// BUG(fixed): 0x5e90: `ClientManager::Initialize` frees `_idIndexMap` and
    /// keeps the pointer, so the destructor frees it again. Fix: the maps are
    /// plain fields. Client sees: same.
    pub(crate) fn add_session(&mut self, wid: u16, session: SessionId) -> bool {
        if self.client_map.contains_key(&wid) {
            return false;
        }
        self.client_map.insert(wid, session);
        true
    }

    /// PDB: `ClientManager::ReleaseSession` (CacheGate 0x6250).
    ///
    /// Removes the wid only when it still belongs to `session`. Returns
    /// `true` when it removed the entry.
    ///
    /// BUG(fixed): 0x6250: the C++ does not check `_idIndexMap` and
    /// `_clientMap` for null. Fix: the maps always exist. Client sees: same.
    pub(crate) fn release_session(&mut self, wid: u16, session: SessionId) -> bool {
        if self.client_map.get(&wid) == Some(&session) {
            self.client_map.remove(&wid);
            return true;
        }
        false
    }

    /// PDB: `ClientManager::ReleaseAllSession` (CacheGate 0x6380).
    pub(crate) fn release_all_session(&mut self) {
        self.client_map.clear();
    }

    /// LIFT: no PDB name. Sets a read-only route on a shard that does not own
    /// the wid (`Msg::ClientRoute`).
    pub(crate) fn set_route(&mut self, wid: u16, session: Option<SessionId>) {
        match session {
            Some(session) => {
                self.client_map.insert(wid, session);
            }
            None => {
                self.client_map.remove(&wid);
            }
        }
    }

    /// The number of clients.
    #[cfg_attr(not(test), allow(dead_code))] // Tests and metrics read it.
    pub(crate) fn len(&self) -> usize {
        self.client_map.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::testing::session;

    #[test]
    fn add_session_duplicate_wid_fails() {
        let mut m = ClientManager::default();
        assert!(m.add_session(7, session(1)));
        assert!(!m.add_session(7, session(2)));
        assert_eq!(m.get_session(7), Some(session(1)));
        assert_eq!(m.get_session(8), None);
    }

    #[test]
    fn release_session_removes_only_the_owner() {
        let mut m = ClientManager::default();
        m.add_session(7, session(1));
        assert!(!m.release_session(7, session(2)));
        assert_eq!(m.len(), 1);
        assert!(m.release_session(7, session(1)));
        assert_eq!(m.len(), 0);
        assert!(!m.release_session(7, session(1)));
    }

    #[test]
    fn release_all_session_clears() {
        let mut m = ClientManager::default();
        m.add_session(1, session(1));
        m.set_route(2, Some(session(2)));
        m.set_route(1, None);
        assert_eq!(m.len(), 1);
        m.release_all_session();
        assert_eq!(m.len(), 0);
    }
}
