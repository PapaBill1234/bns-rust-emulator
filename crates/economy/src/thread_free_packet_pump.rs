//! The packet pump. C++ source: `src/Server/Economy/Shared/ThreadFreePacketPump.cpp`.
//!
//! The C++ pump copies a packet and posts it to the IOCP, so that a worker
//! thread runs the handler. The shard loop replaces that device: a handler
//! runs on the shard that owns the session. Only the packet logic stays: the
//! choice between the plain handler and the fragment handler, and the join
//! of fragments.

use crate::fragment_packet::{FragmentError, FragmentPacketConcatenater};

/// The result of [`tfpp_pump_packet`].
#[derive(Debug, PartialEq, Eq)]
pub enum Pumped<'a> {
    /// A plain packet. Call the plain handler with this body.
    /// PDB: `__pump_packet` (LobbyGate 0x1980).
    Packet(&'a [u8]),
    /// A complete fragment packet. Call the fragment handler with the joined
    /// payload, then call `FragmentPacketConcatenater::clear`.
    /// PDB: `__pump_fragment_packet` (LobbyGate 0x1bc0).
    Fragment,
    /// A fragment was stored. More frames must come.
    Pending,
    /// A fragment was refused. The partial data is dropped. The C++ pump
    /// logs the error and keeps the session open.
    Failed(FragmentError),
}

/// Sends a frame to the plain path or the fragment path.
///
/// `is_fragment` is true when the fragment handler list has a handler for
/// `cmd` (C++: `fragmentPH[cmd - offset] != nullptr`).
///
/// PDB: `TFPP_PumpPacket` (LobbyGate 0x1fc0).
pub fn tfpp_pump_packet<'a>(
    concatenater: &mut FragmentPacketConcatenater,
    is_fragment: bool,
    cmd: u16,
    body: &'a [u8],
) -> Pumped<'a> {
    if !is_fragment {
        return Pumped::Packet(body);
    }
    match concatenater.add(cmd, body) {
        Ok(true) => Pumped::Fragment,
        Ok(false) => Pumped::Pending,
        Err(e) => {
            tracing::error!(cmd, "[packet-pump], concatenate fragment packet fail: {e}");
            concatenater.clear();
            Pumped::Failed(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tfpp_pump_packet_plain() {
        let mut c = FragmentPacketConcatenater::default();
        assert_eq!(tfpp_pump_packet(&mut c, false, 1, &[7]), Pumped::Packet(&[7]));
    }

    #[test]
    fn tfpp_pump_packet_fragment_paths() {
        let mut c = FragmentPacketConcatenater::default();
        assert_eq!(
            tfpp_pump_packet(&mut c, true, 4, &[2, 0, 0, 0, 5]),
            Pumped::Pending
        );
        assert_eq!(
            tfpp_pump_packet(&mut c, true, 4, &[0, 0, 0, 0, 6]),
            Pumped::Fragment
        );
        assert_eq!(c.payload(), &[5, 6]);
        c.clear();
        assert_eq!(
            tfpp_pump_packet(&mut c, true, 4, &[0xFF; 4]),
            Pumped::Failed(FragmentError::NoFirst)
        );
        assert!(c.payload().is_empty());
    }
}
