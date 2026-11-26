//! The host runtime: shard threads, sockets, timers, queues and the job pool.
//!
//! The runtime runs one [`contract::stack::Stack`] on each shard thread. A
//! stack is sans-I/O: the runtime calls it with events, and the stack gives
//! back [`contract::stack::IoAction`]s.
//!
//! ```text
//!  host thread           shard 0 .. N-1 (one thread each)            job threads
//!  RuntimeHandle --post--> inbox --> Stack::message                  StackJobRunner
//!       |                  reactor -> accept / received / closed          ^   |
//!       +--shutdown-->     timers --> Stack::timer, Stack::tick           |   |
//!                          IoAction::Post --> inbox of the target shard   |   |
//!                          IoAction::Job  --> job queue ------------------+   |
//!                          inbox <-- result (Origin::Job) <-------------------+
//! ```
//!
//! | Module | Content |
//! | --- | --- |
//! | [`config`] | [`RuntimeConfig`] and its parts. |
//! | [`reactor`] | The [`Reactor`] trait: the I/O backend API. |
//! | `mio_reactor` | [`MioReactor`]: the backend for Linux and Windows. |
//! | `shard` | The event loop of one shard. |
//! | `timer` | The millisecond timer wheel. |
//! | `queue` | The bounded queues between shards and the overflow lists. |
//! | `jobs` | [`StackJobRunner`] and the job threads. |
//! | `send_queue` | The send queue of a socket and the buffer pool. |
//! | [`metrics`] | Counters for each shard and their snapshot. |
//! | `handle` | [`RuntimeHandle`]: shutdown, host messages, metrics. |
//! | [`entropy`] | [`OsEntropy`]: random bytes from the system CSPRNG. |
//!
//! Start with [`run`]. The file `STYLE.md` (section 1) gives the design
//! choices and the patterns of this crate.
#![deny(unsafe_op_in_unsafe_fn)]

mod affinity;
mod clock;
pub mod config;
pub mod entropy;
pub mod error;
mod handle;
mod hash;
mod jobs;
mod listen;
pub mod metrics;
mod mio_reactor;
mod queue;
pub mod reactor;
mod send_queue;
mod shard;
mod timer;

pub use config::{AcceptMode, JobConfig, LinkConfig, ListenerConfig, RuntimeConfig};
pub use entropy::OsEntropy;
pub use error::Error;
pub use handle::{PostError, RuntimeHandle, ShutdownHandle};
pub use jobs::{NoJobs, StackJobRunner};
pub use metrics::{MetricsSnapshot, ShardSnapshot};
pub use mio_reactor::{MioReactor, MioWaker};
pub use reactor::Reactor;

use crate::clock::Clock;
use crate::handle::{HostPort, Live, Shared};
use crate::metrics::ShardMetrics;
use crate::queue::{Peer, Router, WakeCell};
use crate::shard::{Seed, Shard};
use contract::stack::Stack;
use contract::{ShardId, ShardInfo};
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

// LIFT: the largest number of socket events that one reactor wait returns.
const EVENTS_PER_POLL: usize = 1024;

/// The result of a run that ended with a clean shutdown.
#[derive(Clone, Debug)]
pub struct RunReport {
    /// The number of shards that ran.
    pub shards: u16,
    /// The time from the start to the end of the last shard.
    pub uptime: Duration,
    /// The counters of all shards at the end.
    pub metrics: MetricsSnapshot,
}

/// Runs a stack on all shards until a shutdown. Uses the [`MioReactor`].
///
/// | Parameter | Use |
/// | --- | --- |
/// | `config` | Shards, listeners, links, queues, time limits. |
/// | `make_stack` | Makes the stack of one shard. It runs on the shard thread. |
/// | `make_job_runner` | Makes the runner of one job thread (parameter: thread index). It runs on the caller thread. Give `\|_\| NoJobs` for a stack with no jobs. |
/// | `handle` | Stops the run and sends host messages. One handle controls one run. |
///
/// The call blocks. It returns after a shutdown request (from the handle or
/// from `IoAction::Shutdown`), when each shard called `Stack::stop`, sent
/// the queued bytes and closed its sockets.
///
/// # Errors
///
/// A config that is not valid, a listen address that cannot be bound, a
/// system error in a reactor, or a panic in a shard thread.
pub fn run<S, FS, JR, FJ>(
    config: &RuntimeConfig,
    make_stack: FS,
    make_job_runner: FJ,
    handle: &RuntimeHandle<S::Msg>,
) -> Result<RunReport, Error>
where
    S: Stack,
    S::Msg: Clone,
    FS: Fn(ShardInfo) -> S + Sync,
    JR: StackJobRunner<S::Job, S::Msg>,
    FJ: FnMut(usize) -> JR,
{
    run_with::<MioReactor, S, FS, JR, FJ>(config, make_stack, make_job_runner, handle)
}

/// Calls `shutdown` when a shard thread ends, also after a panic. One shard
/// that stops thus stops all shards.
struct StopOnExit(Arc<Shared>);

impl Drop for StopOnExit {
    fn drop(&mut self) {
        self.0.shutdown();
    }
}

/// [`run`] with a chosen [`Reactor`] backend.
///
/// # Errors
///
/// See [`run`].
pub fn run_with<R, S, FS, JR, FJ>(
    config: &RuntimeConfig,
    make_stack: FS,
    mut make_job_runner: FJ,
    handle: &RuntimeHandle<S::Msg>,
) -> Result<RunReport, Error>
where
    R: Reactor,
    S: Stack,
    S::Msg: Clone,
    FS: Fn(ShardInfo) -> S + Sync,
    JR: StackJobRunner<S::Job, S::Msg>,
    FJ: FnMut(usize) -> JR,
{
    config.validate()?;
    let count = config.shard_count();
    let clock = Clock::new();
    let started = Instant::now();
    let bound = listen::bind_all(config, count)?;

    // All parts that can fail are made here, before a thread starts.
    let mut reactors = Vec::with_capacity(usize::from(count));
    let mut wakes = Vec::with_capacity(usize::from(count));
    let mut inboxes = Vec::with_capacity(usize::from(count));
    let mut peers = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let reactor = R::new(EVENTS_PER_POLL)?;
        let wake = Arc::new(WakeCell::new(Box::new(reactor.waker()?)));
        let (tx, rx) = crossbeam_channel::bounded(config.cross_shard_queue_capacity);
        peers.push(Peer {
            tx,
            wake: wake.clone(),
        });
        reactors.push(reactor);
        wakes.push(wake);
        inboxes.push(rx);
    }
    let peers: Arc<[Peer<S::Msg, R::Socket>]> = peers.into();
    let metrics: Arc<[ShardMetrics]> = (0..count).map(|_| ShardMetrics::default()).collect();
    let (job_tx, job_rx) = if config.jobs.threads == 0 {
        (None, None)
    } else {
        let (tx, rx) = crossbeam_channel::bounded(config.jobs.queue_capacity);
        (Some(tx), Some(rx))
    };
    let runners: Vec<JR> = match job_rx {
        Some(_) => (0..config.jobs.threads).map(&mut make_job_runner).collect(),
        None => Vec::new(),
    };

    let listeners = config
        .listeners
        .iter()
        .map(|l| l.listener_id())
        .zip(bound.addrs.iter().copied())
        .collect();
    let port: Arc<dyn HostPort<S::Msg>> = Arc::new(peers.clone());
    let shared = handle.shared().clone();
    if !handle.attach(
        Live {
            port,
            metrics: metrics.clone(),
            listeners,
        },
        wakes.clone(),
    ) {
        return Err(Error::HandleInUse);
    }

    let mut seeds = Vec::with_capacity(usize::from(count));
    let parts = reactors.into_iter().zip(bound.sockets).zip(inboxes).zip(wakes);
    for (id, (((reactor, listeners), inbox), wake)) in (0..count).zip(parts) {
        let id = ShardId(id);
        seeds.push(Seed {
            info: ShardInfo { id, count },
            reactor,
            listeners,
            router: Router::new(id, inbox, peers.clone(), job_tx.clone()),
            wake,
            metrics: metrics.clone(),
            shared: shared.clone(),
            clock,
        });
    }
    // Only the shards hold the job queue now. The job threads stop when the
    // last shard stopped and the queue is empty.
    drop(job_tx);

    let make_stack = &make_stack;
    let result = std::thread::scope(|scope| {
        let mut first_error = None;
        for (index, runner) in runners.into_iter().enumerate() {
            let (job_rx, peers) = (job_rx.clone(), peers.clone());
            let name = format!("job-{index}");
            let spawned = std::thread::Builder::new()
                .name(name.clone())
                .spawn_scoped(scope, move || {
                    if let Some(job_rx) = job_rx {
                        jobs::worker(&job_rx, &peers, runner);
                    }
                });
            if let Err(source) = spawned {
                first_error.get_or_insert(Error::Spawn { name, source });
            }
        }
        drop(job_rx);

        let mut threads = Vec::with_capacity(seeds.len());
        for seed in seeds {
            let id = seed.info.id;
            let name = format!("shard-{}", id.0);
            if first_error.is_some() {
                // The start failed: drop the seed, so its queues close.
                continue;
            }
            let guard = StopOnExit(shared.clone());
            let spawned = std::thread::Builder::new()
                .name(name.clone())
                .spawn_scoped(scope, move || {
                    let _guard = guard;
                    if config.pin_threads && !affinity::pin_current_thread(usize::from(seed.info.id.0)) {
                        tracing::debug!(shard = seed.info.id.0, "cannot pin the shard thread");
                    }
                    let stack = make_stack(seed.info);
                    Shard::new(config, stack, seed)?.run()
                });
            match spawned {
                Ok(thread) => threads.push((id, thread)),
                Err(source) => {
                    first_error = Some(Error::Spawn { name, source });
                    shared.shutdown();
                }
            }
        }
        for (id, thread) in threads {
            let error = match thread.join() {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => e,
                Err(_) => Error::ShardPanic(id),
            };
            first_error.get_or_insert(error);
        }
        first_error
    });
    handle.detach();
    match result {
        Some(error) => Err(error),
        None => Ok(RunReport {
            shards: count,
            uptime: started.elapsed(),
            metrics: MetricsSnapshot::take(&metrics),
        }),
    }
}
