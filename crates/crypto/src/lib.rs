//! Packet crypt and key exchange: the `contract::PacketCrypt` types and the BloodCrypto primitives of the C++ lift.
//!
//! See `docs/style/crypto.md` for the design and the call that a core makes.
#![deny(unsafe_op_in_unsafe_fn)]
// `unsafe` is allowed in this crate only. Each `unsafe` block has a `// SAFETY:` comment.

pub mod aes128;
pub mod big_integer;
pub mod ctr;
pub mod error;
pub mod mgf;
pub mod prng;
pub mod ripemd128;
pub mod ripemd160;

pub use error::CryptoError;
