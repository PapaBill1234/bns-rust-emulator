//! The real [`Launcher`]: `runtime` (threads, sockets, timers) under `net`
//! (sessions, frames, crypt) under the core.
//!
//! ```text
//! LaunchPlan<S> ──► RuntimeConfig ──► runtime::run ──► shard threads
//!              └──► NetConfig ──────► Net<S> (one per shard) ──► S (one per shard)
//! plan.shutdown ──► watch thread ──► RuntimeHandle::shutdown
//! RuntimeHandle::metrics ──► watch thread ──► plan.metrics
//! ```
//!
//! A binary makes one [`StackLauncher`] with the crypt of each socket and the
//! job runner of the core.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use contract::service::JobRunner;
use contract::{LinkId, ListenerId, Service, ShardId};
use net::{CryptFactory, Net, NetConfig};
use runtime::{RuntimeConfig, RuntimeHandle, ShardSnapshot};

use crate::launch::{LaunchPlan, Launcher};
use crate::metrics::ShardMetrics;

/// A late change to the two configs (tests, special limits).
type Tune = Box<dyn FnOnce(&mut RuntimeConfig, &mut NetConfig) + Send>;

// LIFT: the period of the watch thread (shutdown flag and metrics).
const WATCH_PERIOD: Duration = Duration::from_millis(100);

/// The launch error of [`StackLauncher`].
#[derive(Debug, thiserror::Error)]
pub enum StackError {
    /// The runtime refused the config or stopped with an error.
    #[error("runtime: {0}")]
    Runtime(#[from] runtime::Error),
    /// A listener or link of the plan has no crypt.
    #[error("no crypt for {0}")]
    NoCrypt(&'static str),
}

/// Runs a core `S` on `runtime` and `net`.
pub struct StackLauncher<S: Service, R> {
    listener_crypts: HashMap<ListenerId, CryptFactory>,
    link_crypts: HashMap<LinkId, CryptFactory>,
    make_jobs: Box<dyn FnMut(usize) -> R + Send>,
    tune: Tune,
    _core: core::marker::PhantomData<fn() -> S>,
}

impl<S: Service, R: JobRunner<S>> StackLauncher<S, R> {
    /// Makes a launcher. `make_jobs(i)` makes the job runner of job thread `i`.
    pub fn new(make_jobs: impl FnMut(usize) -> R + Send + 'static) -> Self {
        Self {
            listener_crypts: HashMap::new(),
            link_crypts: HashMap::new(),
            make_jobs: Box::new(make_jobs),
            tune: Box::new(|_, _| {}),
            _core: core::marker::PhantomData,
        }
    }

    /// Sets the first crypt of each session on a listener.
    #[must_use]
    pub fn listener_crypt(mut self, id: ListenerId, crypt: CryptFactory) -> Self {
        self.listener_crypts.insert(id, crypt);
        self
    }

    /// Sets the first crypt of a daemon link.
    #[must_use]
    pub fn link_crypt(mut self, id: LinkId, crypt: CryptFactory) -> Self {
        self.link_crypts.insert(id, crypt);
        self
    }

    /// Changes the two configs after the plan fills them (tests, special limits).
    #[must_use]
    pub fn tune(mut self, f: impl FnOnce(&mut RuntimeConfig, &mut NetConfig) + Send + 'static) -> Self {
        self.tune = Box::new(f);
        self
    }

    /// Makes the runtime and net configs from the plan.
    fn configs(&mut self, plan: &LaunchPlan<S>) -> Result<(RuntimeConfig, NetConfig), StackError> {
        let host = &plan.host;
        let mut rt = RuntimeConfig {
            shards: plan.shards,
            tick_ms: u64::from(host.tick_ms),
            cross_shard_queue_capacity: usize::try_from(host.shard_queue_capacity).unwrap_or(usize::MAX),
            shutdown_timeout_ms: u64::from(host.stop_timeout_ms),
            ..RuntimeConfig::default()
        };
        rt.jobs.threads = usize::from(host.job_threads.max(1));
        rt.jobs.queue_capacity = usize::try_from(host.job_queue_capacity).unwrap_or(usize::MAX);
        let send_queue_limit = usize::try_from(plan.limits.send_queue_bytes).unwrap_or(usize::MAX);
        let mut nc = NetConfig::default();
        for l in &plan.listeners {
            rt.listeners.push(runtime::ListenerConfig {
                id: l.id.0,
                addr: SocketAddr::new(host.bind_address, l.port),
                backlog: 1024,
                send_queue_limit,
            });
            let crypt = self
                .listener_crypts
                .get(&l.id)
                .ok_or(StackError::NoCrypt(l.key))?;
            let mut lc = net::ListenerConfig::new(l.id, Arc::clone(crypt));
            if l.max_sessions != 0 {
                lc.max_session = l.max_sessions;
            }
            nc.listeners.push(lc);
        }
        for l in &plan.links {
            rt.links.push(runtime::LinkConfig {
                id: l.id.0,
                addr: l.addr,
                home_shard: host.link_home_shard,
                reconnect_delay_ms: u64::from(host.link_reconnect_ms),
                connect_timeout_ms: 5_000,
                send_queue_limit: 4 * 1024 * 1024,
            });
            let crypt = self.link_crypts.get(&l.id).ok_or(StackError::NoCrypt(l.key))?;
            nc.links.push(net::LinkConfig::new(l.id, Arc::clone(crypt)));
        }
        let tune = core::mem::replace(&mut self.tune, Box::new(|_, _| {}));
        tune(&mut rt, &mut nc);
        Ok((rt, nc))
    }
}

impl<S, R> Launcher<S> for StackLauncher<S, R>
where
    S: Service,
    S::Msg: Clone,
    R: JobRunner<S>,
{
    type Error = StackError;

    fn launch(mut self, plan: LaunchPlan<S>) -> Result<(), StackError> {
        let (rt, nc) = self.configs(&plan)?;
        let nc = Arc::new(nc);
        let handle = RuntimeHandle::<S::Msg>::new();
        let core_config = Arc::clone(&plan.config);
        let make_stack = move |shard| Net::<S>::with_service(Arc::clone(&nc), &core_config, shard);
        let mut make_jobs = self.make_jobs;
        let make_job_runner = move |i| {
            let mut runner = make_jobs(i);
            move |job: S::Job| runner.run(job)
        };
        std::thread::scope(|scope| {
            scope.spawn(|| watch(&plan, &handle));
            let result = runtime::run(&rt, make_stack, make_job_runner, &handle);
            // The watch thread ends when the runtime is down.
            handle.shutdown();
            let report = result?;
            tracing::info!(
                shards = report.shards,
                uptime_ms = u64::try_from(report.uptime.as_millis()).unwrap_or(u64::MAX),
                "[{}], runtime stop",
                plan.names.short_name
            );
            Ok(())
        })
    }
}

/// Moves the host stop flag to the runtime and the runtime metrics to the host.
fn watch<S: Service>(plan: &LaunchPlan<S>, handle: &RuntimeHandle<S::Msg>) {
    loop {
        if plan.shutdown.is_requested() {
            handle.shutdown();
        }
        if let Some(snap) = handle.metrics() {
            for s in &snap.shards {
                plan.metrics.publish(ShardId(s.shard), &to_host(s));
            }
        }
        if handle.is_shutdown() {
            return;
        }
        std::thread::sleep(WATCH_PERIOD);
    }
}

/// Maps the runtime counters to the host metric names.
// LIFT: the runtime does not count packets, bad frames, idle kicks or live links;
// those host counters stay 0 until `net` exports its counters. (`connected` in the
// runtime is a total of connects, not the `links_connected` gauge.)
fn to_host(s: &ShardSnapshot) -> ShardMetrics {
    ShardMetrics {
        sessions: s.sessions,
        sessions_accepted_total: s.accepted,
        sessions_refused_total: s.refused,
        sessions_closed_total: s.closed,
        bytes_in_total: s.bytes_in,
        bytes_out_total: s.bytes_out,
        events_total: s.events,
        timers_fired_total: s.timers_fired,
        posts_in_total: s.messages_in,
        posts_out_total: s.messages_out,
        jobs_total: s.jobs,
        send_overflows_total: s.send_overflows,
        ..ShardMetrics::default()
    }
}
