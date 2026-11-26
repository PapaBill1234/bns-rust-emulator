//! The I/O backend API. One trait for all systems.
//!
//! A [`Reactor`] is a readiness backend with edge-triggered events:
//!
//! | Rule | Detail |
//! | --- | --- |
//! | Edge | After a "readable" event, the shard reads until `WouldBlock` before it waits for the next event. The same for "writable". |
//! | Hints | An event is a hint. The shard does the call and looks at the result. A late event for a closed socket does no harm. |
//! | Keys | The shard gives a [`Key`] at registration and gets it back in each event. |
//! | Threads | The shard thread owns the reactor. Only the [`Wake`] handle goes to other threads. |
//!
//! [`crate::MioReactor`] is the backend for Linux (epoll) and Windows (IOCP).

use core::net::SocketAddr;
use core::time::Duration;
use std::io;

/// The name that the shard gives to a registered socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub usize);

/// One event from [`Reactor::poll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readiness {
    /// The key of the socket.
    pub key: Key,
    /// A read (or an accept) can make progress.
    pub readable: bool,
    /// A write can make progress, or a connect finished.
    pub writable: bool,
    /// The peer closed, or the socket has an error. The shard reads until the
    /// end to see the reason.
    pub closed: bool,
}

/// Wakes a reactor that waits in [`Reactor::poll`], from any thread.
pub trait Wake: Send + Sync + 'static {
    /// Makes the current or the next `poll` return at once.
    fn wake(&self);
}

/// One I/O backend. See the module text for the rules.
pub trait Reactor: Send + Sized + 'static {
    /// A registered listen socket.
    type Listener;
    /// An accepted socket that is not registered. It can go to another shard.
    type Socket: Send + 'static;
    /// A registered stream socket.
    type Stream;
    /// The wake handle.
    type Waker: Wake;

    /// Makes a reactor. `events` is the largest number of events for each poll.
    fn new(events: usize) -> io::Result<Self>;

    /// Makes the wake handle. Call it one time.
    fn waker(&self) -> io::Result<Self::Waker>;

    /// Registers a bound listen socket.
    fn listen(&mut self, listener: std::net::TcpListener, key: Key) -> io::Result<Self::Listener>;

    /// Takes one socket from a listener. `WouldBlock` = no socket waits.
    fn accept(&mut self, listener: &mut Self::Listener) -> io::Result<(Self::Socket, SocketAddr)>;

    /// Registers an accepted socket for read and write events.
    fn register(&mut self, socket: Self::Socket, key: Key) -> io::Result<Self::Stream>;

    /// Starts a connect and registers the socket. A "writable" event comes
    /// when the connect is done or failed.
    fn connect(&mut self, addr: SocketAddr, key: Key) -> io::Result<Self::Stream>;

    /// Looks at a connect. `Ok(Some(peer))` = connected. `Ok(None)` = not
    /// done. `Err` = failed.
    fn connect_done(&mut self, stream: &mut Self::Stream) -> io::Result<Option<SocketAddr>>;

    /// Reads bytes. `Ok(0)` = the peer closed. `WouldBlock` = no bytes now.
    fn read(&mut self, stream: &mut Self::Stream, buf: &mut [u8]) -> io::Result<usize>;

    /// Writes bytes. `WouldBlock` = the socket buffer is full.
    fn write(&mut self, stream: &mut Self::Stream, buf: &[u8]) -> io::Result<usize>;

    /// Removes and closes a stream.
    fn close(&mut self, stream: Self::Stream);

    /// Removes and closes a listener.
    fn close_listener(&mut self, listener: Self::Listener);

    /// Waits for events and appends them to `out`. `None` waits with no time
    /// limit. A signal that stops the wait is not an error.
    fn poll(&mut self, out: &mut Vec<Readiness>, timeout: Option<Duration>) -> io::Result<()>;
}
