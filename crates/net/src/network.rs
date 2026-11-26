//! The stack of one shard. PDB: `Network` (`source\Network.cpp`), and the
//! receive and close paths of `Session` (`source\Session.cpp`).

use crate::config::NetConfig;
use crate::error::NetError;
use crate::idle_watcher::{IdleState, IdleWatcher};
use crate::port::SessionList;
use crate::session::{Session, SessionOwner};
use contract::action::{Action, ActionRef, CloseMode, Outbox};
use contract::id::{LinkId, ListenerId, SessionId, ShardId, TimerToken};
use contract::service::{CloseReason, Cx, Event, Frame, Origin, Service, ShardInfo};
use contract::stack::{IoAction, IoCx, IoOutbox, Stack};
use contract::time::Millis;
use core::fmt;
use core::mem;
use core::net::SocketAddr;
use std::collections::VecDeque;
use std::sync::Arc;

// LIFT: no C++ source. The limit of empty buffers that the shard keeps for
// unfinished frames. More buffers go back to the allocator.
const BUFFER_POOL_MAX: usize = 256;

/// The session layer of one shard: session table, frame split, crypt, limits
/// and idle watch around one core `S`.
///
/// `Net` has no sockets. The runtime calls the [`Stack`] methods and reads the
/// [`IoAction`] list.
pub struct Net<S: Service> {
    core: S,
    /// The actions of the core for one event. Empty between events.
    outbox: Outbox<S::Msg, S::Job>,
    network: Network,
    /// The one read buffer of the shard. A crypt decrypts in place, so the
    /// bytes of the runtime come here first.
    read_buffer: Vec<u8>,
    /// The second buffer for a crypt that cannot decrypt in place.
    scratch: Vec<u8>,
}

impl<S: Service> fmt::Debug for Net<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Net")
            .field("session_count", &self.session_count())
            .finish_non_exhaustive()
    }
}

/// The part of [`Net`] that does not know the core type.
struct Network {
    config: Arc<NetConfig>,
    sessions: SessionList,
    /// PDB: `Port::_sessionCount`, one for each listener of the config.
    listener_session_count: Vec<u32>,
    /// The sum of `listener_session_count`.
    accepted_session_count: u32,
    /// The number of link sessions.
    link_session_count: u32,
    /// PDB: `Session::_connectCount`, one for each link of the config.
    link_connect_count: Vec<u32>,
    idle_watcher: IdleWatcher,
    /// Sessions that `net` closed. The core gets one `Closed` event for each.
    closed: VecDeque<(SessionId, CloseReason)>,
    /// Sessions that hit the frame limit. The next tick handles their rest.
    postponed: Vec<SessionId>,
    /// Empty buffers for unfinished frames.
    buffer_pool: Vec<Vec<u8>>,
}

impl<S: Service> Net<S> {
    /// Makes the stack of one shard around a core.
    #[must_use]
    pub fn new(config: Arc<NetConfig>, core: S) -> Self {
        let listeners = config.listeners.len();
        let links = config.links.len();
        Self {
            core,
            outbox: Outbox::new(),
            network: Network {
                config,
                sessions: SessionList::default(),
                listener_session_count: vec![0; listeners],
                accepted_session_count: 0,
                link_session_count: 0,
                link_connect_count: vec![0; links],
                idle_watcher: IdleWatcher::default(),
                closed: VecDeque::new(),
                postponed: Vec::new(),
                buffer_pool: Vec::new(),
            },
            read_buffer: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Makes the core with `Service::new`, then the stack.
    #[must_use]
    pub fn with_service(config: Arc<NetConfig>, service_config: &S::Config, shard: ShardInfo) -> Self {
        Self::new(config, S::new(service_config, shard))
    }

    /// The core.
    #[must_use]
    pub fn core(&self) -> &S {
        &self.core
    }

    /// The core, for tests and host commands.
    #[must_use]
    pub fn core_mut(&mut self) -> &mut S {
        &mut self.core
    }

    /// The number of open sessions (accepted and link).
    #[must_use]
    pub fn session_count(&self) -> u32 {
        self.network.accepted_session_count + self.network.link_session_count
    }

    /// True when the id names an open session of this shard.
    #[must_use]
    pub fn is_open(&mut self, session: SessionId) -> bool {
        self.network.sessions.get_session(session).is_some()
    }

    /// The bytes that the session keeps for an unfinished frame.
    #[must_use]
    pub fn pending_bytes(&mut self, session: SessionId) -> usize {
        self.network
            .sessions
            .get_session(session)
            .map_or(0, |s| s.recv_buffer.len())
    }

    /// Gives one event to the core, then settles its actions.
    fn dispatch(&mut self, io: &mut IoCx<'_, S::Msg, S::Job>, event: Event<'_, S::Msg>) {
        dispatch(&mut self.core, &mut self.outbox, &mut self.network, io, event);
    }

    /// Moves the kept bytes of a session and `data` into the read buffer.
    /// Returns false for a stale id.
    fn load(&mut self, session: SessionId, data: &[u8]) -> bool {
        let Some(s) = self.network.sessions.get_session(session) else {
            return false;
        };
        self.read_buffer.clear();
        if s.recv_buffer.capacity() != 0 {
            let mut kept = mem::take(&mut s.recv_buffer);
            self.read_buffer.extend_from_slice(&kept);
            kept.clear();
            if self.network.buffer_pool.len() < BUFFER_POOL_MAX {
                self.network.buffer_pool.push(kept);
            }
        }
        self.read_buffer.extend_from_slice(data);
        true
    }

    /// PDB: `Session::handlePacket` (CacheGate 0xF750). Splits the read buffer
    /// into frames and gives each one to the core.
    fn handle_packet(&mut self, io: &mut IoCx<'_, S::Msg, S::Job>, session: SessionId) {
        let Self {
            core,
            outbox,
            network,
            read_buffer,
            scratch,
        } = self;
        let max_frame_size = network.config.max_frame_size;
        let mut offset = 0usize;
        let mut frames = 0u32;
        // Ok(true): the frame limit stopped the loop. Ok(false): the loop needs more bytes.
        let result = loop {
            // The core can close the session or change its crypt in each
            // round, so the loop looks the session up again.
            let Some(s) = network.sessions.get_session(session) else {
                // The session closed. The rest of the bytes has no owner.
                return;
            };
            let Some(rest) = read_buffer.get_mut(offset..) else {
                break Ok(false);
            };
            // PDB: `while (_minPacketSize <= recvdSize - offset)`. The C++ copies the value from
            // `PacketBufferHandler::MinimalPacketSize` at accept; here the crypt of the session gives it.
            if rest.is_empty() || rest.len() < s.crypt.minimal_packet_size() {
                break Ok(false);
            }
            // PDB: `PacketBufferHandler::ToPacket`: below 0 is a fault, 0 is "wait".
            let len = match s.crypt.frame_len(rest) {
                Err(e) => break Err(NetError::header(e)),
                Ok(None) => break Ok(false),
                Ok(Some(0)) => break Err(NetError::EmptyFrame),
                Ok(Some(len)) => len,
            };
            if len > max_frame_size {
                break Err(NetError::InvalidReceivedSize {
                    size: len,
                    max: max_frame_size,
                });
            }
            let Some(wire) = rest.get_mut(..len) else {
                break Ok(false);
            };
            if s.max_frames_per_received != 0 && frames >= s.max_frames_per_received {
                break Ok(true);
            }
            frames += 1;
            offset += len;
            let plain = match s.crypt.decrypt(wire, scratch) {
                Ok(plain) => plain,
                Err(e) => break Err(NetError::decrypt(e)),
            };
            let Some(frame) = Frame::parse(plain) else {
                break Err(NetError::NoCommand);
            };
            dispatch(core, outbox, network, io, Event::Packet { session, frame });
        };
        let rest = read_buffer.get(offset..).unwrap_or(&[]);
        let result = match result {
            // A rest of this size can never become a complete frame.
            Ok(false) if rest.len() >= max_frame_size => Err(NetError::InvalidReceivedSize {
                size: rest.len(),
                max: max_frame_size,
            }),
            // The session keeps a fixed size. A peer that sends more frames
            // than the limit and more bytes than one buffer is a flood.
            Ok(true) if rest.len() >= max_frame_size => Err(NetError::TooManyFrames { max: frames }),
            other => other,
        };
        match result {
            Ok(postpone) => network.keep(session, rest, postpone),
            Err(e) => {
                // PDB: `Session::handlePacket` gives false and the caller closes the session.
                tracing::warn!(session = %session, "{e}");
                network.close_session(io.out, session, CloseMode::Abort, CloseReason::BadFrame);
                settle(core, outbox, network, io);
            }
        }
    }
}

/// Gives one event to the core, then settles its actions.
fn dispatch<S: Service>(
    core: &mut S,
    outbox: &mut Outbox<S::Msg, S::Job>,
    network: &mut Network,
    io: &mut IoCx<'_, S::Msg, S::Job>,
    event: Event<'_, S::Msg>,
) {
    let mut cx = Cx {
        now: io.now,
        wall: io.wall,
        shard: io.shard,
        entropy: &mut *io.entropy,
        out: &mut *outbox,
    };
    core.handle(&mut cx, event);
    settle(core, outbox, network, io);
}

/// Moves the actions of the core to the runtime. Gives the core one `Closed`
/// event for each session that `net` closed, until no action is left.
fn settle<S: Service>(
    core: &mut S,
    outbox: &mut Outbox<S::Msg, S::Job>,
    network: &mut Network,
    io: &mut IoCx<'_, S::Msg, S::Job>,
) {
    loop {
        network.flush(outbox, io.out);
        let Some((session, reason)) = network.closed.pop_front() else {
            break;
        };
        let mut cx = Cx {
            now: io.now,
            wall: io.wall,
            shard: io.shard,
            entropy: &mut *io.entropy,
            out: &mut *outbox,
        };
        core.handle(&mut cx, Event::Closed { session, reason });
    }
}

impl Network {
    /// PDB: `Port::makeSession` (CacheGate 0x19420) with the limit checks.
    fn make_session(&mut self, now: Millis, shard: ShardId, owner: Owner) -> Result<SessionId, NetError> {
        let Self {
            config,
            sessions,
            listener_session_count,
            accepted_session_count,
            link_session_count,
            ..
        } = self;
        let (crypt, owner, max_frames_per_received, idle_watch) = match owner {
            Owner::Listener(id) => {
                let (index, listener) = config.listener(id).ok_or(NetError::UnknownPort(id.0))?;
                let count = listener_session_count
                    .get(index as usize)
                    .copied()
                    .unwrap_or(u32::MAX);
                // PDB: `_sessionCount >= _maxSession`.
                if count >= listener.max_session {
                    return Err(NetError::SessionListFull {
                        max: listener.max_session,
                    });
                }
                if *accepted_session_count >= config.max_session {
                    return Err(NetError::SessionListFull {
                        max: config.max_session,
                    });
                }
                (
                    &listener.crypt,
                    SessionOwner::Listener(index),
                    listener.max_frames_per_received,
                    listener.idle.is_some(),
                )
            }
            Owner::Link(id) => {
                let (index, link) = config.link(id).ok_or(NetError::UnknownPort(id.0))?;
                (
                    &link.crypt,
                    SessionOwner::Link(index),
                    link.max_frames_per_received,
                    false,
                )
            }
        };
        let id = sessions
            .make_session(shard, |id| Session {
                id,
                crypt: crypt(),
                recv_buffer: Vec::new(),
                // PDB: `Session::Accept` (CacheGate 0xE7C0) sets `_lastRecvTime` and BUSY.
                last_recv_time: now,
                owner,
                max_frames_per_received,
                idle_state: if idle_watch {
                    IdleState::BUSY
                } else {
                    IdleState::NOT_AVAILABLE
                },
                idle_watch,
                postponed: false,
            })
            .ok_or(NetError::SessionListFull { max: u32::MAX })?;
        match owner {
            SessionOwner::Listener(index) => {
                if let Some(count) = listener_session_count.get_mut(index as usize) {
                    *count += 1;
                }
                *accepted_session_count += 1;
            }
            SessionOwner::Link(_) => *link_session_count += 1,
        }
        tracing::trace!(session = %id, "[session], created");
        Ok(id)
    }

    /// PDB: `Port::RemoveSession`. Returns false for a stale id.
    fn remove_session(&mut self, id: SessionId) -> bool {
        let Some(session) = self.sessions.remove_session(id) else {
            return false;
        };
        match session.owner {
            SessionOwner::Listener(index) => {
                if let Some(count) = self.listener_session_count.get_mut(index as usize) {
                    *count = count.saturating_sub(1);
                }
                self.accepted_session_count = self.accepted_session_count.saturating_sub(1);
            }
            SessionOwner::Link(_) => self.link_session_count = self.link_session_count.saturating_sub(1),
        }
        let mut buffer = session.recv_buffer;
        if buffer.capacity() != 0 && self.buffer_pool.len() < BUFFER_POOL_MAX {
            buffer.clear();
            self.buffer_pool.push(buffer);
        }
        tracing::trace!(session = %id, "[session], removed");
        true
    }

    /// PDB: `Session::close` (CacheGate 0xEE90), for a close that starts here
    /// (core action, bad frame, idle). The slot is free at once. The core gets
    /// its `Closed` event from [`settle`].
    fn close_session<M, J>(
        &mut self,
        out: &mut IoOutbox<M, J>,
        session: SessionId,
        mode: CloseMode,
        reason: CloseReason,
    ) {
        if !self.remove_session(session) {
            return;
        }
        out.actions.push(IoAction::Close { session, mode });
        self.closed.push_back((session, reason));
    }

    /// Keeps the rest of the read buffer in the session.
    fn keep(&mut self, session: SessionId, rest: &[u8], postpone: bool) {
        let Some(s) = self.sessions.get_session(session) else {
            return;
        };
        if !rest.is_empty() {
            if s.recv_buffer.capacity() == 0
                && let Some(buffer) = self.buffer_pool.pop()
            {
                s.recv_buffer = buffer;
            }
            s.recv_buffer.extend_from_slice(rest);
        }
        if postpone && !s.postponed {
            s.postponed = true;
            self.postponed.push(session);
        }
    }

    /// Changes the actions of the core into actions for the runtime, in push order.
    fn flush<M, J>(&mut self, outbox: &mut Outbox<M, J>, out: &mut IoOutbox<M, J>) {
        outbox.drain_with(|action| match action {
            ActionRef::Send { session, frame } => self.send(out, session, frame),
            ActionRef::Other(Action::SetCrypt { session, crypt }) => {
                if let Some(s) = self.sessions.get_session(session) {
                    s.crypt = crypt;
                }
            }
            ActionRef::Other(Action::Close { session, mode }) => {
                self.close_session(out, session, mode, CloseReason::Local);
            }
            ActionRef::Other(Action::Connect { link }) => out.actions.push(IoAction::Connect { link }),
            ActionRef::Other(Action::SetTimer { token, at }) => {
                out.actions.push(IoAction::SetTimer { token, at });
            }
            ActionRef::Other(Action::CancelTimer { token }) => {
                out.actions.push(IoAction::CancelTimer { token });
            }
            ActionRef::Other(Action::Post { to, msg }) => out.actions.push(IoAction::Post { to, msg }),
            ActionRef::Other(Action::Job { job }) => out.actions.push(IoAction::Job { job }),
            ActionRef::Other(Action::SendRaw { session, wire }) => self.send_raw(out, session, &wire),
            ActionRef::Other(Action::CloseListener { listener }) => {
                out.actions.push(IoAction::CloseListener { listener });
            }
            ActionRef::Other(Action::StopReconnect { link }) => {
                out.actions.push(IoAction::StopReconnect { link })
            }
            ActionRef::Other(Action::Shutdown) => out.actions.push(IoAction::Shutdown),
            // `Outbox::drain_with` gives each send as `ActionRef::Send`.
            ActionRef::Other(Action::Send { .. }) => debug_assert!(false, "send without its frame"),
        });
    }

    /// PDB: `Session::send` (CacheGate 0xFE90). Encrypts one plain frame into
    /// the arena of the runtime.
    fn send<M, J>(&mut self, out: &mut IoOutbox<M, J>, session: SessionId, frame: &[u8]) {
        let Some(s) = self.sessions.get_session(session) else {
            // The C++ line is an error. Here a core can send to a session that
            // it closed in the same event, so the level is debug.
            tracing::debug!(session = %session, "[session], cannot send packet; not connected");
            return;
        };
        if let Err(e) = out.write_with(session, |arena| s.crypt.encrypt(frame, arena)) {
            // The frame is dropped. `write_with` removed its bytes.
            tracing::error!(session = %session, "{}", NetError::Encrypt(e.code));
        }
    }

    /// Queues wire bytes that the core encrypted before. The session crypt does
    /// not see them.
    fn send_raw<M, J>(&mut self, out: &mut IoOutbox<M, J>, session: SessionId, wire: &[u8]) {
        if self.sessions.get_session(session).is_none() {
            tracing::debug!(session = %session, "[session], cannot send packet; not connected");
            return;
        }
        let ok: Result<(), core::convert::Infallible> = out.write_with(session, |arena| {
            arena.extend_from_slice(wire);
            Ok(())
        });
        let Ok(()) = ok;
    }

    /// PDB: `IdleStateTable::scan` (LobbyGate 0x24DF0), for all listeners with an idle rule.
    fn scan<M, J>(&mut self, now: Millis, out: &mut IoOutbox<M, J>) {
        for slot in 0..self.sessions.slot_count() {
            let Some(s) = self.sessions.session_at(slot) else {
                continue;
            };
            let SessionOwner::Listener(index) = s.owner else {
                continue;
            };
            let Some(idle) = self.config.listeners.get(index as usize).and_then(|l| l.idle) else {
                continue;
            };
            if !s.idle_state.scan(s.last_recv_time, now, idle.max_idle_time_ms()) {
                continue;
            }
            let (id, last_recv) = (s.id, s.last_recv_time.as_i64());
            if idle.disconnect {
                tracing::error!(
                    "[idlewatcher], close idle session, id: 0x{:X}, last recv: {}, current: {}",
                    id.raw(),
                    last_recv,
                    now.as_i64()
                );
                // PDB: `Network::CloseSession(sessionId, true)`: a forced close.
                self.close_session(out, id, CloseMode::Abort, CloseReason::Idle);
            } else {
                tracing::error!(
                    "[idlewatcher], idle session; don't close, id: 0x{:X}, last recv: {}, current: {}",
                    id.raw(),
                    last_recv,
                    now.as_i64()
                );
            }
        }
    }
}

/// The source of a new session, by its public id.
#[derive(Clone, Copy)]
enum Owner {
    Listener(ListenerId),
    Link(LinkId),
}

impl<S: Service> Stack for Net<S> {
    type Msg = S::Msg;
    type Job = S::Job;

    fn start(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>) {
        // PDB: `IdleWatcher::run` (LobbyGate 0x24FF0): the first scan comes one wait after the start.
        self.network.idle_watcher.run(io.now);
        self.dispatch(io, Event::Start);
    }

    /// PDB: `Session::Accept` (CacheGate 0xE7C0).
    fn accept(
        &mut self,
        io: &mut IoCx<'_, Self::Msg, Self::Job>,
        listener: ListenerId,
        peer: SocketAddr,
    ) -> Option<SessionId> {
        let session = match self
            .network
            .make_session(io.now, io.shard.id, Owner::Listener(listener))
        {
            Ok(session) => session,
            Err(e) => {
                tracing::error!(listener = listener.0, "{e}");
                return None;
            }
        };
        // PARITY: the core can refuse the session with a close in this event
        // (PDB: `OnAccept` gives false). The id still goes to the runtime: the
        // `Write` and `Close` actions of this call name it.
        self.dispatch(
            io,
            Event::Accepted {
                session,
                listener,
                peer,
            },
        );
        Some(session)
    }

    /// PDB: `Session::HandleEvent` (CacheGate 0xF1C0), connect branch.
    fn connected(
        &mut self,
        io: &mut IoCx<'_, Self::Msg, Self::Job>,
        link: LinkId,
        _peer: SocketAddr,
    ) -> Option<SessionId> {
        let session = match self.network.make_session(io.now, io.shard.id, Owner::Link(link)) {
            Ok(session) => session,
            Err(e) => {
                tracing::error!(link = link.0, "{e}");
                return None;
            }
        };
        // PDB: `OnConnect(this, _firstConnect)`, then `++_connectCount`.
        let first = match self.network.config.link(link) {
            Some((index, _)) => match self.network.link_connect_count.get_mut(index as usize) {
                Some(count) => {
                    let first = *count == 0;
                    *count = count.saturating_add(1);
                    first
                }
                None => true,
            },
            None => true,
        };
        self.dispatch(io, Event::Connected { session, link, first });
        Some(session)
    }

    fn connect_failed(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, link: LinkId) {
        self.dispatch(io, Event::ConnectFailed { link });
    }

    /// PDB: `Session::HandleEvent` (CacheGate 0xF1C0), receive branch.
    fn received(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, session: SessionId, data: &[u8]) {
        let Some(s) = self.network.sessions.get_session(session) else {
            tracing::trace!(session = %session, "[session], bytes for a closed session");
            return;
        };
        // PDB: `_lastRecvTime = now` and the idle state BUSY, for each read with bytes.
        s.last_recv_time = io.now;
        if s.idle_watch {
            s.idle_state = IdleState::BUSY;
        }
        if self.load(session, data) {
            self.handle_packet(io, session);
        }
    }

    /// PDB: `Session::HandleFailedEvent` (CacheGate 0xF5D0).
    fn closed(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, session: SessionId, reason: CloseReason) {
        // A stale id: `net` closed the session before, and the core has its event.
        if self.network.remove_session(session) {
            self.dispatch(io, Event::Closed { session, reason });
        }
    }

    fn timer(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, token: TimerToken) {
        self.dispatch(io, Event::Timer { token });
    }

    fn message(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>, from: Origin, msg: Self::Msg) {
        self.dispatch(io, Event::Message { from, msg });
    }

    fn tick(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>) {
        if self.network.idle_watcher.run(io.now) {
            self.network.scan(io.now, io.out);
            settle(&mut self.core, &mut self.outbox, &mut self.network, io);
        }
        if self.network.postponed.is_empty() {
            return;
        }
        let mut postponed = mem::take(&mut self.network.postponed);
        for session in postponed.drain(..) {
            if let Some(s) = self.network.sessions.get_session(session) {
                s.postponed = false;
            }
            if self.load(session, &[]) {
                self.handle_packet(io, session);
            }
        }
        // Keep the larger list, so the steady state does not allocate.
        postponed.append(&mut self.network.postponed);
        self.network.postponed = postponed;
    }

    fn stop(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>) {
        self.dispatch(io, Event::Stop);
    }
}
