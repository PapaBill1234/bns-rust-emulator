//! Known-answer tests for the primitives. The vectors come from the C++ lift.

mod common;

use common::{Kat, key_blob, prng_at};
use crypto::aes128::Aes128;
use crypto::big_integer::{BigInteger, Modulus};
use crypto::blowfish::Blowfish;
use crypto::crypto_key::Dh;
use crypto::ctr::Ctr;
use crypto::prng::Prng;
use crypto::rsa::{RsaPrivate, RsaPublic};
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

#[test]
fn big_integer_exp_mod_pow2_parity_cpp_vectors() {
    // Modulus of 32 j + 1 bits: the C++ result has the Pow2 factor in it (PARITY).
    let kat = Kat::load();
    for i in 0..6 {
        let n = BigInteger::from_le_bytes(kat.get(&format!("p32k1_{i}_n"))).unwrap();
        let e = BigInteger::from_le_bytes(kat.get(&format!("p32k1_{i}_e"))).unwrap();
        let r = Modulus::new(&n)
            .unwrap()
            .exp_mod(kat.get(&format!("p32k1_{i}_a")), &e);
        let want = kat.get(&format!("p32k1_{i}_r"));
        let mut got = vec![0u8; want.len()];
        r.write_le_bytes(&mut got);
        assert_eq!(got, want, "vector {i}");
        assert_eq!(r.byte_len(), want.len(), "vector {i}");
    }
}

#[test]
fn blowfish_encrypt_cpp_vectors() {
    let kat = Kat::load();
    for (name, round) in [("bf8", 8), ("bf16", 16), ("bf7", 0)] {
        let bf = Blowfish::setup(kat.get(&format!("{name}_key")), round).unwrap();
        let plain = kat.get(&format!("{name}_plain"));
        let mut out = [0u8; 32];
        let n = bf.encrypt(plain, &mut out).unwrap();
        assert_eq!(&out[..n], kat.get(&format!("{name}_enc")), "{name}");
        bf.decrypt_in_place(&mut out[..n]).unwrap();
        assert_eq!(&out[..plain.len()], plain, "{name}");
        assert!(out[plain.len()..n].iter().all(|b| *b == 0), "{name}");
    }
}

#[test]
fn rsa_private_decrypt_cpp_vector() {
    let kat = Kat::load();
    let key = RsaPrivate::setup(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")]), 1024).unwrap();
    let mut wire = kat.get("hs_hello_wire")[2..].to_vec();
    let n = key.decrypt_in_place(&mut wire).unwrap();
    assert_eq!(&wire[..n], kat.get("hs_hello_plain"));
    // The client side: the 512-bit key opens the reply.
    let key = RsaPrivate::setup(&key_blob(&[kat.get("cli_n"), kat.get("cli_d")]), 512).unwrap();
    let mut wire = kat.get("hs_reply_wire")[2..].to_vec();
    let n = key.decrypt_in_place(&mut wire).unwrap();
    assert_eq!(&wire[..n], kat.get("hs_reply_plain"));
}

#[test]
fn dh_process_and_rsa_public_encrypt_cpp_vectors() {
    let kat = Kat::load();
    let param = kat.get("hs_param");
    let mut prng = prng_at(&kat, "hs_server_seed");
    let client_key = RsaPublic::setup(&param[..68], 512).unwrap();
    let mut dh = Dh::setup(128).unwrap();
    let mut reply = [0u8; 32];
    let n = dh.process(&param[68..], &mut reply, &mut prng).unwrap();
    assert_eq!(&reply[..n], kat.get("hs_reply_param"));
    let mut key = [0u8; 64];
    let n = dh.get_key(&mut key).unwrap();
    assert_eq!(&key[..n], kat.get("hs_session_key"));
    assert_eq!(kat.get("hs_session_key"), kat.get("hs_client_key"));

    let plain = kat.get("hs_reply_plain");
    let mut wire = vec![0u8; client_key.enc_size(plain.len())];
    let n = client_key.encrypt(plain, &mut wire, &mut prng).unwrap();
    assert_eq!(&wire[..n], &kat.get("hs_reply_wire")[2..]);
}

#[test]
fn rsa_private_encrypt_cpp_vector() {
    let kat = Kat::load();
    let mut prng = prng_at(&kat, "hs_fail_seed");
    let key = RsaPrivate::setup(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")]), 1024).unwrap();
    let plain = kat.get("hs_fail_plain");
    let mut wire = vec![0u8; key.enc_size(plain.len())];
    let n = key.encrypt(plain, &mut wire, &mut prng).unwrap();
    assert_eq!(&wire[..n], &kat.get("hs_fail_wire")[2..]);
    let public = RsaPublic::setup(&key_blob(&[kat.get("srv_n")]), 1024).unwrap();
    let n = public.decrypt_in_place(&mut wire).unwrap();
    assert_eq!(&wire[..n], plain);
}

#[test]
fn rsa_setup_guards() {
    use crypto::CryptoError;
    let kat = Kat::load();
    let n = kat.get("cli_n");
    assert_eq!(
        RsaPublic::setup(&key_blob(&[n]), 0).unwrap_err(),
        CryptoError::InvalidParam
    );
    assert_eq!(
        RsaPublic::setup(&key_blob(&[n]), 500).unwrap_err(),
        CryptoError::InvalidParam
    );
    assert_eq!(
        RsaPublic::setup(&key_blob(&[n]), 1088).unwrap_err(),
        CryptoError::InvalidParam
    );
    assert_eq!(
        RsaPublic::setup(&key_blob(&[n])[..67], 512).unwrap_err(),
        CryptoError::InvalidParam
    );
    // The length field is more than the blob.
    let mut blob = key_blob(&[n]);
    blob[0] = 65;
    assert_eq!(RsaPublic::setup(&blob, 512).unwrap_err(), CryptoError::InvalidKey);
    blob[..4].copy_from_slice(&(-1i32).to_le_bytes());
    assert_eq!(RsaPublic::setup(&blob, 512).unwrap_err(), CryptoError::InvalidKey);
    assert_eq!(
        RsaPrivate::setup(&key_blob(&[n]), 512).unwrap_err(),
        CryptoError::InvalidParam
    );
    assert_eq!(
        RsaPublic::setup(&key_blob(&[n]), 64).unwrap_err(),
        CryptoError::EncoderSetup
    );
}

#[test]
fn rsa_even_modulus_gives_zero_blocks() {
    // PARITY: the C++ ExpMod gives zero for an even modulus. The block is all zero.
    let kat = Kat::load();
    let mut n = kat.get("cli_n").to_vec();
    n[0] &= 0xFE;
    let key = RsaPublic::setup(&key_blob(&[&n]), 512).unwrap();
    let mut prng = prng_at(&kat, "prime_seed");
    let mut wire = [0xFFu8; 64];
    assert_eq!(key.encrypt(b"abc", &mut wire, &mut prng).unwrap(), 64);
    assert_eq!(wire, [0u8; 64]);
}

#[test]
fn rsa_decrypt_bad_data_fails() {
    use crypto::CryptoError;
    let kat = Kat::load();
    let key = RsaPrivate::setup(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")]), 1024).unwrap();
    assert_eq!(
        key.decrypt_in_place(&mut [0u8; 100]).unwrap_err(),
        CryptoError::InvalidSize
    );
    assert_eq!(
        key.decrypt_in_place(&mut [0x55u8; 128]).unwrap_err(),
        CryptoError::Decode
    );
    assert_eq!(key.decrypt_in_place(&mut []).unwrap(), 0);
}

#[test]
fn dh_process_guards() {
    let kat = Kat::load();
    let param = &kat.get("hs_param")[68..];
    let mut prng = prng_at(&kat, "prime_seed");
    let mut out = [0u8; 32];
    assert!(Dh::setup(31).is_none());
    assert!(Dh::setup(513).is_none());
    // Each cut of the data fails. No cut panics.
    for cut in 0..param.len() {
        let mut dh = Dh::setup(128).unwrap();
        assert!(
            dh.process(&param[..cut], &mut out, &mut prng).is_err(),
            "cut {cut}"
        );
    }
    // The output buffer is too small.
    let mut dh = Dh::setup(128).unwrap();
    assert!(dh.process(param, &mut out[..31], &mut prng).is_err());
    // A second call fails (state -1).
    let mut dh = Dh::setup(128).unwrap();
    assert!(dh.process(param, &mut out, &mut prng).is_ok());
    assert!(dh.process(param, &mut out, &mut prng).is_err());
    // No key before the exchange.
    assert!(Dh::setup(128).unwrap().get_key(&mut [0u8; 16]).is_none());
    // p <= g fails.
    let g_len = usize::try_from(i32::from_le_bytes(param[..4].try_into().unwrap())).unwrap();
    let mut bad = param.to_vec();
    let p_at = 4 + g_len + 4;
    let p_len = usize::try_from(i32::from_le_bytes(param[4 + g_len..p_at].try_into().unwrap())).unwrap();
    bad[p_at..p_at + p_len].fill(0);
    bad[p_at] = 1;
    assert!(
        Dh::setup(128)
            .unwrap()
            .process(&bad, &mut out, &mut prng)
            .is_err()
    );
    // A prime above 2 * bits fails.
    assert!(
        Dh::setup(64)
            .unwrap()
            .process(param, &mut out, &mut prng)
            .is_err()
    );
}
