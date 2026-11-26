//! Known-answer tests for the primitives. The vectors come from the C++ lift.

mod common;

use common::Kat;
use crypto::aes128::Aes128;
use crypto::big_integer::{BigInteger, Modulus};
use crypto::ctr::Ctr;
use crypto::prng::Prng;
use crypto::{mgf, ripemd128, ripemd160};

#[test]
fn aes128_encrypt_cpp_vector() {
    let kat = Kat::load();
    // aes0 = Aes128Table_*, aes1 = Aes128NI_* in the C++ lift. The two give the same bytes.
    assert_eq!(kat.get("aes0_enc"), kat.get("aes1_enc"));
    for aes in [
        Aes128::setup(kat.get("aes0_key")).unwrap(),
        Aes128::setup_portable(kat.get("aes0_key")).unwrap(),
    ] {
        let mut out = [0u8; 64];
        let n = aes.encrypt(kat.get("aes0_plain"), &mut out).unwrap();
        assert_eq!(&out[..n], kat.get("aes0_enc"));
        aes.decrypt_in_place(&mut out[..n]).unwrap();
        assert_eq!(&out[..n], kat.get("aes0_dec"));
    }
}

#[test]
fn ripemd_digest_cpp_vectors() {
    let kat = Kat::load();
    let input = kat.get("rmd_input");
    for size in [0, 1, 3, 4, 5, 16, 20, 55, 56, 63, 64, 65, 119, 120, 128, 148, 200] {
        assert_eq!(
            ripemd128::digest(&input[..size]),
            kat.get(&format!("rmd128_{size}")),
            "128 size {size}"
        );
        assert_eq!(
            ripemd160::digest(&input[..size]),
            kat.get(&format!("rmd160_{size}")),
            "160 size {size}"
        );
    }
}

#[test]
fn ripemd_digest_published_vectors() {
    // The digest is the standard one if the size is a multiple of 64 (no tail bytes).
    // RIPEMD-160("") from the RIPEMD-160 paper.
    assert_eq!(
        ripemd160::digest(b""),
        [
            0x9c, 0x11, 0x85, 0xa5, 0xc5, 0xe9, 0xfc, 0x54, 0x61, 0x28, 0x08, 0x97, 0x7e, 0xe8, 0xf5, 0x48,
            0xb2, 0x25, 0x8d, 0x31
        ]
    );
    // RIPEMD-128("").
    assert_eq!(
        ripemd128::digest(b""),
        [
            0xcd, 0xf2, 0x62, 0x13, 0xa1, 0x50, 0xdc, 0x3e, 0xcb, 0x61, 0x0f, 0x18, 0xf6, 0xb3, 0x8b, 0x46
        ]
    );
}

#[test]
fn mask_generator_generate_cpp_vectors() {
    let kat = Kat::load();
    let mut out = [0u8; 111];
    assert!(mgf::generate(kat.get("mgf_seed16"), &mut out));
    assert_eq!(out, kat.get("mgf_out111"));
    let mut out = [0u8; 16];
    assert!(mgf::generate(kat.get("mgf_seed111"), &mut out));
    assert_eq!(out, kat.get("mgf_out16"));
    assert!(!mgf::generate(&[], &mut out));
}

#[test]
fn ctr_encrypt_cpp_vector() {
    let kat = Kat::load();
    let key = kat.get("ctr_key");
    let mut ctr = Ctr::setup(key, key).unwrap();
    let mut data = kat.get("ctr_plain").to_vec();
    let (a, b) = data.split_at_mut(37);
    ctr.apply(a);
    ctr.apply(b);
    assert_eq!(data, kat.get("ctr_enc"));
}

#[test]
fn prng_generate_cpp_vectors() {
    let kat = Kat::load();
    // The C++ test program has one Prng. Each seed goes on top of the state before it.
    let mut prng = Prng::from_seed(kat.get("prime_seed").try_into().unwrap()).unwrap();
    prng.reseed(kat.get("prng_seed").try_into().unwrap()).unwrap();
    let mut out = [0u8; 50];
    prng.generate(&mut out);
    assert_eq!(out, kat.get("prng_out50"));
    let mut out = [0u8; 16];
    prng.generate(&mut out);
    assert_eq!(out, kat.get("prng_out16"));
    prng.reseed(kat.get("prng_seed2").try_into().unwrap()).unwrap();
    let mut out = [0u8; 40];
    prng.generate(&mut out);
    assert_eq!(out, kat.get("prng2_out40"));
}

#[test]
fn big_integer_exp_mod_cpp_vectors() {
    let kat = Kat::load();
    for i in 0..8 {
        let n = BigInteger::from_le_bytes(kat.get(&format!("exp{i}_n"))).unwrap();
        let e = BigInteger::from_le_bytes(kat.get(&format!("exp{i}_e"))).unwrap();
        let r = Modulus::new(&n)
            .unwrap()
            .exp_mod(kat.get(&format!("exp{i}_a")), &e);
        let want = kat.get(&format!("exp{i}_r"));
        let mut got = vec![0u8; want.len()];
        r.write_le_bytes(&mut got);
        assert_eq!(got, want, "vector {i}");
        assert_eq!(r.byte_len(), want.len(), "vector {i}");
    }
}
