//! The LobbyGate exe. PDB: `LobbyGate::Main`.
//!
//! The binary loads `lobbygate.toml`, makes the core config and runs the core
//! `core_lobbygate::LobbyGate` on `runtime` and `net`.
//!
//! | Socket | Id | First crypt | C++ source |
//! | --- | --- | --- | --- |
//! | `client-port` | `CLIENT_LISTENER` | handshake (RSA with the server key) | `ClientPacketBufferHandler`, port 1 |
//! | `lobby-daemon-port` | `LOBBY_D_LINK` | trusted | `TrustedPacketBufferHandler`, port 2 |
//!
//! `client_dialect` sets the client wire of `client-port`: `kr167` (default) or `r2019`.
//!
//! `internal-port` is not a socket: the C++ opens no listen socket for it. The value goes to LobbyD in the hello.
//!
//! C++ source: `LobbyGate::initialize` (LobbyGate 0x12e70) and `LobbyGate::initNetwork` (0x13220),
//! `src/Server/LobbyGate/LobbyGate.cpp`.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use core_lobbygate::{CLIENT_LISTENER, ClientListener, Config, LOBBY_D_LINK, LobbyGateConfig, StoreRunner};
use crypto::broadcast_packet_crypt::BroadcastPacketCrypt;
use crypto::handshake::HandshakeServer;
use host_headless::config::lobbygate::LobbyGateSection;
use host_headless::config::{bad, short};
use host_headless::exe::LobbyGate;
use host_headless::{Error, ExeConfig, FileStore, StackLauncher, crypt};
use net::IdleConfig;
use runtime::OsEntropy;

type Core = core_lobbygate::LobbyGate;

/// Reads the certification file. PDB: `LobbyGate::initialize` (0x12e70), the `fopen_s` and `fread` part.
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

/// PDB: the arguments of `Network::SetMaxIdleTime(1, ..)`. `None` = `max-idle-time-enable` is off.
// BUG(fixed): 0x134d9 and 0x13500 read `_maxIdleTime` (int) as a word. A value above
// 65535 wraps. Fix: a value out of range is a config error. Client sees: same.
fn idle(d: &LobbyGateSection) -> Result<Option<IdleConfig>, Error> {
    if !d.max_idle_time_enable {
        return Ok(None);
    }
    let max_idle_time = u16::try_from(d.max_idle_time).map_err(|_| bad("max-idle-time", d.max_idle_time))?;
    Ok(Some(IdleConfig {
        max_idle_time: u32::from(max_idle_time),
        disconnect: d.disconnect_after_idle_time,
    }))
}

/// Makes the core config from the `[daemon]` section.
fn make_config(file: &ExeConfig<LobbyGateSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    let handshake = read_cert(&d.cert_file)?;
    // A bad idle value stops the start here, also with `--check`.
    idle(d)?;
    let (_crypt, key) = BroadcastPacketCrypt::initialize(&mut OsEntropy::new()).map_err(|error| {
        tracing::error!(?error, "[lobbygate], cannot make the broadcast key");
        Error::Unsupported("broadcast crypt")
    })?;
    Ok(Config {
        client_listener: ClientListener {
            listener: CLIENT_LISTENER,
            dialect: d.client_dialect.id(),
        },
        lobby_d_link: LOBBY_D_LINK,
        lobby_gate: LobbyGateConfig {
            predefined_world_id: short("predefined-world-id", d.predefined_world_id)?,
            // PARITY: `LobbyD::hello` sends the port as a C++ `short`. A port above 32767 wraps.
            internal_port: u16::try_from(d.internal_port)
                .map_err(|_| bad("internal-port", d.internal_port))?
                .cast_signed(),
            client_close_timeout: d.close_timeout,
            cooldown_complete_delay: d.cooldown_complete_delay,
        },
        handshake: Arc::new(handshake),
        broadcast_key: Arc::from(key.as_slice()),
    })
}

/// Makes the stack launcher: the file store, the crypt of each socket and the idle limit.
///
/// The core config has the handshake only as `dyn Handshake`, thus this function reads the
/// certification file again for the first crypt of the client port.
fn launcher(
    file: &ExeConfig<LobbyGateSection>,
    _: &Config,
) -> Result<StackLauncher<Core, StoreRunner<FileStore>>, Error> {
    let handshake = read_cert(&file.daemon.cert_file)?;
    let config_path = file.daemon.config_path.clone();
    let idle = idle(&file.daemon)?;
    Ok(
        StackLauncher::<Core, _>::new(move |_| StoreRunner(FileStore::new(&config_path)))
            .listener_crypt(CLIENT_LISTENER, crypt::handshake("lobbygate", handshake))
            .link_crypt(LOBBY_D_LINK, crypt::trusted())
            // PDB: `Network::SetMaxIdleTime(1, ..)` in `LobbyGate::initNetwork`: the client port only.
            .tune(move |_, nc| {
                for l in &mut nc.listeners {
                    if l.id == CLIENT_LISTENER {
                        l.idle = idle;
                    }
                }
            }),
    )
}

fn main() -> ExitCode {
    host_headless::run::<LobbyGate, _>(make_config, launcher)
}
