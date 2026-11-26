//! The wire format of one session: frame split, crypt and compression.
//!
//! `net` calls a [`PacketCrypt`] for each session. `crypto` implements one
//! type for each C++ `PacketCrypt::Type` (`NO_CRYPT`, `HANDSHAKE_CRYPT`,
//! `SESSION_CRYPT`, `BROADCAST_CRYPT`, ...). The frame header layout depends
//! on the crypt mode (PDB: `PacketCrypt::Header`, `enc` and `plain`), so the
//! frame split is part of this trait and not of `net`.

use core::fmt;

/// An error from a [`PacketCrypt`]. The code is the PDB
/// `PacketCrypt::ErrCode` value (for example 13 = `FAILED_DECRYPT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CryptError {
    /// PDB: `PacketCrypt::ErrCode`.
    pub code: u8,
}

impl CryptError {
    /// PDB: `PacketCrypt::NO_RESULT`.
    pub const NO_RESULT: Self = Self { code: 2 };
    /// PDB: `PacketCrypt::NOT_INITIALIZED`.
    pub const NOT_INITIALIZED: Self = Self { code: 3 };
    /// PDB: `PacketCrypt::ALREADY_INITIALIZED`.
    pub const ALREADY_INITIALIZED: Self = Self { code: 4 };
    /// PDB: `PacketCrypt::FAILED_SETUP_CRYPTO`.
    pub const FAILED_SETUP_CRYPTO: Self = Self { code: 6 };
    /// PDB: `PacketCrypt::FAILED_NOT_COMPLETE_PACKET`.
    pub const FAILED_NOT_COMPLETE_PACKET: Self = Self { code: 10 };
    /// PDB: `PacketCrypt::FAILED_KEYGEN`.
    pub const FAILED_KEYGEN: Self = Self { code: 11 };
    /// PDB: `PacketCrypt::ALREADY_CHANGE_KEY`.
    pub const ALREADY_CHANGE_KEY: Self = Self { code: 14 };
    /// PDB: `PacketCrypt::FAILED_SET_EXT_COMP_FUNC`.
    pub const FAILED_SET_EXT_COMP_FUNC: Self = Self { code: 15 };
    /// PDB: `PacketCrypt::FAILED_COMP`.
    pub const FAILED_COMP: Self = Self { code: 16 };
    /// PDB: `PacketCrypt::INVALID_PARAM`.
    pub const INVALID_PARAM: Self = Self { code: 5 };
    /// PDB: `PacketCrypt::FAILED_TOO_LARGE_PACKET`.
    pub const TOO_LARGE_PACKET: Self = Self { code: 8 };
    /// PDB: `PacketCrypt::FAILED_INVALID_CODE`.
    pub const INVALID_CODE: Self = Self { code: 7 };
    /// PDB: `PacketCrypt::FAILED_ENCRYPT`.
    pub const ENCRYPT: Self = Self { code: 12 };
    /// PDB: `PacketCrypt::FAILED_DECRYPT`.
    pub const DECRYPT: Self = Self { code: 13 };
}

impl fmt::Display for CryptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "packet crypt error {}", self.code)
    }
}

impl core::error::Error for CryptError {}

/// PDB: `PacketBufferHandler::MinimalPacketSize` gives 2 for the trusted handler
/// (SmartCouponDaemon 0x21600) and the client handler (LobbyGate 0x219A0).
pub const MINIMAL_PACKET_SIZE: usize = 2;

/// The wire format of one session. PDB: `PacketCrypt` (virtual class).
///
/// A "plain frame" is the command id and the body: `[cmd: u16][body]`.
/// A "wire frame" is what goes on the socket: header and (maybe crypted) data.
pub trait PacketCrypt: Send {
    /// A short name for logs and tests (for example `"NO_CRYPT"`).
    fn name(&self) -> &'static str;

    /// The least count of received bytes that `net` gives to [`PacketCrypt::frame_len`].
    /// With fewer bytes the split loop waits. `net` never gives an empty buffer.
    ///
    /// PDB: `PacketBufferHandler::MinimalPacketSize`, kept in `Session::_minPacketSize`.
    /// The default is [`MINIMAL_PACKET_SIZE`]. A raw port and a text port give 0.
    // LIFT: the C++ has one `PacketBufferHandler` for each port and one `PacketCrypt` for each
    // session. The Rust trait is the two classes in one, so this function is here.
    fn minimal_packet_size(&self) -> usize {
        MINIMAL_PACKET_SIZE
    }

    /// Gives the length of the next wire frame from the first bytes of the
    /// receive buffer.
    ///
    /// - `Ok(None)`: not enough bytes for the header yet.
    /// - `Ok(Some(n))`: the frame has `n` bytes (header included).
    /// - `Err(_)`: the header is invalid. `net` closes the session.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError>;

    /// Decrypts one complete wire frame. Returns the plain frame.
    ///
    /// A cipher that keeps the size decrypts in place and returns a slice of
    /// `wire` (zero-copy). A mode with compression writes into `scratch` and
    /// returns a slice of it. PDB: `PacketCrypt::Decrypt`.
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError>;

    /// Encrypts one plain frame and appends the wire frame to `out`.
    /// PDB: `PacketCrypt::Encrypt`.
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError>;
}
