//! Structured logs: `tracing` events to stdout and to a file, as text or JSON.
//!
//! PDB: `Log`, `LogMedia`, `LogFile`, `LogBuffer`, `TextConsole`
//! (`src/Server/BloodLib/source`). The C++ `Log` thread takes lines from a buffer
//! and writes them to each `LogMedia`. Here a `tracing-appender` worker thread does
//! the same work: a shard thread only copies the line into a bounded queue. It
//! never waits for a disk or a pipe. When the queue is full, the line is lost and
//! counted (the C++ `LogBuffer` also has a size limit).
//!
//! | C++ | Rust |
//! | --- | --- |
//! | `Log::Write(Log::LT_ERROR, file, line, L"[x], text, key:%d", v)` | `tracing::error!(key = v, "[x], text")` |
//! | `LogFile` name `<name>(<date>-<time>,<pid>)<date>-<hour>.log` | `<name>(<date>-<time>,<pid>).<date>-<hour>.log` |
//! | `TextConsole` | the stdout layer |
//! | Log type filter | `[log] level`, or the `BNS_LOG` environment variable |

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{EnvFilter, Layer, Registry};

use crate::config::{LogFormat, LogSection};
use crate::error::Error;

/// The environment variable that replaces `[log] level`.
pub const LEVEL_ENV: &str = "BNS_LOG";

// LIFT: the directory of the log file when the config gives none.
const DEFAULT_LOG_DIR: &str = "log";

/// Keeps the log writer threads alive. Drop it at the end of `main`: the drop
/// writes the lines that are still in the queues.
#[must_use = "the log writer stops when the guard drops"]
#[derive(Debug)]
pub struct LogGuard {
    _workers: Vec<WorkerGuard>,
    /// The log directory in use, if the file output is on.
    pub file_dir: Option<PathBuf>,
}

type BoxedLayer = Box<dyn Layer<Registry> + Send + Sync>;

/// Makes one output layer.
fn fmt_layer<W>(format: LogFormat, writer: W, ansi: bool) -> BoxedLayer
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    match format {
        LogFormat::Text => tracing_subscriber::fmt::layer()
            .with_writer(writer)
            .with_ansi(ansi)
            .with_thread_names(true)
            .boxed(),
        LogFormat::Json => tracing_subscriber::fmt::layer()
            .json()
            .flatten_event(true)
            .with_current_span(false)
            .with_span_list(false)
            .with_thread_names(true)
            .with_writer(writer)
            .boxed(),
    }
}

/// Makes the filter from `BNS_LOG`, or from the config when the variable is not set.
fn filter(level: &str) -> Result<EnvFilter, Error> {
    let text = std::env::var(LEVEL_ENV).unwrap_or_else(|_| level.to_owned());
    EnvFilter::try_new(&text).map_err(|e| Error::Log(format!("bad log level `{text}`: {e}")))
}

/// The start of the log file name. PDB: `LogFile` (`%s(%04d%02d%02d-%02d%02d%02d,%05d)`).
///
/// The C++ uses local time. This uses UTC, so that a file name does not depend
/// on the time zone of the host.
fn file_prefix(short_name: &str, unix_secs: u64, pid: u32) -> String {
    let (y, mo, d) = civil_from_days(unix_secs / 86_400);
    let (h, mi, s) = ((unix_secs / 3_600) % 24, (unix_secs / 60) % 60, unix_secs % 60);
    format!("{short_name}({y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02},{pid:05})")
}

/// Changes days since 1970-01-01 to (year, month, day). Algorithm: Howard Hinnant, `civil_from_days`.
const fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// Starts the log outputs and makes them the global `tracing` subscriber.
///
/// `daemon_log_path` is the C++ `log-path` value. `[log] dir` wins over it.
/// A process can call this only once. PDB: `Log::Initialize`.
pub fn init(config: &LogSection, short_name: &str, daemon_log_path: &Path) -> Result<LogGuard, Error> {
    let mut layers: Vec<BoxedLayer> = Vec::new();
    let mut workers = Vec::new();
    let mut file_dir = None;

    if config.stdout {
        let stdout = std::io::stdout();
        let ansi = stdout.is_terminal();
        let (writer, guard) = tracing_appender::non_blocking(stdout);
        layers.push(fmt_layer(config.stdout_format, writer, ansi));
        workers.push(guard);
    }
    if config.file {
        let dir = if !config.dir.as_os_str().is_empty() {
            config.dir.clone()
        } else if !daemon_log_path.as_os_str().is_empty() {
            daemon_log_path.to_path_buf()
        } else {
            PathBuf::from(DEFAULT_LOG_DIR)
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let appender: RollingFileAppender = RollingFileAppender::builder()
            .rotation(Rotation::HOURLY)
            .filename_prefix(file_prefix(short_name, now, std::process::id()))
            .filename_suffix("log")
            .build(&dir)
            .map_err(|e| {
                Error::Log(format!(
                    "[log], file create error, dir:{}, error:{e}",
                    dir.display()
                ))
            })?;
        let (writer, guard) = tracing_appender::non_blocking(appender);
        layers.push(fmt_layer(config.file_format, writer, false));
        workers.push(guard);
        file_dir = Some(dir);
    }

    let subscriber = Registry::default().with(layers).with(filter(&config.level)?);
    tracing::subscriber::set_global_default(subscriber).map_err(|e| Error::Log(e.to_string()))?;
    Ok(LogGuard {
        _workers: workers,
        file_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A writer that keeps all bytes, to read a log line in a test.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Capture {
        type Writer = Self;
        fn make_writer(&'a self) -> Self {
            self.clone()
        }
    }

    fn capture(format: LogFormat, level: &str) -> String {
        let cap = Capture::default();
        let subscriber = Registry::default()
            .with(vec![fmt_layer(format, cap.clone(), false)])
            .with(EnvFilter::try_new(level).unwrap());
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(session = %"0x10001", port = 10_900, "[lobbygate], listen ok");
            tracing::debug!("[lobbygate], debug line");
        });
        String::from_utf8(cap.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn text_line_has_level_fields_and_message() {
        let out = capture(LogFormat::Text, "info");
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(out.contains("INFO"), "{out}");
        assert!(out.contains("[lobbygate], listen ok"), "{out}");
        assert!(out.contains("session=0x10001"), "{out}");
        assert!(out.contains("port=10900"), "{out}");
    }

    #[test]
    fn json_line_is_one_flat_object() {
        let out = capture(LogFormat::Json, "debug");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2, "{out}");
        let first = lines[0];
        assert!(first.starts_with('{') && first.ends_with('}'), "{first}");
        assert!(first.contains("\"level\":\"INFO\""), "{first}");
        assert!(
            first.contains("\"message\":\"[lobbygate], listen ok\""),
            "{first}"
        );
        assert!(first.contains("\"session\":\"0x10001\""), "{first}");
        assert!(first.contains("\"port\":10900"), "{first}");
        assert!(lines[1].contains("\"level\":\"DEBUG\""));
    }

    #[test]
    fn file_prefix_follows_the_cpp_form() {
        // 2026-11-26 10:15:00 UTC.
        assert_eq!(
            file_prefix("lobbygate", 1_795_688_100, 1234),
            "lobbygate(20261126-101500,01234)"
        );
        assert_eq!(file_prefix("x", 0, 7), "x(19700101-000000,00007)");
        // 2024-02-29 23:59:59 UTC (leap day).
        assert_eq!(file_prefix("x", 1_709_251_199, 1), "x(20240229-235959,00001)");
    }

    #[test]
    fn bad_level_is_an_error() {
        // Only when BNS_LOG is not set: the variable wins over the config.
        if std::env::var_os(LEVEL_ENV).is_none() {
            assert!(matches!(filter("info,=,="), Err(Error::Log(_))));
        }
    }
}
