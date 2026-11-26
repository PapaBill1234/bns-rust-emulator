//! The session layer: session table, frame split, crypt hookup, limits and
//! idle kick. It ports the session part of BloodLib (`Session`, `Port`,
//! `Network`, `IdleWatcher`).
//!
//! [`Net`] wraps one core ([`contract::Service`]) and implements
//! [`contract::stack::Stack`]. It is sans-IO: the runtime owns the sockets.
//!
//! ```text
//! runtime ──Stack::received(bytes)──▶ Net ──Event::Packet──▶ core
//! runtime ◀──IoAction::Write(wire)─── Net ◀──Action::Send─── core
//! ```
//!
//! Read `docs/style/net.md` for the choices and the patterns.
#![forbid(unsafe_code)]

mod config;
mod error;
mod idle_watcher;
mod network;
mod port;
mod session;

pub use config::{
    CryptFactory, DEFAULT_MAX_FRAMES_PER_RECEIVED, DEFAULT_MAX_SESSION, IDLE_SCAN_INTERVAL_MS, IdleConfig,
    LinkConfig, ListenerConfig, MINIMAL_PACKET_SIZE, NetConfig, SESSION_RECV_BUFFER_SIZE,
};
pub use error::NetError;
pub use network::Net;
