//! SmartCouponDaemon logic as a sans-IO `contract::Service`.
//!
//! | C++ file | Module |
//! | --- | --- |
//! | `SmartCouponDaemon.cpp` | [`smart_coupon_daemon`] |
//! | `DaemonChannel.cpp` | [`daemon_channel`] |
//! | `DaemonPacketHandler.cpp` | `daemon_packet_handler` |
//! | `ManagerChannel.cpp` | [`manager_channel`] |
//! | `ManagerPacketHandler.cpp` | `manager_packet_handler` |
//! | `GameEventWorker.cpp` | [`game_event_worker`] |
//! | `CouponJob.cpp` | [`coupon_job`] |
//! | `EventNotiJob.cpp` | [`event_noti_job`] |
//! | `NPServiceChannel.cpp` | [`np_service_channel`] |
//! | `NPMessageHandler.cpp` | `np_message_handler` |
//! | `SmartCouponDB.cpp` | [`smart_coupon_db`] |
//! | `SmartCouponPacket*.h` | [`packets`] |
//!
//! The core has one state. The host must run it on one shard.
#![forbid(unsafe_code)]

pub mod coupon_job;
pub mod daemon_channel;
mod daemon_packet_handler;
pub mod error;
pub mod event_noti_job;
pub mod game_event_worker;
pub mod manager_channel;
mod manager_packet_handler;
mod np_message_handler;
pub mod np_service_channel;
pub mod packets;
pub mod smart_coupon_daemon;
pub mod smart_coupon_db;

#[cfg(test)]
mod proto_swap_tests;
#[cfg(test)]
mod tests;

pub use error::ConfigError;
pub use smart_coupon_daemon::{Config, Job, Msg, SmartCouponConfig, SmartCouponDaemon};

/// The context type of this core.
// LIFT: short name for the `contract::Cx` of this core. No PDB source.
pub(crate) type Cx<'a> = contract::Cx<'a, Msg, Job>;
