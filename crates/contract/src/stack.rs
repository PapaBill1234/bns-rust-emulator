//! The border between `runtime` (sockets, timers, queues) and `net`
//! (sessions, frames, crypt, limits).
//!
//! `runtime` knows sockets and bytes. It does not know frames.
//! `net` knows sessions and frames. It does not know sockets.
//! `net` implements [`Stack`] for any [`crate::Service`]; `runtime` drives a
//! `Stack` on each shard.
//!
//! ```text
//! socket bytes ─▶ runtime ─▶ Stack::received ─▶ net (split, decrypt) ─▶ Service::handle
//!                                                                         │
//! socket bytes ◀─ runtime ◀─ IoAction::Write ◀─ net (encrypt) ◀─ Outbox ◀─┘
//! ```

use crate::action::{Address, CloseMode};
use crate::entropy::Entropy;
use crate::id::{LinkId, ListenerId, SessionId, TimerToken};
use crate::service::{CloseReason, Origin, ShardInfo};
use crate::time::{Millis, UnixTime};
use core::net::SocketAddr;

/// One action for the runtime.
#[derive(Debug)]
pub enum IoAction<M, J> {
    /// Append wire bytes to the send queue of the socket. When the queue
    /// passes its limit, the runtime closes the socket with
    /// [`CloseReason::SendOverflow`].
    Write {
        /// The target session.
        session: SessionId,
        /// Start of the bytes in the arena of the [`IoOutbox`].
        start: u32,
        /// Number of bytes.
        len: u32,
    },
    /// Close the socket.
    Close {
        /// The target session.
        session: SessionId,
        /// Graceful or abort.
        mode: CloseMode,
    },
    /// Open an outgoing link.
    Connect {
        /// The link.
        link: LinkId,
    },
    /// Start or move a core timer.
    SetTimer {
        /// The core name of the timer.
        token: TimerToken,
        /// When it fires.
        at: Millis,
    },
    /// Stop a core timer.
    CancelTimer {
        /// The core name of the timer.
        token: TimerToken,
    },
    /// Send a typed message to a shard.
    Post {
        /// The target.
        to: Address,
        /// The message.
        msg: M,
    },
    /// Run blocking work on the job pool.
    Job {
        /// The work.
        job: J,
    },
    /// Close the listen socket of this shard. See [`crate::Action::CloseListener`].
    CloseListener {
        /// The listener.
        listener: ListenerId,
    },
    /// Stop the automatic reconnect of a link. See [`crate::Action::StopReconnect`].
    StopReconnect {
        /// The link.
        link: LinkId,
    },
    /// Stop the daemon.
    Shutdown,
}

/// The output of a [`Stack`] call. The runtime reuses one for each shard.
#[derive(Debug)]
pub struct IoOutbox<M, J> {
    /// The actions in order.
    pub actions: Vec<IoAction<M, J>>,
    /// The bytes of all `Write` actions.
    pub arena: Vec<u8>,
}

impl<M, J> Default for IoOutbox<M, J> {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            arena: Vec::new(),
        }
    }
}

impl<M, J> IoOutbox<M, J> {
    /// Queues wire bytes for a session. `fill` appends the bytes to the arena.
    pub fn write_with<E>(
        &mut self,
        session: SessionId,
        fill: impl FnOnce(&mut Vec<u8>) -> Result<(), E>,
    ) -> Result<(), E> {
        let start = self.arena.len();
        if let Err(e) = fill(&mut self.arena) {
            self.arena.truncate(start);
            return Err(e);
        }
        let len = self.arena.len() - start;
        match (u32::try_from(start), u32::try_from(len)) {
            (Ok(start), Ok(len)) => {
                self.actions.push(IoAction::Write { session, start, len });
            }
            _ => {
                self.arena.truncate(start);
                self.actions.push(IoAction::Close {
                    session,
                    mode: CloseMode::Abort,
                });
            }
        }
        Ok(())
    }

    /// The bytes of a `Write` action.
    #[must_use]
    pub fn bytes(&self, start: u32, len: u32) -> &[u8] {
        let s = start as usize;
        self.arena.get(s..s + len as usize).unwrap_or(&[])
    }

    /// Clears all actions and bytes. The memory stays for the next call.
    pub fn clear(&mut self) {
        self.actions.clear();
        self.arena.clear();
    }
}

/// The context of one [`Stack`] call.
pub struct IoCx<'a, M, J> {
    /// The time of this call.
    pub now: Millis,
    /// The calendar time of this call.
    pub wall: UnixTime,
    /// The shard.
    pub shard: ShardInfo,
    /// Random bytes.
    pub entropy: &'a mut dyn Entropy,
    /// The output.
    pub out: &'a mut IoOutbox<M, J>,
}

/// The per-shard protocol stack that the runtime drives. `net` implements it.
///
/// The runtime keeps its socket table keyed by the [`SessionId`] that `net`
/// gives in `accept` and `connected`.
pub trait Stack {
    /// The message type of the core.
    type Msg: Send + 'static;
    /// The job type of the core.
    type Job: Send + 'static;

    /// The shard starts.
    fn start(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>);

    /// A listener accepted a socket. Returns the new session id, or `None`
    /// to refuse it (for example at the connection limit).
    fn accept(
        &mut self,
        io: &mut IoCx<'_, Self::Msg, Self::Job>,
        listener: ListenerId,
        peer: SocketAddr,
    ) -> Option<SessionId>;

    /// An outgoing link connected. Returns the new session id, or `None` to
    /// drop it.
    fn connected(
        &mut self,
        io: &mut IoCx<'_, Self::Msg, Self::Job>,
        link: LinkId,
        peer: SocketAddr,
    ) -> Option<SessionId>;

    /// An outgoing link failed to connect.
    fn connect_failed(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, link: LinkId);

    /// Bytes arrived on a session. `data` is valid only during the call. The
    /// stack keeps a partial frame in its own buffer.
    fn received(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, session: SessionId, data: &[u8]);

    /// A socket closed. The id is not valid after this call.
    fn closed(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, session: SessionId, reason: CloseReason);

    /// A core timer fired.
    fn timer(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, token: TimerToken);

    /// A message arrived for this shard.
    fn message(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, from: Origin, msg: Self::Msg);

    /// The periodic tick (the period is in the runtime config). The stack runs
    /// its own checks here (idle kick, rate windows).
    fn tick(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>);

    /// The daemon stops.
    fn stop(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>);
}
