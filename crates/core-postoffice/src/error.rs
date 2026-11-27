//! The error type of the crate (STYLE R8).

use contract::{DecodeError, EncodeError};
use thiserror::Error;

/// Why a handler stopped. The dispatch logs it and closes the session, as
/// the C++ does on a `false` return.
#[derive(Debug, Error)]
pub enum HandlerError {
    /// A packet did not decode.
    #[error("failed to decompose packet: {0}")]
    Decode(#[from] DecodeError),
    /// A reply did not fit the frame.
    #[error("failed to compose packet: {0}")]
    Encode(#[from] EncodeError),
    /// A text packet did not decompose (`TextPacket::DecomposeText` returned 0).
    #[error("failed to decompose command")]
    Text,
    /// The command has no handler for this session.
    #[error("invalid packet command, command:{0}")]
    InvalidCommand(u16),
    /// The handler sent a fail reply. The session must close.
    #[error("request refused, failReason:{0}")]
    Refused(u16),
}
