//! The packet crypt for broadcast packets: one AES key for all sessions of a server.
//!
//! C++ source: `Server/BloodLib/source/Security.cpp` (`BroadcastPacketCrypt`,
//! LobbyGate 0x4DBA0 to 0x4DF40, and `BroadcastCrypt::Initialize` 0x23000).

use contract::{CryptError, Entropy, PacketCrypt};

use crate::aes128::{Aes128, KEY_SIZE};
use crate::packet_crypt::{MAX_SIZE, Param, aes_frame, code, err_code, packet_size_field};

/// PDB: `PacketCrypt::COMPRESS_TYPE1`. zlib. The lift has a stub that always fails.
pub const COMPRESS_TYPE1: u8 = 1;
/// PDB: `PacketCrypt::COMPRESS_TYPE2`. The external function (zstd with a dictionary).
pub const COMPRESS_TYPE2: u8 = 2;

/// The size of the compress buffer. PDB: `BroadcastPacketCrypt::_buffer` (0x2800 bytes).
const BUFFER_SIZE: usize = 0x2800;

/// A compress function. It appends the compressed bytes of the first
/// argument to the second argument. `false` = failure.
///
/// PDB: `PacketCrypt::ExternalCompressFunc`. The dictionary of the C++
/// signature is state of the closure.
pub type ExternalCompressFunc = Box<dyn FnMut(&[u8], &mut Vec<u8>) -> bool + Send>;

/// The wire format of a broadcast packet. It can only encrypt.
///
/// PDB: `BroadcastPacketCrypt` (LIFT: the PDB has no field list; the names
/// are from the lift: `_crypto`, `_keySet`, `_param`, `_compressType`,
/// `_compressFunc`, `_buffer`).
pub struct BroadcastPacketCrypt {
    crypto: Option<Aes128>,
    param: Param,
    compress_type: u8,
    compress_func: Option<ExternalCompressFunc>,
    /// The compress output. It keeps its capacity between packets. PDB: `_buffer`.
    buffer: Vec<u8>,
    // LIFT: member. The C++ code has the packet in one piece in the send buffer.
    /// The compress input `[size][cmd][body]`.
    packet: Vec<u8>,
}

impl core::fmt::Debug for BroadcastPacketCrypt {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("BroadcastPacketCrypt")
            .field("param", &self.param)
            .field("compress_type", &self.compress_type)
            .field("key_set", &self.crypto.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for BroadcastPacketCrypt {
    fn default() -> Self {
        Self::new()
    }
}

impl BroadcastPacketCrypt {
    /// Makes a broadcast crypt with no key. PDB: `PacketCrypt::Create` (0x4cd60), `BROADCAST_CRYPT`.
    pub fn new() -> Self {
        Self {
            crypto: None,
            param: Param::None,
            compress_type: 0,
            compress_func: None,
            buffer: Vec::new(),
            packet: Vec::new(),
        }
    }

    /// Makes the broadcast crypt of a server and its key message.
    ///
    /// PDB: `BroadcastCrypt::Initialize` (0x23000): parameter
    /// `PARAM_BROADCAST_GLOBAL`, compress type 1.
    pub fn initialize(entropy: &mut dyn Entropy) -> Result<(Self, [u8; KEY_SIZE + 1]), CryptError> {
        let mut crypt = Self::new();
        crypt.set_encrypt_param(Param::BroadcastGlobal)?;
        let key = crypt.generate_key(entropy, Some(COMPRESS_TYPE1))?;
        Ok((crypt, key))
    }

    /// Selects the code for `encrypt`. Only the three broadcast parameters are valid.
    ///
    /// PDB: `BroadcastPacketCrypt::SetEncryptParam` (0x4DC00).
    pub fn set_encrypt_param(&mut self, param: Param) -> Result<(), CryptError> {
        if !matches!(
            param,
            Param::BroadcastLocal | Param::BroadcastGlobal | Param::BroadcastLocalCompress
        ) {
            return Err(CryptError::INVALID_PARAM);
        }
        self.param = param;
        Ok(())
    }

    /// PDB: `BroadcastPacketCrypt::SetKey` (0x4CF60, folded). It always gives `NO_RESULT`.
    pub fn set_key(&mut self, _key: &[u8]) -> Result<(), CryptError> {
        Err(err_code::NO_RESULT)
    }

    /// Makes the random key. Gives the key message for the clients: 16 key
    /// bytes, then the compress type.
    ///
    /// PDB: `BroadcastPacketCrypt::GenerateKey` (0x4DC20).
    ///
    /// // BUG(fixed): 0x4DC20 makes the key with the C function `rand()`. An
    /// // attacker can guess such a key. Fix: the bytes come from `Entropy`.
    /// // Client sees: same (16 random bytes).
    /// // BUG(fixed): 0x4DC20 reads `*size2` and `*key2` with no null test.
    /// // Fix: `compress_type` is an `Option`. Client sees: same.
    pub fn generate_key(
        &mut self,
        entropy: &mut dyn Entropy,
        compress_type: Option<u8>,
    ) -> Result<[u8; KEY_SIZE + 1], CryptError> {
        if self.crypto.is_some() {
            return Err(err_code::ALREADY_INITIALIZED);
        }
        if let Some(compress_type) = compress_type {
            self.compress_type = compress_type;
        }
        let mut message = [0u8; KEY_SIZE + 1];
        let (key, tail) = message.split_at_mut(KEY_SIZE);
        entropy.fill(key);
        self.crypto = Some(Aes128::setup(key).map_err(|_| err_code::FAILED_SETUP_CRYPTO)?);
        tail.fill(self.compress_type);
        Ok(message)
    }

    /// Sets the function for compress type 2. A second call fails.
    ///
    /// PDB: `BroadcastPacketCrypt::SetExternalCompressFunc` (0x4DF40).
    pub fn set_external_compress_func(&mut self, func: ExternalCompressFunc) -> Result<(), CryptError> {
        if self.compress_func.is_some() {
            return Err(err_code::FAILED_SET_EXT_COMP_FUNC);
        }
        self.compress_func = Some(func);
        Ok(())
    }
}

impl PacketCrypt for BroadcastPacketCrypt {
    fn name(&self) -> &'static str {
        "BROADCAST_CRYPT"
    }

    /// A server never receives a broadcast frame.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        if head.len() < 2 {
            Ok(None)
        } else {
            Err(CryptError::INVALID_CODE)
        }
    }

    /// PDB: `BroadcastPacketCrypt::Decrypt` (0x4DF30). It always gives `FAILED_INVALID_CODE`.
    fn decrypt<'b>(
        &mut self,
        _wire: &'b mut [u8],
        _scratch: &'b mut Vec<u8>,
    ) -> Result<&'b [u8], CryptError> {
        Err(CryptError::INVALID_CODE)
    }

    /// PDB: `BroadcastPacketCrypt::Encrypt` (0x4DD70).
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let Some(aes) = self.crypto.as_ref() else {
            return Err(err_code::NOT_INITIALIZED);
        };
        let size_field = packet_size_field(plain)?;
        let mut compressed = false;
        let code = match self.param {
            Param::BroadcastLocal => code::BROADCAST_LOCAL_KEY,
            Param::BroadcastGlobal => code::BROADCAST_GLOBAL_KEY,
            Param::BroadcastLocalCompress => {
                self.buffer.clear();
                let ok = match self.compress_type {
                    // PARITY: the lift has no zlib. Its stub fails, thus the packet goes out with no compression.
                    COMPRESS_TYPE1 => false,
                    COMPRESS_TYPE2 => match self.compress_func.as_mut() {
                        Some(func) => {
                            // The function gets the packet in one piece.
                            self.packet.clear();
                            self.packet.extend_from_slice(&size_field);
                            self.packet.extend_from_slice(plain);
                            func(&self.packet, &mut self.buffer) && self.buffer.len() <= BUFFER_SIZE
                        }
                        // BUG(fixed): 0x4DD70 calls a null function pointer when no function is set.
                        // Fix: the packet goes out with no compression. Client sees: same (no crash of the server).
                        None => false,
                    },
                    _ => return Err(CryptError::INVALID_PARAM),
                };
                compressed = ok && Aes128::enc_size(self.buffer.len()) <= MAX_SIZE;
                if compressed {
                    code::BROADCAST_LOCAL_KEY_COMPRESS
                } else {
                    code::BROADCAST_LOCAL_KEY
                }
            }
            _ => return Err(CryptError::INVALID_PARAM),
        };
        let start = out.len();
        let result = if compressed {
            let enc_size = Aes128::enc_size(self.buffer.len());
            aes_frame(aes, code, &[&self.buffer], enc_size, out)
        } else {
            let enc_size = Aes128::enc_size(plain.len() + 2);
            if enc_size > MAX_SIZE {
                return Err(CryptError::TOO_LARGE_PACKET);
            }
            aes_frame(aes, code, &[&size_field, plain], enc_size, out)
        };
        result.inspect_err(|_| out.truncate(start))
    }
}
