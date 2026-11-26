//! Blowfish in ECB mode with zero padding, with 8 or 16 rounds.
//!
//! C++ source: `BloodCrypto/crypto/blowfish.cpp` (CacheGate 0x35f70..0x36800).
//! No code in the lift uses this cipher (`Crypto::Create` can make it).
//!
//! // PARITY: a block is two little-endian 32-bit words (standard Blowfish
//! // uses big-endian words). The 8 round mode uses P[0..8] for the rounds and
//! // P[16], P[17] for the last step. The result is not the standard Blowfish.
#![allow(clippy::cast_possible_truncation)] // Reason: the cipher takes bytes out of 32-bit words on purpose.

use crate::blowfish_data::{P, S};
use crate::error::CryptoError;

/// The block size in bytes. PDB: `Blowfish::BlockSize` (returns 8).
pub const BLOCK_SIZE: usize = 8;

/// A Blowfish key schedule. PDB: `Blowfish` (`_round`, `_pbox[18]`, `_sbox[1024]`).
#[derive(Clone)]
pub struct Blowfish {
    round: usize,
    pbox: [u32; 18],
    sbox: Box<[u32; 1024]>,
}

impl core::fmt::Debug for Blowfish {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Do not print the key.
        f.debug_struct("Blowfish")
            .field("round", &self.round)
            .finish_non_exhaustive()
    }
}

impl Drop for Blowfish {
    fn drop(&mut self) {
        // PDB: Blowfish::Cleanup (0x36190).
        self.pbox = core::hint::black_box([0; 18]);
        self.sbox.fill(0);
    }
}

/// PDB: the macro `BF_F` in blowfish.cpp.
#[inline(always)]
fn bf_f(s: &[u32; 1024], x: u32) -> u32 {
    let [a, b, c, d] = x.to_be_bytes().map(usize::from);
    (s[a].wrapping_add(s[256 + b]) ^ s[512 + c]).wrapping_add(s[768 + d])
}

impl Blowfish {
    /// Makes the key schedule.
    ///
    /// `round` is 0 (= 16), 8 or 16, else `InvalidParam`. The key has 4 to 56
    /// bytes, else `InvalidKey`.
    ///
    /// PDB: `Blowfish::Setup` (0x361d0).
    pub fn setup(key: &[u8], round: usize) -> Result<Self, CryptoError> {
        if round != 0 && round != 8 && round != 16 {
            return Err(CryptoError::InvalidParam);
        }
        if !(4..=56).contains(&key.len()) {
            return Err(CryptoError::InvalidKey);
        }
        let mut bf = Self {
            round: if round == 0 { 16 } else { round },
            pbox: P,
            sbox: Box::new(S),
        };
        let mut bytes = key.iter().copied().cycle();
        for p in &mut bf.pbox {
            let mut w = 0u32;
            for _ in 0..4 {
                w = (w << 8) | u32::from(bytes.next().unwrap_or(0));
            }
            *p ^= w;
        }
        let (mut l, mut r) = (0u32, 0u32);
        for i in (0..18).step_by(2) {
            (l, r) = bf.encrypt_words(l, r);
            bf.pbox[i] = l;
            bf.pbox[i + 1] = r;
        }
        for i in (0..1024).step_by(2) {
            (l, r) = bf.encrypt_words(l, r);
            bf.sbox[i] = l;
            bf.sbox[i + 1] = r;
        }
        Ok(bf)
    }

    /// PDB: file-static `encrypt` (0x35fa0).
    fn encrypt_words(&self, mut l: u32, mut r: u32) -> (u32, u32) {
        for pair in self.pbox[..self.round].as_chunks::<2>().0 {
            let t = pair[0] ^ l;
            r ^= pair[1] ^ bf_f(&self.sbox, t);
            l = bf_f(&self.sbox, r) ^ t;
        }
        (r ^ self.pbox[17], l ^ self.pbox[16])
    }

    /// PDB: file-static `decrypt` (0x360a0).
    fn decrypt_words(&self, xl: u32, xr: u32) -> (u32, u32) {
        let mut l = xr ^ self.pbox[16];
        let mut r = xl ^ self.pbox[17];
        for pair in self.pbox[..self.round].as_chunks::<2>().0.iter().rev() {
            let t = bf_f(&self.sbox, r) ^ l;
            l = pair[0] ^ t;
            r ^= bf_f(&self.sbox, t) ^ pair[1];
        }
        (l, r)
    }

    /// Gives the size after encryption: `size` rounded up to 8.
    /// PDB: `Blowfish::EncSize` (0x35f90).
    pub const fn enc_size(size: usize) -> usize {
        (size + 7) & !7
    }

    fn apply(&self, data: &mut [u8], f: impl Fn(&Self, u32, u32) -> (u32, u32)) -> Result<(), CryptoError> {
        let (blocks, rest) = data.as_chunks_mut::<BLOCK_SIZE>();
        if !rest.is_empty() {
            return Err(CryptoError::InvalidSize);
        }
        for block in blocks {
            let v = u64::from_le_bytes(*block);
            let (l, r) = f(self, v as u32, (v >> 32) as u32);
            *block = (u64::from(l) | (u64::from(r) << 32)).to_le_bytes();
        }
        Ok(())
    }

    /// Encrypts `data` in place. The length must be a multiple of 8.
    pub fn encrypt_in_place(&self, data: &mut [u8]) -> Result<(), CryptoError> {
        self.apply(data, Self::encrypt_words)
    }

    /// Decrypts `data` in place. The length must be a multiple of 8.
    ///
    /// PDB: `Blowfish::Decrypt`.
    ///
    /// // BUG(fixed): the C++ code reads a full block when the size is not a
    /// // multiple of 8. Fix: refuse such a size. Client sees: same.
    pub fn decrypt_in_place(&self, data: &mut [u8]) -> Result<(), CryptoError> {
        self.apply(data, Self::decrypt_words)
    }

    /// Encrypts `src` into `dst` with zero padding. Gives the count of bytes written.
    ///
    /// PDB: `Blowfish::Encrypt` (0x366a0).
    ///
    /// // BUG(fixed): 0x366a0 checks `*encCount < size` but writes the size
    /// // rounded up to 8. Fix: check the rounded size. Client sees: same.
    pub fn encrypt(&self, src: &[u8], dst: &mut [u8]) -> Result<usize, CryptoError> {
        let n = Self::enc_size(src.len());
        let Some(dst) = dst.get_mut(..n) else {
            return Err(CryptoError::InvalidSize);
        };
        let (head, pad) = dst.split_at_mut(src.len());
        head.copy_from_slice(src);
        pad.fill(0);
        self.encrypt_in_place(dst)?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blowfish_setup_bad_round_fails() {
        assert_eq!(
            Blowfish::setup(&[1; 16], 4).unwrap_err(),
            CryptoError::InvalidParam
        );
    }

    #[test]
    fn blowfish_setup_bad_key_size_fails() {
        assert_eq!(Blowfish::setup(&[1; 3], 0).unwrap_err(), CryptoError::InvalidKey);
        assert_eq!(Blowfish::setup(&[1; 57], 0).unwrap_err(), CryptoError::InvalidKey);
        assert!(Blowfish::setup(&[1; 56], 16).is_ok());
    }

    #[test]
    fn blowfish_decrypt_partial_block_fails() {
        let bf = Blowfish::setup(&[1; 8], 8).unwrap();
        assert_eq!(
            bf.decrypt_in_place(&mut [0; 9]).unwrap_err(),
            CryptoError::InvalidSize
        );
    }
}
