//! AES-128 in ECB mode with zero padding.
//!
//! C++ source: `BloodCrypto/crypto/aes128.cpp`, `aes128Table.cpp`,
//! `aes128NI.cpp`. `Crypto::Initialize` (LobbyGate 0x35b30) selects the
//! AES-NI functions if CPUID reports AES, else the table functions.
//!
//! | C++ | Rust |
//! | --- | --- |
//! | `Aes128::_Delegator` (function pointers, set one time) | `Aes128::ni` (a flag in each key, from `is_x86_feature_detected!`) |
//! | `aes128TableData.inc` (tables from the exe) | `const` tables that the compiler makes from the AES definition |
//!
//! The table path is not constant time (table index = secret byte). The C++
//! table path has the same property. The AES-NI path is constant time.
#![allow(clippy::cast_possible_truncation)] // Reason: the cipher takes bytes out of 32-bit words on purpose.

use crate::error::CryptoError;

/// The block size in bytes. PDB: `Aes128::BlockSize` (returns 16).
pub const BLOCK_SIZE: usize = 16;
/// The key size in bytes. PDB: `Aes128::KeySize` (returns 16).
pub const KEY_SIZE: usize = 16;

const fn build_sbox() -> [u8; 256] {
    let mut sbox = [0u8; 256];
    let mut p: u8 = 1;
    let mut q: u8 = 1;
    loop {
        // p = p * 3 in GF(2^8).
        p = p ^ (p << 1) ^ (if p & 0x80 != 0 { 0x1B } else { 0 });
        // q = q / 3 in GF(2^8).
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let x = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        sbox[p as usize] = x ^ 0x63;
        if p == 1 {
            break;
        }
    }
    sbox[0] = 0x63;
    sbox
}

const fn build_inv_sbox(sbox: &[u8; 256]) -> [u8; 256] {
    let mut inv = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        inv[sbox[i] as usize] = i as u8;
        i += 1;
    }
    inv
}

const fn gmul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        a = (a << 1) ^ (if a & 0x80 != 0 { 0x1B } else { 0 });
        b >>= 1;
    }
    r
}

const fn build_te0(sbox: &[u8; 256]) -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let s = sbox[i];
        t[i] = u32::from_be_bytes([gmul(s, 2), s, s, gmul(s, 3)]);
        i += 1;
    }
    t
}

const fn build_td0(inv: &[u8; 256]) -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let s = inv[i];
        t[i] = u32::from_be_bytes([gmul(s, 14), gmul(s, 9), gmul(s, 13), gmul(s, 11)]);
        i += 1;
    }
    t
}

/// PDB: `E_precalc_sbox4` (aes128Table.obj). The C++ table repeats each byte 4 times.
static SBOX: [u8; 256] = build_sbox();
/// PDB: `D_precalc_sbox4`.
static INV_SBOX: [u8; 256] = build_inv_sbox(&SBOX);
/// PDB: `E_precalc_sbox0`..`3`. One table. The other 3 are byte rotations of it.
static TE0: [u32; 256] = build_te0(&SBOX);
/// PDB: `D_precalc_sbox0`..`3`.
static TD0: [u32; 256] = build_td0(&INV_SBOX);

const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1B, 0x36];

#[inline(always)]
fn b(w: u32, shift: u32) -> usize {
    ((w >> shift) & 0xFF) as usize
}

fn sub_word(w: u32) -> u32 {
    u32::from_be_bytes(w.to_be_bytes().map(|x| SBOX[usize::from(x)]))
}

fn inv_mix_columns(w: u32) -> u32 {
    let s = w.to_be_bytes().map(|x| usize::from(SBOX[usize::from(x)]));
    TD0[s[0]] ^ TD0[s[1]].rotate_right(8) ^ TD0[s[2]].rotate_right(16) ^ TD0[s[3]].rotate_right(24)
}

/// An AES-128 key schedule for the two directions.
///
/// PDB: `Aes128` (`_encKey[176]`, `_decKey[176]`).
#[derive(Clone)]
pub struct Aes128 {
    /// Round keys for encryption, as big-endian words.
    ek: [u32; 44],
    /// Round keys of the equivalent inverse cipher.
    dk: [u32; 44],
    /// True if the CPU has AES-NI.
    ni: bool,
}

impl core::fmt::Debug for Aes128 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Do not print the key.
        f.debug_struct("Aes128")
            .field("ni", &self.ni)
            .finish_non_exhaustive()
    }
}

impl Drop for Aes128 {
    fn drop(&mut self) {
        // PDB: Aes128::Cleanup clears the two key schedules.
        self.ek = core::hint::black_box([0; 44]);
        self.dk = core::hint::black_box([0; 44]);
    }
}

/// Tells if the CPU has AES-NI. PDB: `Crypto::Initialize` (CPUID leaf 1, ECX bit 25).
fn cpu_has_aes_ni() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("aes") && std::arch::is_x86_feature_detected!("sse2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

impl Aes128 {
    /// Makes the key schedules. Uses the first 16 bytes of `key`.
    ///
    /// PDB: `Aes128::Setup` (CacheGate 0x35f20). The delegate is `Aes128Table_Setup` (0x39290) or
    /// `Aes128NI_Setup` (0x394c0).
    /// PDB: `Aes128NI_Setup` (0x394c0), `aes128TableSetupEncKey` (0x38370), `aes128TableSetupDecKey` (0x385c0).
    /// `ek` is the standard key expansion. `dk` has the rounds of `ek` in reverse order, with
    /// InvMixColumns on rounds 1..=9. The two paths give the same schedules (test `aes128_encrypt_cpp_vector`).
    ///
    /// // BUG(fixed): Aes128Table_Setup copies `keycnt` bytes into the 176 byte
    /// // schedule (overflow for a key above 176 bytes). Fix: read 16 bytes only.
    /// // Client sees: same.
    pub fn setup(key: &[u8]) -> Result<Self, CryptoError> {
        Self::setup_with(key, cpu_has_aes_ni())
    }

    /// Makes the key schedules and forces the table path. For tests and for
    /// a host that must not use AES-NI.
    pub fn setup_portable(key: &[u8]) -> Result<Self, CryptoError> {
        Self::setup_with(key, false)
    }

    fn setup_with(key: &[u8], ni: bool) -> Result<Self, CryptoError> {
        let Some(key) = key.first_chunk::<KEY_SIZE>() else {
            return Err(CryptoError::InvalidKey);
        };
        let mut ek = [0u32; 44];
        for (w, c) in ek.iter_mut().zip(key.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*c);
        }
        for i in 4..44 {
            let mut t = ek[i - 1];
            if i % 4 == 0 {
                t = sub_word(t.rotate_left(8)) ^ (u32::from(RCON[i / 4 - 1]) << 24);
            }
            ek[i] = ek[i - 4] ^ t;
        }
        let mut dk = [0u32; 44];
        for round in 0..11 {
            for j in 0..4 {
                let w = ek[(10 - round) * 4 + j];
                dk[round * 4 + j] = if round == 0 || round == 10 {
                    w
                } else {
                    inv_mix_columns(w)
                };
            }
        }
        Ok(Self { ek, dk, ni })
    }

    /// Gives the size after encryption: `size` rounded up to 16.
    /// PDB: `Aes128::EncSize`.
    pub const fn enc_size(size: usize) -> usize {
        (size + 15) & !15
    }

    /// Encrypts one block in place.
    pub fn encrypt_block(&self, block: &mut [u8; BLOCK_SIZE]) {
        self.encrypt_blocks(core::slice::from_mut(block));
    }

    /// Decrypts one block in place.
    pub fn decrypt_block(&self, block: &mut [u8; BLOCK_SIZE]) {
        self.decrypt_blocks(core::slice::from_mut(block));
    }

    fn encrypt_blocks(&self, blocks: &mut [[u8; BLOCK_SIZE]]) {
        #[cfg(target_arch = "x86_64")]
        if self.ni {
            // SAFETY: `self.ni` is true only if `is_x86_feature_detected!` reported "aes" and "sse2".
            unsafe { ni::encrypt_blocks(&self.ek, blocks) };
            return;
        }
        for block in blocks {
            encrypt_block_table(&self.ek, block);
        }
    }

    fn decrypt_blocks(&self, blocks: &mut [[u8; BLOCK_SIZE]]) {
        #[cfg(target_arch = "x86_64")]
        if self.ni {
            // SAFETY: `self.ni` is true only if `is_x86_feature_detected!` reported "aes" and "sse2".
            unsafe { ni::decrypt_blocks(&self.dk, blocks) };
            return;
        }
        for block in blocks {
            decrypt_block_table(&self.dk, block);
        }
    }

    /// Encrypts `data` in place. The length must be a multiple of 16.
    ///
    /// The caller adds the zero padding (see [`Self::encrypt`]).
    pub fn encrypt_in_place(&self, data: &mut [u8]) -> Result<(), CryptoError> {
        let (blocks, rest) = data.as_chunks_mut::<BLOCK_SIZE>();
        if !rest.is_empty() {
            return Err(CryptoError::InvalidSize);
        }
        self.encrypt_blocks(blocks);
        Ok(())
    }

    /// Decrypts `data` in place. The length must be a multiple of 16.
    ///
    /// PDB: `Aes128::Decrypt`.
    ///
    /// // BUG(fixed): Aes128Table_Decrypt / Aes128NI_Decrypt read and write a
    /// // full block when the size is not a multiple of 16 (out of bounds).
    /// // Fix: refuse such a size. Client sees: same (the header size is a
    /// // multiple of 4; a correct client sends a multiple of 16).
    pub fn decrypt_in_place(&self, data: &mut [u8]) -> Result<(), CryptoError> {
        let (blocks, rest) = data.as_chunks_mut::<BLOCK_SIZE>();
        if !rest.is_empty() {
            return Err(CryptoError::InvalidSize);
        }
        self.decrypt_blocks(blocks);
        Ok(())
    }

    /// Encrypts `src` into `dst` with zero padding. Gives the count of bytes written.
    ///
    /// PDB: `Aes128::Encrypt`.
    ///
    /// // BUG(fixed): the C++ code checks `*encCount < size` but writes the
    /// // size rounded up to 16. Fix: check the rounded size. Client sees: same.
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

fn load(block: &[u8; 16]) -> [u32; 4] {
    let (w, _) = block.as_chunks::<4>();
    [0, 1, 2, 3].map(|i| u32::from_be_bytes(w[i]))
}

fn store(block: &mut [u8; 16], s: [u32; 4]) {
    for (c, w) in block.as_chunks_mut::<4>().0.iter_mut().zip(s) {
        *c = w.to_be_bytes();
    }
}

/// PDB: `aes128TableEncrypt` (CacheGate 0x38790). One block. `Aes128Table_Encrypt` (0x392e0) calls
/// it for each block.
// LIFT: the C++ code keeps the state in 64-bit registers and runs two rounds in each loop pass. The
// table entries are 8 bytes and the code uses only the low 32 bits, so the result is the same.
fn encrypt_block_table(rk: &[u32; 44], block: &mut [u8; 16]) {
    let mut s = load(block);
    for (x, k) in s.iter_mut().zip(rk) {
        *x ^= *k;
    }
    for round in 1..10 {
        let k = &rk[round * 4..round * 4 + 4];
        let mut t = [0u32; 4];
        for (i, x) in t.iter_mut().enumerate() {
            *x = TE0[b(s[i], 24)]
                ^ TE0[b(s[(i + 1) % 4], 16)].rotate_right(8)
                ^ TE0[b(s[(i + 2) % 4], 8)].rotate_right(16)
                ^ TE0[b(s[(i + 3) % 4], 0)].rotate_right(24)
                ^ k[i];
        }
        s = t;
    }
    let mut t = [0u32; 4];
    for (i, x) in t.iter_mut().enumerate() {
        *x = u32::from_be_bytes([
            SBOX[b(s[i], 24)],
            SBOX[b(s[(i + 1) % 4], 16)],
            SBOX[b(s[(i + 2) % 4], 8)],
            SBOX[b(s[(i + 3) % 4], 0)],
        ]) ^ rk[40 + i];
    }
    store(block, t);
}

/// PDB: `aes128TableDecrypt` (CacheGate 0x38d10). One block. `Aes128Table_Decrypt` (0x39400) calls
/// it for each block.
// LIFT: the C++ code keeps the state in 64-bit registers and runs two rounds in each loop pass. The
// result is the same as the 32-bit form here.
fn decrypt_block_table(rk: &[u32; 44], block: &mut [u8; 16]) {
    let mut s = load(block);
    for (x, k) in s.iter_mut().zip(rk) {
        *x ^= *k;
    }
    for round in 1..10 {
        let k = &rk[round * 4..round * 4 + 4];
        let mut t = [0u32; 4];
        for (i, x) in t.iter_mut().enumerate() {
            *x = TD0[b(s[i], 24)]
                ^ TD0[b(s[(i + 3) % 4], 16)].rotate_right(8)
                ^ TD0[b(s[(i + 2) % 4], 8)].rotate_right(16)
                ^ TD0[b(s[(i + 1) % 4], 0)].rotate_right(24)
                ^ k[i];
        }
        s = t;
    }
    let mut t = [0u32; 4];
    for (i, x) in t.iter_mut().enumerate() {
        *x = u32::from_be_bytes([
            INV_SBOX[b(s[i], 24)],
            INV_SBOX[b(s[(i + 3) % 4], 16)],
            INV_SBOX[b(s[(i + 2) % 4], 8)],
            INV_SBOX[b(s[(i + 1) % 4], 0)],
        ]) ^ rk[40 + i];
    }
    store(block, t);
}

/// The AES-NI path. C++ source: `aes128NI.cpp`.
#[cfg(target_arch = "x86_64")]
mod ni {
    use core::arch::x86_64::{
        __m128i, _mm_aesdec_si128, _mm_aesdeclast_si128, _mm_aesenc_si128, _mm_aesenclast_si128,
        _mm_loadu_si128, _mm_storeu_si128, _mm_xor_si128,
    };

    /// Loads the 11 round keys. The schedule holds big-endian words, AES-NI wants the key bytes.
    #[target_feature(enable = "aes,sse2")]
    fn round_keys(rk: &[u32; 44]) -> [__m128i; 11] {
        let mut bytes = [[0u8; 16]; 11];
        for (dst, w) in bytes.as_flattened_mut().as_chunks_mut::<4>().0.iter_mut().zip(rk) {
            *dst = w.to_be_bytes();
        }
        bytes.map(|k| {
            // SAFETY: `k` is a 16 byte array. `_mm_loadu_si128` reads 16 bytes with no alignment need.
            unsafe { _mm_loadu_si128(k.as_ptr().cast()) }
        })
    }

    /// PDB: `Aes128NI_Encrypt`.
    ///
    /// # Safety
    /// The CPU must have the `aes` and `sse2` features.
    #[target_feature(enable = "aes,sse2")]
    pub(super) unsafe fn encrypt_blocks(rk: &[u32; 44], blocks: &mut [[u8; 16]]) {
        let k = round_keys(rk);
        for block in blocks {
            // SAFETY: `block` is a 16 byte array. The load reads 16 bytes with no alignment need.
            let mut x = unsafe { _mm_loadu_si128(block.as_ptr().cast()) };
            x = _mm_xor_si128(x, k[0]);
            for key in &k[1..10] {
                x = _mm_aesenc_si128(x, *key);
            }
            x = _mm_aesenclast_si128(x, k[10]);
            // SAFETY: `block` is a 16 byte array. The store writes 16 bytes with no alignment need.
            unsafe { _mm_storeu_si128(block.as_mut_ptr().cast(), x) };
        }
    }

    /// PDB: `Aes128NI_Decrypt`.
    ///
    /// # Safety
    /// The CPU must have the `aes` and `sse2` features.
    #[target_feature(enable = "aes,sse2")]
    pub(super) unsafe fn decrypt_blocks(rk: &[u32; 44], blocks: &mut [[u8; 16]]) {
        let k = round_keys(rk);
        for block in blocks {
            // SAFETY: `block` is a 16 byte array. The load reads 16 bytes with no alignment need.
            let mut x = unsafe { _mm_loadu_si128(block.as_ptr().cast()) };
            x = _mm_xor_si128(x, k[0]);
            for key in &k[1..10] {
                x = _mm_aesdec_si128(x, *key);
            }
            x = _mm_aesdeclast_si128(x, k[10]);
            // SAFETY: `block` is a 16 byte array. The store writes 16 bytes with no alignment need.
            unsafe { _mm_storeu_si128(block.as_mut_ptr().cast(), x) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FIPS-197 appendix C.1.
    const KEY: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const PLAIN: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
    ];
    const CIPHER: [u8; 16] = [
        0x69, 0xC4, 0xE0, 0xD8, 0x6A, 0x7B, 0x04, 0x30, 0xD8, 0xCD, 0xB7, 0x80, 0x70, 0xB4, 0xC5, 0x5A,
    ];

    #[test]
    fn aes128_table_fips197_vector() {
        let aes = Aes128::setup_portable(&KEY).unwrap();
        let mut b = PLAIN;
        aes.encrypt_block(&mut b);
        assert_eq!(b, CIPHER);
        aes.decrypt_block(&mut b);
        assert_eq!(b, PLAIN);
    }

    #[test]
    fn aes128_detected_path_fips197_vector() {
        let aes = Aes128::setup(&KEY).unwrap();
        let mut b = PLAIN;
        aes.encrypt_block(&mut b);
        assert_eq!(b, CIPHER);
        aes.decrypt_block(&mut b);
        assert_eq!(b, PLAIN);
    }

    #[test]
    fn aes128_setup_short_key_fails() {
        assert_eq!(Aes128::setup(&[0; 15]).unwrap_err(), CryptoError::InvalidKey);
    }

    #[test]
    fn aes128_decrypt_partial_block_fails() {
        let aes = Aes128::setup(&KEY).unwrap();
        assert_eq!(
            aes.decrypt_in_place(&mut [0; 17]).unwrap_err(),
            CryptoError::InvalidSize
        );
    }

    #[test]
    fn aes128_encrypt_small_output_fails() {
        let aes = Aes128::setup(&KEY).unwrap();
        assert_eq!(
            aes.encrypt(&[0; 17], &mut [0; 31]).unwrap_err(),
            CryptoError::InvalidSize
        );
        assert_eq!(aes.encrypt(&[0; 17], &mut [0; 32]).unwrap(), 32);
    }
}
