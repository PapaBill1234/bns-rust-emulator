//! Counter mode over AES-128.
//!
//! C++ source: `BloodCrypto/crypto/mode/ctr.cpp` (`Ctr`). The only user in
//! the lift is `Prng`.

use crate::aes128::{Aes128, BLOCK_SIZE};
use crate::error::CryptoError;

/// A counter mode key stream.
///
/// PDB: `Ctr` (`_crypto`, `_counter[32]`, `_stream[32]`, `_pos`). The C++
/// class takes a `Crypto*`. The lift uses AES-128 only, so the Rust type
/// owns an [`Aes128`].
#[derive(Clone, Debug)]
pub struct Ctr {
    aes: Aes128,
    counter: [u8; BLOCK_SIZE],
    stream: [u8; BLOCK_SIZE],
    pos: usize,
}

impl Drop for Ctr {
    fn drop(&mut self) {
        self.counter = core::hint::black_box([0; BLOCK_SIZE]);
        self.stream = core::hint::black_box([0; BLOCK_SIZE]);
    }
}

impl Ctr {
    /// Sets the key and the start counter. Uses the first 16 bytes of `key`
    /// and at most 16 bytes of `iv`.
    ///
    /// PDB: `Ctr::Setup(crypto, round, key, keySize, iv, ivSize)`.
    pub fn setup(key: &[u8], iv: &[u8]) -> Result<Self, CryptoError> {
        let aes = Aes128::setup(key)?;
        let mut counter = [0u8; BLOCK_SIZE];
        for (c, v) in counter.iter_mut().zip(iv) {
            *c = *v;
        }
        let mut stream = counter;
        aes.encrypt_block(&mut stream);
        Ok(Self {
            aes,
            counter,
            stream,
            pos: 0,
        })
    }

    /// Encrypts or decrypts `data` in place (the two operations are equal).
    ///
    /// PDB: `Ctr::Encrypt`, `Ctr::Decrypt`.
    ///
    /// // BUG(fixed): Ctr::Encrypt does not set `*encCount`. Fix: the size is
    /// // the size of `data`. Client sees: same.
    pub fn apply(&mut self, data: &mut [u8]) {
        for byte in data {
            if self.pos == BLOCK_SIZE {
                // The counter is a little-endian number: byte 0 first, then the carry.
                for c in &mut self.counter {
                    *c = c.wrapping_add(1);
                    if *c != 0 {
                        break;
                    }
                }
                self.stream = self.counter;
                self.aes.encrypt_block(&mut self.stream);
                self.pos = 0;
            }
            *byte ^= self.stream.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
        }
    }
}
