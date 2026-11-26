//! Tests of the client side of the handshake against the C++ vectors and against `HandshakeServer`.

// Reason: this file has only tests. `allow-unwrap-in-tests` does not cover the helper functions of a test file.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Kat, key_blob};
use contract::PacketCrypt;
use contract::entropy::SeqEntropy;
use crypto::handshake::HandshakeServer;
use crypto::handshake_client::{ClientKeys, HandshakeClient};
use crypto::packet_crypt::SessionPacketCrypt;
use crypto::prng::Prng;

/// Makes the client from the test numbers. `hs_param` is `[i32 64][modulus][i32 16][g][i32 32][p][i32 32][y]`.
fn client(kat: &Kat) -> HandshakeClient {
    let param = kat.get("hs_param");
    HandshakeClient::new(&ClientKeys {
        server_modulus: kat.get("srv_n").to_vec(),
        modulus: kat.get("cli_n").to_vec(),
        exponent: kat.get("cli_d").to_vec(),
        g: param[72..88].to_vec(),
        p: param[92..124].to_vec(),
    })
    .unwrap()
}

#[test]
fn open_reply_gives_the_plain_frame_of_the_test_vector() {
    let kat = Kat::load();
    let side = client(&kat);
    let mut wire = kat.get("hs_reply_wire").to_vec();
    let plain = kat.get("hs_reply_plain");
    assert_eq!(side.open_reply(&mut wire).unwrap(), &plain[2..]);
    // A frame with the code of the hello is not a reply.
    let mut wire = kat.get("hs_hello_wire").to_vec();
    assert!(side.open_reply(&mut wire).is_none());
}

#[test]
fn hello_param_has_the_layout_of_the_test_vector() {
    let kat = Kat::load();
    let param = client(&kat).hello_param(0x8000_0000_0000_0001).unwrap();
    let vector = kat.get("hs_param");
    assert_eq!(param.len(), vector.len());
    // All but the last 32 bytes (the value of the secret) are equal.
    assert_eq!(param[..128], vector[..128]);
}

#[test]
fn session_key_of_the_test_vector() {
    // The secret of the C++ test program is not in the vectors. The reply value of the server
    // with the secret 1 is the key itself: `y^1 mod p`.
    let kat = Kat::load();
    let side = client(&kat);
    let reply_param = kat.get("hs_reply_param");
    let key = side.session_key(1, reply_param).unwrap();
    assert_eq!(key[..], reply_param[..16]);
}

#[test]
fn the_two_sides_get_the_same_session_key() {
    let kat = Kat::load();
    let side = client(&kat);
    let server = HandshakeServer::new(&key_blob(&[kat.get("srv_n"), kat.get("srv_d")])).unwrap();
    let mut entropy = SeqEntropy(7);
    let secret = 0xC0FF_EE00_1234_5678;

    // Hello: the client seals, the first crypt of the server opens.
    let plain = [1, 0, 9, 8, 7];
    let mut prng = Prng::from_entropy(&mut entropy).unwrap();
    let mut wire = Vec::new();
    side.seal_hello(&plain, &mut prng, &mut wire).unwrap();
    let mut initial = server.initial_crypt(&mut entropy).unwrap();
    assert_eq!(initial.frame_len(&wire), Ok(Some(wire.len())));
    let mut scratch = Vec::new();
    assert_eq!(initial.decrypt(&mut wire, &mut scratch).unwrap(), plain);

    // Reply: the server seals with the client key, the client opens.
    let mut accept = server
        .accept(&side.hello_param(secret).unwrap(), &mut entropy)
        .unwrap();
    let mut wire = Vec::new();
    accept.reply_crypt.encrypt(&[2, 0, 5, 5], &mut wire).unwrap();
    assert_eq!(side.open_reply(&mut wire).unwrap(), [2, 0, 5, 5]);

    // Session: a packet of the client opens on the server, and back.
    let key = side.session_key(secret, accept.reply_param()).unwrap();
    let mut client = SessionPacketCrypt::with_key(&key).unwrap();
    let mut wire = Vec::new();
    client.encrypt(&[9, 0, 1, 2, 3], &mut wire).unwrap();
    let server_crypt = &mut accept.session_crypt;
    assert_eq!(server_crypt.frame_len(&wire), Ok(Some(wire.len())));
    assert_eq!(
        server_crypt.decrypt(&mut wire, &mut scratch).unwrap(),
        [9, 0, 1, 2, 3]
    );
    wire.clear();
    server_crypt.encrypt(&[4, 0, 6], &mut wire).unwrap();
    assert_eq!(client.decrypt(&mut wire, &mut scratch).unwrap(), [4, 0, 6]);
    // A different secret gives a different key.
    assert_ne!(side.session_key(secret ^ 2, accept.reply_param()).unwrap(), key);
}
