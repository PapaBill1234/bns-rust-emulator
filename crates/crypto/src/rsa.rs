//! RSA with the BloodCrypto block encoder.
//!
//! C++ source: `BloodCrypto/crypto/rsa.cpp` (`Rsa`, `RsaPublic`,
//! `RsaPrivate`, LobbyGate 0x52A40..0x53720).
//!
//! Key blobs (all numbers little-endian):
//!
//! | Type | Layout |
//! | --- | --- |
//! | Public | `[len: i32][n: len bytes]` |
//! | Private | `[len: i32][n: len bytes][len: i32][d: len bytes]` |
//!
//! The public exponent is 65537 (`Rsa::_e`).
//!
//! This crate holds no key. The host gives the key blob from its
//! configuration. Never put a key in the source: write `keyhere`.

use crate::big_integer::{BigInteger, MAX_SET_BYTES, Modulus};
use crate::error::CryptoError;
use crate::oaep_encoder::{MAX_BLOCK, OaepEncoder};
use crate::prng::Prng;

/// PDB: `Rsa::_e`. `Rsa::Rsa` (inline in rsa.h) sets it to 65537.
const E: u64 = 65537;

/// Reads `[len: i32][bytes]` from the start of `blob`. Gives the bytes and the rest.
///
/// // BUG(fixed): RsaPublic::Setup (0x532A0) and RsaPrivate::Setup (0x53560)
/// // read `len` bytes with no test against `keySize` (read past the key
/// // blob). Fix: test the length. Client sees: same.
fn read_number(blob: &[u8]) -> Result<(&[u8], &[u8]), CryptoError> {
    let (len, rest) = blob.split_first_chunk::<4>().ok_or(CryptoError::InvalidKey)?;
    let len = usize::try_from(i32::from_le_bytes(*len)).map_err(|_| CryptoError::InvalidKey)?;
    // PDB: BigInteger::Set refuses more than 0x200 bytes.
    if len > MAX_SET_BYTES {
        return Err(CryptoError::InvalidKey);
    }
    rest.split_at_checked(len).ok_or(CryptoError::InvalidKey)
}

/// PDB: the range test at the start of `RsaPublic::Setup` and `RsaPrivate::Setup`.
///
/// // BUG(fixed): 0x532A0 and 0x53560 set the default 512 for `bits == 0`,
/// // but the range test refuses 0 first. Fix: no default. Client sees: same.
fn check_bits(bits: usize) -> Result<(), CryptoError> {
    if !(64..=1024).contains(&bits) || !bits.is_multiple_of(64) {
        return Err(CryptoError::InvalidParam);
    }
    Ok(())
}

/// The modulus. `None`: the number is even or has more than 2048 bits. Then
/// the C++ `ExpMod` gives zero (see `Rsa::encrypt`, the `<= 2048` guard).
#[derive(Clone, Debug)]
struct RsaModulus(Option<Modulus>);

impl RsaModulus {
    fn new(n: &[u8]) -> Self {
        Self(BigInteger::from_le_bytes(n).and_then(|n| Modulus::new(&n)))
    }

    fn exp_mod(&self, base: &[u8], exp: &BigInteger) -> BigInteger {
        match &self.0 {
            Some(m) => m.exp_mod(base, exp),
            None => BigInteger::ZERO,
        }
    }
}

/// PDB: `Rsa::EncSize`.
fn enc_size(encoder: &OaepEncoder, size: usize) -> usize {
    encoder.block_size() * size.div_ceil(encoder.max_size())
}

/// PDB: `Rsa::encrypt` (0x52A60).
fn encrypt(
    encoder: &OaepEncoder,
    n: &RsaModulus,
    key: &BigInteger,
    src: &[u8],
    dst: &mut [u8],
    prng: &mut Prng,
) -> Result<usize, CryptoError> {
    let total = enc_size(encoder, src.len());
    let Some(dst) = dst.get_mut(..total) else {
        return Err(CryptoError::InvalidSize);
    };
    let k = encoder.block_size();
    for (chunk, out) in src.chunks(encoder.max_size()).zip(dst.chunks_mut(k)) {
        let mut buf = [0u8; MAX_BLOCK];
        let Some(block) = buf.get_mut(..k) else {
            return Err(CryptoError::InvalidSize);
        };
        encoder.encode(chunk, block, prng)?;
        let r = n.exp_mod(block, key);
        // PDB: the result is copied only if it fits in the block. Else the block is zero.
        if r.byte_len() <= k {
            r.write_le_bytes(out);
        } else {
            out.fill(0);
        }
        buf = core::hint::black_box([0; MAX_BLOCK]);
        let _ = buf;
    }
    Ok(total)
}

/// PDB: `Rsa::decrypt` (0x52DE0). In place: the plain bytes go to the start of `data`.
fn decrypt_in_place(
    encoder: &OaepEncoder,
    n: &RsaModulus,
    key: &BigInteger,
    data: &mut [u8],
) -> Result<usize, CryptoError> {
    let k = encoder.block_size();
    if !data.len().is_multiple_of(k) {
        return Err(CryptoError::InvalidSize);
    }
    let mut written = 0usize;
    for index in 0..data.len() / k {
        let mut buf = [0u8; MAX_BLOCK];
        let Some(block) = buf.get_mut(..k) else {
            return Err(CryptoError::InvalidSize);
        };
        let r = n.exp_mod(data.get(index * k..(index + 1) * k).unwrap_or(&[]), key);
        // PDB: a result above the block size does not decode (the size test in Decode).
        if r.byte_len() > k {
            return Err(CryptoError::Decode);
        }
        r.write_le_bytes(block);
        let mut plain = [0u8; MAX_BLOCK];
        let len = encoder.decode(block, &mut plain)?;
        // The plain bytes of one block are shorter than the block. The write
        // stays below the next block that is not read yet.
        if let (Some(dst), Some(src)) = (data.get_mut(written..written + len), plain.get(..len)) {
            dst.copy_from_slice(src);
        }
        written += len;
        buf = core::hint::black_box([0; MAX_BLOCK]);
        plain = core::hint::black_box([0; MAX_BLOCK]);
        let _ = (buf, plain);
    }
    Ok(written)
}

/// An RSA public key. PDB: `RsaPublic`.
#[derive(Clone, Debug)]
pub struct RsaPublic {
    encoder: OaepEncoder,
    n: RsaModulus,
    e: BigInteger,
}

impl RsaPublic {
    /// Reads a public key blob for a key of `bits` bits.
    ///
    /// PDB: `RsaPublic::Setup(key, keySize, round)` (0x532A0). `round` is the bit count.
    pub fn setup(key: &[u8], bits: usize) -> Result<Self, CryptoError> {
        check_bits(bits)?;
        if bits.div_ceil(8) + 4 > key.len() {
            return Err(CryptoError::InvalidParam);
        }
        let encoder = OaepEncoder::setup(bits)?;
        let (n, _) = read_number(key)?;
        Ok(Self {
            encoder,
            n: RsaModulus::new(n),
            e: BigInteger::from_u64(E),
        })
    }

    /// Gives the size after encryption. PDB: `Rsa::EncSize`.
    pub fn enc_size(&self, size: usize) -> usize {
        enc_size(&self.encoder, size)
    }

    /// Encrypts `src` into `dst`. Gives the count of bytes written.
    /// PDB: `RsaPublic::Encrypt` (0x53370).
    pub fn encrypt(&self, src: &[u8], dst: &mut [u8], prng: &mut Prng) -> Result<usize, CryptoError> {
        encrypt(&self.encoder, &self.n, &self.e, src, dst, prng)
    }

    /// Opens data that the private key made. The plain bytes go to the start
    /// of `data`. Gives their count. PDB: `RsaPublic::Decrypt` (0x533D0).
    pub fn decrypt_in_place(&self, data: &mut [u8]) -> Result<usize, CryptoError> {
        decrypt_in_place(&self.encoder, &self.n, &self.e, data)
    }
}

/// An RSA private key. PDB: `RsaPrivate`.
///
/// The exponent arithmetic is constant time for the bits of `d`.
#[derive(Clone, Debug)]
pub struct RsaPrivate {
    encoder: OaepEncoder,
    n: RsaModulus,
    d: BigInteger,
}

impl RsaPrivate {
    /// Reads a private key blob for a key of `bits` bits.
    ///
    /// PDB: `RsaPrivate::Setup(key, keySize, round)` (0x53560).
    ///
    /// // LIFT: `d` must fit in 2048 bits (C++: 4096). A key of at most 1024
    /// // bits has a `d` below `n`, so no valid key is refused.
    pub fn setup(key: &[u8], bits: usize) -> Result<Self, CryptoError> {
        check_bits(bits)?;
        if 2 * bits.div_ceil(8) + 8 > key.len() {
            return Err(CryptoError::InvalidParam);
        }
        let encoder = OaepEncoder::setup(bits)?;
        let (n, rest) = read_number(key)?;
        let (d, _) = read_number(rest)?;
        let d = BigInteger::from_le_bytes(d).ok_or(CryptoError::InvalidKey)?;
        Ok(Self {
            encoder,
            n: RsaModulus::new(n),
            d,
        })
    }

    /// Gives the size after encryption. PDB: `Rsa::EncSize`.
    pub fn enc_size(&self, size: usize) -> usize {
        enc_size(&self.encoder, size)
    }

    /// Encrypts `src` with the private exponent (the handshake-fail reply).
    /// PDB: `RsaPrivate::Encrypt` (0x53660).
    pub fn encrypt(&self, src: &[u8], dst: &mut [u8], prng: &mut Prng) -> Result<usize, CryptoError> {
        encrypt(&self.encoder, &self.n, &self.d, src, dst, prng)
    }

    /// Decrypts `data` in place. The plain bytes go to the start of `data`.
    /// Gives their count. PDB: `RsaPrivate::Decrypt` (0x536C0).
    pub fn decrypt_in_place(&self, data: &mut [u8]) -> Result<usize, CryptoError> {
        decrypt_in_place(&self.encoder, &self.n, &self.d, data)
    }
}
