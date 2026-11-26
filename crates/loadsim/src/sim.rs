//! The simulator: N fake sessions against one [`Service`] instance in each shard thread.
//!
//! No socket. In the default mode there is no codec: a client packet is a
//! plain `(cmd, body)` pair.
//!
//! # Wire mode
//!
//! [`ServiceSpec::with_wire`] gives each client session a `PacketCrypt`, as
//! `net` does. The simulator then does the work of `net` for the crypt:
//!
//! | Direction | Simulator | Script |
//! | --- | --- | --- |
//! | Client to service | `frame_len`, `decrypt`, then `Event::Packet` | `ClientCx::send_wire` |
//! | Service to client | `encrypt` of each `Action::Send` | `ClientScript::on_wire` |
//! | `Action::SetCrypt` | The new crypt replaces the crypt of the session, in action order | |
//! | `Action::SendRaw` | The bytes go to the script with no change | `ClientScript::on_wire` |
//!
//! A frame that the crypt refuses closes the session with
//! `CloseReason::BadFrame`. Link sessions stay plain in wire mode.
//!
//! # Clock
//!
//! The clock is a simulated tick clock. All shard threads do tick `t`, then wait
//! at a gate, then do tick `t + 1`. `Cx::now` is `t * tick_ms`. So a run with the
//! same seed gives the same events in the same order, and a run of 60 simulated
//! seconds can end in 2 real seconds. `SimConfig::realtime` makes each tick wait
//! for the wall clock.
//!
//! # One tick of one shard
//!
//! | Step | Events to the service |
//! | --- | --- |
//! | 1 | `Connected` / `ConnectFailed` for each `Action::Connect` of the last tick |
//! | 2 | `Message` for each post and job result of the last tick, in sender order |
//! | 3 | `Timer` for each timer with `at <= now` |
//! | 4 | `Packet` for each packet that a fake peer sent in the last tick |
//! | 5 | `Accepted` for each client that connects now; then the client wakes |
//!
//! After each event the simulator applies the actions of the outbox at once: a
//! `Send` calls the client script, a `Close` gives `Event::Closed` to the service
//! before the next event.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::entropy::SeqEntropy;
use contract::service::JobRunner;
use contract::{
    Action, ActionRef, Address, CloseReason, Cx, Event, Frame, LinkId, ListenerId, Millis, Origin, Outbox,
    PacketCrypt, Service, SessionId, ShardId, ShardInfo,
};

use crate::error::Error;
use crate::hist::Hist;
use crate::rss;
use crate::script::{ClientCx, ClientOps, ClientScript, LinkCx, LinkScript, PacketQueue, Rng};

/// LIFT: copies a message for `Address::AllShards`. `Service::Msg` has no `Clone` bound.
type CloneMsg<S> = fn(&<S as Service>::Msg) -> <S as Service>::Msg;

/// The first slot of the link sessions. Client slots are below it.
const LINK_SLOT_BASE: u32 = 0xFFFF_0000;

/// The parameters of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimConfig {
    /// The number of fake clients.
    pub sessions: u64,
    /// The number of shard threads.
    pub shards: u16,
    /// The length of the run, in simulated seconds.
    pub seconds: u64,
    /// The length of one tick, in simulated milliseconds.
    pub tick_ms: u64,
    /// All clients connect in this time from the start, at an equal rate.
    pub ramp_ms: u64,
    /// The seed of the service entropy and of the client random values.
    pub seed: u64,
    /// True: a tick waits for the wall clock. False: the run goes as fast as it can.
    pub realtime: bool,
    /// The size of each cross-shard queue, in messages.
    pub queue_capacity: usize,
    /// The listener id in `Event::Accepted`.
    pub listener: ListenerId,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            sessions: 100_000,
            shards: 4,
            seconds: 10,
            tick_ms: 1,
            ramp_ms: 2_000,
            seed: 1,
            realtime: false,
            queue_capacity: 65_536,
            listener: ListenerId(1),
        }
    }
}

impl SimConfig {
    fn check(&self) -> Result<(), Error> {
        if self.shards == 0 {
            return Err(Error::BadConfig("shards must not be 0"));
        }
        if self.tick_ms == 0 {
            return Err(Error::BadConfig("tick-ms must not be 0"));
        }
        if self.queue_capacity == 0 {
            return Err(Error::BadConfig("queue capacity must not be 0"));
        }
        if self.sessions / u64::from(self.shards) >= u64::from(LINK_SLOT_BASE) {
            return Err(Error::BadConfig("too many sessions for one shard"));
        }
        Ok(())
    }

    /// The number of ticks of the run.
    #[must_use]
    pub const fn ticks(&self) -> u64 {
        self.seconds.saturating_mul(1000) / if self.tick_ms == 0 { 1 } else { self.tick_ms }
    }
}

type JobFactory<S> = Arc<dyn Fn(ShardInfo) -> Box<dyn JobRunner<S>> + Send + Sync>;

/// Makes the first crypt of a new client session. The same type as `net::config::CryptFactory`.
pub type CryptFactory = Arc<dyn Fn() -> Box<dyn PacketCrypt> + Send + Sync>;

/// How to make and feed the service. This is the adapter of a core: a real core
/// needs its config here, and a script.
pub struct ServiceSpec<S: Service> {
    config: Arc<S::Config>,
    clone_msg: Option<CloneMsg<S>>,
    jobs: Option<JobFactory<S>>,
    wire: Option<CryptFactory>,
}

impl<S: Service> ServiceSpec<S> {
    /// Makes a spec. `Address::AllShards` posts and jobs are dropped (and counted)
    /// until [`ServiceSpec::with_broadcast`] and [`ServiceSpec::with_jobs`] are used.
    pub fn new(config: S::Config) -> Self {
        Self {
            config: Arc::new(config),
            clone_msg: None,
            jobs: None,
            wire: None,
        }
    }

    /// The config of the service.
    #[must_use]
    pub fn config(&self) -> &S::Config {
        &self.config
    }

    /// Starts the wire mode (see the module text). `make` gives the crypt that
    /// a new client session has before the first `Action::SetCrypt`.
    #[must_use]
    pub fn with_wire(mut self, make: impl Fn() -> Box<dyn PacketCrypt> + Send + Sync + 'static) -> Self {
        self.wire = Some(Arc::new(make));
        self
    }

    /// Makes `Address::AllShards` work. The message type must be `Clone`.
    #[must_use]
    pub fn with_broadcast(mut self) -> Self
    where
        S::Msg: Clone,
    {
        self.clone_msg = Some(<S::Msg as Clone>::clone);
        self
    }

    /// Gives a job runner to each shard. A job runs at once in the shard thread
    /// (there is no job pool). Its result comes as `Event::Message` in the next tick.
    #[must_use]
    pub fn with_jobs(
        mut self,
        make: impl Fn(ShardInfo) -> Box<dyn JobRunner<S>> + Send + Sync + 'static,
    ) -> Self {
        self.jobs = Some(Arc::new(make));
        self
    }
}

/// The kind of an event, for the counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// `Event::Start`.
    Start,
    /// `Event::Accepted`.
    Accepted,
    /// `Event::Connected`.
    Connected,
    /// `Event::ConnectFailed`.
    ConnectFailed,
    /// `Event::Packet`.
    Packet,
    /// `Event::Closed`.
    Closed,
    /// `Event::Timer`.
    Timer,
    /// `Event::Message`.
    Message,
    /// `Event::Stop`.
    Stop,
}

impl EventKind {
    /// All kinds, in index order.
    pub const ALL: [Self; 9] = [
        Self::Start,
        Self::Accepted,
        Self::Connected,
        Self::ConnectFailed,
        Self::Packet,
        Self::Closed,
        Self::Timer,
        Self::Message,
        Self::Stop,
    ];

    /// The name in the report.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Accepted => "accepted",
            Self::Connected => "connected",
            Self::ConnectFailed => "connect_failed",
            Self::Packet => "packet",
            Self::Closed => "closed",
            Self::Timer => "timer",
            Self::Message => "message",
            Self::Stop => "stop",
        }
    }

    const fn of<M>(event: &Event<'_, M>) -> Self {
        match event {
            Event::Start => Self::Start,
            Event::Accepted { .. } => Self::Accepted,
            Event::Connected { .. } => Self::Connected,
            Event::ConnectFailed { .. } => Self::ConnectFailed,
            Event::Packet { .. } => Self::Packet,
            Event::Closed { .. } => Self::Closed,
            Event::Timer { .. } => Self::Timer,
            Event::Message { .. } => Self::Message,
            Event::Stop => Self::Stop,
        }
    }
}

/// The counters of a run. One for each shard; [`Stats::merge`] adds them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// The time of `Service::handle` for each event kind, in nanoseconds.
    /// The index is the position in [`EventKind::ALL`].
    pub handle_ns: [Hist; 9],
    /// The sum of all handle times, in nanoseconds.
    pub busy_ns: u64,
    /// Packets that the service sent.
    pub sends: u64,
    /// The bytes of these packets (command id and body).
    pub send_bytes: u64,
    /// Packets that the service sent to a session that is not open.
    pub sends_to_closed: u64,
    /// Packets that the fake peers sent.
    pub peer_packets: u64,
    /// Peer packets dropped because the session closed first.
    pub peer_packets_dropped: u64,
    /// Client connects (`Event::Accepted`).
    pub accepts: u64,
    /// Sessions that the service closed.
    pub closes_by_service: u64,
    /// Sessions that the client closed.
    pub closes_by_client: u64,
    /// `Action::Post` count (one for each target shard).
    pub posts: u64,
    /// Posts that waited because a cross-shard queue was full.
    pub posts_delayed: u64,
    /// Posts that the run could not deliver (bad shard id, or the run ended first).
    pub posts_lost: u64,
    /// `Address::AllShards` posts dropped because the spec has no broadcast.
    pub broadcasts_dropped: u64,
    /// Jobs run.
    pub jobs: u64,
    /// Jobs dropped because the spec has no job runner.
    pub jobs_dropped: u64,
    /// `Action::SetTimer` count.
    pub timers_set: u64,
    /// `Action::SetCrypt` count. The crypt is used in wire mode only.
    pub set_crypts: u64,
    /// Wire mode: the time of `PacketCrypt::decrypt` (with `frame_len`) for
    /// each client frame, in nanoseconds. It is not part of `handle_ns`.
    pub decrypt_ns: Hist,
    /// Wire mode: the time of `PacketCrypt::encrypt` for each packet to a
    /// client, in nanoseconds. It is not part of `handle_ns`.
    pub encrypt_ns: Hist,
    /// Wire mode: client frames that the crypt refused. Each closes its session.
    pub bad_frames: u64,
    /// Wire mode: packets to a client that the crypt could not encrypt.
    pub encrypt_failures: u64,
    /// `Action::Connect` count.
    pub link_connects: u64,
    /// Failures that scripts counted, and script packets that were too large.
    pub script_failures: u64,
}

impl Stats {
    fn record(&mut self, kind: EventKind, ns: u64) {
        if let Some(h) = self.handle_ns.get_mut(kind as usize) {
            h.record(ns);
        }
        self.busy_ns = self.busy_ns.saturating_add(ns);
    }

    /// Adds the counters of `o`.
    pub fn merge(&mut self, o: &Self) {
        for (a, b) in self.handle_ns.iter_mut().zip(&o.handle_ns) {
            a.merge(b);
        }
        self.busy_ns += o.busy_ns;
        self.sends += o.sends;
        self.send_bytes += o.send_bytes;
        self.sends_to_closed += o.sends_to_closed;
        self.peer_packets += o.peer_packets;
        self.peer_packets_dropped += o.peer_packets_dropped;
        self.accepts += o.accepts;
        self.closes_by_service += o.closes_by_service;
        self.closes_by_client += o.closes_by_client;
        self.posts += o.posts;
        self.posts_delayed += o.posts_delayed;
        self.posts_lost += o.posts_lost;
        self.broadcasts_dropped += o.broadcasts_dropped;
        self.jobs += o.jobs;
        self.jobs_dropped += o.jobs_dropped;
        self.timers_set += o.timers_set;
        self.set_crypts += o.set_crypts;
        self.decrypt_ns.merge(&o.decrypt_ns);
        self.encrypt_ns.merge(&o.encrypt_ns);
        self.bad_frames += o.bad_frames;
        self.encrypt_failures += o.encrypt_failures;
        self.link_connects += o.link_connects;
        self.script_failures += o.script_failures;
    }

    /// The handle times of all event kinds in one histogram.
    #[must_use]
    pub fn all_events(&self) -> Hist {
        let mut all = Hist::new();
        for h in &self.handle_ns {
            all.merge(h);
        }
        all
    }
}

/// The result of a run.
#[derive(Clone, Debug)]
pub struct RunResult {
    /// The sum of the counters of all shards.
    pub stats: Stats,
    /// The wall time from the first tick to the last tick.
    pub wall: Duration,
    /// The ticks done.
    pub ticks: u64,
    /// Client sessions that are open at the end.
    pub open_sessions: u64,
    /// Open sessions for which `ClientScript::is_ready` is true at the end.
    pub ready_sessions: u64,
    /// The resident memory before the shard threads start, in bytes.
    pub rss_before: Option<u64>,
    /// The resident memory after the last tick, with all sessions alive, in bytes.
    pub rss_after: Option<u64>,
    /// The size of the simulator record of one client (the script state
    /// included, heap data of the state not included), in bytes.
    pub sim_client_bytes: u64,
}

/// The tick gate: each thread waits here until all threads have come.
///
/// LIFT: `std::sync::Barrier` cannot be stopped. With it, a panic in one shard
/// would make all other shards wait for ever. This gate has an abort.
struct Gate {
    state: Mutex<GateState>,
    cv: Condvar,
    parties: usize,
}

struct GateState {
    waiting: usize,
    round: u64,
    aborted: bool,
}

impl Gate {
    const fn new(parties: usize) -> Self {
        Self {
            state: Mutex::new(GateState {
                waiting: 0,
                round: 0,
                aborted: false,
            }),
            cv: Condvar::new(),
            parties,
        }
    }

    /// Waits for all parties. Returns false when the run is aborted.
    fn wait(&self) -> bool {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.aborted {
            return false;
        }
        s.waiting += 1;
        if s.waiting == self.parties {
            s.waiting = 0;
            s.round += 1;
            self.cv.notify_all();
            return true;
        }
        let round = s.round;
        while s.round == round && !s.aborted {
            s = self.cv.wait(s).unwrap_or_else(PoisonError::into_inner);
        }
        !s.aborted
    }

    fn abort(&self) {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).aborted = true;
        self.cv.notify_all();
    }
}

/// Aborts the gate when its thread ends with a panic.
struct AbortOnPanic(Arc<Gate>);

impl Drop for AbortOnPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.abort();
        }
    }
}

/// A message between shards, with the tick of the send.
struct Envelope<M> {
    tick: u64,
    from: Origin,
    msg: M,
}

/// The order of messages in one tick: by sender. This makes the run repeatable.
const fn origin_rank(from: Origin) -> u32 {
    match from {
        Origin::Shard(id) => id.0 as u32,
        Origin::Job => 0x1_0000,
        Origin::Host => 0x1_0001,
    }
}

struct Client<St> {
    generation: u16,
    open: bool,
    state: St,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum DueKind {
    Connect,
    Wake,
}

/// (time, sequence, slot, generation, kind). The sequence keeps the push order for equal times.
type Due = Reverse<(u64, u64, u32, u16, DueKind)>;

/// All state of a shard but the service and its outbox. The outbox drain
/// borrows the outbox, so the rest must be a separate struct.
struct World<S: Service, C: ClientScript, L: LinkScript> {
    info: ShardInfo,
    tick_ms: u64,
    shards: u64,
    listener: ListenerId,
    tick: u64,
    now: Millis,
    seq: u64,
    script: Arc<C>,
    links: Arc<L>,
    clients: Vec<Client<C::State>>,
    agenda: BinaryHeap<Due>,
    next: PacketQueue,
    ops: ClientOps,
    rng: Rng,
    closed: VecDeque<(SessionId, CloseReason)>,
    timers: BinaryHeap<Reverse<(u64, u64, u64)>>,
    timer_live: HashMap<u64, u64>,
    link_events: Vec<(LinkId, bool)>,
    links_open: Vec<(SessionId, LinkId)>,
    links_seen: Vec<LinkId>,
    peers: Vec<Option<SyncSender<Envelope<S::Msg>>>>,
    backlog: Vec<VecDeque<Envelope<S::Msg>>>,
    local: Vec<Envelope<S::Msg>>,
    clone_msg: Option<CloneMsg<S>>,
    jobs: Option<Box<dyn JobRunner<S>>>,
    stop: Arc<AtomicBool>,
    stats: Stats,
    /// Wire mode: makes the first crypt of a client session.
    wire: Option<CryptFactory>,
    /// Wire mode: the crypt of each open client session. The index is the slot.
    crypts: Vec<Option<Box<dyn PacketCrypt>>>,
    /// Wire mode: the scratch buffer for `PacketCrypt::decrypt`.
    scratch: Vec<u8>,
    /// Wire mode: the wire frame of the packet in work.
    wire_buf: Vec<u8>,
}

fn elapsed_ns(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

impl<S: Service, C: ClientScript, L: LinkScript> World<S, C, L> {
    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    fn client_session(&self, slot: u32) -> Option<SessionId> {
        let c = self.clients.get(slot as usize)?;
        SessionId::new(self.info.id, slot, c.generation)
    }

    fn open_client(&self, session: SessionId) -> Option<u32> {
        let slot = session.slot();
        let c = self.clients.get(slot as usize)?;
        (c.open && c.generation == session.generation() && session.shard() == self.info.id).then_some(slot)
    }

    fn open_link(&self, session: SessionId) -> Option<LinkId> {
        self.links_open
            .iter()
            .find(|(s, _)| *s == session)
            .map(|(_, l)| *l)
    }

    /// Calls the script for one client and applies its orders.
    fn call_client(&mut self, slot: u32, f: impl FnOnce(&C, &mut C::State, &mut ClientCx<'_>)) {
        let Some(session) = self.client_session(slot) else {
            return;
        };
        let Some(client) = self.clients.get_mut(slot as usize) else {
            return;
        };
        let mut ops = std::mem::take(&mut self.ops);
        {
            let mut cx = ClientCx {
                now: self.now,
                index: u64::from(slot) * self.shards + u64::from(self.info.id.0),
                session,
                rng: &mut self.rng,
                queue: &mut self.next,
                ops: &mut ops,
            };
            f(&self.script, &mut client.state, &mut cx);
        }
        self.stats.peer_packets += ops.sent;
        self.stats.script_failures += ops.failures;
        for delay in ops.wakes.drain(..) {
            self.seq += 1;
            let at = self.now.0 + delay.max(self.tick_ms);
            self.agenda
                .push(Reverse((at, self.seq, slot, client.generation, DueKind::Wake)));
        }
        if ops.close && client.open {
            client.open = false;
            if let Some(crypt) = self.crypts.get_mut(slot as usize) {
                *crypt = None;
            }
            self.closed.push_back((session, CloseReason::Remote));
            self.stats.closes_by_client += 1;
        }
        if let Some(delay) = ops.reconnect_in.take()
            && !client.open
        {
            self.seq += 1;
            let at = self.now.0 + delay.max(self.tick_ms);
            self.agenda
                .push(Reverse((at, self.seq, slot, client.generation, DueKind::Connect)));
        }
        ops.close = false;
        ops.sent = 0;
        ops.failures = 0;
        self.ops = ops;
    }

    /// Applies one action of the service.
    fn apply(&mut self, action: ActionRef<'_, S::Msg, S::Job>) {
        match action {
            ActionRef::Send { session, frame } => self.on_send(session, frame),
            ActionRef::Other(action) => match action {
                // `drain_with` gives each send as `ActionRef::Send`.
                Action::Send { .. } => {}
                Action::Close { session, .. } => self.on_close(session),
                Action::SetCrypt { session, crypt } => {
                    self.stats.set_crypts += 1;
                    if let Some(slot) = self.open_client(session)
                        && let Some(place) = self.crypts.get_mut(slot as usize)
                    {
                        *place = Some(crypt);
                    }
                }
                Action::SendRaw { session, wire } => {
                    if self.wire.is_some()
                        && let Some(slot) = self.open_client(session)
                    {
                        self.call_client(slot, |script, state, cx| script.on_wire(state, cx, &wire));
                    }
                }
                Action::Connect { link } => {
                    self.stats.link_connects += 1;
                    let up = self.links.connect(link);
                    self.link_events.push((link, up));
                }
                Action::SetTimer { token, at } => {
                    self.stats.timers_set += 1;
                    let seq = self.next_seq();
                    self.timer_live.insert(token.0, seq);
                    self.timers.push(Reverse((at.0, seq, token.0)));
                }
                Action::CancelTimer { token } => {
                    self.timer_live.remove(&token.0);
                }
                Action::Post { to, msg } => self.on_post(to, msg),
                Action::Job { job } => match &mut self.jobs {
                    Some(runner) => {
                        self.stats.jobs += 1;
                        if let Some(msg) = runner.run(job) {
                            self.local.push(Envelope {
                                tick: self.tick,
                                from: Origin::Job,
                                msg,
                            });
                        }
                    }
                    None => self.stats.jobs_dropped += 1,
                },
                // The simulator has no listen socket and no reconnect, so
                // these actions change nothing here.
                Action::CloseListener { .. } | Action::StopReconnect { .. } => {}
                Action::Shutdown => self.stop.store(true, Ordering::Release),
            },
        }
    }

    fn on_send(&mut self, session: SessionId, plain: &[u8]) {
        self.stats.sends += 1;
        self.stats.send_bytes += plain.len() as u64;
        let Some(frame) = Frame::parse(plain) else {
            self.stats.script_failures += 1;
            return;
        };
        if let Some(slot) = self.open_client(session) {
            if self.wire.is_some() {
                self.send_wire(slot, plain);
            } else {
                self.call_client(slot, |script, state, cx| {
                    script.on_reply(state, cx, frame.cmd, frame.body)
                });
            }
        } else if let Some(link) = self.open_link(session) {
            let before = self.next.items.len();
            let mut cx = LinkCx {
                now: self.now,
                session,
                queue: &mut self.next,
                failures: &mut self.stats.script_failures,
            };
            self.links.on_packet(link, &mut cx, frame.cmd, frame.body);
            self.stats.peer_packets += (self.next.items.len() - before) as u64;
        } else {
            self.stats.sends_to_closed += 1;
        }
    }

    /// Wire mode: encrypts one plain frame for a client and gives the wire frame to the script.
    fn send_wire(&mut self, slot: u32, plain: &[u8]) {
        let mut wire = std::mem::take(&mut self.wire_buf);
        wire.clear();
        let start = Instant::now();
        let ok = self
            .crypts
            .get_mut(slot as usize)
            .and_then(Option::as_mut)
            .is_some_and(|crypt| crypt.encrypt(plain, &mut wire).is_ok());
        self.stats.encrypt_ns.record(elapsed_ns(start));
        if ok {
            self.call_client(slot, |script, state, cx| script.on_wire(state, cx, &wire));
        } else {
            self.stats.encrypt_failures += 1;
        }
        self.wire_buf = wire;
    }

    /// Wire mode: decrypts one client frame into `plain`. Gives false for a
    /// frame that the crypt refuses.
    fn open_wire(&mut self, slot: u32, wire: &mut [u8], plain: &mut Vec<u8>) -> bool {
        plain.clear();
        let Some(crypt) = self.crypts.get_mut(slot as usize).and_then(Option::as_mut) else {
            return false;
        };
        let start = Instant::now();
        // The simulator has no byte stream: one queue item is one frame.
        let ok = matches!(crypt.frame_len(wire), Ok(Some(n)) if n == wire.len())
            && crypt.decrypt(wire, &mut self.scratch).is_ok_and(|p| {
                plain.extend_from_slice(p);
                true
            });
        self.stats.decrypt_ns.record(elapsed_ns(start));
        ok
    }

    /// Closes a client session for a reason that is not an order of the
    /// service (`net` does this for a bad frame).
    fn drop_client(&mut self, session: SessionId, reason: CloseReason) {
        let Some(slot) = self.open_client(session) else {
            return;
        };
        self.forget_client(slot);
        self.call_client(slot, |script, state, cx| script.on_closed(state, cx, reason));
        self.closed.push_back((session, reason));
    }

    /// Marks the client as closed and drops its crypt.
    fn forget_client(&mut self, slot: u32) {
        if let Some(c) = self.clients.get_mut(slot as usize) {
            c.open = false;
        }
        if let Some(crypt) = self.crypts.get_mut(slot as usize) {
            *crypt = None;
        }
    }

    fn on_close(&mut self, session: SessionId) {
        if let Some(slot) = self.open_client(session) {
            self.forget_client(slot);
            self.stats.closes_by_service += 1;
            self.call_client(slot, |script, state, cx| {
                script.on_closed(state, cx, CloseReason::Local)
            });
            self.closed.push_back((session, CloseReason::Local));
        } else if self.open_link(session).is_some() {
            self.links_open.retain(|(s, _)| *s != session);
            self.closed.push_back((session, CloseReason::Local));
        }
    }

    fn on_post(&mut self, to: Address, msg: S::Msg) {
        let from = Origin::Shard(self.info.id);
        match to {
            Address::Shard(id) => self.send_to(id, from, msg),
            Address::SessionOwner(session) => self.send_to(session.shard(), from, msg),
            Address::AllShards => match self.clone_msg {
                Some(clone) => {
                    for id in 1..self.info.count {
                        self.send_to(ShardId(id), from, clone(&msg));
                    }
                    self.send_to(ShardId(0), from, msg);
                }
                None => self.stats.broadcasts_dropped += 1,
            },
        }
    }

    fn send_to(&mut self, to: ShardId, from: Origin, msg: S::Msg) {
        self.stats.posts += 1;
        let env = Envelope {
            tick: self.tick,
            from,
            msg,
        };
        if to == self.info.id {
            self.local.push(env);
            return;
        }
        let index = usize::from(to.0);
        let (Some(Some(tx)), Some(backlog)) = (self.peers.get(index), self.backlog.get_mut(index)) else {
            self.stats.posts_lost += 1;
            return;
        };
        if !backlog.is_empty() {
            // Keep the order: older posts to this shard wait already.
            self.stats.posts_delayed += 1;
            backlog.push_back(env);
            return;
        }
        match tx.try_send(env) {
            Ok(()) => {}
            Err(TrySendError::Full(env)) => {
                self.stats.posts_delayed += 1;
                backlog.push_back(env);
            }
            Err(TrySendError::Disconnected(_)) => self.stats.posts_lost += 1,
        }
    }

    /// Sends the posts that waited for a full queue.
    fn flush_backlog(&mut self) {
        for (tx, backlog) in self.peers.iter().zip(&mut self.backlog) {
            let Some(tx) = tx else { continue };
            while let Some(env) = backlog.pop_front() {
                match tx.try_send(env) {
                    Ok(()) => {}
                    Err(TrySendError::Full(env)) => {
                        backlog.push_front(env);
                        break;
                    }
                    Err(TrySendError::Disconnected(_)) => self.stats.posts_lost += 1,
                }
            }
        }
    }

    /// Takes the next timer that is due and still set.
    fn pop_due_timer(&mut self) -> Option<u64> {
        while let Some(Reverse((at, seq, token))) = self.timers.peek().copied() {
            if at > self.now.0 {
                return None;
            }
            self.timers.pop();
            if self.timer_live.get(&token) == Some(&seq) {
                self.timer_live.remove(&token);
                return Some(token);
            }
        }
        None
    }

    fn pop_due_client(&mut self) -> Option<(u32, u16, DueKind)> {
        let Reverse((at, _, slot, generation, kind)) = self.agenda.peek().copied()?;
        if at > self.now.0 {
            return None;
        }
        self.agenda.pop();
        Some((slot, generation, kind))
    }
}

struct Shard<S: Service, C: ClientScript, L: LinkScript> {
    service: S,
    out: Outbox<S::Msg, S::Job>,
    entropy: SeqEntropy,
    rx: Receiver<Envelope<S::Msg>>,
    /// Messages that came early: their sender is one tick ahead.
    early: Vec<Envelope<S::Msg>>,
    inbox: Vec<Envelope<S::Msg>>,
    cur: PacketQueue,
    /// Wire mode: the plain frame of the client packet in work.
    plain: Vec<u8>,
    world: World<S, C, L>,
}

impl<S: Service, C: ClientScript, L: LinkScript> Shard<S, C, L> {
    /// Gives one event to the service, and then each `Closed` event that it caused.
    fn dispatch(&mut self, event: Event<'_, S::Msg>) {
        self.handle(event);
        while let Some((session, reason)) = self.world.closed.pop_front() {
            self.handle(Event::Closed { session, reason });
        }
    }

    fn handle(&mut self, event: Event<'_, S::Msg>) {
        let kind = EventKind::of(&event);
        let mut cx = Cx {
            now: self.world.now,
            wall: contract::UnixTime::after(contract::UnixTime::TEST_START, self.world.now),
            shard: self.world.info,
            entropy: &mut self.entropy,
            out: &mut self.out,
        };
        let start = Instant::now();
        self.service.handle(&mut cx, event);
        self.world.stats.record(kind, elapsed_ns(start));
        let world = &mut self.world;
        self.out.drain_with(|action| world.apply(action));
    }

    fn tick(&mut self, tick: u64) {
        self.world.tick = tick;
        self.world.now = Millis(tick.saturating_mul(self.world.tick_ms));

        // Step 1: link results.
        for (link, up) in std::mem::take(&mut self.world.link_events) {
            let session = SessionId::new(self.world.info.id, LINK_SLOT_BASE + u32::from(link.0), 1);
            match session {
                Some(session) if up => {
                    let first = !self.world.links_seen.contains(&link);
                    if first {
                        self.world.links_seen.push(link);
                    }
                    self.world.links_open.retain(|(s, _)| *s != session);
                    self.world.links_open.push((session, link));
                    self.dispatch(Event::Connected { session, link, first });
                }
                _ => self.dispatch(Event::ConnectFailed { link }),
            }
        }

        // Step 2: messages of older ticks, in sender order.
        self.world.flush_backlog();
        let mut inbox = std::mem::take(&mut self.inbox);
        inbox.append(&mut self.early);
        inbox.append(&mut self.world.local);
        while let Ok(env) = self.rx.try_recv() {
            if env.tick < tick {
                inbox.push(env);
            } else {
                self.early.push(env);
            }
        }
        inbox.sort_by_key(|env| origin_rank(env.from));
        for env in inbox.drain(..) {
            self.dispatch(Event::Message {
                from: env.from,
                msg: env.msg,
            });
        }
        self.inbox = inbox;

        // Step 3: timers.
        while let Some(token) = self.world.pop_due_timer() {
            self.dispatch(Event::Timer {
                token: contract::TimerToken(token),
            });
        }

        // Step 4: the packets that the peers sent in the last tick.
        let mut cur = std::mem::take(&mut self.cur);
        std::mem::swap(&mut cur, &mut self.world.next);
        let mut plain = std::mem::take(&mut self.plain);
        for i in 0..cur.items.len() {
            let Some(&(session, cmd, start, len)) = cur.items.get(i) else {
                break;
            };
            let client = self.world.open_client(session);
            match (cmd, client) {
                (Some(cmd), _) if client.is_some() || self.world.open_link(session).is_some() => {
                    let body = cur.body(start, len);
                    self.dispatch(Event::Packet {
                        session,
                        frame: Frame { cmd, body },
                    });
                }
                (None, Some(slot)) => {
                    let wire = cur.arena.get_mut(start..start + len).unwrap_or(&mut []);
                    let frame = if self.world.open_wire(slot, wire, &mut plain) {
                        Frame::parse(&plain)
                    } else {
                        None
                    };
                    if let Some(frame) = frame {
                        self.dispatch(Event::Packet { session, frame });
                    } else {
                        self.world.stats.bad_frames += 1;
                        self.world.drop_client(session, CloseReason::BadFrame);
                        self.flush_closed();
                    }
                }
                _ => self.world.stats.peer_packets_dropped += 1,
            }
        }
        self.plain = plain;
        cur.clear();
        self.cur = cur;

        // Step 5: clients that connect or wake now.
        while let Some((slot, generation, kind)) = self.world.pop_due_client() {
            match kind {
                DueKind::Connect => self.connect_client(slot),
                DueKind::Wake => {
                    let live = self
                        .world
                        .clients
                        .get(slot as usize)
                        .is_some_and(|c| c.open && c.generation == generation);
                    if live {
                        self.world
                            .call_client(slot, |script, state, cx| script.on_wake(state, cx));
                        self.flush_closed();
                    }
                }
            }
        }
    }

    fn flush_closed(&mut self) {
        while let Some((session, reason)) = self.world.closed.pop_front() {
            self.handle(Event::Closed { session, reason });
        }
    }

    fn connect_client(&mut self, slot: u32) {
        let Some(client) = self.world.clients.get_mut(slot as usize) else {
            return;
        };
        if client.open {
            return;
        }
        client.generation = match client.generation.wrapping_add(1) {
            0 => 1,
            g => g,
        };
        client.open = true;
        client.state = C::State::default();
        if let (Some(make), Some(crypt)) = (&self.world.wire, self.world.crypts.get_mut(slot as usize)) {
            *crypt = Some(make());
        }
        let Some(session) = self.world.client_session(slot) else {
            return;
        };
        self.world.stats.accepts += 1;
        // A different address for each client: 10.x.y.z.
        let [_, b, c, d] = slot.to_be_bytes();
        let peer = SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(10, b, c, d)),
            40_000 + self.world.info.id.0 % 20_000,
        );
        self.dispatch(Event::Accepted {
            session,
            listener: self.world.listener,
            peer,
        });
        // The service can refuse the session in `Accepted`.
        if self.world.open_client(session).is_some() {
            self.world
                .call_client(slot, |script, state, cx| script.on_open(state, cx));
            self.flush_closed();
        }
    }
}

/// What a shard thread gives back.
struct Outcome {
    stats: Stats,
    wall: Duration,
    ticks: u64,
    open: u64,
    ready: u64,
    rss_after: Option<u64>,
    aborted: bool,
}

/// What a shard thread gets.
struct Setup<S: Service, C: ClientScript, L: LinkScript> {
    info: ShardInfo,
    cfg: SimConfig,
    config: Arc<S::Config>,
    clone_msg: Option<CloneMsg<S>>,
    jobs: Option<JobFactory<S>>,
    wire: Option<CryptFactory>,
    script: Arc<C>,
    links: Arc<L>,
    rx: Receiver<Envelope<S::Msg>>,
    peers: Vec<Option<SyncSender<Envelope<S::Msg>>>>,
    gate: Arc<Gate>,
    stop: Arc<AtomicBool>,
}

fn shard_main<S: Service, C: ClientScript, L: LinkScript>(setup: Setup<S, C, L>) -> Outcome {
    let Setup {
        info,
        cfg,
        config,
        clone_msg,
        jobs,
        wire,
        script,
        links,
        rx,
        peers,
        gate,
        stop,
    } = setup;
    let _guard = AbortOnPanic(Arc::clone(&gate));
    let shards = u64::from(info.count);
    let me = u64::from(info.id.0);
    // Client `index` lives on shard `index % shards`, in slot `index / shards`.
    let count = cfg.sessions / shards + u64::from(me < cfg.sessions % shards);
    let mut clients = Vec::new();
    let mut agenda = BinaryHeap::new();
    for slot in 0..u32::try_from(count).unwrap_or(0) {
        clients.push(Client {
            generation: 0,
            open: false,
            state: C::State::default(),
        });
        let index = u64::from(slot) * shards + me;
        let at = (cfg.ramp_ms.saturating_mul(index) / cfg.sessions.max(1)).max(cfg.tick_ms);
        agenda.push(Reverse((at, u64::from(slot), slot, 0, DueKind::Connect)));
    }
    let world = World::<S, C, L> {
        info,
        tick_ms: cfg.tick_ms,
        shards,
        listener: cfg.listener,
        tick: 0,
        now: Millis(0),
        seq: count,
        script,
        links,
        clients,
        agenda,
        next: PacketQueue::default(),
        ops: ClientOps::default(),
        rng: Rng::new(cfg.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(me + 1)),
        closed: VecDeque::new(),
        timers: BinaryHeap::new(),
        timer_live: HashMap::new(),
        link_events: Vec::new(),
        links_open: Vec::new(),
        links_seen: Vec::new(),
        backlog: peers.iter().map(|_| VecDeque::new()).collect(),
        peers,
        local: Vec::new(),
        clone_msg,
        jobs: jobs.map(|make| make(info)),
        stop: Arc::clone(&stop),
        stats: Stats::default(),
        crypts: if wire.is_some() {
            (0..count).map(|_| None).collect()
        } else {
            Vec::new()
        },
        wire,
        scratch: Vec::new(),
        wire_buf: Vec::new(),
    };
    let mut shard = Shard {
        service: S::new(&config, info),
        out: Outbox::new(),
        entropy: SeqEntropy(cfg.seed.wrapping_add(me)),
        rx,
        early: Vec::new(),
        inbox: Vec::new(),
        cur: PacketQueue::default(),
        plain: Vec::new(),
        world,
    };

    let mut outcome = Outcome {
        stats: Stats::default(),
        wall: Duration::ZERO,
        ticks: 0,
        open: 0,
        ready: 0,
        rss_after: None,
        aborted: true,
    };
    shard.dispatch(Event::Start);
    if !gate.wait() {
        return outcome;
    }
    let start = Instant::now();
    for tick in 1..=cfg.ticks() {
        if cfg.realtime {
            let due = Duration::from_millis(tick.saturating_mul(cfg.tick_ms));
            if let Some(wait) = due.checked_sub(start.elapsed()) {
                std::thread::sleep(wait);
            }
        }
        shard.tick(tick);
        outcome.ticks = tick;
        if !gate.wait() {
            return outcome;
        }
        // All shards see the same value here: a store comes before the gate.
        if stop.load(Ordering::Acquire) {
            break;
        }
    }
    outcome.wall = start.elapsed();
    // All shards are idle between these two gates, and all sessions are alive.
    // Shard 0 reads the memory of the process here.
    if info.id.0 == 0 {
        outcome.rss_after = rss::resident_bytes();
    }
    if !gate.wait() {
        return outcome;
    }
    shard.dispatch(Event::Stop);
    let world = &mut shard.world;
    world.stats.posts_lost += world.backlog.iter().map(|b| b.len() as u64).sum::<u64>();
    for c in &world.clients {
        if c.open {
            outcome.open += 1;
            outcome.ready += u64::from(world.script.is_ready(&c.state));
        }
    }
    outcome.stats = std::mem::take(&mut world.stats);
    outcome.aborted = false;
    outcome
}

/// Runs the load: `cfg.sessions` fake clients with `script` against one `S` in each shard.
pub fn run<S, C, L>(spec: &ServiceSpec<S>, script: C, links: L, cfg: &SimConfig) -> Result<RunResult, Error>
where
    S: Service,
    C: ClientScript,
    L: LinkScript,
{
    cfg.check()?;
    let rss_before = rss::resident_bytes();
    let (script, links) = (Arc::new(script), Arc::new(links));
    let gate = Arc::new(Gate::new(usize::from(cfg.shards)));
    let stop = Arc::new(AtomicBool::new(false));
    let (txs, rxs): (Vec<_>, Vec<_>) = (0..cfg.shards)
        .map(|_| sync_channel::<Envelope<S::Msg>>(cfg.queue_capacity))
        .unzip();

    let mut handles = Vec::new();
    for (id, rx) in (0..cfg.shards).zip(rxs) {
        let setup = Setup::<S, C, L> {
            info: ShardInfo {
                id: ShardId(id),
                count: cfg.shards,
            },
            cfg: cfg.clone(),
            config: Arc::clone(&spec.config),
            clone_msg: spec.clone_msg,
            jobs: spec.jobs.clone(),
            wire: spec.wire.clone(),
            script: Arc::clone(&script),
            links: Arc::clone(&links),
            rx,
            peers: (0..cfg.shards)
                .zip(&txs)
                .map(|(to, tx)| (to != id).then(|| tx.clone()))
                .collect(),
            gate: Arc::clone(&gate),
            stop: Arc::clone(&stop),
        };
        let spawned = std::thread::Builder::new()
            .name(format!("shard-{id}"))
            .spawn(move || shard_main(setup));
        match spawned {
            Ok(handle) => handles.push(handle),
            Err(e) => {
                gate.abort();
                return Err(Error::Spawn(e));
            }
        }
    }
    drop(txs);

    let mut result = RunResult {
        stats: Stats::default(),
        wall: Duration::ZERO,
        ticks: 0,
        open_sessions: 0,
        ready_sessions: 0,
        rss_before,
        rss_after: None,
        sim_client_bytes: size_of::<Client<C::State>>() as u64,
    };
    let mut failed = None;
    for (id, handle) in (0..cfg.shards).zip(handles) {
        match handle.join() {
            Ok(outcome) if !outcome.aborted => {
                result.stats.merge(&outcome.stats);
                result.wall = result.wall.max(outcome.wall);
                result.ticks = result.ticks.max(outcome.ticks);
                result.open_sessions += outcome.open;
                result.ready_sessions += outcome.ready;
                result.rss_after = result.rss_after.or(outcome.rss_after);
            }
            Ok(_) => {}
            Err(_) => failed = failed.or(Some(id)),
        }
    }
    match failed {
        Some(id) => Err(Error::ShardPanic(id)),
        None => Ok(result),
    }
}
