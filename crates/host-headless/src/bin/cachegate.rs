//! The CacheGate exe. PDB: `CacheGate::Main`.
//!
//! The binary loads `cachegate.toml`, writes the plan to the log and gives the core
//! to the launcher.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use host_headless::exe::CacheGate;
use host_headless::launch::PlanOnly;

// LIFT: placeholder core. Step 3: change this line to the real core type
// (`core_cachegate::CacheGate`), build its config in the closure below, and replace
// `PlanOnly` with the launcher made of `runtime` and `net`.
type Core = host_headless::placeholder::Placeholder;

fn main() -> ExitCode {
    host_headless::run::<CacheGate, Core, _>(|_file| Ok(()), PlanOnly)
}
