//! The event loop of one shard.
//!
//! One loop turn:
//!
//! | Step | Work |
//! | --- | --- |
//! | 1 | Wait in the reactor until an event, a wake, or the next deadline. |
//! | 2 | Record the socket events as flags. |
//! | 3 | Drain the inbox (messages, job results, handed-over sockets). |
//! | 4 | Accept new sockets. |
//! | 5 | Fire the timers. Call `Stack::tick` when its period passed. |
//! | 6 | Read the readable sockets and call `Stack::received`. |
//! | 7 | Write the send queues that got new bytes. |
//! | 8 | Move overflow items into the cross-shard queues. |
//!
//! Steps 4 and 6 do not run while the overflow list is not empty (see
//! `queue.rs`). Each step has a work limit, so one busy source cannot keep
//! the other steps from their turn.

use crate::clock::Clock;
use crate::config::{AcceptMode, RuntimeConfig};
use crate::entropy::OsEntropy;
use crate::error::Error;
use crate::handle::Shared;
use crate::hash::U64Map;
use crate::metrics::{self, ShardMetrics};
use crate::queue::{Inbound, Router};
use crate::reactor::{Key, Reactor, Readiness};
use crate::send_queue::{BufPool, SendQueue};
use crate::timer::TimerWheel;
use contract::stack::{IoAction, IoCx, IoOutbox, Stack};
use contract::{
    CloseMode, CloseReason, LinkId, ListenerId, Millis, SessionId, ShardId, ShardInfo, TimerToken, UnixTime,
};
use core::net::SocketAddr;
use core::time::Duration;
use slab::Slab;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Instant;

// LIFT: work limits of one loop turn. They keep the turn short (fair to all
// sockets) and are large enough that a busy shard does few system calls.
const READ_BUF: usize = 64 * 1024;
const READS_PER_SOCKET: usize = 4;
const ACCEPTS_PER_TURN: usize = 256;
const INBOX_PER_TURN: usize = 1024;
const TIMERS_PER_TURN: usize = 4096;
const EVENTS_PER_POLL: usize = 1024;

/// On unix a short read means that the socket buffer is empty, and the next
/// bytes give a new event. The Windows backend needs a read that returns
/// `WouldBlock` before it gives the next event.
const SHORT_READ_DRAINS: bool = cfg!(unix);

// LIFT: reactor key layout. Keys below `CONN_BASE` are listener indexes.
// Other keys are `CONN_BASE` + the index in the socket table.
const CONN_BASE: usize = 1 << 16;

// LIFT: token layout of the runtime timers (not the core timers).
// Bits 63..56 = kind, bits 55..0 = socket table index or link index.
const SYS_LINGER: u64 = 1 << 56;
const SYS_CONNECT_TIMEOUT: u64 = 2 << 56;
const SYS_RECONNECT: u64 = 3 << 56;
const SYS_INDEX_MASK: u64 = (1 << 56) - 1;

const fn sys_token(kind: u64, index: usize) -> TimerToken {
    TimerToken(kind | (index as u64 & SYS_INDEX_MASK))
}

/// Where a socket comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// A listener (index in the config).
    Listener(usize),
    /// A link (index in the config).
    Link(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// An outgoing connect is not done. The socket has no session.
    Connecting,
    /// The session is open.
    Open,
    /// A graceful close: the shard sends the queue and then closes.
    Closing,
}

/// One socket of the shard.
struct Conn<St> {
    stream: St,
    session: Option<SessionId>,
    source: Source,
    phase: Phase,
    /// The reason that `Stack::closed` gets after a graceful close.
    close_reason: CloseReason,
    send: SendQueue,
    send_limit: usize,
    readable: bool,
    writable: bool,
    /// The peer closed or the socket has an error: read to the end.
    peer_closed: bool,
    in_read_list: bool,
    in_dirty_list: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkState {
    /// No socket and no retry.
    Idle,
    /// A connect runs on the socket with this table index.
    Connecting(usize),
    /// The link session is open.
    Up,
    /// The reconnect timer runs.
    Backoff,
}

/// A stack call that must wait until the current actions are done.
enum Callback {
    Closed { session: SessionId, reason: CloseReason },
    ConnectFailed { link: LinkId },
}

/// The parts that `run` makes on the main thread for one shard.
pub(crate) struct Seed<M, J, R: Reactor> {
    pub(crate) info: ShardInfo,
    pub(crate) reactor: R,
    pub(crate) listeners: Vec<(usize, std::net::TcpListener)>,
    pub(crate) router: Router<M, J, R::Socket>,
    pub(crate) wake: Arc<crate::queue::WakeCell>,
    pub(crate) metrics: Arc<[ShardMetrics]>,
    pub(crate) shared: Arc<Shared>,
    pub(crate) clock: Clock,
}

/// Makes the `IoCx` of one stack call from separate fields of the shard.
macro_rules! io_cx {
    ($s:ident) => {
        IoCx {
            now: $s.now,
            wall: $s.wall,
            shard: $s.info,
            entropy: &mut $s.entropy,
            out: &mut $s.out,
        }
    };
}

pub(crate) struct Shard<'c, S: Stack, R: Reactor> {
    info: ShardInfo,
    config: &'c RuntimeConfig,
    stack: S,
    reactor: R,
    clock: Clock,
    now: Millis,
    /// The calendar time of this loop turn.
    wall: UnixTime,
    entropy: OsEntropy,
    out: IoOutbox<S::Msg, S::Job>,
    callbacks: VecDeque<Callback>,

    conns: Slab<Conn<R::Stream>>,
    by_session: U64Map<SessionId, usize>,
    /// `(listener config index, socket, ready flag)`. The reactor key is the
    /// position. `None`: the core closed the socket (`IoAction::CloseListener`);
    /// the entry stays so that the other positions keep their keys.
    listeners: Vec<(usize, Option<R::Listener>, bool)>,
    links: Vec<LinkState>,
    /// True for each link that must not reconnect (`IoAction::StopReconnect`).
    no_reconnect: Vec<bool>,
    next_handoff: u16,

    core_timers: TimerWheel,
    sys_timers: TimerWheel,
    next_tick: Millis,

    read_list: VecDeque<usize>,
    dirty_list: Vec<usize>,
    pool: BufPool,
    read_buf: Box<[u8]>,
    events: Vec<Readiness>,

    router: Router<S::Msg, S::Job, R::Socket>,
    wake: Arc<crate::queue::WakeCell>,
    metrics: Arc<[ShardMetrics]>,
    shared: Arc<Shared>,
    /// `Some(deadline)` after the shutdown started.
    stop_deadline: Option<Millis>,
}

impl<'c, S, R> Shard<'c, S, R>
where
    S: Stack,
    S::Msg: Clone,
    R: Reactor,
{
    pub(crate) fn new(
        config: &'c RuntimeConfig,
        stack: S,
        seed: Seed<S::Msg, S::Job, R>,
    ) -> Result<Self, Error> {
        let Seed {
            info,
            mut reactor,
            listeners,
            router,
            wake,
            metrics,
            shared,
            clock,
        } = seed;
        let mut registered = Vec::with_capacity(listeners.len());
        for (position, (index, socket)) in listeners.into_iter().enumerate() {
            registered.push((index, Some(reactor.listen(socket, Key(position))?), true));
        }
        Ok(Self {
            info,
            config,
            stack,
            reactor,
            clock,
            now: Millis::ZERO,
            wall: system_wall(),
            entropy: OsEntropy::new(),
            out: IoOutbox::default(),
            callbacks: VecDeque::new(),
            conns: Slab::new(),
            by_session: U64Map::default(),
            listeners: registered,
            links: vec![LinkState::Idle; config.links.len()],
            no_reconnect: vec![false; config.links.len()],
            next_handoff: 0,
            core_timers: TimerWheel::new(),
            sys_timers: TimerWheel::new(),
            next_tick: Millis::ZERO,
            read_list: VecDeque::new(),
            dirty_list: Vec::new(),
            pool: BufPool::default(),
            read_buf: vec![0; READ_BUF].into_boxed_slice(),
            events: Vec::with_capacity(EVENTS_PER_POLL),
            router,
            wake,
            metrics,
            shared,
            stop_deadline: None,
        })
    }

    fn metrics(&self) -> Option<&ShardMetrics> {
        self.metrics.get(usize::from(self.info.id.0))
    }

    fn count(&self, pick: impl FnOnce(&ShardMetrics) -> &core::sync::atomic::AtomicU64, n: usize) {
        if let Some(m) = self.metrics() {
            metrics::add(pick(m), n as u64);
        }
    }

    /// Runs the loop until the shutdown is done.
    pub(crate) fn run(mut self) -> Result<(), Error> {
        self.now = self.clock.now();
        self.wall = system_wall();
        self.next_tick = self.now + self.config.tick_ms;
        {
            let mut io = io_cx!(self);
            self.stack.start(&mut io);
        }
        self.after_call();
        loop {
            let timeout = self.poll_timeout();
            let mut events = core::mem::take(&mut self.events);
            self.reactor.poll(&mut events, Some(timeout))?;
            let turn_start = Instant::now();
            self.now = self.clock.at(turn_start);
            self.wall = system_wall();
            for ev in events.drain(..) {
                self.on_ready(ev);
            }
            self.events = events;

            self.drain_inbox();
            if self.stop_deadline.is_none() && self.shared.is_shutdown() {
                self.begin_stop();
            }
            self.accept_ready();
            self.fire_timers();
            self.read_ready();
            self.flush_dirty();
            self.router.flush_overflow();
            self.publish_metrics(turn_start);

            if let Some(deadline) = self.stop_deadline
                && (self.conns.is_empty() || self.now >= deadline)
            {
                self.finish_stop();
                return Ok(());
            }
        }
    }

    /// How long the reactor may wait.
    fn poll_timeout(&self) -> Duration {
        let congested = self.router.is_congested();
        let reads_wait = !self.read_list.is_empty() || self.listeners.iter().any(|l| l.2);
        if (reads_wait && !congested) || self.router.inbox_len() != 0 {
            return Duration::ZERO;
        }
        let mut deadline = self.next_tick;
        let others = [
            self.core_timers.next_deadline(),
            self.sys_timers.next_deadline(),
            self.stop_deadline,
        ];
        for d in others.into_iter().flatten() {
            deadline = deadline.min(d);
        }
        let mut ms = deadline.since(self.now);
        if congested {
            // No wake comes when a full queue has space again: look again soon.
            ms = ms.min(1);
        }
        Duration::from_millis(ms)
    }

    fn publish_metrics(&self, turn_start: Instant) {
        let Some(m) = self.metrics() else {
            return;
        };
        metrics::set(&m.sessions, self.by_session.len());
        metrics::set(&m.timers_set, self.core_timers.len());
        metrics::set(&m.inbox_depth, self.router.inbox_len());
        metrics::set(&m.overflow_depth, self.router.overflow_len());
        m.loop_time(turn_start.elapsed());
    }

    // ---- Stack calls and actions -------------------------------------------------------

    /// Call this after each stack call: it counts the call and runs the actions.
    fn after_call(&mut self) {
        self.count(|m| &m.events, 1);
        self.run_actions();
    }

    /// Runs the queued actions in order, then the stack calls that the
    /// actions caused (`closed`, `connect_failed`), until nothing is left.
    fn run_actions(&mut self) {
        loop {
            if !self.out.actions.is_empty() {
                let mut out = core::mem::take(&mut self.out);
                for action in out.actions.drain(..) {
                    self.apply(action, &out.arena);
                }
                out.arena.clear();
                // `apply` never calls the stack, so `self.out` is still empty.
                self.out = out;
            }
            let Some(callback) = self.callbacks.pop_front() else {
                return;
            };
            let mut io = io_cx!(self);
            match callback {
                Callback::Closed { session, reason } => self.stack.closed(&mut io, session, reason),
                Callback::ConnectFailed { link } => self.stack.connect_failed(&mut io, link),
            }
            self.count(|m| &m.events, 1);
        }
    }

    fn apply(&mut self, action: IoAction<S::Msg, S::Job>, arena: &[u8]) {
        match action {
            IoAction::Write { session, start, len } => {
                let start = start as usize;
                match arena.get(start..start.saturating_add(len as usize)) {
                    Some(bytes) => self.queue_write(session, bytes),
                    None => debug_assert!(false, "Write action outside the arena"),
                }
            }
            IoAction::Close { session, mode } => self.close_session(session, mode),
            IoAction::Connect { link } => self.connect_link(link),
            IoAction::SetTimer { token, at } => self.core_timers.set(token, at),
            IoAction::CancelTimer { token } => {
                self.core_timers.cancel(token);
            }
            IoAction::Post { to, msg } => {
                self.count(|m| &m.messages_out, 1);
                self.router.post(to, msg);
            }
            IoAction::Job { job } => {
                self.count(|m| &m.jobs, 1);
                self.router.job(job);
            }
            IoAction::CloseListener { listener } => self.close_listener(listener),
            IoAction::StopReconnect { link } => {
                if let Some(index) = self.config.links.iter().position(|l| l.link_id() == link) {
                    if let Some(flag) = self.no_reconnect.get_mut(index) {
                        *flag = true;
                    }
                    if self.links.get(index) == Some(&LinkState::Backoff) {
                        self.sys_timers.cancel(sys_token(SYS_RECONNECT, index));
                        if let Some(state) = self.links.get_mut(index) {
                            *state = LinkState::Idle;
                        }
                    }
                }
            }
            IoAction::Shutdown => self.shared.shutdown(),
        }
    }

    /// Closes the listen socket of this shard for `listener`. The sessions of
    /// the listener stay open.
    fn close_listener(&mut self, listener: ListenerId) {
        for entry in &mut self.listeners {
            let id = self.config.listeners.get(entry.0).map(|l| l.listener_id());
            if id == Some(listener)
                && let Some(socket) = entry.1.take()
            {
                entry.2 = false;
                self.reactor.close_listener(socket);
                tracing::info!(shard = self.info.id.0, listener = listener.0, "listener closed");
            }
        }
    }

    // ---- Sockets -----------------------------------------------------------------------

    /// Records one reactor event.
    fn on_ready(&mut self, ev: Readiness) {
        if ev.key.0 < CONN_BASE {
            if let Some(l) = self.listeners.get_mut(ev.key.0) {
                l.2 = true;
            }
            return;
        }
        let key = ev.key.0 - CONN_BASE;
        let Some(conn) = self.conns.get_mut(key) else {
            return;
        };
        if conn.phase == Phase::Connecting {
            if ev.writable || ev.closed {
                self.connect_progress(key);
            }
            return;
        }
        if ev.readable {
            conn.readable = true;
            conn.peer_closed |= ev.closed;
            if !conn.in_read_list {
                conn.in_read_list = true;
                self.read_list.push_back(key);
            }
        }
        if ev.writable {
            conn.writable = true;
            if !conn.send.is_empty() && !conn.in_dirty_list {
                conn.in_dirty_list = true;
                self.dirty_list.push(key);
            }
        }
    }

    /// Appends wire bytes to the send queue of a session.
    fn queue_write(&mut self, session: SessionId, bytes: &[u8]) {
        let Some(&key) = self.by_session.get(&session) else {
            return;
        };
        let Some(conn) = self.conns.get_mut(key) else {
            return;
        };
        if conn.phase != Phase::Open {
            return;
        }
        if conn.send.len() + bytes.len() > conn.send_limit {
            // The queue can hold bytes that the socket takes now. Write them
            // before the decision.
            if conn.writable && !conn.send.is_empty() {
                self.flush(key);
            }
            match self.conns.get(key) {
                Some(c) if c.session == Some(session) => {
                    if c.send.len() + bytes.len() > c.send_limit {
                        self.count(|m| &m.send_overflows, 1);
                        self.abort(key, CloseReason::SendOverflow);
                        return;
                    }
                }
                _ => return,
            }
        }
        let Some(conn) = self.conns.get_mut(key) else {
            return;
        };
        conn.send.push(bytes, &mut self.pool);
        if conn.writable && !conn.in_dirty_list {
            conn.in_dirty_list = true;
            self.dirty_list.push(key);
        }
    }

    /// Writes the send queue of a socket until it is empty or the socket is full.
    fn flush(&mut self, key: usize) {
        loop {
            let Some(conn) = self.conns.get_mut(key) else {
                return;
            };
            if conn.send.is_empty() {
                break;
            }
            match self.reactor.write(&mut conn.stream, conn.send.pending()) {
                Ok(0) => return self.abort(key, CloseReason::IoError),
                Ok(n) => {
                    conn.send.consume(n, &mut self.pool);
                    self.count(|m| &m.bytes_out, n);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    conn.writable = false;
                    return;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return self.abort(key, CloseReason::IoError),
            }
        }
        // The queue is empty. A graceful close is now complete.
        if self.conns.get(key).is_some_and(|c| c.phase == Phase::Closing) {
            self.abort(key, CloseReason::Local);
        }
    }

    fn flush_dirty(&mut self) {
        while !self.dirty_list.is_empty() {
            let mut list = core::mem::take(&mut self.dirty_list);
            for key in list.drain(..) {
                if let Some(conn) = self.conns.get_mut(key)
                    && conn.in_dirty_list
                {
                    conn.in_dirty_list = false;
                    self.flush(key);
                }
            }
            // A close during the flush can make the stack write to other sockets.
            self.run_actions();
            if self.dirty_list.is_empty() {
                // Keep the memory of the list.
                self.dirty_list = list;
            }
        }
    }

    /// Reads each readable socket and gives the bytes to the stack.
    fn read_ready(&mut self) {
        if self.router.is_congested() {
            return;
        }
        for _ in 0..self.read_list.len() {
            let Some(key) = self.read_list.pop_front() else {
                break;
            };
            let Some(conn) = self.conns.get_mut(key) else {
                continue;
            };
            if !conn.in_read_list {
                continue;
            }
            conn.in_read_list = false;
            self.read(key);
            if let Some(conn) = self.conns.get_mut(key)
                && conn.readable
                && !conn.in_read_list
            {
                conn.in_read_list = true;
                self.read_list.push_back(key);
            }
            if self.router.is_congested() {
                break;
            }
        }
    }

    fn read(&mut self, key: usize) {
        for _ in 0..READS_PER_SOCKET {
            let Some(conn) = self.conns.get_mut(key) else {
                return;
            };
            let n = match self.reactor.read(&mut conn.stream, &mut self.read_buf) {
                Ok(0) if conn.phase == Phase::Closing => {
                    // The peer sent its end. Continue to send our queue.
                    conn.readable = false;
                    return;
                }
                Ok(0) => return self.abort(key, CloseReason::Remote),
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    conn.readable = false;
                    return;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return self.abort(key, CloseReason::IoError),
            };
            if SHORT_READ_DRAINS && n < self.read_buf.len() && !conn.peer_closed {
                conn.readable = false;
            }
            let (phase, session) = (conn.phase, conn.session);
            self.count(|m| &m.bytes_in, n);
            // A socket in a graceful close drops its input.
            let (Phase::Open, Some(session)) = (phase, session) else {
                continue;
            };
            {
                let mut io = io_cx!(self);
                self.stack
                    .received(&mut io, session, self.read_buf.get(..n).unwrap_or(&[]));
            }
            self.after_call();
            // The actions can close this socket, and a new socket can get the index.
            match self.conns.get(key) {
                Some(c) if c.session == Some(session) && c.readable => {}
                _ => return,
            }
            if self.router.is_congested() {
                return;
            }
        }
    }

    /// Handles `IoAction::Close`.
    fn close_session(&mut self, session: SessionId, mode: CloseMode) {
        let Some(&key) = self.by_session.get(&session) else {
            return;
        };
        self.close_conn(key, mode, CloseReason::Local);
    }

    fn close_conn(&mut self, key: usize, mode: CloseMode, reason: CloseReason) {
        let Some(conn) = self.conns.get_mut(key) else {
            return;
        };
        if conn.phase != Phase::Open {
            return;
        }
        if mode == CloseMode::Abort || conn.send.is_empty() {
            return self.abort(key, reason);
        }
        conn.phase = Phase::Closing;
        conn.close_reason = reason;
        if conn.writable && !conn.in_dirty_list {
            conn.in_dirty_list = true;
            self.dirty_list.push(key);
        }
        let linger = match self.stop_deadline {
            Some(deadline) => deadline,
            None => self.now + self.config.close_linger_ms,
        };
        self.sys_timers.set(sys_token(SYS_LINGER, key), linger);
    }

    /// Closes a socket now and drops its send queue. The stack gets `closed`
    /// when the socket has a session. A socket in a graceful close reports
    /// the reason of that close, not `reason`.
    fn abort(&mut self, key: usize, reason: CloseReason) {
        let Some(mut conn) = self.conns.try_remove(key) else {
            return;
        };
        self.sys_timers.cancel(sys_token(SYS_LINGER, key));
        conn.send.release(&mut self.pool);
        self.reactor.close(conn.stream);
        let reason = if conn.phase == Phase::Closing {
            conn.close_reason
        } else {
            reason
        };
        if let Some(session) = conn.session {
            self.by_session.remove(&session);
            self.count(|m| &m.closed, 1);
            self.callbacks.push_back(Callback::Closed { session, reason });
        }
        if let Source::Link(index) = conn.source
            && conn.phase != Phase::Connecting
        {
            self.link_down(index, reason);
        }
    }

    // ---- Accept ------------------------------------------------------------------------

    fn accept_ready(&mut self) {
        if self.stop_deadline.is_some() || self.router.is_congested() {
            return;
        }
        let handoff = self.config.accept_mode() == AcceptMode::Handoff && self.info.count > 1;
        let mut budget = ACCEPTS_PER_TURN;
        for position in 0..self.listeners.len() {
            while budget != 0 {
                let Some((index, Some(listener), ready)) = self.listeners.get_mut(position) else {
                    break;
                };
                if !*ready {
                    break;
                }
                let index = *index;
                match self.reactor.accept(listener) {
                    Ok((socket, peer)) => {
                        budget -= 1;
                        if handoff {
                            self.hand_over(index, socket, peer);
                        } else {
                            self.adopt(index, socket, peer);
                        }
                        if self.router.is_congested() {
                            return;
                        }
                    }
                    Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::ConnectionAborted) => {}
                    Err(e) => {
                        *ready = false;
                        if e.kind() != ErrorKind::WouldBlock {
                            // For example: no free file descriptor. The next
                            // connect gives a new event.
                            tracing::warn!(shard = self.info.id.0, error = %e, "accept failed");
                        }
                    }
                }
            }
        }
    }

    /// Gives an accepted socket to the next shard in turn.
    fn hand_over(&mut self, index: usize, socket: R::Socket, peer: SocketAddr) {
        let target = ShardId(self.next_handoff % self.info.count);
        self.next_handoff = self.next_handoff.wrapping_add(1) % self.info.count;
        if target == self.info.id {
            return self.adopt(index, socket, peer);
        }
        let Some(listener) = self.config.listeners.get(index).map(|l| l.listener_id()) else {
            return;
        };
        self.router.push(
            target,
            Inbound::Socket {
                listener,
                socket,
                peer,
            },
        );
    }

    /// Makes a session for an accepted socket.
    fn adopt(&mut self, index: usize, socket: R::Socket, peer: SocketAddr) {
        let Some(config) = self.config.listeners.get(index) else {
            return;
        };
        let entry = self.conns.vacant_entry();
        let key = entry.key();
        let stream = match self.reactor.register(socket, Key(CONN_BASE + key)) {
            Ok(stream) => stream,
            Err(e) => {
                tracing::warn!(shard = self.info.id.0, error = %e, "cannot register an accepted socket");
                return;
            }
        };
        let session = {
            let mut io = io_cx!(self);
            self.stack.accept(&mut io, config.listener_id(), peer)
        };
        match session {
            Some(session) if !self.by_session.contains_key(&session) => {
                entry.insert(Conn::open(
                    stream,
                    session,
                    Source::Listener(index),
                    config.send_queue_limit,
                ));
                self.by_session.insert(session, key);
                // Bytes can be in the socket already.
                self.read_list.push_back(key);
                self.count(|m| &m.accepted, 1);
            }
            Some(session) => {
                debug_assert!(false, "the stack gave a session id that is in use");
                tracing::error!(session = %session, "the stack gave a session id that is in use; socket dropped");
                self.reactor.close(stream);
            }
            None => {
                self.reactor.close(stream);
                self.count(|m| &m.refused, 1);
            }
        }
        self.after_call();
    }

    // ---- Links -------------------------------------------------------------------------

    /// Handles `IoAction::Connect`.
    fn connect_link(&mut self, link: LinkId) {
        let Some(index) = self.config.links.iter().position(|l| l.link_id() == link) else {
            tracing::error!(link = link.0, "connect to a link that is not in the config");
            self.callbacks.push_back(Callback::ConnectFailed { link });
            return;
        };
        let home = self.config.links.get(index).map(|l| l.home());
        if home != Some(self.info.id) {
            // Each shard can give the same start actions. Only the home shard owns the link.
            tracing::debug!(
                link = link.0,
                shard = self.info.id.0,
                "connect ignored: not the home shard"
            );
            return;
        }
        if let Some(flag) = self.no_reconnect.get_mut(index) {
            *flag = false;
        }
        if self.links.get(index) == Some(&LinkState::Idle) && self.stop_deadline.is_none() {
            self.start_connect(index);
        }
    }

    fn start_connect(&mut self, index: usize) {
        let Some(config) = self.config.links.get(index) else {
            return;
        };
        let entry = self.conns.vacant_entry();
        let key = entry.key();
        match self.reactor.connect(config.addr, Key(CONN_BASE + key)) {
            Ok(stream) => {
                entry.insert(Conn::connecting(
                    stream,
                    Source::Link(index),
                    config.send_queue_limit,
                ));
                if let Some(state) = self.links.get_mut(index) {
                    *state = LinkState::Connecting(key);
                }
                let at = self.now + config.connect_timeout_ms;
                self.sys_timers.set(sys_token(SYS_CONNECT_TIMEOUT, index), at);
            }
            Err(e) => {
                tracing::debug!(link = config.id, error = %e, "connect failed");
                self.link_failed(index);
            }
        }
    }

    /// Looks at a connect after a socket event.
    fn connect_progress(&mut self, key: usize) {
        let Some(conn) = self.conns.get_mut(key) else {
            return;
        };
        let Source::Link(index) = conn.source else {
            return;
        };
        let Some(config) = self.config.links.get(index) else {
            return;
        };
        let peer = match self.reactor.connect_done(&mut conn.stream) {
            Ok(None) => return,
            Ok(Some(peer)) => peer,
            Err(e) => {
                tracing::debug!(link = config.id, error = %e, "connect failed");
                return self.connect_abort(key, index);
            }
        };
        self.sys_timers.cancel(sys_token(SYS_CONNECT_TIMEOUT, index));
        let session = {
            let mut io = io_cx!(self);
            self.stack.connected(&mut io, config.link_id(), peer)
        };
        match session {
            Some(session) if !self.by_session.contains_key(&session) => {
                conn.session = Some(session);
                conn.phase = Phase::Open;
                conn.readable = true;
                conn.writable = true;
                conn.in_read_list = true;
                self.read_list.push_back(key);
                self.by_session.insert(session, key);
                if let Some(state) = self.links.get_mut(index) {
                    *state = LinkState::Up;
                }
                self.count(|m| &m.connected, 1);
            }
            other => {
                // The stack refused the link. It can ask for a new connect.
                debug_assert!(other.is_none(), "the stack gave a session id that is in use");
                if let Some(conn) = self.conns.try_remove(key) {
                    self.reactor.close(conn.stream);
                }
                if let Some(state) = self.links.get_mut(index) {
                    *state = LinkState::Idle;
                }
            }
        }
        self.after_call();
    }

    /// Drops a socket whose connect failed, and reports the failure.
    fn connect_abort(&mut self, key: usize, index: usize) {
        if let Some(conn) = self.conns.try_remove(key) {
            self.reactor.close(conn.stream);
        }
        self.sys_timers.cancel(sys_token(SYS_CONNECT_TIMEOUT, index));
        self.link_failed(index);
    }

    /// A connect failed: tell the stack, then wait for the next try.
    fn link_failed(&mut self, index: usize) {
        if let Some(config) = self.config.links.get(index) {
            self.callbacks.push_back(Callback::ConnectFailed {
                link: config.link_id(),
            });
        }
        self.link_retry(index);
    }

    /// An open link session closed. A close that the core or the shutdown
    /// asked for does not start a reconnect.
    fn link_down(&mut self, index: usize, reason: CloseReason) {
        if matches!(reason, CloseReason::Local | CloseReason::Shutdown) {
            if let Some(state) = self.links.get_mut(index) {
                *state = LinkState::Idle;
            }
        } else {
            self.link_retry(index);
        }
    }

    fn link_retry(&mut self, index: usize) {
        let delay = self.config.links.get(index).map_or(0, |l| l.reconnect_delay_ms);
        let stopped = self.no_reconnect.get(index).copied().unwrap_or(false);
        let retry = delay != 0 && self.stop_deadline.is_none() && !stopped;
        if let Some(state) = self.links.get_mut(index) {
            *state = if retry {
                LinkState::Backoff
            } else {
                LinkState::Idle
            };
        }
        if retry {
            self.sys_timers
                .set(sys_token(SYS_RECONNECT, index), self.now + delay);
        }
    }

    // ---- Inbox, timers -----------------------------------------------------------------

    fn drain_inbox(&mut self) {
        self.wake.clear();
        for _ in 0..INBOX_PER_TURN {
            match self.router.try_recv() {
                Some(Inbound::Message { from, msg }) => {
                    self.count(|m| &m.messages_in, 1);
                    {
                        let mut io = io_cx!(self);
                        self.stack.message(&mut io, from, msg);
                    }
                    self.after_call();
                }
                Some(Inbound::Socket {
                    listener,
                    socket,
                    peer,
                }) => {
                    let index = self
                        .config
                        .listeners
                        .iter()
                        .position(|l| l.listener_id() == listener);
                    if let Some(index) = index
                        && self.stop_deadline.is_none()
                    {
                        self.adopt(index, socket, peer);
                    }
                }
                None => return,
            }
        }
    }

    fn fire_timers(&mut self) {
        for _ in 0..TIMERS_PER_TURN {
            let Some(token) = self.sys_timers.pop_due(self.now) else {
                break;
            };
            self.sys_timer(token);
        }
        self.run_actions();
        for _ in 0..TIMERS_PER_TURN {
            let Some(token) = self.core_timers.pop_due(self.now) else {
                break;
            };
            self.count(|m| &m.timers_fired, 1);
            {
                let mut io = io_cx!(self);
                self.stack.timer(&mut io, token);
            }
            self.after_call();
        }
        if self.now >= self.next_tick {
            self.next_tick = self.now + self.config.tick_ms;
            {
                let mut io = io_cx!(self);
                self.stack.tick(&mut io);
            }
            self.after_call();
        }
    }

    /// A runtime timer fired.
    fn sys_timer(&mut self, token: TimerToken) {
        let Ok(index) = usize::try_from(token.0 & SYS_INDEX_MASK) else {
            return;
        };
        match token.0 & !SYS_INDEX_MASK {
            // The peer did not take the queue in time. `abort` reports the close reason.
            SYS_LINGER => self.abort(index, CloseReason::Local),
            SYS_CONNECT_TIMEOUT => {
                if let Some(&LinkState::Connecting(key)) = self.links.get(index) {
                    tracing::debug!(link_index = index, "connect timeout");
                    self.connect_abort(key, index);
                }
            }
            SYS_RECONNECT if self.links.get(index) == Some(&LinkState::Backoff) => {
                if self.stop_deadline.is_none() {
                    self.start_connect(index);
                } else if let Some(state) = self.links.get_mut(index) {
                    *state = LinkState::Idle;
                }
            }
            _ => {}
        }
    }

    // ---- Shutdown ----------------------------------------------------------------------

    /// Starts the shutdown: `Stack::stop`, no new sockets, then a graceful
    /// close of each session.
    fn begin_stop(&mut self) {
        self.stop_deadline = Some(self.now + self.config.shutdown_timeout_ms);
        {
            let mut io = io_cx!(self);
            self.stack.stop(&mut io);
        }
        self.after_call();
        for (_, listener, _) in self.listeners.drain(..) {
            if let Some(listener) = listener {
                self.reactor.close_listener(listener);
            }
        }
        let keys: Vec<usize> = self.conns.iter().map(|(key, _)| key).collect();
        for key in keys {
            match self.conns.get(key).map(|c| c.phase) {
                Some(Phase::Open) => self.close_conn(key, CloseMode::Graceful, CloseReason::Shutdown),
                Some(Phase::Connecting) => self.abort(key, CloseReason::Shutdown),
                // A graceful close that runs keeps its reason and its time limit.
                Some(Phase::Closing) | None => {}
            }
        }
        self.links.fill(LinkState::Idle);
        self.run_actions();
    }

    /// Ends the shutdown: closes what is left and gives waiting jobs to the pool.
    fn finish_stop(mut self) {
        let keys: Vec<usize> = self.conns.iter().map(|(key, _)| key).collect();
        for key in keys {
            self.abort(key, CloseReason::Shutdown);
        }
        self.run_actions();
        self.publish_metrics(Instant::now());
        self.router.finish();
    }
}

impl<St> Conn<St> {
    fn open(stream: St, session: SessionId, source: Source, send_limit: usize) -> Self {
        Self {
            stream,
            session: Some(session),
            source,
            phase: Phase::Open,
            close_reason: CloseReason::Local,
            send: SendQueue::default(),
            send_limit,
            readable: true,
            writable: true,
            peer_closed: false,
            in_read_list: true,
            in_dirty_list: false,
        }
    }

    fn connecting(stream: St, source: Source, send_limit: usize) -> Self {
        Self {
            stream,
            session: None,
            source,
            phase: Phase::Connecting,
            close_reason: CloseReason::Local,
            send: SendQueue::default(),
            send_limit,
            readable: false,
            writable: false,
            peer_closed: false,
            in_read_list: false,
            in_dirty_list: false,
        }
    }
}

/// The calendar time of the host. A clock before 1970 gives 0.
fn system_wall() -> UnixTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    UnixTime(i64::try_from(secs).unwrap_or(i64::MAX))
}
