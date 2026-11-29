//! A data table record as the C++ lays it out in memory.
//!
//! LIFT: the lift has no PDB field names for most data table records (`Data::ItemRecord`, `Data::DungeonRecord`
//! and others). The C++ loaders and post-process functions read and write the record at raw byte offsets. A
//! [`RawRecord`] holds the same bytes, so the port reads and writes the same offsets. Each accessor gives 0 and
//! each setter does nothing when the offset is outside the record. The C++ record has the full size, thus that
//! branch is a record that the host did not fill. All values are little endian (x64).

/// One data table record. The `DrEl` header (`subtype` at +4 in the PDB `DrEl`) is in the bytes too.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawRecord {
    bytes: Vec<u8>,
    alias: Vec<u16>,
}

macro_rules! raw_accessors {
    ($($get:ident, $set:ident, $ty:ty, $n:expr);* $(;)?) => {$(
        /// Reads the value at the byte offset `off`. 0 when the offset is outside the record.
        pub fn $get(&self, off: usize) -> $ty {
            self.array::<$n>(off).map_or(0, <$ty>::from_le_bytes)
        }

        /// Writes the value at the byte offset `off`. Nothing happens when the offset is outside the record.
        pub fn $set(&mut self, off: usize, value: $ty) {
            if let Some(dst) = self.bytes.get_mut(off..off.saturating_add($n)) {
                dst.copy_from_slice(&value.to_le_bytes());
            }
        }
    )*};
}

impl RawRecord {
    /// A zero record of `size` bytes.
    pub fn zeroed(size: usize) -> Self {
        Self {
            bytes: vec![0; size],
            alias: Vec::new(),
        }
    }

    /// A record from its bytes.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            alias: Vec::new(),
        }
    }

    /// The same record with the alias text (UTF-16 units, no end mark).
    // LIFT: the C++ record holds a pointer to the alias text at +16 (`DrEl` alias). The port keeps the text.
    #[must_use]
    pub fn with_alias(mut self, alias: &str) -> Self {
        self.alias = alias.encode_utf16().collect();
        self
    }

    /// The alias text of the record (the C++ pointer at +16).
    pub fn alias(&self) -> &[u16] {
        &self.alias
    }

    /// The bytes of the record.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn array<const N: usize>(&self, off: usize) -> Option<[u8; N]> {
        let end = off.checked_add(N)?;
        self.bytes.get(off..end)?.try_into().ok()
    }

    raw_accessors! {
        u8_at, set_u8_at, u8, 1;
        i8_at, set_i8_at, i8, 1;
        u16_at, set_u16_at, u16, 2;
        i16_at, set_i16_at, i16, 2;
        u32_at, set_u32_at, u32, 4;
        i32_at, set_i32_at, i32, 4;
        u64_at, set_u64_at, u64, 8;
        i64_at, set_i64_at, i64, 8;
    }

    /// The `DrEl::subtype` (+4).
    // LIFT: the PDB `DrEl` has the `subtype` after the 4 byte header. The C++ `el->subtype` reads `short`.
    pub fn subtype(&self) -> i16 {
        self.i16_at(4)
    }

    /// Sets the `DrEl::subtype` (+4).
    pub fn set_subtype(&mut self, value: i16) {
        self.set_i16_at(4, value);
    }

    /// The `n` bytes at `off`, or an empty slice when they are outside the record.
    pub fn slice_at(&self, off: usize, n: usize) -> &[u8] {
        off.checked_add(n)
            .and_then(|end| self.bytes.get(off..end))
            .unwrap_or_default()
    }

    /// Sorts the `n` signed bytes at `off` from the largest to the smallest (`std::sort` with
    /// `std::greater<char>`).
    pub fn sort_i8_desc(&mut self, off: usize, n: usize) {
        if let Some(window) = off.checked_add(n).and_then(|end| self.bytes.get_mut(off..end)) {
            window.sort_unstable_by(|a, b| a.cast_signed().cmp(&b.cast_signed()).reverse());
        }
    }

    /// The size of the record in bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// True when the record has no bytes.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_write_little_endian() {
        let mut r = RawRecord::zeroed(16);
        r.set_u32_at(4, 0x0102_0304);
        assert_eq!(r.u8_at(4), 4);
        assert_eq!(r.u16_at(4), 0x0304);
        assert_eq!(r.u32_at(4), 0x0102_0304);
        r.set_i64_at(8, -2);
        assert_eq!(r.u64_at(8), u64::MAX - 1);
    }

    #[test]
    fn outside_the_record_gives_zero_and_does_nothing() {
        let mut r = RawRecord::zeroed(4);
        assert_eq!(r.u32_at(2), 0);
        r.set_u32_at(2, 7);
        assert_eq!(r.bytes(), &[0, 0, 0, 0]);
        assert_eq!(r.u8_at(usize::MAX), 0);
    }

    #[test]
    fn sort_i8_desc_sorts_signed() {
        let mut r = RawRecord::from_bytes(vec![9, 1, 255, 3, 0, 9]);
        r.sort_i8_desc(1, 4);
        assert_eq!(r.bytes(), &[9, 3, 1, 0, 255, 9]);
        assert_eq!(r.slice_at(1, 4), &[3, 1, 0, 255]);
        assert!(r.slice_at(5, 9).is_empty());
    }
}
