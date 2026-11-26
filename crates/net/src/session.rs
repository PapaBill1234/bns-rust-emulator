//! One session. PDB: `Session` (`source\Session.cpp`).
//!
//! The C++ session owns a socket, a 4008-byte receive buffer and a send
//! buffer. Here the runtime owns the socket and the send queue. The shard owns
//! the read buffer. A session keeps only the bytes of an unfinished frame.

use crate::idle_watcher::IdleState;
use contract::crypt::PacketCrypt;
use contract::id::SessionId;
use contract::time::Millis;

/// What made the session. The value is an index into the config list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionOwner {
    /// PDB: `Session::Accept` (CacheGate 0xE7C0). Index into `NetConfig::listeners`.
    Listener(u16),
    /// PDB: `Session::Connect` (CacheGate 0xE570). Index into `NetConfig::links`.
    Link(u16),
}

/// PDB: `Session`. A slot of the session list holds one value while the
/// session is open. A closed session has no value (no `CLOSED` state).
pub(crate) struct Session {
    /// PDB: `Session::_id`.
    pub(crate) id: SessionId,
    /// PDB: `Session::_crypt` and the `PacketBufferHandler` of the port.
    pub(crate) crypt: Box<dyn PacketCrypt>,
    /// PDB: `Session::_recvBuffer`. Empty while no frame is unfinished. An
    /// empty buffer from the shard pool has no heap block.
    pub(crate) recv_buffer: Vec<u8>,
    /// PDB: `Session::_lastRecvTime`.
    pub(crate) last_recv_time: Millis,
    /// The listener or the link.
    pub(crate) owner: SessionOwner,
    /// PDB: `Session::_minPacketSize`.
    pub(crate) min_packet_size: u32,
    /// The frame limit for one `received` call. 0 means no limit.
    pub(crate) max_frames_per_received: u32,
    /// PDB: the 2 bits of this session in `IdleStateTable::_table`.
    pub(crate) idle_state: IdleState,
    /// True when the listener has an idle rule (PDB: `Port::_idleStateTable != nullptr`).
    pub(crate) idle_watch: bool,
    /// True while the session is in the postponed list of the shard.
    pub(crate) postponed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_is_small() {
        // The memory target is 2 KiB for an idle session (net + core).
        assert!(size_of::<Session>() <= 96, "{}", size_of::<Session>());
    }
}
