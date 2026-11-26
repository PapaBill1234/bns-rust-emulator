//! The result of a run as a short table and as one JSON line.

use std::collections::BTreeMap;
use std::io::Write;

use serde::Serialize;

use crate::hist::Hist;
use crate::sim::{EventKind, RunResult, SimConfig};

/// The latency numbers of one histogram, in nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Latency {
    /// The number of events.
    pub count: u64,
    /// The mean.
    pub mean: u64,
    /// The median.
    pub p50: u64,
    /// The 99 % value.
    pub p99: u64,
    /// The 99.9 % value.
    pub p999: u64,
    /// The largest value.
    pub max: u64,
}

impl Latency {
    fn of(h: &Hist) -> Self {
        Self {
            count: h.count(),
            mean: h.mean(),
            p50: h.quantile(0.5),
            p99: h.quantile(0.99),
            p999: h.quantile(0.999),
            max: h.max(),
        }
    }
}

/// All numbers of a run. The JSON line is this struct.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// The service name.
    pub service: String,
    /// The number of fake clients.
    pub sessions: u64,
    /// The number of shard threads.
    pub shards: u16,
    /// The simulated time of the run, in seconds.
    pub sim_seconds: f64,
    /// The tick length, in milliseconds.
    pub tick_ms: u64,
    /// The seed.
    pub seed: u64,
    /// True for a run that waits for the wall clock.
    pub realtime: bool,
    /// The wall time of the run, in seconds.
    pub wall_seconds: f64,
    /// Events that the service handled.
    pub events: u64,
    /// Events for each wall second, all shards together.
    pub events_per_sec: f64,
    /// Events for each second that one shard spends in `Service::handle`.
    pub events_per_busy_sec: f64,
    /// The time of `Service::handle` for one event, all kinds, in nanoseconds.
    pub handle_ns: Latency,
    /// The same for each event kind that came one time or more.
    pub per_event: BTreeMap<&'static str, Latency>,
    /// Packets from the service to the peers.
    pub sends: u64,
    /// The bytes of these packets.
    pub send_bytes: u64,
    /// Packets from the peers to the service.
    pub peer_packets: u64,
    /// Client connects.
    pub accepts: u64,
    /// Sessions closed by the service.
    pub closes_by_service: u64,
    /// Sessions closed by the client.
    pub closes_by_client: u64,
    /// Posts between shards.
    pub posts: u64,
    /// Posts that waited for a full queue.
    pub posts_delayed: u64,
    /// Posts not delivered.
    pub posts_lost: u64,
    /// Timers set.
    pub timers_set: u64,
    /// Jobs run.
    pub jobs: u64,
    /// Actions that the simulator dropped: jobs and broadcasts with no handler in the spec.
    pub dropped_actions: u64,
    /// Sessions open at the end.
    pub open_sessions: u64,
    /// Sessions in the goal state of the script at the end.
    pub ready_sessions: u64,
    /// Failures counted by the scripts.
    pub script_failures: u64,
    /// The memory of the process before the run, in bytes.
    pub rss_before_bytes: Option<u64>,
    /// The memory of the process at the end of the run, in bytes.
    pub rss_after_bytes: Option<u64>,
    /// The memory growth for each session, in bytes. It includes the state of
    /// the fake client and the queues of the simulator.
    pub rss_bytes_per_session: Option<u64>,
    /// The size of the simulator record of one fake client, in bytes. It is a
    /// part of `rss_bytes_per_session`. A real server does not have it.
    pub sim_client_bytes: u64,
    /// The sizes of the records for each session that the service keeps, as
    /// (name, bytes). From `size_of`, not measured. Empty: no list for this service.
    pub table_bytes: Vec<(&'static str, u64)>,
    /// Wire mode: the time of the crypt for one packet (`decrypt`: client to
    /// service, `encrypt`: service to client), in nanoseconds. It is not in `handle_ns`.
    pub crypt_ns: BTreeMap<&'static str, Latency>,
    /// `Action::SetCrypt` count.
    pub set_crypts: u64,
    /// Wire mode: client frames that the crypt refused.
    pub bad_frames: u64,
    /// Wire mode: packets to a client that the crypt could not encrypt.
    pub encrypt_failures: u64,
}

#[allow(clippy::cast_precision_loss)] // Report numbers: 52 bits are enough.
fn rate(count: u64, seconds: f64) -> f64 {
    if seconds > 0.0 {
        (count as f64 / seconds).round()
    } else {
        0.0
    }
}

impl Report {
    /// Makes the report of a run.
    #[must_use]
    pub fn new(service: &str, cfg: &SimConfig, result: &RunResult) -> Self {
        let stats = &result.stats;
        let all = stats.all_events();
        let per_event = EventKind::ALL
            .iter()
            .zip(&stats.handle_ns)
            .filter(|(_, h)| h.count() > 0)
            .map(|(kind, h)| (kind.name(), Latency::of(h)))
            .collect();
        let rss_bytes_per_session = match (result.rss_before, result.rss_after) {
            (Some(before), Some(after)) if cfg.sessions > 0 => {
                Some(after.saturating_sub(before) / cfg.sessions)
            }
            _ => None,
        };
        #[allow(clippy::cast_precision_loss)]
        let sim_seconds = (result.ticks * cfg.tick_ms) as f64 / 1000.0;
        Self {
            service: service.to_owned(),
            sessions: cfg.sessions,
            shards: cfg.shards,
            sim_seconds,
            tick_ms: cfg.tick_ms,
            seed: cfg.seed,
            realtime: cfg.realtime,
            wall_seconds: (result.wall.as_secs_f64() * 1000.0).round() / 1000.0,
            events: all.count(),
            events_per_sec: rate(all.count(), result.wall.as_secs_f64()),
            events_per_busy_sec: rate(
                all.count(),
                std::time::Duration::from_nanos(stats.busy_ns).as_secs_f64(),
            ),
            handle_ns: Latency::of(&all),
            per_event,
            sends: stats.sends,
            send_bytes: stats.send_bytes,
            peer_packets: stats.peer_packets,
            accepts: stats.accepts,
            closes_by_service: stats.closes_by_service,
            closes_by_client: stats.closes_by_client,
            posts: stats.posts,
            posts_delayed: stats.posts_delayed,
            posts_lost: stats.posts_lost,
            timers_set: stats.timers_set,
            jobs: stats.jobs,
            dropped_actions: stats.jobs_dropped + stats.broadcasts_dropped,
            open_sessions: result.open_sessions,
            ready_sessions: result.ready_sessions,
            script_failures: stats.script_failures,
            rss_before_bytes: result.rss_before,
            rss_after_bytes: result.rss_after,
            rss_bytes_per_session,
            sim_client_bytes: result.sim_client_bytes,
            table_bytes: Vec::new(),
            crypt_ns: [("decrypt", &stats.decrypt_ns), ("encrypt", &stats.encrypt_ns)]
                .into_iter()
                .filter(|(_, h)| h.count() > 0)
                .map(|(name, h)| (name, Latency::of(h)))
                .collect(),
            set_crypts: stats.set_crypts,
            bad_frames: stats.bad_frames,
            encrypt_failures: stats.encrypt_failures,
        }
    }

    /// Adds the sizes of the records that the service keeps for each session.
    #[must_use]
    pub fn with_table_bytes(mut self, table: Vec<(&'static str, u64)>) -> Self {
        self.table_bytes = table;
        self
    }

    /// True when no script counted a failure, no post was lost and the crypt refused no frame.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.script_failures == 0
            && self.posts_lost == 0
            && self.bad_frames == 0
            && self.encrypt_failures == 0
    }

    /// Writes the table for a person.
    pub fn write_table(&self, w: &mut impl Write) -> std::io::Result<()> {
        let na = || "n/a".to_owned();
        let mib = |b: Option<u64>| b.map_or_else(na, |b| format!("{} MiB", b / (1 << 20)));
        writeln!(
            w,
            "service {}   sessions {}   shards {}   simulated {} s   wall {} s   tick {} ms",
            self.service, self.sessions, self.shards, self.sim_seconds, self.wall_seconds, self.tick_ms
        )?;
        writeln!(
            w,
            "{:<16}{:>12}{:>10}{:>10}{:>10}{:>12}",
            "event", "count", "p50 ns", "p99 ns", "p999 ns", "max ns"
        )?;
        let row = |w: &mut dyn Write, name: &str, l: &Latency| {
            writeln!(
                w,
                "{name:<16}{:>12}{:>10}{:>10}{:>10}{:>12}",
                l.count, l.p50, l.p99, l.p999, l.max
            )
        };
        for (name, l) in &self.per_event {
            row(w, name, l)?;
        }
        row(w, "all", &self.handle_ns)?;
        for (name, l) in &self.crypt_ns {
            row(w, &format!("crypt {name}"), l)?;
        }
        writeln!(
            w,
            "events/s         {:>12}   (wall time, all shards)",
            self.events_per_sec
        )?;
        writeln!(
            w,
            "events/busy s    {:>12}   (time in the service, one shard)",
            self.events_per_busy_sec
        )?;
        writeln!(
            w,
            "sessions         {:>12} open, {} ready, {} accepts, {} closed by service, {} by client",
            self.open_sessions,
            self.ready_sessions,
            self.accepts,
            self.closes_by_service,
            self.closes_by_client
        )?;
        writeln!(
            w,
            "traffic          {:>12} packets in, {} packets out, {} posts ({} delayed, {} lost), {} timers",
            self.peer_packets, self.sends, self.posts, self.posts_delayed, self.posts_lost, self.timers_set
        )?;
        writeln!(
            w,
            "memory           {:>12} before, {} after, {} for each session",
            mib(self.rss_before_bytes),
            mib(self.rss_after_bytes),
            self.rss_bytes_per_session
                .map_or_else(na, |b| format!("{b} bytes"))
        )?;
        writeln!(
            w,
            "sim client       {:>12} bytes for each session (the simulator record; a part of the memory row)",
            self.sim_client_bytes
        )?;
        for (name, bytes) in &self.table_bytes {
            writeln!(w, "record           {bytes:>12} bytes   {name}")?;
        }
        if !self.crypt_ns.is_empty() {
            writeln!(
                w,
                "crypt            {:>12} set, {} bad frames, {} encrypt failures",
                self.set_crypts, self.bad_frames, self.encrypt_failures
            )?;
        }
        writeln!(w, "script failures  {:>12}", self.script_failures)
    }

    /// The report as one JSON line (no line feed in it).
    #[must_use]
    pub fn json_line(&self) -> String {
        // The struct has only numbers, strings and string keys, so this cannot fail.
        serde_json::to_string(self).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    }
}
