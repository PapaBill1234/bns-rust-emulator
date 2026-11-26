//! The packet crypt types of the client link: `NO_CRYPT`, `HANDSHAKE_CRYPT` and `SESSION_CRYPT`.
//!
//! C++ source: `Security/source/BloodPacketCrypt/PacketCrypt.cpp`.
//!
//! A wire frame is `[header: u16][data]`. The data holds one packet:
//! `[size: u16][cmd: u16][body]`. `size` counts itself. A plain frame of the
//! contract is `[cmd: u16][body]`, thus the types here add and remove `size`.
//!
//! | Header (PDB: `PacketCrypt::Header`) | Bits 15..12 | Bits 11..0 |
//! | --- | --- | --- |
//! | `enc` | code (4 bits) | data size / 4 (12 bits) |
//!
//! | Header | Bits 15..14 | Bits 13..0 |
//! | --- | --- | --- |
//! | `plain` | code (2 bits, 0) | data size (14 bits) |

use std::sync::Arc;

use contract::{CryptError, Entropy, PacketCrypt};

use crate::aes128::{Aes128, BLOCK_SIZE, KEY_SIZE};
use crate::crypto_key::Dh;
use crate::prng::Prng;
use crate::rsa::{RsaPrivate, RsaPublic};

/// The largest data size of one wire frame. PDB: `PacketCrypt::_MaxSize`.
pub const MAX_SIZE: usize = 4000;

/// The `PacketCrypt::ErrCode` values that `contract::CryptError` does not name.
pub mod err_code {
    use contract::CryptError;

    /// PDB: `PacketCrypt::NO_RESULT`.
    pub const NO_RESULT: CryptError = CryptError { code: 2 };
    /// PDB: `PacketCrypt::NOT_INITIALIZED`.
    pub const NOT_INITIALIZED: CryptError = CryptError { code: 3 };
    /// PDB: `PacketCrypt::ALREADY_INITIALIZED`.
    pub const ALREADY_INITIALIZED: CryptError = CryptError { code: 4 };
    /// PDB: `PacketCrypt::FAILED_SETUP_CRYPTO`.
    pub const FAILED_SETUP_CRYPTO: CryptError = CryptError { code: 6 };
    /// PDB: `PacketCrypt::FAILED_NOT_COMPLETE_PACKET`.
    pub const FAILED_NOT_COMPLETE_PACKET: CryptError = CryptError { code: 10 };
    /// PDB: `PacketCrypt::FAILED_KEYGEN`.
    pub const FAILED_KEYGEN: CryptError = CryptError { code: 11 };
    /// PDB: `PacketCrypt::ALREADY_CHANGE_KEY`.
    pub const ALREADY_CHANGE_KEY: CryptError = CryptError { code: 14 };
    /// PDB: `PacketCrypt::FAILED_SET_EXT_COMP_FUNC`.
    pub const FAILED_SET_EXT_COMP_FUNC: CryptError = CryptError { code: 15 };
    /// PDB: `PacketCrypt::FAILED_COMP`.
    pub const FAILED_COMP: CryptError = CryptError { code: 16 };
}

/// The 4-bit code of an `enc` header. PDB: `PacketCrypt::Code`.
pub mod code {
    /// PDB: `PacketCrypt::INITIAL_KEY`. RSA with the key of the server.
    pub const INITIAL_KEY: u16 = 4;
    /// PDB: `PacketCrypt::CLI_HANDSHAKE_KEY`. RSA with the key of the client.
    pub const CLI_HANDSHAKE_KEY: u16 = 5;
    /// PDB: `PacketCrypt::SESSION_KEY_1`.
    pub const SESSION_KEY_1: u16 = 8;
    /// PDB: `PacketCrypt::SESSION_KEY_2`.
    pub const SESSION_KEY_2: u16 = 9;
    /// PDB: `PacketCrypt::SESSION_KEY_1_AND_3RD_PARTY`.
    pub const SESSION_KEY_1_AND_3RD_PARTY: u16 = 10;
    /// PDB: `PacketCrypt::SESSION_KEY_2_AND_3RD_PARTY`.
    pub const SESSION_KEY_2_AND_3RD_PARTY: u16 = 11;
    /// PDB: `PacketCrypt::BROADCAST_LOCAL_KEY`.
    pub const BROADCAST_LOCAL_KEY: u16 = 12;
    /// PDB: `PacketCrypt::BROADCAST_LOCAL_KEY_COMPRESS`.
    pub const BROADCAST_LOCAL_KEY_COMPRESS: u16 = 13;
    /// PDB: `PacketCrypt::BROADCAST_GLOBAL_KEY`.
    pub const BROADCAST_GLOBAL_KEY: u16 = 14;
}

/// PDB: `PacketCrypt::Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Type {
    /// PDB: `PacketCrypt::NO_CRYPT`. Rust: [`NoPacketCrypt`].
    NoCrypt = 0,
    /// PDB: `PacketCrypt::NO_HANDSHAKE_CRYPT`. The C++ `PacketCrypt::Create`
    /// gives `nullptr` for it. There is no class and no Rust type.
    NoHandshakeCrypt = 1,
    /// PDB: `PacketCrypt::HANDSHAKE_CRYPT`. Rust: [`HandshakePacketCrypt`].
    HandshakeCrypt = 2,
    /// PDB: `PacketCrypt::SESSION_CRYPT`. Rust: [`SessionPacketCrypt`].
    SessionCrypt = 3,
    /// PDB: `PacketCrypt::BROADCAST_CRYPT`. Rust: `BroadcastPacketCrypt`.
    BroadcastCrypt = 4,
}

/// PDB: `PacketCrypt::Param`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Param {
    /// PDB: `PacketCrypt::PARAM_NONE`.
    None = 0,
    /// PDB: `PacketCrypt::PARAM_HANDSHAKE_FAIL`.
    HandshakeFail = 1,
    /// PDB: `PacketCrypt::PARAM_BROADCAST_LOCAL`.
    BroadcastLocal = 2,
    /// PDB: `PacketCrypt::PARAM_BROADCAST_GLOBAL`.
    BroadcastGlobal = 3,
    /// PDB: `PacketCrypt::PARAM_BROADCAST_LOCAL_COMPRESS`.
    BroadcastLocalCompress = 4,
}

// LIFT: helper. The C++ code reads the header with a pointer cast in each function.
/// Reads the `u16` header of a wire frame.
pub(crate) fn read_header(head: &[u8]) -> Option<u16> {
    head.first_chunk::<2>().map(|h| u16::from_le_bytes(*h))
}

// LIFT: helper. The C++ code writes the header with a pointer cast in each function.
/// Makes an `enc` header.
pub(crate) fn enc_header(code: u16, enc_size: usize) -> [u8; 2] {
    // The mask keeps the value in 12 bits.
    let quads = u16::try_from((enc_size >> 2) & 0xFFF).unwrap_or(0);
    ((code << 12) | quads).to_le_bytes()
}

// LIFT: helper. Inlined in `ClientPacketBufferHandler::ToPacket` (LobbyGate 0x219A0).
/// Gives the frame size of an `enc` header: 2 + 4 * (12-bit size).
///
/// The C++ handler accepts each size up to 16380 here and fails later. This
/// function refuses a data size above [`MAX_SIZE`] at once. A client never
/// sends more, because its `Encrypt` has the same limit.
pub(crate) fn enc_frame_len(header: u16) -> Result<usize, CryptError> {
    let enc_size = 4 * usize::from(header & 0xFFF);
    if enc_size > MAX_SIZE {
        return Err(CryptError::TOO_LARGE_PACKET);
    }
    Ok(enc_size + 2)
}

// LIFT: helper. Inlined in `ClientPacketBufferHandler::ToPacket` (LobbyGate 0x219A0).
/// Gives the plain frame `[cmd][body]` of the packet `[size][cmd][body]` at the start of `data`.
///
/// // BUG(fixed): 0x219A0 accepts a packet size of 2 or 3. Such a packet has
/// // no complete command id, and the dispatcher reads 2 bytes after it. Fix:
/// // a size below 4 gives `INVALID_PARAM`. Client sees: same (the session
/// // closes; a correct client always sends a command id).
pub(crate) fn packet_to_plain(data: &[u8]) -> Result<&[u8], CryptError> {
    let size = usize::from(read_header(data).ok_or(CryptError::INVALID_PARAM)?);
    if size < 4 {
        return Err(CryptError::INVALID_PARAM);
    }
    data.get(2..size).ok_or(CryptError::INVALID_PARAM)
}

// LIFT: helper. The C++ senders build the packet in place before `Encrypt`.
/// Gives the `size` field for a plain frame.
pub(crate) fn packet_size_field(plain: &[u8]) -> Result<[u8; 2], CryptError> {
    if plain.len() < 2 {
        return Err(CryptError::INVALID_PARAM);
    }
    let size = u16::try_from(plain.len() + 2).map_err(|_| CryptError::TOO_LARGE_PACKET)?;
    Ok(size.to_le_bytes())
}

/// The wire format with no crypt: `[plain header][packet]`.
///
/// PDB: `NoPacketCrypt`. A client link never accepts this format
/// (`ClientPacketBufferHandler::ToPacket` refuses code 0).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPacketCrypt;

impl PacketCrypt for NoPacketCrypt {
    fn name(&self) -> &'static str {
        "NO_CRYPT"
    }

    /// PDB: `NoPacketCrypt::Decrypt` (0x4cf30), the size part.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(header) = read_header(head) else {
            return Ok(None);
        };
        if header & 0xC000 != 0 {
            return Err(CryptError::INVALID_CODE);
        }
        let size = usize::from(header & 0x3FFF);
        if size > MAX_SIZE {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        Ok(Some(size + 2))
    }

    /// PDB: `NoPacketCrypt::Decrypt` (0x4cf30).
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let header = read_header(wire).ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        if header & 0xC000 != 0 {
            return Err(CryptError::INVALID_CODE);
        }
        let data = wire
            .get(2..2 + usize::from(header & 0x3FFF))
            .ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        packet_to_plain(data)
    }

    /// PDB: `NoPacketCrypt::Encrypt` (0x4cef0).
    ///
    /// // BUG(fixed): 0x4cef0 compares the buffer size with `_MaxSize`, not
    /// // the packet size. Fix: compare the packet size. Client sees: same.
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let size_field = packet_size_field(plain)?;
        let size = plain.len() + 2;
        if size > MAX_SIZE {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        out.extend_from_slice(&(u16::from_le_bytes(size_field) & 0x3FFF).to_le_bytes());
        out.extend_from_slice(&size_field);
        out.extend_from_slice(plain);
        Ok(())
    }
}

/// The result of `HandshakePacketCrypt::generate_key`.
// LIFT: type. The C++ function has two out buffers (`key1`, `key2`).
#[derive(Clone)]
pub struct HandshakeKeys {
    /// The AES key of the session. PDB: `key1`.
    pub session_key: [u8; KEY_SIZE],
    reply: [u8; 32],
    reply_size: usize,
}

impl HandshakeKeys {
    /// The reply parameter for the client: the Diffie-Hellman value of the server. PDB: `key2`.
    pub fn reply_param(&self) -> &[u8] {
        self.reply.get(..self.reply_size).unwrap_or(&self.reply)
    }
}

impl core::fmt::Debug for HandshakeKeys {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The session key stays out of the logs.
        f.debug_struct("HandshakeKeys")
            .field("reply_size", &self.reply_size)
            .finish_non_exhaustive()
    }
}

impl Drop for HandshakeKeys {
    fn drop(&mut self) {
        self.session_key = core::hint::black_box([0; KEY_SIZE]);
    }
}

/// The largest packet that RSA can put in [`MAX_SIZE`] bytes (31 blocks of 94 bytes).
const HANDSHAKE_MAX_PACKET: usize = 31 * 94;

/// The wire format of the handshake: RSA with OAEP.
///
/// PDB: `HandshakePacketCrypt` (`_param`, `_keyExchanged`, `_key`, `_keySize`,
/// `_rsaPublic`, `_rsaPrivate`, `_dh`).
///
/// | Direction | Key | Code |
/// | --- | --- | --- |
/// | Client to server (hello) | Server key, 1024 bits | 4 |
/// | Server to client (reply) | Client key from the hello, 512 bits | 5 |
/// | Server to client (fail) | Server key, private part | 4 |
///
/// The C++ class has the server key as a static table. The Rust type gets
/// the key from the host as `Arc<RsaPrivate>` (see `handshake::HandshakeServer`).
pub struct HandshakePacketCrypt {
    param: Param,
    key_exchanged: bool,
    /// The Diffie-Hellman value of the server. PDB: `_key`.
    key: [u8; 32],
    key_size: usize,
    rsa_public: Option<RsaPublic>,
    rsa_private: Arc<RsaPrivate>,
    dh: Option<Dh>,
    // LIFT: member. The C++ code uses the process-wide Prng of BloodCrypto.
    prng: Prng,
}

impl core::fmt::Debug for HandshakePacketCrypt {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The keys stay out of the logs.
        f.debug_struct("HandshakePacketCrypt")
            .field("param", &self.param)
            .field("key_exchanged", &self.key_exchanged)
            .finish_non_exhaustive()
    }
}

impl HandshakePacketCrypt {
    /// Makes a handshake crypt with the key of the server.
    ///
    /// PDB: `HandshakePacketCrypt::HandshakePacketCrypt` (0x4cf70).
    pub fn new(server_key: Arc<RsaPrivate>, entropy: &mut dyn Entropy) -> Result<Self, CryptError> {
        Ok(Self {
            param: Param::None,
            key_exchanged: false,
            key: [0; 32],
            key_size: 0,
            rsa_public: None,
            rsa_private: server_key,
            dh: None,
            prng: Prng::from_entropy(entropy).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?,
        })
    }

    // LIFT: test hook. The known-answer tests must give the exact Prng state of the C++ run.
    /// Replaces the random generator.
    #[doc(hidden)]
    pub fn set_prng(&mut self, prng: Prng) {
        self.prng = prng;
    }

    /// Selects the key for `encrypt`. Only `None` and `HandshakeFail` are valid.
    ///
    /// PDB: `HandshakePacketCrypt::SetEncryptParam` (0x4d0f0).
    pub fn set_encrypt_param(&mut self, param: Param) -> Result<(), CryptError> {
        if !matches!(param, Param::None | Param::HandshakeFail) {
            return Err(CryptError::INVALID_PARAM);
        }
        self.param = param;
        Ok(())
    }

    /// Reads the handshake parameter of the client: `[len: i32][RSA modulus]`, then the
    /// Diffie-Hellman data `[len][g][len][p][len][y]`.
    ///
    /// PDB: `HandshakePacketCrypt::SetKey` (0x4d110).
    pub fn set_key(&mut self, key: &[u8]) -> Result<(), CryptError> {
        let Some(len) = key.first_chunk::<4>() else {
            return Err(CryptError::INVALID_PARAM);
        };
        if self.key_size > 0 {
            return Err(err_code::ALREADY_INITIALIZED);
        }
        // A negative length gives a size below 4 in the C++ code. The split then fails too.
        let rsa_size = i64::from(i32::from_le_bytes(*len)) + 4;
        let rsa_size = usize::try_from(rsa_size).map_err(|_| CryptError::INVALID_PARAM)?;
        let Some((rsa_blob, dh_data)) = key.split_at_checked(rsa_size) else {
            return Err(CryptError::INVALID_PARAM);
        };
        let dh = Dh::setup(128).ok_or(err_code::FAILED_SETUP_CRYPTO)?;
        let rsa = RsaPublic::setup(rsa_blob, 512).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?;
        let dh = self.dh.insert(dh);
        self.rsa_public = Some(rsa);
        self.key_exchanged = true;
        match dh.process(dh_data, &mut self.key, &mut self.prng) {
            Ok(size) => {
                self.key_size = size;
                Ok(())
            }
            Err(_) => Err(err_code::FAILED_KEYGEN),
        }
    }

    /// Gives the session key (16 bytes) and the reply parameter (the Diffie-Hellman value of
    /// the server).
    ///
    /// PDB: `HandshakePacketCrypt::GenerateKey` (0x4d2e0).
    pub fn generate_key(&mut self) -> Result<HandshakeKeys, CryptError> {
        if self.key_size == 0 {
            return Err(err_code::NOT_INITIALIZED);
        }
        let mut session_key = [0u8; KEY_SIZE];
        let dh = self.dh.as_ref().ok_or(err_code::FAILED_KEYGEN)?;
        dh.get_key(&mut session_key).ok_or(err_code::FAILED_KEYGEN)?;
        let keys = HandshakeKeys {
            session_key,
            reply: self.key,
            reply_size: self.key_size.min(32),
        };
        self.clear_key();
        self.dh = None;
        Ok(keys)
    }

    /// PDB: `HandshakePacketCrypt::clearKey`.
    fn clear_key(&mut self) {
        self.key = core::hint::black_box([0; 32]);
        self.key_size = 0;
    }
}

impl PacketCrypt for HandshakePacketCrypt {
    fn name(&self) -> &'static str {
        "HANDSHAKE_CRYPT"
    }

    /// PDB: `ClientPacketBufferHandler::ToPacket` (LobbyGate 0x219A0) and the code test of
    /// `HandshakePacketCrypt::Decrypt` (0x4d570).
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(header) = read_header(head) else {
            return Ok(None);
        };
        if header >> 12 != code::INITIAL_KEY {
            return Err(CryptError::INVALID_CODE);
        }
        enc_frame_len(header).map(Some)
    }

    /// PDB: `HandshakePacketCrypt::Decrypt` (0x4d570).
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        if self.key_size > 0 {
            return Err(err_code::ALREADY_INITIALIZED);
        }
        let header = read_header(wire).ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        let enc_size = 4 * usize::from(header & 0xFFF);
        let data = wire
            .get_mut(2..2 + enc_size)
            .ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        if header >> 12 != code::INITIAL_KEY {
            return Err(CryptError::INVALID_CODE);
        }
        let size = self
            .rsa_private
            .decrypt_in_place(data)
            .map_err(|_| CryptError::DECRYPT)?;
        packet_to_plain(data.get(..size).ok_or(CryptError::DECRYPT)?)
    }

    /// PDB: `HandshakePacketCrypt::Encrypt` (0x4d440).
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        if self.param != Param::HandshakeFail && !self.key_exchanged {
            return Err(err_code::NOT_INITIALIZED);
        }
        let size_field = packet_size_field(plain)?;
        let size = plain.len() + 2;
        let enc_size = match self.param {
            Param::None => self
                .rsa_public
                .as_ref()
                .ok_or(err_code::NOT_INITIALIZED)?
                .enc_size(size),
            Param::HandshakeFail => self.rsa_private.enc_size(size),
            _ => return Err(CryptError::INVALID_PARAM),
        };
        if enc_size > MAX_SIZE || size > HANDSHAKE_MAX_PACKET {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        // The packet goes on the stack. RSA cannot work in place when it makes the data longer.
        let mut packet = [0u8; HANDSHAKE_MAX_PACKET];
        let (head, body) = packet.split_at_mut(2);
        head.copy_from_slice(&size_field);
        body.get_mut(..plain.len())
            .ok_or(CryptError::TOO_LARGE_PACKET)?
            .copy_from_slice(plain);
        let packet = packet.get(..size).ok_or(CryptError::TOO_LARGE_PACKET)?;

        let start = out.len();
        out.resize(start + 2 + enc_size, 0);
        let result = (|| {
            let (header, data) = out.get_mut(start..)?.split_at_mut_checked(2)?;
            let (code, written) = match self.param {
                Param::None => (
                    code::CLI_HANDSHAKE_KEY,
                    self.rsa_public
                        .as_ref()?
                        .encrypt(packet, data, &mut self.prng)
                        .ok()?,
                ),
                _ => (
                    code::INITIAL_KEY,
                    self.rsa_private.encrypt(packet, data, &mut self.prng).ok()?,
                ),
            };
            header.copy_from_slice(&enc_header(code, written));
            Some(written)
        })();
        match result {
            Some(written) => {
                out.truncate(start + 2 + written);
                Ok(())
            }
            None => {
                out.truncate(start);
                Err(CryptError::ENCRYPT)
            }
        }
    }
}

/// The wire format of a session after the handshake: AES-128, each block alone (ECB).
///
/// PDB: `SessionPacketCrypt` (`_crypto[2]`, `_keyChanged`, `_encIndex`, `_decIndex`).
///
/// The type has two key slots. `generate_key` puts a new key in the free
/// slot. The next `encrypt` is the last one with the old key. `decrypt`
/// follows when the code of the peer changes. No server in the lift calls
/// `generate_key`.
#[derive(Debug, Default)]
pub struct SessionPacketCrypt {
    crypto: [Option<Aes128>; 2],
    key_changed: bool,
    /// `None` is the C++ value -1.
    enc_index: Option<usize>,
    dec_index: Option<usize>,
}

impl SessionPacketCrypt {
    /// Makes a session crypt with no key. PDB: `PacketCrypt::Create` (0x4cd60), `SESSION_CRYPT`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a session crypt with the key in slot 0.
    // LIFT: helper. `Create` + `SetKey` in one call, as in `Session::SetHandshakeParameter` (LobbyGate 0x19530).
    pub fn with_key(key: &[u8]) -> Result<Self, CryptError> {
        let mut crypt = Self::new();
        crypt.set_key(key)?;
        Ok(crypt)
    }

    /// Puts the first key in slot 0. The key has 16 bytes or more. The first 16 count.
    ///
    /// PDB: `SessionPacketCrypt::SetKey` (0x4d770).
    pub fn set_key(&mut self, key: &[u8]) -> Result<(), CryptError> {
        if self.enc_index.is_some() && self.dec_index.is_some() {
            return Err(err_code::ALREADY_INITIALIZED);
        }
        let aes = Aes128::setup(key).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?;
        if let Some(slot) = self.crypto.first_mut() {
            *slot = Some(aes);
        }
        self.enc_index = Some(0);
        self.dec_index = Some(0);
        Ok(())
    }

    /// Makes a new random key and puts it in the free slot. Gives the key for the peer.
    ///
    /// PDB: `SessionPacketCrypt::GenerateKey` (0x4d7d0).
    pub fn generate_key(&mut self, entropy: &mut dyn Entropy) -> Result<[u8; KEY_SIZE], CryptError> {
        let (Some(enc), Some(dec)) = (self.enc_index, self.dec_index) else {
            return Err(err_code::NOT_INITIALIZED);
        };
        if self.key_changed || enc != dec {
            return Err(err_code::ALREADY_CHANGE_KEY);
        }
        let mut key = [0u8; KEY_SIZE];
        entropy.fill(&mut key);
        let aes = Aes128::setup(&key).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?;
        if let Some(slot) = self.crypto.get_mut((enc + 1) % 2) {
            *slot = Some(aes);
        }
        self.key_changed = true;
        Ok(key)
    }

    // LIFT: helper. The C++ code reads `_crypto[index]` directly.
    fn slot(&self, index: usize) -> Option<&Aes128> {
        self.crypto.get(index)?.as_ref()
    }
}

impl PacketCrypt for SessionPacketCrypt {
    fn name(&self) -> &'static str {
        "SESSION_CRYPT"
    }

    /// PDB: `ClientPacketBufferHandler::ToPacket` (LobbyGate 0x219A0): the code must be 8 to 11.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(header) = read_header(head) else {
            return Ok(None);
        };
        if !(code::SESSION_KEY_1..=code::SESSION_KEY_2_AND_3RD_PARTY).contains(&(header >> 12)) {
            return Err(CryptError::INVALID_CODE);
        }
        enc_frame_len(header).map(Some)
    }

    /// PDB: `SessionPacketCrypt::Decrypt` (0x4da60).
    ///
    /// // BUG(fixed): 0x4da60 reads `*outSize` after its null test and writes
    /// // `*with3rdParty` before its null test. Fix: no pointers. Client sees: same.
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let Some(mut dec) = self.dec_index else {
            return Err(err_code::NOT_INITIALIZED);
        };
        let header = read_header(wire).ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        let enc_size = 4 * usize::from(header & 0xFFF);
        let data = wire
            .get_mut(2..2 + enc_size)
            .ok_or(err_code::FAILED_NOT_COMPLETE_PACKET)?;
        let expected = code::SESSION_KEY_1 + u16::from(dec != 0);
        // ❓ The 3rd-party flag has no user: `Session::_security3rd` is always null in the lift.
        let code = match header >> 12 {
            code::SESSION_KEY_1_AND_3RD_PARTY => code::SESSION_KEY_1,
            code::SESSION_KEY_2_AND_3RD_PARTY => code::SESSION_KEY_2,
            other => other,
        };
        if self.enc_index == Some(dec) {
            if expected != code {
                return Err(CryptError::INVALID_CODE);
            }
        } else if expected != code {
            // PARITY: each other code moves to the new key. The peer changed its key.
            if let Some(slot) = self.crypto.get_mut(dec) {
                *slot = None;
            }
            dec = self.enc_index.ok_or(err_code::NOT_INITIALIZED)?;
            self.dec_index = Some(dec);
        }
        let aes = self.slot(dec).ok_or(CryptError::DECRYPT)?;
        aes.decrypt_in_place(data).map_err(|_| CryptError::DECRYPT)?;
        packet_to_plain(data)
    }

    /// PDB: `SessionPacketCrypt::Encrypt` (0x4d940). The 3rd-party flag is always false.
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let Some(enc) = self.enc_index else {
            return Err(err_code::NOT_INITIALIZED);
        };
        let size_field = packet_size_field(plain)?;
        let enc_size = Aes128::enc_size(plain.len() + 2);
        if enc_size > MAX_SIZE {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        let aes = self.slot(enc).ok_or(CryptError::ENCRYPT)?;
        let start = out.len();
        aes_frame(
            aes,
            code::SESSION_KEY_1 + u16::from(enc != 0),
            &[&size_field, plain],
            enc_size,
            out,
        )
        .inspect_err(|_| {
            out.truncate(start);
        })?;
        if self.key_changed {
            self.key_changed = false;
            self.enc_index = Some((enc + 1) % 2);
        }
        Ok(())
    }
}

// LIFT: helper. The tail of `SessionPacketCrypt::Encrypt` (0x4d940) and `BroadcastPacketCrypt::Encrypt` (0x4DD70).
/// Appends `[header][AES(parts, zero pad)]` to `out`. `enc_size` is `Aes128::enc_size` of the parts.
pub(crate) fn aes_frame(
    aes: &Aes128,
    code: u16,
    parts: &[&[u8]],
    enc_size: usize,
    out: &mut Vec<u8>,
) -> Result<(), CryptError> {
    debug_assert!(enc_size.is_multiple_of(BLOCK_SIZE));
    out.extend_from_slice(&enc_header(code, enc_size));
    let start = out.len();
    for part in parts {
        out.extend_from_slice(part);
    }
    out.resize(start + enc_size, 0);
    let data = out.get_mut(start..).ok_or(CryptError::ENCRYPT)?;
    aes.encrypt_in_place(data).map_err(|_| CryptError::ENCRYPT)
}
