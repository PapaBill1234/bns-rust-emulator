//! String helpers.
//!
//! C++ source: `Server/BloodLib/source/StringUtil.cpp` (PDB module `String.obj`) and
//! `String::UnicodeToMultibyte` (LobbyDaemon 0x2700, in `Server/Shared/NPChannel2.cpp`).

/// A 128-bit id in the memory layout of a Windows `GUID`.
///
/// PDB: `id128` (union of `guid { id1, id2, id3, id4[8] }` and `id[2]`).
// The order is the byte order. The C++ has no `operator<`; a sorted table can use the id as a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id128(pub [u8; 16]);

/// PDB: `ID128_GUID_ZERO`.
pub const ID128_GUID_ZERO: Id128 = Id128([0; 16]);
/// PDB: `ID128_ID_ZERO`.
pub const ID128_ID_ZERO: Id128 = Id128([0; 16]);

impl Id128 {
    /// PDB: `ID128_GUID_ZERO`.
    pub const ZERO: Self = ID128_GUID_ZERO;

    /// True when all bytes are 0. C++: compare with `ID128_GUID_ZERO`.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        *self == ID128_GUID_ZERO
    }

    /// See [`get_id128_from_guid_string`].
    #[must_use]
    pub fn from_guid_string(guid_string: &str) -> Option<Self> {
        get_id128_from_guid_string(guid_string)
    }

    /// Makes an id from the two 64-bit halves. PDB: `id128::id[0]`, `id128::id[1]`.
    #[must_use]
    pub fn from_halves(lo: u64, hi: u64) -> Self {
        let mut b = [0u8; 16];
        let (l, h) = b.split_at_mut(8);
        l.copy_from_slice(&lo.to_le_bytes());
        h.copy_from_slice(&hi.to_le_bytes());
        Self(b)
    }

    // LIFT: no PDB name. The key for `ShardInfo::owner_of`. It is the XOR of the two halves.
    /// The key that selects the shard of this id.
    #[must_use]
    pub fn shard_key(&self) -> u64 {
        let [lo, hi] = self.id();
        lo ^ hi
    }

    /// PDB: `id128::id`. The two 64-bit halves, little endian.
    pub fn id(&self) -> [u64; 2] {
        let (low, high) = self.0.split_at(8);
        let mut out = [0u64; 2];
        for (o, half) in out.iter_mut().zip([low, high]) {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(half);
            *o = u64::from_le_bytes(bytes);
        }
        out
    }
}

/// The C++ log form: `%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X` with the fields of
/// `id128::guid`. C++: the `GUID_ARGS` log arguments (`Server/SmartCouponDaemon/DaemonPacketHandler.cpp`).
impl core::fmt::Display for Id128 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let [d0, d1, d2, d3, d4, d5, d6, d7, tail @ ..] = self.0;
        write!(
            f,
            "{d3:02X}{d2:02X}{d1:02X}{d0:02X}-{d5:02X}{d4:02X}-{d7:02X}{d6:02X}-"
        )?;
        for (i, byte) in tail.iter().enumerate() {
            if i == 2 {
                f.write_str("-")?;
            }
            write!(f, "{byte:02X}")?;
        }
        Ok(())
    }
}

/// Reads a GUID text `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` (36 characters, hex digits of each case).
///
/// PDB: `String::GetId128FromGuidString` (SmartCouponDaemon 0x1B360). The C++
/// function adds braces and calls `CLSIDFromString`. The result has the
/// memory layout of `GUID`: the first three groups are little endian, the
/// last two groups are in text order.
pub fn get_id128_from_guid_string(guid_string: &str) -> Option<Id128> {
    let text = guid_string.as_bytes();
    if text.len() != 36 {
        return None;
    }
    // The position of each byte of the result in the text. Each byte has 2 hex digits.
    const POSITIONS: [usize; 16] = [6, 4, 2, 0, 11, 9, 16, 14, 19, 21, 24, 26, 28, 30, 32, 34];
    for dash in [8, 13, 18, 23] {
        if text.get(dash) != Some(&b'-') {
            return None;
        }
    }
    let mut id = [0u8; 16];
    for (byte, position) in id.iter_mut().zip(POSITIONS) {
        let high = hex_digit(*text.get(position)?)?;
        let low = hex_digit(*text.get(position + 1)?)?;
        *byte = (high << 4) | low;
    }
    Some(Id128(id))
}

// LIFT: helper. `CLSIDFromString` does this in the C++ build.
fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Converts UTF-16 text to single-byte text with a zero at the end. Gives the number of bytes
/// written, the zero included. `dst` is the C++ buffer of `count` bytes.
///
/// PDB: `String::UnicodeToMultibyte` (LobbyDaemon 0x2700).
///
/// The C++ function uses the ANSI code page of the system (`CP_ACP`). This
/// function is pure: ASCII stays, each other character becomes `?` (the
/// default character of `WideCharToMultiByte`).
/// // ❓ The servers use this for keys that are ASCII. The result for other text depends on the system.
///
/// // BUG(fixed): 0x2700 writes a 16-bit zero at `dst[count - 2]` and gives
/// // `count - 1` to the API. A text that fills the buffer has no zero at the
/// // end, and `count` < 2 writes before the buffer. Fix: the text is cut and
/// // always ends with a zero. Client sees: same (the keys are short).
pub fn unicode_to_multibyte(dst: &mut [u8], src: &[u16]) -> usize {
    let Some((last, body)) = dst.split_last_mut() else {
        return 0;
    };
    let mut written = 0;
    for (d, s) in body.iter_mut().zip(src.iter().take_while(|c| **c != 0)) {
        *d = u8::try_from(*s).ok().filter(u8::is_ascii).unwrap_or(b'?');
        written += 1;
    }
    match body.get_mut(written) {
        Some(end) => *end = 0,
        None => *last = 0,
    }
    written + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_id128_from_guid_string_layout() {
        // The np-app-id form of the configuration files.
        let id = get_id128_from_guid_string("00112233-4455-6677-8899-AABBCCDDEEFF").unwrap();
        assert_eq!(
            id.0,
            [
                0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE,
                0xFF
            ]
        );
        assert_eq!(id.id(), [0x6677_4455_0011_2233, 0xFFEE_DDCC_BBAA_9988]);
        let lower = get_id128_from_guid_string("00112233-4455-6677-8899-aabbccddeeff").unwrap();
        assert_eq!(lower, id);
        assert_eq!(
            get_id128_from_guid_string("00000000-0000-0000-0000-000000000000"),
            Some(ID128_GUID_ZERO)
        );
    }

    #[test]
    fn id128_from_halves_and_shard_key() {
        let id = Id128::from_halves(0x0102_0304_0506_0708, 0x1112_1314_1516_1718);
        assert_eq!(
            id.0,
            [
                8, 7, 6, 5, 4, 3, 2, 1, 0x18, 0x17, 0x16, 0x15, 0x14, 0x13, 0x12, 0x11
            ]
        );
        assert_eq!(id.id(), [0x0102_0304_0506_0708, 0x1112_1314_1516_1718]);
        assert_eq!(id.shard_key(), 0x0102_0304_0506_0708 ^ 0x1112_1314_1516_1718);
        assert!(Id128::from_halves(1, 0) < Id128::from_halves(2, 0));
    }

    #[test]
    fn id128_log_form_and_zero() {
        let text = "AFACDF37-7714-474A-BEAD-B289447B5A2B";
        let id = Id128::from_guid_string(text).unwrap();
        assert_eq!(id.0[..4], [0x37, 0xDF, 0xAC, 0xAF]);
        assert_eq!(id.to_string(), text);
        assert!(Id128::ZERO.is_zero());
        assert!(!Id128([1; 16]).is_zero());
        assert!(Id128::from_guid_string("{AFACDF37-7714-474A-BEAD-B289447B5A}").is_none());
    }

    #[test]
    fn get_id128_from_guid_string_bad_text() {
        for text in [
            "",
            "00112233-4455-6677-8899-AABBCCDDEEF",
            "00112233-4455-6677-8899-AABBCCDDEEFF0",
            "{0112233-4455-6677-8899-AABBCCDDEEF}",
            "00112233 4455-6677-8899-AABBCCDDEEFF",
            "0011223344-55-6677-8899-AABBCCDDEEFF",
            "0011223G-4455-6677-8899-AABBCCDDEEFF",
            "00112233-4455-6677-8899-AABBCCDDEEé",
        ] {
            assert_eq!(get_id128_from_guid_string(text), None, "{text}");
        }
    }

    #[test]
    fn unicode_to_multibyte_cuts_and_ends_with_zero() {
        let src: Vec<u16> = "key-1é".encode_utf16().collect();
        let mut dst = [0xFFu8; 8];
        assert_eq!(unicode_to_multibyte(&mut dst, &src), 7);
        assert_eq!(&dst, b"key-1?\0\xFF");
        let mut dst = [0xFFu8; 4];
        assert_eq!(unicode_to_multibyte(&mut dst, &src), 4);
        assert_eq!(&dst, b"key\0");
        assert_eq!(unicode_to_multibyte(&mut [], &src), 0);
        let mut dst = [0xFFu8; 1];
        assert_eq!(unicode_to_multibyte(&mut dst, &src), 1);
        assert_eq!(dst, [0]);
        // The text stops at a zero.
        let mut dst = [0xFFu8; 4];
        assert_eq!(unicode_to_multibyte(&mut dst, &[0x41, 0, 0x42]), 2);
        assert_eq!(&dst[..2], b"A\0");
    }
}
