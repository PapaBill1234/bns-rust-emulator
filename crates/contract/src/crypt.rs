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

/// The wire format of one session. PDB: `PacketCrypt` (virtual class).
///
/// A "plain frame" is the command id and the body: `[cmd: u16][body]`.
/// A "wire frame" is what goes on the socket: header and (maybe crypted) data.
pub trait PacketCrypt: Send {
    /// A short name for logs and tests (for example `"NO_CRYPT"`).
    fn name(&self) -> &'static str;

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
