//! Runs the runtime with a test stack over real localhost sockets.
//!
//! The test thread controls the stack with host messages ([`Msg`]) and sees
//! what the stack got as events ([`Ev`]).

// Test code: a failed step must stop the test, and the casts are on small test values.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation
)]
#![allow(missing_docs)]

use contract::stack::{IoAction, IoCx, Stack};
use contract::{
    Address, CloseMode, CloseReason, LinkId, ListenerId, Origin, SessionId, ShardId, ShardInfo, TimerToken,
};
use crossbeam_channel::{Receiver, Sender, unbounded};
use runtime::{
    AcceptMode, Error, JobConfig, LinkConfig, ListenerConfig, PostError, RunReport, RuntimeConfig,
    RuntimeHandle,
};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(20);
const LISTENER: ListenerId = ListenerId(7);

/// A host command, a cross-shard note, or a job result.
#[derive(Clone, Debug)]
enum Msg {
    /// Set timer `token` at now + `delay`.
    SetTimer(u64, u64),
    CancelTimer(u64),
    /// Post `Note(n)` to an address.
    Post(Address, u32),
    /// Post `Note(0..n)` to an address in one call.
    Burst(Address, u32),
    Note(u32),
    /// Start jobs `0..n`.
    Jobs(u64),
    JobDone(u64),
    /// Write `count` chunks of `chunk` bytes to each accepted session.
    Flood {
        chunk: usize,
        count: usize,
    },
    /// Write `bytes` bytes to each accepted session, then close it.
    SendAndClose {
        bytes: usize,
        mode: CloseMode,
    },
    /// Refuse the next accepts.
    Refuse,
    Connect(u16),
    CloseListener,
    StopReconnect(u16),
    Shutdown,
}

#[derive(Clone, Debug, PartialEq)]
enum Ev {
    Accepted(ShardId, SessionId),
    Connected(ShardId, LinkId, SessionId),
    ConnectFailed(LinkId),
    LinkData(Vec<u8>),
    Closed(SessionId, CloseReason),
    TimerSet(u64, u64),
    Timer(u64, u64),
    Note(ShardId, Origin, u32),
    JobDone(ShardId, u64),
    Stopped(ShardId),
}

struct TestStack {
    events: Sender<Ev>,
    next_slot: u32,
    accepted: Vec<SessionId>,
    links: Vec<SessionId>,
    refuse: bool,
    ticks: u64,
}

type Io<'a, 'b> = &'a mut IoCx<'b, Msg, u64>;

impl TestStack {
    fn new(events: Sender<Ev>) -> Self {
        Self {
            events,
            next_slot: 0,
            accepted: Vec::new(),
            links: Vec::new(),
            refuse: false,
            ticks: 0,
        }
    }

    fn ev(&self, ev: Ev) {
        // The test can be done already.
        let _ = self.events.send(ev);
    }

    fn session(&mut self, shard: ShardId) -> Option<SessionId> {
        self.next_slot += 1;
        SessionId::new(shard, self.next_slot, 1)
    }

    fn write(io: Io<'_, '_>, session: SessionId, data: &[u8]) {
        let fill = |arena: &mut Vec<u8>| -> Result<(), ()> {
            arena.extend_from_slice(data);
            Ok(())
        };
        io.out.write_with(session, fill).unwrap();
    }
}

impl Stack for TestStack {
    type Msg = Msg;
    type Job = u64;

    fn start(&mut self, _io: Io<'_, '_>) {}

    fn accept(&mut self, io: Io<'_, '_>, listener: ListenerId, _peer: SocketAddr) -> Option<SessionId> {
        assert_eq!(listener, LISTENER);
        if self.refuse {
            return None;
        }
        let session = self.session(io.shard.id)?;
        self.accepted.push(session);
        self.ev(Ev::Accepted(io.shard.id, session));
        Some(session)
    }

    fn connected(&mut self, io: Io<'_, '_>, link: LinkId, _peer: SocketAddr) -> Option<SessionId> {
        let session = self.session(io.shard.id)?;
        self.links.push(session);
        Self::write(io, session, b"hello");
        self.ev(Ev::Connected(io.shard.id, link, session));
        Some(session)
    }

    fn connect_failed(&mut self, _io: Io<'_, '_>, link: LinkId) {
        self.ev(Ev::ConnectFailed(link));
    }

    fn received(&mut self, io: Io<'_, '_>, session: SessionId, data: &[u8]) {
        if self.links.contains(&session) {
            self.ev(Ev::LinkData(data.to_vec()));
        } else {
            // Echo.
            Self::write(io, session, data);
        }
    }

    fn closed(&mut self, _io: Io<'_, '_>, session: SessionId, reason: CloseReason) {
        self.accepted.retain(|s| *s != session);
        self.links.retain(|s| *s != session);
        self.ev(Ev::Closed(session, reason));
    }

    fn timer(&mut self, io: Io<'_, '_>, token: TimerToken) {
        self.ev(Ev::Timer(token.0, io.now.0));
    }

    fn message(&mut self, io: Io<'_, '_>, from: Origin, msg: Msg) {
        match msg {
            Msg::SetTimer(token, delay) => {
                io.out.actions.push(IoAction::SetTimer {
                    token: TimerToken(token),
                    at: io.now + delay,
                });
                self.ev(Ev::TimerSet(token, io.now.0));
            }
            Msg::CancelTimer(token) => io.out.actions.push(IoAction::CancelTimer {
                token: TimerToken(token),
            }),
            Msg::Post(to, n) => io.out.actions.push(IoAction::Post {
                to,
                msg: Msg::Note(n),
            }),
            Msg::Burst(to, n) => {
                for i in 0..n {
                    io.out.actions.push(IoAction::Post {
                        to,
                        msg: Msg::Note(i),
                    });
                }
            }
            Msg::Note(n) => self.ev(Ev::Note(io.shard.id, from, n)),
            Msg::Jobs(n) => {
                for job in 0..n {
                    io.out.actions.push(IoAction::Job { job });
                }
            }
            Msg::JobDone(n) => {
                assert_eq!(from, Origin::Job);
                self.ev(Ev::JobDone(io.shard.id, n));
            }
            Msg::Flood { chunk, count } => {
                let data = vec![0x5A; chunk];
                for session in self.accepted.clone() {
                    for _ in 0..count {
                        Self::write(io, session, &data);
                    }
                }
            }
            Msg::SendAndClose { bytes, mode } => {
                let data = vec![0xA5; bytes];
                for session in self.accepted.clone() {
                    Self::write(io, session, &data);
                    io.out.actions.push(IoAction::Close { session, mode });
                }
            }
            Msg::Refuse => self.refuse = true,
            Msg::Connect(link) => io.out.actions.push(IoAction::Connect { link: LinkId(link) }),
            Msg::CloseListener => io
                .out
                .actions
                .push(IoAction::CloseListener { listener: LISTENER }),
            Msg::StopReconnect(link) => io
                .out
                .actions
                .push(IoAction::StopReconnect { link: LinkId(link) }),
            Msg::Shutdown => io.out.actions.push(IoAction::Shutdown),
        }
    }

    fn tick(&mut self, _io: Io<'_, '_>) {
        self.ticks += 1;
    }

    fn stop(&mut self, io: Io<'_, '_>) {
        assert!(self.ticks > 0 || io.now.0 < 1000, "no tick in one second");
        for session in self.accepted.clone() {
            Self::write(io, session, b"bye");
        }
        self.ev(Ev::Stopped(io.shard.id));
    }
}

/// A runtime that runs on its own thread.
struct Rt {
    handle: RuntimeHandle<Msg>,
    events: Receiver<Ev>,
    seen: Vec<Ev>,
    thread: Option<JoinHandle<Result<RunReport, Error>>>,
}

fn config(shards: u16) -> RuntimeConfig {
    RuntimeConfig {
        shards,
        tick_ms: 10,
        pin_threads: false,
        listeners: vec![listener("127.0.0.1:0".parse().unwrap(), 1 << 20)],
        ..RuntimeConfig::default()
    }
}

fn listener(addr: SocketAddr, send_queue_limit: usize) -> ListenerConfig {
    ListenerConfig {
        id: LISTENER.0,
        addr,
        backlog: 128,
        send_queue_limit,
    }
}

impl Rt {
    fn start(config: RuntimeConfig) -> Self {
        let handle = RuntimeHandle::new();
        let (tx, events) = unbounded();
        let run_handle = handle.clone();
        let thread = std::thread::spawn(move || {
            let make_stack = |_info: ShardInfo| TestStack::new(tx.clone());
            let make_runner = |_thread| {
                |job: u64| {
                    std::thread::sleep(Duration::from_micros(200));
                    Some(Msg::JobDone(job))
                }
            };
            runtime::run(&config, make_stack, make_runner, &run_handle)
        });
        assert!(handle.wait_ready(WAIT), "the runtime did not start");
        Self {
            handle,
            events,
            seen: Vec::new(),
            thread: Some(thread),
        }
    }

    fn addr(&self) -> SocketAddr {
        self.handle.listener_addr(LISTENER).unwrap()
    }

    fn client(&self) -> TcpStream {
        let stream = TcpStream::connect(self.addr()).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        stream.set_write_timeout(Some(WAIT)).unwrap();
        stream
    }

    fn post(&self, shard: u16, msg: Msg) {
        self.handle.post(ShardId(shard), msg).unwrap();
    }

    /// Waits for the first event that `pick` takes. Other events stay for later calls.
    fn wait<T>(&mut self, mut pick: impl FnMut(&Ev) -> Option<T>) -> T {
        let deadline = Instant::now() + WAIT;
        let mut index = 0;
        loop {
            while let Some(ev) = self.seen.get(index) {
                if let Some(found) = pick(ev) {
                    self.seen.remove(index);
                    return found;
                }
                index += 1;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(ev) => self.seen.push(ev),
                Err(_) => panic!("no such event; seen: {:?}", self.seen),
            }
        }
    }

    fn wait_for(&mut self, want: &Ev) {
        self.wait(|ev| (ev == want).then_some(()));
    }

    fn accepted(&mut self) -> (ShardId, SessionId) {
        self.wait(|ev| match ev {
            Ev::Accepted(shard, session) => Some((*shard, *session)),
            _ => None,
        })
    }

    fn closed(&mut self) -> (SessionId, CloseReason) {
        self.wait(|ev| match ev {
            Ev::Closed(session, reason) => Some((*session, *reason)),
            _ => None,
        })
    }

    /// Takes all events that arrive in `time`.
    fn settle(&mut self, time: Duration) {
        let deadline = Instant::now() + time;
        while let Ok(ev) = self
            .events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            self.seen.push(ev);
        }
    }

    fn stop(mut self) -> RunReport {
        self.handle.shutdown();
        self.join()
    }

    fn join(&mut self) -> RunReport {
        let report = self.thread.take().unwrap().join().unwrap().unwrap();
        assert!(self.handle.shards().is_none());
        report
    }
}

impl Drop for Rt {
    fn drop(&mut self) {
        self.handle.shutdown();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read_to_end(stream: &mut TcpStream) -> Vec<u8> {
    let mut all = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return all,
            Ok(n) => all.extend_from_slice(&buf[..n]),
            // A reset after an abort also ends the stream.
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => return all,
            Err(e) => panic!("read failed: {e}"),
        }
    }
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
        .collect()
}

#[test]
fn echo_over_localhost() {
    let rt = Rt::start(config(2));
    let addr = rt.addr();
    let clients: Vec<_> = (0..8u8)
        .map(|c| {
            std::thread::spawn(move || {
                let mut stream = TcpStream::connect(addr).unwrap();
                stream.set_read_timeout(Some(WAIT)).unwrap();
                let mut total = 0;
                for (round, len) in [1usize, 100, 4096, 200_000].into_iter().enumerate() {
                    let data = pattern(len, c.wrapping_add(round as u8));
                    stream.write_all(&data).unwrap();
                    let mut back = vec![0; len];
                    stream.read_exact(&mut back).unwrap();
                    assert!(back == data, "echo differs (client {c}, len {len})");
                    total += len as u64;
                }
                total
            })
        })
        .collect();
    let total: u64 = clients.into_iter().map(|c| c.join().unwrap()).sum();

    let live = rt.handle.metrics().unwrap().total();
    assert_eq!(live.accepted, 8);
    assert_eq!(live.bytes_in, total);
    assert_eq!(live.bytes_out, total);
    let report = rt.stop();
    assert_eq!(report.shards, 2);
    let end = report.metrics.total();
    assert_eq!(end.closed, 8);
    assert_eq!(end.sessions, 0);
    assert!(end.loop_turns > 0);
    assert!(end.loop_time_quantile_us(0.5).is_some());
}

#[test]
fn timers_set_move_cancel() {
    let mut rt = Rt::start(config(1));
    let set_time = |rt: &mut Rt, token| {
        rt.wait(|ev| match ev {
            Ev::TimerSet(t, now) if *t == token => Some(*now),
            _ => None,
        })
    };
    let fire_time = |rt: &mut Rt, token| {
        rt.wait(|ev| match ev {
            Ev::Timer(t, now) if *t == token => Some(*now),
            _ => None,
        })
    };
    // Timer 1: set.
    rt.post(0, Msg::SetTimer(1, 30));
    let set = set_time(&mut rt, 1);
    let fired = fire_time(&mut rt, 1);
    assert!(fired >= set + 30, "timer 1 fired early: set {set}, fired {fired}");
    assert!(fired < set + 5_000);

    // Timer 2: set far, then move near. Timer 3: set near, then move far.
    // Timer 4: set, then cancel.
    rt.post(0, Msg::SetTimer(2, 600_000));
    rt.post(0, Msg::SetTimer(3, 20));
    rt.post(0, Msg::SetTimer(4, 40));
    rt.post(0, Msg::SetTimer(2, 50));
    rt.post(0, Msg::SetTimer(3, 400));
    rt.post(0, Msg::CancelTimer(4));
    set_time(&mut rt, 2);
    let moved2 = set_time(&mut rt, 2);
    set_time(&mut rt, 3);
    let moved3 = set_time(&mut rt, 3);
    let fired2 = fire_time(&mut rt, 2);
    assert!(fired2 >= moved2 + 50 && fired2 < moved2 + 10_000);
    let fired3 = fire_time(&mut rt, 3);
    assert!(fired3 >= moved3 + 400, "timer 3 fired at its old time");
    rt.settle(Duration::from_millis(100));
    assert!(
        !rt.seen.iter().any(|ev| matches!(ev, Ev::Timer(..))),
        "a timer fired twice or after cancel"
    );
    let report = rt.stop();
    assert_eq!(report.metrics.total().timers_fired, 3);
}

#[test]
fn cross_shard_post() {
    let mut rt = Rt::start(config(3));
    rt.post(0, Msg::Post(Address::Shard(ShardId(2)), 7));
    rt.wait_for(&Ev::Note(ShardId(2), Origin::Shard(ShardId(0)), 7));

    rt.post(1, Msg::Post(Address::AllShards, 8));
    for shard in 0..3 {
        rt.wait_for(&Ev::Note(ShardId(shard), Origin::Shard(ShardId(1)), 8));
    }

    let _client = rt.client();
    let (owner, session) = rt.accepted();
    let other = (owner.0 + 1) % 3;
    rt.post(other, Msg::Post(Address::SessionOwner(session), 9));
    rt.wait_for(&Ev::Note(owner, Origin::Shard(ShardId(other)), 9));

    // A host message goes to the stack with `Origin::Host`.
    rt.handle.post_all(Msg::Note(10)).unwrap();
    for shard in 0..3 {
        rt.wait_for(&Ev::Note(ShardId(shard), Origin::Host, 10));
    }
    assert!(matches!(
        rt.handle.post(ShardId(9), Msg::Note(0)),
        Err(PostError::NoShard(_))
    ));
    rt.settle(Duration::from_millis(50));
    assert!(
        !rt.seen.iter().any(|ev| matches!(ev, Ev::Note(..))),
        "a note arrived twice"
    );
}

#[test]
fn full_cross_shard_queue_loses_nothing() {
    const N: u32 = 20_000;
    let mut rt = Rt::start(RuntimeConfig {
        cross_shard_queue_capacity: 1,
        ..config(2)
    });
    // Both shards fill the inbox of the other shard at the same time.
    rt.post(0, Msg::Burst(Address::Shard(ShardId(1)), N));
    rt.post(1, Msg::Burst(Address::Shard(ShardId(0)), N));
    let mut next = [0u32; 2];
    while next != [N, N] {
        let (shard, n) = rt.wait(|ev| match ev {
            Ev::Note(shard, Origin::Shard(_), n) => Some((*shard, *n)),
            _ => None,
        });
        let slot = &mut next[usize::from(shard.0)];
        assert_eq!(n, *slot, "a note is lost or out of order on shard {}", shard.0);
        *slot += 1;
    }
    // The shards still do socket work after the queue was full.
    let mut client = rt.client();
    client.write_all(b"ping").unwrap();
    let mut back = [0; 4];
    client.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
    let report = rt.stop();
    assert_eq!(report.metrics.total().overflow_depth, 0);
}

#[test]
fn job_round_trip() {
    let jobs = JobConfig {
        threads: 2,
        queue_capacity: 2,
    };
    let mut rt = Rt::start(RuntimeConfig { jobs, ..config(2) });
    // More jobs than the queue holds: the rest waits in the overflow list.
    rt.post(1, Msg::Jobs(200));
    let mut done = [false; 200];
    for _ in 0..200 {
        let n = rt.wait(|ev| match ev {
            Ev::JobDone(shard, n) => {
                assert_eq!(*shard, ShardId(1), "the result went to the wrong shard");
                Some(*n)
            }
            _ => None,
        });
        assert!(
            !std::mem::replace(&mut done[n as usize], true),
            "job {n} ran twice"
        );
    }
    let report = rt.stop();
    assert_eq!(report.metrics.total().jobs, 200);
}

#[test]
fn jobs_given_before_shutdown_still_run() {
    let (tx, ran) = unbounded();
    let handle: RuntimeHandle<Msg> = RuntimeHandle::new();
    let (events, _keep) = unbounded();
    let cfg = RuntimeConfig {
        jobs: JobConfig {
            threads: 1,
            queue_capacity: 1,
        },
        ..config(1)
    };
    let run_handle = handle.clone();
    let thread = std::thread::spawn(move || {
        let make_runner = |_thread| {
            let tx = tx.clone();
            move |job: u64| {
                std::thread::sleep(Duration::from_millis(1));
                tx.send(job).unwrap();
                None
            }
        };
        runtime::run(&cfg, |_| TestStack::new(events.clone()), make_runner, &run_handle)
    });
    assert!(handle.wait_ready(WAIT));
    handle.post(ShardId(0), Msg::Jobs(50)).unwrap();
    handle.post(ShardId(0), Msg::Shutdown).unwrap();
    thread.join().unwrap().unwrap();
    assert_eq!(ran.try_iter().collect::<Vec<_>>(), (0..50).collect::<Vec<_>>());
}

#[test]
fn send_overflow_closes_the_session() {
    let mut cfg = config(1);
    cfg.listeners = vec![listener("127.0.0.1:0".parse().unwrap(), 64 * 1024)];
    let mut rt = Rt::start(cfg);
    // This client does not read.
    let mut client = rt.client();
    let (_, session) = rt.accepted();
    rt.post(
        0,
        Msg::Flood {
            chunk: 16 * 1024,
            count: 4096,
        },
    );
    assert_eq!(rt.closed(), (session, CloseReason::SendOverflow));
    // The socket is closed: the client gets less than the flood, then the end.
    assert!(read_to_end(&mut client).len() < 16 * 1024 * 4096);
    let report = rt.stop();
    let total = report.metrics.total();
    assert_eq!(total.send_overflows, 1);
    assert_eq!(total.closed, 1);
}

#[test]
fn graceful_close_sends_the_queue_first() {
    const BYTES: usize = 3 << 20;
    let mut cfg = config(1);
    cfg.listeners = vec![listener("127.0.0.1:0".parse().unwrap(), 8 << 20)];
    let mut rt = Rt::start(cfg);
    let mut client = rt.client();
    let (_, session) = rt.accepted();
    rt.post(
        0,
        Msg::SendAndClose {
            bytes: BYTES,
            mode: CloseMode::Graceful,
        },
    );
    // Let the socket buffer fill, so that the close must wait for this reader.
    std::thread::sleep(Duration::from_millis(50));
    let got = read_to_end(&mut client);
    assert_eq!(got.len(), BYTES);
    assert!(got.iter().all(|b| *b == 0xA5));
    assert_eq!(rt.closed(), (session, CloseReason::Local));
}

#[test]
fn abort_close_drops_the_queue() {
    const BYTES: usize = 3 << 20;
    let mut cfg = config(1);
    cfg.listeners = vec![listener("127.0.0.1:0".parse().unwrap(), 8 << 20)];
    let mut rt = Rt::start(cfg);
    let mut client = rt.client();
    let (_, session) = rt.accepted();
    rt.post(
        0,
        Msg::SendAndClose {
            bytes: BYTES,
            mode: CloseMode::Abort,
        },
    );
    assert_eq!(rt.closed(), (session, CloseReason::Local));
    assert!(read_to_end(&mut client).len() < BYTES);
}

#[test]
fn graceful_close_has_a_time_limit() {
    let mut cfg = config(1);
    cfg.close_linger_ms = 100;
    cfg.listeners = vec![listener("127.0.0.1:0".parse().unwrap(), 64 << 20)];
    let mut rt = Rt::start(cfg);
    // This client never reads, so the queue cannot drain.
    let _client = rt.client();
    let (_, session) = rt.accepted();
    rt.post(
        0,
        Msg::SendAndClose {
            bytes: 32 << 20,
            mode: CloseMode::Graceful,
        },
    );
    assert_eq!(rt.closed(), (session, CloseReason::Local));
}

#[test]
fn remote_close_and_refused_accept() {
    let mut rt = Rt::start(config(1));
    let client = rt.client();
    let (_, session) = rt.accepted();
    drop(client);
    assert_eq!(rt.closed(), (session, CloseReason::Remote));

    rt.post(0, Msg::Refuse);
    let mut refused = rt.client();
    assert!(read_to_end(&mut refused).is_empty());
    let report = rt.stop();
    let total = report.metrics.total();
    assert_eq!((total.accepted, total.refused), (1, 1));
}

#[test]
fn graceful_shutdown() {
    let mut rt = Rt::start(config(2));
    let mut clients: Vec<_> = (0..6).map(|_| rt.client()).collect();
    let sessions: Vec<_> = (0..6).map(|_| rt.accepted().1).collect();
    let shutdown = rt.handle.shutdown_handle();
    assert!(!shutdown.is_shutdown());
    shutdown.shutdown();
    let report = rt.join();
    assert!(rt.handle.is_shutdown());
    for shard in 0..2 {
        rt.wait_for(&Ev::Stopped(ShardId(shard)));
    }
    for session in sessions {
        rt.wait_for(&Ev::Closed(session, CloseReason::Shutdown));
    }
    // The bytes that `Stack::stop` wrote arrive before the end.
    for client in &mut clients {
        assert_eq!(read_to_end(client), b"bye");
    }
    assert_eq!(report.metrics.total().closed, 6);
    // The listen port is closed.
    assert!(rt.handle.listener_addr(LISTENER).is_none());
    assert!(matches!(
        rt.handle.post(ShardId(0), Msg::Note(1)),
        Err(PostError::NotRunning(_))
    ));
}

#[test]
fn stack_can_ask_for_shutdown() {
    let mut rt = Rt::start(config(3));
    rt.post(1, Msg::Shutdown);
    let report = rt.join();
    assert_eq!(report.shards, 3);
    for shard in 0..3 {
        rt.wait_for(&Ev::Stopped(ShardId(shard)));
    }
}

/// Finds a port that is free now.
fn free_addr() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
}

fn link(id: u16, addr: SocketAddr, home_shard: u16) -> LinkConfig {
    LinkConfig {
        id,
        addr,
        home_shard,
        reconnect_delay_ms: 30,
        connect_timeout_ms: 2_000,
        send_queue_limit: 1 << 20,
    }
}

#[test]
fn link_connects_and_reconnects() {
    let addr = free_addr();
    let mut cfg = config(2);
    cfg.listeners = vec![listener(addr, 1 << 20)];
    cfg.links = vec![link(1, addr, 1)];
    let mut rt = Rt::start(cfg);
    // Only the home shard connects.
    rt.post(0, Msg::Connect(1));
    rt.post(1, Msg::Connect(1));
    rt.post(1, Msg::Connect(1));
    let connected = |rt: &mut Rt| {
        rt.wait(|ev| match ev {
            Ev::Connected(shard, LinkId(1), session) => Some((*shard, *session)),
            _ => None,
        })
    };
    let (shard, link_session) = connected(&mut rt);
    assert_eq!(shard, ShardId(1));
    let (owner, _) = rt.accepted();
    // The link sent "hello", the listener side sent it back.
    let mut echo = Vec::new();
    while echo.len() < 5 {
        echo.extend(rt.wait(|ev| match ev {
            Ev::LinkData(data) => Some(data.clone()),
            _ => None,
        }));
    }
    assert_eq!(echo, b"hello");
    rt.settle(Duration::from_millis(50));
    assert!(
        !rt.seen.iter().any(|ev| matches!(ev, Ev::Connected(..))),
        "the link connected twice"
    );

    // The listener side drops the link. The runtime connects again.
    rt.post(
        owner.0,
        Msg::SendAndClose {
            bytes: 0,
            mode: CloseMode::Abort,
        },
    );
    rt.wait_for(&Ev::Closed(link_session, CloseReason::Remote));
    let (_, again) = connected(&mut rt);
    assert_ne!(again, link_session);
    let report = rt.stop();
    assert_eq!(report.metrics.total().connected, 2);
}

#[test]
fn link_reports_a_failed_connect_and_tries_again() {
    let mut cfg = config(1);
    // No listener on this port.
    cfg.links = vec![link(2, free_addr(), 0)];
    let mut rt = Rt::start(cfg);
    rt.post(0, Msg::Connect(2));
    for _ in 0..3 {
        rt.wait_for(&Ev::ConnectFailed(LinkId(2)));
    }
    // A link that is not in the config fails at once.
    rt.post(0, Msg::Connect(99));
    rt.wait_for(&Ev::ConnectFailed(LinkId(99)));
}

#[test]
fn handoff_mode_gives_sockets_to_all_shards() {
    let mut rt = Rt::start(RuntimeConfig {
        accept: AcceptMode::Handoff,
        ..config(3)
    });
    let mut clients: Vec<_> = (0..30).map(|_| rt.client()).collect();
    let mut per_shard = [0; 3];
    for _ in 0..30 {
        per_shard[usize::from(rt.accepted().0.0)] += 1;
    }
    assert_eq!(per_shard, [10, 10, 10]);
    for (i, client) in clients.iter_mut().enumerate() {
        let data = pattern(1000, i as u8);
        client.write_all(&data).unwrap();
        let mut back = vec![0; 1000];
        client.read_exact(&mut back).unwrap();
        assert!(back == data);
    }
}

#[test]
fn start_errors() {
    let handle: RuntimeHandle<Msg> = RuntimeHandle::new();
    assert!(matches!(
        handle.post(ShardId(0), Msg::Note(0)),
        Err(PostError::NotRunning(_))
    ));
    let (events, _keep) = unbounded();
    let make_stack = |_| TestStack::new(events.clone());
    let make_runner = |_| runtime::NoJobs;

    let bad = RuntimeConfig {
        tick_ms: 0,
        ..config(1)
    };
    assert!(matches!(
        runtime::run(&bad, make_stack, make_runner, &handle),
        Err(Error::Config(_))
    ));

    // The port is in use by a socket of another owner.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut cfg = config(1);
    cfg.listeners = vec![listener(taken.local_addr().unwrap(), 1 << 20)];
    assert!(matches!(
        runtime::run(&cfg, make_stack, make_runner, &handle),
        Err(Error::Bind { .. })
    ));

    // A shutdown request before the start stops the run at once.
    handle.shutdown();
    let report = runtime::run(&config(2), make_stack, make_runner, &handle).unwrap();
    assert_eq!(report.shards, 2);
}

#[test]
fn shard_panic_stops_the_run() {
    struct Bomb(TestStack);
    impl Stack for Bomb {
        type Msg = Msg;
        type Job = u64;
        fn start(&mut self, _io: Io<'_, '_>) {}
        fn accept(&mut self, io: Io<'_, '_>, l: ListenerId, p: SocketAddr) -> Option<SessionId> {
            self.0.accept(io, l, p)
        }
        fn connected(&mut self, _io: Io<'_, '_>, _l: LinkId, _p: SocketAddr) -> Option<SessionId> {
            None
        }
        fn connect_failed(&mut self, _io: Io<'_, '_>, _link: LinkId) {}
        fn received(&mut self, _io: Io<'_, '_>, _session: SessionId, _data: &[u8]) {}
        fn closed(&mut self, _io: Io<'_, '_>, _session: SessionId, _reason: CloseReason) {}
        fn timer(&mut self, _io: Io<'_, '_>, _token: TimerToken) {}
        fn message(&mut self, io: Io<'_, '_>, _from: Origin, _msg: Msg) {
            assert!(io.shard.id != ShardId(1), "test panic on shard 1");
        }
        fn tick(&mut self, _io: Io<'_, '_>) {}
        fn stop(&mut self, _io: Io<'_, '_>) {}
    }
    let handle: RuntimeHandle<Msg> = RuntimeHandle::new();
    let (events, _keep) = unbounded();
    let run_handle = handle.clone();
    let thread = std::thread::spawn(move || {
        let make_stack = |_| Bomb(TestStack::new(events.clone()));
        runtime::run(&config(3), make_stack, |_| runtime::NoJobs, &run_handle)
    });
    assert!(handle.wait_ready(WAIT));
    handle.post(ShardId(1), Msg::Note(0)).unwrap();
    assert!(matches!(
        thread.join().unwrap(),
        Err(Error::ShardPanic(ShardId(1)))
    ));
}

#[test]
fn close_listener_keeps_the_open_sessions() {
    let mut rt = Rt::start(config(1));
    let addr = rt.addr();
    let mut client = rt.client();
    rt.accepted();
    rt.post(0, Msg::CloseListener);
    // The open session still echoes; this also proves that the shard applied the action.
    let mut back = [0; 3];
    for _ in 0..50 {
        client.write_all(b"abc").unwrap();
        client.read_exact(&mut back).unwrap();
        if TcpStream::connect(addr).is_err() {
            assert_eq!(&back, b"abc");
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the listen port is still open");
}

#[test]
fn stop_reconnect_ends_the_retries_and_connect_starts_them_again() {
    let mut cfg = config(1);
    // No listener on this port.
    cfg.links = vec![link(2, free_addr(), 0)];
    let mut rt = Rt::start(cfg);
    rt.post(0, Msg::Connect(2));
    rt.wait_for(&Ev::ConnectFailed(LinkId(2)));
    rt.post(0, Msg::StopReconnect(2));
    // A try that runs now can still fail once. After that, no more tries.
    rt.settle(Duration::from_millis(150));
    rt.seen.clear();
    rt.settle(Duration::from_millis(200));
    assert!(
        !rt.seen.contains(&Ev::ConnectFailed(LinkId(2))),
        "the link tried again after StopReconnect"
    );
    rt.post(0, Msg::Connect(2));
    for _ in 0..2 {
        rt.wait_for(&Ev::ConnectFailed(LinkId(2)));
    }
}
