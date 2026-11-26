//! The Windows service console: a stub.
//!
//! PDB: `WinServiceConsole` (`src/Server/BloodLib/source/WinServiceConsole.cpp`)
//! and the `--install` / `--uninstall` arguments of `Daemon::Main`.
//!
//! The Service Control Manager API needs `unsafe` calls (`windows-sys`), and this
//! crate forbids `unsafe`. So the real code must live in `runtime` (or in a small
//! crate of its own). This module keeps the command line and the call points
//! ready: each function returns [`Error::Unsupported`] until then.

use crate::error::Error;

/// A service command from the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceCommand {
    /// PDB: `--install [<postfix>] [<confdir>]`.
    Install {
        /// The text after the service name, for more than one copy on a host.
        postfix: Option<String>,
        /// The config directory that the service uses.
        conf_dir: Option<String>,
    },
    /// PDB: `--uninstall [<postfix>]`.
    Uninstall {
        /// The text after the service name.
        postfix: Option<String>,
    },
}

/// Runs a service command. `name` is `Daemon::Name`.
#[cfg(windows)]
pub fn run_command(name: &str, command: &ServiceCommand) -> Result<(), Error> {
    tracing::warn!(
        service = name,
        ?command,
        "[service], windows service is not written yet"
    );
    Err(Error::Unsupported("windows service install and uninstall"))
}

/// Runs a service command. `name` is `Daemon::Name`.
#[cfg(not(windows))]
pub fn run_command(name: &str, command: &ServiceCommand) -> Result<(), Error> {
    tracing::warn!(
        service = name,
        ?command,
        "[service], windows service on a system that is not windows"
    );
    Err(Error::Unsupported("windows service on this system"))
}

/// Connects the process to the Service Control Manager and runs `main` as the
/// service body. PDB: `WinServiceConsole::Run` (`StartServiceCtrlDispatcherW`).
///
/// The stub runs `main` at once, as a console process does.
#[cfg(windows)]
pub fn run_as_service<T>(name: &str, main: impl FnOnce() -> T) -> T {
    tracing::debug!(
        service = name,
        "[service], no service dispatcher yet; run as a console process"
    );
    main()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_not_supported_yet() {
        let cmd = ServiceCommand::Uninstall { postfix: None };
        assert!(matches!(
            run_command("LobbyGate", &cmd),
            Err(Error::Unsupported(_))
        ));
    }
}
