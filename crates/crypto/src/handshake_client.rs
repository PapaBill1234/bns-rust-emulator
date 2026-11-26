//! The client side of the handshake. The server side is [`crate::handshake`].
//!
//! The users are the load simulator and tests: a fake client must do the steps of the game client.
// LIFT: module. No PDB name: the server PDB has no client code (`crypto_key::Dh` has no
// `Dh::Start` path). The formats come from `crates/crypto/tests/data/kat.txt` (`hs_param`,
// `hs_hello_plain`, `hs_hello_wire`, `hs_reply_wire`), the vectors of the C++ test program.
//!
//! | Step | Function | Wire |
//! | --- | --- | --- |
//! | 1 | [`HandshakeClient::hello_param`] | `[i32 64][client modulus][i32 16][g][i32 32][p][i32 32][g^x mod p]` |
//! | 2 | [`HandshakeClient::seal_hello`] | `[header: code 4][RSA, public key of the server]` |
//! | 3 | [`HandshakeClient::open_reply`] | `[header: code 5][RSA, public key of the client]` |
//! | 4 | [`HandshakeClient::session_key`] | 16 bytes of `(server value)^x mod p` |
//!
//! All numbers are little endian. The secret `x` has 64 bits, as on the server
//! (`Dh::getValue` with a 128-bit exchange).

use crate::big_integer::{BigInteger, Modulus};
use crate::packet_crypt::{MAX_SIZE, code};
use crate::prng::Prng;
use crate::rsa::{RsaPrivate, RsaPublic};

/// The size of the session key, in bytes (AES-128).
pub const SESSION_KEY_SIZE: usize = 16;

/// The largest prime of the exchange, in bytes (2 * 128 bits).
const MAX_PRIME: usize = 32;

/// The numbers of the client side of a handshake.
#[derive(Debug)]
pub struct ClientKeys {
    /// The public key of the server (1024 bits).
    pub server_modulus: Vec<u8>,
    /// The modulus of the client key (512 bits).
    pub modulus: Vec<u8>,
    /// The private exponent of the client key.
    pub exponent: Vec<u8>,
    /// The generator of the exchange.
    pub g: Vec<u8>,
    /// The prime of the exchange (32 bytes at most).
    pub p: Vec<u8>,
}

/// The keys in the form that the functions use. Many fake clients can share one value.
// LIFT: type. The name follows `handshake::HandshakeServer`.
#[derive(Debug)]
pub struct HandshakeClient {
    server: RsaPublic,
    own: RsaPrivate,
    modulus: Vec<u8>,
    g: Vec<u8>,
    p_bytes: Vec<u8>,
    p: Modulus,
}

fn number(blob: &mut Vec<u8>, n: &[u8]) -> Option<()> {
    blob.extend_from_slice(&i32::try_from(n.len()).ok()?.to_le_bytes());
    blob.extend_from_slice(n);
    Some(())
}

impl HandshakeClient {
    /// Reads the numbers. Gives `None` for a number that the crypto code refuses.
    #[must_use]
    pub fn new(keys: &ClientKeys) -> Option<Self> {
        let mut blob = Vec::new();
        number(&mut blob, &keys.server_modulus)?;
        let server = RsaPublic::setup(&blob, 8 * keys.server_modulus.len()).ok()?;
        blob.clear();
        number(&mut blob, &keys.modulus)?;
        number(&mut blob, &keys.exponent)?;
        let own = RsaPrivate::setup(&blob, 8 * keys.modulus.len()).ok()?;
        if keys.p.len() > MAX_PRIME {
            return None;
        }
        let p = Modulus::new(&BigInteger::from_le_bytes(&keys.p)?)?;
        Some(Self {
            server,
            own,
            modulus: keys.modulus.clone(),
            g: keys.g.clone(),
            p_bytes: keys.p.clone(),
            p,
        })
    }

    fn power(&self, base: &[u8], secret: u64) -> ([u8; MAX_PRIME], usize) {
        let value = self.p.exp_mod(base, &BigInteger::from_u64(secret));
        let mut bytes = [0u8; MAX_PRIME];
        let len = value.byte_len().min(MAX_PRIME);
        value.write_le_bytes(&mut bytes);
        (bytes, len)
    }

    /// Step 1. Makes the handshake data of the hello packet for the secret `x`.
    #[must_use]
    pub fn hello_param(&self, secret: u64) -> Option<Vec<u8>> {
        let mut param = Vec::with_capacity(160);
        number(&mut param, &self.modulus)?;
        number(&mut param, &self.g)?;
        number(&mut param, &self.p_bytes)?;
        // The value has the length of the prime, with zero bytes at the top.
        let (y, _) = self.power(&self.g, secret);
        number(&mut param, y.get(..self.p_bytes.len())?)?;
        Some(param)
    }

    /// Step 2. Appends the wire frame of one plain frame `[cmd][body]` to `out`.
    #[must_use]
    pub fn seal_hello(&self, plain: &[u8], prng: &mut Prng, out: &mut Vec<u8>) -> Option<()> {
        let size = u16::try_from(plain.len() + 2).ok()?;
        let mut packet = Vec::with_capacity(plain.len() + 2);
        packet.extend_from_slice(&size.to_le_bytes());
        packet.extend_from_slice(plain);
        let enc_size = self.server.enc_size(packet.len());
        if enc_size > MAX_SIZE {
            return None;
        }
        let start = out.len();
        out.resize(start + 2 + enc_size, 0);
        let written = self
            .server
            .encrypt(&packet, out.get_mut(start + 2..)?, prng)
            .ok()?;
        out.truncate(start + 2 + written);
        let header = (code::INITIAL_KEY << 12) | u16::try_from(written / 4).ok()?;
        out.get_mut(start..start + 2)?
            .copy_from_slice(&header.to_le_bytes());
        Some(())
    }

    /// Step 3. Opens the reply frame in place. Gives the plain frame `[cmd][body]`.
    #[must_use]
    pub fn open_reply<'a>(&self, wire: &'a mut [u8]) -> Option<&'a [u8]> {
        let (head, data) = wire.split_first_chunk_mut::<2>()?;
        let header = u16::from_le_bytes(*head);
        if header >> 12 != code::CLI_HANDSHAKE_KEY || data.len() != 4 * usize::from(header & 0xFFF) {
            return None;
        }
        let n = self.own.decrypt_in_place(data).ok()?;
        let packet = data.get(..n)?;
        let size = usize::from(u16::from_le_bytes(*packet.first_chunk::<2>()?));
        if size < 4 {
            return None;
        }
        packet.get(2..size)
    }

    /// Step 4. Gives the session key from the handshake data of the reply.
    /// A short number repeats (PDB: `Dh::GetKey`).
    #[must_use]
    pub fn session_key(&self, secret: u64, reply_param: &[u8]) -> Option<[u8; SESSION_KEY_SIZE]> {
        let (bytes, len) = self.power(reply_param, secret);
        let bytes = bytes.get(..len).filter(|b| !b.is_empty())?;
        let mut key = [0u8; SESSION_KEY_SIZE];
        for (k, b) in key.iter_mut().zip(bytes.iter().cycle()) {
            *k = *b;
        }
        Some(key)
    }
}
