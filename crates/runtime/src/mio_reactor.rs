//! The `mio` backend: epoll on Linux, IOCP (AFD) on Windows, kqueue on BSD.

use crate::reactor::{Key, Reactor, Readiness, Wake};
use core::net::SocketAddr;
use core::time::Duration;
use mio::net::{TcpListener, TcpStream};
use mio::{Events, Interest, Poll, Token};
use std::io::{self, Read, Write};

// LIFT: the token of the wake handle. A shard never gives this key.
const WAKE: Token = Token(usize::MAX);

/// The [`Reactor`] on top of `mio`.
pub struct MioReactor {
    poll: Poll,
    events: Events,
}

impl core::fmt::Debug for MioReactor {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("MioReactor")
    }
}

/// The wake handle of a [`MioReactor`].
#[derive(Debug)]
pub struct MioWaker(mio::Waker);

impl Wake for MioWaker {
    fn wake(&self) {
        if let Err(e) = self.0.wake() {
            tracing::warn!(error = %e, "reactor wake failed");
        }
    }
}

impl Reactor for MioReactor {
    type Listener = TcpListener;
    type Socket = TcpStream;
    type Stream = TcpStream;
    type Waker = MioWaker;

    fn new(events: usize) -> io::Result<Self> {
        Ok(Self {
            poll: Poll::new()?,
            events: Events::with_capacity(events),
        })
    }

    fn waker(&self) -> io::Result<MioWaker> {
        mio::Waker::new(self.poll.registry(), WAKE).map(MioWaker)
    }

    fn listen(&mut self, listener: std::net::TcpListener, key: Key) -> io::Result<TcpListener> {
        listener.set_nonblocking(true)?;
        let mut listener = TcpListener::from_std(listener);
        self.poll
            .registry()
            .register(&mut listener, Token(key.0), Interest::READABLE)?;
        Ok(listener)
    }

    fn accept(&mut self, listener: &mut TcpListener) -> io::Result<(TcpStream, SocketAddr)> {
        listener.accept()
    }

    fn register(&mut self, mut socket: TcpStream, key: Key) -> io::Result<TcpStream> {
        // The shard sends complete frames in one write, so the Nagle delay only adds latency.
        socket.set_nodelay(true)?;
        self.poll
            .registry()
            .register(&mut socket, Token(key.0), Interest::READABLE | Interest::WRITABLE)?;
        Ok(socket)
    }

    fn connect(&mut self, addr: SocketAddr, key: Key) -> io::Result<TcpStream> {
        let socket = TcpStream::connect(addr)?;
        self.register(socket, key)
    }

    fn connect_done(&mut self, stream: &mut TcpStream) -> io::Result<Option<SocketAddr>> {
        if let Some(e) = stream.take_error()? {
            return Err(e);
        }
        match stream.peer_addr() {
            Ok(peer) => Ok(Some(peer)),
            Err(e) if e.kind() == io::ErrorKind::NotConnected => Ok(None),
            #[cfg(unix)]
            Err(e) if e.raw_os_error() == Some(libc::EINPROGRESS) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn read(&mut self, stream: &mut TcpStream, buf: &mut [u8]) -> io::Result<usize> {
        stream.read(buf)
    }

    fn write(&mut self, stream: &mut TcpStream, buf: &[u8]) -> io::Result<usize> {
        stream.write(buf)
    }

    fn close(&mut self, mut stream: TcpStream) {
        // An error here means that the socket is already gone.
        let _ = self.poll.registry().deregister(&mut stream);
    }

    fn close_listener(&mut self, mut listener: TcpListener) {
        let _ = self.poll.registry().deregister(&mut listener);
    }

    fn poll(&mut self, out: &mut Vec<Readiness>, timeout: Option<Duration>) -> io::Result<()> {
        match self.poll.poll(&mut self.events, timeout) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(()),
            Err(e) => return Err(e),
        }
        for e in &self.events {
            if e.token() == WAKE {
                continue;
            }
            let closed = e.is_read_closed() || e.is_error();
            out.push(Readiness {
                key: Key(e.token().0),
                readable: e.is_readable() || closed,
                writable: e.is_writable() || e.is_write_closed() || e.is_error(),
                closed,
            });
        }
        Ok(())
    }
}
