//! Makes the listen sockets. `run` binds all of them before a shard starts,
//! so a bind error stops the start with a clear error.

use crate::config::{AcceptMode, RuntimeConfig};
use crate::error::Error;
use core::net::SocketAddr;
use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::TcpListener;

/// Binds one listen socket.
fn bind(addr: SocketAddr, backlog: u32, reuse_port: bool) -> io::Result<TcpListener> {
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, Some(Protocol::TCP))?;
    // On unix `SO_REUSEADDR` only permits a bind while old connections are in
    // TIME_WAIT. On Windows it would permit a second process to take the port.
    #[cfg(unix)]
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    if reuse_port {
        socket.set_reuse_port(true)?;
    }
    #[cfg(not(unix))]
    let _ = reuse_port;
    socket.set_nonblocking(true)?;
    socket.bind(&addr.into())?;
    socket.listen(i32::try_from(backlog).unwrap_or(i32::MAX))?;
    Ok(socket.into())
}

/// The listen sockets of the process.
pub(crate) struct Bound {
    /// `sockets[shard]` = the `(listener config index, socket)` list of the shard.
    pub(crate) sockets: Vec<Vec<(usize, TcpListener)>>,
    /// The real address of each listener, in config order.
    pub(crate) addrs: Vec<SocketAddr>,
}

/// Binds all listeners of the config for `shards` shards.
pub(crate) fn bind_all(config: &RuntimeConfig, shards: u16) -> Result<Bound, Error> {
    let per_shard = config.accept_mode() == AcceptMode::PerShard;
    let mut sockets: Vec<Vec<(usize, TcpListener)>> = (0..shards).map(|_| Vec::new()).collect();
    let mut addrs = Vec::with_capacity(config.listeners.len());
    for (index, l) in config.listeners.iter().enumerate() {
        let fail = |addr| {
            move |source| Error::Bind {
                listener: l.listener_id(),
                addr,
                source,
            }
        };
        let first = bind(l.addr, l.backlog, per_shard).map_err(fail(l.addr))?;
        // With port 0 the first bind chooses the port. The other shards use the same port.
        let addr = first.local_addr().map_err(fail(l.addr))?;
        addrs.push(addr);
        let mut first = Some(first);
        for shard in sockets
            .iter_mut()
            .take(if per_shard { usize::from(shards) } else { 1 })
        {
            let socket = match first.take() {
                Some(s) => s,
                None => bind(addr, l.backlog, true).map_err(fail(addr))?,
            };
            shard.push((index, socket));
        }
    }
    Ok(Bound { sockets, addrs })
}
