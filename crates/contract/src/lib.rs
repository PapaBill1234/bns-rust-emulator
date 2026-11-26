//! Shared contracts of the BnS server port.
//!
//! This crate has no dependencies and no I/O. All other crates depend on it.
//! It holds the types that cross a crate border:
//!
//! | Module | Content |
//! | --- | --- |
//! | [`id`] | `ShardId`, `SessionId`, `ListenerId`, `LinkId`, `TimerToken`. |
//! | [`time`] | `Millis`: the logical monotonic clock. |
//! | [`wire`] | Zero-copy `Reader`, `Writer`, `WStr`, and the `Codec` traits. |
//! | [`service`] | The sans-IO `Service` trait, `Event`, `Cx`. |
//! | [`action`] | `Action` and the `Outbox` that collects actions. |
//! | [`crypt`] | The `PacketCrypt` trait. `net` calls it, `crypto` implements it. |
//! | [`entropy`] | The `Entropy` trait: random bytes from the host. |
//! | [`stack`] | The `Stack` trait between `runtime` (sockets) and `net` (sessions). |
//! | [`testing`] | `Harness`: drive a `Service` in a test with no sockets. |
//!
//! Only the lead changes this crate. Other agents ask for a change in their report.
#![forbid(unsafe_code)]

pub mod action;
pub mod crypt;
pub mod entropy;
pub mod id;
pub mod service;
pub mod stack;
pub mod testing;
pub mod time;
pub mod wire;

pub use action::{Action, ActionRef, Address, CloseMode, Outbox};
pub use crypt::{CryptError, PacketCrypt};
pub use entropy::{Entropy, SeqEntropy};
pub use id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
pub use service::{CloseReason, Cx, Event, Frame, Origin, Service, ShardInfo};
pub use time::{Millis, UnixTime};
pub use wire::{Codec, Command, Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};
