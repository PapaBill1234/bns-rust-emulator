//! A per-shard table of session state, indexed by the session slot.
//!
//! LIFT: no PDB name. The C++ keeps per-session state behind `Session*`
//! (`_extraData`, `_channel`, `_concatenater`). A core has no `Session`
//! object, so it keeps the state here. `core-marketdealer` has a copy of this
//! file; see "Contract change requests" in `docs/style/core-cachegate.md`.

use contract::SessionId;

/// Session state by slot. A lookup is one index and one id compare: no hash.
/// A stale id (old generation) never matches.
#[derive(Debug)]
pub(crate) struct SessionMap<T> {
    slots: Vec<Option<(SessionId, T)>>,
    len: usize,
}

impl<T> Default for SessionMap<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            len: 0,
        }
    }
}

impl<T> SessionMap<T> {
    /// The number of sessions.
    #[cfg_attr(not(test), allow(dead_code))] // Tests and metrics read it.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Puts the state of a new session. Returns the old state of the slot.
    pub(crate) fn insert(&mut self, session: SessionId, value: T) -> Option<T> {
        let slot = session.slot() as usize;
        if slot >= self.slots.len() {
            self.slots.resize_with(slot + 1, || None);
        }
        let old = self.slots.get_mut(slot)?.replace((session, value));
        if old.is_none() {
            self.len += 1;
        }
        old.map(|(_, v)| v)
    }

    /// The state of a session.
    pub(crate) fn get(&self, session: SessionId) -> Option<&T> {
        match self.slots.get(session.slot() as usize) {
            Some(Some((id, value))) if *id == session => Some(value),
            _ => None,
        }
    }

    /// The state of a session, for a change.
    pub(crate) fn get_mut(&mut self, session: SessionId) -> Option<&mut T> {
        match self.slots.get_mut(session.slot() as usize) {
            Some(Some((id, value))) if *id == session => Some(value),
            _ => None,
        }
    }

    /// Removes a session. Returns its state.
    pub(crate) fn remove(&mut self, session: SessionId) -> Option<T> {
        let entry = self.slots.get_mut(session.slot() as usize)?;
        match entry {
            Some((id, _)) if *id == session => {
                self.len -= 1;
                entry.take().map(|(_, v)| v)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::ShardId;
    use contract::testing::session;

    #[test]
    fn session_map_insert_get_remove() {
        let mut m = SessionMap::default();
        assert!(m.insert(session(3), 'a').is_none());
        assert_eq!(m.len(), 1);
        assert_eq!(m.get(session(3)), Some(&'a'));
        assert!(m.get(session(2)).is_none());
        assert!(m.get(session(9)).is_none());
        *m.get_mut(session(3)).unwrap() = 'b';
        assert_eq!(m.remove(session(3)), Some('b'));
        assert_eq!(m.remove(session(3)), None);
        assert_eq!(m.len(), 0);
    }

    #[test]
    fn session_map_stale_generation_does_not_match() {
        let mut m = SessionMap::default();
        let old = SessionId::new(ShardId(0), 5, 1).unwrap();
        let new = SessionId::new(ShardId(0), 5, 2).unwrap();
        m.insert(new, 1u8);
        assert!(m.get(old).is_none());
        assert!(m.remove(old).is_none());
        assert_eq!(m.get(new), Some(&1));
    }
}
