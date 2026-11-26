//! Tests of the packet layer: C++ known answers, round trips, frame sizes and random input.

// Reason: this file has only tests. `allow-unwrap-in-tests` does not cover the helper functions of a test file.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Kat, key_blob, prng_at};
use contract::entropy::SeqEntropy;
use contract::{CryptError, PacketCrypt};
use crypto::aes128::Aes128;
use crypto::broadcast_packet_crypt::{BroadcastPacketCrypt, COMPRESS_TYPE2};
use crypto::handshake::HandshakeServer;
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use crypto::packet_crypt::{
    HandshakePacketCrypt, MAX_SIZE, NoPacketCrypt, Param, SessionPacketCrypt, err_code,
};
use crypto::rsa::RsaPrivate;
use proptest::prelude::*;
use std::sync::Arc;

fn server(kat: &Kat) -> HandshakeServer {
    HandshakeServer::new(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")])).unwrap()
}

fn server_key(kat: &Kat) -> Arc<RsaPrivate> {
    Arc::new(RsaPrivate::setup(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")]), 1024).unwrap())
}

fn client_key(kat: &Kat) -> RsaPrivate {
    RsaPrivate::setup(&key_blob(&[kat.get("cli_n"), kat.get("cli_d")]), 512).unwrap()
}

/// Decrypts a session or broadcast frame with the AES key. Gives the packet with the zero pad.
fn aes_open(key: &[u8], wire: &[u8]) -> Vec<u8> {
    let mut data = wire[2..].to_vec();
    Aes128::setup(key).unwrap().decrypt_in_place(&mut data).unwrap();
    data
}

/// Makes a session frame with the AES key and the code.
fn aes_seal(key: &[u8], code: u16, plain: &[u8]) -> Vec<u8> {
    let mut data = u16::try_from(plain.len() + 2).unwrap().to_le_bytes().to_vec();
    data.extend_from_slice(plain);
    data.resize(Aes128::enc_size(data.len()), 0);
    Aes128::setup(key).unwrap().encrypt_in_place(&mut data).unwrap();
    let mut wire = ((code << 12) | u16::try_from(data.len() / 4).unwrap())
        .to_le_bytes()
        .to_vec();
    wire.extend_from_slice(&data);
    wire
}

#[test]
fn handshake_packet_crypt_decrypt_cpp_hello() {
    let kat = Kat::load();
    let mut crypt = server(&kat).initial_crypt(&mut SeqEntropy(1)).unwrap();
    let mut wire = kat.get("hs_hello_wire").to_vec();
    assert_eq!(crypt.frame_len(&wire[..2]).unwrap(), Some(wire.len()));
    let mut scratch = Vec::new();
    let plain = crypt.decrypt(&mut wire, &mut scratch).unwrap();
    assert_eq!(plain, &kat.get("hs_hello_plain")[2..]);
    // The plain frame is `[cmd 1][version 58][len][param]`.
    assert_eq!(&plain[..6], &[1, 0, 58, 0, 0xA0, 0]);
    assert_eq!(&plain[6..], kat.get("hs_param"));
}

#[test]
fn handshake_packet_crypt_set_key_generate_key_encrypt_cpp_reply() {
    let kat = Kat::load();
    let mut crypt = HandshakePacketCrypt::new(server_key(&kat), &mut SeqEntropy(1)).unwrap();
    crypt.set_prng(prng_at(&kat, "hs_server_seed"));
    assert_eq!(
        crypt.encrypt(&[2, 0], &mut Vec::new()).unwrap_err(),
        err_code::NOT_INITIALIZED
    );
    assert_eq!(crypt.generate_key().unwrap_err(), err_code::NOT_INITIALIZED);
    crypt.set_key(kat.get("hs_param")).unwrap();
    assert_eq!(
        crypt.set_key(kat.get("hs_param")).unwrap_err(),
        err_code::ALREADY_INITIALIZED
    );
    // PARITY: a keyed handshake crypt refuses to decrypt.
    let mut hello = kat.get("hs_hello_wire").to_vec();
    assert_eq!(
        crypt.decrypt(&mut hello, &mut Vec::new()).unwrap_err(),
        err_code::ALREADY_INITIALIZED
    );
    let keys = crypt.generate_key().unwrap();
    assert_eq!(keys.reply_param(), kat.get("hs_reply_param"));
    assert_eq!(&keys.session_key[..], kat.get("hs_session_key"));
    let mut wire = vec![0xEE];
    crypt.encrypt(&kat.get("hs_reply_plain")[2..], &mut wire).unwrap();
    assert_eq!(&wire[1..], kat.get("hs_reply_wire"));
    assert_eq!(wire[0], 0xEE);
}

#[test]
fn handshake_packet_crypt_encrypt_cpp_fail_reply() {
    let kat = Kat::load();
    let mut crypt = server(&kat).fail_crypt(&mut SeqEntropy(1)).unwrap();
    crypt.set_prng(prng_at(&kat, "hs_fail_seed"));
    let mut wire = Vec::new();
    crypt.encrypt(&kat.get("hs_fail_plain")[2..], &mut wire).unwrap();
    assert_eq!(wire, kat.get("hs_fail_wire"));
}

#[test]
fn handshake_server_accept_gives_reply_and_session_crypt() {
    let kat = Kat::load();
    let server = server(&kat);
    let mut entropy = SeqEntropy(7);
    let mut accept = server.accept(kat.get("hs_param"), &mut entropy).unwrap();
    assert_eq!(accept.reply_param().len(), 32);
    assert_eq!(accept.reply_crypt.name(), "HANDSHAKE_CRYPT");
    assert_eq!(accept.session_crypt.name(), "SESSION_CRYPT");
    // The reply: `[cmd 2][len 32][param]`, as `HandleLobbyGate_HelloReq` sends it.
    let mut reply = vec![2, 0, 32, 0];
    reply.extend_from_slice(accept.reply_param());
    let mut wire = Vec::new();
    accept.reply_crypt.encrypt(&reply, &mut wire).unwrap();
    assert_eq!(u16::from_le_bytes([wire[0], wire[1]]), 0x5020);
    // The client opens the reply with its private key.
    let n = client_key(&kat).decrypt_in_place(&mut wire[2..]).unwrap();
    assert_eq!(&wire[2..4], &[38, 0]);
    assert_eq!(&wire[4..2 + n], &reply[..]);
    // The session crypt is ready. Its first code is SESSION_KEY_1.
    let mut wire = Vec::new();
    accept.session_crypt.encrypt(&[9, 0, 1, 2, 3], &mut wire).unwrap();
    assert_eq!(u16::from_le_bytes([wire[0], wire[1]]), 0x8004);
    let mut scratch = Vec::new();
    let plain = accept.session_crypt.decrypt(&mut wire, &mut scratch).unwrap();
    assert_eq!(plain, &[9, 0, 1, 2, 3]);
}

#[test]
fn handshake_server_accept_bad_param_fails() {
    let kat = Kat::load();
    let server = server(&kat);
    let param = kat.get("hs_param");
    let mut entropy = SeqEntropy(7);
    // Each cut of the parameter fails. No cut panics.
    for cut in 0..param.len() {
        let err = server.accept(&param[..cut], &mut entropy).unwrap_err();
        assert!(
            [
                CryptError::INVALID_PARAM,
                err_code::FAILED_SETUP_CRYPTO,
                err_code::FAILED_KEYGEN
            ]
            .contains(&err),
            "cut {cut}: {err:?}"
        );
    }
    let mut bad = param.to_vec();
    bad[..4].copy_from_slice(&(-5i32).to_le_bytes());
    assert_eq!(
        server.accept(&bad, &mut entropy).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    bad[..4].copy_from_slice(&i32::MAX.to_le_bytes());
    assert_eq!(
        server.accept(&bad, &mut entropy).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    assert_eq!(
        HandshakeServer::new(&[0; 7]).unwrap_err(),
        err_code::FAILED_SETUP_CRYPTO
    );
}

#[test]
fn handshake_packet_crypt_set_encrypt_param_accepts_none_and_fail_only() {
    let kat = Kat::load();
    let mut crypt = server(&kat).initial_crypt(&mut SeqEntropy(1)).unwrap();
    assert!(crypt.set_encrypt_param(Param::None).is_ok());
    assert!(crypt.set_encrypt_param(Param::HandshakeFail).is_ok());
    for param in [
        Param::BroadcastLocal,
        Param::BroadcastGlobal,
        Param::BroadcastLocalCompress,
    ] {
        assert_eq!(
            crypt.set_encrypt_param(param).unwrap_err(),
            CryptError::INVALID_PARAM
        );
    }
}

#[test]
fn handshake_packet_crypt_frame_len_edges() {
    let kat = Kat::load();
    let crypt = server(&kat).initial_crypt(&mut SeqEntropy(1)).unwrap();
    assert_eq!(crypt.frame_len(&[]).unwrap(), None);
    assert_eq!(crypt.frame_len(&[0x40]).unwrap(), None);
    assert_eq!(crypt.frame_len(&[0x00, 0x40]).unwrap(), Some(2));
    assert_eq!(crypt.frame_len(&[0x40, 0x40, 0xFF]).unwrap(), Some(258));
    // 1000 * 4 = 4000 is the limit.
    assert_eq!(
        crypt.frame_len(&0x43E8u16.to_le_bytes()).unwrap(),
        Some(MAX_SIZE + 2)
    );
    assert_eq!(
        crypt.frame_len(&0x43E9u16.to_le_bytes()).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    // Each code but INITIAL_KEY fails. Code 0 is a plain header.
    for code in (0..16u16).filter(|c| *c != 4) {
        assert_eq!(
            crypt.frame_len(&((code << 12) | 0x40).to_le_bytes()).unwrap_err(),
            CryptError::INVALID_CODE
        );
    }
}

#[test]
fn handshake_packet_crypt_decrypt_bad_frames() {
    let kat = Kat::load();
    let mut crypt = server(&kat).initial_crypt(&mut SeqEntropy(1)).unwrap();
    let mut scratch = Vec::new();
    assert_eq!(
        crypt.decrypt(&mut [], &mut scratch).unwrap_err(),
        err_code::FAILED_NOT_COMPLETE_PACKET
    );
    // The header says 256 bytes. The frame has less.
    assert_eq!(
        crypt.decrypt(&mut [0x40, 0x40, 1, 2], &mut scratch).unwrap_err(),
        err_code::FAILED_NOT_COMPLETE_PACKET
    );
    let mut wire = kat.get("hs_hello_wire").to_vec();
    wire[1] = 0x50;
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::INVALID_CODE
    );
    let mut wire = kat.get("hs_hello_wire").to_vec();
    wire[40] ^= 1;
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::DECRYPT
    );
    // An empty frame has no packet.
    assert_eq!(
        crypt.decrypt(&mut [0x00, 0x40], &mut scratch).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    // 100 bytes are not a multiple of the RSA block.
    let mut wire = vec![0u8; 102];
    wire[..2].copy_from_slice(&0x4019u16.to_le_bytes());
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::DECRYPT
    );
}

#[test]
fn handshake_packet_crypt_encrypt_too_large() {
    let kat = Kat::load();
    let mut crypt = server(&kat).fail_crypt(&mut SeqEntropy(1)).unwrap();
    let mut out = vec![1, 2, 3];
    // 31 blocks of 94 bytes are the limit for the 1024-bit key.
    crypt.encrypt(&vec![7u8; 31 * 94 - 2], &mut out).unwrap();
    assert_eq!(out.len(), 3 + 2 + 31 * 128);
    out.truncate(3);
    assert_eq!(
        crypt.encrypt(&vec![7u8; 31 * 94 - 1], &mut out).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert_eq!(
        crypt.encrypt(&[7u8; 1], &mut out).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    assert_eq!(out, [1, 2, 3]);
}

#[test]
fn session_packet_crypt_encrypt_is_aes_of_the_packet() {
    let kat = Kat::load();
    let key = kat.get("aes0_key");
    let mut crypt = SessionPacketCrypt::with_key(key).unwrap();
    let plain = [0x34, 0x12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
    let mut wire = Vec::new();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(key, 8, &plain));
    assert_eq!(wire.len(), 2 + 32);
    let packet = aes_open(key, &wire);
    assert_eq!(&packet[..2], &[17, 0]);
    assert_eq!(&packet[2..17], &plain);
    assert!(packet[17..].iter().all(|b| *b == 0));
    assert_eq!(crypt.frame_len(&wire[..2]).unwrap(), Some(wire.len()));
    assert_eq!(crypt.decrypt(&mut wire, &mut Vec::new()).unwrap(), &plain);
}

#[test]
fn session_packet_crypt_set_key_guards() {
    let mut crypt = SessionPacketCrypt::new();
    let mut scratch = Vec::new();
    assert_eq!(
        crypt.encrypt(&[1, 0], &mut scratch).unwrap_err(),
        err_code::NOT_INITIALIZED
    );
    assert_eq!(
        crypt.decrypt(&mut [0x04, 0x80], &mut scratch).unwrap_err(),
        err_code::NOT_INITIALIZED
    );
    assert_eq!(
        crypt.generate_key(&mut SeqEntropy(1)).unwrap_err(),
        err_code::NOT_INITIALIZED
    );
    assert_eq!(
        crypt.set_key(&[1; 15]).unwrap_err(),
        err_code::FAILED_SETUP_CRYPTO
    );
    crypt.set_key(&[1; 16]).unwrap();
    assert_eq!(
        crypt.set_key(&[1; 16]).unwrap_err(),
        err_code::ALREADY_INITIALIZED
    );
}

#[test]
fn session_packet_crypt_frame_len_edges() {
    let crypt = SessionPacketCrypt::with_key(&[3; 16]).unwrap();
    assert_eq!(crypt.frame_len(&[]).unwrap(), None);
    assert_eq!(crypt.frame_len(&[0x04]).unwrap(), None);
    for code in 0..16u16 {
        let result = crypt.frame_len(&((code << 12) | 4).to_le_bytes());
        if (8..=11).contains(&code) {
            assert_eq!(result.unwrap(), Some(18), "code {code}");
        } else {
            assert_eq!(result.unwrap_err(), CryptError::INVALID_CODE, "code {code}");
        }
    }
    assert_eq!(crypt.frame_len(&0x8000u16.to_le_bytes()).unwrap(), Some(2));
    assert_eq!(crypt.frame_len(&0x83E8u16.to_le_bytes()).unwrap(), Some(4002));
    assert_eq!(
        crypt.frame_len(&0x83E9u16.to_le_bytes()).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert_eq!(
        crypt.frame_len(&0x8FFFu16.to_le_bytes()).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
}

#[test]
fn session_packet_crypt_decrypt_bad_frames() {
    let key = [3u8; 16];
    let mut crypt = SessionPacketCrypt::with_key(&key).unwrap();
    let mut scratch = Vec::new();
    assert_eq!(
        crypt.decrypt(&mut [0x04], &mut scratch).unwrap_err(),
        err_code::FAILED_NOT_COMPLETE_PACKET
    );
    assert_eq!(
        crypt.decrypt(&mut [0x04, 0x80, 0], &mut scratch).unwrap_err(),
        err_code::FAILED_NOT_COMPLETE_PACKET
    );
    // Code 9 with one key only.
    let mut wire = aes_seal(&key, 9, &[1, 0]);
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::INVALID_CODE
    );
    // 12 bytes are not a multiple of the AES block.
    let mut wire = vec![0u8; 14];
    wire[..2].copy_from_slice(&0x8003u16.to_le_bytes());
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::DECRYPT
    );
    // The packet size field is more than the data, or less than 4.
    for size in [0u16, 2, 3, 17, 0xFFFF] {
        let mut data = [0u8; 16];
        data[..2].copy_from_slice(&size.to_le_bytes());
        Aes128::setup(&key).unwrap().encrypt_in_place(&mut data).unwrap();
        let mut wire = 0x8004u16.to_le_bytes().to_vec();
        wire.extend_from_slice(&data);
        assert_eq!(
            crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
            CryptError::INVALID_PARAM,
            "size {size}"
        );
    }
    assert_eq!(
        crypt.decrypt(&mut [0x00, 0x80], &mut scratch).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    // The codes with the 3rd-party flag are the same key.
    let mut wire = aes_seal(&key, 10, &[1, 0, 9]);
    assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), &[1, 0, 9]);
}

#[test]
fn session_packet_crypt_encrypt_size_limits() {
    let mut crypt = SessionPacketCrypt::with_key(&[3; 16]).unwrap();
    let mut out = vec![9];
    crypt.encrypt(&vec![1u8; MAX_SIZE - 2], &mut out).unwrap();
    assert_eq!(out.len(), 1 + 2 + MAX_SIZE);
    assert_eq!(crypt.frame_len(&out[1..3]).unwrap(), Some(MAX_SIZE + 2));
    out.truncate(1);
    assert_eq!(
        crypt.encrypt(&vec![1u8; MAX_SIZE - 1], &mut out).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert_eq!(
        crypt.encrypt(&[1], &mut out).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    assert_eq!(
        crypt.encrypt(&vec![1u8; 70000], &mut out).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert_eq!(out, [9]);
}

#[test]
fn session_packet_crypt_generate_key_changes_the_key() {
    let old = [3u8; 16];
    let mut crypt = SessionPacketCrypt::with_key(&old).unwrap();
    let new = crypt.generate_key(&mut SeqEntropy(5)).unwrap();
    assert_ne!(new, old);
    assert_eq!(
        crypt.generate_key(&mut SeqEntropy(6)).unwrap_err(),
        err_code::ALREADY_CHANGE_KEY
    );
    let plain = [7, 0, 1, 2];
    // The next packet is the last one with the old key.
    let mut wire = Vec::new();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&old, 8, &plain));
    wire.clear();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&new, 9, &plain));
    assert_eq!(
        crypt.generate_key(&mut SeqEntropy(6)).unwrap_err(),
        err_code::ALREADY_CHANGE_KEY
    );
    // The peer can still use the old key.
    let mut scratch = Vec::new();
    let mut wire = aes_seal(&old, 8, &plain);
    assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), &plain);
    // The first packet with code 9 moves the decrypt side.
    let mut wire = aes_seal(&new, 9, &plain);
    assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), &plain);
    let mut wire = aes_seal(&old, 8, &plain);
    assert_eq!(
        crypt.decrypt(&mut wire, &mut scratch).unwrap_err(),
        CryptError::INVALID_CODE
    );
    // A second change goes back to slot 0 and code 8.
    let newer = crypt.generate_key(&mut SeqEntropy(8)).unwrap();
    wire.clear();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&new, 9, &plain));
    wire.clear();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&newer, 8, &plain));
}

#[test]
fn no_packet_crypt_round_trip_and_edges() {
    let mut crypt = NoPacketCrypt;
    let mut wire = Vec::new();
    crypt.encrypt(&[5, 0, 0xAA], &mut wire).unwrap();
    assert_eq!(wire, [5, 0, 5, 0, 5, 0, 0xAA]);
    assert_eq!(crypt.frame_len(&wire).unwrap(), Some(7));
    assert_eq!(crypt.decrypt(&mut wire, &mut Vec::new()).unwrap(), &[5, 0, 0xAA]);
    assert_eq!(crypt.frame_len(&[1]).unwrap(), None);
    assert_eq!(crypt.frame_len(&[0, 0x40]).unwrap_err(), CryptError::INVALID_CODE);
    assert_eq!(crypt.frame_len(&[0, 0x80]).unwrap_err(), CryptError::INVALID_CODE);
    assert_eq!(crypt.frame_len(&4000u16.to_le_bytes()).unwrap(), Some(4002));
    assert_eq!(
        crypt.frame_len(&4001u16.to_le_bytes()).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    let mut scratch = Vec::new();
    assert_eq!(
        crypt.decrypt(&mut [0, 0x40, 0, 0], &mut scratch).unwrap_err(),
        CryptError::INVALID_CODE
    );
    assert_eq!(
        crypt.decrypt(&mut [9, 0, 4, 0], &mut scratch).unwrap_err(),
        err_code::FAILED_NOT_COMPLETE_PACKET
    );
    assert_eq!(
        crypt.decrypt(&mut [2, 0, 2, 0], &mut scratch).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    assert_eq!(
        crypt.encrypt(&vec![0; MAX_SIZE - 1], &mut scratch).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert!(crypt.encrypt(&vec![0; MAX_SIZE - 2], &mut scratch).is_ok());
}

#[test]
fn trusted_packet_crypt_round_trip_and_edges() {
    let mut crypt = TrustedPacketCrypt;
    let mut wire = Vec::new();
    crypt.encrypt(&[5, 0, 0xAA], &mut wire).unwrap();
    assert_eq!(wire, [5, 0, 5, 0, 0xAA]);
    assert_eq!(crypt.frame_len(&wire).unwrap(), Some(5));
    assert_eq!(crypt.decrypt(&mut wire, &mut Vec::new()).unwrap(), &[5, 0, 0xAA]);
    assert_eq!(crypt.frame_len(&[4]).unwrap(), None);
    for size in [0u16, 1, 2, 3, 0x8000, 0xFFFF] {
        assert!(crypt.frame_len(&size.to_le_bytes()).is_err(), "size {size}");
    }
    assert_eq!(crypt.frame_len(&4000u16.to_le_bytes()).unwrap(), Some(4000));
    assert_eq!(
        crypt.frame_len(&4001u16.to_le_bytes()).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    let mut scratch = Vec::new();
    assert!(crypt.decrypt(&mut [9, 0, 4, 0], &mut scratch).is_err());
    assert!(crypt.encrypt(&vec![0; MAX_SIZE - 2], &mut scratch).is_ok());
    assert_eq!(
        crypt.encrypt(&vec![0; MAX_SIZE - 1], &mut scratch).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
    assert_eq!(
        crypt.encrypt(&[1], &mut scratch).unwrap_err(),
        CryptError::INVALID_PARAM
    );
}

#[test]
fn broadcast_crypt_initialize_gives_global_key() {
    let (mut crypt, key) = BroadcastPacketCrypt::initialize(&mut SeqEntropy(3)).unwrap();
    assert_eq!(key[16], 1);
    let plain = [0x21, 0, 1, 2, 3];
    let mut wire = Vec::new();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&key[..16], 14, &plain));
    assert_eq!(
        crypt.generate_key(&mut SeqEntropy(4), None).unwrap_err(),
        err_code::ALREADY_INITIALIZED
    );
    assert_eq!(crypt.set_key(&key).unwrap_err(), err_code::NO_RESULT);
    assert_eq!(
        crypt.decrypt(&mut wire, &mut Vec::new()).unwrap_err(),
        CryptError::INVALID_CODE
    );
    assert_eq!(crypt.frame_len(&[0]).unwrap(), None);
    assert_eq!(crypt.frame_len(&[0, 0xE0]).unwrap_err(), CryptError::INVALID_CODE);
}

#[test]
fn broadcast_packet_crypt_encrypt_params_and_compress() {
    let mut crypt = BroadcastPacketCrypt::new();
    let mut wire = Vec::new();
    assert_eq!(
        crypt.encrypt(&[1, 0], &mut wire).unwrap_err(),
        err_code::NOT_INITIALIZED
    );
    for param in [Param::None, Param::HandshakeFail] {
        assert_eq!(
            crypt.set_encrypt_param(param).unwrap_err(),
            CryptError::INVALID_PARAM
        );
    }
    let key = crypt
        .generate_key(&mut SeqEntropy(3), Some(COMPRESS_TYPE2))
        .unwrap();
    assert_eq!(key[16], COMPRESS_TYPE2);
    let plain = [0x21u8, 0, 1, 2, 3];
    // No parameter yet.
    assert_eq!(
        crypt.encrypt(&plain, &mut wire).unwrap_err(),
        CryptError::INVALID_PARAM
    );
    crypt.set_encrypt_param(Param::BroadcastLocal).unwrap();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&key[..16], 12, &plain));
    // Compress with no function: the packet goes out with code 12.
    crypt.set_encrypt_param(Param::BroadcastLocalCompress).unwrap();
    wire.clear();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&key[..16], 12, &plain));
    // A function that keeps the first 3 bytes of the packet.
    crypt
        .set_external_compress_func(Box::new(|src, dst| {
            dst.extend_from_slice(&src[..3]);
            src.len() < 100
        }))
        .unwrap();
    assert_eq!(
        crypt
            .set_external_compress_func(Box::new(|_, _| true))
            .unwrap_err(),
        err_code::FAILED_SET_EXT_COMP_FUNC
    );
    wire.clear();
    crypt.encrypt(&plain, &mut wire).unwrap();
    assert_eq!(wire[..2], 0xD004u16.to_le_bytes());
    let data = aes_open(&key[..16], &wire);
    assert_eq!(&data[..3], &[7, 0, 0x21]);
    assert!(data[3..].iter().all(|b| *b == 0));
    // The function fails: code 12 and the full packet.
    let long = [5u8; 200];
    wire.clear();
    crypt.encrypt(&long, &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&key[..16], 12, &long));
    assert_eq!(
        crypt.encrypt(&vec![0; MAX_SIZE], &mut wire).unwrap_err(),
        CryptError::TOO_LARGE_PACKET
    );
}

#[test]
fn broadcast_packet_crypt_compress_type_1_falls_back() {
    let mut crypt = BroadcastPacketCrypt::new();
    let key = crypt.generate_key(&mut SeqEntropy(3), Some(1)).unwrap();
    crypt.set_encrypt_param(Param::BroadcastLocalCompress).unwrap();
    let mut wire = Vec::new();
    crypt.encrypt(&[1, 0, 2], &mut wire).unwrap();
    assert_eq!(wire, aes_seal(&key[..16], 12, &[1, 0, 2]));
    // An unknown compress type fails.
    let mut crypt = BroadcastPacketCrypt::new();
    crypt.generate_key(&mut SeqEntropy(3), Some(9)).unwrap();
    crypt.set_encrypt_param(Param::BroadcastLocalCompress).unwrap();
    assert_eq!(
        crypt.encrypt(&[1, 0, 2], &mut wire).unwrap_err(),
        CryptError::INVALID_PARAM
    );
}

/// Each crypt type, ready to decrypt.
fn all_crypts() -> Vec<Box<dyn PacketCrypt>> {
    let kat = Kat::load();
    let server = server(&kat);
    let mut rotated = SessionPacketCrypt::with_key(&[3; 16]).unwrap();
    rotated.generate_key(&mut SeqEntropy(2)).unwrap();
    rotated.encrypt(&[1, 0], &mut Vec::new()).unwrap();
    vec![
        Box::new(NoPacketCrypt),
        Box::new(TrustedPacketCrypt),
        server.initial_crypt(&mut SeqEntropy(1)).unwrap(),
        server.fail_crypt(&mut SeqEntropy(1)).unwrap(),
        server
            .accept(kat.get("hs_param"), &mut SeqEntropy(1))
            .unwrap()
            .reply_crypt,
        Box::new(SessionPacketCrypt::new()),
        Box::new(SessionPacketCrypt::with_key(&[3; 16]).unwrap()),
        Box::new(rotated),
        Box::new(BroadcastPacketCrypt::initialize(&mut SeqEntropy(1)).unwrap().0),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn decrypt_never_panics_on_random_input(
        header in any::<u16>(),
        code in prop::sample::select(vec![0u16, 4, 5, 8, 9, 10, 11, 12, 13, 14]),
        force_code in any::<bool>(),
        body in prop::collection::vec(any::<u8>(), 0..600),
    ) {
        let header = if force_code { (header & 0x0FFF) | (code << 12) } else { header };
        let mut frame = header.to_le_bytes().to_vec();
        frame.extend_from_slice(&body);
        let mut scratch = Vec::new();
        for mut crypt in all_crypts() {
            for cut in [0, 1, 2, 3, frame.len()] {
                let mut wire = frame[..cut.min(frame.len())].to_vec();
                if let Ok(Some(len)) = crypt.frame_len(&wire) {
                    prop_assert!(len >= 2);
                    prop_assert!(len <= MAX_SIZE + 2);
                }
                // The frame can be shorter or longer than the header says.
                if let Ok(plain) = crypt.decrypt(&mut wire, &mut scratch) {
                    prop_assert!(plain.len() >= 2);
                }
            }
            // A frame with the exact size of the header.
            if let Ok(Some(len)) = crypt.frame_len(&frame) {
                let mut wire = frame.clone();
                wire.resize(len, 0x5A);
                let _ = crypt.decrypt(&mut wire, &mut scratch);
            }
        }
    }

    #[test]
    fn encrypt_never_panics_and_keeps_out_on_error(plain in prop::collection::vec(any::<u8>(), 0..4200)) {
        for mut crypt in all_crypts() {
            let mut out = vec![0xC3; 5];
            match crypt.encrypt(&plain, &mut out) {
                Ok(()) => {
                    prop_assert!(out.len() > 5 + 2);
                    prop_assert_eq!(&out[..5], &[0xC3; 5]);
                }
                Err(_) => prop_assert_eq!(&out[..], &[0xC3; 5]),
            }
        }
    }

    #[test]
    fn session_packet_crypt_round_trip(key in any::<[u8; 16]>(), plain in prop::collection::vec(any::<u8>(), 2..3998)) {
        let mut server = SessionPacketCrypt::with_key(&key).unwrap();
        let mut client = SessionPacketCrypt::with_key(&key).unwrap();
        let mut wire = Vec::new();
        server.encrypt(&plain, &mut wire).unwrap();
        prop_assert_eq!(client.frame_len(&wire).unwrap(), Some(wire.len()));
        prop_assert_eq!((wire.len() - 2) % 16, 0);
        let mut scratch = Vec::new();
        prop_assert_eq!(client.decrypt(&mut wire, &mut scratch).unwrap(), &plain[..]);
        prop_assert!(scratch.is_empty());
    }

    #[test]
    fn plain_crypts_round_trip(plain in prop::collection::vec(any::<u8>(), 2..3998)) {
        let crypts: [Box<dyn PacketCrypt>; 2] = [Box::new(NoPacketCrypt), Box::new(TrustedPacketCrypt)];
        for mut crypt in crypts {
            let mut wire = Vec::new();
            crypt.encrypt(&plain, &mut wire).unwrap();
            prop_assert_eq!(crypt.frame_len(&wire).unwrap(), Some(wire.len()));
            let mut scratch = Vec::new();
            prop_assert_eq!(crypt.decrypt(&mut wire, &mut scratch).unwrap(), &plain[..]);
        }
    }
}
