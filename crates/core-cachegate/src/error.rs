//! The error types of the crate.

use contract::{DecodeError, EncodeError, SessionId};

/// Why a handler stops. The dispatch logs the error and closes the session,
/// as the C++ does when a handler returns `false`
/// (`Session::handlePacket`, CacheGate 0xF750).
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum HandlerError {
    /// The packet body does not match the C++ format string.
    #[error("decode: {0}")]
    Decode(#[from] DecodeError),
    /// A reply did not fit in a frame.
    #[error("encode: {0}")]
    Encode(#[from] EncodeError),
    /// The core has no state for the session.
    #[error("unknown session {0}")]
    UnknownSession(SessionId),
    /// The command id has no handler (a null slot in
    /// `CacheGatePacketServerSideHandlerList`, or an id above the list).
    #[error("no handler for command {0}")]
    UnknownCommand(u16),
    /// The C++ handler returns `false` after its own log line.
    #[error("rejected: {0}")]
    Rejected(&'static str),
}

/// An error of a [`crate::store::CachedListStore`].
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum StoreError {
    /// The file does not exist.
    #[error("file not found")]
    NotFound,
    /// The file exists already (`CREATE_NEW` in the C++).
    #[error("file exists already")]
    AlreadyExists,
    /// Any other error of the backend.
    #[error("store: {0}")]
    Other(String),
}

/// Why `cached-list.config.xml` did not load.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum CachedListError {
    /// The text is not a well-formed XML document with a root element.
    #[error("xml syntax error at byte {0}")]
    Syntax(usize),
    /// The store could not read the file.
    #[error("store: {0}")]
    Store(#[from] StoreError),
}
