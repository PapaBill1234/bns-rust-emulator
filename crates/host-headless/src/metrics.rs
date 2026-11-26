//! Metrics: a plain snapshot type and a Prometheus text dump.
//!
//! A shard counts in plain `u64` fields of its own [`ShardMetrics`] (no atomics on
//! the hot path). At each tick the launcher copies the struct to the
//! [`MetricsBoard`]. A reader takes a [`Snapshot`] of the board. There is no HTTP
//! server yet: the host writes the text to a file (`[metrics] dump-path`).

use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use contract::ShardId;

use crate::error::Error;
use crate::signal::Shutdown;

/// The Prometheus type of a metric.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricKind {
    /// A value that only grows.
    Counter,
    /// A value that can fall (for example open sessions).
    Gauge,
}

impl MetricKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
        }
    }
}

/// One row of the metric table: name, type, help text and the field reader.
#[derive(Clone, Copy, Debug)]
pub struct MetricDef {
    /// The name without the `bns_` prefix.
    pub name: &'static str,
    /// Counter or gauge.
    pub kind: MetricKind,
    /// The `# HELP` text.
    pub help: &'static str,
    /// Reads the value from a [`ShardMetrics`].
    pub get: fn(&ShardMetrics) -> u64,
}

// LIFT: one table gives the struct fields, the sum and the dump rows. Add a metric
// with one line here; no other code changes.
macro_rules! shard_metrics {
    ($( $field:ident : $kind:ident, $help:literal; )*) => {
        /// The counters of one shard. Plain values: only the shard thread writes them.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct ShardMetrics {
            $( #[doc = $help] pub $field: u64, )*
        }

        impl ShardMetrics {
            /// The metric table, in dump order.
            pub const DEFS: &'static [MetricDef] = &[
                $( MetricDef {
                    name: stringify!($field),
                    kind: MetricKind::$kind,
                    help: $help,
                    get: |m| m.$field,
                }, )*
            ];

            /// Adds each value of `other` to `self`.
            pub const fn add(&mut self, other: &Self) {
                $( self.$field = self.$field.saturating_add(other.$field); )*
            }
        }
    };
}

shard_metrics! {
    sessions: Gauge, "Open sessions.";
    sessions_accepted_total: Counter, "Sessions that a listener accepted.";
    sessions_refused_total: Counter, "Sockets refused at a connection limit.";
    sessions_closed_total: Counter, "Sessions that closed.";
    links_connected: Gauge, "Outgoing daemon links that are up.";
    link_connect_failures_total: Counter, "Failed connect tries of outgoing links.";
    packets_in_total: Counter, "Plain packets given to the core.";
    packets_out_total: Counter, "Plain packets sent by the core.";
    bytes_in_total: Counter, "Wire bytes read from sockets.";
    bytes_out_total: Counter, "Wire bytes written to sockets.";
    events_total: Counter, "Events handled by the core.";
    timers_fired_total: Counter, "Core timers that fired.";
    posts_in_total: Counter, "Messages received from shards, jobs and the host.";
    posts_out_total: Counter, "Messages sent to shards.";
    jobs_total: Counter, "Jobs given to the job pool.";
    queue_full_total: Counter, "Times a cross-shard or job queue was full.";
    bad_frames_total: Counter, "Sessions closed for a bad frame.";
    idle_kicks_total: Counter, "Sessions closed by the idle watcher.";
    send_overflows_total: Counter, "Sessions closed for a full send queue.";
    busy_micros_total: Counter, "Time that the shard spent in events, in microseconds.";
}

/// All metrics of a daemon at one time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// PDB: `Daemon::ShortName`. The `daemon` label.
    pub daemon: String,
    /// The time since the host start, in milliseconds.
    pub uptime_ms: u64,
    /// One entry for each shard. The index is the shard id.
    pub shards: Vec<ShardMetrics>,
}

impl Snapshot {
    /// The sum over all shards.
    #[must_use]
    pub fn total(&self) -> ShardMetrics {
        let mut sum = ShardMetrics::default();
        for s in &self.shards {
            sum.add(s);
        }
        sum
    }

    /// The Prometheus text exposition format (version 0.0.4).
    #[must_use]
    pub fn to_prometheus(&self) -> String {
        let mut out = String::with_capacity(256 + ShardMetrics::DEFS.len() * (96 + self.shards.len() * 48));
        let daemon = escape_label(&self.daemon);
        // A `write!` to a `String` cannot fail.
        let _ = writeln!(out, "# HELP bns_uptime_milliseconds Time since the host start.");
        let _ = writeln!(out, "# TYPE bns_uptime_milliseconds gauge");
        let _ = writeln!(
            out,
            "bns_uptime_milliseconds{{daemon=\"{daemon}\"}} {}",
            self.uptime_ms
        );
        let _ = writeln!(out, "# HELP bns_shards Shard threads.");
        let _ = writeln!(out, "# TYPE bns_shards gauge");
        let _ = writeln!(out, "bns_shards{{daemon=\"{daemon}\"}} {}", self.shards.len());
        for def in ShardMetrics::DEFS {
            let _ = writeln!(out, "# HELP bns_{} {}", def.name, def.help);
            let _ = writeln!(out, "# TYPE bns_{} {}", def.name, def.kind.as_str());
            for (shard, m) in self.shards.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "bns_{}{{daemon=\"{daemon}\",shard=\"{shard}\"}} {}",
                    def.name,
                    (def.get)(m)
                );
            }
        }
        out
    }
}

/// Escapes a label value: backslash, quote and line feed.
fn escape_label(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}

/// The shared place where shards publish their metrics.
///
/// The lock is not on the hot path: a shard takes it once in each tick to copy
/// one small struct.
#[derive(Clone, Debug)]
pub struct MetricsBoard {
    inner: Arc<Mutex<Snapshot>>,
    start: std::time::Instant,
}

impl MetricsBoard {
    /// Makes a board for `shards` shards.
    #[must_use]
    pub fn new(daemon: &str, shards: u16) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Snapshot {
                daemon: daemon.to_owned(),
                uptime_ms: 0,
                shards: vec![ShardMetrics::default(); usize::from(shards)],
            })),
            start: std::time::Instant::now(),
        }
    }

    /// Replaces the metrics of one shard. An unknown shard id does nothing.
    pub fn publish(&self, shard: ShardId, metrics: &ShardMetrics) {
        let mut snap = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = snap.shards.get_mut(usize::from(shard.0)) {
            *slot = *metrics;
        }
    }

    /// Copies all metrics.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let mut snap = self.inner.lock().unwrap_or_else(PoisonError::into_inner).clone();
        snap.uptime_ms = u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX);
        snap
    }

    /// Writes the text dump to `path`. It writes a temporary file first and then
    /// renames it, so a reader never sees half a file.
    pub fn dump_to(&self, path: &Path) -> Result<(), Error> {
        let text = self.snapshot().to_prometheus();
        let tmp = path.with_extension("tmp");
        let wrap = |source| Error::Write {
            path: path.to_path_buf(),
            source,
        };
        std::fs::write(&tmp, text).map_err(wrap)?;
        std::fs::rename(&tmp, path).map_err(wrap)
    }

    /// Starts a thread that writes the dump each `interval` until `shutdown` is set.
    /// It writes one last dump before it ends.
    pub fn spawn_dump(
        &self,
        path: &Path,
        interval: Duration,
        shutdown: &Shutdown,
    ) -> std::io::Result<std::thread::JoinHandle<()>> {
        // LIFT: the poll step. A stop signal ends the thread in at most this time.
        const POLL: Duration = Duration::from_millis(200);
        let (board, path, shutdown) = (self.clone(), path.to_path_buf(), shutdown.clone());
        std::thread::Builder::new()
            .name("metrics-dump".to_owned())
            .spawn(move || {
                let mut waited = Duration::ZERO;
                while !shutdown.is_requested() {
                    std::thread::sleep(POLL);
                    waited += POLL;
                    if !interval.is_zero() && waited >= interval {
                        waited = Duration::ZERO;
                        if let Err(e) = board.dump_to(&path) {
                            tracing::warn!(error = %e, "[metrics], dump failed");
                        }
                    }
                }
                if let Err(e) = board.dump_to(&path) {
                    tracing::warn!(error = %e, "[metrics], dump failed");
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_adds_all_shards() {
        let board = MetricsBoard::new("lobbygate", 2);
        board.publish(
            ShardId(0),
            &ShardMetrics {
                sessions: 3,
                packets_in_total: 10,
                ..Default::default()
            },
        );
        board.publish(
            ShardId(1),
            &ShardMetrics {
                sessions: 4,
                ..Default::default()
            },
        );
        board.publish(ShardId(9), &ShardMetrics::default()); // Unknown shard: no panic.
        let total = board.snapshot().total();
        assert_eq!(total.sessions, 7);
        assert_eq!(total.packets_in_total, 10);
    }

    #[test]
    fn prometheus_text_has_help_type_and_one_line_per_shard() {
        let snap = Snapshot {
            daemon: "lobby\"gate".to_owned(),
            uptime_ms: 1500,
            shards: vec![
                ShardMetrics {
                    sessions: 5,
                    ..Default::default()
                },
                ShardMetrics::default(),
            ],
        };
        let text = snap.to_prometheus();
        assert!(text.contains("# HELP bns_sessions Open sessions.\n# TYPE bns_sessions gauge\n"));
        assert!(text.contains("bns_sessions{daemon=\"lobby\\\"gate\",shard=\"0\"} 5\n"));
        assert!(text.contains("bns_sessions{daemon=\"lobby\\\"gate\",shard=\"1\"} 0\n"));
        assert!(text.contains("# TYPE bns_packets_in_total counter\n"));
        assert!(text.contains("bns_uptime_milliseconds{daemon=\"lobby\\\"gate\"} 1500\n"));
        // Each line is a comment or `name{labels} value`.
        for line in text.lines() {
            assert!(
                line.starts_with("# ")
                    || line
                        .rsplit_once(' ')
                        .is_some_and(|(_, v)| v.parse::<u64>().is_ok())
            );
        }
        let samples = text.lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(samples, 2 + ShardMetrics::DEFS.len() * 2);
    }

    #[test]
    fn dump_thread_writes_the_file_at_stop() {
        let dir = std::env::temp_dir().join(format!("bns-metrics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("metrics.prom");
        let board = MetricsBoard::new("x", 1);
        let shutdown = Shutdown::new();
        let handle = board.spawn_dump(&path, Duration::ZERO, &shutdown).unwrap();
        shutdown.request();
        handle.join().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("bns_shards{daemon=\"x\"} 1"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
