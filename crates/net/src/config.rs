//! The config of the session layer.
//!
//! LIFT: no C++ file. The fields are the arguments of `Network::OpenPort`
//! (LobbyGate 0x20500) and `Network::SetMaxIdleTime` (LobbyGate 0x20860).

use contract::crypt::PacketCrypt;
use contract::id::{LinkId, ListenerId};
use core::fmt;
use std::sync::Arc;

/// Makes the first crypt of a new session.
///
/// The C++ port owns one `PacketBufferHandler` for all its sessions. A Rust
/// crypt has state for each session, so each session gets its own value.
pub type CryptFactory = Arc<dyn Fn() -> Box<dyn PacketCrypt> + Send + Sync>;

/// PDB: `SessionRecvBuffer::_buffer` has 4008 bytes (`Session::HandleEvent`, CacheGate 0xF1C0).
/// A frame that is larger can never be complete in the C++ server.
pub const SESSION_RECV_BUFFER_SIZE: usize = 4008;

/// PDB: `PacketBufferHandler::MinimalPacketSize` gives 2 for the trusted
/// handler (SmartCouponDaemon 0x21600) and the client handler (LobbyGate 0x219A0).
pub const MINIMAL_PACKET_SIZE: u32 = 2;

/// LIFT: name; CacheGate .rdata 0x4e408 = {10000, 10000, 16, 16}, indexed by the
/// `initialMode` argument of `Network::OpenPort`. Modes 0 and 1 are client
/// ports. Modes 2 and 3 are daemon ports.
pub const DEFAULT_MAX_SESSION: [u32; 4] = [10_000, 10_000, 16, 16];

/// PDB: `IdleWatcher::run` (LobbyGate 0x24FF0) waits 5000 ms between scans.
pub const IDLE_SCAN_INTERVAL_MS: u64 = 5000;

// LIFT: no C++ source. The C++ server has no limit of packets for each read.
// One C++ read gives 4008 bytes at most: 2004 packets of the minimal size.
/// The default limit of frames for one `received` call on a client listener.
pub const DEFAULT_MAX_FRAMES_PER_RECEIVED: u32 = 2048;

/// The idle rule of one listener. PDB: `IdleStateTable` (`_maxIdleTime`, `_disconnect`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleConfig {
    /// The idle limit in seconds. PDB: the `maxIdleTime` argument of
    /// `IdleStateTable::Create` (LobbyGate 0x24CD0). The table keeps `1000 * maxIdleTime`.
    pub max_idle_time: u32,
    /// True: close an idle session. False: only write the log line.
    pub disconnect: bool,
}

impl IdleConfig {
    /// PDB: `IdleStateTable::_maxIdleTime`, in milliseconds.
    #[must_use]
    pub const fn max_idle_time_ms(&self) -> u64 {
        1000 * self.max_idle_time as u64
    }
}

/// One listen port. PDB: `Port` with `_portNumber != 0`.
#[derive(Clone)]
pub struct ListenerConfig {
    /// The id that the runtime gives in `Stack::accept`.
    pub id: ListenerId,
    /// Makes the first crypt of each accepted session.
    pub crypt: CryptFactory,
    /// PDB: `Port::_maxSession`. The limit of sessions of this listener on one shard.
    pub max_session: u32,
    /// PDB: `Session::_minPacketSize`. The split loop waits below this size.
    pub min_packet_size: u32,
    /// The limit of frames that one `received` call handles for a session.
    /// 0 means no limit. The rest waits for the next tick.
    pub max_frames_per_received: u32,
    /// The idle rule. `None` means no idle watch (no `Port::_idleStateTable`).
    pub idle: Option<IdleConfig>,
}

impl ListenerConfig {
    /// A client listener with the C++ defaults (`initialMode` 0).
    #[must_use]
    pub fn new(id: ListenerId, crypt: CryptFactory) -> Self {
        Self {
            id,
            crypt,
            max_session: DEFAULT_MAX_SESSION[0],
            min_packet_size: MINIMAL_PACKET_SIZE,
            max_frames_per_received: DEFAULT_MAX_FRAMES_PER_RECEIVED,
            idle: None,
        }
    }
}

impl fmt::Debug for ListenerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListenerConfig")
            .field("id", &self.id)
            .field("max_session", &self.max_session)
            .field("min_packet_size", &self.min_packet_size)
            .field("max_frames_per_received", &self.max_frames_per_received)
            .field("idle", &self.idle)
            .finish_non_exhaustive()
    }
}

/// One outgoing link. PDB: `Port` with `_portNumber == 0`.
#[derive(Clone)]
pub struct LinkConfig {
    /// The id that the runtime gives in `Stack::connected`.
    pub id: LinkId,
    /// Makes the first crypt of each connected session.
    pub crypt: CryptFactory,
    /// PDB: `Session::_minPacketSize`.
    pub min_packet_size: u32,
    /// The limit of frames that one `received` call handles for a session.
    /// 0 means no limit (the default: a daemon is a trusted peer).
    pub max_frames_per_received: u32,
}

impl LinkConfig {
    /// A link with the C++ defaults.
    #[must_use]
    pub fn new(id: LinkId, crypt: CryptFactory) -> Self {
        Self {
            id,
            crypt,
            min_packet_size: MINIMAL_PACKET_SIZE,
            max_frames_per_received: 0,
        }
    }
}

impl fmt::Debug for LinkConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkConfig")
            .field("id", &self.id)
            .field("min_packet_size", &self.min_packet_size)
            .field("max_frames_per_received", &self.max_frames_per_received)
            .finish_non_exhaustive()
    }
}

/// The config of one [`crate::Net`]. All shards can share one value.
#[derive(Clone, Debug)]
pub struct NetConfig {
    /// The listen ports.
    pub listeners: Vec<ListenerConfig>,
    /// The outgoing links.
    pub links: Vec<LinkConfig>,
    /// The limit of accepted sessions on one shard, over all listeners.
    /// Link sessions do not count: a client flood must not stop a daemon link.
    pub max_session: u32,
    /// The limit of one wire frame in bytes. An unfinished frame never keeps more.
    pub max_frame_size: usize,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            listeners: Vec::new(),
            links: Vec::new(),
            max_session: DEFAULT_MAX_SESSION[0],
            max_frame_size: SESSION_RECV_BUFFER_SIZE,
        }
    }
}

impl NetConfig {
    pub(crate) fn listener(&self, id: ListenerId) -> Option<(u16, &ListenerConfig)> {
        let index = self.listeners.iter().position(|l| l.id == id)?;
        Some((u16::try_from(index).ok()?, self.listeners.get(index)?))
    }

    pub(crate) fn link(&self, id: LinkId) -> Option<(u16, &LinkConfig)> {
        let index = self.links.iter().position(|l| l.id == id)?;
        Some((u16::try_from(index).ok()?, self.links.get(index)?))
    }
}
