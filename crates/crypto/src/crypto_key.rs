//! Key generation helpers and the Diffie-Hellman exchange.
//!
//! C++ source: `BloodCrypto/key/CryptoKey.cpp` (`CryptoKey`, `Dh`,
//! LobbyGate 0x52750..0x55F00).
//!
//! Ported: `CryptoKey::generateBigNumber`, `Dh::Setup`, `Dh::Process`
//! (state 0, the server side), `Dh::setupFactors`, `Dh::getValue`,
//! `Dh::GetKey`.
//!
//! Not ported: `Dh::Start` (0x556f0) and `CryptoKey::generatePrimeNumber`
//! (0x52820). They are the side that starts the exchange. No code in the
//! lift calls them: the client starts the exchange.

use crate::big_integer::{BigInteger, MAX_SET_BYTES, Modulus, le_bit_len, le_cmp};
use crate::error::CryptoError;
use crate::prng::Prng;

/// Fills `out[..bytes]` with a random odd number of exactly `bits` bits.
/// Gives the byte count.
///
/// PDB: `CryptoKey::generateBigNumber` (0x52750).
pub fn generate_big_number(bits: usize, out: &mut [u8], prng: &mut Prng) -> Option<usize> {
    if !(8..=4096).contains(&bits) {
        return None;
    }
    let bytes = bits.div_ceil(8);
    let out = out.get_mut(..bytes)?;
    let mask = if bits & 7 == 0 {
        0xFF
    } else {
        0xFFu8 >> (8 - (bits & 7))
    };
    let top = 1u8 << ((bits - 1) & 7);
    prng.generate(out);
    let last = out.last_mut()?;
    *last = top | (mask & *last);
    let first = out.first_mut()?;
    *first |= 1;
    Some(bytes)
}

/// The largest byte count of the prime: `Dh::setupFactors` accepts
/// `(2 * bits + 7) >> 3` bytes and `bits` is at most 512.
const MAX_P_BYTES: usize = 128;

/// One Diffie-Hellman exchange, the side that answers.
///
/// PDB: `Dh` (`_bits`, `_state`, `_g`, `_p`, `_x`, `_y`).
#[derive(Clone, Debug)]
pub struct Dh {
    bits: usize,
    state: i8,
    g: BigInteger,
    /// `None`: the prime is even. The C++ `ExpMod` gives zero for it.
    p: Option<Modulus>,
    x: BigInteger,
    /// The value of the peer, reduced modulo `p`.
    y: BigInteger,
    /// PDB: `_y.isZero()` on the value before the reduction.
    y_is_zero: bool,
}

/// Reads `[len: i32][bytes]`. `len` must be more than 0.
fn read_factor(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, rest) = data.split_first_chunk::<4>()?;
    let len = usize::try_from(i32::from_le_bytes(*len)).ok()?;
    if len == 0 {
        return None;
    }
    rest.split_at_checked(len)
}

impl Dh {
    /// Makes an exchange for a key of `bits` bits (32 to 512).
    ///
    /// PDB: `Dh::Setup` (0x55610).
    pub fn setup(bits: usize) -> Option<Self> {
        if !(32..=512).contains(&bits) {
            return None;
        }
        Some(Self {
            bits,
            state: 0,
            g: BigInteger::ZERO,
            p: None,
            x: BigInteger::ZERO,
            y: BigInteger::ZERO,
            y_is_zero: true,
        })
    }

    /// Takes the factors of the peer and writes the public value of this
    /// side into `out`. Gives the count of bytes written.
    ///
    /// PDB: `Dh::Process` (0x55980), the `_state == 0` path.
    ///
    /// // LIFT: the `_state == 1` path (the answer for the side that called
    /// // `Dh::Start`) is not ported. See the module doc.
    pub fn process(&mut self, input: &[u8], out: &mut [u8], prng: &mut Prng) -> Result<usize, CryptoError> {
        if self.state != 0 {
            return Err(CryptoError::KeyExchange);
        }
        self.setup_factors(input).ok_or(CryptoError::KeyExchange)?;
        let n = self.get_value(out, prng).ok_or(CryptoError::KeyExchange)?;
        self.state = -1;
        Ok(n)
    }

    /// Reads `[len][g][len][p][len][y]`.
    ///
    /// PDB: `Dh::setupFactors` (0x55bb0).
    fn setup_factors(&mut self, data: &[u8]) -> Option<()> {
        if data.len() <= 4 {
            return None;
        }
        let (g, rest) = read_factor(data)?;
        let (p, rest) = read_factor(rest)?;
        if p.len() > (2 * self.bits + 7) >> 3 {
            return None;
        }
        let (y, _) = read_factor(rest)?;
        // PDB: BigInteger::Set refuses more than 0x200 bytes.
        if g.len() > MAX_SET_BYTES || p.len() > MAX_P_BYTES || y.len() > MAX_SET_BYTES {
            return None;
        }
        // PDB: Dh::pNotAboveG. The prime must be more than the generator.
        if le_cmp(p, g) != core::cmp::Ordering::Greater {
            return None;
        }
        let p_value = BigInteger::from_le_bytes(p)?;
        // `g` is less than `p`, so it fits.
        self.g = BigInteger::from_le_bytes(g)?;
        self.p = Modulus::new(&p_value);
        self.y_is_zero = le_bit_len(y) == 0;
        self.y = match &self.p {
            Some(m) => m.reduce_le_bytes(y),
            None => BigInteger::ZERO,
        };
        Some(())
    }

    fn exp_mod(&self, base: &BigInteger) -> BigInteger {
        let mut bytes = [0u8; MAX_P_BYTES];
        base.write_le_bytes(&mut bytes);
        match &self.p {
            Some(m) => m.exp_mod(&bytes, &self.x),
            // PDB: BigInteger::ExpMod gives zero for an even modulus.
            None => BigInteger::ZERO,
        }
    }

    /// Makes the secret `x` and writes `g^x mod p`.
    ///
    /// PDB: `Dh::getValue` (0x55d80).
    ///
    /// // PARITY: `x` has `max(bits / 2, 64)` bits. A 128-bit exchange has a
    /// // 64-bit secret. The client code has the same rule.
    ///
    /// // BUG(fixed): a zero generator `g`. C++ `ExpMod` gives 0 bytes, loops or
    /// // crashes (see `Modulus::exp_mod`). Fix: the Rust code writes 1 zero
    /// // byte. Client sees: no change for a valid `g`.
    fn get_value(&mut self, out: &mut [u8], prng: &mut Prng) -> Option<usize> {
        let half = (self.bits >> 1).max(64);
        if out.is_empty() || out.len() < (2 * self.bits + 7) >> 3 {
            return None;
        }
        let mut buffer = [0u8; 128];
        let count = generate_big_number(half, &mut buffer, prng)?;
        self.x = BigInteger::from_le_bytes(buffer.get(..count)?)?;
        buffer = core::hint::black_box([0; 128]);
        let _ = buffer;
        let value = self.exp_mod(&self.g);
        let length = value.byte_len();
        match out.get_mut(..length) {
            Some(dst) => {
                value.write_le_bytes(dst);
                Some(length)
            }
            None => Some(0),
        }
    }

    /// Writes the shared key: `(bits + 7) >> 3` bytes of `y^x mod p`. A
    /// short number repeats. Gives the key size.
    ///
    /// PDB: `Dh::GetKey` (0x55a00).
    ///
    /// // BUG(fixed): 0x55a00 divides by `count`, which can be 0. A result
    /// // above 128 bytes cannot occur (the prime has at most 128 bytes). But
    /// // a peer value `y` that is a nonzero multiple of `p` (for example
    /// // `y == p`) gives a zero `ExpMod` result. C++ `ExpMod` then gives 0
    /// // bytes, loops or crashes (see `Modulus::exp_mod`). Fix: the key is all
    /// // zero bytes (`count` 1). Client sees: a peer with such a `y` gets a
    /// // zero key, not a server crash.
    pub fn get_key(&self, out: &mut [u8]) -> Option<usize> {
        let size = self.bits.div_ceil(8);
        let out = out.get_mut(..size)?;
        if self.y_is_zero || self.x.is_zero() {
            return None;
        }
        let r = self.exp_mod(&self.y);
        let count = r.byte_len();
        let mut buffer = [0u8; MAX_P_BYTES];
        let bytes = buffer.get_mut(..count)?;
        r.write_le_bytes(bytes);
        for (o, b) in out.iter_mut().zip(bytes.iter().cycle()) {
            *o = *b;
        }
        buffer = core::hint::black_box([0; MAX_P_BYTES]);
        let _ = buffer;
        Some(size)
    }
}
