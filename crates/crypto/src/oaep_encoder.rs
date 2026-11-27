//! The OAEP-like block encoder of the RSA code.
//!
//! C++ source: `BloodCrypto/crypto/encoder/oaep_encoder.cpp` (`OaepEncoder`,
//! LobbyGate 0x5A910..0x5B0xx). The hash is RIPEMD-128 and the mask
//! generator is [`crate::mgf`]. The result is not PKCS #1 OAEP (see the
//! `// PARITY:` notes in `mgf` and `ripemd160`).
//!
//! Block layout before the byte reversal (`k` = block size, `h` = 16):
//!
//! ```text
//! [0x00][masked seed: h][masked DB: k - h - 1]
//! DB = [lHash: h][zeros][0x01][message]
//! ```
//!
//! The C++ functions `os2i` and `i2os` (0x5A910, 0x5AA00) change the block to
//! and from a little-endian number. `k` is a multiple of 4, so each of them
//! is a full byte reversal.

use crate::error::CryptoError;
use crate::prng::Prng;
use crate::{mgf, ripemd128};

const H: usize = ripemd128::SIZE;

/// The largest block: 1024 bits. `Rsa` accepts 64 to 1024 bits.
pub const MAX_BLOCK: usize = 128;

/// PDB: `nullparam` (oaep_encoder.obj, LobbyGate 0x93F20). The default label.
const NULLPARAM: [u8; 16] = [0; 16];

/// The sizes of the encoder. PDB: `OaepEncoder` (`_blockSize`, `_maxSize`, `_dbSize`).
#[derive(Clone, Copy, Debug)]
pub struct OaepEncoder {
    block_size: usize,
    max_size: usize,
}

impl OaepEncoder {
    /// Makes the encoder for a key of `bits` bits.
    ///
    /// PDB: `OaepEncoder::Setup` (0x5ABA0).
    pub fn setup(bits: usize) -> Result<Self, CryptoError> {
        let k = (bits.div_ceil(8) + 3) & !3;
        if !(2 * H + 2..=MAX_BLOCK).contains(&k) {
            return Err(CryptoError::EncoderSetup);
        }
        Ok(Self {
            block_size: k,
            max_size: k - 2 * H - 2,
        })
    }

    /// The size of one encoded block in bytes.
    pub const fn block_size(&self) -> usize {
        self.block_size
    }

    /// The largest message size for one block.
    pub const fn max_size(&self) -> usize {
        self.max_size
    }

    const fn db_size(&self) -> usize {
        self.block_size - H - 1
    }

    /// Encodes `input` into `out[..block_size]`.
    ///
    /// PDB: `OaepEncoder::Encode` (0x5AAE0), `OaepEncoder::encode` (0x5AC40).
    pub fn encode(&self, input: &[u8], out: &mut [u8], prng: &mut Prng) -> Result<(), CryptoError> {
        if input.len() > self.max_size {
            return Err(CryptoError::InvalidSize);
        }
        let Some(out) = out.get_mut(..self.block_size) else {
            return Err(CryptoError::InvalidSize);
        };
        let db_size = self.db_size();
        let mut buffer = [0u8; MAX_BLOCK];
        let Some(db_plain) = buffer.get_mut(..db_size) else {
            return Err(CryptoError::InvalidSize);
        };
        let (l_hash, rest) = db_plain.split_at_mut(H);
        l_hash.copy_from_slice(&ripemd128::digest(&NULLPARAM));
        let ps_size = rest.len() - 1 - input.len();
        let (_, one_and_msg) = rest.split_at_mut(ps_size);
        if let Some((one, msg)) = one_and_msg.split_first_mut() {
            *one = 1;
            msg.copy_from_slice(input);
        }

        let mut seed = [0u8; H];
        prng.generate(&mut seed);
        let (head, db) = out.split_at_mut(1 + H);
        mgf::generate(&seed, db);
        for (d, b) in db.iter_mut().zip(db_plain.iter()) {
            *d ^= *b;
        }
        let Some((first, masked_seed)) = head.split_first_mut() else {
            return Err(CryptoError::InvalidSize);
        };
        mgf::generate(db, masked_seed);
        for (m, s) in masked_seed.iter_mut().zip(seed) {
            *m ^= s;
        }
        *first = 0;
        // PDB: `os2i` (LobbyGate 0x5A910). Word reversal plus byte swap = byte reversal (k % 4 == 0).
        out.reverse();
        buffer = core::hint::black_box([0; MAX_BLOCK]);
        seed = core::hint::black_box([0; H]);
        let _ = (buffer, seed);
        Ok(())
    }

    /// Decodes one block. `data` is changed in place. Gives the message size.
    ///
    /// PDB: `OaepEncoder::Decode` (0x5AB10), `OaepEncoder::decode` (0x5AEB0).
    ///
    /// // BUG(fixed): 0x5AEB0 does not compare lHash with the label hash and
    /// // does not test the first byte. A block that no correct sender can make
    /// // is accepted. Fix: the two tests are made, with no early exit.
    /// // Client sees: same (a correct client sets the two fields).
    pub fn decode(&self, data: &mut [u8], out: &mut [u8]) -> Result<usize, CryptoError> {
        if data.len() != self.block_size || out.len() < self.max_size {
            return Err(CryptoError::InvalidSize);
        }
        // PDB: `i2os` (LobbyGate 0x5AA00). Word reversal plus byte swap = byte reversal (k % 4 == 0).
        data.reverse();
        let db_size = self.db_size();
        let Some((first, rest)) = data.split_first() else {
            return Err(CryptoError::InvalidSize);
        };
        let (masked_seed, db) = rest.split_at(H);

        let mut seed = [0u8; H];
        mgf::generate(db, &mut seed);
        for (s, m) in seed.iter_mut().zip(masked_seed) {
            *s ^= *m;
        }
        let mut buffer = [0u8; MAX_BLOCK];
        let Some(plain) = buffer.get_mut(..db_size) else {
            return Err(CryptoError::InvalidSize);
        };
        mgf::generate(&seed, plain);
        for (p, d) in plain.iter_mut().zip(db) {
            *p ^= *d;
        }
        let (l_hash, body) = plain.split_at(H);

        // Collect each fault in one flag. Do not stop at the first fault.
        let mut bad = *first;
        for (a, b) in l_hash.iter().zip(ripemd128::digest(&NULLPARAM)) {
            bad |= *a ^ b;
        }
        // Find the 0x01 after the zeros, with a scan of the full body.
        let mut index = 0usize;
        let mut found = 0u8;
        let mut dirty = 0u8;
        for (i, byte) in body.iter().enumerate() {
            let is_one = u8::from(*byte == 1) & (1 ^ found) & (1 ^ dirty);
            index |= i & usize::from(is_one).wrapping_neg();
            dirty |= u8::from(*byte != 0) & (1 ^ found) & (1 ^ is_one);
            found |= is_one;
        }
        bad |= 1 ^ found;
        let result = if bad == 0 {
            let msg = body.get(index + 1..).unwrap_or(&[]);
            match out.get_mut(..msg.len()) {
                Some(dst) => {
                    dst.copy_from_slice(msg);
                    Ok(msg.len())
                }
                None => Err(CryptoError::InvalidSize),
            }
        } else {
            Err(CryptoError::Decode)
        };
        buffer = core::hint::black_box([0; MAX_BLOCK]);
        seed = core::hint::black_box([0; H]);
        let _ = (buffer, seed);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prng() -> Prng {
        Prng::from_seed(&[7; 128]).unwrap()
    }

    #[test]
    fn oaep_encoder_setup_sizes() {
        let e = OaepEncoder::setup(1024).unwrap();
        assert_eq!((e.block_size(), e.max_size()), (128, 94));
        let e = OaepEncoder::setup(512).unwrap();
        assert_eq!((e.block_size(), e.max_size()), (64, 30));
        assert_eq!(OaepEncoder::setup(64).unwrap_err(), CryptoError::EncoderSetup);
        assert_eq!(OaepEncoder::setup(2048).unwrap_err(), CryptoError::EncoderSetup);
    }

    #[test]
    fn oaep_encoder_round_trip_each_size() {
        let e = OaepEncoder::setup(512).unwrap();
        let mut prng = prng();
        for size in 0..=e.max_size() {
            let msg: Vec<u8> = (0..size).map(|i| u8::try_from(i).unwrap() ^ 0x5A).collect();
            let mut block = [0u8; 64];
            e.encode(&msg, &mut block, &mut prng).unwrap();
            assert_eq!(block[63], 0, "the top byte of the number is zero");
            let mut out = [0u8; 30];
            let n = e.decode(&mut block, &mut out).unwrap();
            assert_eq!(&out[..n], &msg[..]);
        }
    }

    #[test]
    fn oaep_encoder_encode_too_long_fails() {
        let e = OaepEncoder::setup(512).unwrap();
        let mut block = [0u8; 64];
        assert_eq!(
            e.encode(&[0; 31], &mut block, &mut prng()).unwrap_err(),
            CryptoError::InvalidSize
        );
        assert_eq!(
            e.encode(&[0; 30], &mut block[..63], &mut prng()).unwrap_err(),
            CryptoError::InvalidSize
        );
    }

    #[test]
    fn oaep_encoder_decode_bad_block_fails() {
        let e = OaepEncoder::setup(512).unwrap();
        let mut out = [0u8; 30];
        assert_eq!(
            e.decode(&mut [0u8; 64], &mut out).unwrap_err(),
            CryptoError::Decode
        );
        assert_eq!(
            e.decode(&mut [0u8; 60], &mut out).unwrap_err(),
            CryptoError::InvalidSize
        );
        assert_eq!(
            e.decode(&mut [0u8; 64], &mut out[..29]).unwrap_err(),
            CryptoError::InvalidSize
        );
        // A changed top byte (the 0x00 field) fails.
        let mut block = [0u8; 64];
        e.encode(b"abc", &mut block, &mut prng()).unwrap();
        block[63] = 1;
        assert_eq!(e.decode(&mut block, &mut out).unwrap_err(), CryptoError::Decode);
    }
}
