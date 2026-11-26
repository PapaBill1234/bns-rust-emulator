//! The LobbyGate exe. PDB: `LobbyGate::Main`.
//!
//! The binary loads `lobbygate.toml`, writes the plan to the log and gives the core
//! to the launcher.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use host_headless::exe::LobbyGate;
use host_headless::launch::PlanOnly;

// LIFT: placeholder core. Step 3: change this line to the real core type
// (`core_lobbygate::LobbyGate`), build its config in the closure below, and replace
// `PlanOnly` with the launcher made of `runtime` and `net`.
type Core = host_headless::placeholder::Placeholder;

fn main() -> ExitCode {
    host_headless::run::<LobbyGate, Core, _>(|_file| Ok(()), PlanOnly)
}
