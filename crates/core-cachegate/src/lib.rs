//! The CacheGate core: the relay between the game servers of a world group
//! (clients, public port) and the CacheD daemons of the worlds (links).
//!
//! Source: bns-lift `src/Server/Economy/CacheGate` (2019 build with PDB).
//! The core is sans-IO: see [`contract::Service`].
//!
//! | C++ file | Module |
//! | --- | --- |
//! | `CacheGate.cpp` | [`cache_gate`] |
//! | `CacheD.cpp` | [`cache_d`] |
//! | `CacheDChannel.cpp` | `cache_d_channel` |
//! | `ClientManager.cpp` | `client_manager` |
//! | `CacheGateSessionHandler.cpp` | `cache_gate_session_handler` |
//! | `Packet/CacheGatePacketCommand.h` | `proto::cache_gate` |
//! | `BloodLib` `SendFragmentPacketConcatenater` | `proto::fragment` (the relay header read is in `fragment_packet`) |
//!
//! The style notes of this crate are in `STYLE.md` (the root of the repo).
#![forbid(unsafe_code)]

pub mod cache_d;
mod cache_d_channel;
pub mod cache_gate;
mod cache_gate_session_handler;
mod client_manager;
pub mod error;
mod fragment_packet;
mod session_map;
pub mod store;

pub use cache_d::{
    CACHED_LIST_CONFIG_FILE, CACHED_LIST_SAMPLE_CONFIG, CacheD, CachedListEntry, CachedListFile,
    parse_cached_list_config,
};
pub use cache_gate::{AddSessionResult, CacheGate, CacheGateConfig, Config, Job, Msg};
pub use error::{CachedListError, HandlerError, StoreError};
pub use store::{CachedListStore, InMemoryCachedListStore, StoreJobRunner};

#[cfg(test)]
mod tests;
