//! `twofish2.c` (lift file `twofish2.cpp`): the optimized Twofish reference code in the GameDaemon exe. Only the
//! encrypt path is in the exe.
//!
//! LIFT: the C++ `unsigned long` is 32 bits (Windows x64), thus `u32` here. The 32-bit words of a block and of the
//! key are little endian.
//!
//! LIFT: the C++ builds `MDStab` at the first `reKey` (`needToBuildMDS`). The port builds it at compile time
//! ([`MDS_TAB`]), because the core has no lock. The table is the same.

/// PDB: `P8x8`. The Twofish q0 and q1 byte permutations (public algorithm constants).
pub const P8X8: [[u8; 256]; 2] = [
    [
        0xA9, 0x67, 0xB3, 0xE8, 0x04, 0xFD, 0xA3, 0x76, 0x9A, 0x92, 0x80, 0x78, 0xE4, 0xDD, 0xD1, 0x38, 0x0D,
        0xC6, 0x35, 0x98, 0x18, 0xF7, 0xEC, 0x6C, 0x43, 0x75, 0x37, 0x26, 0xFA, 0x13, 0x94, 0x48, 0xF2, 0xD0,
        0x8B, 0x30, 0x84, 0x54, 0xDF, 0x23, 0x19, 0x5B, 0x3D, 0x59, 0xF3, 0xAE, 0xA2, 0x82, 0x63, 0x01, 0x83,
        0x2E, 0xD9, 0x51, 0x9B, 0x7C, 0xA6, 0xEB, 0xA5, 0xBE, 0x16, 0x0C, 0xE3, 0x61, 0xC0, 0x8C, 0x3A, 0xF5,
        0x73, 0x2C, 0x25, 0x0B, 0xBB, 0x4E, 0x89, 0x6B, 0x53, 0x6A, 0xB4, 0xF1, 0xE1, 0xE6, 0xBD, 0x45, 0xE2,
        0xF4, 0xB6, 0x66, 0xCC, 0x95, 0x03, 0x56, 0xD4, 0x1C, 0x1E, 0xD7, 0xFB, 0xC3, 0x8E, 0xB5, 0xE9, 0xCF,
        0xBF, 0xBA, 0xEA, 0x77, 0x39, 0xAF, 0x33, 0xC9, 0x62, 0x71, 0x81, 0x79, 0x09, 0xAD, 0x24, 0xCD, 0xF9,
        0xD8, 0xE5, 0xC5, 0xB9, 0x4D, 0x44, 0x08, 0x86, 0xE7, 0xA1, 0x1D, 0xAA, 0xED, 0x06, 0x70, 0xB2, 0xD2,
        0x41, 0x7B, 0xA0, 0x11, 0x31, 0xC2, 0x27, 0x90, 0x20, 0xF6, 0x60, 0xFF, 0x96, 0x5C, 0xB1, 0xAB, 0x9E,
        0x9C, 0x52, 0x1B, 0x5F, 0x93, 0x0A, 0xEF, 0x91, 0x85, 0x49, 0xEE, 0x2D, 0x4F, 0x8F, 0x3B, 0x47, 0x87,
        0x6D, 0x46, 0xD6, 0x3E, 0x69, 0x64, 0x2A, 0xCE, 0xCB, 0x2F, 0xFC, 0x97, 0x05, 0x7A, 0xAC, 0x7F, 0xD5,
        0x1A, 0x4B, 0x0E, 0xA7, 0x5A, 0x28, 0x14, 0x3F, 0x29, 0x88, 0x3C, 0x4C, 0x02, 0xB8, 0xDA, 0xB0, 0x17,
        0x55, 0x1F, 0x8A, 0x7D, 0x57, 0xC7, 0x8D, 0x74, 0xB7, 0xC4, 0x9F, 0x72, 0x7E, 0x15, 0x22, 0x12, 0x58,
        0x07, 0x99, 0x34, 0x6E, 0x50, 0xDE, 0x68, 0x65, 0xBC, 0xDB, 0xF8, 0xC8, 0xA8, 0x2B, 0x40, 0xDC, 0xFE,
        0x32, 0xA4, 0xCA, 0x10, 0x21, 0xF0, 0xD3, 0x5D, 0x0F, 0x00, 0x6F, 0x9D, 0x36, 0x42, 0x4A, 0x5E, 0xC1,
        0xE0,
    ],
    [
        0x75, 0xF3, 0xC6, 0xF4, 0xDB, 0x7B, 0xFB, 0xC8, 0x4A, 0xD3, 0xE6, 0x6B, 0x45, 0x7D, 0xE8, 0x4B, 0xD6,
        0x32, 0xD8, 0xFD, 0x37, 0x71, 0xF1, 0xE1, 0x30, 0x0F, 0xF8, 0x1B, 0x87, 0xFA, 0x06, 0x3F, 0x5E, 0xBA,
        0xAE, 0x5B, 0x8A, 0x00, 0xBC, 0x9D, 0x6D, 0xC1, 0xB1, 0x0E, 0x80, 0x5D, 0xD2, 0xD5, 0xA0, 0x84, 0x07,
        0x14, 0xB5, 0x90, 0x2C, 0xA3, 0xB2, 0x73, 0x4C, 0x54, 0x92, 0x74, 0x36, 0x51, 0x38, 0xB0, 0xBD, 0x5A,
        0xFC, 0x60, 0x62, 0x96, 0x6C, 0x42, 0xF7, 0x10, 0x7C, 0x28, 0x27, 0x8C, 0x13, 0x95, 0x9C, 0xC7, 0x24,
        0x46, 0x3B, 0x70, 0xCA, 0xE3, 0x85, 0xCB, 0x11, 0xD0, 0x93, 0xB8, 0xA6, 0x83, 0x20, 0xFF, 0x9F, 0x77,
        0xC3, 0xCC, 0x03, 0x6F, 0x08, 0xBF, 0x40, 0xE7, 0x2B, 0xE2, 0x79, 0x0C, 0xAA, 0x82, 0x41, 0x3A, 0xEA,
        0xB9, 0xE4, 0x9A, 0xA4, 0x97, 0x7E, 0xDA, 0x7A, 0x17, 0x66, 0x94, 0xA1, 0x1D, 0x3D, 0xF0, 0xDE, 0xB3,
        0x0B, 0x72, 0xA7, 0x1C, 0xEF, 0xD1, 0x53, 0x3E, 0x8F, 0x33, 0x26, 0x5F, 0xEC, 0x76, 0x2A, 0x49, 0x81,
        0x88, 0xEE, 0x21, 0xC4, 0x1A, 0xEB, 0xD9, 0xC5, 0x39, 0x99, 0xCD, 0xAD, 0x31, 0x8B, 0x01, 0x18, 0x23,
        0xDD, 0x1F, 0x4E, 0x2D, 0xF9, 0x48, 0x4F, 0xF2, 0x65, 0x8E, 0x78, 0x5C, 0x58, 0x19, 0x8D, 0xE5, 0x98,
        0x57, 0x67, 0x7F, 0x05, 0x64, 0xAF, 0x63, 0xB6, 0xFE, 0xF5, 0xB7, 0x3C, 0xA5, 0xCE, 0xE9, 0x68, 0x44,
        0xE0, 0x4D, 0x43, 0x69, 0x29, 0x2E, 0xAC, 0x15, 0x59, 0xA8, 0x0A, 0x9E, 0x6E, 0x47, 0xDF, 0x34, 0x35,
        0x6A, 0xCF, 0xDC, 0x22, 0xC9, 0xC0, 0x9B, 0x89, 0xD4, 0xED, 0xAB, 0x12, 0xA2, 0x0D, 0x52, 0xBB, 0x02,
        0x2F, 0xA9, 0xD7, 0x61, 0x1E, 0xB4, 0x50, 0x04, 0xF6, 0xC2, 0x16, 0x25, 0x86, 0x56, 0x55, 0x09, 0xBE,
        0x91,
    ],
];

/// LIFT: the C++ `DIR_ENCRYPT`.
pub const DIR_ENCRYPT: u8 = 0;
/// LIFT: the C++ `MODE_ECB`.
pub const MODE_ECB: u8 = 1;
/// LIFT: the C++ `MODE_CBC`.
pub const MODE_CBC: u8 = 2;
/// LIFT: the C++ `MODE_CFB1`.
pub const MODE_CFB1: u8 = 3;
/// LIFT: the C++ `BLOCK_SIZE` (bits).
const BLOCK_SIZE: i32 = 128;
/// LIFT: the C++ `ROUND_SUBKEYS`.
const ROUND_SUBKEYS: usize = 8;
/// LIFT: the C++ `OUTPUT_WHITEN`.
const OUTPUT_WHITEN: usize = 4;
/// LIFT: the C++ `SK_STEP`.
const SK_STEP: u32 = 0x0202_0202;
/// LIFT: the C++ `SK_BUMP`.
const SK_BUMP: u32 = 0x0101_0101;
/// LIFT: the C++ `SK_ROTL`.
const SK_ROTL: u32 = 9;

/// PDB: `keyInstance` (0x1121, packed). Only the members that the encrypt path reads.
// LIFT: `keyMaterial` (+5) and `keySig` (+73) are not read by the exe code here. The port does not keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInstance {
    /// PDB: `keyInstance::direction` (+0). 0 = the round subkeys are in encrypt order.
    pub direction: u8,
    /// PDB: `keyInstance::keyLen` (+1). 128, 192 or 256 bits.
    pub key_len: i32,
    /// PDB: `keyInstance::numRounds` (+77).
    pub num_rounds: i32,
    /// PDB: `keyInstance::key32` (+81).
    pub key32: [u32; 8],
    /// PDB: `keyInstance::sboxKeys` (+113).
    pub sbox_keys: [u32; 4],
    /// PDB: `keyInstance::subKeys` (+129).
    pub sub_keys: [u32; 40],
    /// PDB: `keyInstance::sBox8x32` (+289, `[4][256]`).
    // LIFT: the C++ code reads `sBox8x32[0][k]` and `sBox8x32[2][k]` with `k` up to 511. That is one flat table.
    // The port keeps the flat form: `[0][k]` is `k`, `[2][k]` is `512 + k`.
    pub s_box8x32: [u32; 1024],
}

impl Default for KeyInstance {
    fn default() -> Self {
        Self {
            direction: 0,
            key_len: 0,
            num_rounds: 0,
            key32: [0; 8],
            sbox_keys: [0; 4],
            sub_keys: [0; 40],
            s_box8x32: [0; 1024],
        }
    }
}

/// PDB: `cipherInstance` (0x25, packed).
// LIFT: `cipherSig` (+17) is not read. The port does not keep it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CipherInstance {
    /// PDB: `cipherInstance::mode` (+0). 1 = ECB, 2 = CBC, 3 = CFB1.
    pub mode: u8,
    /// PDB: `cipherInstance::IV` (+1). The CFB1 shift register.
    pub iv: [u8; 16],
    /// PDB: `cipherInstance::iv32` (+21). The CBC chain value.
    pub iv32: [u32; 4],
}

/// LIFT: the C++ `b0`..`b3` macros. Byte `n` of `x`.
fn byte(x: u32, n: usize) -> u8 {
    x.to_le_bytes()[n & 3]
}

/// LIFT: the C++ `RS_rem` macro (Reed-Solomon remainder step).
const fn rs_rem(x: u32) -> u32 {
    const RS_GF_FDBK: u32 = 0x14D;
    let b = x >> 24;
    let g2 = ((b << 1) ^ if b & 0x80 != 0 { RS_GF_FDBK } else { 0 }) & 0xFF;
    let g3 = ((b >> 1) & 0x7F) ^ if b & 1 != 0 { RS_GF_FDBK >> 1 } else { 0 } ^ g2;
    (x << 8) ^ (g3 << 24) ^ (g2 << 16) ^ (g3 << 8) ^ b
}

/// PDB: `RS_MDS_Encode` (GameDaemon 0x39d4e0). The Reed-Solomon code of a 64-bit key part (one S-box key word).
pub const fn rs_mds_encode(k0: u32, k1: u32) -> u32 {
    let mut r: u32 = 0;
    let mut i = 0;
    while i < 2 {
        r ^= if i != 0 { k0 } else { k1 };
        let mut j = 0;
        while j < 4 {
            r = rs_rem(r);
            j += 1;
        }
        i += 1;
    }
    r
}

/// LIFT: the C++ `LFSR1` macro.
const fn lfsr1(x: u32) -> u32 {
    (x >> 1) ^ if x & 0x01 != 0 { 0x169 / 2 } else { 0 }
}

/// LIFT: the C++ `LFSR2` macro.
const fn lfsr2(x: u32) -> u32 {
    (x >> 2) ^ (if x & 0x02 != 0 { 0x169 / 2 } else { 0 }) ^ (if x & 0x01 != 0 { 0x169 / 4 } else { 0 })
}

/// PDB: `BuildMDS` (GameDaemon 0x39d680). It makes the 4 MDS tables: each entry is the MDS column of one q output.
pub const fn build_mds() -> [[u32; 256]; 4] {
    let mut tab = [[0u32; 256]; 4];
    let mut i = 0;
    while i < 256 {
        let m1 = [P8X8[0][i] as u32, P8X8[1][i] as u32];
        // LIFT: the C++ keeps `Mx_X` and `Mx_Y` in `unsigned char`, thus the low 8 bits.
        let mx = [(m1[0] ^ lfsr2(m1[0])) & 0xFF, (m1[1] ^ lfsr2(m1[1])) & 0xFF];
        let my = [
            (m1[0] ^ lfsr1(m1[0]) ^ lfsr2(m1[0])) & 0xFF,
            (m1[1] ^ lfsr1(m1[1]) ^ lfsr2(m1[1])) & 0xFF,
        ];
        tab[0][i] = m1[1] | (mx[1] << 8) | (my[1] << 16) | (my[1] << 24);
        tab[1][i] = my[0] | (my[0] << 8) | (mx[0] << 16) | (m1[0] << 24);
        tab[2][i] = mx[1] | (my[1] << 8) | (m1[1] << 16) | (my[1] << 24);
        tab[3][i] = mx[0] | (m1[0] << 8) | (my[0] << 16) | (mx[0] << 24);
        i += 1;
    }
    tab
}

/// PDB: `MDStab`. The table of [`build_mds`].
pub static MDS_TAB: [[u32; 256]; 4] = build_mds();

/// LIFT: the `P8x8` row `r` of a byte.
fn q(r: usize, x: u8) -> u8 {
    P8X8[r & 1][usize::from(x)]
}

/// PDB: `Xor256` (GameDaemon 0x39dbd0). `dst = src ^ b` for each of the 256 bytes.
pub fn xor256(dst: &mut [u8; 256], src: &[u8; 256], b: u8) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = s ^ b;
    }
}

/// PDB: `ReverseRoundSubkeys` (GameDaemon 0x39db80). It reverses the order of the round subkey pairs and sets the
/// direction.
// ❓ The lift has a stub here ("end-pointer base differs"). The port uses the body of the public reference code.
// The Twofish test vectors pass with it. Only IDA can show if the exe body is the same.
pub fn reverse_round_subkeys(key: &mut KeyInstance, new_dir: u8) {
    let rounds = usize::try_from(key.num_rounds).unwrap_or(0);
    let mut r0 = ROUND_SUBKEYS;
    let mut r1 = (ROUND_SUBKEYS + 2 * rounds)
        .saturating_sub(2)
        .min(key.sub_keys.len() - 2);
    while r0 < r1 {
        key.sub_keys.swap(r0, r1);
        key.sub_keys.swap(r0 + 1, r1 + 1);
        r0 += 2;
        r1 -= 2;
    }
    key.direction = new_dir;
}

/// LIFT: the static `f32` of `twofish2.c` (inlined in `reKey`). The key-dependent `h` function.
fn f32_h(x: u32, k32: &[u32; 4], key_len: i32) -> u32 {
    let mut b = x.to_le_bytes();
    let lanes = ((key_len + 63) / 64) & 3;
    if lanes == 0 {
        b = [
            q(1, b[0]) ^ byte(k32[3], 0),
            q(0, b[1]) ^ byte(k32[3], 1),
            q(0, b[2]) ^ byte(k32[3], 2),
            q(1, b[3]) ^ byte(k32[3], 3),
        ];
    }
    if lanes == 0 || lanes == 3 {
        b = [
            q(1, b[0]) ^ byte(k32[2], 0),
            q(1, b[1]) ^ byte(k32[2], 1),
            q(0, b[2]) ^ byte(k32[2], 2),
            q(0, b[3]) ^ byte(k32[2], 3),
        ];
    }
    if lanes == 1 {
        return 0;
    }
    let lane = |n: usize, r1: usize, r2: usize| {
        let v = q(r2, q(r1, b[n]) ^ byte(k32[1], n)) ^ byte(k32[0], n);
        MDS_TAB[n][usize::from(v)]
    };
    lane(0, 0, 0) ^ lane(1, 1, 0) ^ lane(2, 0, 1) ^ lane(3, 1, 1)
}

/// LIFT: it writes the S-box words of byte lane `lane` (the C++ `sBox8x32[lane & 2][2 * i + (lane & 1)]`).
fn fill_lane(sbox: &mut [u32; 1024], lane: usize, l0: &[u8; 256], value: impl Fn(u8) -> u32) {
    let base = (lane & 2) * 256 + (lane & 1);
    for (i, &v) in l0.iter().enumerate() {
        sbox[base + 2 * i] = value(v);
    }
}

/// PDB: `reKey` (GameDaemon 0x39dee0). It makes the S-box keys, the round subkeys and the key-dependent S-boxes
/// from `key32`. For the encrypt direction, it then puts the round subkeys in encrypt order. It gives 1.
pub fn re_key(key: &mut KeyInstance) -> i32 {
    // LIFT: the C++ writes `subKeys[2 * i + 1]` for `i < subkeyCnt / 2`. The port stops at the end of the table.
    let subkey_cnt = usize::try_from(8 + 2 * key.num_rounds).unwrap_or(0).min(40);
    let key_len = key.key_len;
    let k64_cnt = usize::try_from((key_len + 63) / 64).unwrap_or(0).min(4);
    let (mut k32e, mut k32o, mut s_key) = ([0u32; 4], [0u32; 4], [0u32; 4]);
    for i in 0..k64_cnt {
        let j = k64_cnt - 1 - i;
        k32e[i] = key.key32[2 * i];
        k32o[i] = key.key32[2 * i + 1];
        s_key[j] = rs_mds_encode(k32e[i], k32o[i]);
        key.sbox_keys[j] = s_key[j];
    }
    let mut q_step: u32 = 0;
    for i in 0..subkey_cnt / 2 {
        let a = f32_h(q_step, &k32e, key_len);
        let b = f32_h(q_step.wrapping_add(SK_BUMP), &k32o, key_len).rotate_left(8);
        key.sub_keys[2 * i] = a.wrapping_add(b);
        key.sub_keys[2 * i + 1] = a.wrapping_add(b.wrapping_mul(2)).rotate_left(SK_ROTL);
        q_step = q_step.wrapping_add(SK_STEP);
    }
    let sb = |n: usize, k: usize| byte(s_key[k], n);
    let mut l0 = [0u8; 256];
    let mut l1 = [0u8; 256];
    match key_len {
        128 => {
            // Each lane: (row of the Xor256 source, row of the outer q).
            for (lane, (src, r)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
                xor256(&mut l0, &P8X8[src], sb(lane, 1));
                fill_lane(&mut key.s_box8x32, lane, &l0, |v| {
                    MDS_TAB[lane][usize::from(q(r, v) ^ sb(lane, 0))]
                });
            }
        }
        192 | 256 => {
            // Each lane: (row of the 256-bit q, row of the Xor256 source or 192-bit q, row of the inner and outer q).
            for (lane, (r3, src, r1, r2)) in [(1, 1, 0, 0), (0, 1, 1, 0), (0, 0, 0, 1), (1, 0, 1, 1)]
                .into_iter()
                .enumerate()
            {
                if key_len == 192 {
                    xor256(&mut l0, &P8X8[src], sb(lane, 2));
                } else {
                    xor256(&mut l1, &P8X8[r3], sb(lane, 3));
                    for (d, &s) in l0.iter_mut().zip(&l1) {
                        *d = q(src, s);
                    }
                    let copy = l0;
                    xor256(&mut l0, &copy, sb(lane, 2));
                }
                fill_lane(&mut key.s_box8x32, lane, &l0, |v| {
                    MDS_TAB[lane][usize::from(q(r2, q(r1, v) ^ sb(lane, 1)) ^ sb(lane, 0))]
                });
            }
        }
        _ => {}
    }
    if key.direction == DIR_ENCRYPT {
        reverse_round_subkeys(key, DIR_ENCRYPT);
    }
    1
}

/// LIFT: the C++ `Fe32_0` and `Fe32_3` macros. `r` is the first byte lane.
fn fe32(sbox: &[u32; 1024], x: u32, r: usize) -> u32 {
    let at = |n: usize| usize::from(byte(x, r + n));
    sbox[2 * at(0)] ^ sbox[2 * at(1) + 1] ^ sbox[512 + 2 * at(2)] ^ sbox[512 + 2 * at(3) + 1]
}

/// LIFT: the 4 little-endian words of a 16-byte block.
fn words(block: &[u8]) -> [u32; 4] {
    let mut w = [0u32; 4];
    for (d, c) in w.iter_mut().zip(block.as_chunks::<4>().0) {
        *d = u32::from_le_bytes(*c);
    }
    w
}

/// PDB: `blockEncrypt` (GameDaemon 0x39ead0). It encrypts `input_len` bits of `input` to `out_buffer` in the mode of
/// `cipher` (ECB, CBC or CFB1). It gives `input_len`.
// LIFT: the C++ reads and writes whole 16-byte blocks (ECB, CBC) with no bound. The port stops at the first block
// that does not fit in `input` or `out_buffer`, and CFB1 stops at the end of the slices.
pub fn block_encrypt(
    cipher: &mut CipherInstance,
    key: &mut KeyInstance,
    input: &[u8],
    input_len: i32,
    out_buffer: &mut [u8],
) -> i32 {
    if cipher.mode == MODE_CFB1 {
        cipher.mode = MODE_ECB;
        for n in 0..usize::try_from(input_len).unwrap_or(0) {
            let (Some(&inp), true) = (input.get(n / 8), n / 8 < out_buffer.len()) else {
                break;
            };
            let iv = cipher.iv;
            let mut x = [0u8; 16];
            block_encrypt(cipher, key, &iv, BLOCK_SIZE, &mut x);
            let shift = n & 7;
            let bit = 0x80u8 >> shift;
            let ct_bit = (inp & bit) ^ ((x[0] & 0x80) >> shift);
            out_buffer[n / 8] = (out_buffer[n / 8] & !bit) | ct_bit;
            let mut carry = ct_bit >> (7 - shift);
            for v in cipher.iv.iter_mut().rev() {
                let top = *v >> 7;
                *v = (*v << 1) ^ carry;
                carry = top;
            }
        }
        cipher.mode = MODE_CFB1;
        return input_len;
    }
    if key.direction != DIR_ENCRYPT {
        reverse_round_subkeys(key, DIR_ENCRYPT);
    }
    // LIFT: the C++ copies `rounds * 2 + 8` words to a 40-word table. The port copies all 40.
    let sk = key.sub_keys;
    let cbc = cipher.mode == MODE_CBC;
    let mut iv = if cbc { cipher.iv32 } else { [0; 4] };
    let sbox = &key.s_box8x32;
    let blocks = usize::try_from(input_len).unwrap_or(0).div_ceil(16 * 8);
    for (inp, out) in input
        .as_chunks::<16>()
        .0
        .iter()
        .zip(out_buffer.as_chunks_mut::<16>().0)
        .take(blocks)
    {
        let w = words(inp);
        let mut x: [u32; 4] = std::array::from_fn(|i| w[i] ^ sk[i] ^ iv[i]);
        for n in (0..8).rev() {
            for (a, b, c, d, r) in [(0, 1, 2, 3, 2 * n + 1), (2, 3, 0, 1, 2 * n)] {
                let t0 = fe32(sbox, x[a], 0);
                let t1 = fe32(sbox, x[b], 3);
                x[c] = (x[c] ^ t0.wrapping_add(t1).wrapping_add(sk[ROUND_SUBKEYS + 2 * r])).rotate_right(1);
                x[d] = x[d].rotate_left(1)
                    ^ t0.wrapping_add(t1.wrapping_mul(2))
                        .wrapping_add(sk[ROUND_SUBKEYS + 2 * r + 1]);
            }
        }
        let ct = [
            x[2] ^ sk[OUTPUT_WHITEN],
            x[3] ^ sk[OUTPUT_WHITEN + 1],
            x[0] ^ sk[OUTPUT_WHITEN + 2],
            x[1] ^ sk[OUTPUT_WHITEN + 3],
        ];
        for (dst, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(ct) {
            *dst = word.to_le_bytes();
        }
        if cbc {
            iv = ct;
        }
    }
    if cbc {
        cipher.iv32 = iv;
    }
    input_len
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn key(material: &str) -> KeyInstance {
        let bytes = hex(material);
        let mut k = KeyInstance {
            key_len: i32::try_from(bytes.len() * 8).unwrap(),
            num_rounds: 16,
            ..KeyInstance::default()
        };
        for (d, c) in k.key32.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *d = u32::from_le_bytes(*c);
        }
        assert_eq!(re_key(&mut k), 1);
        k
    }

    fn ecb(k: &mut KeyInstance, pt: &str) -> Vec<u8> {
        let mut c = CipherInstance {
            mode: MODE_ECB,
            ..CipherInstance::default()
        };
        let mut out = vec![0u8; 16];
        assert_eq!(block_encrypt(&mut c, k, &hex(pt), 128, &mut out), 128);
        out
    }

    #[test]
    fn known_answers() {
        let zero = "00000000000000000000000000000000";
        let mut k = key(zero);
        assert_eq!(ecb(&mut k, zero), hex("9F589F5CF6122C32B6BFEC2F2AE8C35A"));
        assert_eq!(
            ecb(&mut k, "9F589F5CF6122C32B6BFEC2F2AE8C35A"),
            hex("D491DB16E7B1C39E86CB086B789F5419")
        );
        let mut k = key("0123456789ABCDEFFEDCBA98765432100011223344556677");
        assert_eq!(ecb(&mut k, zero), hex("CFD1D2E5A9BE9CDF501F13B892BD2248"));
        let mut k = key("0123456789ABCDEFFEDCBA987654321000112233445566778899AABBCCDDEEFF");
        assert_eq!(ecb(&mut k, zero), hex("37527BE0052334B89F0CFCCAE87CFA20"));
    }

    #[test]
    fn cbc_chains_and_direction() {
        let zero = "00000000000000000000000000000000";
        let mut k = key(zero);
        let mut c = CipherInstance {
            mode: MODE_CBC,
            ..CipherInstance::default()
        };
        let mut out = [0u8; 32];
        assert_eq!(block_encrypt(&mut c, &mut k, &[0u8; 32], 256, &mut out), 256);
        // Block 2 = E(0 ^ C1) = E(C1), the second ECB answer.
        assert_eq!(&out[..16], &hex("9F589F5CF6122C32B6BFEC2F2AE8C35A")[..]);
        assert_eq!(&out[16..], &hex("D491DB16E7B1C39E86CB086B789F5419")[..]);
        assert_eq!(c.iv32, words(&out[16..]));
        // A key in decrypt order goes back to encrypt order.
        let mut d = key(zero);
        reverse_round_subkeys(&mut d, 1);
        assert_eq!(d.direction, 1);
        assert_eq!(ecb(&mut d, zero), hex("9F589F5CF6122C32B6BFEC2F2AE8C35A"));
        assert_eq!(d.direction, DIR_ENCRYPT);
    }

    #[test]
    fn cfb1_and_helpers() {
        let mut k = key("00000000000000000000000000000000");
        let mut c = CipherInstance {
            mode: MODE_CFB1,
            ..CipherInstance::default()
        };
        let mut out = [0u8; 1];
        assert_eq!(block_encrypt(&mut c, &mut k, &[0u8], 1, &mut out), 1);
        // The first bit is the top bit of E(0) = 0x9F.
        assert_eq!((out[0], c.mode, c.iv[15]), (0x80, MODE_CFB1, 1));
        let mut dst = [0u8; 256];
        xor256(&mut dst, &P8X8[0], 0xFF);
        assert_eq!((dst[0], dst[255]), (0xA9 ^ 0xFF, 0xE0 ^ 0xFF));
        assert_eq!(rs_mds_encode(0, 0), 0);
        assert_eq!(MDS_TAB, build_mds());
    }
}
