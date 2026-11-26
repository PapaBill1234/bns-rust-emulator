//! The sans-IO service contract.
//!
//! A core (`core-lobbygate`, ...) is a [`Service`]: a state machine. The host
//! gives it one [`Event`] at a time with a [`Cx`]. The core changes its state
//! and pushes actions into `cx.out`. It never blocks, never reads a clock and
//! never opens a socket. So a test, a packet replay, a fuzzer and the load
//! simulator drive the same code as the real host.

use crate::action::{Action, Address, CloseMode, Outbox};
use crate::entropy::Entropy;
use crate::id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
use crate::time::{Millis, UnixTime};
use crate::wire::{Command, Decode, DecodeError, DecodeErrorKind, Encode, EncodeError, Reader};
use core::net::SocketAddr;

/// One plain frame from a session: the command id and the body view.
///
/// The body borrows the receive buffer of the session. It is valid only during
/// the call to [`Service::handle`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    /// The command id (the first `h` of the C++ format).
    pub cmd: u16,
    /// The bytes after the command id.
    pub body: &'a [u8],
}

impl<'a> Frame<'a> {
    /// Splits a plain frame `[cmd: u16][body]`. Returns `None` when it is
    /// shorter than 2 bytes.
    #[must_use]
    pub fn parse(plain: &'a [u8]) -> Option<Self> {
        match plain {
            [a, b, body @ ..] => Some(Self {
                cmd: u16::from_le_bytes([*a, *b]),
                body,
            }),
            _ => None,
        }
    }

    /// Decodes the body as packet `P`. Checks the command id first.
    pub fn decode<P: Command + Decode<'a>>(&self) -> Result<P, DecodeError> {
        if self.cmd != P::CMD {
            return Err(DecodeError {
                kind: DecodeErrorKind::BadCommand,
                at: 0,
            });
        }
        P::decode(&mut Reader::new(self.body))
    }

    /// A reader over the body.
    #[must_use]
    pub const fn reader(&self) -> Reader<'a> {
        Reader::new(self.body)
    }
}

/// Where a message comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Another shard (or this shard).
    Shard(ShardId),
    /// A finished [`Action::Job`].
    Job,
    /// The host (console command, config reload, signal).
    Host,
}

/// Why a session closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    /// The peer closed the socket.
    Remote,
    /// The core asked for the close.
    Local,
    /// No packet for too long. PDB: `IdleWatcher`.
    Idle,
    /// The send queue passed its limit (the peer reads too slowly).
    SendOverflow,
    /// The peer sent a bad frame (bad header, bad crypt, too large).
    BadFrame,
    /// A socket error.
    IoError,
    /// The daemon stops.
    Shutdown,
}

/// Facts about the shard that runs a service instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShardInfo {
    /// This shard.
    pub id: ShardId,
    /// The number of shards in the process.
    pub count: u16,
}

impl ShardInfo {
    /// The shard that owns a key, for state that is split by key (account
    /// id, character id). The same key always gives the same shard.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // The result is below `count`.
    pub const fn owner_of(&self, key: u64) -> ShardId {
        // Fibonacci hash: spreads close keys over all shards.
        let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ShardId(((h >> 32) % self.count as u64) as u16)
    }
}

/// One input to a service.
#[derive(Debug)]
pub enum Event<'a, M> {
    /// The shard starts. Comes once, first.
    Start,
    /// A client or daemon connected to a listener. PDB: `SessionHandler::OnAccept`.
    /// To refuse it, push a close.
    Accepted {
        /// The new session.
        session: SessionId,
        /// The listener that took it.
        listener: ListenerId,
        /// The peer address.
        peer: SocketAddr,
    },
    /// An outgoing link is up. PDB: `SessionHandler::OnConnect`.
    Connected {
        /// The new session.
        session: SessionId,
        /// The link from the host config.
        link: LinkId,
        /// True on the first connect, false on a reconnect.
        first: bool,
    },
    /// An outgoing link could not connect. The host retries by its config.
    ConnectFailed {
        /// The link.
        link: LinkId,
    },
    /// One complete plain packet. PDB: `SessionHandler::PacketHandler`.
    Packet {
        /// The sender.
        session: SessionId,
        /// The packet.
        frame: Frame<'a>,
    },
    /// A session is gone. The id is not valid after this event.
    /// PDB: `SessionHandler::OnClose`.
    Closed {
        /// The session.
        session: SessionId,
        /// Why.
        reason: CloseReason,
    },
    /// A timer fired.
    Timer {
        /// The token from [`Action::SetTimer`].
        token: TimerToken,
    },
    /// A typed message from a shard, a job or the host.
    Message {
        /// The sender.
        from: Origin,
        /// The message.
        msg: M,
    },
    /// The daemon stops. Flush state; the host closes all sessions after this.
    Stop,
}

/// The context of one call: time, entropy and the outbox.
pub struct Cx<'a, M, J> {
    /// The time of this event.
    pub now: Millis,
    /// The calendar time of this event. See [`UnixTime`].
    pub wall: UnixTime,
    /// The shard of this service instance.
    pub shard: ShardInfo,
    /// Random bytes.
    pub entropy: &'a mut dyn Entropy,
    /// The actions of this event.
    pub out: &'a mut Outbox<M, J>,
}

impl<M, J> Cx<'_, M, J> {
    /// Short form of [`Outbox::send`].
    pub fn send<P: Command + Encode + ?Sized>(
        &mut self,
        session: SessionId,
        packet: &P,
    ) -> Result<(), EncodeError> {
        self.out.send(session, packet)
    }

    /// Short form of [`Outbox::close`].
    pub fn close(&mut self, session: SessionId, mode: CloseMode) {
        self.out.close(session, mode);
    }

    /// Short form of [`Outbox::set_timer`] with a delay in milliseconds.
    pub fn set_timer_in(&mut self, token: TimerToken, delay_ms: u64) {
        self.out.set_timer(token, self.now + delay_ms);
    }

    /// Short form of [`Outbox::post`].
    pub fn post(&mut self, to: Address, msg: M) {
        self.out.post(to, msg);
    }

    /// Short form of [`Outbox::job`].
    pub fn job(&mut self, job: J) {
        self.out.push(Action::Job { job });
    }
}

/// A sans-IO server core. One instance runs on each shard.
pub trait Service: Sized + 'static {
    /// The read-only config. The host loads it once and shares it.
    type Config: Send + Sync + 'static;
    /// Typed messages between shards, and job results. `Clone` lets the host
    /// copy one message for [`crate::Address::AllShards`].
    type Msg: Clone + Send + 'static;
    /// Blocking work for the job pool (for example a database call).
    type Job: Send + 'static;

    /// Makes the instance for one shard.
    fn new(config: &Self::Config, shard: ShardInfo) -> Self;

    /// Handles one event. It must not panic on any peer data.
    fn handle(&mut self, cx: &mut Cx<'_, Self::Msg, Self::Job>, event: Event<'_, Self::Msg>);
}

/// Runs the jobs of a service on the job pool. The host makes one runner for
/// each pool thread (for example one database connection each).
pub trait JobRunner<S: Service>: Send + 'static {
    /// Runs one job. It may block. A `Some` result goes back to the shard that
    /// pushed the job.
    fn run(&mut self, job: S::Job) -> Option<S::Msg>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_of_is_stable_and_in_range() {
        let info = ShardInfo {
            id: ShardId(0),
            count: 7,
        };
        for key in 0..10_000u64 {
            let s = info.owner_of(key);
            assert!(s.0 < 7);
            assert_eq!(s, info.owner_of(key));
        }
    }

    #[test]
    fn frame_parse_splits_command() {
        let f = Frame::parse(&[0x09, 0x00, 0xAA]).unwrap();
        assert_eq!(f.cmd, 9);
        assert_eq!(f.body, &[0xAA]);
        assert!(Frame::parse(&[1]).is_none());
    }
}
