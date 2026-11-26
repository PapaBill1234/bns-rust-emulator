//! Load simulator (many fake sessions against a core) and the packet-replay harness.
//!
//! | Module | Content |
//! | --- | --- |
//! | [`sim`] | The simulator: shard threads, simulated clock, timers, cross-shard posts |
//! | [`script`] | [`script::ClientScript`] and [`script::LinkScript`]: the fake peers |
//! | [`services`] | The built-in `echo`, `login` and `lobbygate` services with their scripts |
//! | [`report`] | The result table and the JSON line |
//! | [`hist`] | The log-bucket latency histogram |
//! | [`rss`] | The memory of the process from `/proc` |
//! | [`replay`] | The packet-replay harness: a file of events and expected outputs |
//!
//! The simulator ([`sim`]) has no sockets and does not depend on `runtime` or
//! `net`. It drives any `contract::Service`. The `lobbygate` service uses the
//! `core-lobbygate` and `crypto` crates (`crypto::handshake_client` is the client side of
//! the handshake).
#![forbid(unsafe_code)]

pub mod error;
pub mod hist;
pub mod registry;
pub mod replay;
pub mod report;
pub mod rss;
pub mod script;
pub mod services;
pub mod sim;

pub use error::Error;
