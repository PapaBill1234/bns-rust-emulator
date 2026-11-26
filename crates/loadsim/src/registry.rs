//! The services that the `loadsim` command knows by name.
//!
//! To add a real core (for example `--service lobbygate`):
//!
//! 1. Add the core crate to `Cargo.toml` of `loadsim`.
//! 2. Add a variant to [`ServiceKind`].
//! 3. Add one arm to [`run`] and one to [`replay`]: the core config, and a
//!    script that speaks the protocol of the core.

use std::fmt::Debug;

use contract::Service;

use crate::error::Error;
use crate::replay::{self, Level, Outcome, Recording};
use crate::script::NoLinks;
use crate::services::echo::{Echo, EchoScript};
use crate::services::login::{Login, LoginConfig, LoginScript};
use crate::sim::{self, RunResult, ServiceSpec, SimConfig};

/// A service name of the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ServiceKind {
    /// Each packet goes back to its sender.
    Echo,
    /// Login with a cross-shard post, timers and pings.
    Login,
}

impl ServiceKind {
    /// The name in the report.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Echo => "echo",
            Self::Login => "login",
        }
    }
}

/// The script parameters of the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptOptions {
    /// The time between two client packets, in milliseconds.
    pub interval_ms: u64,
    /// Of 1000 pings, this many are replaced by a close and a new connect (`login` only).
    pub churn_per_mille: u64,
}

impl Default for ScriptOptions {
    fn default() -> Self {
        Self {
            interval_ms: 3_000,
            churn_per_mille: 0,
        }
    }
}

/// Runs a load against the service `kind`.
pub fn run(kind: ServiceKind, cfg: &SimConfig, options: ScriptOptions) -> Result<RunResult, Error> {
    match kind {
        ServiceKind::Echo => {
            let script = EchoScript {
                interval_ms: options.interval_ms,
                ..EchoScript::default()
            };
            sim::run(&ServiceSpec::<Echo>::new(()), script, NoLinks, cfg)
        }
        ServiceKind::Login => {
            let script = LoginScript {
                ping_ms: options.interval_ms,
                churn_per_mille: options.churn_per_mille,
                ..LoginScript::default()
            };
            let spec = ServiceSpec::<Login>::new(LoginConfig::default()).with_broadcast();
            sim::run(&spec, script, NoLinks, cfg)
        }
    }
}

fn replay_one<S: Service>(config: &S::Config, recording: &Recording, level: Level) -> Outcome
where
    S::Msg: Debug,
    S::Job: Debug,
{
    replay::replay::<S>(config, recording, level, None)
}

/// Replays a recording against the service `kind`.
#[must_use]
pub fn replay(kind: ServiceKind, recording: &Recording, level: Level) -> Outcome {
    match kind {
        ServiceKind::Echo => replay_one::<Echo>(&(), recording, level),
        ServiceKind::Login => replay_one::<Login>(&LoginConfig::default(), recording, level),
    }
}
