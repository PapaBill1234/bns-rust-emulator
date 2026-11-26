//! The wire format of a text port (the `manage-port` of PostOfficeDaemon): one line of text is
//! one packet.
//!
//! C++ source: `Server/BloodLib/source/PacketBufferHandler.cpp` (`TextStreamPacketBufferHandler`).
//!
//! | Direction | Wire | Plain frame |
//! | --- | --- | --- |
//! | In | `text` + `\n`, `\r` or `\r\n` | `[chars: u16][text, UTF-16LE]` |
//! | Out | `text` + the delimiter of the peer | `[chars: u16][text, UTF-16LE]` |
//!
//! `chars` is at the place of the command id. See [`crate::text_packet`].
// LIFT: move to `crypto` (`packet_buffer_handler.rs`). The C++ class is in BloodLib, not in
// `Economy/Shared`. It is here because only an Economy daemon uses it.

use contract::{CryptError, PacketCrypt};

/// PDB: the size of `Destination` in `TextStreamPacketBufferHandler::ToBuffer` (PostOfficeDaemon 0x2C730).
const MAX_CHARS: usize = 4000;

/// PDB: `TextStreamPacketBufferHandler`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TextStreamPacketCrypt {
    /// PDB: `delimiter`. False: `"\n"` (`Initialize` 0x2C560). True: `"\r\n"`.
    crlf: bool,
}

/// The index of the first `\r` or `\n`.
fn line_end(bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|b| matches!(b, b'\r' | b'\n'))
}

impl PacketCrypt for TextStreamPacketCrypt {
    fn name(&self) -> &'static str {
        "TEXT_STREAM"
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

    fn plain(text: &str) -> Vec<u8> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out = u16::try_from(units.len()).unwrap().to_le_bytes().to_vec();
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        out
    }

    #[test]
    fn to_packet_line_ends() {
        let crypt = TextStreamPacketCrypt::default();
        assert_eq!(crypt.frame_len(b"hel"), Ok(None));
        assert_eq!(crypt.frame_len(b"hello\nnext"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"hello\r\nnext"), Ok(Some(7)));
        assert_eq!(crypt.frame_len(b"hello\rnext"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"hello\r"), Ok(Some(6)));
        assert_eq!(crypt.frame_len(b"\n"), Ok(Some(1)));
    }

    #[test]
    fn to_packet_gives_the_text_packet() {
        let mut crypt = TextStreamPacketCrypt::default();
        let mut scratch = Vec::new();
        let mut wire = b"hello\r\n".to_vec();
        assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), plain("hello"));
        let mut wire = b"\n".to_vec();
        assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), [0, 0]);
        let mut wire = b"no end".to_vec();
        assert_eq!(
            crypt.decrypt(&mut wire, &mut scratch),
            Err(CryptError::INVALID_PARAM)
        );
    }

    #[test]
    fn to_buffer_uses_the_delimiter_of_the_peer() {
        let mut crypt = TextStreamPacketCrypt::default();
        let mut out = Vec::new();
        crypt.encrypt(&plain("Hello, How are you?"), &mut out).unwrap();
        assert_eq!(out, b"Hello, How are you?\n");
        let mut scratch = Vec::new();
        crypt.decrypt(&mut b"x\r\n".to_vec(), &mut scratch).unwrap();
        out.clear();
        crypt.encrypt(&plain("a\u{3042}b"), &mut out).unwrap();
        assert_eq!(out, b"a?b\r\n");
        crypt.decrypt(&mut b"x\n".to_vec(), &mut scratch).unwrap();
        out.clear();
        crypt.encrypt(&plain("ok"), &mut out).unwrap();
        assert_eq!(out, b"ok\n");
    }

    #[test]
    fn to_buffer_bad_packets() {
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
            crypt.encrypt(&plain(&long), &mut out),
            Err(CryptError::TOO_LARGE_PACKET)
        );
        assert!(out.is_empty());
    }
}
