//! The generic service main: command line, config, logs, plan, signals, launch.
//!
//! PDB: `Daemon::Main`, `Daemon::Start`, `Daemon::Stop`
//! (`src/Server/BloodLib/source/Daemon.cpp`).
//!
//! ```text
//! bin/<exe>.rs --> run::<E, L>(make_config, make_launcher)
//!                    | 1. command line (clap)
//!                    | 2. ExeConfig<E::Daemon> from <exe>.toml
//!                    | 3. log::init, config::dump
//!                    | 4. core config, LaunchPlan<E::Core>   (listeners, links, shards, limits)
//!                    |    make_launcher(file, core config)
//!                    | 5. signal::install, metrics dump thread
//!                    | 6. launch(plan, launcher) --> Launcher::launch
//!                    v
//!                 ExitCode
//! ```
//!
//! This module does not know `runtime` or `net`. The real [`Launcher`] is
//! `crate::stack::StackLauncher`. [`PlanOnly`] opens no socket.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::{CommandFactory as _, FromArgMatches as _, Parser};
use contract::Service;

use crate::config::{self, ExeConfig, HostSection, LimitsSection, LogFormat};
use crate::error::Error;
use crate::exe::{CoreConfig, Exe, LinkPlan, ListenerPlan};
use crate::metrics::MetricsBoard;
use crate::signal::{self, Shutdown};
use crate::win_service::{self, ServiceCommand};

/// The version in the C++ start line (`version: %s`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// LIFT: exit codes. 0 = ok, 1 = a run error, 2 = a bad command line or config.
const EXIT_RUN_ERROR: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// The names of the exe in the plan. A copy of the [`Exe`] constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExeNames {
    /// The Rust binary name.
    pub bin: &'static str,
    /// PDB: `Daemon::ShortName`.
    pub short_name: &'static str,
    /// PDB: `Daemon::Name`.
    pub name: &'static str,
    /// PDB: `Daemon::Descriptions`.
    pub descriptions: &'static str,
}

impl ExeNames {
    /// Reads the names of `E`.
    #[must_use]
    pub const fn of<E: Exe>() -> Self {
        Self {
            bin: E::BIN,
            short_name: E::SHORT_NAME,
            name: E::NAME,
            descriptions: E::DESCRIPTIONS,
        }
    }
}

/// All that a launcher needs to run one exe.
pub struct LaunchPlan<S: Service> {
    /// The names of the exe.
    pub names: ExeNames,
    /// The number of shard threads (never 0).
    pub shards: u16,
    /// The `[host]` section.
    pub host: HostSection,
    /// The `[limits]` section.
    pub limits: LimitsSection,
    /// The listen ports.
    pub listeners: Vec<ListenerPlan>,
    /// The outgoing daemon links.
    pub links: Vec<LinkPlan>,
    /// The core config. Each shard gets `S::new(&config, shard)`.
    pub config: Arc<S::Config>,
    /// The stop flag. The launcher must return soon after it is set.
    pub shutdown: Shutdown,
    /// The place where each shard publishes its metrics.
    pub metrics: MetricsBoard,
}

impl<S: Service> LaunchPlan<S> {
    /// Makes the plan from the config file content and the core config.
    pub fn new<E: Exe<Core = S>>(file: &ExeConfig<E::Daemon>, config: S::Config) -> Result<Self, Error> {
        let shards = file.host.shard_count();
        let mut links = E::links(&file.daemon)?;
        links.extend(E::core_links(&config));
        Ok(Self {
            names: ExeNames::of::<E>(),
            shards,
            host: file.host.clone(),
            limits: file.limits.clone(),
            listeners: E::listeners(&file.daemon)?,
            links,
            config: Arc::new(config),
            shutdown: Shutdown::new(),
            metrics: MetricsBoard::new(E::SHORT_NAME, shards),
        })
    }

    /// Writes the plan to the log, one line for each socket.
    pub fn log(&self) {
        let short = self.names.short_name;
        tracing::info!(
            shards = self.shards,
            job_threads = self.host.job_threads,
            tick_ms = self.host.tick_ms,
            bind = %self.host.bind_address,
            "[{short}], plan"
        );
        for l in &self.listeners {
            tracing::info!(
                listener = l.id.0,
                key = l.key,
                port = l.port,
                max_sessions = l.max_sessions,
                "[{short}], plan, listen"
            );
        }
        for l in &self.links {
            tracing::info!(link = l.id.0, key = l.key, addr = %l.addr, "[{short}], plan, connect");
        }
    }
}

/// Runs an exe: makes the shard threads, the sockets and the job pool, and
/// returns when the daemon has stopped.
///
/// `crate::stack::StackLauncher` implements this with `runtime` and `net`. The contract of
/// an implementation:
///
/// 1. Make `plan.shards` shard threads. Each thread owns one `S::new(&plan.config, shard)`.
/// 2. Give `Event::Start` to each shard. Then open `plan.listeners` and keep `plan.links` connected.
/// 3. Publish a `ShardMetrics` to `plan.metrics` at each tick.
/// 4. When `plan.shutdown` is set (or a core sends `Action::Shutdown`), give `Event::Stop`
///    to each shard, wait at most `plan.host.stop_timeout_ms`, and return.
///
/// The job runner (`contract::service::JobRunner<S>`) is not in the plan, because it
/// is specific to the core. Give it to the constructor of the launcher.
pub trait Launcher<S: Service> {
    /// The launch error.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Runs the exe until it stops.
    fn launch(self, plan: LaunchPlan<S>) -> Result<(), Self::Error>;
}

/// A launcher that writes the plan to the log and returns. It opens no socket.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlanOnly;

impl<S: Service> Launcher<S> for PlanOnly {
    type Error = std::convert::Infallible;

    fn launch(self, plan: LaunchPlan<S>) -> Result<(), Self::Error> {
        tracing::warn!(
            "[{}], plan only: this build has no runtime; no socket is open",
            plan.names.short_name
        );
        Ok(())
    }
}

/// Runs `launcher` on `plan` between the C++ start and stop log lines.
///
/// PDB: `Daemon::Start` (`[%s], starting, daemon: %s, version: %s`) and `Daemon::Stop`.
pub fn launch<S, L>(plan: LaunchPlan<S>, launcher: L) -> Result<(), Error>
where
    S: Service,
    L: Launcher<S>,
{
    let ExeNames { short_name, name, .. } = plan.names;
    tracing::info!("[{short_name}], starting, daemon: {name}, version: {VERSION}");
    plan.log();
    tracing::info!("[{short_name}], start, daemon: {name}, version: {VERSION}");
    let result = launcher.launch(plan);
    tracing::info!("[{short_name}], stopping, daemon: {name}, version: {VERSION}");
    match result {
        Ok(()) => {
            tracing::info!("[{short_name}], stop, daemon: {name}, version: {VERSION}");
            Ok(())
        }
        Err(e) => {
            tracing::error!(error = %e, "[{short_name}], stop with error, daemon: {name}");
            Err(Error::Launch(Box::new(e)))
        }
    }
}

/// The command line of each exe.
///
/// PDB: `Daemon::Main` reads `--help`, `--version`, `--window`, `--text`,
/// `--install [<postfix>] [<confdir>]`, `--uninstall [<postfix>]` and `--conf<dir>`.
#[derive(Clone, Debug, Parser)]
pub struct Args {
    /// The config file. Default: `<conf dir>/<exe>.toml`. A relative path starts at the current directory.
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,
    /// The config directory. Default: the directory of the exe file (`BloodDaemonMain`).
    #[arg(long, value_name = "DIR")]
    pub conf: Option<PathBuf>,
    /// Use the C++ default values when the config file does not exist.
    #[arg(long)]
    pub defaults: bool,
    /// Load the config, write the plan to the log, and exit.
    #[arg(long)]
    pub check: bool,
    /// The log filter (for example `debug` or `info,net=trace`). Replaces `[log] level`.
    #[arg(long, value_name = "FILTER")]
    pub log_level: Option<String>,
    /// The stdout log format. Replaces `[log] stdout-format`.
    #[arg(long, value_enum, value_name = "FORMAT")]
    pub log_format: Option<LogFormat>,
    /// Run as a console process. This is the only mode, so the flag does nothing.
    #[arg(long)]
    pub text: bool,
    /// The C++ window console. Not supported: the flag does nothing.
    #[arg(long, hide = true)]
    pub window: bool,
    /// Install the Windows service: `--install [<postfix>] [<confdir>]`.
    #[arg(long, num_args = 0..=2, value_names = ["POSTFIX", "CONFDIR"])]
    pub install: Option<Vec<String>>,
    /// Remove the Windows service: `--uninstall [<postfix>]`.
    #[arg(long, num_args = 0..=1, value_name = "POSTFIX", conflicts_with = "install")]
    pub uninstall: Option<Vec<String>>,
}

impl Args {
    /// The config directory: `--conf`, else the directory of the exe file.
    ///
    /// PDB: `BloodDaemonMain` (0xa690) sets `Daemon::confDir` to the exe directory (`GetModuleFileNameW`,
    /// `PathRemoveFileSpecW`). Then `--conf<dir>` replaces it.
    #[must_use]
    pub fn conf_dir(&self) -> PathBuf {
        self.conf.clone().unwrap_or_else(exe_dir)
    }

    /// The config file path for the binary `bin`: `--config`, else `<conf dir>/<bin>.toml`.
    #[must_use]
    pub fn config_path(&self, bin: &str) -> PathBuf {
        match &self.config {
            Some(file) => file.clone(),
            None => self.conf_dir().join(format!("{bin}.toml")),
        }
    }

    /// The service command, if the command line has one.
    #[must_use]
    pub fn service_command(&self) -> Option<ServiceCommand> {
        if let Some(v) = &self.install {
            return Some(ServiceCommand::Install {
                postfix: v.first().cloned(),
                conf_dir: v.get(1).cloned(),
            });
        }
        self.uninstall.as_ref().map(|v| ServiceCommand::Uninstall {
            postfix: v.first().cloned(),
        })
    }
}

/// The directory of the exe file.
///
/// LIFT: no PDB name (the `GetModuleFileNameW` step of `BloodDaemonMain`). When `std::env::current_exe` fails,
/// the value is empty: a path in it then starts at the current directory.
#[must_use]
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_default()
}

/// Reads the command line of the exe `E`. On `--help`, `--version` or a bad
/// argument, the error holds the text to print.
pub fn parse_args<E: Exe>(args: impl IntoIterator<Item = OsString>) -> Result<Args, clap::Error> {
    let command = Args::command()
        .name(E::BIN)
        .about(E::DESCRIPTIONS)
        .version(VERSION);
    let matches = command.try_get_matches_from(args)?;
    Args::from_arg_matches(&matches)
}

/// Loads the config file of `E` and applies the command line to it.
pub fn load_config<E: Exe>(args: &Args) -> Result<ExeConfig<E::Daemon>, Error> {
    let path = args.config_path(E::BIN);
    let mut file = if args.defaults && !path.exists() {
        ExeConfig::<E::Daemon>::default()
    } else {
        ExeConfig::<E::Daemon>::load(&path)?
    };
    if let Some(level) = &args.log_level {
        file.log.level.clone_from(level);
    }
    if let Some(format) = args.log_format {
        file.log.stdout_format = format;
    }
    Ok(file)
}

/// The main function of each exe. See the module text for the steps.
///
/// `make_config` builds the core config from the config file. `make_launcher` gets the config
/// file and the core config, and makes the launcher that runs the core. `--check` does not call it.
pub fn run<E, L>(
    make_config: impl FnOnce(&ExeConfig<E::Daemon>) -> Result<CoreConfig<E>, Error>,
    make_launcher: impl FnOnce(&ExeConfig<E::Daemon>, &CoreConfig<E>) -> Result<L, Error>,
) -> ExitCode
where
    E: Exe,
    L: Launcher<E::Core>,
{
    let args = match parse_args::<E>(std::env::args_os()) {
        Ok(args) => args,
        Err(e) => {
            // `--help` and `--version` come here too. clap picks stdout or stderr.
            let _ = e.print();
            if e.kind() == clap::error::ErrorKind::DisplayVersion {
                // PDB: `BloodDaemonMain` calls `Daemon::PrintDependency` after the version line.
                let _ = std::io::Write::write_all(&mut std::io::stdout(), E::PRINT_DEPENDENCY.as_bytes());
            }
            return if e.use_stderr() {
                ExitCode::from(EXIT_USAGE)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    // The log is not open yet, so these two errors go to stderr.
    let file = match load_config::<E>(&args) {
        Ok(file) => file,
        Err(e) => return early_error(&e),
    };
    let _log = match crate::log::init(&file.log, E::SHORT_NAME, E::log_path(&file.daemon)) {
        Ok(guard) => guard,
        Err(e) => return early_error(&e),
    };
    match run_logged::<E, L>(&args, &file, make_config, make_launcher) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            match e {
                Error::ConfigValue { .. } | Error::Unsupported(_) => ExitCode::from(EXIT_USAGE),
                _ => ExitCode::from(EXIT_RUN_ERROR),
            }
        }
    }
}

fn early_error(e: &Error) -> ExitCode {
    let _ = writeln!(std::io::stderr().lock(), "{e}");
    ExitCode::from(EXIT_USAGE)
}

/// The part of [`run`] that has a log.
fn run_logged<E, L>(
    args: &Args,
    file: &ExeConfig<E::Daemon>,
    make_config: impl FnOnce(&ExeConfig<E::Daemon>) -> Result<CoreConfig<E>, Error>,
    make_launcher: impl FnOnce(&ExeConfig<E::Daemon>, &CoreConfig<E>) -> Result<L, Error>,
) -> Result<(), Error>
where
    E: Exe,
    L: Launcher<E::Core>,
{
    if let Some(command) = args.service_command() {
        return win_service::run_command(E::NAME, &command);
    }
    config::dump(E::SHORT_NAME, &file.daemon);
    let plan = LaunchPlan::<E::Core>::new::<E>(file, make_config(file)?)?;
    if args.check {
        plan.log();
        tracing::info!("[{}], config check ok", E::SHORT_NAME);
        return Ok(());
    }
    let launcher = make_launcher(file, &plan.config)?;
    signal::install(&plan.shutdown)?;
    let dump = if file.metrics.dump_path.as_os_str().is_empty() {
        None
    } else {
        let interval = Duration::from_secs(u64::from(file.metrics.dump_interval_secs));
        let handle = plan
            .metrics
            .spawn_dump(&file.metrics.dump_path, interval, &plan.shutdown)
            .map_err(|source| Error::Write {
                path: file.metrics.dump_path.clone(),
                source,
            })?;
        Some(handle)
    };
    let shutdown = plan.shutdown.clone();
    let result = launch(plan, launcher);
    // The launcher can return for a reason that is not a signal. Stop the dump thread also then.
    shutdown.request();
    if let Some(handle) = dump {
        let _ = handle.join();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::lobbydaemon::LobbyDaemonSection;
    use crate::exe::{LobbyDaemon, LobbyGate};

    /// A core that holds no session. Its config is `()`, so a test can make a plan with no core config.
    struct Placeholder;

    impl Service for Placeholder {
        type Config = ();
        type Msg = ();
        type Job = ();

        fn new(_config: &(), _shard: contract::ShardInfo) -> Self {
            Self
        }

        fn handle(&mut self, _cx: &mut contract::Cx<'_, (), ()>, _event: contract::Event<'_, ()>) {}
    }

    /// The sockets of LobbyDaemon on the [`Placeholder`] core.
    struct TestExe;

    impl Exe for TestExe {
        const BIN: &'static str = LobbyDaemon::BIN;
        const SHORT_NAME: &'static str = LobbyDaemon::SHORT_NAME;
        const NAME: &'static str = LobbyDaemon::NAME;
        const DESCRIPTIONS: &'static str = LobbyDaemon::DESCRIPTIONS;
        const CPP_CONFIG_FILE: &'static str = LobbyDaemon::CPP_CONFIG_FILE;
        type Daemon = LobbyDaemonSection;
        type Core = Placeholder;

        fn log_path(daemon: &Self::Daemon) -> &std::path::Path {
            LobbyDaemon::log_path(daemon)
        }

        fn listeners(daemon: &Self::Daemon) -> Result<Vec<ListenerPlan>, Error> {
            LobbyDaemon::listeners(daemon)
        }

        fn links(_: &Self::Daemon) -> Result<Vec<LinkPlan>, Error> {
            Ok(Vec::new())
        }
    }

    fn args<E: Exe>(list: &[&str]) -> Result<Args, clap::Error> {
        parse_args::<E>(
            std::iter::once("exe")
                .chain(list.iter().copied())
                .map(OsString::from),
        )
    }

    #[test]
    fn config_path_uses_file_then_dir_then_bin_name() {
        // The default config directory is the exe directory, not the current directory.
        let a = args::<LobbyGate>(&[]).unwrap();
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap();
        assert!(dir.is_absolute());
        assert_eq!(a.conf_dir(), dir);
        assert_eq!(a.config_path("lobbygate"), dir.join("lobbygate.toml"));
        let a = args::<LobbyGate>(&["--conf", "/etc/bns"]).unwrap();
        assert_eq!(
            a.config_path("lobbygate"),
            PathBuf::from("/etc/bns/lobbygate.toml")
        );
        let a = args::<LobbyGate>(&["--conf", "/etc/bns", "--config", "x.toml"]).unwrap();
        assert_eq!(a.config_path("lobbygate"), PathBuf::from("x.toml"));
    }

    #[test]
    fn service_command_reads_the_cpp_arguments() {
        let a = args::<LobbyGate>(&["--install", "_2", "conf2"]).unwrap();
        assert_eq!(
            a.service_command(),
            Some(ServiceCommand::Install {
                postfix: Some("_2".to_owned()),
                conf_dir: Some("conf2".to_owned())
            })
        );
        let a = args::<LobbyGate>(&["--uninstall"]).unwrap();
        assert_eq!(
            a.service_command(),
            Some(ServiceCommand::Uninstall { postfix: None })
        );
        assert_eq!(args::<LobbyGate>(&["--text"]).unwrap().service_command(), None);
    }

    #[test]
    fn parse_args_bad_flag_is_an_error_not_a_panic() {
        let e = args::<LobbyGate>(&["--no-such-flag"]).unwrap_err();
        assert!(e.use_stderr());
        let e = args::<LobbyGate>(&["--version"]).unwrap_err();
        assert!(!e.use_stderr());
        assert!(e.to_string().contains(VERSION));
    }

    #[test]
    fn load_config_missing_file_needs_the_defaults_flag() {
        let a = args::<LobbyGate>(&["--config", "/no/such/dir/lobbygate.toml"]).unwrap();
        assert!(matches!(
            load_config::<LobbyGate>(&a),
            Err(Error::ConfigRead { .. })
        ));
        let a = args::<LobbyGate>(&[
            "--config",
            "/no/such/dir/lobbygate.toml",
            "--defaults",
            "--log-level",
            "trace",
            "--log-format",
            "json",
        ])
        .unwrap();
        let file = load_config::<LobbyGate>(&a).unwrap();
        assert_eq!(file.log.level, "trace");
        assert_eq!(file.log.stdout_format, LogFormat::Json);
    }

    #[test]
    fn plan_has_the_sockets_of_the_exe() {
        let file = ExeConfig::<LobbyDaemonSection>::default();
        let plan = LaunchPlan::<Placeholder>::new::<TestExe>(&file, ()).unwrap();
        assert_eq!(plan.names.short_name, "lobbyd");
        assert_eq!(plan.shards, file.host.shard_count());
        assert_eq!(plan.listeners, LobbyDaemon::listeners(&file.daemon).unwrap());
        assert_eq!(plan.metrics.snapshot().shards.len(), usize::from(plan.shards));
        assert!(!plan.shutdown.is_requested());
    }

    #[test]
    fn launch_with_plan_only_returns_ok() {
        let file = ExeConfig::<LobbyDaemonSection>::default();
        let plan = LaunchPlan::<Placeholder>::new::<TestExe>(&file, ()).unwrap();
        assert!(launch(plan, PlanOnly).is_ok());
    }

    #[test]
    fn launch_wraps_the_launcher_error() {
        struct Fails;
        impl Launcher<Placeholder> for Fails {
            type Error = std::io::Error;
            fn launch(self, _plan: LaunchPlan<Placeholder>) -> Result<(), Self::Error> {
                Err(std::io::Error::other("bind failed"))
            }
        }
        let file = ExeConfig::<LobbyDaemonSection>::default();
        let plan = LaunchPlan::<Placeholder>::new::<TestExe>(&file, ()).unwrap();
        let e = launch(plan, Fails).unwrap_err();
        assert_eq!(e.to_string(), "launch failed: bind failed");
    }
}
