//! The handshake of a client session, as one pure call for a core.
//!
//! C++ source: `Session::SetHandshakeParameter` (LobbyGate 0x19530),
//! `Session::FailHandshake` (0x19790) and `Session::completeHandshake`
//! (0x197E0) in `Server/BloodLib/source/Session.cpp`. The C++ session owns
//! the crypt objects. In Rust, `net` owns them, thus this module makes the
//! objects and the core hands them over with `Action::SetCrypt`.
//!
//! | Step | Core call | Crypt of the session after the step |
//! | --- | --- | --- |
//! | Accept | `set_crypt(server.initial_crypt(entropy)?)` | handshake, decrypt with the server key |
//! | Hello, good | `let a = server.accept(param, entropy)?;` then `set_crypt(a.reply_crypt)`, `send(reply with a.reply_param())`, `set_crypt(a.session_crypt)` | session (AES) |
//! | Hello, bad | `set_crypt(server.fail_crypt(entropy)?)`, `send(error reply)`, close | none |

use std::sync::Arc;

use contract::{CryptError, Entropy};

use crate::packet_crypt::{HandshakeKeys, HandshakePacketCrypt, Param, SessionPacketCrypt, err_code};
use crate::rsa::RsaPrivate;

/// The handshake key of a server. One for each process. Cheap to clone.
// LIFT: type. The C++ code has the key as the static table `s_handshakePrivateKey`
// (BloodPacketCrypt). The Rust host reads the key from its configuration.
#[derive(Clone, Debug)]
pub struct HandshakeServer {
    key: Arc<RsaPrivate>,
}

/// The result of a good handshake.
// LIFT: type. The C++ session keeps these in `_handshakeCrypt` and `_sessionCrypt`.
#[derive(Debug)]
pub struct HandshakeAccept {
    keys: HandshakeKeys,
    /// The crypt for the reply packet (RSA with the key of the client, code 5).
    pub reply_crypt: Box<HandshakePacketCrypt>,
    /// The crypt for all packets after the reply (AES, code 8).
    pub session_crypt: Box<SessionPacketCrypt>,
}

impl HandshakeAccept {
    /// The handshake data for the reply packet (32 bytes: the Diffie-Hellman value of the server).
    pub fn reply_param(&self) -> &[u8] {
        self.keys.reply_param()
    }
}

impl HandshakeServer {
    /// Reads the key blob `[i32 128][modulus][i32 128][private exponent]` (1024 bits, little endian).
    ///
    /// PDB: `HandshakePacketCrypt::HandshakePacketCrypt` (0x4cf70), the `Setup` call.
    pub fn new(key_blob: &[u8]) -> Result<Self, CryptError> {
        let key = RsaPrivate::setup(key_blob, 1024).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?;
        Ok(Self { key: Arc::new(key) })
    }

    /// Makes the crypt of a new client session. It decrypts the hello packet.
    ///
    /// PDB: `PacketCrypt::Create` (0x4cd60) with `HANDSHAKE_CRYPT`.
    pub fn initial_crypt(&self, entropy: &mut dyn Entropy) -> Result<Box<HandshakePacketCrypt>, CryptError> {
        Ok(Box::new(HandshakePacketCrypt::new(
            Arc::clone(&self.key),
            entropy,
        )?))
    }

    /// Reads the handshake data of the hello packet. Makes the reply data and the two next crypts.
    ///
    /// PDB: `Session::SetHandshakeParameter` (LobbyGate 0x19530).
    ///
    /// Errors are `PacketCrypt::ErrCode` values. On each error, the core
    /// uses [`HandshakeServer::fail_crypt`] for its error reply.
    pub fn accept(&self, param: &[u8], entropy: &mut dyn Entropy) -> Result<HandshakeAccept, CryptError> {
        let mut reply_crypt = Box::new(HandshakePacketCrypt::new(Arc::clone(&self.key), entropy)?);
        reply_crypt.set_key(param)?;
        let keys = reply_crypt.generate_key()?;
        let session_crypt = Box::new(SessionPacketCrypt::with_key(&keys.session_key)?);
        Ok(HandshakeAccept {
            keys,
            reply_crypt,
            session_crypt,
        })
    }

    /// Makes the crypt for the error reply (RSA with the private key of the server, code 4).
    ///
    /// PDB: `Session::FailHandshake` (LobbyGate 0x19790).
    pub fn fail_crypt(&self, entropy: &mut dyn Entropy) -> Result<Box<HandshakePacketCrypt>, CryptError> {
        let mut crypt = Box::new(HandshakePacketCrypt::new(Arc::clone(&self.key), entropy)?);
        crypt.set_encrypt_param(Param::HandshakeFail)?;
        Ok(crypt)
    }
}
