//! The CacheGate exe. PDB: `CacheGate::Main`.
//!
//! ```text
//! cachegate.toml ──► CacheGateConfig ─┐
//! cached-list.config.xml ──► entries ─┴─► Config ──► LaunchPlan ──► StackLauncher
//!                                 entries ──► one link for each CacheD (id = wid)
//! ```
//!
//! The CacheD links come from [`cached_links`], not from `host_headless::exe::CacheGate::links`.
//! Reason: `Exe::links` gets only the `[daemon]` section. The CacheD list is in a second file, and
//! the core loader (`init_cached_list`) reads it into the core config. The launcher is the first
//! place that has the core config and the plan.
//!
//! | Socket | Id | Crypt | C++ |
//! | --- | --- | --- | --- |
//! | `public-port` | `PUBLIC_PORT_ID` | trusted | `Network::OpenPort(1, ..)` in `CacheGate::initNetwork` (0x4770) |
//! | CacheD link | `LinkId(wid)` | trusted | `Network::OpenPort(2, ..)`, `CacheD::MakeSession(2, ..)` |
#![forbid(unsafe_code)]

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use contract::{LinkId, PacketCrypt};
use core_cachegate::cache_gate::PUBLIC_PORT_ID;
use core_cachegate::store::init_cached_list;
use core_cachegate::{
    CACHED_LIST_CONFIG_FILE, CacheGateConfig, CachedListStore, Config, StoreError, StoreJobRunner,
};
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::cachegate::CacheGateSection;
use host_headless::exe::CacheGate;
use host_headless::{Error, ExeConfig, LaunchPlan, Launcher, LinkPlan, StackError, StackLauncher};
use net::CryptFactory;

type Core = core_cachegate::CacheGate;

/// The file backend of `cached-list.config.xml`. PDB: the file calls of `CacheDList`
/// (`LoadCachedListConfigFile` 0x2b20, `CreateCachedListConfigFile` 0x3060).
#[derive(Clone, Debug)]
struct FileCachedListStore {
    path: PathBuf,
}

impl CachedListStore for FileCachedListStore {
    fn read_cached_list_config(&mut self) -> Result<String, StoreError> {
        std::fs::read_to_string(&self.path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => StoreError::NotFound,
            _ => StoreError::Other(e.to_string()),
        })
    }

    fn create_cached_list_config(&mut self, text: &str) -> Result<(), StoreError> {
        // PDB: `CreateFileW(.., CREATE_NEW, ..)`.
        let mut file = std::fs::File::create_new(&self.path).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => StoreError::AlreadyExists,
            _ => StoreError::Other(e.to_string()),
        })?;
        file.write_all(text.as_bytes())
            .map_err(|e| StoreError::Other(e.to_string()))
    }
}

fn bad(key: &'static str, value: i32) -> Error {
    Error::ConfigValue {
        key,
        value: i64::from(value),
    }
}

/// PDB: `CacheGate::init` (0x4510): the config values and the cached list.
fn make_config(file: &ExeConfig<CacheGateSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    let mut store = FileCachedListStore {
        path: d.config_path.join(CACHED_LIST_CONFIG_FILE),
    };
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
            public_port: u16::try_from(d.public_port).map_err(|_| bad("public-port", d.public_port))?,
            wid: u16::try_from(d.wid).map_err(|_| bad("wid", d.wid))?,
        },
        cached_list: list.entries,
        ..Config::default()
    })
}

/// Makes one link for each CacheD of the list. The link id is the wid: the core asks for the
/// connect of `LinkId(wid)`.
///
/// PDB: `CacheDList::MakeSessionAll` (0x27D0), `CacheD::MakeSession(2, ..)`.
// LIFT: function. The C++ has one port id (2) for all CacheD sessions and finds the CacheD by its
// address. The Rust runtime has one link id for each peer.
fn cached_links(config: &Config) -> Vec<LinkPlan> {
    config
        .cached_list
        .iter()
        .map(|cached| LinkPlan {
            id: LinkId(cached.wid),
            key: "cached",
            addr: SocketAddr::new(cached.addr.into(), cached.port),
        })
        .collect()
}

/// Adds the CacheD links of the config to the plan and runs the stack.
struct CacheGateLauncher;

impl Launcher<Core> for CacheGateLauncher {
    type Error = StackError;

    fn launch(self, mut plan: LaunchPlan<Core>) -> Result<(), StackError> {
        // PDB: `TrustedPacketBufferHandler` for the two ports (`CacheGate::initNetwork` 0x4770).
        let trusted: CryptFactory = Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>);
        let path = PathBuf::from(&plan.config.cache_gate.config_path).join(CACHED_LIST_CONFIG_FILE);
        let mut launcher = StackLauncher::<Core, _>::new(move |_| {
            StoreJobRunner::new(FileCachedListStore { path: path.clone() })
        })
        .listener_crypt(PUBLIC_PORT_ID, Arc::clone(&trusted));
        for link in cached_links(&plan.config) {
            tracing::info!(link = link.id.0, key = link.key, addr = %link.addr, "[cacheGate], plan, connect");
            launcher = launcher.link_crypt(link.id, Arc::clone(&trusted));
            plan.links.push(link);
        }
        // LIFT: no C++ source. The runtime has a fixed link list, so a reload of the cached list
        // cannot connect a new or changed entry. The core gets `ConnectFailed` for such an entry.
        tracing::warn!("[cacheGate], a reload of the cached list cannot add a link; start the daemon again");
        launcher.launch(plan)
    }
}

fn main() -> ExitCode {
    host_headless::run::<CacheGate, Core, _>(make_config, CacheGateLauncher)
}
