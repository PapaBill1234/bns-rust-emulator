//! The error types of the crate.

use contract::{DecodeError, EncodeError, SessionId};

/// Why a handler stops. The dispatch logs the error and closes the session,
/// as the C++ does when `PacketHandler` returns `false`.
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
    /// The command id has no handler (a null slot in a handler list, or an
    /// id out of the list).
    #[error("no handler for command {0}")]
    UnknownCommand(u16),
    /// The C++ handler returns `false` after its own log line.
    #[error("rejected: {0}")]
    Rejected(&'static str),
}

/// An error of a [`crate::market_db::MarketDb`] call. The C++ functions
/// give `false` and set `dbRetValue`.
#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum DbError {
    /// The call did not run (no transaction, prepare, bind, execute or fetch
    /// error). `dbRetValue` stays 0.
    #[error("db call failed")]
    Failed,
    /// The stored procedure gave a return value that is not 0.
    #[error("db return value {0}")]
    Return(i32),
}

impl DbError {
    /// PDB: `dbRetValue` after the call.
    #[must_use]
    pub const fn db_ret_value(self) -> i32 {
        match self {
            Self::Failed => 0,
            Self::Return(value) => value,
        }
    }
}

/// The result of a [`crate::market_db::MarketDb`] call.
pub type DbResult<T> = Result<T, DbError>;
