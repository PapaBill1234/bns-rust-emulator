//! Actions: what a core asks the host to do.
//!
//! A core does not do I/O. It pushes actions into an [`Outbox`]. The host runs
//! the actions in push order after the event. Send bytes go into one arena
//! that the host clears after each drain, so steady state does not allocate.

use crate::crypt::PacketCrypt;
use crate::id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
use crate::time::Millis;
use crate::wire::{Command, Encode, EncodeError, MAX_BODY, MAX_RAW_BODY, Writer};
use core::fmt;
use std::sync::Arc;

/// Where a message goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Address {
    /// One shard.
    Shard(ShardId),
    /// The shard that owns this session.
    SessionOwner(SessionId),
    /// All shards, the sender too. The message type must be `Clone`; the host
    /// clones it once for each shard.
    AllShards,
}

/// How to close a session. PDB: the `graceful` argument of `Session::Close`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseMode {
    /// Send the queued bytes first, then close. PDB: `Close(true)`.
    Graceful,
    /// Close now and drop the queued bytes. PDB: `Close(false)`.
    Abort,
}

/// A byte range in the arena of an [`Outbox`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    start: u32,
    len: u32,
}

/// One action, as it is stored in the [`Outbox`].
pub enum Action<M, J> {
    /// Send one plain frame (`[cmd: u16][body]`) to a session.
    Send {
        /// The target session.
        session: SessionId,
        /// The frame bytes in the arena.
        span: Span,
    },
    /// Close a session.
    Close {
        /// The target session.
        session: SessionId,
        /// Graceful or abort.
        mode: CloseMode,
    },
    /// Use a new wire format for the session, from the next send and the next
    /// receive. Sends pushed before this action use the old format.
    /// PDB: `Session::completeHandshake`, `Session::_currentCrypt`.
    SetCrypt {
        /// The target session.
        session: SessionId,
        /// The new wire format.
        crypt: Box<dyn PacketCrypt>,
    },
    /// Open the outgoing daemon link. PDB: `Channel::MakeSession`.
    Connect {
        /// The link from the host config.
        link: LinkId,
    },
    /// Start or move a timer. A token that is set again moves.
    SetTimer {
        /// The core name of the timer.
        token: TimerToken,
        /// When it fires.
        at: Millis,
    },
    /// Stop a timer. Nothing happens when it is not set.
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
    /// Run blocking work (database, file) off the shard. The result comes back
    /// to this shard as [`crate::Event::Message`] with [`crate::Origin::Job`].
    Job {
        /// The work.
        job: J,
    },
    /// Send wire bytes that are already encrypted (for example one announce
    /// that `BroadcastPacketCrypt` encrypted once for many sessions). The
    /// session crypt does not touch them. PDB: `Session::SendRaw`-style use of
    /// `Client::_broadcastCrypt`.
    SendRaw {
        /// The target session.
        session: SessionId,
        /// The wire bytes. Many sessions share one buffer.
        wire: Arc<[u8]>,
    },
    /// Close the listen socket of this shard. A core that wants the port
    /// closed sends this action on each shard. PDB: `Network::ClosePort`.
    CloseListener {
        /// The listener from the host config.
        listener: ListenerId,
    },
    /// Stop the automatic reconnect of a link. A later [`Action::Connect`]
    /// starts it again. PDB: `Session::StopReconnect`.
    StopReconnect {
        /// The link from the host config.
        link: LinkId,
    },
    /// Stop the daemon. PDB: `Daemon::Stop`.
    Shutdown,
}

impl<M: fmt::Debug, J: fmt::Debug> fmt::Debug for Action<M, J> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send { session, span } => write!(f, "Send({session:?}, {} bytes)", span.len),
            Self::Close { session, mode } => write!(f, "Close({session:?}, {mode:?})"),
            Self::SetCrypt { session, crypt } => write!(f, "SetCrypt({session:?}, {})", crypt.name()),
            Self::Connect { link } => write!(f, "Connect({link:?})"),
            Self::SetTimer { token, at } => write!(f, "SetTimer({token:?}, {at:?})"),
            Self::CancelTimer { token } => write!(f, "CancelTimer({token:?})"),
            Self::Post { to, msg } => write!(f, "Post({to:?}, {msg:?})"),
            Self::Job { job } => write!(f, "Job({job:?})"),
            Self::SendRaw { session, wire } => write!(f, "SendRaw({session:?}, {} bytes)", wire.len()),
            Self::CloseListener { listener } => write!(f, "CloseListener({listener:?})"),
            Self::StopReconnect { link } => write!(f, "StopReconnect({link:?})"),
            Self::Shutdown => f.write_str("Shutdown"),
        }
    }
}

/// One action as the host reads it. `Send` gives the frame bytes.
pub enum ActionRef<'o, M, J> {
    /// See [`Action::Send`]. `frame` is `[cmd: u16][body]`.
    Send {
        /// The target session.
        session: SessionId,
        /// The plain frame.
        frame: &'o [u8],
    },
    /// Any other action, moved out of the outbox.
    Other(Action<M, J>),
}

/// The list of actions of one event. One outbox for each shard; the host
/// reuses it for all events.
pub struct Outbox<M, J> {
    actions: Vec<Action<M, J>>,
    arena: Vec<u8>,
}

impl<M, J> Default for Outbox<M, J> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M, J> fmt::Debug for Outbox<M, J> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Outbox({} actions, {} bytes)",
            self.actions.len(),
            self.arena.len()
        )
    }
}

impl<M, J> Outbox<M, J> {
    /// Makes an empty outbox.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            actions: Vec::new(),
            arena: Vec::new(),
        }
    }

    /// The number of queued actions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.actions.len()
    }

    /// True when no action is queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Encodes a packet and queues it for a session.
    ///
    /// On error nothing is queued. PDB: `Session::Send(char const* format, ...)`.
    pub fn send<P: Command + Encode + ?Sized>(
        &mut self,
        session: SessionId,
        packet: &P,
    ) -> Result<(), EncodeError> {
        self.send_with(session, P::CMD, |w| packet.encode(w))
    }

    /// Encodes a frame with a closure and queues it. On error nothing is queued.
    pub fn send_with(
        &mut self,
        session: SessionId,
        cmd: u16,
        body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        let start = self.arena.len();
        self.arena.extend_from_slice(&cmd.to_le_bytes());
        let res = body(&mut Writer::new(&mut self.arena, MAX_BODY));
        if let Err(e) = res {
            self.arena.truncate(start);
            return Err(e);
        }
        self.push_span(session, start)
    }

    /// Queues a frame that is already encoded (`[cmd: u16][body]`). Use it
    /// for a cached packet. PDB: `Session::Send(Packet const*)`.
    pub fn send_frame(&mut self, session: SessionId, frame: &[u8]) -> Result<(), EncodeError> {
        if frame.len() > MAX_BODY + 2 {
            return Err(EncodeError::Overflow);
        }
        let start = self.arena.len();
        self.arena.extend_from_slice(frame);
        self.push_span(session, start)
    }

    /// Queues one packet of a raw port: the frame `[size: u16][bytes]`, where `size` is the number
    /// of bytes + 2. The raw crypt puts only `bytes` on the socket. An empty packet or a packet of
    /// more than [`MAX_RAW_BODY`] bytes is an error. On error nothing is queued.
    ///
    /// PDB: the packet loop of `NPChannel::sendMsg` (LobbyDaemon 0x53D0) builds this packet.
    pub fn send_raw(&mut self, session: SessionId, bytes: &[u8]) -> Result<(), EncodeError> {
        if bytes.is_empty() || bytes.len() > MAX_RAW_BODY {
            return Err(EncodeError::Overflow);
        }
        let size = u16::try_from(bytes.len() + 2).map_err(|_| EncodeError::Overflow)?;
        let start = self.arena.len();
        self.arena.extend_from_slice(&size.to_le_bytes());
        self.arena.extend_from_slice(bytes);
        self.push_span(session, start)
    }

    fn push_span(&mut self, session: SessionId, start: usize) -> Result<(), EncodeError> {
        let len = self.arena.len() - start;
        match (u32::try_from(start), u32::try_from(len)) {
            (Ok(start), Ok(len)) => {
                self.actions.push(Action::Send {
                    session,
                    span: Span { start, len },
                });
                Ok(())
            }
            _ => {
                self.arena.truncate(start);
                Err(EncodeError::Overflow)
            }
        }
    }

    /// Queues any action that is not a send.
    pub fn push(&mut self, action: Action<M, J>) {
        self.actions.push(action);
    }

    /// Queues a close. PDB: `Session::Close`.
    pub fn close(&mut self, session: SessionId, mode: CloseMode) {
        self.actions.push(Action::Close { session, mode });
    }

    /// Queues a timer.
    pub fn set_timer(&mut self, token: TimerToken, at: Millis) {
        self.actions.push(Action::SetTimer { token, at });
    }

    /// Queues a timer stop.
    pub fn cancel_timer(&mut self, token: TimerToken) {
        self.actions.push(Action::CancelTimer { token });
    }

    /// Queues a message.
    pub fn post(&mut self, to: Address, msg: M) {
        self.actions.push(Action::Post { to, msg });
    }

    /// Queues blocking work.
    pub fn job(&mut self, job: J) {
        self.actions.push(Action::Job { job });
    }

    /// Gives each action to `f` in push order, then clears the outbox.
    /// The arena keeps its memory for the next event.
    pub fn drain_with(&mut self, mut f: impl FnMut(ActionRef<'_, M, J>)) {
        let arena = &self.arena;
        for a in self.actions.drain(..) {
            match a {
                Action::Send { session, span } => {
                    let s = span.start as usize;
                    let frame = arena.get(s..s + span.len as usize).unwrap_or(&[]);
                    f(ActionRef::Send { session, frame });
                }
                other => f(ActionRef::Other(other)),
            }
        }
        self.arena.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::session;
    use crate::wire::EncodeError;

    #[test]
    fn send_rolls_back_on_error() {
        let mut out: Outbox<(), ()> = Outbox::new();
        out.send_with(session(1), 7, |w| w.u32(5).map(|_| ())).unwrap();
        let err = out.send_with(session(1), 8, |w| {
            w.u8(1)?;
            Err(EncodeError::Overflow)
        });
        assert_eq!(err, Err(EncodeError::Overflow));
        assert_eq!(out.len(), 1);
        let mut frames = Vec::new();
        out.drain_with(|a| {
            if let ActionRef::Send { frame, .. } = a {
                frames.push(frame.to_vec());
            }
        });
        assert_eq!(frames, vec![vec![7, 0, 5, 0, 0, 0]]);
        assert!(out.is_empty());
    }

    #[test]
    fn send_raw_makes_size_and_bytes_and_keeps_the_3998_limit() {
        let mut out: Outbox<(), ()> = Outbox::new();
        assert_eq!(out.send_raw(session(1), &[]), Err(EncodeError::Overflow));
        assert_eq!(out.send_raw(session(1), &[0; 3999]), Err(EncodeError::Overflow));
        assert!(out.is_empty());
        out.send_raw(session(1), &[0x41]).unwrap();
        out.send_raw(session(1), &[7; 3998]).unwrap();
        let mut frames = Vec::new();
        out.drain_with(|a| {
            if let ActionRef::Send { frame, .. } = a {
                frames.push(frame.to_vec());
            }
        });
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0], [3, 0, 0x41]);
        assert_eq!(frames[1].len(), 4000);
        assert_eq!(frames[1][..2], 4000u16.to_le_bytes());
    }

    #[test]
    fn drain_keeps_push_order() {
        let mut out: Outbox<u8, ()> = Outbox::new();
        out.post(Address::AllShards, 1);
        out.send_frame(session(2), &[1, 0]).unwrap();
        out.close(session(2), CloseMode::Graceful);
        let mut kinds = Vec::new();
        out.drain_with(|a| {
            kinds.push(match a {
                ActionRef::Send { .. } => "send",
                ActionRef::Other(Action::Post { .. }) => "post",
                ActionRef::Other(Action::Close { .. }) => "close",
                ActionRef::Other(_) => "other",
            });
        });
        assert_eq!(kinds, ["post", "send", "close"]);
    }
}
