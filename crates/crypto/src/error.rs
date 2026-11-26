//! The error type of the primitives.
//!
//! The packet layer does not use this type on the wire path. It maps each
//! failure to a `contract::CryptError` code (PDB: `PacketCrypt::ErrCode`).

/// An error from a BloodCrypto primitive.
///
/// PDB: the C++ classes keep an integer in `Crypto::_error`. The doc of each
/// variant gives the C++ value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    /// A parameter is out of range. C++ `_error` 3.
    #[error("invalid parameter")]
    InvalidParam,
    /// The output buffer is too small or the input size is wrong. C++ `_error` 4.
    #[error("invalid data size")]
    InvalidSize,
    /// The key blob is invalid. C++ `_error` 5.
    #[error("invalid key")]
    InvalidKey,
    /// The encoder refused the key size. C++ `_error` 6.
    #[error("encoder setup failed")]
    EncoderSetup,
    /// The data did not decode. C++ `_error` 17.
    #[error("decode failed")]
    Decode,
    /// The key exchange data is invalid.
    #[error("key exchange failed")]
    KeyExchange,
}
