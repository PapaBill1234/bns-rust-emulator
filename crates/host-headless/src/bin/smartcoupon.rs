//! The SmartCouponDaemon exe. PDB: `SmartCouponDaemon`.
//!
//! The binary loads `smartcoupon.toml`, reads the three list files from `config-path`
//! and runs the core on `runtime` and `net`.
//!
//! | Port id | C++ `initNetwork` (0x155F0) | Crypt |
//! | --- | --- | --- |
//! | 1 | link to the NP gateway, only with `np-enabled` | `RawPacketBufferHandler` |
//! | 2 | `daemon-listen-port` | `TrustedPacketBufferHandler` |
//! | 3 | `manage-listen-port` | `TrustedPacketBufferHandler` |
//!
//! | Host seam | Stand-in in this file |
//! | --- | --- |
//! | Database (`SmartCouponDB`) | [`NoDb`] |
//! | STS codec (`StsMsgSrv64.dll`) | [`NoSts`] |
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use bloodlib::string_util::Id128;
use contract::{CryptError, LinkId, ListenerId, PacketCrypt};
use core_smartcoupon::daemon_channel::{DAEMON_LIST_XML_TEMPLATE, GAMED_LIST_CONFIG_FILE};
use core_smartcoupon::error::DbError;
use core_smartcoupon::np_service_channel::{NpRequestBody, NpResponse, StsCodec};
use core_smartcoupon::smart_coupon_daemon::{
    ConfigTexts, DAEMON_PORT_ID, MANAGE_PORT_ID, NP_PORT_ID, SmartCouponConfig, SmartCouponDaemon,
};
use core_smartcoupon::smart_coupon_db::{EventLogInfo, PublicationInfo, SmartCouponDb, SmartCouponDbRunner};
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::smartcoupon::SmartCouponSection;
use host_headless::exe::SmartCoupon;
use host_headless::launch::{LaunchPlan, Launcher};
use host_headless::{Error, ExeConfig, StackError, StackLauncher};
use shared::bns_common_config_definition::BNS_COMMON_CONFIG_FILE;
use shared::coupon_game_event_config::GAME_EVENT_CONFIG_FILE;
use shared::np_channel2::{ECommand, EStsMsgError, IStsMsg, StsParse, StsRequest};

type Core = SmartCouponDaemon;

fn main() -> ExitCode {
    host_headless::run::<SmartCoupon, Core, _>(core_config, launcher())
}

/// Makes the launcher of the exe.
#[must_use]
pub(crate) const fn launcher() -> CouponLauncher {
    CouponLauncher { pin_threads: true }
}

/// Makes the core config from the host config and the list files.
///
/// PDB: the read parts of `SmartCouponDaemon::initLog` (0x14F40), `initialize`
/// (0x150E0) and `initNetwork` (0x155F0).
pub(crate) fn core_config(file: &ExeConfig<SmartCouponSection>) -> Result<core_smartcoupon::Config, Error> {
    let d = &file.daemon;
    let options = SmartCouponConfig {
        root_path: d.root_path.to_string_lossy().into_owned(),
        cert_file: d.cert_file.clone(),
        log_path: d.log_path.to_string_lossy().into_owned(),
        config_path: d.config_path.to_string_lossy().into_owned(),
        worker_thread_count: d.worker_thread_count,
        game_event_worker_thread_count: d.game_event_worker_thread_count,
        max_daemon_session_count: d.max_daemon_session_count,
        dump_type: d.dump_type,
        init_job_count: d.init_job_count,
        reuse_wait_time: d.reuse_wait_time,
        job_hash_count: d.job_hash_count,
        np_enabled: d.np_enabled,
        np_address: d.np_address.to_string(),
        np_port: port("np-port", d.np_port)?,
        daemon_listen_port: port("daemon-listen-port", d.daemon_listen_port)?,
        manage_listen_port: port("manage-listen-port", d.manage_listen_port)?,
        service_wid: d.service_wid,
        np_reward_changeover_enable: d.np_reward_changeover_enable,
    };
    let gamed_list_path = d.config_path.join(GAMED_LIST_CONFIG_FILE);
    let gamed_list = read_or_empty(&gamed_list_path)?;
    if gamed_list.is_empty() && !gamed_list_path.exists() {
        // PDB: `DChannelMgr::CreateDaemonListXml`, called from `initNetwork` (0x155F0).
        // PARITY: the C++ writes the template after each failed load. It replaces a
        // file with a bad row. The host writes the template only when no file exists.
        std::fs::write(&gamed_list_path, DAEMON_LIST_XML_TEMPLATE).map_err(|source| Error::Write {
            path: gamed_list_path.clone(),
            source,
        })?;
    }
    // LIFT: the C++ reads `bns.common.config.xml` in BloodLib. The host reads it
    // from `config-path`, as the two other list files.
    let game_event = read_or_empty(&d.config_path.join(GAME_EVENT_CONFIG_FILE))?;
    let bns_common = read_or_empty(&d.config_path.join(BNS_COMMON_CONFIG_FILE))?;
    let texts = ConfigTexts {
        options: "",
        gamed_list: &gamed_list,
        game_event: &game_event,
        bns_common: &bns_common,
    };
    // ❓ The C++ reads the local address from the connected NP socket. The host
    // does not give it. The stand-in value is the bind address.
    let np_local_ip = file.host.bind_address.to_string();
    core_smartcoupon::Config::from_options(options, texts, &np_local_ip, no_sts)
        .map_err(|e| Error::Launch(Box::new(e)))
}

fn port(key: &'static str, value: i32) -> Result<u16, Error> {
    u16::try_from(value).map_err(|_| Error::ConfigValue {
        key,
        value: i64::from(value),
    })
}

/// Reads a text file. A file that does not exist gives empty text: the core
/// loader then gives the C++ error.
fn read_or_empty(path: &Path) -> Result<String, Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(source) => Err(Error::ConfigRead {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Runs the core on `runtime` and `net`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CouponLauncher {
    /// Pin each shard thread to one core. A test sets it to false.
    pub(crate) pin_threads: bool,
}

impl Launcher<Core> for CouponLauncher {
    type Error = StackError;

    fn launch(self, mut plan: LaunchPlan<Core>) -> Result<(), StackError> {
        use_core_port_ids(&mut plan);
        if plan.shards != 1 {
            // LIFT: the core has one state for all sessions (the C++ singletons).
            tracing::warn!(
                shards = plan.shards,
                "[scd], the core runs on one shard; shards set to 1"
            );
            plan.shards = 1;
        }
        tracing::warn!(
            "[scd], no database: the load calls at the start give no rows and each other call fails with dbRetValue 0"
        );
        if plan.config.options.np_enabled {
            tracing::warn!("[scd], no STS codec: the NP channel cannot start");
        }
        let trusted = || Arc::new(|| Box::new(TrustedPacketCrypt) as Box<dyn PacketCrypt>);
        let pin_threads = self.pin_threads;
        StackLauncher::<Core, _>::new(|_| SmartCouponDbRunner(NoDb))
            .listener_crypt(ListenerId(DAEMON_PORT_ID), trusted())
            .listener_crypt(ListenerId(MANAGE_PORT_ID), trusted())
            .link_crypt(
                LinkId(NP_PORT_ID),
                Arc::new(|| Box::new(RawPacketCrypt) as Box<dyn PacketCrypt>),
            )
            .tune(move |rt, _| rt.pin_threads = pin_threads)
            .launch(plan)
    }
}

/// Gives each listener and link of the plan the port id of the core.
///
/// PDB: `SmartCouponDaemon::initNetwork` (0x155F0): port id 2 = gamed, 3 = manager.
/// The session limit of the gamed port is `max-world` + 1 when `max-world` is not 0.
// LIFT: move to host_headless::exe::SmartCoupon::listeners. That table gives
// id 1 to `manage-listen-port` and does not add 1 to `max-world`.
fn use_core_port_ids(plan: &mut LaunchPlan<Core>) {
    let max_world = u32::try_from(plan.config.options.max_daemon_session_count).unwrap_or(0);
    for l in &mut plan.listeners {
        match l.key {
            "daemon-listen-port" => {
                l.id = ListenerId(DAEMON_PORT_ID);
                l.max_sessions = if max_world == 0 {
                    0
                } else {
                    max_world.saturating_add(1)
                };
            }
            "manage-listen-port" => l.id = ListenerId(MANAGE_PORT_ID),
            _ => {}
        }
    }
    for l in &mut plan.links {
        if l.key == "np-port" {
            l.id = LinkId(NP_PORT_ID);
        }
    }
}

/// The largest part of the NP byte stream that goes to the core as one frame.
/// It is the size of the body limit of the contract plus the command.
const RAW_FRAME_MAX: usize = 3998;

/// A crypt that changes no byte. PDB: `RawPacketBufferHandler`.
///
/// The NP gateway sends a byte stream without frames. Each received part goes
/// to the core as one frame; the core puts the bytes together again.
// LIFT: move to crypto::packet_buffer_handler. `crypto` has no raw crypt.
// `Frame` needs 2 bytes for the command, so one single byte waits for the next byte.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RawPacketCrypt;

impl PacketCrypt for RawPacketCrypt {
    fn name(&self) -> &'static str {
        "RAW"
    }

    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        if head.len() < 2 {
            return Ok(None);
        }
        Ok(Some(head.len().min(RAW_FRAME_MAX)))
    }

    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        Ok(wire)
    }

    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        out.extend_from_slice(plain);
        Ok(())
    }
}

/// The C++ result of a database call that fails before the stored procedure
/// gives a result: `false`, `dbRetValue` 0.
const DB_FAIL: DbError = DbError { db_ret_value: 0 };

/// The database stand-in. PDB: `SmartCouponDB`.
// LIFT: stand-in for the host database (ODBC, the DSN of `cert-file`). Each call
// fails with the C++ failure code. The two load calls of `onStart` (0x159E0) give
// an empty list (a database with no open rows): a failure there stops the daemon
// before it opens a port.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NoDb;

impl SmartCouponDb for NoDb {
    fn register_game_event_log(&mut self, _: Id128, _: i16, _: i64, _: i32) -> Result<i64, DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_process_failure(&mut self, _: &EventLogInfo) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn process_character_game_event_log(
        &mut self,
        _: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        Err(DB_FAIL)
    }
    fn process_account_game_event_log(&mut self, _: &EventLogInfo) -> Result<Vec<PublicationInfo>, DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_publication_success(
        &mut self,
        _: &PublicationInfo,
        _: Option<i64>,
    ) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_publication_failure(&mut self, _: &PublicationInfo) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn load_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        Ok(Vec::new())
    }
    fn load_coupon_publication_list(&mut self) -> Result<Vec<PublicationInfo>, DbError> {
        Ok(Vec::new())
    }
    fn load_single_coupon_publication(&mut self, _: i64, _: Id128) -> Result<i32, DbError> {
        Err(DB_FAIL)
    }
    fn load_retry_ready_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        Err(DB_FAIL)
    }
}

/// The STS codec stand-in. PDB: `StsMsgLib::IStsMsg`.
// LIFT: stand-in for the host STS codec (StsMsgSrv64.dll, closed). `initialize`
// fails, as the C++ does when the library cannot start. With `np-enabled` the
// daemon then stops at the start.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NoSts;

fn no_sts() -> StsCodec {
    Box::new(NoSts)
}

impl IStsMsg for NoSts {
    type Body = NpRequestBody;
    type Message = NpResponse;

    fn initialize(&mut self, _program_id: u32, _game_code: &str) -> bool {
        false
    }
    fn build(&mut self, _: &StsRequest<'_, NpRequestBody>, _: &mut Vec<u8>) -> EStsMsgError {
        EStsMsgError::FAIL
    }
    fn write_receive_data(&mut self, _: &[u8]) {}
    fn parse(&mut self, _: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpResponse> {
        StsParse::None
    }
}
