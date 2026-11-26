//! RIPEMD-128 with the tail behaviour of the C++ code.
//!
//! C++ source: `BloodCrypto/hash/ripemd128.cpp` (`Ripemd128::Digest`,
//! LobbyGate 0x5E7xx).
//!
//! // PARITY: the tail load keeps only the last byte of each word (LobbyGate
//! // 0x5E890). See `ripemd160` for the full note. Do not change it.

use crate::ripemd160::{RL, RR, SL, SR, digest_blocks, f};

/// The digest size in bytes. PDB: `Ripemd128::Size` (returns 16).
pub const SIZE: usize = 16;

fn compress(h: &mut [u32; 4], x: &[u32; 16]) {
    const KL: [u32; 4] = [0, 0x5A82_7999, 0x6ED9_EBA1, 0x8F1B_BCDC];
    const KR: [u32; 4] = [0x50A2_8BE6, 0x5C4D_D124, 0x6D70_3EF3, 0];
    let [mut al, mut bl, mut cl, mut dl] = *h;
    let [mut ar, mut br, mut cr, mut dr] = *h;
    for j in 0..64 {
        let round = j / 16;
        let t = al
            .wrapping_add(f(round, bl, cl, dl))
            .wrapping_add(x[usize::from(RL[j])])
            .wrapping_add(KL[round])
            .rotate_left(u32::from(SL[j]));
        al = dl;
        dl = cl;
        cl = bl;
        bl = t;
        let t = ar
            .wrapping_add(f(3 - round, br, cr, dr))
            .wrapping_add(x[usize::from(RR[j])])
            .wrapping_add(KR[round])
            .rotate_left(u32::from(SR[j]));
        ar = dr;
        dr = cr;
        cr = br;
        br = t;
    }
    let t = h[1].wrapping_add(cl).wrapping_add(dr);
    h[1] = h[2].wrapping_add(dl).wrapping_add(ar);
    h[2] = h[3].wrapping_add(al).wrapping_add(br);
    h[3] = h[0].wrapping_add(bl).wrapping_add(cr);
    h[0] = t;
}

/// Gives the digest of `input`. PDB: `Ripemd128::Digest`.
pub fn digest(input: &[u8]) -> [u8; SIZE] {
    let mut h = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    digest_blocks(input, |x| compress(&mut h, x));
    let mut out = [0u8; SIZE];
    for (c, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *c = w.to_le_bytes();
    }
    out
}
