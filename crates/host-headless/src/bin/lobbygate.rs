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

use std::io;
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
use shared::bns_common_config_definition::{BNS_COMMON_CONFIG_FILE, BnsCommonConfig, load_bns_common_config};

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

/// Loads `bns.common.config.xml` from the `config-path` directory.
///
/// PDB: `BnsCommonConfig::LoadBnsCommonConfig`, the first step of `LobbyGate::initialize` (0x12e70). A fail stops
/// the start. Then `BnsCommonConfig::Dump` writes the values to the log. No LobbyGate code reads a value.
///
/// PARITY: the C++ waits 3 s (`Sleep(3000)`) before it returns false. The host does not wait.
fn load_bns_common(
    config_path: &Path,
    read: impl FnOnce(&Path) -> io::Result<String>,
) -> Result<BnsCommonConfig, Error> {
    let path = config_path.join(BNS_COMMON_CONFIG_FILE);
    let config = read(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| load_bns_common_config(&text).map_err(|e| e.to_string()))
        .map_err(|e| {
            // PDB: `DaemonConfig::Load` (0xc600) logs the file and the error.
            tracing::error!(
                "[config], cannot load config, file: {}, error: {e}",
                path.display()
            );
            // BUG: 0x12e70 the LobbyGate log text has the SmartCouponDaemon tag "[scd]".
            tracing::error!("[scd], initialize, failed to initialize bns common config");
            Error::Launch(format!("failed to initialize bns common config: {e}").into())
        })?;
    // PDB: `BnsCommonConfig::Dump`. The C++ calls it after `LobbyGateConfig::Dump` (step 3 of `run`).
    config.dump();
    Ok(config)
}

/// Makes the core config from the `[daemon]` section.
fn make_config(file: &ExeConfig<LobbyGateSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    load_bns_common(&d.config_path, |path| std::fs::read_to_string(path))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    const BNS_COMMON: &str =
        "<config module='bns-common-config'><option name='p-type' value='live'/></config>";

    #[test]
    fn bns_common_config_is_read_from_the_config_path() {
        let config = load_bns_common(Path::new("conf"), |path| {
            assert_eq!(path, Path::new("conf").join(BNS_COMMON_CONFIG_FILE));
            Ok(BNS_COMMON.to_owned())
        })
        .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(config.p_type, "live");
        assert_eq!(config.np_program_id, 303);
    }

    #[test]
    fn a_bad_bns_common_config_fails_the_start() {
        let missing = |_: &Path| Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(matches!(
            load_bns_common(Path::new(""), missing),
            Err(Error::Launch(_))
        ));
        let no_p_type = |_: &Path| Ok("<config module='bns-common-config'></config>".to_owned());
        assert!(matches!(
            load_bns_common(Path::new(""), no_p_type),
            Err(Error::Launch(_))
        ));
        let out_of_range = |_: &Path| {
            Ok(
                "<config module='bns-common-config'><option name='p-type' value='live'/>\
                <option name='np-program-id' value='20000'/></config>"
                    .to_owned(),
            )
        };
        assert!(matches!(
            load_bns_common(Path::new(""), out_of_range),
            Err(Error::Launch(_))
        ));
    }
}
