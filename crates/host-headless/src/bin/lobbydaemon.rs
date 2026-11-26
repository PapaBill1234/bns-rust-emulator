//! The LobbyDaemon exe. PDB: `LobbyDaemon::Main`.
//!
//! The binary loads `lobbydaemon.toml`, writes the plan to the log and gives the core
//! to the launcher.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use host_headless::exe::LobbyDaemon;
use host_headless::launch::PlanOnly;

// LIFT: placeholder core. Step 3: change this line to the real core type
// (`core_lobbydaemon::LobbyDaemon`), build its config in the closure below, and replace
// `PlanOnly` with the launcher made of `runtime` and `net`.
type Core = host_headless::placeholder::Placeholder;

fn main() -> ExitCode {
    host_headless::run::<LobbyDaemon, Core, _>(|_file| Ok(()), PlanOnly)
}
