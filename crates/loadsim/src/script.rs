//! The behaviour of the fake peers: clients ([`ClientScript`]) and daemon
//! links ([`LinkScript`]).
//!
//! A script is one shared object (`Arc`). It keeps the data of each session in
//! [`ClientScript::State`]. A script gets a [`ClientCx`] and gives orders with
//! it: send a packet, wake later, close, connect again.
//!
//! ```
//! use loadsim::script::{ClientCx, ClientScript};
//!
//! /// Sends one packet at each second.
//! struct Beat;
//! impl ClientScript for Beat {
//!     type State = u32; // The count of replies.
//!     fn on_open(&self, _n: &mut u32, cx: &mut ClientCx<'_>) {
//!         cx.wake_in(1000);
//!     }
//!     fn on_wake(&self, _n: &mut u32, cx: &mut ClientCx<'_>) {
//!         cx.send_bytes(7, &[1, 2, 3]);
//!         cx.wake_in(1000);
//!     }
//!     fn on_reply(&self, n: &mut u32, _cx: &mut ClientCx<'_>, _cmd: u16, _body: &[u8]) {
//!         *n += 1;
//!     }
//! }
//! ```

use contract::{CloseReason, EncodeError, LinkId, Millis, SessionId, Writer};

use contract::wire::MAX_BODY;

/// The largest wire frame: a header of 2 bytes and 4000 bytes of data.
/// PDB: `PacketCrypt::_MaxSize` is 4000.
pub const MAX_WIRE: usize = 4002;

/// A small random generator (xorshift64*). Each shard has one, so a run with the
/// same seed gives the same client behaviour.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// Makes a generator. A seed of 0 is changed to a fixed value.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    /// The next value.
    pub const fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value in `0..n`. Gives 0 when `n` is 0.
    pub const fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }
}

/// Packets from the fake peers to the service. The service gets them in the next tick.
#[derive(Debug, Default)]
pub(crate) struct PacketQueue {
    /// (sender, command, start in `arena`, length). `None` for the command =
    /// the bytes are one wire frame ([`ClientCx::send_wire`]).
    pub(crate) items: Vec<(SessionId, Option<u16>, usize, usize)>,
    pub(crate) arena: Vec<u8>,
}

impl PacketQueue {
    pub(crate) fn clear(&mut self) {
        self.items.clear();
        self.arena.clear();
    }

    pub(crate) fn push_with(
        &mut self,
        session: SessionId,
        cmd: u16,
        body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        let start = self.arena.len();
        if let Err(e) = body(&mut Writer::new(&mut self.arena, MAX_BODY)) {
            self.arena.truncate(start);
            return Err(e);
        }
        self.items
            .push((session, Some(cmd), start, self.arena.len() - start));
        Ok(())
    }

    /// Adds one wire frame. Gives false for a frame above [`MAX_WIRE`].
    pub(crate) fn push_wire(&mut self, session: SessionId, wire: &[u8]) -> bool {
        if wire.len() > MAX_WIRE {
            return false;
        }
        let start = self.arena.len();
        self.arena.extend_from_slice(wire);
        self.items.push((session, None, start, wire.len()));
        true
    }

    pub(crate) fn body(&self, start: usize, len: usize) -> &[u8] {
        self.arena.get(start..start + len).unwrap_or(&[])
    }
}

/// The orders of one script call. The simulator applies them after the call.
#[derive(Debug, Default)]
pub(crate) struct ClientOps {
    pub(crate) wakes: Vec<u64>,
    pub(crate) close: bool,
    pub(crate) reconnect_in: Option<u64>,
    pub(crate) failures: u64,
    pub(crate) sent: u64,
}

/// What a client script can see and do in one call.
#[derive(Debug)]
pub struct ClientCx<'a> {
    /// The simulated time.
    pub now: Millis,
    /// The number of this client in the run: `0..sessions`. It stays the same after a reconnect.
    pub index: u64,
    /// The session id that the service sees.
    pub session: SessionId,
    pub(crate) rng: &'a mut Rng,
    pub(crate) queue: &'a mut PacketQueue,
    pub(crate) ops: &'a mut ClientOps,
}

impl ClientCx<'_> {
    /// Sends one packet to the service. The service gets it in the next tick.
    /// A body that is too large counts as a script failure.
    pub fn send(&mut self, cmd: u16, body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>) {
        match self.queue.push_with(self.session, cmd, body) {
            Ok(()) => self.ops.sent += 1,
            Err(_) => self.ops.failures += 1,
        }
    }

    /// Sends one packet with a ready body.
    pub fn send_bytes(&mut self, cmd: u16, body: &[u8]) {
        self.send(cmd, |w| w.put(body).map(|_| ()));
    }

    /// Sends one wire frame (header and crypted data) to the service. Use it
    /// in a run with a wire format ([`crate::sim::ServiceSpec::with_wire`]):
    /// the simulator decrypts the frame with the crypt of the session, as
    /// `net` does. A frame that is too large counts as a script failure.
    pub fn send_wire(&mut self, wire: &[u8]) {
        if self.queue.push_wire(self.session, wire) {
            self.ops.sent += 1;
        } else {
            self.ops.failures += 1;
        }
    }

    /// Asks for [`ClientScript::on_wake`] after `delay_ms`. The shortest delay is one tick.
    pub fn wake_in(&mut self, delay_ms: u64) {
        self.ops.wakes.push(delay_ms);
    }

    /// Closes the socket from the client side. The service gets `Event::Closed`
    /// with `CloseReason::Remote`. The script gets no `on_closed` call for its own close.
    pub fn close(&mut self) {
        self.ops.close = true;
    }

    /// Connects again after `delay_ms`, with a new session id and a new state.
    /// Use it together with [`ClientCx::close`] or in [`ClientScript::on_closed`].
    pub fn reconnect_in(&mut self, delay_ms: u64) {
        self.ops.reconnect_in = Some(delay_ms);
    }

    /// Counts one failure: the service did something that the script did not expect.
    /// The report shows the sum. A run with failures is not a clean run.
    pub fn fail(&mut self) {
        self.ops.failures += 1;
    }

    /// A random value.
    pub fn rand(&mut self) -> u64 {
        self.rng.next_u64()
    }

    /// A random value in `0..n`.
    pub fn rand_below(&mut self, n: u64) -> u64 {
        self.rng.below(n)
    }
}

/// The behaviour of the fake clients.
pub trait ClientScript: Send + Sync + 'static {
    /// The data of one client. A reconnect makes a new value.
    type State: Default + Send + 'static;

    /// The socket is open. The service has handled `Event::Accepted`.
    fn on_open(&self, state: &mut Self::State, cx: &mut ClientCx<'_>);

    /// The service sent one packet to this client. A run with a wire format
    /// calls [`ClientScript::on_wire`] and not this function.
    fn on_reply(&self, state: &mut Self::State, cx: &mut ClientCx<'_>, cmd: u16, body: &[u8]);

    /// The service sent one wire frame to this client (a run with a wire
    /// format only). The script decrypts it with the client side of the crypt.
    /// The default counts one failure: the script cannot read wire frames.
    fn on_wire(&self, _state: &mut Self::State, cx: &mut ClientCx<'_>, _wire: &[u8]) {
        cx.fail();
    }

    /// A [`ClientCx::wake_in`] time has come.
    fn on_wake(&self, _state: &mut Self::State, _cx: &mut ClientCx<'_>) {}

    /// The service closed the socket.
    fn on_closed(&self, _state: &mut Self::State, _cx: &mut ClientCx<'_>, _reason: CloseReason) {}

    /// True when the client is in its goal state (for example logged in). The
    /// report counts these clients at the end of the run.
    fn is_ready(&self, _state: &Self::State) -> bool {
        true
    }
}

/// What a link script can do in one call.
#[derive(Debug)]
pub struct LinkCx<'a> {
    /// The simulated time.
    pub now: Millis,
    /// The session id of the link.
    pub session: SessionId,
    pub(crate) queue: &'a mut PacketQueue,
    pub(crate) failures: &'a mut u64,
}

impl LinkCx<'_> {
    /// Sends one packet from the fake daemon to the service.
    pub fn send(&mut self, cmd: u16, body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>) {
        if self.queue.push_with(self.session, cmd, body).is_err() {
            *self.failures += 1;
        }
    }

    /// Counts one failure.
    pub fn fail(&mut self) {
        *self.failures += 1;
    }
}

/// The behaviour of the fake daemons at the far end of outgoing links
/// (`Action::Connect`). A gate core needs one: it sends each client request to
/// its daemon.
pub trait LinkScript: Send + Sync + 'static {
    /// True when the connect works. The service then gets `Event::Connected`,
    /// else `Event::ConnectFailed`.
    fn connect(&self, link: LinkId) -> bool;

    /// The service sent one packet on the link.
    fn on_packet(&self, link: LinkId, cx: &mut LinkCx<'_>, cmd: u16, body: &[u8]);
}

/// A link script for services with no outgoing links: each connect fails.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLinks;

impl LinkScript for NoLinks {
    fn connect(&self, _link: LinkId) -> bool {
        false
    }

    fn on_packet(&self, _link: LinkId, _cx: &mut LinkCx<'_>, _cmd: u16, _body: &[u8]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_same_seed_gives_same_values() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        assert!((0..100).all(|_| a.next_u64() == b.next_u64()));
        assert_ne!(Rng::new(0).next_u64(), 0);
        assert_eq!(a.below(0), 0);
        assert!((0..100).all(|_| a.below(10) < 10));
    }

    #[test]
    fn push_with_rolls_back_a_body_that_is_too_large() {
        let mut q = PacketQueue::default();
        let s = contract::testing::session(1);
        q.push_with(s, 1, |w| w.u32(9).map(|_| ())).unwrap();
        assert!(
            q.push_with(s, 2, |w| w.put(&[0; MAX_BODY + 1]).map(|_| ()))
                .is_err()
        );
        assert_eq!(q.items.len(), 1);
        assert_eq!(q.arena.len(), 4);
        assert_eq!(q.body(0, 4), &[9, 0, 0, 0]);
    }
}
