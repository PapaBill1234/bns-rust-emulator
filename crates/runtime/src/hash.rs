//! A fast hasher for maps with a `u64` key (`SessionId`, `TimerToken`).

use core::hash::{BuildHasherDefault, Hasher};
use std::collections::HashMap;

/// A multiply hasher for one `u64`. The keys come from our own code, not
/// from a peer, so hash flooding is not possible.
#[derive(Clone, Copy, Default)]
pub(crate) struct U64Hasher(u64);

// LIFT: the 64-bit golden ratio constant, as in `ShardInfo::owner_of`.
const K: u64 = 0x9E37_79B9_7F4A_7C15;

impl Hasher for U64Hasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(K);
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(K);
    }

    fn finish(&self) -> u64 {
        // The multiply puts the entropy in the high bits. The table uses the
        // low bits for the bucket, so rotate.
        self.0.rotate_left(26)
    }
}

/// A map with a `u64`-like key.
pub(crate) type U64Map<K, V> = HashMap<K, V, BuildHasherDefault<U64Hasher>>;
