//! The error type of the crate.

use contract::crypt::CryptError;
use thiserror::Error;

/// A fault in the session layer. Each fault closes one session or refuses
/// one connection. No fault stops the shard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NetError {
    /// The crypt refused the frame header.
    /// PDB: `PacketBufferHandler::ToPacket` gives a value below 0 (`Session::handlePacket`, CacheGate 0xF750).
    #[error("[session], invalid packet size, crypt error {0}")]
    InvalidHeader(u8),
    /// The crypt gave a frame length of 0. The split loop cannot go on.
    #[error("[session], invalid packet size, 0")]
    EmptyFrame,
    /// The frame is larger than the limit, or the unfinished bytes fill the
    /// receive limit and no frame is complete.
    /// PDB: `Session::HandleEvent` "invalid received size" (CacheGate 0xF1C0).
    #[error("[session], invalid received size, {size}, max {max}")]
    InvalidReceivedSize {
        /// The size that the peer asked for.
        size: usize,
        /// The limit from the config.
        max: usize,
    },
    /// The crypt could not decrypt the frame.
    #[error("[session], decrypt failed, crypt error {0}")]
    Decrypt(u8),
    /// The plain frame has no command id.
    #[error("[session], packet has no command id")]
    NoCommand,
    /// One `received` call gave more frames than the limit.
    #[error("[session], too many packets in one read, max {max}")]
    TooManyFrames {
        /// The limit from the config.
        max: u32,
    },
    /// The crypt could not encrypt a frame of the core.
    #[error("[session], cannot send packet; encrypt failed, crypt error {0}")]
    Encrypt(u8),
    /// The session table is full. PDB: `Port::makeSession` (CacheGate 0x19420).
    #[error("Session List if full, {max}")]
    SessionListFull {
        /// The limit that was hit.
        max: u32,
    },
    /// The config has no listener with this id.
    #[error("[port], cannot make session, id: {0}")]
    UnknownPort(u16),
}

impl NetError {
    pub(crate) fn header(e: CryptError) -> Self {
        Self::InvalidHeader(e.code)
    }

    pub(crate) fn decrypt(e: CryptError) -> Self {
        Self::Decrypt(e.code)
    }
}
