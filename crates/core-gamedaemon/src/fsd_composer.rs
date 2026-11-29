//! `Fsd.cpp` and `FsdComposer.cpp` (lift files `fsd.cpp`, `fsdcomposer.cpp`): the writer of FSD records. The
//! reader is `bloodlib::fsd_decomposer`.
//!
//! Each field is a symbol (`short`), then the value. An `N` field writes a `short` count. The next `count` calls
//! write the items of the next format character with no symbol.
//!
//! | Format | Argument | Bytes |
//! | --- | --- | --- |
//! | `N` | [`FsdArg::Int`] | `short` count |
//! | `c` | [`FsdArg::Int`] | 1 |
//! | `w` | [`FsdArg::Int`] | 2 |
//! | `d` | [`FsdArg::Int`] | 4 |
//! | `q` | [`FsdArg::Int64`] | 8 |
//! | `f` | [`FsdArg::Double`] | 4 (`float`) |
//! | `s` | [`FsdArg::Str`] | the text and the 0, 2 bytes for each character |
//! | `b` | [`FsdArg::Bytes`] | `short` length, then the bytes |

/// LIFT: one C++ variadic argument of `FsdComposer::ComposeV`. The C++ `va_arg` reads the type that the format
/// asks for. The port gives -1 when the argument has another type (that is undefined behaviour in the C++).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FsdArg<'a> {
    /// An `int` (a symbol, an `N` count, or a `c`, `w` or `d` value).
    Int(i32),
    /// An `__int64` (a `q` value).
    Int64(i64),
    /// A `double` (an `f` value).
    Double(f64),
    /// A `wchar_t const *` (an `s` value). The text stops at the first 0.
    Str(&'a [u16]),
    /// A `void const *` and an `int` length (a `b` value).
    Bytes(&'a [u8], i32),
}

/// PDB: `FsdComposer` with its `FsdPointer` (`_ptr`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FsdComposer {
    /// PDB: `FsdPointer::_format` (+0x00).
    pub format: Vec<u8>,
    /// PDB: `FsdPointer::_formatIndex` (+0x08).
    pub format_index: i32,
    /// PDB: `FsdPointer::_formatSize` (+0x0C).
    pub format_size: i32,
    /// LIFT: `FsdPointer::_data` (+0x10) as an offset in the record buffer that the caller gives.
    pub data_offset: usize,
    /// PDB: `FsdPointer::_dataIndex` (+0x18).
    pub data_index: i32,
    /// PDB: `FsdPointer::_dataSize` (+0x1C).
    pub data_size: i32,
    /// PDB: `FsdPointer::_repeat` (+0x20). The items left of the current `N` field.
    pub repeat: i32,
}

/// LIFT: the C++ `static_cast<short>` of an `int`.
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// LIFT: the C++ `static_cast<char>` of an `int`.
fn low_u8(value: i32) -> u8 {
    value.to_le_bytes()[0]
}

/// LIFT: the C++ `static_cast<float>` of a `double`.
#[expect(clippy::cast_possible_truncation, reason = "the C++ cast rounds to float")]
fn to_float(value: f64) -> f32 {
    value as f32
}

impl FsdComposer {
    /// PDB: `FsdComposer::Compose` (GameDaemon 0x6e9be0). It calls [`Self::compose_v`].
    pub fn compose<'a>(
        &mut self,
        buffer: &mut [u8],
        n: i32,
        args: impl IntoIterator<Item = FsdArg<'a>>,
    ) -> i32 {
        self.compose_v(buffer, n, args)
    }

    /// LIFT: the free bytes `_dataSize - _dataIndex` as the C++ `unsigned int` (a negative value is large).
    fn free(&self) -> u32 {
        self.data_size.wrapping_sub(self.data_index).cast_unsigned()
    }

    /// LIFT: write `bytes` at `_data + _dataIndex` and add their size to `_dataIndex`. A write past the buffer
    /// gives `false` (the C++ writes with no check).
    fn put(&mut self, buffer: &mut [u8], bytes: &[u8]) -> bool {
        let Some(start) = usize::try_from(self.data_index)
            .ok()
            .and_then(|i| i.checked_add(self.data_offset))
        else {
            return false;
        };
        let Some(dst) = buffer.get_mut(start..start.saturating_add(bytes.len())) else {
            return false;
        };
        dst.copy_from_slice(bytes);
        let len = i32::try_from(bytes.len()).unwrap_or(i32::MAX);
        self.data_index = self.data_index.wrapping_add(len);
        true
    }

    /// PDB: `FsdComposer::ComposeV` (GameDaemon 0x6e9900). It writes `n` fields (or repeat items) to `buffer` and
    /// gives the bytes written, or -1. After a -1 the fields before the bad field stay written.
    pub fn compose_v<'a>(
        &mut self,
        buffer: &mut [u8],
        n: i32,
        args: impl IntoIterator<Item = FsdArg<'a>>,
    ) -> i32 {
        let start = self.data_index;
        let mut args = args.into_iter();
        for _ in 0..n.max(0) {
            if self.format_index >= self.format_size {
                return -1;
            }
            let Some(format) = usize::try_from(self.format_index)
                .ok()
                .and_then(|i| self.format.get(i).copied())
            else {
                return -1;
            };
            if self.repeat > 0 {
                self.repeat -= 1;
                if self.repeat <= 0 {
                    self.format_index += 1;
                }
            } else {
                self.format_index += 1;
                if self.free() < 2 {
                    return -1;
                }
                let Some(FsdArg::Int(symbol)) = args.next() else {
                    return -1;
                };
                if !self.put(buffer, &low_i16(symbol).to_le_bytes()) {
                    return -1;
                }
            }
            if !self.compose_field(buffer, format, args.next()) {
                return -1;
            }
        }
        self.data_index.wrapping_sub(start)
    }

    /// LIFT: the `switch (format)` of `ComposeV`. `false` is the C++ `return -1`.
    fn compose_field(&mut self, buffer: &mut [u8], format: u8, arg: Option<FsdArg<'_>>) -> bool {
        match (format, arg) {
            (b'N', Some(FsdArg::Int(v))) => {
                let value = low_i16(v);
                if self.free() < 2 || !self.put(buffer, &value.to_le_bytes()) {
                    return false;
                }
                self.repeat = i32::from(value);
                true
            }
            (b'c', Some(FsdArg::Int(v))) => self.free() >= 1 && self.put(buffer, &[low_u8(v)]),
            (b'w', Some(FsdArg::Int(v))) => self.free() >= 2 && self.put(buffer, &low_i16(v).to_le_bytes()),
            (b'd', Some(FsdArg::Int(v))) => self.free() >= 4 && self.put(buffer, &v.to_le_bytes()),
            (b'q', Some(FsdArg::Int64(v))) => self.free() >= 8 && self.put(buffer, &v.to_le_bytes()),
            (b'f', Some(FsdArg::Double(v))) => {
                self.free() >= 4 && self.put(buffer, &to_float(v).to_le_bytes())
            }
            (b's', Some(FsdArg::Str(src))) => {
                let len = src.iter().position(|&c| c == 0).unwrap_or(src.len());
                let count = i64::try_from(len).unwrap_or(i64::MAX).saturating_add(1);
                if 2 * count + i64::from(self.data_index) >= i64::from(self.data_size) {
                    return false;
                }
                let mut bytes: Vec<u8> = src[..len].iter().flat_map(|c| c.to_le_bytes()).collect();
                bytes.extend_from_slice(&[0, 0]);
                self.put(buffer, &bytes)
            }
            (b'b', Some(FsdArg::Bytes(src, len))) => {
                let length = low_i16(len);
                // BUG(fixed): the C++ widens a negative `short` length to a large `size_t`. The test then passes
                // and `memcpy_s` reads past the source (crash). Fix: a negative length gives -1. Client sees: same
                // for a length of 0 or more.
                let Ok(n) = usize::try_from(length) else {
                    return false;
                };
                if i64::from(self.data_index) + i64::from(length) + 2 >= i64::from(self.data_size) {
                    return false;
                }
                // LIFT: a source shorter than the length gives -1 (the C++ reads past the source).
                let Some(src) = src.get(..n) else {
                    return false;
                };
                self.put(buffer, &length.to_le_bytes()) && self.put(buffer, src)
            }
            _ => false,
        }
    }
}

/// PDB: `Fsd`. One FSD record that the composer writes. The first `short` of the buffer is the data size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fsd {
    /// PDB: `Fsd::_buffer`.
    pub buffer: Vec<u8>,
}

impl Fsd {
    /// PDB: `Fsd::Compose` (GameDaemon 0x6ea0c0). It calls `composer.ComposeV` on the record buffer. A positive
    /// result goes into the `short` at the start of the buffer.
    pub fn compose<'a>(
        &mut self,
        composer: &mut FsdComposer,
        n: i32,
        args: impl IntoIterator<Item = FsdArg<'a>>,
    ) -> i32 {
        let result = composer.compose_v(&mut self.buffer, n, args);
        if result > 0
            && let Some(head) = self.buffer.first_chunk_mut::<2>()
        {
            *head = i16::from_le_bytes(*head)
                .wrapping_add(low_i16(result))
                .to_le_bytes();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composer(format: &[u8], data_size: i32) -> FsdComposer {
        FsdComposer {
            format: format.to_vec(),
            format_size: i32::try_from(format.len()).unwrap_or(0),
            data_offset: 4 + format.len(),
            data_size,
            ..FsdComposer::default()
        }
    }

    #[test]
    fn compose_all_formats() {
        let mut c = composer(b"cwdqf", 64);
        let mut buf = vec![0u8; 9 + 64];
        let r = c.compose(
            &mut buf,
            5,
            [
                FsdArg::Int(1),
                FsdArg::Int(0x1ff),
                FsdArg::Int(2),
                FsdArg::Int(0x1234),
                FsdArg::Int(3),
                FsdArg::Int(-2),
                FsdArg::Int(4),
                FsdArg::Int64(5),
                FsdArg::Int(5),
                FsdArg::Double(1.5),
            ],
        );
        assert_eq!(r, 10 + 1 + 2 + 4 + 8 + 4);
        let d = &buf[9..];
        assert_eq!(&d[..3], &[1, 0, 0xff]);
        assert_eq!(&d[3..7], &[2, 0, 0x34, 0x12]);
        assert_eq!(&d[7..13], &[3, 0, 0xfe, 0xff, 0xff, 0xff]);
        assert_eq!(&d[15..23], &5i64.to_le_bytes());
        assert_eq!(&d[25..29], &1.5f32.to_le_bytes());
        // The format is at its end.
        assert_eq!(c.compose(&mut buf, 1, [FsdArg::Int(0)]), -1);
    }

    #[test]
    fn compose_repeat_string_bytes() {
        let mut fsd = Fsd {
            buffer: vec![0u8; 7 + 40],
        };
        let mut c = composer(b"Nds", 40);
        let name = [u16::from(b'a'), u16::from(b'b'), 0, 9];
        let r = fsd.compose(
            &mut c,
            4,
            [
                FsdArg::Int(7),
                FsdArg::Int(2),
                FsdArg::Int(10),
                FsdArg::Int(11),
                FsdArg::Int(8),
                FsdArg::Str(&name),
            ],
        );
        assert_eq!(r, 4 + 8 + 2 + 6);
        assert_eq!(&fsd.buffer[..2], &20i16.to_le_bytes());
        let d = &fsd.buffer[7..];
        assert_eq!(&d[..4], &[7, 0, 2, 0]);
        assert_eq!(&d[4..12], &[10, 0, 0, 0, 11, 0, 0, 0]);
        assert_eq!(&d[12..20], &[8, 0, b'a', 0, b'b', 0, 0, 0]);
        assert_eq!(c.repeat, 0);

        let mut c = composer(b"b", 8);
        let mut buf = vec![0u8; 5 + 8];
        assert_eq!(
            c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Bytes(&[7, 8], 2)]),
            6
        );
        assert_eq!(&buf[5..11], &[1, 0, 2, 0, 7, 8]);
        let mut c = composer(b"b", 8);
        assert_eq!(
            c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Bytes(&[7; 4], 4)]),
            -1
        );
        let mut c = composer(b"b", 8);
        assert_eq!(
            c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Bytes(&[7], -1)]),
            -1
        );
    }

    #[test]
    fn compose_fails() {
        let mut buf = vec![0u8; 16];
        // No room for the symbol.
        let mut c = composer(b"c", 1);
        assert_eq!(c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Int(2)]), -1);
        // A string with its 0 must be less than the free size.
        let mut c = composer(b"s", 6);
        let s = [u16::from(b'a')];
        assert_eq!(c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Str(&s)]), -1);
        // An unknown format and a wrong argument type.
        let mut c = composer(b"x", 8);
        assert_eq!(c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Int(2)]), -1);
        let mut c = composer(b"d", 8);
        assert_eq!(c.compose(&mut buf, 1, [FsdArg::Int(1), FsdArg::Int64(2)]), -1);
        // A failed Fsd::Compose does not change the size.
        let mut fsd = Fsd { buffer: vec![0u8; 8] };
        assert_eq!(fsd.compose(&mut composer(b"x", 2), 1, [FsdArg::Int(1)]), -1);
        assert_eq!(&fsd.buffer[..2], &[0, 0]);
    }
}
