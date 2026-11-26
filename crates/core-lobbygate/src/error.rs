//! The error type of the crate.

use contract::{DecodeError, EncodeError, SessionId};

/// An error of one handler. The dispatch closes the session that sent the
/// packet (the C++ handler returns `false`).
#[derive(Debug, thiserror::Error)]
pub enum HandlerError {
    /// A packet body is not valid.
    #[error("decode: {0}")]
    Decode(#[from] DecodeError),
    /// A packet does not fit.
    #[error("encode: {0}")]
    Encode(#[from] EncodeError),
    /// The session has no state on this shard.
    #[error("unknown session {0}")]
    UnknownSession(SessionId),
    /// No handler exists for the command in the state of the session.
    /// PDB: the log text `Unknown packet command %d` (LobbyGate 0x6b70) and
    /// `handle fail, no such cmd` (LobbyGate 0x9660).
    #[error("unknown packet command {0}")]
    UnknownCommand(u16),
    /// The client version is not the server version.
    /// PDB: the log text `Invalid version %d (Current %d)` (LobbyGate 0x14470).
    #[error("invalid version {0}")]
    InvalidVersion(i16),
    /// The crypto handshake failed. PDB: `Session::FailHandshake`.
    #[error("handshake fail")]
    Handshake,
    /// A fragment of a fragment packet is not valid.
    /// PDB: `FragmentPacketConcatenater::Add` returns `false`.
    #[error("fragment packet: bad fragment")]
    Fragment,
    /// The session has no client key. PDB: the log text `invalid clikey`.
    #[error("invalid clikey")]
    InvalidCliKey,
    /// The LobbyD link is down. PDB: the log text `failed to get lobbyd session`.
    #[error("lobbyd is not connected")]
    LobbyDNotConnected,
}

impl From<proto::client::DecodeError> for HandlerError {
    fn from(e: proto::client::DecodeError) -> Self {
        Self::Decode(e.error)
    }
}

impl From<proto::client::EncodeError> for HandlerError {
    fn from(e: proto::client::EncodeError) -> Self {
        match e {
            proto::client::EncodeError::Wire(e) => Self::Encode(e),
            proto::client::EncodeError::Input(e) => Self::Decode(e),
        }
    }
}
