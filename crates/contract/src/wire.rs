//! Zero-copy wire primitives and the packet codec traits.
//!
//! The C++ code reads and writes packets with format strings
//! (`Packet::Compose`, `Packet::Decompose`, `PacketBuffer::Compose`).
//! Each format character maps to one method here:
//!
//! | C++ format | Size on the wire | `Reader` | `Writer` |
//! | --- | --- | --- | --- |
//! | `c`, `Q` | 1 | `u8` / `i8` | `u8` / `i8` |
//! | `h`, `u`, `C`, `E`, `U` | 2 | `u16` / `i16` | `u16` / `i16` |
//! | `d`, `i` | 4 | `u32` / `i32` | `u32` / `i32` |
//! | `q` | 8 | `u64` / `i64` | `u64` / `i64` |
//! | `f` | 4 | `f32` | `f32` |
//! | `o` | 16 | `bytes16` | `bytes16` |
//! | `s` | 2 + 2 × len | `wstr` | `wstr` / `wstr_units` |
//! | `b`, `K` | 2 + size | `blob` | `blob` |
//!
//! All integers are little-endian. A length prefix is a signed 16-bit value
//! in C++. A negative length is a decode error here (the C++ `// BUG:` in
//! `PacketBuffer::Compose` case `b`).
//!
//! A decoded packet borrows from the receive buffer: [`WStr`] and `&[u8]`
//! fields are views. Decode does not allocate.

use core::fmt;

/// The largest frame body that a [`Writer`] accepts by default, in bytes.
///
/// PDB: `PacketBuffer` holds 4000 bytes. The size header takes 2 and the
/// command takes 2, so the body has 3996 bytes at most. `proto` holds the same
/// value as `fragment::MAX_PLAIN_BODY`.
pub const MAX_BODY: usize = 3996;

/// The most bytes of one packet of a raw port (`RawPacketBufferHandler`), in bytes.
///
/// PDB: `PacketBuffer` holds 4000 bytes. The size header takes 2 and a raw packet has no command,
/// so `NPChannel::sendMsg` (LobbyDaemon 0x53D0) puts 3998 bytes at most in one packet.
pub const MAX_RAW_BODY: usize = MAX_BODY + 2;

/// A packet decode error. It names the byte offset where the read failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError {
    /// What went wrong.
    pub kind: DecodeErrorKind,
    /// The offset in the body where the read started.
    pub at: usize,
}

/// The kind of a [`DecodeError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeErrorKind {
    /// The body ends before the field ends.
    Truncated,
    /// A length prefix is negative or above the field limit.
    BadLength,
    /// A field value is not valid for its type (for example an enum value).
    BadValue,
    /// The command id is not the expected one.
    BadCommand,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "decode error {:?} at byte {}", self.kind, self.at)
    }
}

impl core::error::Error for DecodeError {}

/// A packet encode error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// The body is larger than the limit of the writer.
    /// PDB: the `compose_overflow` path of `PacketBuffer::Compose`.
    Overflow,
    /// A string or blob is longer than `i16::MAX` units.
    TooLong,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => f.write_str("packet body overflow"),
            Self::TooLong => f.write_str("field longer than i16::MAX"),
        }
    }
}

impl core::error::Error for EncodeError {}

/// A UTF-16LE string view into a packet body. PDB: `Packet::VarStr`.
///
/// It does not copy and does not check the text. Use [`WStr::to_string_lossy`]
/// only on a cold path (logs, errors).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct WStr<'a> {
    bytes: &'a [u8],
}

impl<'a> WStr<'a> {
    /// Makes a view from raw UTF-16LE bytes. Returns `None` for an odd length.
    #[must_use]
    pub const fn from_bytes(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len().is_multiple_of(2) {
            Some(Self { bytes })
        } else {
            None
        }
    }

    /// The raw UTF-16LE bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// The length in UTF-16 code units (the C++ `wcslen`).
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len() / 2
    }

    /// True when the string has no code units.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The code units.
    pub fn units(&self) -> impl Iterator<Item = u16> + 'a {
        self.bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
    }

    /// Compares with a Rust string, with no allocation.
    #[must_use]
    pub fn eq_str(&self, s: &str) -> bool {
        self.units().eq(s.encode_utf16())
    }

    /// Converts to a `String`. Bad surrogates become U+FFFD.
    #[must_use]
    pub fn to_string_lossy(&self) -> String {
        char::decode_utf16(self.units())
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }
}

impl fmt::Debug for WStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string_lossy(), f)
    }
}

/// A bounds-checked reader over one packet body. It never panics.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

macro_rules! read_int {
    ($(#[$m:meta])* $name:ident, $t:ty) => {
        $(#[$m])*
        #[inline]
        pub fn $name(&mut self) -> Result<$t, DecodeError> {
            let b = self.take(size_of::<$t>())?;
            let mut a = [0u8; size_of::<$t>()];
            a.copy_from_slice(b);
            Ok(<$t>::from_le_bytes(a))
        }
    };
}

impl<'a> Reader<'a> {
    /// Makes a reader at offset 0.
    #[must_use]
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// The current offset.
    #[must_use]
    pub const fn pos(&self) -> usize {
        self.pos
    }

    /// The bytes not read yet.
    #[must_use]
    pub fn rest(&self) -> &'a [u8] {
        self.buf.get(self.pos..).unwrap_or(&[])
    }

    /// The number of bytes not read yet.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    /// Makes an error at the current offset.
    #[must_use]
    pub const fn error(&self, kind: DecodeErrorKind) -> DecodeError {
        DecodeError { kind, at: self.pos }
    }

    /// Takes `n` bytes as a view.
    #[inline]
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.buf.len());
        match end {
            Some(end) => {
                let s = &self.buf[self.pos..end];
                self.pos = end;
                Ok(s)
            }
            None => Err(self.error(DecodeErrorKind::Truncated)),
        }
    }

    read_int!(/// Format `c`.
        u8, u8);
    read_int!(/// Format `c` (signed).
        i8, i8);
    read_int!(/// Format `h`, `u`, `C`, `E`, `U`.
        u16, u16);
    read_int!(/// Format `h` (signed).
        i16, i16);
    read_int!(/// Format `d`, `i` (unsigned).
        u32, u32);
    read_int!(/// Format `d`, `i`.
        i32, i32);
    read_int!(/// Format `q` (unsigned).
        u64, u64);
    read_int!(/// Format `q`.
        i64, i64);

    /// Format `f`.
    #[inline]
    pub fn f32(&mut self) -> Result<f32, DecodeError> {
        self.u32().map(f32::from_bits)
    }

    /// Format `o`: 16 raw bytes (for example a GUID or `id128`).
    #[inline]
    pub fn bytes16(&mut self) -> Result<[u8; 16], DecodeError> {
        let b = self.take(16)?;
        let mut a = [0u8; 16];
        a.copy_from_slice(b);
        Ok(a)
    }

    /// Reads the signed 16-bit length prefix of `s` and `b`.
    fn len_prefix(&mut self) -> Result<usize, DecodeError> {
        let at = self.pos;
        let n = self.i16()?;
        usize::try_from(n).map_err(|_| DecodeError {
            kind: DecodeErrorKind::BadLength,
            at,
        })
    }

    /// Format `s`: `i16` length in code units, then UTF-16LE text.
    #[inline]
    pub fn wstr(&mut self) -> Result<WStr<'a>, DecodeError> {
        let n = self.len_prefix()?;
        let bytes = self.take(n * 2)?;
        Ok(WStr { bytes })
    }

    /// Format `s` with a limit in code units, as in the C++ fixed buffers.
    #[inline]
    pub fn wstr_max(&mut self, max_units: usize) -> Result<WStr<'a>, DecodeError> {
        let at = self.pos;
        let s = self.wstr()?;
        if s.len() > max_units {
            return Err(DecodeError {
                kind: DecodeErrorKind::BadLength,
                at,
            });
        }
        Ok(s)
    }

    /// Format `b`, `K`: `i16` size, then raw bytes.
    #[inline]
    pub fn blob(&mut self) -> Result<&'a [u8], DecodeError> {
        let n = self.len_prefix()?;
        self.take(n)
    }

    /// Format `b` with a limit in bytes, as in the C++ fixed buffers.
    #[inline]
    pub fn blob_max(&mut self, max: usize) -> Result<&'a [u8], DecodeError> {
        let at = self.pos;
        let b = self.blob()?;
        if b.len() > max {
            return Err(DecodeError {
                kind: DecodeErrorKind::BadLength,
                at,
            });
        }
        Ok(b)
    }
}

/// An appending writer with a size limit. It writes into a buffer that the
/// caller owns and reuses, so a hot path does not allocate.
#[derive(Debug)]
pub struct Writer<'b> {
    buf: &'b mut Vec<u8>,
    start: usize,
    limit: usize,
}

macro_rules! write_int {
    ($(#[$m:meta])* $name:ident, $t:ty) => {
        $(#[$m])*
        #[inline]
        pub fn $name(&mut self, v: $t) -> Result<&mut Self, EncodeError> {
            self.put(&v.to_le_bytes())
        }
    };
}

impl<'b> Writer<'b> {
    /// Makes a writer that appends to `buf`. The body (the bytes after the
    /// current end of `buf`) may not grow above `limit` bytes.
    pub fn new(buf: &'b mut Vec<u8>, limit: usize) -> Self {
        let start = buf.len();
        Self { buf, start, limit }
    }

    /// The number of body bytes written.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buf.len() - self.start
    }

    /// True when no body byte is written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The free space in bytes. PDB: `Packet::FreeSize`.
    #[must_use]
    pub fn free(&self) -> usize {
        self.limit.saturating_sub(self.len())
    }

    /// Appends raw bytes.
    #[inline]
    pub fn put(&mut self, bytes: &[u8]) -> Result<&mut Self, EncodeError> {
        if bytes.len() > self.free() {
            return Err(EncodeError::Overflow);
        }
        self.buf.extend_from_slice(bytes);
        Ok(self)
    }

    write_int!(/// Format `c`.
        u8, u8);
    write_int!(/// Format `c` (signed).
        i8, i8);
    write_int!(/// Format `h`, `u`, `C`, `E`, `U`.
        u16, u16);
    write_int!(/// Format `h` (signed).
        i16, i16);
    write_int!(/// Format `d`, `i` (unsigned).
        u32, u32);
    write_int!(/// Format `d`, `i`.
        i32, i32);
    write_int!(/// Format `q` (unsigned).
        u64, u64);
    write_int!(/// Format `q`.
        i64, i64);

    /// Format `f`.
    #[inline]
    pub fn f32(&mut self, v: f32) -> Result<&mut Self, EncodeError> {
        self.put(&v.to_le_bytes())
    }

    /// Format `o`.
    #[inline]
    pub fn bytes16(&mut self, v: &[u8; 16]) -> Result<&mut Self, EncodeError> {
        self.put(v)
    }

    fn len_prefix(&mut self, n: usize) -> Result<&mut Self, EncodeError> {
        let n = i16::try_from(n).map_err(|_| EncodeError::TooLong)?;
        self.i16(n)
    }

    /// Format `s` from a decoded view. Zero-copy relay of a client string.
    #[inline]
    pub fn wstr(&mut self, s: WStr<'_>) -> Result<&mut Self, EncodeError> {
        if 2 + s.as_bytes().len() > self.free() {
            return Err(EncodeError::Overflow);
        }
        self.len_prefix(s.len())?;
        self.put(s.as_bytes())
    }

    /// Format `s` from a Rust string. It encodes UTF-16 in place.
    pub fn wstr_from_str(&mut self, s: &str) -> Result<&mut Self, EncodeError> {
        let units = s.encode_utf16().count();
        if 2 + units * 2 > self.free() {
            return Err(EncodeError::Overflow);
        }
        self.len_prefix(units)?;
        for u in s.encode_utf16() {
            self.buf.extend_from_slice(&u.to_le_bytes());
        }
        Ok(self)
    }

    /// Format `s` from UTF-16 code units.
    pub fn wstr_units(&mut self, units: &[u16]) -> Result<&mut Self, EncodeError> {
        if 2 + units.len() * 2 > self.free() {
            return Err(EncodeError::Overflow);
        }
        self.len_prefix(units.len())?;
        for u in units {
            self.buf.extend_from_slice(&u.to_le_bytes());
        }
        Ok(self)
    }

    /// Format `b`, `K`.
    #[inline]
    pub fn blob(&mut self, data: &[u8]) -> Result<&mut Self, EncodeError> {
        if 2 + data.len() > self.free() {
            return Err(EncodeError::Overflow);
        }
        self.len_prefix(data.len())?;
        self.put(data)
    }
}

/// A type that writes its body (the bytes after the command id).
pub trait Encode {
    /// Writes the body.
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError>;
}

/// A type that reads its body (the bytes after the command id) as a view.
pub trait Decode<'a>: Sized {
    /// Reads the body.
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError>;
}

/// A packet with a fixed command id.
pub trait Command {
    /// The command id on the wire. PDB: the `<Daemon>_<Name>Cmd` enum value.
    const CMD: u16;
    /// The PDB name of the command enum value, for logs.
    const NAME: &'static str;
}

/// A full packet codec: command id, encode and decode.
///
/// Implement [`Command`], [`Encode`] and [`Decode`]. `Codec` comes free.
pub trait Codec<'a>: Command + Encode + Decode<'a> {}

impl<'a, T: Command + Encode + Decode<'a>> Codec<'a> for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_all_formats() {
        let mut buf = Vec::new();
        let mut w = Writer::new(&mut buf, MAX_BODY);
        w.u8(1).unwrap().i16(-2).unwrap().u32(3).unwrap().i64(-4).unwrap();
        w.f32(1.5).unwrap().bytes16(&[7; 16]).unwrap();
        w.wstr_from_str("héllo").unwrap().blob(&[9, 8]).unwrap();
        let mut r = Reader::new(&buf);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.i16().unwrap(), -2);
        assert_eq!(r.u32().unwrap(), 3);
        assert_eq!(r.i64().unwrap(), -4);
        assert_eq!(r.f32().unwrap(), 1.5);
        assert_eq!(r.bytes16().unwrap(), [7; 16]);
        assert!(r.wstr().unwrap().eq_str("héllo"));
        assert_eq!(r.blob().unwrap(), &[9, 8]);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn truncated_read_fails_and_names_offset() {
        let mut r = Reader::new(&[1, 2, 3]);
        assert_eq!(r.u16().unwrap(), 0x0201);
        let e = r.u32().unwrap_err();
        assert_eq!(
            e,
            DecodeError {
                kind: DecodeErrorKind::Truncated,
                at: 2
            }
        );
    }

    #[test]
    fn negative_length_is_rejected() {
        let mut r = Reader::new(&[0xFF, 0xFF, 0, 0]);
        assert_eq!(r.blob().unwrap_err().kind, DecodeErrorKind::BadLength);
    }

    #[test]
    fn writer_limit_is_enforced() {
        let mut buf = vec![0xAA];
        let mut w = Writer::new(&mut buf, 3);
        w.u16(1).unwrap();
        assert_eq!(w.u16(2).unwrap_err(), EncodeError::Overflow);
        assert_eq!(w.free(), 1);
        assert_eq!(buf, [0xAA, 1, 0]);
    }

    #[test]
    fn wstr_view_is_zero_copy() {
        let data = [2u8, 0, b'h', 0, b'i', 0];
        let mut r = Reader::new(&data);
        let s = r.wstr().unwrap();
        assert_eq!(s.as_bytes().as_ptr(), data[2..].as_ptr());
        assert_eq!(s.to_string_lossy(), "hi");
    }
}
