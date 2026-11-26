//! RIPEMD-160 with the tail behaviour of the C++ code.
//!
//! C++ source: `BloodCrypto/hash/ripemd160.cpp` (`Ripemd160::Digest`,
//! LobbyGate 0x38xxx).
//!
//! // PARITY: the C++ code loads the last partial block with `=` and not with
//! // `^=` (LobbyGate 0x3827e). In each 32-bit word of the tail, only the last
//! // byte stays. The digest is the standard RIPEMD-160 only if the message
//! // size is a multiple of 64. The client has the same code, and the key
//! // exchange depends on these digests. Do not change it.
#![allow(clippy::cast_possible_truncation)] // Reason: the hash cuts the message size to 32-bit words on purpose.

/// The digest size in bytes. PDB: `Ripemd160::Size` (returns 20).
pub const SIZE: usize = 20;

/// Message word order, left line.
pub(crate) const RL: [u8; 80] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9, 5, 2, 14, 11,
    8, 3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12, 1, 9, 11, 10, 0, 8, 12, 4, 13, 3, 7, 15, 14, 5,
    6, 2, 4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
];
/// Message word order, right line.
pub(crate) const RR: [u8; 80] = [
    5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12, 6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8, 12, 4, 9, 1,
    2, 15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13, 8, 6, 4, 1, 3, 11, 15, 0, 5, 12, 2, 13, 9, 7,
    10, 14, 12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
];
/// Rotate counts, left line.
pub(crate) const SL: [u8; 80] = [
    11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8, 7, 6, 8, 13, 11, 9, 7, 15, 7, 12, 15, 9, 11, 7,
    13, 12, 11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5, 11, 12, 14, 15, 14, 15, 9, 8, 9, 14, 5,
    6, 8, 6, 5, 12, 9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11, 8, 5, 6,
];
/// Rotate counts, right line.
pub(crate) const SR: [u8; 80] = [
    8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6, 9, 13, 15, 7, 12, 8, 9, 11, 7, 7, 12, 7, 6, 15,
    13, 11, 9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5, 15, 5, 8, 11, 14, 14, 6, 14, 6, 9, 12, 9,
    12, 5, 15, 8, 8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13, 11, 11,
];

/// The round function `f` number `i` (0..=4).
#[inline(always)]
pub(crate) fn f(i: usize, x: u32, y: u32, z: u32) -> u32 {
    match i {
        0 => x ^ y ^ z,
        1 => (x & y) | (!x & z),
        2 => (x | !y) ^ z,
        3 => (x & z) | (y & !z),
        _ => x ^ (y | !z),
    }
}

/// Loads full 64-byte blocks and the tail into 16-word blocks and calls
/// `compress` for each block. The two RIPEMD sizes share this code.
///
/// PDB: the body of `Ripemd128::Digest` (0x5E7xx) and `Ripemd160::Digest`.
pub(crate) fn digest_blocks(input: &[u8], mut compress: impl FnMut(&[u32; 16])) {
    let (blocks, tail) = input.as_chunks::<64>();
    let mut x = [0u32; 16];
    for block in blocks {
        for (w, c) in x.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_le_bytes(*c);
        }
        compress(&x);
    }
    x = [0; 16];
    for (i, byte) in tail.iter().enumerate() {
        // PARITY: `=` and not `^=` (see the module doc). Only the last byte of each word stays.
        x[i >> 2] = u32::from(*byte) << (8 * (i & 3));
    }
    let size = input.len();
    x[(size >> 2) & 15] ^= 1u32 << (8 * (size & 3) + 7);
    if tail.len() >= 56 {
        compress(&x);
        x = [0; 16];
    }
    // PDB: the C++ size is a 32-bit int. `size << 3` and `size >> 29` are the 64-bit bit count.
    x[14] = (size as u32) << 3;
    x[15] = (size as u32) >> 29;
    compress(&x);
}

fn compress(h: &mut [u32; 5], x: &[u32; 16]) {
    const KL: [u32; 5] = [0, 0x5A82_7999, 0x6ED9_EBA1, 0x8F1B_BCDC, 0xA953_FD4E];
    const KR: [u32; 5] = [0x50A2_8BE6, 0x5C4D_D124, 0x6D70_3EF3, 0x7A6D_76E9, 0];
    let [mut al, mut bl, mut cl, mut dl, mut el] = *h;
    let [mut ar, mut br, mut cr, mut dr, mut er] = *h;
    for j in 0..80 {
        let round = j / 16;
        let t = al
            .wrapping_add(f(round, bl, cl, dl))
            .wrapping_add(x[usize::from(RL[j])])
            .wrapping_add(KL[round])
            .rotate_left(u32::from(SL[j]))
            .wrapping_add(el);
        al = el;
        el = dl;
        dl = cl.rotate_left(10);
        cl = bl;
        bl = t;
        let t = ar
            .wrapping_add(f(4 - round, br, cr, dr))
            .wrapping_add(x[usize::from(RR[j])])
            .wrapping_add(KR[round])
            .rotate_left(u32::from(SR[j]))
            .wrapping_add(er);
        ar = er;
        er = dr;
        dr = cr.rotate_left(10);
        cr = br;
        br = t;
    }
    let t = h[1].wrapping_add(cl).wrapping_add(dr);
    h[1] = h[2].wrapping_add(dl).wrapping_add(er);
    h[2] = h[3].wrapping_add(el).wrapping_add(ar);
    h[3] = h[4].wrapping_add(al).wrapping_add(br);
    h[4] = h[0].wrapping_add(bl).wrapping_add(cr);
    h[0] = t;
}

/// Gives the digest of `input`. PDB: `Ripemd160::Digest`.
pub fn digest(input: &[u8]) -> [u8; SIZE] {
    let mut h = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    digest_blocks(input, |x| compress(&mut h, x));
    let mut out = [0u8; SIZE];
    for (c, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *c = w.to_le_bytes();
    }
    out
}
