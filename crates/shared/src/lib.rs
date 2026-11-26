//! `src/Server/Shared`: code that more than one daemon uses.
//!
//! | Module | C++ file | Content |
//! | --- | --- | --- |
//! | [`shared_channel`] | `SharedChannel.cpp` | `SharedChannel`, `SharedChannelList`: one daemon link or one accepted peer. |
//! | [`np_channel2`] | `NPChannel2.cpp` | `NPChannel`, `NPTransactionRegistry`, `NPPing`: the link to the NP game gateway. |
//! | [`bns_common_config_definition`] | `BnsCommonConfigDefinition.cpp` | `BnsCommonConfig` and its parse functions. |
//! | [`coupon_game_event_config`] | `CouponGameEventConfig.cpp` | `GameEventConfig` and its parse function. |
//! | [`daemon_config`] | `BloodLib/source/DaemonConfig.cpp` | The `<config module=..>` option reader (stand-in). |
//! | [`xml_reader`] | `XmlReader_sv64.dll` | A small XML reader (stand-in). |
//! | [`id128`] | `BloodLib` `id128` | The 16-byte id and the GUID text form (stand-in). |
//! | [`string_util`] | CRT | `_wtoi`, `_wtoi64`, `_wcsicmp` (stand-ins). |
//!
//! All code here is sans-IO. A channel does not own a socket. It keeps the
//! state and pushes actions into the `Outbox` of the core that embeds it.
#![forbid(unsafe_code)]

pub mod bns_common_config_definition;
pub mod coupon_game_event_config;
pub mod daemon_config;
pub mod error;
pub mod id128;
pub mod np_channel2;
pub mod shared_channel;
pub mod string_util;
pub mod xml_reader;

pub use error::ConfigError;
pub use id128::Id128;
