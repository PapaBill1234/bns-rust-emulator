//! Headless host: the service main of each exe, config, structured logs, metrics.
//!
//! PDB: `Daemon`, `DaemonConfig`, `Log`, `TextConsole`, `WinServiceConsole`
//! (`src/Server/BloodLib/source`).
//!
//! | Module | Content |
//! | --- | --- |
//! | [`config`] | TOML config: one file for each exe, with the C++ keys and defaults |
//! | [`exe`] | One [`Exe`] type for each exe: names, listeners, links |
//! | [`launch`] | [`run`], [`launch()`], the [`Launcher`] trait, the command line |
//! | [`log`] | `tracing` output: text and JSON, stdout and file |
//! | [`metrics`] | [`ShardMetrics`], [`Snapshot`], Prometheus text dump |
//! | [`signal`] | Ctrl-C and SIGTERM set a [`Shutdown`] flag |
//! | [`win_service`] | Windows service stub |
//! | [`placeholder`] | The stand-in core of the binaries until step 3 |
//! | [`stack`] | [`StackLauncher`]: the real launcher on `runtime` and `net` |
//!
//! The library depends on `runtime` and `net` only through [`stack`]. A binary gives
//! the core type and a [`Launcher`] to [`run`].
#![forbid(unsafe_code)]

pub mod config;
pub mod error;
pub mod exe;
pub mod launch;
pub mod log;
pub mod metrics;
pub mod placeholder;
pub mod signal;
pub mod stack;
pub mod win_service;

pub use config::ExeConfig;
pub use error::Error;
pub use exe::{Exe, LinkPlan, ListenerPlan};
pub use launch::{LaunchPlan, Launcher, PlanOnly, launch, run};
pub use metrics::{MetricsBoard, ShardMetrics, Snapshot};
pub use signal::Shutdown;
pub use stack::{StackError, StackLauncher};
