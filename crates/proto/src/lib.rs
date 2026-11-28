//! Packet types and zero-copy codecs for all packets in the C++ lift. Official (PDB) names only.
//!
//! One module for each C++ command header in bns-lift `src/Server/Packet/`:
//!
//! | Module | C++ header | Link |
//! | --- | --- | --- |
//! | [`client`] | (no C++ header) | the client seam: one `ClientDialect` for each client build (step 1: `r2019`) |
//! | [`game_client`] | (no C++ header) | the game client seam of card gd-4: one `GameClientDialect` for each client build (`r2019`, `kr167`) |
//! | [`lobby_gate`] | `LobbyGatePacketCommand.h` | client and LobbyGate |
//! | [`lobby_lobby_gate`] | `LobbyLobbyGatePacketCommand.h` | LobbyGate and LobbyDaemon |
//! | [`cache_gate`] | `CacheGatePacketCommand.h` | a daemon and CacheGate |
//! | [`cache_economy`] | `CacheEconomyPacketCommand.h` | an economy daemon and CacheD, in a CacheGate relay |
//! | [`post_office`] | `PostOfficePacketCommand.h` | an agent and PostOfficeDaemon |
//! | [`post_office_service`] | `PostOfficeServicePacketCommand.h` | a game world and PostOfficeDaemon |
//! | [`smart_coupon`] | `SmartCouponPacketCommand.h` | a daemon and SmartCouponDaemon |
//! | [`smart_coupon_manager`] | `SmartCouponManagerPacketCommand.h` | a manager and SmartCouponDaemon |
//! | [`market_manager`] | `MarketManagerPacketCommand.h` | a manager and MarketDealerDaemon |
//! | [`market_dealer`] | `MarketDealerDefine.h` (no command header in the lift) | an agent and MarketDealerDaemon |
//! | [`account_inventory_lobby`] | (no C++ header; enums in `include/pdb/LobbyDaemon/types.h`) | LobbyDaemon and the account inventory daemon |
//! | [`lobby_game`] | `types.h` of the LobbyDaemon PDB (no command header in the lift) | a game daemon (gamed) and LobbyDaemon |
//! | [`lobby_info_gate`] | `types.h` of the LobbyDaemon PDB (no command header in the lift) | an info gate and LobbyDaemon |
//! | [`lobby_manage`] | `types.h` of the LobbyDaemon PDB (no command header in the lift) | a manage tool and LobbyDaemon |
//!
//! Each module has the command ids, the fail reasons, `command_name` and one
//! packet type for each command that the lift sends or reads. A packet type
//! follows the C++ format string at the call site. `STYLE.md` (R8) gives
//! the rules and shows how to add a packet.
//!
//! [`fragment`] has the fragment packet composer and the frame joiner.
//! [`field`] has the map from a C++ format character to a Rust field type.
#![forbid(unsafe_code)]

#[macro_use]
mod macros;

pub mod field;
pub mod fragment;

pub mod account_inventory_lobby;
pub mod cache_economy;
pub mod cache_gate;
pub mod client;
pub mod game_client;
pub mod lobby_game;
pub mod lobby_gate;
pub mod lobby_info_gate;
pub mod lobby_lobby_gate;
pub mod lobby_manage;
pub mod market_dealer;
pub mod market_manager;
pub mod post_office;
pub mod post_office_service;
pub mod smart_coupon;
pub mod smart_coupon_manager;

#[cfg(test)]
#[allow(unreachable_pub)] // The `record!` macro writes `pub` items. These test records are private.
mod cpp_lift_vectors;
#[cfg(test)]
mod testing;

pub use field::{Field, FieldSink, Fields, Repeat, Rest};
pub use fragment::{FragmentAdd, FragmentPacket, FragmentPacketConcatenater, SendFragmentPacketConcatenater};
