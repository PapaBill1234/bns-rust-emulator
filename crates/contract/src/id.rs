//! Identity types. Each is a small `Copy` value. None owns memory.

use core::fmt;
use core::num::NonZeroU64;

/// The index of one shard. A shard is one OS thread with its own event loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShardId(pub u16);

/// A generational handle to one session in the session table of one shard.
///
/// Layout of the `u64`:
///
/// | Bits | Field |
/// | --- | --- |
/// | 63..48 | shard |
/// | 47..32 | generation (never 0) |
/// | 31..0 | slot index |
///
/// A slot gets a new generation each time it is used again. An old id then
/// does not match, so a late message for a closed session cannot reach a new
/// session in the same slot.
///
/// PDB: `Session::_id` (`unsigned __int64`). The C++ logs print it as
/// `SessionId:0x%I64X`. [`fmt::Display`] gives the same form.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(NonZeroU64);

impl SessionId {
    /// Makes an id. Returns `None` when `generation` is 0.
    #[must_use]
    pub const fn new(shard: ShardId, slot: u32, generation: u16) -> Option<Self> {
        let raw = ((shard.0 as u64) << 48) | ((generation as u64) << 32) | slot as u64;
        if generation == 0 {
            return None;
        }
        match NonZeroU64::new(raw) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// Reads an id from its `u64` form. Returns `None` for an invalid value.
    #[must_use]
    pub const fn from_raw(raw: u64) -> Option<Self> {
        if (raw >> 32) & 0xFFFF == 0 {
            return None;
        }
        match NonZeroU64::new(raw) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// The `u64` form. Use it for logs and for ids in daemon packets.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0.get()
    }

    /// The shard that owns the session.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // The shift leaves 16 bits.
    pub const fn shard(self) -> ShardId {
        ShardId((self.0.get() >> 48) as u16)
    }

    /// The slot index in the session table of the shard.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // The mask leaves 32 bits.
    pub const fn slot(self) -> u32 {
        (self.0.get() & 0xFFFF_FFFF) as u32
    }

    /// The generation of the slot.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // The mask leaves 16 bits.
    pub const fn generation(self) -> u16 {
        ((self.0.get() >> 32) & 0xFFFF) as u16
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:X}", self.raw())
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SessionId(s{}:{}#{})",
            self.shard().0,
            self.slot(),
            self.generation()
        )
    }
}

/// One listen port of a daemon (for example the client port of LobbyGate).
///
/// The host config maps the id to an address. The core never sees an address.
/// PDB: `Session::_createdPort`, the `Port` id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListenerId(pub u16);

/// One outgoing daemon link (for example LobbyGate to LobbyDaemon).
///
/// The host config maps the id to an address and a reconnect rule.
/// PDB: the `portId` of `Channel::MakeSession`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(pub u16);

/// A timer name that the core chooses. The core gets it back in
/// [`crate::Event::Timer`].
///
/// A core can pack a session slot and a timer kind into the value.
/// Tokens are local to one shard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerToken(pub u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_id_round_trip() {
        let id = SessionId::new(ShardId(3), 0x1234_5678, 9).unwrap();
        assert_eq!(id.shard(), ShardId(3));
        assert_eq!(id.slot(), 0x1234_5678);
        assert_eq!(id.generation(), 9);
        assert_eq!(SessionId::from_raw(id.raw()), Some(id));
        assert_eq!(id.to_string(), "0x3000912345678");
    }

    #[test]
    fn generation_zero_is_invalid() {
        assert!(SessionId::new(ShardId(0), 1, 0).is_none());
        assert!(SessionId::from_raw(0).is_none());
        assert!(SessionId::from_raw(1).is_none());
    }

    #[test]
    fn option_has_no_size_cost() {
        assert_eq!(size_of::<Option<SessionId>>(), 8);
    }
}
