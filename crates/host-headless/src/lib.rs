//! Headless host: the service main of each exe, config, structured logs, metrics.
//!
//! PDB: `Daemon`, `DaemonConfig`, `Log`, `TextConsole`, `WinServiceConsole`
//! (`src/Server/BloodLib/source`).
//!
//! | Module | Content |
//! | --- | --- |
//! | [`config`] | TOML config: one file for each exe, with the C++ keys and defaults |
//! | [`crypt`] | The first crypt of each socket kind: trusted, text, raw, handshake |
//! | [`exe`] | One [`Exe`] type for each exe: names, core type, listeners, links |
//! | [`file_store`] | [`FileStore`]: the file backend of the core stores |
//! | [`launch`] | [`run`], [`launch()`], the [`Launcher`] trait, the command line |
//! | [`log`] | `tracing` output: text and JSON, stdout and file |
//! | [`metrics`] | [`ShardMetrics`], [`Snapshot`], Prometheus text dump |
//! | [`no_db`] | Stand-ins for the database of each daemon |
//! | [`signal`] | Ctrl-C and SIGTERM set a [`Shutdown`] flag |
//! | [`win_service`] | Windows service stub |
//! | [`stack`] | [`StackLauncher`]: the real launcher on `runtime` and `net` |
//!
//! The library depends on `runtime` and `net` only through [`stack`]. A binary gives
//! the [`Exe`] type, the core config and a [`Launcher`] to [`run`].
#![forbid(unsafe_code)]

pub mod config;
pub mod crypt;
pub mod error;
pub mod exe;
pub mod file_store;
pub mod launch;
pub mod log;
pub mod metrics;
pub mod no_db;
pub mod signal;
pub mod stack;
pub mod win_service;

pub use config::ExeConfig;
pub use error::Error;
pub use exe::{CoreConfig, Exe, LinkPlan, ListenerPlan};
pub use file_store::FileStore;
pub use launch::{LaunchPlan, Launcher, PlanOnly, launch, run};
pub use metrics::{MetricsBoard, ShardMetrics, Snapshot};
pub use signal::Shutdown;
pub use stack::{StackError, StackLauncher};
