//! `SharedChannel.cpp`: one link to a peer daemon, or one accepted peer.
//!
//! The C++ `SharedChannel` owns a `RawChannel`, and the raw channel owns the
//! BloodLib `Session`. Here the channel keeps only the [`SessionId`]. The
//! core gives the events to the channel:
//!
//! | Core event | Call |
//! | --- | --- |
//! | (start) | [`SharedChannel::connect`] pushes `Action::Connect`. |
//! | `Event::Connected { link, .. }` | [`SharedChannel::on_connect`] |
//! | `Event::Accepted` + hello ok | [`SharedChannel::accept`] |
//! | `Event::Closed` | [`SharedChannel::on_close`] |

use contract::wire::{Command, Encode};
use contract::{Action, CloseMode, LinkId, Outbox, SessionId};

/// PDB: `SharedChannel::RawChannel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawChannel {
    /// PDB: `RawChannel::_id`.
    id: u64,
    /// The outgoing link. `None` for an accepted peer.
    // LIFT: replaces the `portId`, `ip`, `portNo`, `timeout` arguments. The host config has them.
    link: Option<LinkId>,
    /// The session, when there is one. PDB: `Channel::GetSession`.
    session: Option<SessionId>,
    /// C++: `session->_state == CONNECTED && socket != INVALID_SOCKET`.
    connected: bool,
    /// False after `StopReconnect` or for a link with no reconnect.
    reconnect: bool,
}

impl RawChannel {
    /// PDB: `SharedChannel::RawChannel::GetId` (SmartCouponDaemon 0x6390).
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// PDB: `Channel::GetSession`.
    #[must_use]
    pub const fn session(&self) -> Option<SessionId> {
        self.session
    }

    /// The outgoing link, when the channel made the connection.
    #[must_use]
    pub const fn link(&self) -> Option<LinkId> {
        self.link
    }

    /// True when the host connects the link again after a close.
    #[must_use]
    pub const fn reconnect(&self) -> bool {
        self.link.is_some() && self.reconnect
    }
}

/// PDB: `SharedChannel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SharedChannel {
    /// PDB: `SharedChannel::_rawChannel`.
    raw_channel: Option<RawChannel>,
}

impl SharedChannel {
    /// A channel with no raw channel.
    #[must_use]
    pub const fn new() -> Self {
        Self { raw_channel: None }
    }

    /// Starts the outgoing connection. Returns false when a channel exists.
    ///
    /// PDB: `SharedChannel::Connect` (SmartCouponDaemon 0x63D0).
    // BUG(fixed): 0x6400: the C++ uses the result of the raw channel allocation
    // with no null check. Fix: no allocation here. Client sees: same.
    // PARITY: `MakeSession` cannot fail here. A connect failure comes later as
    // `Event::ConnectFailed`; the core then calls `on_connect_failed`.
    pub fn connect<M, J>(&mut self, out: &mut Outbox<M, J>, id: u64, link: LinkId, reconnect: bool) -> bool {
        if self.raw_channel.is_some() {
            tracing::error!("== CRASH == [shared-channel], connect fail; channel already exists");
            return false;
        }
        self.raw_channel = Some(RawChannel {
            id,
            link: Some(link),
            session: None,
            connected: false,
            reconnect,
        });
        out.push(Action::Connect { link });
        true
    }

    /// Binds an accepted session. Returns false when `id` is 0 or a channel exists.
    ///
    /// PDB: `SharedChannel::Accept` (SmartCouponDaemon 0x6510).
    // BUG(fixed): 0x6610: no null check after the raw channel allocation.
    // Fix: no allocation here. Client sees: same.
    pub fn accept(&mut self, id: u64, session: SessionId) -> bool {
        if id == 0 || self.raw_channel.is_some() {
            return false;
        }
        self.raw_channel = Some(RawChannel {
            id,
            link: None,
            session: Some(session),
            connected: true,
            reconnect: false,
        });
        true
    }

    /// The core calls this for `Event::Connected` of the link. Returns false
    /// when the link is not the link of this channel.
    // LIFT: no PDB name. The C++ session object keeps this state.
    pub fn on_connect(&mut self, link: LinkId, session: SessionId) -> bool {
        match self.raw_channel.as_mut() {
            Some(raw) if raw.link == Some(link) => {
                raw.session = Some(session);
                raw.connected = true;
                true
            }
            _ => false,
        }
    }

    /// The core calls this for `Event::ConnectFailed` of the link. A link with
    /// no reconnect loses its raw channel.
    // LIFT: no PDB name.
    pub fn on_connect_failed(&mut self, link: LinkId) {
        if let Some(raw) = self.raw_channel
            && raw.link == Some(link)
            && !raw.reconnect
        {
            self.raw_channel = None;
        }
    }

    /// The core calls this for `Event::Closed`. Returns true when `session`
    /// was the session of this channel.
    ///
    /// A link with reconnect keeps the raw channel and waits for the next
    /// `Event::Connected`. All other channels lose the raw channel.
    // LIFT: no PDB name. The C++ does this in `Session` and in the channel destructor.
    pub fn on_close(&mut self, session: SessionId) -> bool {
        match self.raw_channel.as_mut() {
            Some(raw) if raw.session == Some(session) => {
                raw.session = None;
                raw.connected = false;
                if !(raw.link.is_some() && raw.reconnect) {
                    self.raw_channel = None;
                }
                true
            }
            _ => false,
        }
    }

    /// Closes the session with no flush. C++: `session->Close(false)`.
    ///
    /// PDB: `SharedChannel::Close` (SmartCouponDaemon 0x6690).
    pub fn close<M, J>(&mut self, out: &mut Outbox<M, J>) {
        if let Some(session) = self.session() {
            out.close(session, CloseMode::Abort);
        }
    }

    /// Stops the reconnect of the link. C++: `session->StopReconnect()`.
    ///
    /// The host gets `Action::StopReconnect`. The flag stops the reuse of the
    /// raw channel after the next close. An accepted channel has no link: no action.
    ///
    /// PDB: `SharedChannel::StopReconnect` (SmartCouponDaemon 0x6720).
    pub fn stop_reconnect<M, J>(&mut self, out: &mut Outbox<M, J>) {
        if let Some(raw) = self.raw_channel.as_mut() {
            raw.reconnect = false;
            if let Some(link) = raw.link {
                out.push(Action::StopReconnect { link });
            }
        }
    }

    /// PDB: `SharedChannel::IsConnected` (SmartCouponDaemon 0x67B0).
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.raw_channel
            .is_some_and(|raw| raw.session.is_some() && raw.connected)
    }

    /// Sends one packet. Returns false when the channel is not connected or
    /// the packet does not fit in a frame.
    ///
    /// PDB: `SharedChannel::Send` (LobbyDaemon 0x4B70), `SharedChannel::sendV` (LobbyDaemon 0x4C50).
    // BUG(fixed): 0x4C50: the session reference leaks on the not-connected
    // path. Fix: no reference counts. Client sees: same.
    pub fn send<M, J, P: Command + Encode + ?Sized>(&self, out: &mut Outbox<M, J>, packet: &P) -> bool {
        match self.connected_session() {
            Some(session) => out.send(session, packet).is_ok(),
            None => false,
        }
    }

    /// Sends a frame that is already encoded (`[cmd: u16][body]`).
    ///
    /// PDB: `SharedChannel::Send(Packet const*)` (LobbyDaemon 0x4BA0).
    pub fn send_frame<M, J>(&self, out: &mut Outbox<M, J>, frame: &[u8]) -> bool {
        match self.connected_session() {
            Some(session) => out.send_frame(session, frame).is_ok(),
            None => false,
        }
    }

    /// The raw channel. PDB: `SharedChannel::_rawChannel`.
    #[must_use]
    pub const fn raw_channel(&self) -> Option<&RawChannel> {
        self.raw_channel.as_ref()
    }

    /// The channel id, or 0 when there is no raw channel.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.raw_channel.map_or(0, |raw| raw.id)
    }

    /// The session, connected or not.
    #[must_use]
    pub fn session(&self) -> Option<SessionId> {
        self.raw_channel.and_then(|raw| raw.session)
    }

    fn connected_session(&self) -> Option<SessionId> {
        self.raw_channel
            .filter(|raw| raw.connected)
            .and_then(|raw| raw.session)
    }
}

/// The most ids that one [`SharedChannelList`] can hold.
// LIFT: a limit so that a config mistake cannot use much memory. The C++ field `_idsize` is an `int`.
pub const SHARED_CHANNEL_LIST_MAX: u64 = 0x1_0000;

/// A table of channels with ids in one range. PDB: `SharedChannelList`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedChannelList {
    /// PDB: `SharedChannelList::_channels`.
    channels: Vec<Option<SharedChannel>>,
    /// PDB: `SharedChannelList::_idmin`.
    idmin: u64,
    /// PDB: `SharedChannelList::_size`. The number of slots in use.
    size: usize,
}

impl SharedChannelList {
    /// An empty list. Call [`Self::initialize`] before use.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            channels: Vec::new(),
            idmin: 0,
            size: 0,
        }
    }

    /// Makes the slots for ids `idmin..=idmax`.
    ///
    /// PDB: `SharedChannelList::Initialize` (LobbyDaemon 0x4D60).
    /// Returns false when `idmax` is 0, when `idmin > idmax`, when the list
    /// is already initialized, or when the range is larger than
    /// [`SHARED_CHANNEL_LIST_MAX`].
    pub fn initialize(&mut self, idmin: u64, idmax: u64) -> bool {
        if idmax == 0 || idmin > idmax || !self.channels.is_empty() {
            return false;
        }
        let count = idmax - idmin + 1;
        if count > SHARED_CHANNEL_LIST_MAX {
            return false;
        }
        let Ok(count) = usize::try_from(count) else {
            return false;
        };
        self.channels = vec![None; count];
        self.idmin = idmin;
        true
    }

    fn index(&self, id: u64) -> Option<usize> {
        usize::try_from(id.checked_sub(self.idmin)?)
            .ok()
            .filter(|i| *i < self.channels.len())
    }

    /// Puts a channel in the slot of its id.
    ///
    /// PDB: `SharedChannelList::Set` (LobbyDaemon 0x4E20).
    /// Returns false when the id is outside the range or the slot is in use.
    pub fn set(&mut self, channel: SharedChannel) -> bool {
        let Some(slot) = self.index(channel.id()).and_then(|i| self.channels.get_mut(i)) else {
            return false;
        };
        if slot.is_some() {
            return false;
        }
        *slot = Some(channel);
        self.size += 1;
        true
    }

    /// The channel of an id.
    // LIFT: the C++ callers index `_channels` directly.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&SharedChannel> {
        self.index(id)
            .and_then(|i| self.channels.get(i))
            .and_then(Option::as_ref)
    }

    /// The channel of an id, for a change.
    pub fn get_mut(&mut self, id: u64) -> Option<&mut SharedChannel> {
        self.index(id)
            .and_then(|i| self.channels.get_mut(i))
            .and_then(Option::as_mut)
    }

    /// PDB: `SharedChannelList::_size`.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::session;
    use contract::wire::{EncodeError, Writer};
    use contract::{ActionRef, Outbox};

    use super::*;

    struct Ping(u32);
    impl Command for Ping {
        const CMD: u16 = 7;
        const NAME: &'static str = "Test_PingCmd";
    }
    impl Encode for Ping {
        fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
            w.u32(self.0)?;
            Ok(())
        }
    }

    type Out = Outbox<(), ()>;

    fn drain(out: &mut Out) -> Vec<String> {
        let mut v = Vec::new();
        out.drain_with(|a| {
            v.push(match a {
                ActionRef::Send { session, frame } => format!("send {} {frame:?}", session.slot()),
                ActionRef::Other(a) => format!("{a:?}"),
            });
        });
        v
    }

    #[test]
    fn connect_pushes_connect_and_refuses_second() {
        let mut out = Out::new();
        let mut ch = SharedChannel::new();
        assert!(ch.connect(&mut out, 5, LinkId(2), true));
        assert!(!ch.connect(&mut out, 6, LinkId(3), true));
        assert_eq!(drain(&mut out), ["Connect(LinkId(2))"]);
        assert_eq!(ch.id(), 5);
        assert!(!ch.is_connected());
        assert!(!ch.send(&mut out, &Ping(1)));
        assert!(!ch.on_connect(LinkId(9), session(1)));
        assert!(ch.on_connect(LinkId(2), session(1)));
        assert!(ch.is_connected());
        assert!(ch.send(&mut out, &Ping(1)));
        assert_eq!(drain(&mut out), ["send 1 [7, 0, 1, 0, 0, 0]"]);
    }

    #[test]
    fn accept_guards() {
        let mut ch = SharedChannel::new();
        assert!(!ch.accept(0, session(1)));
        assert!(ch.accept(9, session(1)));
        assert!(!ch.accept(9, session(2)));
        assert!(ch.is_connected());
        assert_eq!(ch.session(), Some(session(1)));
        assert_eq!(ch.raw_channel().map(RawChannel::id), Some(9));
    }

    #[test]
    fn on_close_reconnect_link_keeps_channel() {
        let mut out = Out::new();
        let mut ch = SharedChannel::new();
        ch.connect(&mut out, 5, LinkId(2), true);
        ch.on_connect(LinkId(2), session(1));
        assert!(!ch.on_close(session(2)));
        assert!(ch.on_close(session(1)));
        assert!(!ch.is_connected());
        assert_eq!(ch.id(), 5);
        assert!(ch.on_connect(LinkId(2), session(3)));
        drain(&mut out);
        ch.stop_reconnect(&mut out);
        assert_eq!(drain(&mut out), ["StopReconnect(LinkId(2))"]);
        assert!(ch.on_close(session(3)));
        assert_eq!(ch.id(), 0);
    }

    #[test]
    fn on_close_accepted_channel_is_removed() {
        let mut ch = SharedChannel::new();
        ch.accept(9, session(1));
        assert!(ch.on_close(session(1)));
        assert!(ch.raw_channel().is_none());
    }

    #[test]
    fn on_connect_failed_without_reconnect_removes_channel() {
        let mut out = Out::new();
        let mut ch = SharedChannel::new();
        ch.connect(&mut out, 5, LinkId(2), false);
        ch.on_connect_failed(LinkId(1));
        assert_eq!(ch.id(), 5);
        ch.on_connect_failed(LinkId(2));
        assert_eq!(ch.id(), 0);
    }

    #[test]
    fn close_aborts_the_session() {
        let mut out = Out::new();
        let mut ch = SharedChannel::new();
        ch.close(&mut out);
        assert!(out.is_empty());
        ch.accept(9, session(4));
        ch.close(&mut out);
        assert_eq!(drain(&mut out).len(), 1);
        assert!(ch.send_frame(&mut out, &[1, 0, 2]));
        assert_eq!(drain(&mut out), ["send 4 [1, 0, 2]"]);
    }

    #[test]
    fn shared_channel_list_initialize_guards() {
        let mut list = SharedChannelList::new();
        assert!(!list.initialize(0, 0));
        assert!(!list.initialize(5, 4));
        assert!(!list.initialize(0, SHARED_CHANNEL_LIST_MAX));
        assert!(list.initialize(10, 12));
        assert!(!list.initialize(10, 12));
    }

    #[test]
    fn shared_channel_list_set_guards() {
        let mut list = SharedChannelList::new();
        list.initialize(10, 12);
        let mut a = SharedChannel::new();
        a.accept(11, session(1));
        let mut low = SharedChannel::new();
        low.accept(9, session(2));
        let mut high = SharedChannel::new();
        high.accept(13, session(3));
        assert!(list.set(a));
        assert!(!list.set(a));
        assert!(!list.set(low));
        assert!(!list.set(high));
        assert_eq!(list.size(), 1);
        assert_eq!(list.get(11), Some(&a));
        assert!(list.get(10).is_none());
        assert!(list.get(13).is_none());
        assert!(list.get_mut(11).is_some());
    }
}
