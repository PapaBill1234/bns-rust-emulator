//! The 16-byte id. C++ file: `BloodLib/include/id128.h`.

/// PDB: `id128`. Format char `o`: 16 bytes.
///
// LIFT: move to shared::id128. `shared::Id128` has no `Ord`, no `from_halves` and no `shard_key`. The session
// tables of this crate use the id as a key, so the crate keeps this type. A `proto` packet holds the id as
// `[u8; 16]`; the field `0` converts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id128(pub [u8; 16]);

impl Id128 {
    /// PDB: `ID128_ID_ZERO`.
    pub const ZERO: Self = Self([0; 16]);

    /// Makes an id from the two 64-bit halves. PDB: `id128::id[0]`, `id128::id[1]`.
    #[must_use]
    pub fn from_halves(lo: u64, hi: u64) -> Self {
        let mut b = [0u8; 16];
        let (l, h) = b.split_at_mut(8);
        l.copy_from_slice(&lo.to_le_bytes());
        h.copy_from_slice(&hi.to_le_bytes());
        Self(b)
    }

    /// True if all bytes are zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 16]
    }

    /// LIFT: the key for `ShardInfo::owner_of`. It is the XOR of the two halves.
    #[must_use]
    pub fn shard_key(&self) -> u64 {
        let (mut lo, mut hi) = ([0u8; 8], [0u8; 8]);
        let (l, h) = self.0.split_at(8);
        lo.copy_from_slice(l);
        hi.copy_from_slice(h);
        u64::from_le_bytes(lo) ^ u64::from_le_bytes(hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_halves_and_shard_key() {
        let id = Id128::from_halves(0x0102_0304_0506_0708, 0x1112_1314_1516_1718);
        assert_eq!(
            id.0,
            [
                8, 7, 6, 5, 4, 3, 2, 1, 0x18, 0x17, 0x16, 0x15, 0x14, 0x13, 0x12, 0x11
            ]
        );
        assert_eq!(id.shard_key(), 0x0102_0304_0506_0708 ^ 0x1112_1314_1516_1718);
        assert!(Id128::ZERO.is_zero());
        assert!(!id.is_zero());
    }
}
