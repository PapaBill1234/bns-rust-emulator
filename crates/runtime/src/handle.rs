//! The control handle of a runtime: shutdown, host messages, metrics.

use crate::metrics::{MetricsSnapshot, ShardMetrics};
use crate::queue::{Inbound, Peer, WakeCell};
use contract::{ListenerId, Origin, ShardId};
use core::fmt;
use core::net::SocketAddr;
use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
use core::time::Duration;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// Locks a mutex. A poisoned lock is not an error here: the data is a plain
/// list that is valid after each statement.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The stop flag and the wake handles of all shards.
#[derive(Default)]
pub(crate) struct Shared {
    shutdown: AtomicBool,
    wakers: Mutex<Vec<Arc<WakeCell>>>,
}

impl Shared {
    pub(crate) fn is_shutdown(&self) -> bool {
        self.shutdown.load(SeqCst)
    }

    pub(crate) fn shutdown(&self) {
        self.shutdown.store(true, SeqCst);
        for w in lock(&self.wakers).iter() {
            w.wake_now();
        }
    }
}

/// Stops a runtime from any thread, for example from a signal handler
/// thread. Get it from [`RuntimeHandle::shutdown_handle`].
#[derive(Clone)]
pub struct ShutdownHandle {
    shared: Arc<Shared>,
}

impl fmt::Debug for ShutdownHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ShutdownHandle(shutdown: {})", self.is_shutdown())
    }
}

impl ShutdownHandle {
    /// Asks all shards to stop. Each shard calls `Stack::stop`, sends the
    /// queued bytes of its sockets, closes them and exits. `run` then returns.
    pub fn shutdown(&self) {
        self.shared.shutdown();
    }

    /// True after a shutdown request.
    #[must_use]
    pub fn is_shutdown(&self) -> bool {
        self.shared.is_shutdown()
    }
}

/// Sends host messages to the shards. The socket type of the reactor is
/// hidden behind this trait.
pub(crate) trait HostPort<M>: Send + Sync {
    /// Puts a message into the inbox of a shard. Waits while the inbox is
    /// full. Gives the message back when the shard does not exist or stopped.
    fn post(&self, shard: ShardId, msg: M) -> Result<(), M>;
    /// The number of shards.
    fn shards(&self) -> u16;
}

impl<M: Send, K: Send> HostPort<M> for Arc<[Peer<M, K>]> {
    fn post(&self, shard: ShardId, msg: M) -> Result<(), M> {
        let Some(peer) = self.get(usize::from(shard.0)) else {
            return Err(msg);
        };
        match peer.tx.send(Inbound::Message {
            from: Origin::Host,
            msg,
        }) {
            Ok(()) => {
                peer.wake.notify();
                Ok(())
            }
            Err(e) => match e.into_inner() {
                Inbound::Message { msg, .. } => Err(msg),
                // Not possible: the item above is a message.
                Inbound::Socket { .. } => Ok(()),
            },
        }
    }

    fn shards(&self) -> u16 {
        u16::try_from(self.len()).unwrap_or(u16::MAX)
    }
}

/// The parts of a runtime that runs.
pub(crate) struct Live<M> {
    pub(crate) port: Arc<dyn HostPort<M>>,
    pub(crate) metrics: Arc<[ShardMetrics]>,
    pub(crate) listeners: Vec<(ListenerId, SocketAddr)>,
}

struct Inner<M> {
    shared: Arc<Shared>,
    live: Mutex<Option<Live<M>>>,
    ready: Condvar,
}

/// A host message that did not reach a shard. It gives the message back.
pub enum PostError<M> {
    /// No runtime runs with this handle.
    NotRunning(M),
    /// The shard does not exist, or it stopped.
    NoShard(M),
}

impl<M> PostError<M> {
    /// The message that was not sent.
    pub fn into_inner(self) -> M {
        match self {
            Self::NotRunning(m) | Self::NoShard(m) => m,
        }
    }
}

impl<M> fmt::Debug for PostError<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotRunning(_) => "PostError::NotRunning",
            Self::NoShard(_) => "PostError::NoShard",
        })
    }
}

impl<M> fmt::Display for PostError<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotRunning(_) => "no runtime runs with this handle",
            Self::NoShard(_) => "the shard does not exist or stopped",
        })
    }
}

impl<M> core::error::Error for PostError<M> {}

/// The control handle of one runtime. Make it before [`crate::run`], keep a
/// clone in another thread, and give a reference to `run`.
///
/// One handle controls one run. `M` is `Stack::Msg`.
pub struct RuntimeHandle<M> {
    inner: Arc<Inner<M>>,
}

impl<M> Clone for RuntimeHandle<M> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<M> Default for RuntimeHandle<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> fmt::Debug for RuntimeHandle<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RuntimeHandle(shutdown: {})", self.is_shutdown())
    }
}

impl<M> RuntimeHandle<M> {
    /// Makes a handle that controls no runtime yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                shared: Arc::new(Shared::default()),
                live: Mutex::new(None),
                ready: Condvar::new(),
            }),
        }
    }

    /// Asks all shards to stop. See [`ShutdownHandle::shutdown`]. A request
    /// before the start makes `run` stop immediately after the start.
    pub fn shutdown(&self) {
        self.inner.shared.shutdown();
    }

    /// True after a shutdown request.
    #[must_use]
    pub fn is_shutdown(&self) -> bool {
        self.inner.shared.is_shutdown()
    }

    /// A handle that can only stop the runtime. It has no type parameter.
    #[must_use]
    pub fn shutdown_handle(&self) -> ShutdownHandle {
        ShutdownHandle {
            shared: self.inner.shared.clone(),
        }
    }

    /// Waits until the runtime runs: the listeners are bound and the queues
    /// exist. Returns `false` when `timeout` passes first.
    #[must_use]
    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut live = lock(&self.inner.live);
        while live.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            live = self
                .inner
                .ready
                .wait_timeout(live, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }

    /// The real address of a listener. Use it when the config has port 0.
    #[must_use]
    pub fn listener_addr(&self, listener: ListenerId) -> Option<SocketAddr> {
        let live = lock(&self.inner.live);
        live.as_ref()?
            .listeners
            .iter()
            .find(|l| l.0 == listener)
            .map(|l| l.1)
    }

    /// The number of shards, or `None` when no runtime runs.
    #[must_use]
    pub fn shards(&self) -> Option<u16> {
        lock(&self.inner.live).as_ref().map(|l| l.port.shards())
    }

    /// Reads the counters of all shards. `None` when no runtime runs.
    #[must_use]
    pub fn metrics(&self) -> Option<MetricsSnapshot> {
        let metrics = lock(&self.inner.live).as_ref()?.metrics.clone();
        Some(MetricsSnapshot::take(&metrics))
    }

    /// Sends a host message to one shard. The stack gets it as
    /// `Stack::message` with `Origin::Host`. The call waits while the inbox
    /// of the shard is full. Do not call it from a shard thread.
    pub fn post(&self, shard: ShardId, msg: M) -> Result<(), PostError<M>> {
        let Some(port) = lock(&self.inner.live).as_ref().map(|l| l.port.clone()) else {
            return Err(PostError::NotRunning(msg));
        };
        port.post(shard, msg).map_err(PostError::NoShard)
    }

    /// Sends a clone of a host message to each shard. See [`Self::post`].
    pub fn post_all(&self, msg: M) -> Result<(), PostError<M>>
    where
        M: Clone,
    {
        let Some(port) = lock(&self.inner.live).as_ref().map(|l| l.port.clone()) else {
            return Err(PostError::NotRunning(msg));
        };
        for shard in 1..port.shards() {
            port.post(ShardId(shard), msg.clone())
                .map_err(PostError::NoShard)?;
        }
        port.post(ShardId(0), msg).map_err(PostError::NoShard)
    }

    pub(crate) fn shared(&self) -> &Arc<Shared> {
        &self.inner.shared
    }

    /// `run` calls this when the runtime is ready. Fails when the handle
    /// already controls a runtime.
    pub(crate) fn attach(&self, live: Live<M>, wakers: Vec<Arc<WakeCell>>) -> bool {
        let mut slot = lock(&self.inner.live);
        if slot.is_some() {
            return false;
        }
        *lock(&self.inner.shared.wakers) = wakers;
        *slot = Some(live);
        self.inner.ready.notify_all();
        true
    }

    /// `run` calls this when all shards stopped.
    pub(crate) fn detach(&self) {
        lock(&self.inner.shared.wakers).clear();
        *lock(&self.inner.live) = None;
    }
}
