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
