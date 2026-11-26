//! The mask generator of the OAEP encoder.
//!
//! C++ source: `BloodCrypto/crypto/encoder/mgf.cpp`
//! (`MaskGenerator::generate`, LobbyGate 0x5EB40).

use crate::ripemd128;

/// The largest seed size. A longer seed is cut. PDB: the `1024` in 0x5EB40.
pub const MAX_SEED: usize = 1024;

/// Fills `out` with the mask of `seed`.
///
/// Gives `false` if `seed` or `out` is empty (the C++ guard).
///
/// // PARITY: the counter is a little-endian 32-bit number (PKCS #1 uses
/// // big-endian). Together with the RIPEMD tail rule (see `ripemd160`), the
/// // counter bytes have no effect while the counter is less than 2^24 and
/// // `seed.len() % 64 + 4 <= 64` puts the counter in the tail. The mask then
/// // repeats each 16 bytes. The client has the same code. Do not change it.
///
/// PDB: `MaskGenerator::generate`.
pub fn generate(seed: &[u8], out: &mut [u8]) -> bool {
    if seed.is_empty() || out.is_empty() {
        return false;
    }
    let seed_size = seed.len().min(MAX_SEED);
    let mut input = [0u8; MAX_SEED + 4];
    for (d, s) in input.iter_mut().zip(seed) {
        *d = *s;
    }
    let mut counter = 0u32;
    for chunk in out.chunks_mut(ripemd128::SIZE) {
        if let Some(c) = input.get_mut(seed_size..seed_size + 4) {
            c.copy_from_slice(&counter.to_le_bytes());
        }
        counter = counter.wrapping_add(1);
        let digest = ripemd128::digest(input.get(..seed_size + 4).unwrap_or(&[]));
        for (o, d) in chunk.iter_mut().zip(digest) {
            *o = d;
        }
    }
    input = core::hint::black_box([0; MAX_SEED + 4]);
    let _ = input;
    true
}
