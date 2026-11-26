//! The built-in services and their client scripts.
//!
//! | Name | Service | Script | Use |
//! | --- | --- | --- | --- |
//! | `echo` | [`echo::Echo`] | [`echo::EchoScript`] | The cost of the simulator itself |
//! | `login` | [`login::Login`] | [`login::LoginScript`] | State for each session, timers, cross-shard posts |
//! | `lobbygate` | `core_lobbygate::LobbyGate` | [`lobbygate::LobbyGateScript`] | The real LobbyGate core with the crypto handshake |

pub mod echo;
pub mod lobbygate;
pub mod login;
