//! The reader of FSD records: a format string and the data that it describes.
//!
//! C++ source: `library/FsdReader/FsdDecomposer.{h,cpp}` (LobbyDaemon PDB).
//!
//! | Offset | Size | Field |
//! | --- | --- | --- |
//! | 0 | 2 | not read here |
//! | 2 | 2 | format size `F` (i16) |
//! | 4 | `F` | format: one byte for each field (`c`, `w`, `d`, `f`, `q`, or `N` + item format) |
//! | 4 + `F` | rest | data: for each field a symbol (i16), then the value (for `N`: a count (i16), then the items) |

/// One FSD record. PDB: `Fsd` (`_buffer`, `_size`).
#[derive(Clone, Copy, Debug)]
pub struct Fsd<'a> {
    buffer: &'a [u8],
}

impl<'a> Fsd<'a> {
    /// PDB: `Fsd::FORMAT_SIZE_OFFSET`.
    pub const FORMAT_SIZE_OFFSET: usize = 2;
    /// PDB: `Fsd::FORMAT_OFFSET`.
    pub const FORMAT_OFFSET: usize = 4;

    /// Makes a record. The C++ size is a `short`, thus a buffer above 32767 bytes gives `None`.
    pub fn new(buffer: &'a [u8]) -> Option<Self> {
        i16::try_from(buffer.len()).ok().map(|_| Self { buffer })
    }

    /// PDB: `Fsd::GetFormatSize`.
    pub fn format_size(&self) -> Option<i16> {
        read_i16(self.buffer, Self::FORMAT_SIZE_OFFSET)
    }
}

// LIFT: helper. The C++ code reads with pointer casts.
fn read_i16(data: &[u8], at: usize) -> Option<i16> {
    data.get(at..)?.first_chunk::<2>().map(|b| i16::from_le_bytes(*b))
}

/// Why `FsdDecomposer::get_string` failed.
// LIFT: type. The C++ function gives -1 or the necessary count as an `int`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsdStringError {
    /// The data has no zero character. C++ result -1.
    NoTerminator,
    /// The buffer is too small. The value is the necessary count, the zero included.
    BufferTooSmall(usize),
}

/// Reads the fields of an FSD record one by one.
///
/// PDB: `FsdDecomposer` (`_ptr`, `_symbol`, `_format`, `_repeat`) with the
/// inline class `FsdPointer` (`_format`, `_formatIndex`, `_formatSize`,
/// `_data`, `_dataIndex`, `_dataSize`, `_repeat`).
///
/// ```text
/// while fsd.decompose() {
///     match fsd.symbol() { ... fsd.get_dword() ... }
/// }
/// ```
#[derive(Clone, Debug)]
pub struct FsdDecomposer<'a> {
    format: &'a [u8],
    format_index: usize,
    data: &'a [u8],
    data_index: usize,
    /// PDB: `FsdPointer::_repeat`. The items left of the current repeat field.
    ptr_repeat: i32,
    symbol: i16,
    current_format: u8,
    repeat: i32,
}

impl<'a> FsdDecomposer<'a> {
    /// PDB: `FsdDecomposer::Initialize` and `FsdPointer::Initialize` (inlined in
    /// `DecomposeShowcaseFsd`, LobbyDaemon 0x2e0b0).
    ///
    /// // BUG(fixed): 0x2e0b0 accepts a negative format size. Fix: `None`.
    /// // Client sees: same (the records come from a daemon, not from a client).
    pub fn initialize(fsd: Fsd<'a>) -> Option<Self> {
        if fsd.buffer.len() <= Fsd::FORMAT_OFFSET {
            return None;
        }
        let format_size = usize::try_from(fsd.format_size()?).ok()?;
        let rest = fsd.buffer.get(Fsd::FORMAT_OFFSET..)?;
        if rest.len() <= format_size {
            return None;
        }
        let (format, data) = rest.split_at_checked(format_size)?;
        Some(Self {
            format,
            format_index: 0,
            data,
            data_index: 0,
            ptr_repeat: 0,
            symbol: 0,
            current_format: 0,
            repeat: 0,
        })
    }

    /// The symbol of the current field. PDB: `FsdDecomposer::GetSymbol`.
    pub fn symbol(&self) -> i16 {
        self.symbol
    }

    /// The format of the current field. PDB: `FsdDecomposer::GetFormat`.
    pub fn format(&self) -> u8 {
        self.current_format
    }

    /// The item count of the current repeat field. PDB: `FsdDecomposer::GetRepeat`.
    pub fn repeat(&self) -> i32 {
        self.repeat
    }

    /// PDB: `FsdDecomposer::IsRepeat`. // ❓ The lift did not verify the body.
    pub fn is_repeat(&self) -> bool {
        self.repeat > 0
    }

    // LIFT: helper. PDB: `FsdPointer::GetRemainDataSize`.
    fn remain_data(&self) -> &'a [u8] {
        self.data.get(self.data_index..).unwrap_or(&[])
    }

    /// Goes to the next field. In a repeat field, goes to the next item. `false` at the end of
    /// the record and on bad data.
    ///
    /// PDB: `FsdDecomposer::Decompose` (LobbyDaemon 0x119c10). The C++ function
    /// is private with one friend. It is public here for the cores.
    pub fn decompose(&mut self) -> bool {
        if self.ptr_repeat > 0 {
            self.ptr_repeat -= 1;
            if self.ptr_repeat > 0 {
                return true;
            }
            self.repeat = 0;
        }
        let Some(format) = self.format.get(self.format_index).copied() else {
            return false;
        };
        let Some(symbol) = read_i16(self.remain_data(), 0) else {
            return false;
        };
        self.symbol = symbol;
        self.data_index += 2;
        self.current_format = format;
        self.format_index += 1;

        if format == b'N' {
            // An 'N' format is a repeat. The next format byte is the item format. The next data word is the count.
            let Some(item_format) = self.format.get(self.format_index).copied() else {
                return false;
            };
            self.current_format = item_format;
            self.format_index += 1;
            let Some(count) = read_i16(self.remain_data(), 0) else {
                return false;
            };
            self.repeat = i32::from(count);
            self.ptr_repeat = self.repeat;
            self.data_index += 2;
        }
        true
    }

    /// PDB: `FsdDecomposer::getDataSize` (inline).
    fn data_size(format: u8) -> usize {
        match format {
            b'c' => 1,
            b'w' => 2,
            b'd' | b'f' => 4,
            b'q' => 8,
            _ => 0,
        }
    }

    /// PDB: `FsdDecomposer::decomposeIntByFmt` (inline). The `f` format has a size but no integer form.
    fn decompose_int_by_fmt(format: u8, data: &[u8]) -> Option<i64> {
        match format {
            b'c' => data.first_chunk::<1>().map(|b| i64::from(i8::from_le_bytes(*b))),
            b'w' => data.first_chunk::<2>().map(|b| i64::from(i16::from_le_bytes(*b))),
            b'd' => data.first_chunk::<4>().map(|b| i64::from(i32::from_le_bytes(*b))),
            b'q' => data.first_chunk::<8>().map(|b| i64::from_le_bytes(*b)),
            _ => None,
        }
    }

    // LIFT: helper. The common body of `GetByte`, `GetWord`, `GetDword` and `GetQword`.
    fn get_int(&mut self) -> Option<i64> {
        let size = Self::data_size(self.current_format);
        if size == 0 {
            return None;
        }
        let data = self.remain_data().get(..size)?;
        let value = Self::decompose_int_by_fmt(self.current_format, data)?;
        self.data_index += size;
        Some(value)
    }

    /// Reads the value of the current field as 8 bits. Each integer format is valid: the value is cut.
    ///
    /// PDB: `FsdDecomposer::GetByte` (0x119d00).
    #[allow(clippy::cast_possible_truncation)] // Reason: PARITY, the C++ code cuts the value with a cast.
    pub fn get_byte(&mut self) -> Option<i8> {
        self.get_int().map(|v| v as i8)
    }

    /// PDB: `FsdDecomposer::GetWord` (0x119dd0).
    #[allow(clippy::cast_possible_truncation)] // Reason: PARITY, the C++ code cuts the value with a cast.
    pub fn get_word(&mut self) -> Option<i16> {
        self.get_int().map(|v| v as i16)
    }

    /// PDB: `FsdDecomposer::GetDword` (0x119ea0).
    #[allow(clippy::cast_possible_truncation)] // Reason: PARITY, the C++ code cuts the value with a cast.
    pub fn get_dword(&mut self) -> Option<i32> {
        self.get_int().map(|v| v as i32)
    }

    /// PDB: `FsdDecomposer::GetQword` (0x119f70).
    pub fn get_qword(&mut self) -> Option<i64> {
        self.get_int()
    }

    // LIFT: name. The C++ `Get` functions with a null buffer (0x119d00 and the 3 after it).
    /// Goes over the value of the current field and does not read it. This works for `f` too.
    pub fn skip_value(&mut self) -> bool {
        let size = Self::data_size(self.current_format);
        if size == 0 || self.remain_data().len() < size {
            return false;
        }
        self.data_index += size;
        true
    }

    // LIFT: helper. The search loop of `GetString` (0x11a040).
    /// Gives the length of the string at the data position in characters, the zero included.
    fn string_length(&self) -> Option<usize> {
        self.remain_data()
            .as_chunks::<2>()
            .0
            .iter()
            .position(|c| *c == [0, 0])
            .map(|i| i + 1)
    }

    /// Reads a UTF-16 string with its zero into `buffer`. Gives the count of characters, the
    /// zero included.
    ///
    /// PDB: `FsdDecomposer::GetString` (0x11a040). On an error the position does not change.
    ///
    /// // BUG(fixed): 0x11a040 searches for the zero before it checks the data
    /// // size. Fix: the search stays in the data. Client sees: same.
    pub fn get_string(&mut self, buffer: &mut [u16]) -> Result<usize, FsdStringError> {
        let length = self.string_length().ok_or(FsdStringError::NoTerminator)?;
        let dst = buffer
            .get_mut(..length)
            .ok_or(FsdStringError::BufferTooSmall(length))?;
        for (d, s) in dst.iter_mut().zip(self.remain_data().as_chunks::<2>().0) {
            *d = u16::from_le_bytes(*s);
        }
        self.data_index += length * 2;
        Ok(length)
    }

    // LIFT: name. `GetString` with a null buffer (0x11a040).
    /// Goes over the string at the data position.
    pub fn skip_string(&mut self) -> bool {
        match self.string_length() {
            Some(length) => {
                self.data_index += length * 2;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Makes a record from a format and data.
    fn record(format: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = vec![0xAA, 0xBB];
        out.extend_from_slice(&i16::try_from(format.len()).unwrap().to_le_bytes());
        out.extend_from_slice(format);
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn decompose_reads_each_format() {
        let mut data = Vec::new();
        data.extend_from_slice(&[1, 0, 0x80]); // symbol 1, 'c' -128
        data.extend_from_slice(&[2, 0, 0xFE, 0xFF]); // symbol 2, 'w' -2
        data.extend_from_slice(&[3, 0, 0x78, 0x56, 0x34, 0x12]); // symbol 3, 'd'
        data.extend_from_slice(&[4, 0, 1, 2, 3, 4, 5, 6, 7, 8]); // symbol 4, 'q'
        data.extend_from_slice(&[5, 0, 0, 0, 0x80, 0x3F]); // symbol 5, 'f' 1.0
        data.extend_from_slice(&[6, 0, 0x41, 0, 0x42, 0, 0, 0]); // symbol 6, string "AB"
        data.push(0); // The data must not end at the last field.
        let buffer = record(b"cwdqfS", &data);
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&buffer).unwrap()).unwrap();

        assert!(fsd.decompose());
        assert_eq!((fsd.symbol(), fsd.format()), (1, b'c'));
        assert_eq!(fsd.get_byte(), Some(-128));
        assert!(fsd.decompose());
        assert_eq!(fsd.get_dword(), Some(-2));
        assert!(fsd.decompose());
        // PARITY: a wider value is cut.
        assert_eq!(fsd.clone().get_word(), Some(0x5678));
        assert_eq!(fsd.get_qword(), Some(0x1234_5678));
        assert!(fsd.decompose());
        assert_eq!(fsd.get_qword(), Some(0x0807_0605_0403_0201));
        assert!(fsd.decompose());
        assert_eq!((fsd.symbol(), fsd.format()), (5, b'f'));
        assert_eq!(fsd.get_dword(), None);
        assert!(fsd.skip_value());
        assert!(fsd.decompose());
        assert_eq!(fsd.symbol(), 6);
        assert_eq!(fsd.get_dword(), None);
        assert!(!fsd.skip_value());
        let mut text = [0u16; 2];
        assert_eq!(fsd.get_string(&mut text), Err(FsdStringError::BufferTooSmall(3)));
        let mut text = [0u16; 4];
        assert_eq!(fsd.get_string(&mut text), Ok(3));
        assert_eq!(text, [0x41, 0x42, 0, 0]);
        assert!(!fsd.decompose());
    }

    #[test]
    fn decompose_repeat_field() {
        // 'N' + 'w': symbol 9, count 3, then 3 words. Then a 'c' field.
        let data = [9, 0, 3, 0, 10, 0, 20, 0, 30, 0, 7, 0, 5, 0xEE];
        let buffer = record(b"Nwc", &data);
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&buffer).unwrap()).unwrap();
        assert!(!fsd.is_repeat());
        assert!(fsd.decompose());
        assert_eq!((fsd.symbol(), fsd.format(), fsd.repeat()), (9, b'w', 3));
        assert!(fsd.is_repeat());
        assert_eq!(fsd.get_word(), Some(10));
        assert!(fsd.decompose());
        assert_eq!(fsd.get_word(), Some(20));
        assert!(fsd.decompose());
        assert_eq!(fsd.get_word(), Some(30));
        // The repeat ends. The next field starts.
        assert!(fsd.decompose());
        assert_eq!((fsd.symbol(), fsd.format(), fsd.repeat()), (7, b'c', 0));
        assert_eq!(fsd.get_byte(), Some(5));
    }

    #[test]
    fn initialize_bad_records() {
        assert!(Fsd::new(&vec![0; 40000]).is_none());
        for buffer in [
            &[][..],
            &[0, 0, 1, 0],
            // The format fills the record. There is no data.
            &[0, 0, 1, 0, b'c'],
            // The format size is negative.
            &[0, 0, 0xFF, 0xFF, b'c', 1, 0, 2],
            // The format size is more than the record.
            &[0, 0, 9, 0, b'c', 1, 0, 2],
        ] {
            assert!(
                FsdDecomposer::initialize(Fsd::new(buffer).unwrap()).is_none(),
                "{buffer:?}"
            );
        }
        // An empty format is valid. It has no fields.
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&[0, 0, 0, 0, 1]).unwrap()).unwrap();
        assert!(!fsd.decompose());
    }

    #[test]
    fn decompose_short_data() {
        // The data ends in the symbol.
        let buffer = record(b"d", &[1]);
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&buffer).unwrap()).unwrap();
        assert!(!fsd.decompose());
        // The data ends in the value.
        let buffer = record(b"d", &[1, 0, 2, 3]);
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&buffer).unwrap()).unwrap();
        assert!(fsd.decompose());
        assert_eq!(fsd.get_dword(), None);
        assert!(!fsd.skip_value());
        // 'N' with no item format, and 'N' with no count.
        let buffer = record(b"N", &[1, 0, 2, 0]);
        assert!(
            !FsdDecomposer::initialize(Fsd::new(&buffer).unwrap())
                .unwrap()
                .decompose()
        );
        let buffer = record(b"Nc", &[1, 0, 2]);
        assert!(
            !FsdDecomposer::initialize(Fsd::new(&buffer).unwrap())
                .unwrap()
                .decompose()
        );
        // A string with no zero.
        let buffer = record(b"S", &[1, 0, 0x41, 0, 0x42]);
        let mut fsd = FsdDecomposer::initialize(Fsd::new(&buffer).unwrap()).unwrap();
        assert!(fsd.decompose());
        assert_eq!(fsd.get_string(&mut [0; 8]), Err(FsdStringError::NoTerminator));
        assert!(!fsd.skip_string());
    }

    proptest! {
        #[test]
        fn decompose_never_panics_on_random_input(buffer in prop::collection::vec(any::<u8>(), 0..200), ops in prop::collection::vec(0u8..8, 0..60)) {
            let Some(mut fsd) = Fsd::new(&buffer).and_then(FsdDecomposer::initialize) else {
                return Ok(());
            };
            let mut text = [0u16; 16];
            for op in ops {
                match op {
                    0 => { fsd.get_byte(); }
                    1 => { fsd.get_word(); }
                    2 => { fsd.get_dword(); }
                    3 => { fsd.get_qword(); }
                    4 => { let _ = fsd.get_string(&mut text); }
                    5 => { fsd.skip_value(); }
                    6 => { fsd.skip_string(); }
                    _ => { fsd.decompose(); }
                }
            }
        }
    }
}
