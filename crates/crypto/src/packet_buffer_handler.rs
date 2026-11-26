//! The wire formats of the ports that have no crypt.
//!
//! C++ source: `Server/BloodLib/source/PacketBufferHandler.cpp`.
//!
//! | C++ class | Rust type | Wire | Plain frame |
//! | --- | --- | --- | --- |
//! | `TrustedPacketBufferHandler` | [`TrustedPacketCrypt`] | `[size: u16][cmd: u16][body]` | `[cmd: u16][body]` |
//! | `RawPacketBufferHandler` | [`RawPacketCrypt`] | bytes with no frames | `[size: u16][bytes]` |
//!
//! The client side of that file (`ClientPacketBufferHandler::ToPacket`, LobbyGate 0x219A0) is the
//! `frame_len` of `HandshakePacketCrypt` and `SessionPacketCrypt`.
//!
//! A raw port has no command id. The first `u16` of its plain frame is at the place of the
//! command id (`Frame::cmd`). The host must set `min_packet_size` of such a port to the
//! `MINIMAL_PACKET_SIZE` of the type: the default of `net` is 2.

use contract::wire::MAX_BODY;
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

/// The wire format of a raw port: a byte stream with no frames. PDB: `RawPacketBufferHandler`.
///
/// Each received part goes to the core as one frame. The plain frame is the C++ packet without
/// the frame rules of a daemon: `[size: u16][bytes]`, `size` = the number of bytes + 2
/// (`Packet::Header::size`). `Frame::cmd` is `size` and `Frame::body` is the bytes. The user is
/// the NP channel (`NPChannel::handlePacket`, SmartCouponDaemon 0x57D0), which reads
/// `size - 2` bytes after the header.
///
/// One received byte is a frame of one byte, as in the C++ code: the session does not wait for
/// a second byte.
#[derive(Clone, Copy, Debug, Default)]
pub struct RawPacketCrypt;

impl RawPacketCrypt {
    /// PDB: `RawPacketBufferHandler::MinimalPacketSize` (SmartCouponDaemon 0x1D7A0) gives 0.
    pub const MINIMAL_PACKET_SIZE: u32 = 0;

    /// The most bytes of one frame.
    // LIFT: no PDB name. `ToPacket` (0x21860) takes all received bytes (4008 at most) and
    // `NPChannel` sends 3998 bytes at most in one packet (0x53D0). The body limit of the
    // contract is 3996. The bytes are a stream, so the place of a split has no effect on the peer.
    pub const MAX_BYTES: usize = MAX_BODY;

    /// Makes the plain frame `[size][bytes]` for a send. Returns `None` when `bytes` is empty
    /// or longer than [`Self::MAX_BYTES`].
    // LIFT: helper. The C++ senders build the packet in place (`NPChannel::sendMsg`, 0x53D0).
    #[must_use]
    pub fn size_field(bytes: &[u8]) -> Option<[u8; 2]> {
        if bytes.is_empty() || bytes.len() > Self::MAX_BYTES {
            return None;
        }
        u16::try_from(bytes.len() + 2).ok().map(u16::to_le_bytes)
    }
}

impl PacketCrypt for RawPacketCrypt {
    fn name(&self) -> &'static str {
        "RAW"
    }

    /// PDB: `RawPacketBufferHandler::ToPacket` (SmartCouponDaemon 0x21860), the return value:
    /// all received bytes are one packet. No byte gives 0 ("wait").
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        if head.is_empty() {
            return Ok(None);
        }
        Ok(Some(head.len().min(Self::MAX_BYTES)))
    }

    /// PDB: `RawPacketBufferHandler::ToPacket` (SmartCouponDaemon 0x21860), the copy to `Buffer`.
    ///
    /// // BUG(fixed): 0x21860 copies `bufferSize + 2` bytes, 2 bytes more than the received
    /// // data. Fix: copy the received bytes only. Client sees: same (the handler reads
    /// // `size - 2` bytes).
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let size = Self::size_field(wire).ok_or(CryptError::TOO_LARGE_PACKET)?;
        scratch.clear();
        scratch.extend_from_slice(&size);
        scratch.extend_from_slice(wire);
        Ok(scratch)
    }

    /// PDB: `RawPacketBufferHandler::ToBuffer` (SmartCouponDaemon 0x21940): the bytes after the
    /// `size` field go on the wire.
    ///
    /// // BUG(fixed): 0x21940 trusts the `size` field. Fix: a `size` that is not the frame
    /// // length is an error. Client sees: same (the senders write the correct size).
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let (size, bytes) = plain.split_first_chunk::<2>().ok_or(CryptError::INVALID_PARAM)?;
        if usize::from(u16::from_le_bytes(*size)) != plain.len() {
            return Err(CryptError::INVALID_PARAM);
        }
        out.extend_from_slice(bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_to_packet_one_byte_is_one_packet() {
        let mut crypt = RawPacketCrypt;
        let mut scratch = Vec::new();
        assert_eq!(crypt.frame_len(&[]), Ok(None));
        assert_eq!(crypt.frame_len(&[0x41]), Ok(Some(1)));
        let mut wire = [0x41];
        assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), [3, 0, 0x41]);
    }

    #[test]
    fn raw_to_packet_takes_all_bytes_to_the_limit() {
        let mut crypt = RawPacketCrypt;
        let mut scratch = Vec::new();
        assert_eq!(crypt.frame_len(&[1, 2, 3, 4, 5]), Ok(Some(5)));
        let mut wire = [1, 2, 3, 4, 5];
        assert_eq!(
            crypt.decrypt(&mut wire, &mut scratch).unwrap(),
            [7, 0, 1, 2, 3, 4, 5]
        );
        let mut long = vec![9u8; RawPacketCrypt::MAX_BYTES + 1];
        assert_eq!(crypt.frame_len(&long), Ok(Some(RawPacketCrypt::MAX_BYTES)));
        assert_eq!(
            crypt.decrypt(&mut long, &mut scratch),
            Err(CryptError::TOO_LARGE_PACKET)
        );
        let plain = crypt
            .decrypt(&mut long[..RawPacketCrypt::MAX_BYTES], &mut scratch)
            .unwrap();
        assert_eq!(plain.len(), MAX_BODY + 2);
    }

    #[test]
    fn raw_to_buffer_removes_the_size() {
        let mut crypt = RawPacketCrypt;
        let mut out = Vec::new();
        crypt.encrypt(&[5, 0, 1, 2, 3], &mut out).unwrap();
        assert_eq!(out, [1, 2, 3]);
        assert_eq!(crypt.encrypt(&[1], &mut out), Err(CryptError::INVALID_PARAM));
        assert_eq!(
            crypt.encrypt(&[9, 0, 1, 2, 3], &mut out),
            Err(CryptError::INVALID_PARAM)
        );
        assert_eq!(out, [1, 2, 3]);
    }

    #[test]
    fn raw_size_field() {
        assert_eq!(RawPacketCrypt::size_field(&[]), None);
        assert_eq!(RawPacketCrypt::size_field(&[7]), Some([3, 0]));
        assert_eq!(RawPacketCrypt::size_field(&vec![0; MAX_BODY + 1]), None);
    }
}
