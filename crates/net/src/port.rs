//! The session list. PDB: `Port` (`source\Port.cpp`).
//!
//! The C++ port has a fixed array of session pointers and scans it for an
//! empty slot. Here one list serves all listeners and links of a shard. It is
//! a slab: a free queue gives the slot, a generation makes an old id stale.

use crate::session::Session;
use contract::id::{SessionId, ShardId};
use std::collections::VecDeque;

struct Slot {
    /// The generation of the next or the current session. Never 0.
    generation: u16,
    session: Option<Session>,
}

/// PDB: `Port::_sessionList`.
#[derive(Default)]
pub(crate) struct SessionList {
    slots: Vec<Slot>,
    // LIFT: no C++ source (`Port::makeSession` scans for the first empty slot,
    // CacheGate 0x19420). A queue uses a free slot again as late as possible,
    // so the 16-bit generation of one slot wraps as late as possible.
    free: VecDeque<u32>,
}

impl SessionList {
    /// PDB: `Port::makeSession` (CacheGate 0x19420). `make` gets the new id.
    /// Returns `None` when the list has no more slot numbers.
    pub(crate) fn make_session(
        &mut self,
        shard: ShardId,
        make: impl FnOnce(SessionId) -> Session,
    ) -> Option<SessionId> {
        let slot = match self.free.pop_front() {
            Some(slot) => slot,
            None => {
                let slot = u32::try_from(self.slots.len()).ok()?;
                self.slots.push(Slot {
                    generation: 1,
                    session: None,
                });
                slot
            }
        };
        let entry = self.slots.get_mut(slot as usize)?;
        let Some(id) = SessionId::new(shard, slot, entry.generation) else {
            debug_assert!(false, "generation 0 in the session list");
            return None;
        };
        entry.session = Some(make(id));
        Some(id)
    }

    /// PDB: `Port::GetSession`. A stale id gives `None`.
    pub(crate) fn get_session(&mut self, id: SessionId) -> Option<&mut Session> {
        let entry = self.slots.get_mut(id.slot() as usize)?;
        entry.session.as_mut().filter(|s| s.id == id)
    }

    /// PDB: `Port::RemoveSession`. A stale id gives `None`.
    pub(crate) fn remove_session(&mut self, id: SessionId) -> Option<Session> {
        let entry = self.slots.get_mut(id.slot() as usize)?;
        if entry.session.as_ref().is_none_or(|s| s.id != id) {
            return None;
        }
        let session = entry.session.take();
        entry.generation = match entry.generation.wrapping_add(1) {
            0 => 1,
            g => g,
        };
        self.free.push_back(id.slot());
        session
    }

    /// The number of slots, used and free.
    pub(crate) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// The session in a slot, for a scan of all sessions.
    pub(crate) fn session_at(&mut self, slot: usize) -> Option<&mut Session> {
        self.slots.get_mut(slot)?.session.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idle_watcher::IdleState;
    use crate::session::SessionOwner;
    use contract::crypt::{CryptError, PacketCrypt};
    use contract::time::Millis;

    struct NoCrypt;

    impl PacketCrypt for NoCrypt {
        fn name(&self) -> &'static str {
            "TEST_NONE"
        }
        fn frame_len(&self, _head: &[u8]) -> Result<Option<usize>, CryptError> {
            Ok(None)
        }
        fn decrypt<'b>(&mut self, wire: &'b mut [u8], _s: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
            Ok(wire)
        }
        fn encrypt(&mut self, _plain: &[u8], _out: &mut Vec<u8>) -> Result<(), CryptError> {
            Ok(())
        }
    }

    fn session(id: SessionId) -> Session {
        Session {
            id,
            crypt: Box::new(NoCrypt),
            recv_buffer: Vec::new(),
            last_recv_time: Millis(0),
            owner: SessionOwner::Listener(0),
            min_packet_size: 2,
            max_frames_per_received: 0,
            idle_state: IdleState::NOT_AVAILABLE,
            idle_watch: false,
            postponed: false,
        }
    }

    #[test]
    fn remove_session_generation_wraps_past_zero() {
        let mut list = SessionList::default();
        let mut last = None;
        for _ in 0..70_000u32 {
            let id = list.make_session(ShardId(0), session).unwrap();
            assert_eq!(id.slot(), 0);
            assert_ne!(id.generation(), 0);
            assert_ne!(Some(id), last);
            assert!(list.get_session(id).is_some());
            if let Some(old) = last {
                assert!(list.get_session(old).is_none());
                assert!(list.remove_session(old).is_none());
            }
            assert!(list.remove_session(id).is_some());
            last = Some(id);
        }
        assert_eq!(list.slot_count(), 1);
    }

    #[test]
    fn make_session_uses_the_oldest_free_slot() {
        let mut list = SessionList::default();
        let a = list.make_session(ShardId(0), session).unwrap();
        let b = list.make_session(ShardId(0), session).unwrap();
        list.remove_session(b);
        list.remove_session(a);
        let c = list.make_session(ShardId(0), session).unwrap();
        assert_eq!(c.slot(), b.slot());
        assert!(list.get_session(a).is_none());
        assert!(list.get_session(b).is_none());
    }
}
