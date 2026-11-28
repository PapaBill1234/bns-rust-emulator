//! Config loading: one TOML file for each exe.
//!
//! The C++ daemons read `<short name>.config.xml` with `DaemonConfig::Load`
//! (`XmlReader_sv64.dll`). The Rust host reads `<exe>.toml`. The file has four host
//! tables and one `[daemon]` table:
//!
//! | Table | Type | Content |
//! | --- | --- | --- |
//! | `[host]` | [`HostSection`] | Shards, bind address, queue sizes. New (no C++ source). |
//! | `[limits]` | [`LimitsSection`] | Back-pressure limits of `ARCHITECTURE.md` section 6. New. |
//! | `[log]` | [`LogSection`] | Log level, format and outputs. |
//! | `[metrics]` | [`MetricsSection`] | The metrics text dump. New. |
//! | `[daemon]` | one `*Section` type for each exe | The rows of the C++ `_Def` table, same keys, same defaults. |
//!
//! Each key has a default, so an empty file is a valid config.

pub mod cachegate;
pub mod lobbydaemon;
pub mod lobbydaemon_check;
pub mod lobbygate;
pub mod marketdealer;
pub mod postoffice;
pub mod smartcoupon;

use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// The full config of one exe. `D` is the `[daemon]` section type.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
#[serde(bound(deserialize = "D: Deserialize<'de> + Default"))]
pub struct ExeConfig<D> {
    /// The `[host]` table.
    pub host: HostSection,
    /// The `[limits]` table.
    pub limits: LimitsSection,
    /// The `[log]` table.
    pub log: LogSection,
    /// The `[metrics]` table.
    pub metrics: MetricsSection,
    /// The `[daemon]` table: the C++ config values.
    pub daemon: D,
}

impl<D: DeserializeOwned + Default> ExeConfig<D> {
    /// Reads a config from TOML text. `origin` is the file name for the error text.
    pub fn from_toml(text: &str, origin: &Path) -> Result<Self, Error> {
        toml::from_str(text).map_err(|source| Error::ConfigParse {
            path: origin.to_path_buf(),
            source: Box::new(source),
        })
    }

    /// Reads a config file. PDB: `DaemonConfig::Load`.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|source| Error::ConfigRead {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml(&text, path)
    }
}

/// The `[host]` table. All keys are new: the C++ host has no equal values.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct HostSection {
    /// The number of shard threads. 0 = one for each core.
    /// The C++ `worker-thread` key of `[daemon]` is not used for this: its
    /// threads share all sessions, a shard owns its sessions.
    pub shards: u16,
    /// The address that all listeners bind.
    pub bind_address: IpAddr,
    /// The number of job pool threads (database, files). 0 = the shard count.
    pub job_threads: u16,
    /// The size of each cross-shard queue, in messages.
    pub shard_queue_capacity: u32,
    /// The size of the job queue, in jobs.
    pub job_queue_capacity: u32,
    /// The period of `Stack::tick`, in milliseconds.
    pub tick_ms: u32,
    /// The home shard of all outgoing links.
    pub link_home_shard: u16,
    /// The wait before a new connect try of a failed link, in milliseconds.
    pub link_reconnect_ms: u32,
    /// The longest wait for the shards to stop after a stop signal, in milliseconds.
    pub stop_timeout_ms: u32,
}

impl Default for HostSection {
    fn default() -> Self {
        Self {
            shards: 0,
            bind_address: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            job_threads: 0,
            shard_queue_capacity: 65_536,
            job_queue_capacity: 65_536,
            tick_ms: 100,
            link_home_shard: 0,
            link_reconnect_ms: 5_000,
            stop_timeout_ms: 10_000,
        }
    }
}

impl HostSection {
    /// The shard count to use: the config value, or the number of cores for 0.
    #[must_use]
    pub fn shard_count(&self) -> u16 {
        if self.shards != 0 {
            return self.shards;
        }
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        u16::try_from(cores).unwrap_or(u16::MAX)
    }
}

/// The `[limits]` table: the limits of `ARCHITECTURE.md` section 6.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct LimitsSection {
    /// The byte limit of one socket send queue. Above it the host closes the
    /// session with `CloseReason::SendOverflow`.
    pub send_queue_bytes: u32,
    /// The most frames that one session can give in one read.
    pub frames_per_read: u32,
    /// The size of the one read buffer of a shard, in bytes.
    pub read_buffer_bytes: u32,
}

impl Default for LimitsSection {
    fn default() -> Self {
        Self {
            send_queue_bytes: 1 << 20,
            frames_per_read: 64,
            read_buffer_bytes: 1 << 16,
        }
    }
}

/// The text form of a log line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum LogFormat {
    /// One text line: time, level, target, fields, message.
    #[default]
    Text,
    /// One JSON object in each line.
    Json,
}

/// The `[log]` table.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct LogSection {
    /// The filter, in `tracing-subscriber` `EnvFilter` form (`info`,
    /// `debug,net=trace`). The `BNS_LOG` environment variable replaces it.
    pub level: String,
    /// The format of the stdout lines.
    pub stdout_format: LogFormat,
    /// The format of the file lines.
    pub file_format: LogFormat,
    /// Write log lines to stdout. PDB: `TextConsole`.
    pub stdout: bool,
    /// Write log lines to a file. PDB: `LogFile`.
    pub file: bool,
    /// The directory of the log file. Empty = `log-path` of `[daemon]`, then `./log`.
    pub dir: PathBuf,
}

impl Default for LogSection {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            stdout_format: LogFormat::Text,
            file_format: LogFormat::Json,
            stdout: true,
            file: false,
            dir: PathBuf::new(),
        }
    }
}

/// The `[metrics]` table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct MetricsSection {
    /// The file of the Prometheus text dump. Empty = no dump.
    pub dump_path: PathBuf,
    /// The period of the dump, in seconds. 0 = only at stop.
    pub dump_interval_secs: u32,
}

/// Makes the error of a `[daemon]` value that is out of range.
#[must_use]
pub fn bad(key: &'static str, value: i32) -> Error {
    Error::ConfigValue {
        key,
        value: i64::from(value),
    }
}

/// Gives the value of a required `[daemon]` key with no C++ default (`CFG_REQUIRED`, default `nullptr`).
/// `None` = the key is not in the file: the C++ config load fails, so the start fails.
// ❓ The C++ check is in the XmlReader DLL (`XmlConfigReader::Read`), not in the lift. The rule "a required row
// with a default takes the default" is not verified.
pub fn required<T>(key: &'static str, value: Option<T>) -> Result<T, Error> {
    value.ok_or(Error::ConfigMissing { key })
}

/// Changes a C++ `CFG_INT` value to a C++ `short`.
// BUG(fixed): the C++ `static_cast<short>` wraps a value out of range (for example the wid
// ranges in `LobbyDaemon::initNetwork`). Fix: such a value is a config error. Client sees: same.
pub fn short(key: &'static str, value: i32) -> Result<i16, Error> {
    i16::try_from(value).map_err(|_| bad(key, value))
}

/// Changes a C++ `CFG_INT` value to a C++ `unsigned short` (a port or a world id).
// BUG(fixed): the C++ cast wraps a value out of range. Fix: such a value is a config error.
// Client sees: same.
pub fn word(key: &'static str, value: i32) -> Result<u16, Error> {
    u16::try_from(value).map_err(|_| bad(key, value))
}

/// Logs each key of a config section at `debug` level. PDB: `DaemonConfig::Dump`.
///
/// The C++ line is `[%s], %s : %s` (name, key, value) and `[%s], ==== %s ====` for a
/// group. TOML has no groups in a section, so only the key lines stay.
pub fn dump<T: Serialize>(name: &str, section: &T) {
    let Ok(toml::Value::Table(table)) = toml::Value::try_from(section) else {
        tracing::warn!(config = name, "[config], cannot dump config");
        return;
    };
    for (key, value) in &table {
        // PDB: `DaemonConfig::Dump` prints `N/A` for an empty string and `yes` / `no` for a bool.
        let text = match value {
            toml::Value::String(s) if s.is_empty() => "N/A".to_owned(),
            toml::Value::String(s) => s.clone(),
            toml::Value::Boolean(true) => "yes".to_owned(),
            toml::Value::Boolean(false) => "no".to_owned(),
            other => other.to_string(),
        };
        tracing::debug!("[{name}], {key} : {text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::lobbygate::LobbyGateSection;

    #[test]
    fn empty_file_gives_defaults() {
        let cfg = ExeConfig::<LobbyGateSection>::from_toml("", Path::new("x.toml")).unwrap();
        assert_eq!(cfg, ExeConfig::default());
        assert_eq!(cfg.daemon.client_port, 10_900);
        assert_eq!(cfg.daemon.lobby_port, 21_801);
        assert_eq!(cfg.daemon.max_client_session, 200_000);
    }

    #[test]
    fn unknown_key_is_an_error() {
        let err =
            ExeConfig::<LobbyGateSection>::from_toml("[daemon]\nclient-prot = 1\n", Path::new("x.toml"));
        let text = err.unwrap_err().to_string();
        assert!(text.contains("x.toml"), "{text}");
    }

    #[test]
    fn bad_type_is_an_error_and_not_a_panic() {
        let err =
            ExeConfig::<LobbyGateSection>::from_toml("[daemon]\nclient-port = \"a\"\n", Path::new("x.toml"));
        assert!(err.is_err());
    }

    #[test]
    fn keys_use_the_cpp_names() {
        let text = "[host]\nshards = 4\n[daemon]\nclient-port = 1\nlobby-daemon-addr = \"10.0.0.2\"\n";
        let cfg = ExeConfig::<LobbyGateSection>::from_toml(text, Path::new("x.toml")).unwrap();
        assert_eq!(cfg.host.shard_count(), 4);
        assert_eq!(cfg.daemon.client_port, 1);
        assert_eq!(cfg.daemon.lobby_addr, Ipv4Addr::new(10, 0, 0, 2));
    }

    #[test]
    fn shard_count_zero_means_cores() {
        assert!(HostSection::default().shard_count() >= 1);
    }

    #[test]
    fn load_reports_a_missing_file() {
        let err = ExeConfig::<LobbyGateSection>::load(Path::new("/no/such/dir/x.toml")).unwrap_err();
        assert!(matches!(err, Error::ConfigRead { .. }));
    }
}
