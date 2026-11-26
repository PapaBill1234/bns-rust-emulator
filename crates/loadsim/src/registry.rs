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
use core_lobbygate::{DialectId, LobbyGate};

use crate::error::Error;
use crate::replay::{self, Level, Outcome, Recording};
use crate::script::NoLinks;
use crate::services::echo::{Echo, EchoScript};
use crate::services::lobbygate::{self, LobbyDScript};
use crate::services::login::{Login, LoginConfig, LoginScript};
use crate::sim::{self, RunResult, ServiceSpec, SimConfig};

/// A service name of the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ServiceKind {
    /// Each packet goes back to its sender.
    Echo,
    /// Login with a cross-shard post, timers and pings.
    Login,
    /// The real LobbyGate core: crypto handshake, NP token login, pings.
    Lobbygate,
}

impl ServiceKind {
    /// The name in the report.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Echo => "echo",
            Self::Login => "login",
            Self::Lobbygate => "lobbygate",
        }
    }
}

/// A client dialect name of the command line (`--dialect`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum DialectKind {
    /// The 2016 KR client 0.0.167.5864. The default.
    #[default]
    Kr167,
    /// The client wire of the 2019 server lift. The test reference.
    R2019,
}

impl DialectKind {
    /// The dialect id of the core config.
    #[must_use]
    pub const fn id(self) -> DialectId {
        match self {
            Self::Kr167 => DialectId::Kr167,
            Self::R2019 => DialectId::R2019,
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
    /// The client dialect (`lobbygate` only).
    pub dialect: DialectKind,
}

impl Default for ScriptOptions {
    fn default() -> Self {
        Self {
            interval_ms: 3_000,
            churn_per_mille: 0,
            dialect: DialectKind::Kr167,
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
        ServiceKind::Lobbygate => {
            // The script has the client period (30 s). It uses only `options.dialect`.
            let (spec, script) = lobbygate::spec(cfg.listener, cfg.seed, options.dialect.id())
                .ok_or(Error::BadConfig(NO_TEST_KEYS))?;
            sim::run(&spec, script, LobbyDScript::default(), cfg)
        }
    }
}

const NO_TEST_KEYS: &str = "the crypto code refused the test keys of the lobbygate run";

/// The sizes of the records for each session that the service `kind` keeps,
/// as (name, bytes). Empty for a service with no list.
#[must_use]
pub fn table_bytes(kind: ServiceKind) -> Vec<(&'static str, u64)> {
    match kind {
        ServiceKind::Echo | ServiceKind::Login => Vec::new(),
        ServiceKind::Lobbygate => lobbygate::table_bytes(),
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
        ServiceKind::Lobbygate => {
            match lobbygate::spec(contract::ListenerId(1), 0, DialectKind::default().id()) {
                Some((spec, _)) => replay_one::<LobbyGate>(spec.config(), recording, level),
                None => Outcome::default(),
            }
        }
    }
}
