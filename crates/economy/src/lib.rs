//! Shared code of the Economy daemons (PostOfficeDaemon, MarketDealerDaemon,
//! CacheGate).
//!
//! C++ source: `src/Server/Economy/Shared` and the relay classes that the Economy daemons share.
//! The fragment packet code is in `proto::fragment`.
//!
//! The crate has no I/O, no clock and no locks. See `docs/style/economy.md`.
#![forbid(unsafe_code)]

pub mod relay_context;
pub mod text_packet;
pub mod text_stream_packet_crypt;
pub mod thread_free_packet_pump;

pub use relay_context::{EconomyHeader, RelayContextManager, RelayError, RelayResponse, ResultState};
pub use text_stream_packet_crypt::TextStreamPacketCrypt;
pub use thread_free_packet_pump::{FRAGMENT_TOTAL_LIMIT, PumpError, Pumped, tfpp_pump_packet};
