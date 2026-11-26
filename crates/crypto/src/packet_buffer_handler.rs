//! The wire format of a trusted link (daemon to daemon): no crypt and no extra header.
//!
//! C++ source: `Server/BloodLib/source/PacketBufferHandler.cpp`
//! (`TrustedPacketBufferHandler`). The client side of that file
//! (`ClientPacketBufferHandler::ToPacket`, LobbyGate 0x219A0) is the
//! `frame_len` of `HandshakePacketCrypt` and `SessionPacketCrypt`.

use contract::{CryptError, PacketCrypt};

use crate::packet_crypt::{MAX_SIZE, packet_size_field, read_header};

/// The wire format `[size: u16][cmd: u16][body]`. `size` counts itself.
// LIFT: name. The C++ code has no `PacketCrypt` for a trusted link. `TrustedPacketBufferHandler::ToPacket`
// (CacheGate 0x11e90) and `ToBuffer` (SmartCouponDaemon 0x216C0) pass the packet through.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrustedPacketCrypt;

impl PacketCrypt for TrustedPacketCrypt {
    fn name(&self) -> &'static str {
        "TRUSTED"
    }

    /// PDB: `TrustedPacketBufferHandler::ToPacket` (CacheGate 0x11e90).
    ///
    /// // BUG(fixed): 0x11e90 accepts a size of 2 or 3. Such a packet has no
    /// // complete command id. Fix: a size below 4 is an error. Client sees:
    /// // same (a daemon always sends a command id).
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(header) = read_header(head) else {
            return Ok(None);
        };
        // PARITY: the C++ size is a signed 16-bit value. A value above 4000 or below 2 fails.
        let size = usize::from(header);
        if size < 4 {
            return Err(CryptError::INVALID_PARAM);
        }
        if size > MAX_SIZE {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        Ok(Some(size))
    }

    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let size = self.frame_len(wire)?.ok_or(CryptError::INVALID_PARAM)?;
        wire.get(2..size).ok_or(CryptError::INVALID_PARAM)
    }

    /// PDB: `TrustedPacketBufferHandler::ToBuffer` (SmartCouponDaemon 0x216C0).
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let size_field = packet_size_field(plain)?;
        if plain.len() + 2 > MAX_SIZE {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        out.extend_from_slice(&size_field);
        out.extend_from_slice(plain);
        Ok(())
    }
}
