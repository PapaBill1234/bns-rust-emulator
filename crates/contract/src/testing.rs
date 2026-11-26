//! Test tools: drive a [`Service`] with no host and no sockets.
//!
//! ```
//! use contract::testing::{Harness, Recorded, session};
//! # use contract::*;
//! # struct Echo;
//! # impl Service for Echo {
//! #     type Config = (); type Msg = (); type Job = ();
//! #     fn new(_: &(), _: ShardInfo) -> Self { Echo }
//! #     fn handle(&mut self, cx: &mut Cx<'_, (), ()>, ev: Event<'_, ()>) {
//! #         if let Event::Packet { session, frame } = ev {
//! #             let _ = cx.out.send_with(session, frame.cmd + 1, |w| w.put(frame.body).map(|_| ()));
//! #         }
//! #     }
//! # }
//! let mut h = Harness::<Echo>::new(&());
//! let out = h.packet(session(1), 9, &[0xAB]);
//! assert_eq!(out, vec![Recorded::Send { session: session(1), cmd: 10, body: vec![0xAB] }]);
//! ```

use crate::action::{Action, ActionRef, Address, CloseMode, Outbox};
use crate::entropy::SeqEntropy;
use crate::id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
use crate::service::{Cx, Event, Frame, Service, ShardInfo};
use crate::time::{Millis, UnixTime};

/// A session id on shard 0 for tests. `n` is the slot; the generation is 1.
#[must_use]
pub fn session(n: u32) -> SessionId {
    match SessionId::new(ShardId(0), n, 1) {
        Some(id) => id,
        None => unreachable!("generation 1 is valid"),
    }
}

/// An action with owned data, easy to compare in a test.
#[derive(Debug, PartialEq, Eq)]
pub enum Recorded<M, J> {
    /// A sent frame, split into command and body.
    Send {
        /// The target.
        session: SessionId,
        /// The command id.
        cmd: u16,
        /// The body.
        body: Vec<u8>,
    },
    /// A close.
    Close {
        /// The target.
        session: SessionId,
        /// Graceful or abort.
        mode: CloseMode,
    },
    /// A crypt change, with the crypt name.
    SetCrypt {
        /// The target.
        session: SessionId,
        /// [`crate::PacketCrypt::name`].
        name: &'static str,
    },
    /// A link connect.
    Connect {
        /// The link.
        link: LinkId,
    },
    /// A timer set.
    SetTimer {
        /// The token.
        token: TimerToken,
        /// When.
        at: Millis,
    },
    /// A timer stop.
    CancelTimer {
        /// The token.
        token: TimerToken,
    },
    /// A message.
    Post {
        /// The target.
        to: Address,
        /// The message.
        msg: M,
    },
    /// A job.
    Job {
        /// The job.
        job: J,
    },
    /// Wire bytes that a core encrypted before.
    SendRaw {
        /// The target.
        session: SessionId,
        /// The wire bytes.
        wire: Vec<u8>,
    },
    /// A listener close.
    CloseListener {
        /// The listener.
        listener: ListenerId,
    },
    /// A reconnect stop.
    StopReconnect {
        /// The link.
        link: LinkId,
    },
    /// A daemon stop.
    Shutdown,
}

/// The actions of one call, as [`Harness`] records them.
pub type Records<S> = Vec<Recorded<<S as Service>::Msg, <S as Service>::Job>>;

/// Drives one service instance in a test.
pub struct Harness<S: Service> {
    /// The service under test.
    pub service: S,
    /// The time of the next event. Change it to move time.
    pub now: Millis,
    /// The calendar time at `now == 0`. [`Cx::wall`] is this value plus `now`.
    pub start_wall: UnixTime,
    /// The shard facts given to the service.
    pub shard: ShardInfo,
    /// The entropy given to the service.
    pub entropy: SeqEntropy,
    out: Outbox<S::Msg, S::Job>,
}

impl<S: Service> Harness<S> {
    /// Makes the service for shard 0 of 1 and sends [`Event::Start`].
    /// The start actions are dropped; use [`Harness::with_shard`] to see them.
    pub fn new(config: &S::Config) -> Self {
        let mut h = Self::with_shard(
            config,
            ShardInfo {
                id: ShardId(0),
                count: 1,
            },
        );
        let _ = h.feed(Event::Start);
        h
    }

    /// Makes the service for one shard. It does not send `Start`.
    pub fn with_shard(config: &S::Config, shard: ShardInfo) -> Self {
        Self {
            service: S::new(config, shard),
            now: Millis::ZERO,
            start_wall: UnixTime::TEST_START,
            shard,
            entropy: SeqEntropy(0x5EED),
            out: Outbox::new(),
        }
    }

    /// Moves time forward.
    pub fn advance(&mut self, ms: u64) -> &mut Self {
        self.now = self.now + ms;
        self
    }

    /// Gives one event and returns the actions.
    pub fn feed(&mut self, event: Event<'_, S::Msg>) -> Vec<Recorded<S::Msg, S::Job>> {
        let mut cx = Cx {
            now: self.now,
            wall: UnixTime::after(self.start_wall, self.now),
            shard: self.shard,
            entropy: &mut self.entropy,
            out: &mut self.out,
        };
        self.service.handle(&mut cx, event);
        let mut rec = Vec::new();
        self.out.drain_with(|a| rec.push(record(a)));
        rec
    }

    /// Runs `f` with the service and a context, then returns its value and the
    /// actions. Use it to call a core function that is not an event handler.
    pub fn with_cx<R>(
        &mut self,
        f: impl FnOnce(&mut S, &mut Cx<'_, S::Msg, S::Job>) -> R,
    ) -> (R, Records<S>) {
        let mut cx = Cx {
            now: self.now,
            wall: UnixTime::after(self.start_wall, self.now),
            shard: self.shard,
            entropy: &mut self.entropy,
            out: &mut self.out,
        };
        let value = f(&mut self.service, &mut cx);
        let mut rec = Vec::new();
        self.out.drain_with(|a| rec.push(record(a)));
        (value, rec)
    }

    /// Gives one packet and returns the actions.
    pub fn packet(&mut self, session: SessionId, cmd: u16, body: &[u8]) -> Vec<Recorded<S::Msg, S::Job>> {
        self.feed(Event::Packet {
            session,
            frame: Frame { cmd, body },
        })
    }
}

fn record<M, J>(a: ActionRef<'_, M, J>) -> Recorded<M, J> {
    match a {
        ActionRef::Send { session, frame } => match Frame::parse(frame) {
            Some(f) => Recorded::Send {
                session,
                cmd: f.cmd,
                body: f.body.to_vec(),
            },
            None => Recorded::Send {
                session,
                cmd: 0,
                body: frame.to_vec(),
            },
        },
        ActionRef::Other(a) => match a {
            Action::Send { session, .. } => Recorded::Send {
                session,
                cmd: 0,
                body: Vec::new(),
            },
            Action::Close { session, mode } => Recorded::Close { session, mode },
            Action::SetCrypt { session, crypt } => Recorded::SetCrypt {
                session,
                name: crypt.name(),
            },
            Action::Connect { link } => Recorded::Connect { link },
            Action::SetTimer { token, at } => Recorded::SetTimer { token, at },
            Action::CancelTimer { token } => Recorded::CancelTimer { token },
            Action::Post { to, msg } => Recorded::Post { to, msg },
            Action::Job { job } => Recorded::Job { job },
            Action::SendRaw { session, wire } => Recorded::SendRaw {
                session,
                wire: wire.to_vec(),
            },
            Action::CloseListener { listener } => Recorded::CloseListener { listener },
            Action::StopReconnect { link } => Recorded::StopReconnect { link },
            Action::Shutdown => Recorded::Shutdown,
        },
    }
}
