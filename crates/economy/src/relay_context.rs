//! Relay headers and the relay context table.
//!
//! C++ source: `RelayContext.cpp`, `RelayTimeContext.cpp` and
//! `RelayTimeoutChecker.cpp` of the Economy daemons.
//!
//! A daemon sends a request through CacheGate to a cache daemon. The relay
//! context keeps the request data until the response or the timeout comes.

use std::collections::{BTreeSet, HashMap};

use contract::{DecodeError, EncodeError, Millis, Reader, Writer};
use thiserror::Error;

/// The header of each cache-economy packet. Format `"hhq"` after the command.
///
/// PDB: `EconomyHeader` (PostOfficeDaemon).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EconomyHeader {
    /// PDB: `_fromWid`.
    pub from_wid: u16,
    /// PDB: `_toWid`.
    pub to_wid: u16,
    /// PDB: `_relayTid`.
    pub relay_tid: u64,
}

impl EconomyHeader {
    /// Reads `"hhq"`.
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            from_wid: r.u16()?,
            to_wid: r.u16()?,
            relay_tid: r.u64()?,
        })
    }

    /// Writes `"hhq"`.
    pub fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.from_wid)?.u16(self.to_wid)?.u64(self.relay_tid)?;
        Ok(())
    }
}

/// The CacheGate relay header. Format `"hhqhq"` after the CacheGate command.
///
/// PDB: `RelayHeader` (PostOfficeDaemon). `composeRelayHeader` (0x6dd0) writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RelayHeader {
    /// PDB: `_fromWid`.
    pub from_wid: u16,
    /// PDB: `_toWid`.
    pub to_wid: u16,
    /// PDB: `_relayTid`.
    pub relay_tid: u64,
    /// PDB: `_hint`. The command of the economy request.
    pub hint: u16,
    /// PDB: `_reserved`.
    pub reserved: u64,
}

impl RelayHeader {
    /// Reads `"hhqhq"`.
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            from_wid: r.u16()?,
            to_wid: r.u16()?,
            relay_tid: r.u64()?,
            hint: r.u16()?,
            reserved: r.u64()?,
        })
    }

    /// Writes `"hhqhq"`.
    pub fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.from_wid)?
            .u16(self.to_wid)?
            .u64(self.relay_tid)?
            .u16(self.hint)?
            .u64(self.reserved)?;
        Ok(())
    }
}

/// PDB: enum `RelayResponse::ResultState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultState(pub u8);

impl ResultState {
    /// PDB: `RESULTSTATE_SUCCESS`.
    pub const SUCCESS: Self = Self(1);
    /// PDB: `RESULTSTATE_FAILURE`.
    pub const FAILURE: Self = Self(2);
    /// PDB: `RESULTSTATE_RELAY_ERROR`.
    pub const RELAY_ERROR: Self = Self(3);
    /// PDB: `RESULTSTATE_RELAY_TIMEOUT`.
    pub const RELAY_TIMEOUT: Self = Self(4);
}

/// PDB: `RelayResponse`. The result of one relay request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayResponse {
    /// PDB: `_resultState`.
    pub result_state: ResultState,
    /// PDB: `_failReason`.
    pub fail_reason: u16,
}

/// Why a relay table call failed. The text is the C++ log text.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum RelayError {
    /// PDB: `RelayContextManager::AddContext` (0x1cb80) found the id.
    #[error("relay context duplication, relayTid:0x{0:X}")]
    Duplicate(u64),
    /// PDB: `RelayContextManager::GetContext` (0x1c910) found nothing.
    #[error("no such relay context, relayTid:0x{0:X}")]
    NoSuchContext(u64),
    /// PDB: `RelayContext::ProcessRelayResponse` (0x1c090) status guard.
    #[error("relay status is not waiting, relayTid:0x{0:X}")]
    NotWaiting(u64),
}

/// PDB: enum `RelayContext::RelayStatus`. `FINISH` and `TIMEOUT` are the
/// states of a context that the table already removed, so the port keeps
/// only the first two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelayStatus {
    Init,
    Waiting,
}

#[derive(Debug)]
struct Entry<C> {
    context: C,
    status: RelayStatus,
    limit: Option<u64>,
}

/// The relay contexts of one shard, with their time limits.
///
/// PDB: `RelayContextManager` and `RelayTimeContextManager`. `C` is the
/// daemon data of one request (the C++ subclasses of `RelayContext`).
#[derive(Debug)]
pub struct RelayContextManager<C> {
    contexts: HashMap<u64, Entry<C>>,
    times: BTreeSet<(u64, u64)>,
    id_seed: u64,
    tag: u64,
}

impl<C> RelayContextManager<C> {
    /// Bits of the relay id that hold the sequence number.
    pub const SEQ_BITS: u32 = 56;

    /// Makes an empty table. `tag` goes into bits 63..56 of each new id.
    ///
    // PARITY: the C++ id is a plain counter. The tag tells which shard made
    // the id, so a response finds its shard. Tag 0 gives the C++ ids.
    #[must_use]
    pub fn new(tag: u8) -> Self {
        Self {
            contexts: HashMap::new(),
            times: BTreeSet::new(),
            id_seed: 0,
            tag: (tag as u64) << Self::SEQ_BITS,
        }
    }

    /// The tag of a relay id.
    #[must_use]
    pub const fn tag_of(relay_tid: u64) -> u8 {
        (relay_tid >> Self::SEQ_BITS) as u8
    }

    /// Makes the next relay id. The id is never 0.
    ///
    /// PDB: `RelayContextManager::GenerateRelayTid`. ❓ The name is from the lift.
    pub fn next_relay_tid(&mut self) -> u64 {
        let mask = (1u64 << Self::SEQ_BITS) - 1;
        self.id_seed = (self.id_seed + 1) & mask;
        if self.id_seed == 0 {
            self.id_seed = 1;
        }
        self.tag | self.id_seed
    }

    /// Adds a context in the `INIT` state. `limit` is the time limit; `None`
    /// means no timeout (C++: `relayTimeoutInterval == 0`).
    ///
    /// PDB: `RelayContextManager::AddContext` (0x1cb80),
    /// `RelayTimeContextManager::AddContext`.
    pub fn add_context(
        &mut self,
        relay_tid: u64,
        context: C,
        limit: Option<Millis>,
    ) -> Result<(), RelayError> {
        if self.contexts.contains_key(&relay_tid) {
            return Err(RelayError::Duplicate(relay_tid));
        }
        let limit = limit.map(|m| m.0);
        if let Some(l) = limit {
            self.times.insert((l, relay_tid));
        }
        self.contexts.insert(
            relay_tid,
            Entry {
                context,
                status: RelayStatus::Init,
                limit,
            },
        );
        Ok(())
    }

    /// Marks the request as sent. PDB: `RelayContext::ProcessRelayRequest` (0x1bb30) tail.
    pub fn set_waiting(&mut self, relay_tid: u64) {
        if let Some(e) = self.contexts.get_mut(&relay_tid) {
            e.status = RelayStatus::Waiting;
        }
    }

    /// PDB: `RelayContextManager::GetContext` (0x1c910).
    #[must_use]
    pub fn get_context(&self, relay_tid: u64) -> Option<&C> {
        self.contexts.get(&relay_tid).map(|e| &e.context)
    }

    /// PDB: `RelayContextManager::RemoveContext` (0x1ce10). Also removes the time entry.
    pub fn remove_context(&mut self, relay_tid: u64) -> Option<C> {
        let e = self.contexts.remove(&relay_tid)?;
        if let Some(l) = e.limit {
            self.times.remove(&(l, relay_tid));
        }
        Some(e.context)
    }

    /// Takes a context for its response. The status must be `WAITING`; if not,
    /// the context stays in the table, as in the C++.
    ///
    /// PDB: `RelayContext::ProcessRelayResponse` (0x1c090).
    pub fn take_waiting(&mut self, relay_tid: u64) -> Result<C, RelayError> {
        match self.contexts.get(&relay_tid) {
            None => Err(RelayError::NoSuchContext(relay_tid)),
            Some(e) if e.status != RelayStatus::Waiting => Err(RelayError::NotWaiting(relay_tid)),
            Some(_) => self
                .remove_context(relay_tid)
                .ok_or(RelayError::NoSuchContext(relay_tid)),
        }
    }

    /// Takes the next context with `limit < now`. Call it until it gives `None`.
    ///
    /// PDB: `RelayTimeoutChecker::OnTimer`, `RelayContext::ProcessRelayTimeout` (0x1c480).
    pub fn take_expired(&mut self, now: Millis) -> Option<(u64, C)> {
        let &(limit, relay_tid) = self.times.first()?;
        if limit >= now.0 {
            return None;
        }
        self.times.remove(&(limit, relay_tid));
        let e = self.contexts.remove(&relay_tid)?;
        Some((relay_tid, e.context))
    }

    /// The count of contexts.
    #[must_use]
    pub fn len(&self) -> usize {
        self.contexts.len()
    }

    /// True when the table is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.contexts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_round_trip() {
        let h = RelayHeader {
            from_wid: 1010,
            to_wid: 1020,
            relay_tid: 7,
            hint: 1031,
            reserved: 0,
        };
        let mut buf = Vec::new();
        h.encode(&mut Writer::new(&mut buf, 64)).unwrap();
        assert_eq!(buf.len(), 22);
        assert_eq!(RelayHeader::decode(&mut Reader::new(&buf)).unwrap(), h);
        let e = EconomyHeader {
            from_wid: 1,
            to_wid: 2,
            relay_tid: 3,
        };
        buf.clear();
        e.encode(&mut Writer::new(&mut buf, 64)).unwrap();
        assert_eq!(EconomyHeader::decode(&mut Reader::new(&buf)).unwrap(), e);
        assert!(EconomyHeader::decode(&mut Reader::new(&buf[..5])).is_err());
    }

    #[test]
    fn next_relay_tid_has_tag_and_skips_zero() {
        let mut m = RelayContextManager::<()>::new(2);
        let a = m.next_relay_tid();
        assert_eq!(a, (2 << 56) | 1);
        assert_eq!(RelayContextManager::<()>::tag_of(a), 2);
        m.id_seed = (1 << 56) - 1;
        assert_eq!(m.next_relay_tid(), (2 << 56) | 1);
        assert_eq!(RelayContextManager::<()>::new(0).next_relay_tid(), 1);
    }

    #[test]
    fn take_waiting_guards() {
        let mut m = RelayContextManager::new(0);
        assert_eq!(m.take_waiting(5), Err(RelayError::NoSuchContext(5)));
        m.add_context(5, "a", Some(Millis(100))).unwrap();
        assert_eq!(m.add_context(5, "b", None), Err(RelayError::Duplicate(5)));
        assert_eq!(m.take_waiting(5), Err(RelayError::NotWaiting(5)));
        assert_eq!(m.get_context(5), Some(&"a"));
        m.set_waiting(5);
        assert_eq!(m.take_waiting(5), Ok("a"));
        assert!(m.is_empty());
        assert_eq!(m.take_expired(Millis(1000)), None);
    }

    #[test]
    fn take_expired_order_and_limit() {
        let mut m = RelayContextManager::new(0);
        m.add_context(1, 'a', Some(Millis(200))).unwrap();
        m.add_context(2, 'b', Some(Millis(100))).unwrap();
        m.add_context(3, 'c', None).unwrap();
        assert_eq!(m.take_expired(Millis(100)), None);
        assert_eq!(m.take_expired(Millis(201)), Some((2, 'b')));
        assert_eq!(m.take_expired(Millis(201)), Some((1, 'a')));
        assert_eq!(m.take_expired(Millis(u64::MAX)), None);
        assert_eq!(m.len(), 1);
        assert_eq!(m.remove_context(3), Some('c'));
    }
}
