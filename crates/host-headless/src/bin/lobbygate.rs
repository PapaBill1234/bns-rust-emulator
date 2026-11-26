//! The LobbyGate exe. PDB: `LobbyGate::Main`.
//!
//! The binary loads `lobbygate.toml`, makes the core config and runs the core
//! `core_lobbygate::LobbyGate` on `runtime` and `net`.
//!
//! | Socket | Id | First crypt | C++ source |
//! | --- | --- | --- | --- |
//! | `client-port` | `CLIENT_LISTENER` | handshake (RSA with the server key) | `ClientPacketBufferHandler`, port 1 |
//! | `lobby-daemon-port` | `LOBBY_D_LINK` | trusted | `TrustedPacketBufferHandler`, port 2 |
//! | `internal-port` | `INTERNAL_LISTENER` | trusted | none: see the `// ❓` below |
//!
//! C++ source: `LobbyGate::init` (LobbyGate 0x12d90, `src/Server/LobbyGate/LobbyGate.cpp`).
#![forbid(unsafe_code)]

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};

use contract::{CryptError, Entropy, PacketCrypt};
use core_lobbygate::{
    CLIENT_LISTENER, CONTENTS_RULE_CONFIG_FILENAME, Config, INTERNAL_LISTENER, LOBBY_D_LINK, LobbyGateConfig,
    Store, StoreRunner,
};
use crypto::broadcast_packet_crypt::BroadcastPacketCrypt;
use crypto::handshake::HandshakeServer;
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::lobbygate::LobbyGateSection;
use host_headless::exe::LobbyGate;
use host_headless::{Error, LaunchPlan, Launcher, StackError, StackLauncher};
use net::{CryptFactory, IdleConfig};

type Core = core_lobbygate::LobbyGate;

/// The values that the launcher needs from the config file.
#[derive(Debug)]
struct Late {
    /// The handshake key of the client port.
    handshake: HandshakeServer,
    /// PDB: `Daemon::confDir`. The directory of the contents rule file.
    config_path: PathBuf,
    /// PDB: the arguments of `Network::SetMaxIdleTime(1, ..)`. `None` = `max-idle-time-enable` is off.
    idle: Option<IdleConfig>,
}

// LIFT: move to `runtime::entropy::OsEntropy` (make that type `pub`). The host has no
// other random source: `getrandom` is a dependency of `runtime` only. This stand-in
// takes its bytes from the `RandomState` keys of `std` (SipHash with keys from the system).
/// The random source of the host thread.
#[derive(Clone, Copy, Debug)]
struct HostEntropy;

impl Entropy for HostEntropy {
    fn fill(&mut self, dst: &mut [u8]) {
        for chunk in dst.chunks_mut(8) {
            let word = RandomState::new().build_hasher().finish().to_le_bytes();
            for (d, s) in chunk.iter_mut().zip(word) {
                *d = s;
            }
        }
    }
}

// LIFT: no PDB name. The crypt factory of `net` cannot fail, but
// `HandshakeServer::initial_crypt` can. This crypt makes `net` close the session at its first byte.
/// A crypt that refuses each frame.
#[derive(Clone, Copy, Debug)]
struct RefuseCrypt;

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

/// The files of LobbyGate on the file system.
#[derive(Clone, Debug)]
struct FileStore {
    /// PDB: `Daemon::confDir`.
    config_path: PathBuf,
}

impl Store for FileStore {
    /// PDB: `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220): `PathCombineW(confDir, CONTENTS_RULE_CONFIG_FILENAME)`.
    fn read_contents_rule_config(&mut self) -> Option<String> {
        let path = self.config_path.join(CONTENTS_RULE_CONFIG_FILENAME);
        match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::error!(path = %path.display(), %error, "[lobbygate], cannot read the contents rule config");
                None
            }
        }
    }
}

/// The crypt of a daemon link. PDB: `TrustedPacketBufferHandler`.
fn trusted() -> CryptFactory {
    Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>)
}

/// The first crypt of a client session. PDB: `PacketCrypt::Create` with `HANDSHAKE_CRYPT`.
fn client(handshake: HandshakeServer) -> CryptFactory {
    Arc::new(move || match handshake.initial_crypt(&mut HostEntropy) {
        Ok(crypt) => crypt as Box<dyn PacketCrypt>,
        Err(error) => {
            tracing::error!(?error, "[lobbygate], cannot make the handshake crypt");
            Box::new(RefuseCrypt)
        }
    })
}

/// Changes a C++ `CFG_INT` value to the C++ `short` that the core uses.
fn short(key: &'static str, value: i32) -> Result<i16, Error> {
    i16::try_from(value).map_err(|_| Error::ConfigValue {
        key,
        value: i64::from(value),
    })
}

/// Reads the certification file. PDB: `LobbyGate::init` (0x12d90), the `fopen_s` and `fread` part.
///
/// The C++ reads at most 1000 bytes. It stops with `Cannot execute (%d)` if the file gives no byte.
// LIFT: the C++ drops the bytes; its handshake key is the static table `s_handshakePrivateKey`.
// The Rust source has no key, thus the certification file is the key blob of
// `HandshakeServer::new`. ❓ Move to a config key of its own if the lead wants two files.
fn read_cert(cert_file: &str) -> Result<HandshakeServer, Error> {
    let err = if cert_file.is_empty() {
        2
    } else {
        match std::fs::read(Path::new(cert_file)) {
            Ok(blob) if !blob.is_empty() => match HandshakeServer::new(&blob) {
                Ok(server) => return Ok(server),
                Err(error) => {
                    tracing::error!(
                        ?error,
                        "[lobbygate], the certification file is not a handshake key"
                    );
                    4 // LIFT: not a C++ code. The C++ has the codes 2 and 3 only.
                }
            },
            _ => 3,
        }
    };
    tracing::error!("Cannot execute ({err})");
    Err(Error::ConfigValue {
        key: "cert",
        value: i64::from(err),
    })
}

/// Makes the core config from the `[daemon]` section.
fn make_config(d: &LobbyGateSection, late: &OnceLock<Late>) -> Result<Config, Error> {
    let handshake = read_cert(&d.cert_file)?;
    // LIFT: see `HostEntropy`. One warning for the stand-in.
    tracing::warn!("[lobbygate], the host random source is a stand-in (no system CSPRNG in the host)");
    let (_crypt, key) = BroadcastPacketCrypt::initialize(&mut HostEntropy).map_err(|error| {
        tracing::error!(?error, "[lobbygate], cannot make the broadcast key");
        Error::Unsupported("broadcast crypt")
    })?;
    // BUG(fixed): 0x134d9 and 0x13500 read `_maxIdleTime` (int) as a word. A value above
    // 65535 wraps. Fix: a value out of range is a config error. Client sees: same.
    let idle = if d.max_idle_time_enable {
        Some(IdleConfig {
            max_idle_time: u32::from(u16::try_from(d.max_idle_time).map_err(|_| Error::ConfigValue {
                key: "max-idle-time",
                value: i64::from(d.max_idle_time),
            })?),
            disconnect: d.disconnect_after_idle_time,
        })
    } else {
        None
    };
    let config = Config {
        client_listener: CLIENT_LISTENER,
        lobby_d_link: LOBBY_D_LINK,
        lobby_gate: LobbyGateConfig {
            predefined_world_id: short("predefined-world-id", d.predefined_world_id)?,
            // PARITY: `LobbyD::hello` sends the port as a C++ `short`. A port above 32767 wraps.
            internal_port: u16::try_from(d.internal_port)
                .map_err(|_| Error::ConfigValue {
                    key: "internal-port",
                    value: i64::from(d.internal_port),
                })?
                .cast_signed(),
            client_close_timeout: d.close_timeout,
            cooldown_complete_delay: d.cooldown_complete_delay,
        },
        handshake: Arc::new(handshake.clone()),
        broadcast_key: Arc::from(key.as_slice()),
    };
    let _ = late.set(Late {
        handshake,
        config_path: d.config_path.clone(),
        idle,
    });
    Ok(config)
}

/// Makes the stack launcher after the config is known.
struct GateLauncher {
    late: Arc<OnceLock<Late>>,
}

impl Launcher<Core> for GateLauncher {
    type Error = StackError;

    fn launch(self, plan: LaunchPlan<Core>) -> Result<(), StackError> {
        let Some(late) = self.late.get() else {
            return Err(StackError::NoCrypt("client-port"));
        };
        let config_path = late.config_path.clone();
        let idle = late.idle;
        StackLauncher::<Core, _>::new(move |_| {
            StoreRunner(FileStore {
                config_path: config_path.clone(),
            })
        })
        .listener_crypt(CLIENT_LISTENER, client(late.handshake.clone()))
        // ❓ The C++ `LobbyGate::init` opens no listen socket for `internal-port`: the value only
        // goes to LobbyD in the hello. The plan of `host_headless::exe::LobbyGate` has this
        // listener, thus it gets the trusted crypt. The core closes each session on it.
        .listener_crypt(INTERNAL_LISTENER, trusted())
        .link_crypt(LOBBY_D_LINK, trusted())
        // PDB: `Network::SetMaxIdleTime(1, ..)` in `LobbyGate::init`: the client port only.
        .tune(move |_, nc| {
            for l in &mut nc.listeners {
                if l.id == CLIENT_LISTENER {
                    l.idle = idle;
                }
            }
        })
        .launch(plan)
    }
}

fn main() -> ExitCode {
    let late = Arc::new(OnceLock::new());
    let launcher = GateLauncher {
        late: Arc::clone(&late),
    };
    host_headless::run::<LobbyGate, Core, _>(|file| make_config(&file.daemon, &late), launcher)
}
