//! The 16-byte id of BloodLib and its GUID text form.
//!
// LIFT: stand-in for bloodlib::id128 until the step 3 merge. The byte order
// is the Windows `GUID` memory layout, which is also the wire form (`o`).

use core::fmt;

/// A 16-byte id (game account id, NP app id).
///
/// PDB: `id128` (union with `GUID guid`). Bytes 0..4 are `Data1` (little
/// endian), 4..6 `Data2`, 6..8 `Data3`, 8..16 `Data4`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Id128(pub [u8; 16]);

impl Id128 {
    /// PDB: `ID128_GUID_ZERO`.
    pub const ZERO: Self = Self([0; 16]);

    /// True when all bytes are 0. C++: compare with `ID128_GUID_ZERO`.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 16]
    }

    /// Reads `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX` (36 characters, no braces).
    ///
    /// PDB: `String::GetId128FromGuidString` (CacheGate 0xdd90). The C++ adds
    /// braces and calls `CLSIDFromString`.
    #[must_use]
    pub fn from_guid_string(text: &str) -> Option<Self> {
        let b = text.as_bytes();
        if b.len() != 36 {
            return None;
        }
        let mut hex = [0u8; 16];
        let mut n = 0usize;
        let mut i = 0usize;
        while i < 36 {
            if matches!(i, 8 | 13 | 18 | 23) {
                if *b.get(i)? != b'-' {
                    return None;
                }
                i += 1;
                continue;
            }
            let hi = hex_value(*b.get(i)?)?;
            let lo = hex_value(*b.get(i + 1)?)?;
            *hex.get_mut(n)? = (hi << 4) | lo;
            n += 1;
            i += 2;
        }
        // The text shows Data1..Data3 as numbers. The memory form is little endian.
        let [d0, d1, d2, d3, d4, d5, d6, d7, rest @ ..] = hex;
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&[d3, d2, d1, d0, d5, d4, d7, d6]);
        out[8..].copy_from_slice(&rest);
        Some(Self(out))
    }
}

fn hex_value(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// The C++ log form: `%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X`.
impl fmt::Display for Id128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [
            d0,
            d1,
            d2,
            d3,
            d4,
            d5,
            d6,
            d7,
            d8,
            d9,
            d10,
            d11,
            d12,
            d13,
            d14,
            d15,
        ] = self.0;
        write!(
            f,
            "{d3:02X}{d2:02X}{d1:02X}{d0:02X}-{d5:02X}{d4:02X}-{d7:02X}{d6:02X}-{d8:02X}{d9:02X}-\
             {d10:02X}{d11:02X}{d12:02X}{d13:02X}{d14:02X}{d15:02X}"
        )
    }
}

impl fmt::Debug for Id128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id128({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_id128_from_guid_string_round_trip() {
        let text = "AFACDF37-7714-474A-BEAD-B289447B5A2B";
        let id = Id128::from_guid_string(text).unwrap();
        assert_eq!(id.0[..4], [0x37, 0xDF, 0xAC, 0xAF]);
        assert_eq!(id.0[4..8], [0x14, 0x77, 0x4A, 0x47]);
        assert_eq!(id.0[8..], [0xBE, 0xAD, 0xB2, 0x89, 0x44, 0x7B, 0x5A, 0x2B]);
        assert_eq!(id.to_string(), text);
    }

    #[test]
    fn get_id128_from_guid_string_bad_form() {
        assert!(Id128::from_guid_string("").is_none());
        assert!(Id128::from_guid_string("AFACDF37-7714-474A-BEAD-B289447B5A2").is_none());
        assert!(Id128::from_guid_string("AFACDF37x7714-474A-BEAD-B289447B5A2B").is_none());
        assert!(Id128::from_guid_string("GFACDF37-7714-474A-BEAD-B289447B5A2B").is_none());
        assert!(Id128::from_guid_string("{AFACDF37-7714-474A-BEAD-B289447B5A}").is_none());
    }

    #[test]
    fn is_zero() {
        assert!(Id128::ZERO.is_zero());
        assert!(!Id128([1; 16]).is_zero());
    }
}
