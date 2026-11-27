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

use contract::ShardId;
use core_postoffice::post_office_daemon::{
    AGENT_LISTENER, CACHEGATE_LINK, MANAGEMENT_LISTENER, WORLD_LISTENER,
};
use core_postoffice::world_config_manager::load_world_config;
use core_postoffice::{PostOfficeConfig, PostOfficeDaemon};
use host_headless::config::postoffice::PostOfficeSection;
use host_headless::config::word;
use host_headless::exe::PostOffice;
use host_headless::no_db::NoPostOfficeDb;
use host_headless::{Error, ExeConfig, StackLauncher, crypt};

type Core = PostOfficeDaemon;

/// PDB: the file name in `WorldConfigManager::setWorldConfigFilePath` (0xe560).
const WORLD_CONFIG_FILE: &str = "gamed-list.config.xml";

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
        service_wid: word("service-world-id", d.service_wid)?,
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

/// Makes the stack launcher: the store stand-in and the crypt of each socket.
fn launcher(
    _: &ExeConfig<PostOfficeSection>,
    _: &Config,
) -> Result<StackLauncher<Core, NoPostOfficeDb>, Error> {
    // PDB: `TrustedPacketBufferHandler` and `TextStreamPacketBufferHandler` (0x136ff).
    tracing::warn!(
        "[postofficed], no SQL store: the start load gives no posts and each other database call fails"
    );
    Ok(StackLauncher::<Core, _>::new(|_| NoPostOfficeDb::new())
        .listener_crypt(AGENT_LISTENER, crypt::trusted())
        .listener_crypt(WORLD_LISTENER, crypt::trusted())
        .listener_crypt(MANAGEMENT_LISTENER, crypt::text_stream())
        .link_crypt(CACHEGATE_LINK, crypt::trusted()))
}

/// PDB: `wmain` (PostOfficeDaemon 0x12ca0). The C++ code makes the daemon on the stack, sets
/// `PostOfficeDaemon::_instance` and calls `BloodDaemonMain`. Here the core is owned by the
/// launcher and has no global (STYLE R4). `wmain$dtor$0` (the unwind path that destroys the
/// daemon) is the `Drop` of the core.
// LIFT: exit code. `wmain` always returns 0. `run` returns 1 or 2 on an error (`launch.rs`),
// so a service manager can see a failed start. The client sees no difference.
fn main() -> ExitCode {
    host_headless::run::<PostOffice, _>(make_config, launcher)
}
