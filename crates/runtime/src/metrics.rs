//! Counters of each shard, and the snapshot that a host reads.
//!
//! Only the owner shard writes its counters. Any thread can read them. So a
//! write is a plain load and store with no lock prefix.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use serde::Serialize;
use std::time::Duration;

/// The number of buckets of the loop time histogram.
pub const LOOP_BUCKETS: usize = 24;

/// The live counters of one shard. One cache line group for each shard, so
/// two shards never write the same line.
#[repr(align(128))]
#[derive(Default)]
pub(crate) struct ShardMetrics {
    pub(crate) sessions: AtomicU64,
    pub(crate) accepted: AtomicU64,
    pub(crate) refused: AtomicU64,
    pub(crate) connected: AtomicU64,
    pub(crate) closed: AtomicU64,
    pub(crate) send_overflows: AtomicU64,
    pub(crate) bytes_in: AtomicU64,
    pub(crate) bytes_out: AtomicU64,
    pub(crate) events: AtomicU64,
    pub(crate) timers_fired: AtomicU64,
    pub(crate) timers_set: AtomicU64,
    pub(crate) messages_in: AtomicU64,
    pub(crate) messages_out: AtomicU64,
    pub(crate) jobs: AtomicU64,
    pub(crate) inbox_depth: AtomicU64,
    pub(crate) overflow_depth: AtomicU64,
    pub(crate) loop_turns: AtomicU64,
    pub(crate) loop_time_us: [AtomicU64; LOOP_BUCKETS],
}

/// Adds to a counter. Single writer: no atomic read-modify-write is necessary.
#[inline]
pub(crate) fn add(counter: &AtomicU64, n: u64) {
    counter.store(counter.load(Relaxed).wrapping_add(n), Relaxed);
}

/// Sets a gauge.
#[inline]
pub(crate) fn set(gauge: &AtomicU64, v: usize) {
    gauge.store(v as u64, Relaxed);
}

impl ShardMetrics {
    /// Records the work time of one loop turn.
    pub(crate) fn loop_time(&self, work: Duration) {
        add(&self.loop_turns, 1);
        let us = u64::try_from(work.as_micros()).unwrap_or(u64::MAX);
        if let Some(b) = self.loop_time_us.get(loop_bucket(us)) {
            add(b, 1);
        }
    }

    pub(crate) fn snapshot(&self, shard: u16) -> ShardSnapshot {
        let mut loop_time_us = [0; LOOP_BUCKETS];
        for (dst, src) in loop_time_us.iter_mut().zip(&self.loop_time_us) {
            *dst = src.load(Relaxed);
        }
        ShardSnapshot {
            shard,
            sessions: self.sessions.load(Relaxed),
            accepted: self.accepted.load(Relaxed),
            refused: self.refused.load(Relaxed),
            connected: self.connected.load(Relaxed),
            closed: self.closed.load(Relaxed),
            send_overflows: self.send_overflows.load(Relaxed),
            bytes_in: self.bytes_in.load(Relaxed),
            bytes_out: self.bytes_out.load(Relaxed),
            events: self.events.load(Relaxed),
            timers_fired: self.timers_fired.load(Relaxed),
            timers_set: self.timers_set.load(Relaxed),
            messages_in: self.messages_in.load(Relaxed),
            messages_out: self.messages_out.load(Relaxed),
            jobs: self.jobs.load(Relaxed),
            inbox_depth: self.inbox_depth.load(Relaxed),
            overflow_depth: self.overflow_depth.load(Relaxed),
            loop_turns: self.loop_turns.load(Relaxed),
            loop_time_us,
        }
    }
}

/// The histogram bucket of a loop time. Bucket 0 is below 1 µs. Bucket `n`
/// is `2^(n-1)` µs to below `2^n` µs. The last bucket has no upper limit.
#[must_use]
pub const fn loop_bucket(us: u64) -> usize {
    let b = (u64::BITS - us.leading_zeros()) as usize;
    if b < LOOP_BUCKETS { b } else { LOOP_BUCKETS - 1 }
}

/// The counters of one shard at one moment. Each field is a total since the
/// start, but the fields with "now" in their text are gauges.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ShardSnapshot {
    /// The shard index.
    pub shard: u16,
    /// Open sessions now.
    pub sessions: u64,
    /// Sockets that a listener accepted and the stack took.
    pub accepted: u64,
    /// Sockets that the stack refused.
    pub refused: u64,
    /// Outgoing links that connected.
    pub connected: u64,
    /// Sessions that closed.
    pub closed: u64,
    /// Sessions that closed because the send queue passed its limit.
    pub send_overflows: u64,
    /// Bytes read from sockets.
    pub bytes_in: u64,
    /// Bytes written to sockets.
    pub bytes_out: u64,
    /// Calls into the stack.
    pub events: u64,
    /// Core timers that fired.
    pub timers_fired: u64,
    /// Core timers set now.
    pub timers_set: u64,
    /// Messages taken from the inbox (shards, jobs, host).
    pub messages_in: u64,
    /// Messages posted to shards.
    pub messages_out: u64,
    /// Jobs given to the job pool.
    pub jobs: u64,
    /// Messages in the inbox now.
    pub inbox_depth: u64,
    /// Messages and jobs that wait in the local overflow list now. More
    /// than 0 means that the shard does not read sockets.
    pub overflow_depth: u64,
    /// Loop turns.
    pub loop_turns: u64,
    /// The histogram of the work time of a loop turn. See [`loop_bucket`].
    pub loop_time_us: [u64; LOOP_BUCKETS],
}

impl ShardSnapshot {
    fn add(&mut self, o: &Self) {
        self.sessions += o.sessions;
        self.accepted += o.accepted;
        self.refused += o.refused;
        self.connected += o.connected;
        self.closed += o.closed;
        self.send_overflows += o.send_overflows;
        self.bytes_in += o.bytes_in;
        self.bytes_out += o.bytes_out;
        self.events += o.events;
        self.timers_fired += o.timers_fired;
        self.timers_set += o.timers_set;
        self.messages_in += o.messages_in;
        self.messages_out += o.messages_out;
        self.jobs += o.jobs;
        self.inbox_depth += o.inbox_depth;
        self.overflow_depth += o.overflow_depth;
        self.loop_turns += o.loop_turns;
        for (dst, src) in self.loop_time_us.iter_mut().zip(&o.loop_time_us) {
            *dst += src;
        }
    }

    /// The upper limit in microseconds of the bucket that holds quantile `q`
    /// (0.0 to 1.0) of the loop times. `None` when no turn is recorded.
    #[must_use]
    pub fn loop_time_quantile_us(&self, q: f64) -> Option<u64> {
        let total: u64 = self.loop_time_us.iter().sum();
        if total == 0 {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        // A statistic: exact rounding is not important. The clamp keeps the value in range.
        let rank = ((total as f64) * q.clamp(0.0, 1.0)).ceil() as u64;
        let mut seen = 0;
        for (bucket, &n) in self.loop_time_us.iter().enumerate() {
            seen += n;
            if seen >= rank.max(1) {
                return Some(1u64 << bucket);
            }
        }
        None
    }
}

/// The counters of all shards at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MetricsSnapshot {
    /// One entry for each shard, in shard order.
    pub shards: Vec<ShardSnapshot>,
}

impl MetricsSnapshot {
    pub(crate) fn take(metrics: &[ShardMetrics]) -> Self {
        let shards = metrics
            .iter()
            .enumerate()
            .map(|(i, m)| m.snapshot(u16::try_from(i).unwrap_or(u16::MAX)))
            .collect();
        Self { shards }
    }

    /// The sum of all shards. The `shard` field is the shard count.
    #[must_use]
    pub fn total(&self) -> ShardSnapshot {
        let mut sum = ShardSnapshot::default();
        for s in &self.shards {
            sum.add(s);
        }
        sum.shard = u16::try_from(self.shards.len()).unwrap_or(u16::MAX);
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_bucket_limits() {
        assert_eq!(loop_bucket(0), 0);
        assert_eq!(loop_bucket(1), 1);
        assert_eq!(loop_bucket(2), 2);
        assert_eq!(loop_bucket(3), 2);
        assert_eq!(loop_bucket(1_000), 10);
        assert_eq!(loop_bucket(u64::MAX), LOOP_BUCKETS - 1);
    }

    #[test]
    fn snapshot_and_total() {
        let m = [ShardMetrics::default(), ShardMetrics::default()];
        add(&m[0].bytes_in, 5);
        add(&m[1].bytes_in, 7);
        set(&m[1].sessions, 3);
        m[0].loop_time(Duration::from_micros(3));
        m[1].loop_time(Duration::from_micros(900));
        let snap = MetricsSnapshot::take(&m);
        assert_eq!(snap.shards[1].shard, 1);
        let total = snap.total();
        assert_eq!(total.bytes_in, 12);
        assert_eq!(total.sessions, 3);
        assert_eq!(total.loop_turns, 2);
        assert_eq!(total.loop_time_quantile_us(0.5), Some(4));
        assert_eq!(total.loop_time_quantile_us(1.0), Some(1024));
        assert_eq!(ShardSnapshot::default().loop_time_quantile_us(0.5), None);
    }
}
