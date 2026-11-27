//! Unsigned big numbers and modular exponentiation.
//!
//! C++ source: `BloodCrypto/math/bignumber/*.cpp` (`BigInteger`, 128 digits of
//! 32 bits, Montgomery sliding window in `biMontgomery.cpp`).
//!
//! This module is a new implementation with the same results. It does not
//! copy the C++ digit code.
//!
//! // BUG(fixed): BigInteger.cpp, biArithmetic.cpp, biMontgomery.cpp (many
//! // marks in the lift): wrong digit masks, lost carries and reads past the
//! // digit array. Fix: new code with fixed-size limbs and checked sizes.
//! // Client sees: same for a valid key (the results agree with the C++ known
//! // answers). The table below gives the cases that differ.
//!
//! Differences that a caller can see:
//!
//! | Topic | C++ | Rust |
//! | --- | --- | --- |
//! | Capacity | 4096 bits (`Set` refuses more than 0x200 bytes) | 2048 bits. `ExpMod` callers refuse a larger modulus, so no result changes. |
//! | Secret exponent | Sliding window (leaks the exponent bits through time) | Fixed 4-bit window, constant-time table read. |
//! | Even modulus | The Montgomery path gives zero | [`Modulus::new`] gives `None`. The caller writes zero. |
//! | Modulus of `32 j + 1` bits | Wrong `R mod n` (Pow2 BUG) | Same number (PARITY path in [`Modulus::exp_mod`]). |
//! | Modulus of 2017..=2048 bits | Number depends on the memory layout | Correct number (`// ❓`). |
//! | Zero result | 0 bytes, endless loop or crash | Zero (`byte_len` 1). |
#![allow(clippy::cast_possible_truncation)] // Reason: limb arithmetic cuts u128 products to u64 limbs on purpose.

/// The number of 64-bit limbs. 32 limbs hold 2048 bits.
pub(crate) const LIMBS: usize = 32;

/// The largest byte count that `BigInteger::Set` accepts in C++ (0x200).
pub const MAX_SET_BYTES: usize = 0x200;

/// An unsigned number of at most 2048 bits. Limb 0 is the least significant.
///
/// PDB: `BigInteger` (`sign`, `bits`, `digits[128]`). The Rust type has no sign
/// because no caller in the lift uses a negative number.
#[derive(Clone, PartialEq, Eq)]
pub struct BigInteger {
    limbs: [u64; LIMBS],
}

impl core::fmt::Debug for BigInteger {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The value can be a secret. Print the size only.
        write!(f, "BigInteger({} bits)", self.bit_len())
    }
}

impl Drop for BigInteger {
    fn drop(&mut self) {
        // PDB: BigInteger::setZero in the C++ destructors. Clear a possible secret.
        self.limbs = core::hint::black_box([0; LIMBS]);
    }
}

/// Gives the bit count of a little-endian byte string. Zero gives 0.
pub fn le_bit_len(bytes: &[u8]) -> usize {
    for (i, b) in bytes.iter().enumerate().rev() {
        if *b != 0 {
            return i * 8 + (8 - b.leading_zeros() as usize);
        }
    }
    0
}

/// Compares two little-endian byte strings as numbers.
pub fn le_cmp(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let n = a.len().max(b.len());
    for i in (0..n).rev() {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    core::cmp::Ordering::Equal
}

impl BigInteger {
    /// The number zero.
    pub const ZERO: Self = Self { limbs: [0; LIMBS] };

    /// Makes a number from a small value.
    pub fn from_u64(v: u64) -> Self {
        let mut r = Self::ZERO;
        r.limbs[0] = v;
        r
    }

    /// Loads little-endian bytes.
    ///
    /// Gives `None` if the value has more than 2048 bits.
    ///
    /// PDB: `BigInteger::Set(sign, data, size)`.
    pub fn from_le_bytes(bytes: &[u8]) -> Option<Self> {
        if le_bit_len(bytes) > LIMBS * 64 {
            return None;
        }
        let mut r = Self::ZERO;
        for (limb, chunk) in r.limbs.iter_mut().zip(bytes.chunks(8)) {
            let mut b = [0u8; 8];
            for (d, s) in b.iter_mut().zip(chunk) {
                *d = *s;
            }
            *limb = u64::from_le_bytes(b);
        }
        Some(r)
    }

    /// Gives the bit count. Zero gives 0 (C++ gives 1 for zero, see [`Self::byte_len`]).
    pub fn bit_len(&self) -> usize {
        for (i, l) in self.limbs.iter().enumerate().rev() {
            if *l != 0 {
                return i * 64 + (64 - l.leading_zeros() as usize);
            }
        }
        0
    }

    /// Gives the byte count that the C++ code copies: `(bits + 7) >> 3`.
    ///
    /// // PARITY: C++ `BigInteger::bits` is 1 for zero, so zero has 1 byte.
    pub fn byte_len(&self) -> usize {
        self.bit_len().max(1).div_ceil(8)
    }

    /// Tells if the number is zero.
    pub fn is_zero(&self) -> bool {
        self.limbs.iter().all(|l| *l == 0)
    }

    /// Tells if the number is odd.
    pub fn is_odd(&self) -> bool {
        self.limbs[0] & 1 == 1
    }

    /// Writes the little-endian bytes into `out`. Bytes that do not fit are
    /// dropped. Bytes of `out` above the number are set to zero.
    pub fn write_le_bytes(&self, out: &mut [u8]) {
        for (i, o) in out.iter_mut().enumerate() {
            *o = match self.limbs.get(i / 8) {
                Some(l) => l.to_le_bytes()[i % 8],
                None => 0,
            };
        }
    }
}

/// An odd modulus with its Montgomery constants.
///
/// PDB: the C++ code makes these values again in each `BigInteger::ExpMod`
/// call (`biMontgomery.cpp`). The Rust code keeps them with the key.
#[derive(Clone)]
pub struct Modulus {
    n: [u64; LIMBS],
    /// The limb count of `n`.
    k: usize,
    /// `-n^-1 mod 2^64`.
    n0_inv: u64,
    /// `R^2 mod n` with `R = 2^(64 k)`.
    rr: [u64; LIMBS],
}

impl core::fmt::Debug for Modulus {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Modulus({} limbs)", self.k)
    }
}

/// Subtracts `b` from `a` if `mask` is all ones. Gives the borrow of the
/// subtraction (computed for each mask value). Constant time.
fn sub_masked(a: &mut [u64], b: &[u64], mask: u64) -> u64 {
    let mut borrow = 0u64;
    for (x, y) in a.iter_mut().zip(b) {
        let (d1, b1) = x.overflowing_sub(*y);
        let (d2, b2) = d1.overflowing_sub(borrow);
        borrow = u64::from(b1 | b2);
        *x = (d2 & mask) | (*x & !mask);
    }
    borrow
}

/// Gives 1 if `a < b`, else 0. Constant time. The slices have the same length.
fn lt(a: &[u64], b: &[u64]) -> u64 {
    let mut borrow = 0u64;
    for (x, y) in a.iter().zip(b) {
        let (d1, b1) = x.overflowing_sub(*y);
        let (_, b2) = d1.overflowing_sub(borrow);
        borrow = u64::from(b1 | b2);
    }
    borrow
}

/// Adds `b` to `a` and gives the carry out of the top limb.
fn add_limbs(a: &mut [u64; LIMBS], b: &[u64; LIMBS]) -> u64 {
    let mut carry = 0u64;
    for (x, y) in a.iter_mut().zip(b) {
        let (s1, c1) = x.overflowing_add(*y);
        let (s2, c2) = s1.overflowing_add(carry);
        *x = s2;
        carry = u64::from(c1) | u64::from(c2);
    }
    carry
}

impl Modulus {
    /// Makes the Montgomery constants for `n`.
    ///
    /// Gives `None` if `n` is even or zero. The C++ Montgomery path needs an
    /// odd modulus and gives zero for an even one.
    pub fn new(n: &BigInteger) -> Option<Self> {
        if !n.is_odd() {
            return None;
        }
        let k = n.bit_len().div_ceil(64);
        // Newton iteration for the inverse of n mod 2^64. Each step doubles the valid bits.
        let n0 = n.limbs[0];
        let mut inv = n0;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(n0.wrapping_mul(inv)));
        }
        let mut m = Self {
            n: n.limbs,
            k,
            n0_inv: inv.wrapping_neg(),
            rr: [0; LIMBS],
        };
        // rr = 2^(128 k) mod n. Start at 1 and double 128 k times.
        let mut r = [0u64; LIMBS];
        r[0] = 1;
        // 1 < n is false only for n = 1. Then each value mod n is zero.
        if k == 1 && n0 == 1 {
            r[0] = 0;
        }
        for _ in 0..(128 * k) {
            m.double_mod(&mut r);
        }
        m.rr = r;
        Some(m)
    }

    /// Gives the bit count of the modulus.
    pub fn bit_len(&self) -> usize {
        BigInteger { limbs: self.n }.bit_len()
    }

    /// `r = 2 r mod n` for `r < n`. Constant time.
    fn double_mod(&self, r: &mut [u64; LIMBS]) {
        self.shift_in(r, 0);
    }

    /// `r = (2 r + bit) mod n` for `r < n`. Constant time.
    fn shift_in(&self, r: &mut [u64; LIMBS], bit: u64) {
        let (Some(r), Some(n)) = (r.get_mut(..self.k), self.n.get(..self.k)) else {
            return;
        };
        let mut carry = bit;
        for x in r.iter_mut() {
            let top = *x >> 63;
            *x = (*x << 1) | carry;
            carry = top;
        }
        // Subtract n if the value is 2^(64 k) or more, or if it is not less than n.
        let ge = 1 ^ lt(r, n);
        let mask = (carry | ge).wrapping_neg();
        sub_masked(r, n, mask);
    }

    /// Reduces a little-endian byte string modulo `n`.
    ///
    /// The time depends on the length of `bytes` only.
    pub fn reduce_le_bytes(&self, bytes: &[u8]) -> BigInteger {
        let mut r = [0u64; LIMBS];
        for byte in bytes.iter().rev() {
            for bit in (0..8).rev() {
                self.shift_in(&mut r, u64::from((*byte >> bit) & 1));
            }
        }
        if self.k == 1 && self.n[0] == 1 {
            r[0] = 0;
        }
        BigInteger { limbs: r }
    }

    /// Montgomery product `a b R^-1 mod n` (CIOS method). Constant time.
    fn mont_mul(&self, a: &[u64; LIMBS], b: &[u64; LIMBS]) -> [u64; LIMBS] {
        let k = self.k;
        let mut t = [0u64; LIMBS + 2];
        let mut out = [0u64; LIMBS];
        let (Some(a), Some(b), Some(n)) = (a.get(..k), b.get(..k), self.n.get(..k)) else {
            return out;
        };
        for bi in b {
            let mut carry = 0u128;
            for (tj, aj) in t.iter_mut().zip(a) {
                let v = u128::from(*tj) + u128::from(*aj) * u128::from(*bi) + carry;
                *tj = v as u64;
                carry = v >> 64;
            }
            let v = u128::from(t[k]) + carry;
            t[k] = v as u64;
            t[k + 1] = (v >> 64) as u64;

            let m = t[0].wrapping_mul(self.n0_inv);
            let mut carry = (u128::from(t[0]) + u128::from(m) * u128::from(n[0])) >> 64;
            for j in 1..k {
                let v = u128::from(t[j]) + u128::from(m) * u128::from(n[j]) + carry;
                t[j - 1] = v as u64;
                carry = v >> 64;
            }
            let v = u128::from(t[k]) + carry;
            t[k - 1] = v as u64;
            t[k] = t[k + 1] + ((v >> 64) as u64);
            t[k + 1] = 0;
        }
        let top = t[k];
        let Some(lo) = t.get_mut(..k) else {
            return out;
        };
        let ge = 1 ^ lt(lo, n);
        let mask = (top | ge).wrapping_neg();
        sub_masked(lo, n, mask);
        for (o, s) in out.iter_mut().zip(lo.iter()) {
            *o = *s;
        }
        t = core::hint::black_box([0; LIMBS + 2]);
        let _ = t;
        out
    }

    /// Gives `base^exp mod n`. `base` is a little-endian byte string of any
    /// value (it is reduced first, as in C++).
    ///
    /// The time depends on the bit count of `exp`, not on its bits. Use it
    /// for a secret exponent (the RSA `d`, the DH `x`).
    ///
    /// PDB: `BigInteger::ExpMod` (LobbyGate 0x570d0), `BigInteger::expMod` (0x4ae30).
    ///
    /// // PARITY: a modulus of `32 j + 1` bits (`1 <= j <= 62`). C++ `Pow2(32 j)`
    /// // calls `LeftShift` with 0 extra bits, and `leftShiftDigit(.., false)`
    /// // keeps digit 0. Thus the Montgomery `R mod n` is made from
    /// // `2^(32 j) + 1`, and each result has the factor `c = 1 + 2^(-32 j) mod n`
    /// // in it: `(base c)^exp c^(2^bits(exp)) mod n`. The Rust code gives the
    /// // same number. The fixed vectors come from the lift (`kat.txt`, `p32k1_*`).
    ///
    /// // ❓ a modulus of 2017..=2048 bits (64 digits). C++ `montgomeryReduce`
    /// // reads `digits[128]` (BUG 0x4F610) and `mul` caps the digit count at 127.
    /// // The result depends on the memory layout (the lift gives 2 different
    /// // numbers on 2 builds, see `exp5_cpp_r`). Only the original exe can tell.
    /// // The Rust code gives the correct number. No caller can get there: RSA
    /// // keys have at most 1024 bits and the DH prime has at most 128 bytes.
    ///
    /// // BUG(fixed): a zero result (`base mod n == 0` with `exp > 0`, or the
    /// // PARITY factor `c == 0` for `n == 2^(32 j) + 1`). C++ `montgomeryReduce`
    /// // clears memory before `digits[0]` (BUG 0x4F6A0). The lift gives 0 bytes,
    /// // loops for ever or crashes, by the memory layout. Fix: the Rust code
    /// // gives zero. Client sees: no change for a valid key (a valid base is
    /// // not a multiple of the modulus).
    pub fn exp_mod(&self, base: &[u8], exp: &BigInteger) -> BigInteger {
        let k = self.k;
        if k == 0 || (k == 1 && self.n[0] == 1) {
            return BigInteger::ZERO;
        }
        let base = self.reduce_le_bytes(base);
        let Some(c) = self.pow2_parity_factor() else {
            return self.exp_mod_reduced(&base, exp);
        };
        // (base c)^exp c^(2^bits(exp)) mod n.
        let base = BigInteger {
            limbs: self.mul_mod(&base.limbs, &c),
        };
        let mut r = self.exp_mod_reduced(&base, exp).limbs;
        let mut f = c;
        for _ in 0..exp.bit_len() {
            f = self.mul_mod(&f, &f);
        }
        r = self.mul_mod(&r, &f);
        BigInteger { limbs: r }
    }

    /// Gives the factor `c = 1 + 2^(-32 j) mod n` that C++ `ExpMod` puts in each
    /// result for a modulus of `32 j + 1` bits (`1 <= j <= 62`). Gives `None` for
    /// each other modulus. See the PARITY note on [`Self::exp_mod`].
    // LIFT: no PDB function. The factor comes from BigInteger::Pow2 (0x4c5d0) and
    // BigInteger::leftShiftDigit (0x4ca80) in BigInteger::montgomeryNormalize (0x4f3e0).
    fn pow2_parity_factor(&self) -> Option<[u64; LIMBS]> {
        let bits = self.bit_len();
        if bits % 32 != 1 || !(33..=32 * 62 + 1).contains(&bits) {
            return None;
        }
        let mut h = [0u64; LIMBS];
        h[0] = 1;
        for _ in 0..(bits - 1) {
            self.halve_mod(&mut h);
        }
        // c = h + 1 mod n. h < n and 1 < n, so one subtraction is enough.
        let mut one = [0u64; LIMBS];
        one[0] = 1;
        let carry = add_limbs(&mut h, &one);
        let (Some(lo), Some(n)) = (h.get_mut(..self.k), self.n.get(..self.k)) else {
            return None;
        };
        let mask = (carry | (1 ^ lt(lo, n))).wrapping_neg();
        sub_masked(lo, n, mask);
        Some(h)
    }

    /// `r = r / 2 mod n` for `r < n`. The modulus is odd.
    fn halve_mod(&self, r: &mut [u64; LIMBS]) {
        let mask = (r[0] & 1).wrapping_neg();
        let mut addend = [0u64; LIMBS];
        for (a, n) in addend.iter_mut().zip(&self.n) {
            *a = *n & mask;
        }
        let mut carry = add_limbs(r, &addend);
        for x in r.iter_mut().rev() {
            let low = *x & 1;
            *x = (*x >> 1) | (carry << 63);
            carry = low;
        }
    }

    /// Gives `a b mod n` for `a, b < n`.
    fn mul_mod(&self, a: &[u64; LIMBS], b: &[u64; LIMBS]) -> [u64; LIMBS] {
        self.mont_mul(&self.mont_mul(a, b), &self.rr)
    }

    /// Gives `base^exp mod n` for `base < n`. Constant time in the bits of `exp`.
    fn exp_mod_reduced(&self, base: &BigInteger, exp: &BigInteger) -> BigInteger {
        let k = self.k;
        if k == 0 || (k == 1 && self.n[0] == 1) {
            return BigInteger::ZERO;
        }
        // table[i] = base^i in Montgomery form.
        let mut one = [0u64; LIMBS];
        one[0] = 1;
        let mut table = [[0u64; LIMBS]; 16];
        table[0] = self.mont_mul(&one, &self.rr);
        table[1] = self.mont_mul(&base.limbs, &self.rr);
        for i in 2..16 {
            table[i] = self.mont_mul(&table[i - 1], &table[1]);
        }
        let windows = exp.bit_len().div_ceil(4);
        let mut acc = table[0];
        for w in (0..windows).rev() {
            for _ in 0..4 {
                acc = self.mont_mul(&acc, &acc);
            }
            let limb = exp.limbs.get(w / 16).copied().unwrap_or(0);
            let nibble = (limb >> ((w % 16) * 4)) & 0xF;
            // Constant-time table read: touch each entry.
            let mut sel = [0u64; LIMBS];
            for (i, entry) in table.iter().enumerate() {
                let mask = u64::from(i as u64 == nibble).wrapping_neg();
                for (s, e) in sel.iter_mut().zip(entry) {
                    *s |= *e & mask;
                }
            }
            acc = self.mont_mul(&acc, &sel);
        }
        let out = self.mont_mul(&acc, &one);
        table = core::hint::black_box([[0; LIMBS]; 16]);
        let _ = table;
        BigInteger { limbs: out }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_mod_small_numbers() {
        let n = Modulus::new(&BigInteger::from_u64(1_000_000_007)).unwrap();
        let r = n.exp_mod(&[2], &BigInteger::from_u64(10));
        assert_eq!(r, BigInteger::from_u64(1024));
        let r = n.exp_mod(&3u64.to_le_bytes(), &BigInteger::from_u64(1_000_000_006));
        assert_eq!(r, BigInteger::from_u64(1));
        let r = n.exp_mod(&[5], &BigInteger::ZERO);
        assert_eq!(r, BigInteger::from_u64(1));
    }

    #[test]
    fn exp_mod_33_bit_modulus_has_pow2_factor() {
        // PARITY: n has 33 bits (j = 1). Values from Python with c = 1 + 2^-32 mod n.
        let n = Modulus::new(&BigInteger::from_u64(0x1_0000_1235)).unwrap();
        assert_eq!(n.pow2_parity_factor().unwrap()[0], 2_738_609_024);
        let r = n.exp_mod(&[7], &BigInteger::from_u64(10));
        assert_eq!(r, BigInteger::from_u64(1_894_089_262));
        // 7^10 mod n = 282475249 is the correct number. The C++ does not give it.
        assert_ne!(r, BigInteger::from_u64(282_475_249));
    }

    #[test]
    fn exp_mod_2_pow_32_plus_1_gives_zero() {
        // c = 1 + 2^-32 = 0 mod (2^32 + 1). The C++ gives zero or crashes.
        let n = Modulus::new(&BigInteger::from_u64(0x1_0000_0001)).unwrap();
        assert!(n.exp_mod(&[7], &BigInteger::from_u64(3)).is_zero());
    }

    #[test]
    fn pow2_parity_factor_only_for_32j_plus_1_bits() {
        for (v, has) in [
            (3u64, false),
            (0x1_0000_0001, true),
            (0xFFFF_FFFF, false),
            (0x3_0000_0001, false),
        ] {
            let n = Modulus::new(&BigInteger::from_u64(v)).unwrap();
            assert_eq!(n.pow2_parity_factor().is_some(), has, "{v:#x}");
        }
        // 2017 bits (j = 63): no PARITY path, the Rust code gives the correct number.
        let mut bytes = [0u8; 253];
        bytes[0] = 0x45;
        bytes[252] = 0x01;
        let n = Modulus::new(&BigInteger::from_le_bytes(&bytes).unwrap()).unwrap();
        assert_eq!(n.bit_len(), 2017);
        assert!(n.pow2_parity_factor().is_none());
        assert_eq!(n.exp_mod(&[3], &BigInteger::from_u64(2)), BigInteger::from_u64(9));
        // 1985 bits (j = 62): the PARITY path is on.
        let mut bytes = [0u8; 249];
        bytes[0] = 0x45;
        bytes[248] = 0x01;
        let n = Modulus::new(&BigInteger::from_le_bytes(&bytes).unwrap()).unwrap();
        assert_eq!(n.bit_len(), 1985);
        assert!(n.pow2_parity_factor().is_some());
    }

    #[test]
    fn exp_mod_zero_base_gives_zero() {
        // BUG(fixed): the C++ gives 0 bytes, loops or crashes. Rust gives zero.
        let n = Modulus::new(&BigInteger::from_u64(1_000_000_007)).unwrap();
        assert!(
            n.exp_mod(&1_000_000_007u64.to_le_bytes(), &BigInteger::from_u64(5))
                .is_zero()
        );
        assert!(n.exp_mod(&[], &BigInteger::from_u64(5)).is_zero());
    }

    #[test]
    fn exp_mod_modulus_one_gives_zero() {
        let n = Modulus::new(&BigInteger::from_u64(1)).unwrap();
        assert!(n.exp_mod(&[7], &BigInteger::from_u64(3)).is_zero());
    }

    #[test]
    fn modulus_new_even_gives_none() {
        assert!(Modulus::new(&BigInteger::from_u64(10)).is_none());
        assert!(Modulus::new(&BigInteger::ZERO).is_none());
    }

    #[test]
    fn set_too_large_gives_none() {
        let mut bytes = [0u8; 257];
        bytes[256] = 1;
        assert!(BigInteger::from_le_bytes(&bytes).is_none());
        bytes[256] = 0;
        assert!(BigInteger::from_le_bytes(&bytes).is_some());
    }

    #[test]
    fn byte_len_zero_is_one() {
        assert_eq!(BigInteger::ZERO.byte_len(), 1);
        assert_eq!(BigInteger::from_u64(0x1FF).byte_len(), 2);
    }

    #[test]
    fn le_cmp_orders_numbers() {
        use core::cmp::Ordering::*;
        assert_eq!(le_cmp(&[1, 2], &[1, 2, 0]), Equal);
        assert_eq!(le_cmp(&[0, 1], &[255]), Greater);
        assert_eq!(le_cmp(&[], &[1]), Less);
    }
}
