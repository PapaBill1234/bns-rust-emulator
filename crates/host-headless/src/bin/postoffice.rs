//! The PostOfficeDaemon exe. PDB: `PostOfficeDaemon`.
//!
//! | Socket | Id | Crypt | C++ (`PostOfficeDaemon.cpp`) |
//! | --- | --- | --- | --- |
//! | `agent-listen-port` | `AGENT_LISTENER` | trusted | `Network::OpenPort(2, ..)` |
//! | `world-listen-port` | `WORLD_LISTENER` | trusted | `Network::OpenPort(3, ..)` |
//! | `manage-port` | `MANAGEMENT_LISTENER` | text stream | `Network::OpenPort(4, ..)` |
//! | CacheGate link | `CACHEGATE_LINK` | trusted | `Network::OpenPort(1, 0, ..)`, `MakeSession(1, ..)` |
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::sync::Arc;

use contract::service::JobRunner;
use contract::{PacketCrypt, ShardId};
use core_postoffice::post_office_daemon::{
    AGENT_LISTENER, CACHEGATE_LINK, MANAGEMENT_LISTENER, WORLD_LISTENER,
};
use core_postoffice::world_config_manager::load_world_config;
use core_postoffice::{Job, MemoryStore, Msg, PostOfficeConfig, PostOfficeDaemon, StoreRunner};
use crypto::packet_buffer_handler::{TextStreamPacketCrypt, TrustedPacketCrypt};
use host_headless::config::postoffice::PostOfficeSection;
use host_headless::exe::PostOffice;
use host_headless::{Error, ExeConfig, LaunchPlan, Launcher, StackError, StackLauncher};
use net::CryptFactory;

type Core = PostOfficeDaemon;

/// PDB: the file name in `WorldConfigManager::setWorldConfigFilePath` (0xe560).
const WORLD_CONFIG_FILE: &str = "gamed-list.config.xml";

/// PDB: the `dbRetValue` of a call that did not run.
const DB_CALL_FAILED: i32 = 0;

// LIFT: no C++ source. Stand-in for the SQL store (`PostOfficeDB` on `SQLTransaction`): the host has
// no SQL client yet. The start load gives an empty post list, so the daemon starts. Each other
// call gives the C++ failure of a call that did not run (`false`, `dbRetValue` 0).
struct NoSqlJobRunner(StoreRunner<MemoryStore>);

impl JobRunner<Core> for NoSqlJobRunner {
    fn run(&mut self, job: Job) -> Option<Msg> {
        self.0.0.fail = match job {
            Job::LoadPostList => None,
            _ => Some(DB_CALL_FAILED),
        };
        self.0.run(job)
    }
}

fn bad(key: &'static str, value: i32) -> Error {
    Error::ConfigValue {
        key,
        value: i64::from(value),
    }
}

fn make_config(file: &ExeConfig<PostOfficeSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    // PDB: `WorldConfigManager::loadWorldConfigFile` (0xe5f0). A failed load stops the start.
    // LIFT: the C++ writes a sample file when there is no file. The host does not.
    let path = d.config_path.join(WORLD_CONFIG_FILE);
    let text = std::fs::read_to_string(&path).map_err(|source| Error::ConfigRead { path, source })?;
    let worlds = load_world_config(&text).map_err(|e| Error::Launch(Box::new(e)))?;
    let config = PostOfficeConfig {
        relay_timeout_interval: d.relay_timeout_interval,
        ping_interval: d.ping_interval,
        delivery_retry_interval: d.delivery_retry_interval,
        service_wid: u16::try_from(d.service_wid).map_err(|_| bad("service-world-id", d.service_wid))?,
        worlds,
        link_home_shard: ShardId(file.host.link_home_shard),
    };
    // PDB: `PostOfficeConfig::CheckValidity`.
    if !config.check_validity() {
        return Err(Error::Unsupported(
            "postoffice config: an interval or service-world-id is not valid",
        ));
    }
    Ok(config)
}

type Config = PostOfficeConfig;

struct PostOfficeLauncher;

impl Launcher<Core> for PostOfficeLauncher {
    type Error = StackError;

    fn launch(self, mut plan: LaunchPlan<Core>) -> Result<(), StackError> {
        // LIFT: `host_headless::exe::PostOffice` counts the listeners from 1. The C++ port ids are
        // 2, 3 and 4 (port 1 is the CacheGate link). The core has the C++ ids.
        for listener in &mut plan.listeners {
            listener.id = match listener.key {
                "agent-listen-port" => AGENT_LISTENER,
                "world-listen-port" => WORLD_LISTENER,
                "manage-port" => MANAGEMENT_LISTENER,
                _ => listener.id,
            };
        }
        for link in &mut plan.links {
            link.id = CACHEGATE_LINK;
        }
        // PDB: `TrustedPacketBufferHandler` and `TextStreamPacketBufferHandler` (0x136ff).
        let trusted: CryptFactory = Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>);
        let text: CryptFactory =
            Arc::new(|| Box::new(TextStreamPacketCrypt::default()) as Box<dyn PacketCrypt>);
        tracing::warn!(
            "[postofficed], no SQL store: the start load gives no posts and each other database call fails"
        );
        StackLauncher::<Core, _>::new(|_| NoSqlJobRunner(StoreRunner(MemoryStore::new())))
            .listener_crypt(AGENT_LISTENER, Arc::clone(&trusted))
            .listener_crypt(WORLD_LISTENER, Arc::clone(&trusted))
            .listener_crypt(MANAGEMENT_LISTENER, text)
            .link_crypt(CACHEGATE_LINK, trusted)
            .tune(|_, net| {
                // PDB: `TextStreamPacketBufferHandler::MinimalPacketSize` gives 0.
                for listener in &mut net.listeners {
                    if listener.id == MANAGEMENT_LISTENER {
                        listener.min_packet_size = TextStreamPacketCrypt::MINIMAL_PACKET_SIZE;
                    }
                }
            })
            .launch(plan)
    }
}

fn main() -> ExitCode {
    host_headless::run::<PostOffice, Core, _>(make_config, PostOfficeLauncher)
}
