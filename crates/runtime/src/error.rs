//! The error type of the crate.

use contract::{ListenerId, ShardId};
use core::net::SocketAddr;
use std::io;

/// An error from [`crate::run`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The config is not valid.
    #[error("config: {0}")]
    Config(&'static str),
    /// A listener could not bind its address.
    #[error("listener {listener:?} cannot bind {addr}: {source}")]
    Bind {
        /// The listener.
        listener: ListenerId,
        /// The address.
        addr: SocketAddr,
        /// The system error.
        source: io::Error,
    },
    /// The I/O backend failed.
    #[error("reactor: {0}")]
    Io(#[from] io::Error),
    /// A thread could not start.
    #[error("cannot start thread {name}: {source}")]
    Spawn {
        /// The thread name.
        name: String,
        /// The system error.
        source: io::Error,
    },
    /// A shard thread stopped with a panic. This is a bug in the stack or in
    /// the runtime.
    #[error("shard {0:?} stopped with a panic")]
    ShardPanic(ShardId),
    /// The handle already controls a runtime that runs.
    #[error("the handle is already in use by a runtime")]
    HandleInUse,
}
