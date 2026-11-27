//! The PostOfficeDaemon exe. PDB: `PostOfficeDaemon`.
//!
//! | Socket | Id | Crypt | C++ (`PostOfficeDaemon.cpp`) |
//! | --- | --- | --- | --- |
//! | `agent-listen-port` | `AGENT_LISTENER` | trusted | `Network::OpenPort(2, ..)` |
//! | `world-listen-port` | `WORLD_LISTENER` | trusted | `Network::OpenPort(3, ..)` |
//! | `manage-port` | `MANAGEMENT_LISTENER` | text stream | `Network::OpenPort(4, ..)` |
//! | CacheGate link | `CACHEGATE_LINK` | trusted | `Network::OpenPort(1, 0, ..)`, `MakeSession(1, ..)` |
#![forbid(unsafe_code)]

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use contract::ShardId;
use core_postoffice::post_office_daemon::{
    AGENT_LISTENER, CACHEGATE_LINK, MANAGEMENT_LISTENER, WORLD_LISTENER,
};
use core_postoffice::world_config_manager::{
    WORLD_CONFIG_FILE, WorldConfig, load_world_config, write_sample_config_format,
};
use core_postoffice::{PostOfficeConfig, PostOfficeDaemon};
use host_headless::config::postoffice::PostOfficeSection;
use host_headless::config::word;
use host_headless::exe::PostOffice;
use host_headless::no_db::NoPostOfficeDb;
use host_headless::{Error, ExeConfig, StackLauncher, crypt};

type Core = PostOfficeDaemon;

/// PDB: `WorldConfigManager::initConfigManager` (PostOfficeDaemon 0xda70) and
/// `WorldConfigManager::loadWorldConfigFile` (0xe5f0): the file part.
///
/// | File | Result |
/// | --- | --- |
/// | not there | write the sample file, then fail (as the C++) |
/// | there | read and check it (`load_world_config`) |
fn load_worlds(config_path: &Path) -> Result<Vec<WorldConfig>, Error> {
    // PDB: `WorldConfigManager::setWorldConfigFilePath` (0xe560).
    let path = config_path.join(WORLD_CONFIG_FILE);
    if !path.exists() {
        if let Err(error) = create_world_config_file(&path) {
            tracing::error!(
                "[world-config], failed to create world config xml file, filePath:{}, {error}",
                path.display()
            );
        }
        // The C++ returns false also when it made the sample file.
        return Err(Error::Unsupported(
            "postoffice: no gamed-list.config.xml; a sample file is written, fill it and start again",
        ));
    }
    let text = std::fs::read_to_string(&path).map_err(|source| Error::ConfigRead { path, source })?;
    load_world_config(&text).map_err(|e| Error::Launch(Box::new(e)))
}

/// PDB: `WorldConfigManager::createWorldConfigFile` (PostOfficeDaemon 0xede0). `CREATE_NEW`:
/// the call fails when the file is there.
/// PDB: `WorldConfigManager::writeConfigString` (0xeff0): the UTF-8 bytes without the end null.
fn create_world_config_file(path: &Path) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(write_sample_config_format().as_bytes())
}

/// The checks of `PostOfficeDaemon::initLog` (PostOfficeDaemon 0x130c0) on the host fields: the
/// dump type, then the worker and session counts. `PostOfficeConfig::check_validity` checks the
/// core fields.
// LIFT: the C++ returns false for a bad dump type before it logs. The port gives one error for both.
fn check_init_log(d: &PostOfficeSection) -> bool {
    (0..=2).contains(&d.dump_type)
        && d.worker_thread_count >= 0
        && d.max_agent_session_count >= 0
        && d.max_world_session_count >= 0
}

fn make_config(file: &ExeConfig<PostOfficeSection>) -> Result<Config, Error> {
    let d = &file.daemon;
    if !check_init_log(d) {
        return Err(Error::Unsupported(
            "postoffice config: dump-type or a thread or session count is not valid",
        ));
    }
    let worlds = load_worlds(&d.config_path)?;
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
    // PDB: `PostOfficeDaemon::initNetwork` (PostOfficeDaemon 0x135e0): the buffer handler of each
    // port. `PostOffice::listeners` and `PostOffice::links` (exe.rs) give the ports. The host opens
    // all ports at the launch.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_init_log_branches() {
        let ok = PostOfficeSection::default();
        assert!(check_init_log(&ok));
        for dump_type in [0, 1, 2] {
            assert!(check_init_log(&PostOfficeSection {
                dump_type,
                ..ok.clone()
            }));
        }
        for dump_type in [-1, 3] {
            assert!(!check_init_log(&PostOfficeSection {
                dump_type,
                ..ok.clone()
            }));
        }
        assert!(!check_init_log(&PostOfficeSection {
            worker_thread_count: -1,
            ..ok.clone()
        }));
        assert!(!check_init_log(&PostOfficeSection {
            max_agent_session_count: -1,
            ..ok.clone()
        }));
        assert!(!check_init_log(&PostOfficeSection {
            max_world_session_count: -1,
            ..ok
        }));
    }
}
