//! The first crypt of each socket kind. A binary gives these factories to
//! [`crate::StackLauncher`].
//!
//! | Function | C++ `PacketBufferHandler` | Used by |
//! | --- | --- | --- |
//! | [`trusted`] | `TrustedPacketBufferHandler` | Each daemon port and daemon link |
//! | [`text_stream`] | `TextStreamPacketBufferHandler` | The manage port of PostOfficeDaemon |
//! | [`raw`] | `RawPacketBufferHandler` | The NP links |
//! | [`handshake`] | `ClientPacketBufferHandler` and `PacketCrypt::Create` with `HANDSHAKE_CRYPT` | The client port of LobbyGate |

use std::sync::Arc;

use contract::{CryptError, PacketCrypt};
use crypto::handshake::HandshakeServer;
use crypto::packet_buffer_handler::{RawPacketCrypt, TextStreamPacketCrypt, TrustedPacketCrypt};
use net::CryptFactory;
use runtime::OsEntropy;

/// The crypt of a daemon port or a daemon link. PDB: `TrustedPacketBufferHandler`.
#[must_use]
pub fn trusted() -> CryptFactory {
    Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>)
}

/// The crypt of a text port. PDB: `TextStreamPacketBufferHandler`.
#[must_use]
pub fn text_stream() -> CryptFactory {
    Arc::new(|| Box::new(TextStreamPacketCrypt::default()) as Box<dyn PacketCrypt>)
}

/// The crypt of an NP link. PDB: `RawPacketBufferHandler`.
#[must_use]
pub fn raw() -> CryptFactory {
    Arc::new(|| Box::new(RawPacketCrypt) as Box<dyn PacketCrypt>)
}

/// The first crypt of a client session. PDB: `PacketCrypt::Create` with `HANDSHAKE_CRYPT`.
///
/// `short_name` is the C++ short name of the daemon, for the log line.
#[must_use]
pub fn handshake(short_name: &'static str, server: HandshakeServer) -> CryptFactory {
    // One system read for each accept: the factory has no state.
    Arc::new(move || match server.initial_crypt(&mut OsEntropy::new()) {
        Ok(crypt) => crypt as Box<dyn PacketCrypt>,
        Err(error) => {
            tracing::error!(?error, "[{short_name}], cannot make the handshake crypt");
            Box::new(RefuseCrypt)
        }
    })
}

// LIFT: no PDB name. The crypt factory of `net` cannot fail, but
// `HandshakeServer::initial_crypt` can. This crypt makes `net` close the session at its first byte.
/// A crypt that refuses each frame.
#[derive(Clone, Copy, Debug)]
pub struct RefuseCrypt;

impl PacketCrypt for RefuseCrypt {
    fn name(&self) -> &'static str {
        "REFUSE"
    }

    fn frame_len(&self, _head: &[u8]) -> Result<Option<usize>, CryptError> {
        Err(CryptError::INVALID_PARAM)
    }

    fn decrypt<'b>(
        &mut self,
        _wire: &'b mut [u8],
        _scratch: &'b mut Vec<u8>,
    ) -> Result<&'b [u8], CryptError> {
        Err(CryptError::INVALID_PARAM)
    }

    fn encrypt(&mut self, _plain: &[u8], _out: &mut Vec<u8>) -> Result<(), CryptError> {
        Err(CryptError::INVALID_PARAM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_factory_gives_its_crypt() {
        assert_eq!(trusted()().name(), TrustedPacketCrypt.name());
        assert_eq!(text_stream()().name(), TextStreamPacketCrypt::default().name());
        assert_eq!(raw()().name(), RawPacketCrypt.name());
        // PDB: `PacketBufferHandler::MinimalPacketSize` of each handler.
        assert_eq!(trusted()().minimal_packet_size(), 2);
        assert_eq!(text_stream()().minimal_packet_size(), 0);
        assert_eq!(raw()().minimal_packet_size(), 0);
    }

    #[test]
    fn refuse_crypt_refuses_each_call() {
        let mut crypt = RefuseCrypt;
        assert!(crypt.frame_len(&[0; 4]).is_err());
        assert!(crypt.decrypt(&mut [0; 4], &mut Vec::new()).is_err());
        assert!(crypt.encrypt(&[0; 4], &mut Vec::new()).is_err());
    }
}
