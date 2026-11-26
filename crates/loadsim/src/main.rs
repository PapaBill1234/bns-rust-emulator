//! The `loadsim` command.
//!
//! ```text
//! loadsim --sessions 100000 --shards 8 --seconds 30 --service login
//! loadsim --sessions 100000 --shards 8 --seconds 30 --service lobbygate
//! loadsim --sessions 100000 --shards 8 --seconds 30 --service lobbygate --dialect r2019
//! loadsim replay replays/login.replay --service login --all
//! ```
#![forbid(unsafe_code)]

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use loadsim::Error;
use loadsim::registry::{self, DialectKind, ScriptOptions, ServiceKind};
use loadsim::replay::{Level, Recording};
use loadsim::report::Report;
use loadsim::sim::SimConfig;

/// Drives fake sessions against a service core, in this process, with no sockets.
#[derive(Debug, Parser)]
#[command(name = "loadsim", version)]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    /// The number of fake clients.
    #[arg(long, default_value_t = 100_000)]
    sessions: u64,
    /// The number of shard threads. Default: one for each core.
    #[arg(long)]
    shards: Option<u16>,
    /// The length of the run, in simulated seconds.
    #[arg(long, default_value_t = 10)]
    seconds: u64,
    /// The service to drive.
    #[arg(long, value_enum, default_value = "login")]
    service: ServiceKind,
    /// The length of one tick, in simulated milliseconds.
    #[arg(long, default_value_t = 1)]
    tick_ms: u64,
    /// All clients connect in this time, in simulated milliseconds.
    #[arg(long, default_value_t = 2_000)]
    ramp_ms: u64,
    /// The seed. The same seed gives the same events.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Make each tick wait for the wall clock.
    #[arg(long)]
    realtime: bool,
    /// The time between two packets of one client, in milliseconds
    /// (`echo` and `login`; `lobbygate` has the client period of 30 s).
    #[arg(long, default_value_t = 3_000)]
    interval_ms: u64,
    /// Of 1000 pings, this many are a close and a new connect (`login` only).
    #[arg(long, default_value_t = 0)]
    churn_per_mille: u64,
    /// The client dialect of the client listener and of the fake client (`lobbygate` only).
    #[arg(long, value_enum, default_value = "kr167")]
    dialect: DialectKind,
    /// The size of each cross-shard queue, in messages.
    #[arg(long, default_value_t = 65_536)]
    queue_capacity: usize,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Replays a recording file and compares the outputs byte for byte.
    Replay {
        /// The recording file.
        file: PathBuf,
        /// The service to replay against.
        #[arg(long, value_enum, default_value = "login")]
        service: ServiceKind,
        /// Compare all actions, not only `send` and `close`.
        #[arg(long)]
        all: bool,
        /// Print the recording with the outputs of this replay, and do not compare.
        #[arg(long)]
        bless: bool,
    },
}

fn run_load(args: &Args) -> Result<bool, Error> {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let cfg = SimConfig {
        sessions: args.sessions,
        shards: args
            .shards
            .unwrap_or_else(|| u16::try_from(cores).unwrap_or(u16::MAX)),
        seconds: args.seconds,
        tick_ms: args.tick_ms,
        ramp_ms: args.ramp_ms,
        seed: args.seed,
        realtime: args.realtime,
        queue_capacity: args.queue_capacity,
        ..SimConfig::default()
    };
    let options = ScriptOptions {
        interval_ms: args.interval_ms,
        churn_per_mille: args.churn_per_mille,
        dialect: args.dialect,
    };
    let result = registry::run(args.service, &cfg, options)?;
    let report =
        Report::new(args.service.name(), &cfg, &result).with_table_bytes(registry::table_bytes(args.service));
    let mut out = std::io::stdout().lock();
    report.write_table(&mut out)?;
    writeln!(out, "{}", report.json_line())?;
    Ok(report.is_clean())
}

fn run_replay(file: &std::path::Path, service: ServiceKind, all: bool, bless: bool) -> Result<bool, Error> {
    let recording = Recording::load(file)?;
    let level = if all { Level::All } else { Level::Sends };
    let outcome = registry::replay(service, &recording, level);
    let mut out = std::io::stdout().lock();
    if bless {
        write!(out, "{}", outcome.blessed)?;
        return Ok(true);
    }
    for m in &outcome.mismatches {
        writeln!(out, "{m}")?;
    }
    writeln!(
        out,
        "{{\"replay\":\"{}\",\"events\":{},\"compared\":{},\"mismatches\":{}}}",
        service.name(),
        outcome.events,
        outcome.compared,
        outcome.mismatches.len()
    )?;
    Ok(outcome.mismatches.is_empty())
}

fn main() -> ExitCode {
    let args = Args::parse();
    let result = match &args.command {
        Some(Command::Replay {
            file,
            service,
            all,
            bless,
        }) => run_replay(file, *service, *all, *bless),
        None => run_load(&args),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        // LIFT: exit code 1 = the run ended, but it is not clean (failures or mismatches).
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            let _ = writeln!(std::io::stderr().lock(), "loadsim: {e}");
            ExitCode::from(2)
        }
    }
}
