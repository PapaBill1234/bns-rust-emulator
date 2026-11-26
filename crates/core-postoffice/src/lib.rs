//! The core of PostOfficeDaemon: mail between worlds.
//!
//! C++ source: `src/Server/Economy/PostOfficeDaemon` of bns-lift.
//!
//! The core has no sockets, no clock, no locks and no threads. See
//! `docs/style/core-postoffice.md` for the choices and the patterns.
#![forbid(unsafe_code)]

mod agent_packet_handler;
mod cache_gate_packet_handler;
mod cached_watchdog;
pub mod error;
mod management_packet_handler;
pub mod packets;
pub mod post_context;
pub mod post_office_config;
pub mod post_office_daemon;
pub mod post_office_db;
pub mod relay_context;
mod unsent_post_context;
pub mod world_config_manager;
mod world_packet_handler;

#[cfg(test)]
mod proto_compare;
#[cfg(test)]
mod tests;

pub use error::HandlerError;
pub use post_office_config::PostOfficeConfig;
pub use post_office_daemon::{Msg, PostOfficeDaemon};
pub use post_office_db::{Job, MemoryStore, PostOfficeStore, StoreRunner};
