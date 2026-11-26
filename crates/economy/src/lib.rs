//! Shared code of the Economy daemons (PostOfficeDaemon, MarketDealerDaemon,
//! CacheGate).
//!
//! C++ source: `src/Server/Economy/Shared`, `src/Server/Packet/FragmentPacket.cpp`
//! and the relay classes that the Economy daemons share.
//!
//! The crate has no I/O, no clock and no locks. See `docs/style/economy.md`.
#![forbid(unsafe_code)]

pub mod fragment_packet;
pub mod relay_context;
pub mod text_packet;
pub mod thread_free_packet_pump;

pub use fragment_packet::{FragmentError, FragmentPacketConcatenater, MAX_FRAGMENT_PAYLOAD, fragments};
pub use relay_context::{
    EconomyHeader, RelayContextManager, RelayError, RelayHeader, RelayResponse, ResultState,
};
pub use thread_free_packet_pump::{Pumped, tfpp_pump_packet};
