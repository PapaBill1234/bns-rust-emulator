//! The packet pump. C++ source: `src/Server/Economy/Shared/ThreadFreePacketPump.cpp`.
//!
//! The C++ pump copies a packet and posts it to the IOCP, so that a worker
//! thread runs the handler. The shard loop replaces that device: a handler
//! runs on the shard that owns the session. Only the packet logic stays: the
//! choice between the plain handler and the fragment handler, and the join
//! of fragments.

use contract::DecodeError;
use proto::fragment::{FragmentAdd, FragmentPacketConcatenater};
use thiserror::Error;

/// The largest joined size that the pump accepts.
///
/// The C++ has no limit: `PacketConcatenateBuffer::Add` (`BloodLib/source/PacketUtil.cpp`, LobbyGate 0x1BB00)
/// makes its buffer two times larger until the data fits.
// LIFT: move to proto::fragment. Safety limit of the Rust port; a peer can not make a shard allocate 2 GB.
pub const FRAGMENT_TOTAL_LIMIT: i32 = 1 << 20;

/// Why the pump refused a fragment frame.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PumpError {
    /// PDB: `FragmentPacketConcatenater::Add` (LobbyGate 0x25d0) returned `false`.
    #[error("FragmentPacketConcatenater::Add() failed, {0:?}")]
    Add(DecodeError),
    /// The size marker of the first frame is above [`FRAGMENT_TOTAL_LIMIT`].
    #[error("FragmentPacketConcatenater::Add() failed, total over limit")]
    OverLimit,
}

/// The result of [`tfpp_pump_packet`].
#[derive(Debug, PartialEq, Eq)]
pub enum Pumped<T> {
    /// A plain packet. Call the plain handler with the frame body.
    /// PDB: `__pump_packet` (LobbyGate 0x1980).
    Packet,
    /// A complete fragment packet. The value is the result of the fragment handler.
    /// PDB: `__pump_fragment_packet` (LobbyGate 0x1bc0).
    Fragment(T),
    /// A fragment was stored. More frames must come.
    Pending,
    /// A fragment was refused. The partial data is dropped. The C++ pump
    /// logs the error and keeps the session open.
    Failed(PumpError),
}

/// Sends a frame to the plain path or the fragment path.
///
/// `is_fragment` is true when the fragment handler list has a handler for
/// `cmd` (C++: `fragmentPH[cmd - offset] != nullptr`).
///
/// `fragment_handler` gets the joined payload (the fields after `"hi"`) of a complete packet.
/// The pump clears the concatenater after the handler and after an error, as the C++ does.
///
/// PDB: `TFPP_PumpPacket` (LobbyGate 0x1fc0).
pub fn tfpp_pump_packet<T>(
    concatenater: &mut FragmentPacketConcatenater,
    is_fragment: bool,
    cmd: u16,
    body: &[u8],
    fragment_handler: impl FnOnce(&[u8]) -> T,
) -> Pumped<T> {
    if !is_fragment {
        return Pumped::Packet;
    }
    let result = if over_limit(body) {
        Err(PumpError::OverLimit)
    } else {
        match concatenater.add(cmd, body) {
            Ok(FragmentAdd::More) => return Pumped::Pending,
            Ok(FragmentAdd::Completed(payload)) => Ok(fragment_handler(payload)),
            Err(e) => Err(PumpError::Add(e)),
        }
    };
    concatenater.clear();
    match result {
        Ok(value) => Pumped::Fragment(value),
        Err(e) => {
            tracing::error!(cmd, "[packet-pump], concatenate fragment packet fail: {e}");
            Pumped::Failed(e)
        }
    }
}

/// True when the size marker of the frame is above the limit.
// LIFT: move to proto::fragment. No C++ code; see `FRAGMENT_TOTAL_LIMIT`.
fn over_limit(body: &[u8]) -> bool {
    body.first_chunk::<4>()
        .is_some_and(|marker| i32::from_le_bytes(*marker) > FRAGMENT_TOTAL_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pump(c: &mut FragmentPacketConcatenater, is_fragment: bool, body: &[u8]) -> Pumped<Vec<u8>> {
        tfpp_pump_packet(c, is_fragment, 4, body, <[u8]>::to_vec)
    }

    #[test]
    fn tfpp_pump_packet_plain() {
        let mut c = FragmentPacketConcatenater::new();
        assert_eq!(pump(&mut c, false, &[7]), Pumped::Packet);
    }

    #[test]
    fn tfpp_pump_packet_fragment_paths() {
        let mut c = FragmentPacketConcatenater::new();
        // One frame.
        assert_eq!(pump(&mut c, true, &[1, 0, 0, 0, 9]), Pumped::Fragment(vec![9]));
        assert_eq!(c.command(), 0);
        // Two frames.
        assert_eq!(pump(&mut c, true, &[2, 0, 0, 0, 5]), Pumped::Pending);
        assert_eq!(pump(&mut c, true, &[0, 0, 0, 0, 6]), Pumped::Fragment(vec![5, 6]));
        assert_eq!(c.command(), 0);
        // A middle frame with no first frame.
        assert!(matches!(
            pump(&mut c, true, &[0xFF; 4]),
            Pumped::Failed(PumpError::Add(_))
        ));
        // The error drops the partial data.
        assert_eq!(pump(&mut c, true, &[2, 0, 0, 0, 5]), Pumped::Pending);
        assert!(matches!(
            pump(&mut c, true, &[0, 0, 0, 0]),
            Pumped::Failed(PumpError::Add(_))
        ));
        assert_eq!(pump(&mut c, true, &[1, 0, 0, 0, 9]), Pumped::Fragment(vec![9]));
    }

    #[test]
    fn tfpp_pump_packet_over_limit() {
        let mut c = FragmentPacketConcatenater::new();
        let mut body = (FRAGMENT_TOTAL_LIMIT + 1).to_le_bytes().to_vec();
        body.push(1);
        assert_eq!(pump(&mut c, true, &body), Pumped::Failed(PumpError::OverLimit));
        assert_eq!(c.command(), 0);
    }
}
