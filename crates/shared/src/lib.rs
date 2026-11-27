//! `src/Server/Shared`: code that more than one daemon uses.
//!
//! | Module | C++ file | Content |
//! | --- | --- | --- |
//! | [`shared_channel`] | `SharedChannel.cpp` | `SharedChannel`, `SharedChannelList`: one daemon link or one accepted peer. |
//! | [`np_channel2`] | `NPChannel2.cpp` | `NPChannel`, `NPTransactionRegistry`, `NPPing`: the link to the NP game gateway. |
//! | [`bns_common_config_definition`] | `BnsCommonConfigDefinition.cpp` | `BnsCommonConfig` and its parse functions. |
//! | [`contents_rule_config_definition`] | `LobbyGate/`, `LobbyDaemon/ContentsRuleConfigDefinition.cpp` | `ContentsRuleConfig`: the load, the limits and the dump. |
//! | [`coupon_game_event_config`] | `CouponGameEventConfig.cpp` | `GameEventConfig` and its parse function. |
//! | [`string_util`] | CRT | `_wtoi`, `_wtoi64`, `_wcsicmp` (stand-ins). |
//!
//! The option reader, the XML reader and `Id128` are in `bloodlib`
//! (`daemon_config`, `xml_reader`, `string_util`).
//!
//! All code here is sans-IO. A channel does not own a socket. It keeps the
//! state and pushes actions into the `Outbox` of the core that embeds it.
#![forbid(unsafe_code)]

pub mod bns_common_config_definition;
pub mod contents_rule_config_definition;
pub mod coupon_game_event_config;
pub mod error;
pub mod np_channel2;
pub mod shared_channel;
pub mod string_util;

pub use error::ConfigError;
