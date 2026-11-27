//! The wire formats of the ports that have no crypt.
//!
//! C++ source: `Server/BloodLib/source/PacketBufferHandler.cpp`.
//!
//! | C++ class | Rust type | Wire | Plain frame |
//! | --- | --- | --- | --- |
//! | `TrustedPacketBufferHandler` | [`TrustedPacketCrypt`] | `[size: u16][cmd: u16][body]` | `[cmd: u16][body]` |
//! | `RawPacketBufferHandler` | [`RawPacketCrypt`] | bytes with no frames | `[size: u16][bytes]` |
//! | `TextStreamPacketBufferHandler` | [`TextStreamPacketCrypt`] | one line of text | `[chars: u16][text, UTF-16LE]` |
//!
//! The client side of that file (`ClientPacketBufferHandler::ToPacket`, LobbyGate 0x219A0) is the
//! `frame_len` of `HandshakePacketCrypt` and `SessionPacketCrypt`.
//!
//! A raw port and a text port have no command id. The first `u16` of their plain frame is at the
//! place of the command id (`Frame::cmd`). The `minimal_packet_size` of these two types is 0
//! (`PacketBufferHandler::MinimalPacketSize`); `net` reads it from the crypt of the session.

use contract::wire::MAX_RAW_BODY;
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
    pub const MINIMAL_PACKET_SIZE: usize = 0;

    /// The most bytes of one frame.
    // LIFT: no PDB name. `NPChannel::sendMsg` (LobbyDaemon 0x53D0) sends 3998 bytes at most in
    // one packet: a `PacketBuffer` of 4000 bytes less the size field. `ToPacket` (0x21860) takes
    // all received bytes (4008 at most) and grows its buffer. The receive side keeps the 3998
    // limit: the bytes are a stream, so the place of a receive split has no effect on the peer.
    pub const MAX_BYTES: usize = MAX_RAW_BODY;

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

    /// PDB: `RawPacketBufferHandler::MinimalPacketSize` (SmartCouponDaemon 0x1D7A0): one byte is a packet.
    fn minimal_packet_size(&self) -> usize {
        Self::MINIMAL_PACKET_SIZE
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

/// PDB: the size of `Destination` in `TextStreamPacketBufferHandler::ToBuffer` (PostOfficeDaemon 0x2C730).
const MAX_CHARS: usize = 4000;

/// The wire format of a text port: one line of text is one packet. PDB: `TextStreamPacketBufferHandler`.
///
/// | Direction | Wire | Plain frame |
/// | --- | --- | --- |
/// | In | `text` + `\n`, `\r` or `\r\n` | `[chars: u16][text, UTF-16LE]` |
/// | Out | `text` + the delimiter of the peer | `[chars: u16][text, UTF-16LE]` |
///
/// `chars` is at the place of the command id. The user is the `manage-port` of PostOfficeDaemon
/// (`economy::text_packet`).
#[derive(Clone, Copy, Debug, Default)]
pub struct TextStreamPacketCrypt {
    /// PDB: `delimiter`. False: `"\n"` (`Initialize` 0x2C560). True: `"\r\n"`.
    crlf: bool,
}

/// The index of the first `\r` or `\n`.
fn line_end(bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|b| matches!(b, b'\r' | b'\n'))
}

impl TextStreamPacketCrypt {
    /// PDB: `TextStreamPacketBufferHandler::MinimalPacketSize` (PostOfficeDaemon 0x5D860) gives 0.
    pub const MINIMAL_PACKET_SIZE: usize = 0;
}

impl PacketCrypt for TextStreamPacketCrypt {
    fn name(&self) -> &'static str {
        "TEXT_STREAM"
    }

    /// PDB: `TextStreamPacketBufferHandler::MinimalPacketSize` (PostOfficeDaemon 0x5D860).
    fn minimal_packet_size(&self) -> usize {
        Self::MINIMAL_PACKET_SIZE
    }

    /// PDB: `TextStreamPacketBufferHandler::ToPacket` (PostOfficeDaemon 0x2C570), the scan.
    ///
    /// // BUG(fixed): 0x2C570 reads one byte after the received bytes (the loop test, and the
    /// // `\n` test after a `\r`). Fix: a `\r` at the end of the bytes ends the line. Client sees:
    /// // same, but a `\n` that comes later is an empty line.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(end) = line_end(head) else {
            return Ok(None);
        };
        let crlf = head.get(end..end + 2) == Some(b"\r\n");
        Ok(Some(end + 1 + usize::from(crlf)))
    }

    /// PDB: `TextStreamPacketBufferHandler::ToPacket` (PostOfficeDaemon 0x2C570), the convert step.
    // LIFT: the C++ converts with `MultiByteToWideChar(CP_ACP)`. Here each byte is one UTF-16
    // unit (Latin-1). The commands of the port are ASCII. ❓ The code page of the live server.
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let end = line_end(wire).ok_or(CryptError::INVALID_PARAM)?;
        // PDB: the delimiter of the replies follows the last line of the peer.
        self.crlf = wire.get(end) == Some(&b'\r');
        let line = wire.get(..end).ok_or(CryptError::INVALID_PARAM)?;
        // PARITY: the C++ sizes are signed 16-bit values.
        let chars = i16::try_from(line.len()).map_err(|_| CryptError::TOO_LARGE_PACKET)?;
        scratch.clear();
        scratch.extend_from_slice(&chars.to_le_bytes());
        scratch.extend(line.iter().flat_map(|b| [*b, 0]));
        Ok(scratch)
    }

    /// PDB: `TextStreamPacketBufferHandler::ToBuffer` (PostOfficeDaemon 0x2C730).
    ///
    /// // BUG(fixed): 0x2C730 gives a wrong buffer size to `WideCharToMultiByte`. Fix: the
    /// // output grows as needed. Client sees: same.
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let (head, text) = plain.split_first_chunk::<2>().ok_or(CryptError::INVALID_PARAM)?;
        let chars = usize::from(u16::from_le_bytes(*head));
        if chars >= MAX_CHARS {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        let text = text.get(..chars * 2).ok_or(CryptError::INVALID_PARAM)?;
        let units = text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
        // PDB: `wcsncpy` stops at a 0 unit. A unit that is not in the code page becomes `?`.
        out.extend(
            units
                .take_while(|unit| *unit != 0)
                .map(|unit| u8::try_from(unit).unwrap_or(b'?')),
        );
        out.extend_from_slice(if self.crlf { b"\r\n" } else { b"\n" });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The C++ lift `Packet::Compose` + `Packet::Add` frame `A` of `proto/testdata/cpp_lift_packet.txt`
    /// (bns-lift 69967df, run under wine). The size header counts itself.
    #[test]
    fn trusted_to_buffer_equals_cpp_frame() {
        const CPP: &str = "3f003412fe7ffdfffeff01800700fbffffffffffff7f8877665544332211000102030405060708090a0b0c0d0e0f030041006200e900030001020300000908";
        let wire: Vec<u8> = (0..CPP.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&CPP[i..i + 2], 16).unwrap())
            .collect();
        let mut crypt = TrustedPacketCrypt;
        let mut out = Vec::new();
        crypt.encrypt(&wire[2..], &mut out).unwrap();
        assert_eq!(out, wire);
        assert_eq!(crypt.frame_len(&wire), Ok(Some(wire.len())));
        let mut back = wire.clone();
        let mut scratch = Vec::new();
        assert_eq!(crypt.decrypt(&mut back, &mut scratch).unwrap(), &wire[2..]);
    }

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
        assert_eq!(plain.len(), MAX_RAW_BODY + 2);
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
        assert_eq!(RawPacketCrypt::size_field(&vec![0; MAX_RAW_BODY + 1]), None);
    }

    fn text_plain(text: &str) -> Vec<u8> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out = u16::try_from(units.len()).unwrap().to_le_bytes().to_vec();
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        out
    }

    #[test]
    fn text_to_packet_line_ends() {
        let crypt = TextStreamPacketCrypt::default();
        assert_eq!(crypt.frame_len(b"hel"), Ok(None));
        assert_eq!(crypt.frame_len(b"hello\nnext"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"hello\r\nnext"), Ok(Some(7)));
        assert_eq!(crypt.frame_len(b"hello\rnext"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"hello\r"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"\n"), Ok(Some(1)));
    }

    #[test]
    fn text_to_packet_gives_the_text_packet() {
        let mut crypt = TextStreamPacketCrypt::default();
        let mut scratch = Vec::new();
        let mut wire = b"hello\r\n".to_vec();
        assert_eq!(
            crypt.decrypt(&mut wire, &mut scratch).unwrap(),
            text_plain("hello")
        );
        let mut wire = b"\n".to_vec();
        assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), [0, 0]);
        let mut wire = b"no end".to_vec();
        assert_eq!(
            crypt.decrypt(&mut wire, &mut scratch),
            Err(CryptError::INVALID_PARAM)
        );
    }

    #[test]
    fn text_to_buffer_uses_the_delimiter_of_the_peer() {
        let mut crypt = TextStreamPacketCrypt::default();
        let mut out = Vec::new();
        crypt
            .encrypt(&text_plain("Hello, How are you?"), &mut out)
            .unwrap();
        assert_eq!(out, b"Hello, How are you?\n");
        let mut scratch = Vec::new();
        crypt.decrypt(&mut b"x\r\n".to_vec(), &mut scratch).unwrap();
        out.clear();
        crypt.encrypt(&text_plain("a\u{3042}b"), &mut out).unwrap();
        assert_eq!(out, b"a?b\r\n");
        crypt.decrypt(&mut b"x\n".to_vec(), &mut scratch).unwrap();
        out.clear();
        crypt.encrypt(&text_plain("ok"), &mut out).unwrap();
        assert_eq!(out, b"ok\n");
    }

    #[test]
    fn text_to_buffer_bad_packets() {
        let mut crypt = TextStreamPacketCrypt::default();
        let mut out = Vec::new();
        assert_eq!(crypt.encrypt(&[1], &mut out), Err(CryptError::INVALID_PARAM));
        // The text is shorter than `chars`.
        assert_eq!(
            crypt.encrypt(&[2, 0, b'a', 0], &mut out),
            Err(CryptError::INVALID_PARAM)
        );
        let long = "a".repeat(MAX_CHARS);
        assert_eq!(
            crypt.encrypt(&text_plain(&long), &mut out),
            Err(CryptError::TOO_LARGE_PACKET)
        );
        assert!(out.is_empty());
    }
}
