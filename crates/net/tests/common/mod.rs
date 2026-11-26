//! Test tools: a plain crypt, a core that records its events, and a rig that
//! plays the runtime.
#![allow(dead_code, missing_docs, unreachable_pub, clippy::unwrap_used)]

use contract::action::{Action, Address, CloseMode};
use contract::crypt::{CryptError, PacketCrypt};
use contract::entropy::SeqEntropy;
use contract::id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
use contract::service::{CloseReason, Cx, Event, Origin, Service, ShardInfo};
use contract::stack::{IoAction, IoCx, IoOutbox, Stack};
use contract::time::Millis;
use core::net::{Ipv4Addr, SocketAddr};
use net::{CryptFactory, IdleConfig, LinkConfig, ListenerConfig, Net, NetConfig};
use std::collections::HashSet;
use std::sync::Arc;

/// Test crypt. Wire frame: `[size: u16 LE, header included][plain frame XOR key]`.
/// Key 0 is the plain form.
pub struct PlainCrypt {
    pub key: u8,
}

impl PacketCrypt for PlainCrypt {
    fn name(&self) -> &'static str {
        "TEST_PLAIN"
    }

    // Key 4 marks a crypt with a minimal packet size of 4.
    fn minimal_packet_size(&self) -> usize {
        if self.key == 4 {
            4
        } else {
            contract::crypt::MINIMAL_PACKET_SIZE
        }
    }

    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let (Some(lo), Some(hi)) = (head.first(), head.get(1)) else {
            return Ok(None);
        };
        let size = usize::from(u16::from_le_bytes([*lo, *hi]));
        if size < 2 {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        Ok(Some(size))
    }

    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let body = wire.get_mut(2..).ok_or(CryptError::DECRYPT)?;
        // Key 0xEE marks a crypt that cannot decrypt.
        if self.key == 0xEE {
            return Err(CryptError::DECRYPT);
        }
        for b in body.iter_mut() {
            *b ^= self.key;
        }
        Ok(body)
    }

    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let size = u16::try_from(plain.len() + 2).map_err(|_| CryptError::TOO_LARGE_PACKET)?;
        // Command 0x0BAD marks a frame that the crypt refuses.
        if plain.starts_with(&[0xAD, 0x0B]) {
            return Err(CryptError::ENCRYPT);
        }
        out.extend_from_slice(&size.to_le_bytes());
        out.extend(plain.iter().map(|b| b ^ self.key));
        Ok(())
    }
}

/// Makes one wire frame of the test crypt.
pub fn wire(key: u8, cmd: u16, body: &[u8]) -> Vec<u8> {
    let mut plain = cmd.to_le_bytes().to_vec();
    plain.extend_from_slice(body);
    let mut out = Vec::new();
    PlainCrypt { key }.encrypt(&plain, &mut out).unwrap();
    out
}

pub fn plain_factory() -> CryptFactory {
    Arc::new(|| Box::new(PlainCrypt { key: 0 }))
}

pub const CMD_ECHO: u16 = 1;
pub const CMD_CLOSE: u16 = 2;
/// Send, set the crypt key to `body[0]`, send.
pub const CMD_SWAP: u16 = 3;
/// Close, then send. The send must not go out.
pub const CMD_CLOSE_THEN_SEND: u16 = 4;
/// Timer, post, job, connect, shutdown.
pub const CMD_OTHERS: u16 = 5;
/// Send a frame that the crypt refuses, then an echo.
pub const CMD_BAD_SEND: u16 = 6;
/// Send to the session whose raw id is in the body.
pub const CMD_SEND_TO: u16 = 7;
/// No answer.
pub const CMD_QUIET: u16 = 8;
/// Send the body as raw wire bytes, then echo with the session crypt.
pub const CMD_RAW: u16 = 9;

/// One event as the core saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    Start,
    Accepted(SessionId, ListenerId),
    Connected(SessionId, LinkId, bool),
    ConnectFailed(LinkId),
    Packet(SessionId, u16, Vec<u8>),
    Closed(SessionId, CloseReason),
    Timer(TimerToken),
    Message(u32),
    Stop,
}

#[derive(Clone, Debug, Default)]
pub struct TestConfig {
    /// Close each accepted session in `Accepted` (after one send).
    pub refuse_accept: bool,
}

/// A core that records each event and obeys the command of each packet.
pub struct TestCore {
    pub config: TestConfig,
    pub seen: Vec<Seen>,
    pub open: HashSet<SessionId>,
    /// Events for a session that is not open. Must stay 0.
    pub stale_events: u32,
}

impl Service for TestCore {
    type Config = TestConfig;
    type Msg = u32;
    type Job = u32;

    fn new(config: &TestConfig, _shard: ShardInfo) -> Self {
        Self {
            config: config.clone(),
            seen: Vec::new(),
            open: HashSet::new(),
            stale_events: 0,
        }
    }

    fn handle(&mut self, cx: &mut Cx<'_, u32, u32>, event: Event<'_, u32>) {
        match event {
            Event::Start => self.seen.push(Seen::Start),
            Event::Accepted {
                session, listener, ..
            } => {
                if !self.open.insert(session) {
                    self.stale_events += 1;
                }
                self.seen.push(Seen::Accepted(session, listener));
                if self.config.refuse_accept {
                    cx.out.send_frame(session, &[0x99, 0, 1]).unwrap();
                    cx.close(session, CloseMode::Graceful);
                }
            }
            Event::Connected { session, link, first } => {
                if !self.open.insert(session) {
                    self.stale_events += 1;
                }
                self.seen.push(Seen::Connected(session, link, first));
            }
            Event::ConnectFailed { link } => self.seen.push(Seen::ConnectFailed(link)),
            Event::Packet { session, frame } => {
                if !self.open.contains(&session) {
                    self.stale_events += 1;
                }
                self.seen
                    .push(Seen::Packet(session, frame.cmd, frame.body.to_vec()));
                self.packet(cx, session, frame.cmd, frame.body);
            }
            Event::Closed { session, reason } => {
                if !self.open.remove(&session) {
                    self.stale_events += 1;
                }
                self.seen.push(Seen::Closed(session, reason));
                // A send to a closed session must not go out.
                let _ = cx.out.send_frame(session, &[0x66, 0]);
            }
            Event::Timer { token } => self.seen.push(Seen::Timer(token)),
            Event::Message { msg, .. } => self.seen.push(Seen::Message(msg)),
            Event::Stop => self.seen.push(Seen::Stop),
        }
    }
}

impl TestCore {
    fn packet(&mut self, cx: &mut Cx<'_, u32, u32>, session: SessionId, cmd: u16, body: &[u8]) {
        let mut echo = cmd.to_le_bytes().to_vec();
        echo.extend_from_slice(body);
        match cmd {
            CMD_ECHO => cx.out.send_frame(session, &echo).unwrap(),
            CMD_CLOSE => cx.close(session, CloseMode::Graceful),
            CMD_SWAP => {
                cx.out.send_frame(session, &echo).unwrap();
                let key = body.first().copied().unwrap_or(0);
                cx.out.push(Action::SetCrypt {
                    session,
                    crypt: Box::new(PlainCrypt { key }),
                });
                cx.out.send_frame(session, &echo).unwrap();
            }
            CMD_CLOSE_THEN_SEND => {
                cx.out.send_frame(session, &echo).unwrap();
                cx.close(session, CloseMode::Abort);
                cx.out.send_frame(session, &echo).unwrap();
            }
            CMD_RAW => {
                cx.out.push(Action::SendRaw {
                    session,
                    wire: body.into(),
                });
                cx.out.send_frame(session, &echo).unwrap();
            }
            CMD_OTHERS => {
                cx.out.set_timer(TimerToken(7), Millis(99));
                cx.out.post(Address::AllShards, 11);
                cx.out.send_frame(session, &echo).unwrap();
                cx.out.job(12);
                cx.out.cancel_timer(TimerToken(7));
                cx.out.push(Action::Connect { link: LinkId(3) });
                cx.out.push(Action::Shutdown);
            }
            CMD_BAD_SEND => {
                cx.out.send_frame(session, &[0xAD, 0x0B, 1]).unwrap();
                cx.out.send_frame(session, &echo).unwrap();
            }
            CMD_SEND_TO => {
                let raw = body
                    .get(..8)
                    .and_then(|b| <[u8; 8]>::try_from(b).ok())
                    .map(u64::from_le_bytes);
                if let Some(to) = raw.and_then(SessionId::from_raw) {
                    cx.out.send_frame(to, &echo).unwrap();
                }
            }
            _ => {}
        }
    }
}

/// One runtime action, with the wire bytes of a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    Write(SessionId, Vec<u8>),
    Close(SessionId, CloseMode),
    Connect(LinkId),
    SetTimer(TimerToken, Millis),
    CancelTimer(TimerToken),
    Post(Address, u32),
    Job(u32),
    CloseListener(ListenerId),
    StopReconnect(LinkId),
    Shutdown,
}

pub const LISTENER: ListenerId = ListenerId(1);
pub const LISTENER_2: ListenerId = ListenerId(2);
pub const LINK: LinkId = LinkId(1);

pub fn peer() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 4000))
}

/// The config of most tests: two listeners and one link, all plain.
pub fn config() -> NetConfig {
    NetConfig {
        listeners: vec![
            ListenerConfig::new(LISTENER, plain_factory()),
            ListenerConfig::new(LISTENER_2, plain_factory()),
        ],
        links: vec![LinkConfig::new(LINK, plain_factory())],
        ..NetConfig::default()
    }
}

pub fn idle(max_idle_time: u32, disconnect: bool) -> Option<IdleConfig> {
    Some(IdleConfig {
        max_idle_time,
        disconnect,
    })
}

/// Plays the runtime for one `Net`.
pub struct Rig {
    pub net: Net<TestCore>,
    pub now: Millis,
    pub entropy: SeqEntropy,
    pub out: IoOutbox<u32, u32>,
}

impl Rig {
    pub fn new(config: NetConfig) -> Self {
        Self::with(config, TestConfig::default())
    }

    pub fn with(config: NetConfig, core: TestConfig) -> Self {
        let shard = Self::shard();
        Self {
            net: Net::with_service(Arc::new(config), &core, shard),
            now: Millis(0),
            entropy: SeqEntropy(1),
            out: IoOutbox::default(),
        }
    }

    pub fn shard() -> ShardInfo {
        ShardInfo {
            id: ShardId(3),
            count: 4,
        }
    }

    /// Runs one stack call and gives its actions.
    pub fn call<R>(
        &mut self,
        f: impl FnOnce(&mut Net<TestCore>, &mut IoCx<'_, u32, u32>) -> R,
    ) -> (R, Vec<Out>) {
        self.out.clear();
        let mut io = IoCx {
            now: self.now,
            wall: contract::UnixTime::after(contract::UnixTime::TEST_START, self.now),
            shard: Self::shard(),
            entropy: &mut self.entropy,
            out: &mut self.out,
        };
        let r = f(&mut self.net, &mut io);
        let out = &self.out;
        let actions = out
            .actions
            .iter()
            .map(|a| match a {
                IoAction::Write { session, start, len } => {
                    Out::Write(*session, out.bytes(*start, *len).to_vec())
                }
                IoAction::Close { session, mode } => Out::Close(*session, *mode),
                IoAction::Connect { link } => Out::Connect(*link),
                IoAction::SetTimer { token, at } => Out::SetTimer(*token, *at),
                IoAction::CancelTimer { token } => Out::CancelTimer(*token),
                IoAction::Post { to, msg } => Out::Post(*to, *msg),
                IoAction::Job { job } => Out::Job(*job),
                IoAction::CloseListener { listener } => Out::CloseListener(*listener),
                IoAction::StopReconnect { link } => Out::StopReconnect(*link),
                IoAction::Shutdown => Out::Shutdown,
            })
            .collect();
        (r, actions)
    }

    pub fn accept(&mut self, listener: ListenerId) -> Option<SessionId> {
        self.call(|n, io| n.accept(io, listener, peer())).0
    }

    pub fn connected(&mut self, link: LinkId) -> Option<SessionId> {
        self.call(|n, io| n.connected(io, link, peer())).0
    }

    pub fn received(&mut self, session: SessionId, data: &[u8]) -> Vec<Out> {
        self.call(|n, io| n.received(io, session, data)).1
    }

    pub fn closed(&mut self, session: SessionId, reason: CloseReason) -> Vec<Out> {
        self.call(|n, io| n.closed(io, session, reason)).1
    }

    /// Moves the clock, then ticks.
    pub fn tick_at(&mut self, now: u64) -> Vec<Out> {
        self.now = Millis(now);
        self.call(|n, io| n.tick(io)).1
    }

    pub fn message(&mut self, msg: u32) -> Vec<Out> {
        self.call(|n, io| n.message(io, Origin::Host, msg)).1
    }

    /// Takes the events that the core saw.
    pub fn seen(&mut self) -> Vec<Seen> {
        core::mem::take(&mut self.net.core_mut().seen)
    }

    pub fn stale_events(&self) -> u32 {
        self.net.core().stale_events
    }
}
