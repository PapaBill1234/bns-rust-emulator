//! The CacheGate exe. PDB: `CacheGate::Main`.
//!
//! ```text
//! cachegate.toml ──► CacheGateConfig ─┐
//! cached-list.config.xml ──► entries ─┴─► Config ──► LaunchPlan ──► StackLauncher
//!                                 entries ──► one link for each CacheD (id = wid)
//! ```
//!
//! The CacheD links come from `host_headless::exe::CacheGate::core_links`. It reads the CacheD list
//! from the core config.
//!
//! | Socket | Id | Crypt | C++ |
//! | --- | --- | --- | --- |
//! | `public-port` | `PUBLIC_PORT_ID` | trusted | `Network::OpenPort(1, ..)` in `CacheGate::initNetwork` (0x4770) |
//! | CacheD link | `LinkId(wid)` | trusted | `Network::OpenPort(2, ..)`, `CacheD::MakeSession(2, ..)` |
#![forbid(unsafe_code)]

use std::process::ExitCode;

use core_cachegate::cache_gate::PUBLIC_PORT_ID;
use core_cachegate::store::init_cached_list;
use core_cachegate::{CacheGateConfig, Config, StoreJobRunner};
use host_headless::config::cachegate::CacheGateSection;
use host_headless::config::{bad, word};
use host_headless::exe::CacheGate;
use host_headless::{Error, Exe, ExeConfig, FileStore, StackLauncher, crypt};

type Core = core_cachegate::CacheGate;

/// PDB: `CacheGate::initialize` (CacheGate 0x4510): the config values and the cached list.
fn make_config(file: &ExeConfig<CacheGateSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    let mut store = FileStore::new(&d.config_path);
    // PDB: a failed load stops the start. The C++ writes a sample file when there is no file.
    let list = init_cached_list(&mut store).map_err(|e| Error::Launch(Box::new(e)))?;
    Ok(Config {
        cache_gate: CacheGateConfig {
            root_path: d.root_path.to_string_lossy().into_owned(),
            log_path: d.log_path.to_string_lossy().into_owned(),
            config_path: d.config_path.to_string_lossy().into_owned(),
            worker_thread_count: d.worker_thread_count,
            dump_type: d.dump_type,
            max_cached_session_count: u32::try_from(d.max_cached_session_count)
                .map_err(|_| bad("max-cached-session-count", d.max_cached_session_count))?,
            max_public_session_count: u32::try_from(d.max_public_session_count)
                .map_err(|_| bad("max-public-session-count", d.max_public_session_count))?,
            public_port: word("public-port", d.public_port)?,
            wid: word("wid", d.wid)?,
        },
        cached_list: list.entries,
        ..Config::default()
    })
}

/// Makes the stack launcher: the file store and the crypt of each socket.
fn launcher(
    file: &ExeConfig<CacheGateSection>,
    config: &Config,
) -> Result<StackLauncher<Core, StoreJobRunner<FileStore>>, Error> {
    // PDB: `TrustedPacketBufferHandler` for the two ports (`CacheGate::initNetwork` 0x4770).
    let config_path = file.daemon.config_path.clone();
    let mut launcher =
        StackLauncher::<Core, _>::new(move |_| StoreJobRunner::new(FileStore::new(&config_path)))
            .listener_crypt(PUBLIC_PORT_ID, crypt::trusted());
    for link in CacheGate::core_links(config) {
        launcher = launcher.link_crypt(link.id, crypt::trusted());
    }
    // LIFT: no C++ source. The runtime has a fixed link list, so a reload of the cached list
    // cannot connect a new or changed entry. The core gets `ConnectFailed` for such an entry.
    tracing::warn!("[cacheGate], a reload of the cached list cannot add a link; start the daemon again");
    Ok(launcher)
}

/// PDB: `wmain` (CacheGate 0x4180). The C++ code makes the daemon on the stack, sets
/// `CacheGate::_instance` and calls `BloodDaemonMain`. Here the core is owned by the
/// launcher and has no global (STYLE R4). `wmain$dtor$0` (the unwind path that destroys the
/// daemon) is the `Drop` of the core.
// LIFT: exit code. `wmain` always returns 0. `run` returns 1 or 2 on an error (`launch.rs`),
// so a service manager can see a failed start. The client sees no difference.
fn main() -> ExitCode {
    host_headless::run::<CacheGate, _>(make_config, launcher)
}
