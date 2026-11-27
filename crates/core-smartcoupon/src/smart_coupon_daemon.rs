//! The daemon object. C++ files: `SmartCouponDaemon.h`, `SmartCouponDaemon.cpp`.
//!
//! ```text
//! Start --np-enabled--> wait NP connect (6000 ms) --> load publications --> load event logs --> service available
//!       --else--------------------------------------^
//! ```

use bloodlib::daemon_config::{self, CfgDefault, CfgType, ReqOption, XmlCfgDef};
use bloodlib::string_util::Id128;
use contract::{
    Action, CloseMode, Event, LinkId, ListenerId, Origin, Service, SessionId, ShardInfo, TimerToken,
};
use shared::bns_common_config_definition::{
    BnsCommonConfig, load_bns_common_config, reload_bns_common_config,
};
use shared::coupon_game_event_config::GameEventConfig;

use crate::Cx;
use crate::coupon_job::JobManager;
use crate::daemon_channel::{DChannelMgr, DaemonInfo, parse_daemon_list_xml};
use crate::error::{ConfigError, DbError};
use crate::game_event_worker::{
    EventTargetType, GameEventLogEvent, RetryCouponPublicationEvent, RetryCouponPublicationReply,
    SendPublicationEvent,
};
use crate::manager_channel::{ManagerChannel, ManagerSessionHandler};
use crate::np_service_channel::{NpServiceChannelManager, NpServiceChannelSetup, StsCodec};
use crate::smart_coupon_db::{EventLogInfo, PublicationInfo};

/// PDB: `SmartCouponDaemon::ShortName` (SmartCouponDaemon 0x14A30). The module name of the config file too.
pub const SHORT_NAME: &str = "smartcoupond";
/// PDB: `SmartCouponDaemon::Name` (SmartCouponDaemon 0x14A40).
pub const NAME: &str = "SmartCouponDaemon";
/// PDB: `SmartCouponDaemon::ServiceName` (SmartCouponDaemon 0x14A50).
pub const SERVICE_NAME: &str = "BnS smartcoupond";
/// PDB: `SmartCouponDaemon::Descriptions` (SmartCouponDaemon 0x14A60).
pub const DESCRIPTIONS: &str = "Blade&Soul SmartCoupon Daemon";
/// The name of the option file. PDB: the string in `SmartCouponDaemon::initLog` (0x14F40).
pub const CONFIG_FILE: &str = "smartcoupond.config.xml";
/// PDB: `SmartCouponDaemon::GetTimerInterval`. Host value, in ms.
pub const TIMER_INTERVAL: u32 = 1000;
/// PDB: `SmartCouponDaemon::GetTimerMaxTime`. Host value.
pub const TIMER_MAX_TIME: u32 = 20;
/// The text after the version. The host writes it for `--version`.
///
/// PDB: `SmartCouponDaemon::PrintDependency` (SmartCouponDaemon 0x14E30).
pub const PRINT_DEPENDENCY: &str = "packet smartcoupon-game 1.0\npacket smartcouponmanager 2.0\nlib xmlreader 15.0\n\
lib stsmsglib 119.0\nsecurity cert 6.0\nconfig bns-common-config 2\n";

/// PDB: the port id of the NP link in `SmartCouponDaemon::initNetwork` (0x155F0).
pub const NP_PORT_ID: u16 = 1;
/// PDB: the port id of the daemon listener in `SmartCouponDaemon::initNetwork`.
pub const DAEMON_PORT_ID: u16 = 2;
/// PDB: the port id of the manage listener in `SmartCouponDaemon::initNetwork`.
pub const MANAGE_PORT_ID: u16 = 3;

/// The time that the start waits for the first NP connect, in ms.
/// PDB: the wait in `SmartCouponDaemon::startNPChannel` (0x15F60).
pub const NP_START_WAIT_MS: u64 = 6000;

/// Timer kind: the NP ping. Bits 63..56 of the token.
// LIFT: the C++ uses a timer object for each use.
pub const KIND_NP_PING: u64 = 1 << 56;
/// Timer kind: the end of the wait for the first NP connect.
// LIFT: the C++ waits on an event object with a timeout.
pub const KIND_NP_START: u64 = 2 << 56;

/// The options of `smartcoupond.config.xml`. PDB: `SmartCouponConfig`.
///
/// | Option | Required | Default |
/// | --- | --- | --- |
/// | `root-path`, `log-path`, `config-path`, `cert-file` | yes | |
/// | `worker-thread`, `game-event-worker-thread`, `max-world` | no | 0 |
/// | `dump-type` | no | 1 |
/// | `init-job-count` | yes | |
/// | `wait-time-for-reuse-pool-object`, `job-hash-count` | no | 0 |
/// | `np-enabled` | yes | |
/// | `np-address` | no | 127.0.0.1 |
/// | `np-port` | no | 6601 |
/// | `manage-listen-port` | no | 32000 |
/// | `daemon-listen-port` | no | 22000 |
/// | `service-world-id` | yes | |
/// | `np-reward-changeover-enable` | no | false |
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartCouponConfig {
    /// PDB: `_rootPath`.
    pub root_path: String,
    /// PDB: `_certFile`. The host reads the database DSN from this file.
    pub cert_file: String,
    /// PDB: `_logPath`.
    pub log_path: String,
    /// PDB: `_configPath`.
    pub config_path: String,
    /// PDB: `_workerThreadCount`. Host value.
    pub worker_thread_count: i32,
    /// PDB: `_gameEventWorkerThreadCount`. Host value.
    pub game_event_worker_thread_count: i32,
    /// PDB: `_maxDaemonSessionCount`. Host value: the session limit of the daemon listener.
    pub max_daemon_session_count: i32,
    /// PDB: `_dumpType`. 0 to 2.
    pub dump_type: i32,
    /// PDB: `_initJobCount`. Host value.
    pub init_job_count: i32,
    /// PDB: `_reuseWaitTime`. Host value.
    pub reuse_wait_time: i32,
    /// PDB: `_jobHashCount`. Not used: the job table is one map.
    pub job_hash_count: i32,
    /// PDB: `_npEnabled`.
    pub np_enabled: bool,
    /// PDB: `_npAddress`. Host value: the target of the NP link.
    pub np_address: String,
    /// PDB: `_npPort`. Host value.
    pub np_port: u16,
    /// PDB: `_daemonListenPort`. Host value.
    pub daemon_listen_port: u16,
    /// PDB: `_manageListenPort`. Host value.
    pub manage_listen_port: u16,
    /// PDB: `_serviceWid`. More than 0.
    pub service_wid: i32,
    /// PDB: `_npRewardChangeoverEnable`. Selects the NP command of the reward request.
    pub np_reward_changeover_enable: bool,
}

/// PDB: `SmartCouponConfig::_Def` (23 rows). C++: `Server/SmartCouponDaemon/SmartCouponDaemon.cpp`.
const DEF: &[XmlCfgDef] = &[
    XmlCfgDef::group("path"),
    XmlCfgDef::option(
        "root-path",
        CfgType::Dir,
        ReqOption::Required,
        None,
        "full root path",
    ),
    XmlCfgDef::option(
        "log-path",
        CfgType::Dir,
        ReqOption::Required,
        None,
        "full log path",
    ),
    XmlCfgDef::option(
        "config-path",
        CfgType::Dir,
        ReqOption::Required,
        None,
        "full config path",
    ),
    XmlCfgDef::group("certification"),
    XmlCfgDef::option(
        "cert-file",
        CfgType::Ansi,
        ReqOption::Required,
        None,
        "certification file path",
    ),
    XmlCfgDef::group("system configuration"),
    XmlCfgDef::option(
        "worker-thread",
        CfgType::Int,
        ReqOption::Optional,
        None,
        "0 is system recommend",
    ),
    XmlCfgDef::option(
        "game-event-worker-thread",
        CfgType::Int,
        ReqOption::Optional,
        None,
        "0 is system recommend",
    ),
    XmlCfgDef::option(
        "max-world",
        CfgType::Int,
        ReqOption::Optional,
        None,
        "0 is default = 1000",
    ),
    XmlCfgDef::option(
        "dump-type",
        CfgType::Int,
        ReqOption::Optional,
        Some(CfgDefault::Int(1)),
        "0: no dump, 1: minimal dump(default), 2: full dump",
    ),
    XmlCfgDef::option(
        "init-job-count",
        CfgType::Int,
        ReqOption::Required,
        None,
        "job initial object pool size. 0 means no preparance",
    ),
    XmlCfgDef::option(
        "wait-time-for-reuse-pool-object",
        CfgType::Int,
        ReqOption::Optional,
        None,
        "msec. for debugging. 0 means pool object be reused immediately. caution, in service mode, pool object do not wait for reuse",
    ),
    XmlCfgDef::option(
        "job-hash-count",
        CfgType::Int,
        ReqOption::Optional,
        None,
        "job hash count. 0 means system default.",
    ),
    XmlCfgDef::group("network configuration"),
    XmlCfgDef::option(
        "np-enabled",
        CfgType::Bool,
        ReqOption::Required,
        None,
        "work with next-platform ",
    ),
    XmlCfgDef::option(
        "np-address",
        CfgType::Ip,
        ReqOption::Optional,
        Some(CfgDefault::Text("127.0.0.1")),
        "next-platform\taddress",
    ),
    XmlCfgDef::option(
        "np-port",
        CfgType::Int,
        ReqOption::Optional,
        Some(CfgDefault::Int(6601)),
        "next-platform access port",
    ),
    XmlCfgDef::option(
        "manage-listen-port",
        CfgType::Int,
        ReqOption::Optional,
        Some(CfgDefault::Int(32000)),
        "management listen port",
    ),
    XmlCfgDef::option(
        "daemon-listen-port",
        CfgType::Int,
        ReqOption::Optional,
        Some(CfgDefault::Int(22000)),
        "daemon listen port",
    ),
    XmlCfgDef::group("smart coupon service configuration"),
    XmlCfgDef::option(
        "service-world-id",
        CfgType::Int,
        ReqOption::Required,
        Some(CfgDefault::Int(1)),
        "service world id",
    ),
    XmlCfgDef::option(
        "np-reward-changeover-enable",
        CfgType::Bool,
        ReqOption::Optional,
        None,
        "np reward changeover enable. nshop np",
    ),
];

// LIFT: helpers. They read one value of the loaded table. The C++ reads a struct member.
fn int(options: &daemon_config::Config<'_>, name: &str) -> i32 {
    options.int(name).unwrap_or_default()
}

fn text(options: &daemon_config::Config<'_>, name: &str) -> String {
    options.text(name).unwrap_or_default().to_owned()
}

fn port(options: &daemon_config::Config<'_>, name: &'static str) -> Result<u16, ConfigError> {
    let value = int(options, name);
    u16::try_from(value).map_err(|_| {
        ConfigError::Shared(shared::ConfigError::OutOfRange {
            name,
            value: i64::from(value),
            min: 0,
            max: i64::from(u16::MAX),
        })
    })
}

impl SmartCouponConfig {
    /// Reads the options and checks them.
    ///
    /// PDB: `SmartCouponConfig::_Def` (the option table), the load and the
    /// checks of `SmartCouponDaemon::initLog` (SmartCouponDaemon 0x14F40).
    // ❓ The table gives `service-world-id` the required flag and the default 1.
    // The `bloodlib` reader treats it as required.
    // PARITY: a port value out of 0..=65535 is an error here. The C++ keeps the low 16 bits.
    pub fn load(xml: &str) -> Result<Self, ConfigError> {
        let o = daemon_config::load(DEF, xml, SHORT_NAME)
            .inspect_err(|_| {
                tracing::error!("[scd], failed to load config");
            })
            .map_err(shared::ConfigError::BloodLib)?;
        let config = Self {
            root_path: text(&o, "root-path"),
            cert_file: text(&o, "cert-file"),
            log_path: text(&o, "log-path"),
            config_path: text(&o, "config-path"),
            worker_thread_count: int(&o, "worker-thread"),
            game_event_worker_thread_count: int(&o, "game-event-worker-thread"),
            max_daemon_session_count: int(&o, "max-world"),
            dump_type: int(&o, "dump-type"),
            init_job_count: int(&o, "init-job-count"),
            reuse_wait_time: int(&o, "wait-time-for-reuse-pool-object"),
            job_hash_count: int(&o, "job-hash-count"),
            np_enabled: o.bool("np-enabled").unwrap_or_default(),
            np_address: daemon_config::address_string(o.ip("np-address").unwrap_or_default()),
            np_port: port(&o, "np-port")?,
            daemon_listen_port: port(&o, "daemon-listen-port")?,
            manage_listen_port: port(&o, "manage-listen-port")?,
            service_wid: int(&o, "service-world-id"),
            np_reward_changeover_enable: o.bool("np-reward-changeover-enable").unwrap_or_default(),
        };
        config.check()?;
        Ok(config)
    }

    /// PDB: the checks of `SmartCouponDaemon::initLog` (SmartCouponDaemon 0x14F40).
    pub fn check(&self) -> Result<(), ConfigError> {
        if !(0..=2).contains(&self.dump_type) {
            return Err(ConfigError::Invalid);
        }
        if self.worker_thread_count < 0 || self.game_event_worker_thread_count < 0 || self.service_wid <= 0 {
            tracing::error!("[scd], invalid configuration");
            return Err(ConfigError::Invalid);
        }
        Ok(())
    }
}

/// The config of the core. Plain data.
// LIFT: the C++ reads four files in `initLog`, `initialize` and `initNetwork`.
// The host reads the files and gives the text to [`Config::from_xml`].
#[derive(Clone, Debug)]
pub struct Config {
    /// The listener for the game daemons. C++ port id 2, port `daemon-listen-port`.
    pub daemon_listener: ListenerId,
    /// The listener for the manager daemon. C++ port id 3, port `manage-listen-port`.
    pub manage_listener: ListenerId,
    /// The link to the NP gateway. C++ port id 1, target `np-address`:`np-port`.
    pub np_link: LinkId,
    /// PDB: `SmartCouponDaemon::_config`.
    pub options: SmartCouponConfig,
    /// The rows of `gamed-list.config.xml`.
    pub daemon_list: Vec<DaemonInfo>,
    /// The content of `game-event.config.xml`.
    pub game_event_config: GameEventConfig,
    /// The content of `bns.common.config.xml`.
    pub bns_common_config: BnsCommonConfig,
    /// The local address for the NP initial connect message.
    // ❓ The C++ reads it from the connected socket. `Event::Connected` does not have it.
    pub np_local_ip: String,
    /// Makes the STS codec of the NP channel.
    // LIFT: stand-in for the host STS codec (StsMsgSrv64.dll) until the step 3 merge.
    pub sts: fn() -> StsCodec,
}

/// The text of the four config files.
#[derive(Clone, Copy, Debug)]
pub struct ConfigTexts<'a> {
    /// `smartcoupond.config.xml`.
    pub options: &'a str,
    /// `gamed-list.config.xml`. Empty text = the file does not exist.
    pub gamed_list: &'a str,
    /// `game-event.config.xml`.
    pub game_event: &'a str,
    /// `bns.common.config.xml`.
    pub bns_common: &'a str,
}

impl Config {
    /// Makes the config from the text of the files.
    ///
    /// PDB: the read parts of `SmartCouponDaemon::initLog` (0x14F40),
    /// `initialize` (0x150E0) and `initNetwork` (0x155F0).
    ///
    /// On a bad game daemon list the C++ writes a new, empty file
    /// ([`crate::daemon_channel::DAEMON_LIST_XML_TEMPLATE`]) and stops. The
    /// file write is host work.
    pub fn from_xml(
        texts: ConfigTexts<'_>,
        np_local_ip: &str,
        sts: fn() -> StsCodec,
    ) -> Result<Self, ConfigError> {
        let options = SmartCouponConfig::load(texts.options)?;
        Self::from_options(options, texts, np_local_ip, sts)
    }

    /// Makes the config from the options and the text of the three list files.
    /// The function does not read `texts.options`.
    // LIFT: no C++ function. The host has the options in its own config file
    // (`smartcoupon.toml`, the rows of `SmartCouponConfig::_Def`).
    pub fn from_options(
        options: SmartCouponConfig,
        texts: ConfigTexts<'_>,
        np_local_ip: &str,
        sts: fn() -> StsCodec,
    ) -> Result<Self, ConfigError> {
        options.check()?;
        let bns_common_config = load_bns_common_config(texts.bns_common).inspect_err(|_| {
            tracing::error!("[scd], initialize, failed to initialize bns common config");
        })?;
        let mut game_event_config = GameEventConfig::new();
        game_event_config.setup_game_event_list_from_xml(texts.game_event)?;
        game_event_config.dump();
        let daemon_list = parse_daemon_list_xml(texts.gamed_list).inspect_err(|_| {
            tracing::error!(
                world_config_file_name = crate::daemon_channel::GAMED_LIST_CONFIG_FILE,
                "[scd], setup world list fail"
            );
        })?;
        Ok(Self {
            daemon_listener: ListenerId(DAEMON_PORT_ID),
            manage_listener: ListenerId(MANAGE_PORT_ID),
            np_link: LinkId(NP_PORT_ID),
            options,
            daemon_list,
            game_event_config,
            bns_common_config,
            np_local_ip: np_local_ip.to_owned(),
            sts,
        })
    }
}

/// The values of a game event request that go to the database and come back.
// LIFT: the C++ handler keeps these values on its stack while it waits for the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterGameEventLogReq {
    /// The session of the game daemon.
    pub session: SessionId,
    /// PDB: `tid` of the request.
    pub tid: i64,
    /// PDB: `gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `wid`. 0 for an account event.
    pub wid: i16,
    /// PDB: `pcdbid`. 0 for an account event.
    pub pcdbid: i64,
    /// PDB: `gameEventId`.
    pub game_event_id: i32,
    /// Character or account.
    pub event_target_type: EventTargetType,
}

/// A database call. PDB: the static functions of `SmartCouponDB`.
// LIFT: the C++ calls the database on the worker thread and waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// PDB: `SmartCouponDB::RegisterGameEventLog`.
    RegisterGameEventLog {
        /// The request.
        req: RegisterGameEventLogReq,
    },
    /// PDB: `SmartCouponDB::LoadRetryReadyGameEventLogList`.
    LoadRetryReadyGameEventLogList {
        /// The session of the manager daemon.
        session: SessionId,
        /// The `tid` of the request.
        tid: i64,
    },
    /// PDB: `SmartCouponDB::ProcessAccountGameEventLog` or `ProcessCharacterGameEventLog`.
    ProcessGameEventLog {
        /// The event.
        event: GameEventLogEvent,
    },
    /// PDB: `SmartCouponDB::UpdateStatusToProcessFailure`.
    UpdateStatusToProcessFailure {
        /// The event.
        event: GameEventLogEvent,
    },
    /// PDB: `SmartCouponDB::LoadSingleCouponPublication`.
    LoadSingleCouponPublication {
        /// The `tid` of the manager request.
        tid: i64,
        /// The account.
        game_account_id: Id128,
        /// The publication.
        publication_id: i64,
    },
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationSuccess`.
    UpdateStatusToPublicationSuccess {
        /// The publication row.
        publication: PublicationInfo,
        /// The accept id of the NP gateway.
        accept_tid: Option<i64>,
        /// The reply for the manager daemon. It goes out after the update.
        reply: Option<RetryCouponPublicationReply>,
    },
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationFailure`.
    UpdateStatusToPublicationFailure {
        /// The publication row.
        publication: PublicationInfo,
        /// The reply for the manager daemon. It goes out after the update.
        reply: Option<RetryCouponPublicationReply>,
    },
    /// PDB: `SmartCouponDB::LoadGameEventLogList`.
    LoadGameEventLogList,
    /// PDB: `SmartCouponDB::LoadCouponPublicationList`.
    LoadCouponPublicationList,
}

/// The two list files of a reload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReloadLists {
    /// The text of `gamed-list.config.xml`.
    pub gamed_list_xml: String,
    /// The text of `game-event.config.xml`.
    pub game_event_xml: String,
}

/// A message to the core: a job result or a host command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The result of [`Job::RegisterGameEventLog`]: the id of the log row.
    GameEventLogRegistered {
        /// The request.
        req: RegisterGameEventLogReq,
        /// The log id.
        result: Result<i64, DbError>,
    },
    /// The result of [`Job::LoadRetryReadyGameEventLogList`].
    RetryReadyGameEventLogListLoaded {
        /// The session of the manager daemon.
        session: SessionId,
        /// The `tid` of the request.
        tid: i64,
        /// The rows.
        result: Result<Vec<EventLogInfo>, DbError>,
    },
    /// The result of [`Job::ProcessGameEventLog`]: the publications that the event made.
    GameEventLogProcessed {
        /// The event.
        event: GameEventLogEvent,
        /// The publications.
        result: Result<Vec<PublicationInfo>, DbError>,
    },
    /// The result of [`Job::UpdateStatusToProcessFailure`].
    StatusToProcessFailureUpdated {
        /// The event.
        event: GameEventLogEvent,
        /// The result.
        result: Result<(), DbError>,
    },
    /// The result of [`Job::LoadSingleCouponPublication`]: the coupon event id, 0 = no row.
    SingleCouponPublicationLoaded {
        /// The `tid` of the manager request.
        tid: i64,
        /// The account.
        game_account_id: Id128,
        /// The publication.
        publication_id: i64,
        /// The coupon event id.
        result: Result<i32, DbError>,
    },
    /// The result of [`Job::UpdateStatusToPublicationSuccess`] or [`Job::UpdateStatusToPublicationFailure`].
    StatusToPublicationUpdated {
        /// The publication row.
        publication: PublicationInfo,
        /// True = the success update.
        success: bool,
        /// The reply for the manager daemon.
        reply: Option<RetryCouponPublicationReply>,
        /// The result.
        result: Result<(), DbError>,
    },
    /// The result of [`Job::LoadGameEventLogList`].
    GameEventLogListLoaded {
        /// The rows.
        result: Result<Vec<EventLogInfo>, DbError>,
    },
    /// The result of [`Job::LoadCouponPublicationList`].
    CouponPublicationListLoaded {
        /// The rows.
        result: Result<Vec<PublicationInfo>, DbError>,
    },
    /// Host command. PDB: `SmartCouponDaemon::reload` (SmartCouponDaemon 0x15CF0).
    Reload {
        /// The list files. `Some` = the C++ call with one argument.
        lists: Option<ReloadLists>,
        /// The text of `bns.common.config.xml`.
        bns_common_xml: String,
    },
    /// Host command. PDB: `SmartCouponDaemon::cooldown` (SmartCouponDaemon 0x15F20).
    Cooldown,
}

/// The step of the start.
// LIFT: `SmartCouponDaemon::onStart` (0x159E0) waits in each step. The core keeps the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartState {
    /// No `Event::Start` came.
    Idle,
    /// The core waits for the first NP connect.
    WaitNp,
    /// The core waits for `Msg::CouponPublicationListLoaded`.
    LoadPublications,
    /// The core waits for `Msg::GameEventLogListLoaded`.
    LoadEventLogs,
    /// The start is done.
    Running,
    /// The start failed. The core asked for a shutdown.
    Failed,
}

/// PDB: `SmartCouponDaemon`.
#[derive(Debug)]
pub struct SmartCouponDaemon {
    /// PDB: `_config`.
    pub(crate) config: SmartCouponConfig,
    /// PDB: `GameEventConfig` (static).
    pub(crate) game_event_config: GameEventConfig,
    /// PDB: `_serviceAvailable`.
    pub(crate) service_available: bool,
    /// PDB: `_wid`.
    pub(crate) wid: u16,
    /// PDB: `_npChannelMgr`.
    pub(crate) np_channel_mgr: NpServiceChannelManager,
    /// PDB: `_daemonChannelMgr`.
    pub(crate) daemon_channel_mgr: DChannelMgr,
    /// PDB: `_jobMgr`.
    pub(crate) job_mgr: JobManager,
    /// PDB: `_managerSessionHandler`.
    pub(crate) manager_session_handler: ManagerSessionHandler,
    /// PDB: `_managerChannel`.
    pub(crate) manager_channel: Option<ManagerChannel>,
    // LIFT: the fields below have no PDB name. The C++ has globals or host state.
    /// PDB: `g_bnsCommonConfig` (global).
    pub(crate) bns_common_config: Option<BnsCommonConfig>,
    pub(crate) daemon_listener: ListenerId,
    pub(crate) manage_listener: ListenerId,
    pub(crate) np_link: LinkId,
    pub(crate) np_local_ip: String,
    pub(crate) sts: fn() -> StsCodec,
    pub(crate) start_state: StartState,
}

impl Service for SmartCouponDaemon {
    type Config = Config;
    type Msg = Msg;
    type Job = Job;

    /// PDB: `SmartCouponDaemon::initialize` (SmartCouponDaemon 0x150E0) and
    /// `initNetwork` (0x155F0), the parts that are not file or socket work.
    fn new(config: &Config, _shard: ShardInfo) -> Self {
        let mut daemon_channel_mgr = DChannelMgr::default();
        tracing::debug!("[ch-mgr], daemon session manager initialized");
        if !config.daemon_list.is_empty() {
            let _ = daemon_channel_mgr.setup_daemon_list(&config.daemon_list);
        }
        // The C++ copies the low 16 bits of `_serviceWid`.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "C++ cast")]
        let wid = config.options.service_wid as u16;
        Self {
            config: config.options.clone(),
            game_event_config: config.game_event_config.clone(),
            service_available: false,
            wid,
            np_channel_mgr: NpServiceChannelManager::default(),
            daemon_channel_mgr,
            job_mgr: JobManager::default(),
            manager_session_handler: ManagerSessionHandler::default(),
            manager_channel: None,
            bns_common_config: Some(config.bns_common_config.clone()),
            daemon_listener: config.daemon_listener,
            manage_listener: config.manage_listener,
            np_link: config.np_link,
            np_local_ip: config.np_local_ip.clone(),
            sts: config.sts,
            start_state: StartState::Idle,
        }
    }

    fn handle(&mut self, cx: &mut Cx<'_>, event: Event<'_, Msg>) {
        match event {
            Event::Start => self.on_start(cx),
            Event::Accepted {
                session, listener, ..
            } if !self.accept_allowed(listener) => {
                tracing::error!(
                    session = session.raw(),
                    listener = listener.0,
                    "[scd], accept on unknown listener"
                );
                cx.close(session, CloseMode::Abort);
            }
            Event::Accepted {
                session,
                listener,
                peer,
            } => {
                if listener == self.daemon_listener {
                    let _ = self.d_channel_mgr_on_accept(session, peer);
                } else {
                    let _ = self.manager_session_handler_on_accept(session);
                }
            }
            Event::Connected { session, link, first } => {
                if link != self.np_link || !self.np_session_handler_on_connect(cx, link, session, first) {
                    cx.close(session, CloseMode::Abort);
                }
            }
            // The host starts the next connect. PDB: the `reconnect` flag of `NPChannel::Connect`.
            Event::ConnectFailed { link } => tracing::debug!(link = link.0, "[np], connect failed"),
            Event::Packet { session, frame } => self.on_packet(cx, session, frame),
            Event::Closed { session, .. } => {
                if self.daemon_channel_mgr.has_session(session) {
                    self.d_channel_mgr_on_close(session);
                } else if self.manager_session_handler.has_session(session) {
                    self.manager_session_handler_on_close(session);
                } else {
                    let _ = self.np_service_channel_manager_on_close(cx, session);
                }
            }
            Event::Timer { token } => self.on_timer(cx, token),
            Event::Message { from, msg } => self.on_message(cx, from, msg),
            Event::Stop => self.shutdown(),
        }
    }
}

impl SmartCouponDaemon {
    /// PDB: `_serviceAvailable`.
    #[must_use]
    pub const fn service_available(&self) -> bool {
        self.service_available
    }

    /// PDB: `_wid`.
    #[must_use]
    pub const fn wid(&self) -> u16 {
        self.wid
    }

    /// The step of the start.
    #[must_use]
    pub const fn start_state(&self) -> StartState {
        self.start_state
    }

    /// PDB: `_jobMgr`.
    #[must_use]
    pub const fn job_mgr(&self) -> &JobManager {
        &self.job_mgr
    }

    /// PDB: `_daemonChannelMgr`.
    #[must_use]
    pub const fn daemon_channel_mgr(&self) -> &DChannelMgr {
        &self.daemon_channel_mgr
    }

    /// PDB: `_managerChannel`.
    #[must_use]
    pub const fn manager_channel(&self) -> Option<ManagerChannel> {
        self.manager_channel
    }

    /// PDB: `SmartCouponDaemon::SetManagerChannel` (SmartCouponDaemon 0x14DF0).
    pub(crate) const fn set_manager_channel(&mut self, channel: Option<ManagerChannel>) {
        self.manager_channel = channel;
    }

    fn accept_allowed(&self, listener: ListenerId) -> bool {
        listener == self.daemon_listener || listener == self.manage_listener
    }

    /// Stops the start. PDB: `onStart` returns false and the daemon stops.
    fn fail_start(&mut self, cx: &mut Cx<'_>) {
        self.start_state = StartState::Failed;
        cx.out.push(Action::Shutdown);
    }

    /// PDB: `SmartCouponDaemon::onStart` (SmartCouponDaemon 0x159E0), the first step.
    // PARITY: the C++ opens the two listeners at the end of `onStart`. The host opens
    // them before `Event::Start`. A game daemon hello before the end of the start
    // gets SERVICE_NOT_AVAILABLE, so the game daemon sees a refusal, not a closed port.
    fn on_start(&mut self, cx: &mut Cx<'_>) {
        if cx.shard.count != 1 {
            // LIFT: the core has one state for all sessions. It cannot run on more than one shard.
            tracing::error!(count = cx.shard.count, "[scd], the core needs exactly one shard");
            self.fail_start(cx);
            return;
        }
        if self.start_state != StartState::Idle {
            return;
        }
        if self.config.np_enabled {
            if !self.start_np_channel(cx) {
                tracing::error!("[scd], start np fail");
                self.fail_start(cx);
                return;
            }
            self.start_state = StartState::WaitNp;
        } else {
            self.load_unhandled_coupon_publication(cx);
        }
    }

    /// PDB: `SmartCouponDaemon::startNPChannel` (SmartCouponDaemon 0x15F60).
    ///
    /// The C++ waits 6000 ms for the first connect. The core sets a timer
    /// and continues in `np_initial_connect_event` or `on_timer`.
    fn start_np_channel(&mut self, cx: &mut Cx<'_>) -> bool {
        let (program_id, game_code) = match &self.bns_common_config {
            Some(c) => (c.np_program_id, c.np_game_code.as_str()),
            None => (0, ""),
        };
        let setup = NpServiceChannelSetup {
            sts: (self.sts)(),
            ping_token: TimerToken(KIND_NP_PING),
            program_id,
            game_code,
            local_ip: &self.np_local_ip,
            link: self.np_link,
        };
        if !self.np_channel_mgr.initialize(cx.out, setup) {
            tracing::error!("[scd], start np channel fail; initialize np service channel manager fail");
            return false;
        }
        cx.set_timer_in(TimerToken(KIND_NP_START), NP_START_WAIT_MS);
        true
    }

    /// The first NP connect is done.
    ///
    /// PDB: the event that `NPServiceChannelManager::OnConnect` (0x104A0) sets
    /// and `startNPChannel` (0x15F60) waits for.
    pub(crate) fn np_initial_connect_event(&mut self, cx: &mut Cx<'_>) {
        if self.start_state != StartState::WaitNp {
            return;
        }
        cx.out.cancel_timer(TimerToken(KIND_NP_START));
        tracing::info!("[scd], start np channel ok");
        self.load_unhandled_coupon_publication(cx);
    }

    fn on_timer(&mut self, cx: &mut Cx<'_>, token: TimerToken) {
        match token.0 {
            KIND_NP_PING => {
                if let Some(ch) = self.np_channel_mgr.np_serv_channel_mut() {
                    ch.base.on_ping_timer(cx.out, cx.now);
                }
            }
            KIND_NP_START if self.start_state == StartState::WaitNp => {
                tracing::error!("[scd], start np channel fail; wait initiali connect fail");
                tracing::error!("[scd], start np fail");
                self.fail_start(cx);
            }
            _ => {}
        }
    }

    /// PDB: `SmartCouponDaemon::loadUnhandledCouponPublication` (SmartCouponDaemon 0x161A0),
    /// the part before the database call.
    fn load_unhandled_coupon_publication(&mut self, cx: &mut Cx<'_>) {
        tracing::debug!("load unhandled coupon-publication");
        self.start_state = StartState::LoadPublications;
        cx.job(Job::LoadCouponPublicationList);
    }

    /// PDB: `SmartCouponDaemon::loadUnhandledCouponPublication` (SmartCouponDaemon 0x161A0),
    /// the part after the database call.
    fn coupon_publication_list_loaded(
        &mut self,
        cx: &mut Cx<'_>,
        result: Result<Vec<PublicationInfo>, DbError>,
    ) {
        if self.start_state != StartState::LoadPublications {
            return;
        }
        let list = match result {
            Ok(list) => list,
            Err(e) => {
                tracing::error!(
                    db_ret_value = e.db_ret_value,
                    "failed to load coupon-publication-list"
                );
                self.fail_start(cx);
                return;
            }
        };
        tracing::debug!(count = list.len(), "load unhandled coupon-publication");
        for publication in list {
            // BUG(fixed): 0x161A0: the C++ reads the event for the log line after it
            // posted the event. A worker can free it first. Fix: the values are
            // copies. Client sees: same.
            tracing::debug!(
                publication_id = publication.publication_id,
                acc = %publication.game_account_id,
                coupon_event_id = publication.coupon_event_id,
                "post publication event"
            );
            self.send_publication_event_handle_event(
                cx,
                SendPublicationEvent {
                    publication_id: publication.publication_id,
                    game_account_id: publication.game_account_id,
                    coupon_event_id: publication.coupon_event_id,
                    management_tid: 0,
                },
            );
        }
        self.load_unhandled_game_event_log(cx);
    }

    /// PDB: `SmartCouponDaemon::loadUnhandledGameEventLog` (SmartCouponDaemon 0x16050),
    /// the part before the database call.
    fn load_unhandled_game_event_log(&mut self, cx: &mut Cx<'_>) {
        tracing::debug!("load unhandled game-event-log");
        self.start_state = StartState::LoadEventLogs;
        cx.job(Job::LoadGameEventLogList);
    }

    /// PDB: `SmartCouponDaemon::loadUnhandledGameEventLog` (SmartCouponDaemon 0x16050),
    /// the part after the database call, and the end of `onStart` (0x159E0).
    fn game_event_log_list_loaded(&mut self, cx: &mut Cx<'_>, result: Result<Vec<EventLogInfo>, DbError>) {
        if self.start_state != StartState::LoadEventLogs {
            return;
        }
        let list = match result {
            Ok(list) => list,
            Err(e) => {
                tracing::error!(db_ret_value = e.db_ret_value, "failed to load GameEventLogList");
                self.fail_start(cx);
                return;
            }
        };
        tracing::debug!(count = list.len(), "load unhandled game-event-log");
        if !list.is_empty() {
            let _ = self.game_event_manager_post_game_event_log_list(cx, &list);
        }
        tracing::info!("[scd], open managed port ok");
        self.service_available = true;
        self.start_state = StartState::Running;
    }

    /// Gives a packet to the handler of its session.
    // LIFT: BloodLib gives each port its own session handler. The core finds the handler from the session.
    // ❓ A handler that returns false: the BloodLib session code is not in the lift.
    // The core closes the session (graceful), as the other lifted daemons do.
    fn on_packet(&mut self, cx: &mut Cx<'_>, session: SessionId, frame: contract::Frame<'_>) {
        let ok = if self.daemon_channel_mgr.has_session(session) {
            self.d_channel_mgr_packet_handler(cx, session, frame)
        } else if self.manager_session_handler.has_session(session) {
            self.manager_session_handler_packet_handler(cx, session, frame)
        } else if self
            .np_channel_mgr
            .np_serv_channel()
            .and_then(|ch| ch.base.session())
            == Some(session)
        {
            // PDB: `RawPacketBufferHandler`: `frame.cmd` is the packet size, not a command.
            self.np_service_channel_packet(cx, frame.body);
            true
        } else {
            tracing::error!(
                session = session.raw(),
                cmd = frame.cmd,
                "[scd], packet of unknown session"
            );
            false
        };
        if !ok {
            cx.close(session, CloseMode::Graceful);
        }
    }

    fn on_message(&mut self, cx: &mut Cx<'_>, from: Origin, msg: Msg) {
        // A job result must come from the job runner. A command must come from the host.
        let command = matches!(msg, Msg::Reload { .. } | Msg::Cooldown);
        let allowed = match from {
            Origin::Job => !command,
            Origin::Host => command,
            Origin::Shard(_) => false,
        };
        if !allowed {
            tracing::error!(from = ?from, "[scd], message from a wrong origin");
            return;
        }
        match msg {
            Msg::GameEventLogRegistered { req, result } => self.game_event_log_registered(cx, req, result),
            Msg::RetryReadyGameEventLogListLoaded { session, tid, result } => {
                self.retry_ready_game_event_log_list_loaded(cx, session, tid, result);
            }
            Msg::GameEventLogProcessed { event, result } => self.game_event_log_processed(cx, event, result),
            Msg::StatusToProcessFailureUpdated { event, result } => {
                Self::status_to_process_failure_updated(&event, result);
            }
            Msg::SingleCouponPublicationLoaded {
                tid,
                game_account_id,
                publication_id,
                result,
            } => self.single_coupon_publication_loaded(
                cx,
                RetryCouponPublicationEvent {
                    tid,
                    game_account_id,
                    publication_id,
                },
                result,
            ),
            Msg::StatusToPublicationUpdated {
                publication,
                success,
                reply,
                result,
            } => self.status_to_publication_updated(cx, &publication, success, reply, result),
            Msg::GameEventLogListLoaded { result } => self.game_event_log_list_loaded(cx, result),
            Msg::CouponPublicationListLoaded { result } => self.coupon_publication_list_loaded(cx, result),
            Msg::Reload {
                lists,
                bns_common_xml,
            } => self.reload(lists.as_ref(), &bns_common_xml),
            Msg::Cooldown => self.cooldown(),
        }
    }

    /// PDB: `SmartCouponDaemon::shutdown` (SmartCouponDaemon 0x15AD0).
    fn shutdown(&mut self) {
        self.daemon_channel_mgr.finalize();
        self.job_mgr.clear();
    }

    /// PDB: `SmartCouponDaemon::reload` (SmartCouponDaemon 0x15CF0).
    ///
    /// | Step | On failure |
    /// | --- | --- |
    /// | game daemon list (`lists` only) | log, stop |
    /// | game event list (`lists` only) | stop |
    /// | bns common config | log |
    // PARITY: the C++ gets file names and reads the files. The host reads them
    // and gives the text. The "invalid argument" guard for no argument is host work.
    fn reload(&mut self, lists: Option<&ReloadLists>, bns_common_xml: &str) {
        tracing::debug!("reload start");
        if let Some(lists) = lists {
            if !self
                .daemon_channel_mgr
                .setup_daemon_list_from_xml(&lists.gamed_list_xml)
            {
                tracing::error!(
                    gamed_config_file_name = crate::daemon_channel::GAMED_LIST_CONFIG_FILE,
                    "setup gamed list fail"
                );
                return;
            }
            if self
                .game_event_config
                .setup_game_event_list_from_xml(&lists.game_event_xml)
                .is_err()
            {
                return;
            }
        }
        tracing::info!("[scd], bns common config reloading...");
        match reload_bns_common_config(&mut self.bns_common_config, bns_common_xml) {
            Err(_) => tracing::error!("[scd], bns common config reload fail"),
            Ok(false) => tracing::info!("[scd], bns common config reload complete, not changed"),
            Ok(true) => {
                if let Some(config) = &self.bns_common_config {
                    config.dump();
                }
                tracing::info!("[scd], bns common config reload complete, done");
            }
        }
        tracing::debug!("reload success");
    }

    /// PDB: `SmartCouponDaemon::cooldown` (SmartCouponDaemon 0x15F20).
    fn cooldown(&mut self) {
        self.service_available = false;
        tracing::info!("cooldowned");
    }
}
