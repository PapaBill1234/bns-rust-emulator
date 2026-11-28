//! The LobbyDaemon core. C++ directory: `src/Server/LobbyDaemon`.
//!
//! The core has no socket, no clock, no lock and no thread. See `STYLE.md` for the
//! choices and the patterns of this crate.

#![forbid(unsafe_code)]

pub mod abandon_charge_job;
pub mod account_inventory;
pub mod account_inventory_channel;
pub mod account_inventory_lobby_packet_handler;
pub mod auction_escrow;
pub mod banned_word;
pub mod bl_daemon_info;
pub mod cancel_wait_character_deletion_job;
pub mod character;
pub mod character_ops;
pub mod character_seam;
pub mod cli_session;
pub mod cli_session_charge;
pub mod cli_session_ext;
pub mod cli_session_service;
pub mod cli_session_table;
pub mod cool_down;
pub mod create_character_job;
pub mod delete_character_job;
pub mod end_wait_game_world_job;
pub mod enter_game_world_job;
pub mod extend_jumping_character_creation_quota_job;
pub mod fsd_showcase_record;
pub mod game_time_schedule;
pub mod game_world;
pub mod gamed_channel;
pub mod gamed_channel_stub;
pub mod get_charge_info_job;
pub mod get_goods_count_job;
pub mod get_lobby_service_item_job;
pub mod giveup_wait_game_world_job;
pub mod grade_service;
pub mod info_gate_channel;
pub mod init_cli_session_wlobby_token_job;
pub mod init_cli_session_wnp_token_job;
pub mod kick_job;
pub mod leave_game_world_job;
pub mod list_goods_job;
pub mod list_lobby_service_item_job;
pub mod lobby_config;
pub mod lobby_daemon_np;
pub mod lobby_daemon_start;
pub mod lobby_db;
pub mod lobby_db_call;
pub mod lobby_game_account_data_handler;
pub mod lobby_game_data_handler;
pub mod lobby_game_guild_handler;
pub mod lobby_game_job_handler;
pub mod lobby_game_other_handler;
pub mod lobby_game_packet_handler;
pub mod lobby_game_pcid_handler;
pub mod lobby_game_world_handler;
pub mod lobby_gate_channel;
pub mod lobby_gate_channel_send;
pub mod lobby_job;
pub mod lobby_lobby_gate_packet_handler;
pub mod lobby_locale;
pub mod lobby_predefine;
pub mod lobby_service;
pub mod lobby_token;
pub mod logout_in_game_world_job;
pub mod logout_job;
pub mod manage_channel;
pub mod membership_mileage;
pub mod mileage;
pub mod np_lobby_charge_handler;
pub mod np_lobby_message_handler;
pub mod np_register_service;
pub mod np_service_channel;
pub mod post_office_channel;
pub mod recover_pc_job;
pub mod rule_set;
pub mod second_password_get_status_job;
pub mod second_password_is_verified_job;
pub mod service_items;
pub mod start_charge_job;
pub mod start_cli_session_wlobby_token_job;
pub mod start_cli_session_wnp_token_job;
pub mod stop_charge_job;
pub mod take_goods_job;
pub mod time_based_play_season_schedule;
pub mod transaction_channel;
pub mod try_enter_game_world_job;
pub mod wait_queue;

use contract::service::{CloseReason, Origin};
use contract::{Address, CloseMode, Cx, Event, LinkId, ListenerId, Service, SessionId, ShardId, ShardInfo};

use crate::cli_session::{CliSession, Presence};
use crate::cli_session_table::{CliSessionIndex, CliSessionTable};
use crate::cool_down::{CoolDown, CoolDownMsg, KIND_COOL_DOWN};
use crate::kick_job::{Demander, KickJob};
use crate::lobby_gate_channel::{LobbyGateChannel, LobbyGateChannelManager};
use crate::lobby_job::{
    CliSessionJob, CliSessionJobKind, JobCx, LobbyJobManager, TaskParam, shard_key, shard_of_key,
};
use crate::lobby_lobby_gate_packet_handler::GateRequest;
use crate::lobby_token::{Kind, LobbyTokenDesk};
use crate::manage_channel::{ManageMsg, ManageSessions};
use crate::np_service_channel::{
    NpConfig, NpLink, NpLobbyJobTransaction, NpMessage, NpSend, NpServiceChannelManager,
};
use bloodlib::string_util::Id128;

// LIFT: no PDB name for the constants. The values are the C++ port ids: the first argument of
// `Network::OpenPort` in `LobbyDaemon::initNetwork` (`LobbyDaemon.cpp`).
/// PDB: `Network::OpenPort(5, _worldPort, ..)`. The id of the `world-port` listener.
pub const GAMED_LISTENER: ListenerId = ListenerId(5);
/// PDB: `Network::OpenPort(4, _lobbyGatePort, ..)`. The id of the `lobby-gate-port` listener.
pub const LOBBY_GATE_LISTENER: ListenerId = ListenerId(4);
/// PDB: `Network::OpenPort(1, _managePort, ..)`. The id of the `manage-port` listener.
pub const MANAGE_LISTENER: ListenerId = ListenerId(1);
/// PDB: `Network::OpenPort(6, _infoGatePort, ..)`. The id of the `info-gate-port` listener.
pub const LOBBY_INFO_GATE_LISTENER: ListenerId = ListenerId(6);
/// PDB: `Network::OpenPort(2, 0, ..)` with `NPChannel::_sessionHandler`. The id of the `np-port` link.
pub const NP_GAME_SERVICE_LINK: LinkId = LinkId(2);
/// PDB: `Network::OpenPort(7, 0, ..)` with `_postOfficeSessionHandler`. The id of the `post-office-port` link.
pub const POST_OFFICE_LINK: LinkId = LinkId(7);
/// PDB: `Network::OpenPort(3, 0, ..)` with `_accountInventorySessionHandler`. The id of the
/// `account-inventory-port` link.
pub const ACCOUNT_INVENTORY_LINK: LinkId = LinkId(3);

/// The config of the LobbyDaemon. PDB: `LobbyConfig`, the fields that the ported code reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The listener for the LobbyGates. PDB: `LobbyConfig::_lobbyGatePort`.
    pub lobby_gate_listener: ListenerId,
    /// The listener for the game daemons. PDB: `LobbyConfig::_worldPort`.
    pub gamed_listener: ListenerId,
    /// The listener for the lobby info gates. PDB: `LobbyConfig::_infoGatePort`.
    pub lobby_info_gate_listener: ListenerId,
    /// PDB: `LobbyConfig::_useInfoGate`. False = the core closes each session of the info gate listener.
    pub use_info_gate: bool,
    /// PDB: `LobbyConfig::_reservedMinInfoGateWidRange`.
    pub reserved_min_info_gate_wid_range: i16,
    /// PDB: `LobbyConfig::_reservedMaxInfoGateWidRange`.
    pub reserved_max_info_gate_wid_range: i16,
    /// PDB: `LobbyDaemon::_daemonInfoTable`. The info gate and gamed hellos read it.
    pub daemon_info_table: bl_daemon_info::BLDaemonInfoTable,
    /// The listener for the manage tool. PDB: `LobbyConfig::_managePort`.
    pub manage_listener: ListenerId,
    /// The link to the account inventory daemon. Not ported: the core closes the session.
    pub account_inventory_link: LinkId,
    /// The link to the post office daemon. Only shard 0 uses it.
    pub post_office_link: LinkId,
    /// PDB: `LobbyConfig::_enableAuctionEscrowService`. True = shard 0 connects to the post office daemon. The NP
    /// part reads the copy in `NpConfig`.
    pub enable_auction_escrow_service: bool,
    /// PDB: `LobbyConfig::_enableGameTimeSchedule`. True = each shard has a `GameTimeScheduler`.
    pub enable_game_time_schedule: bool,
    /// The link to the NP game service. Only shard 0 uses it.
    pub np_game_service_link: LinkId,
    /// PDB: `LobbyConfig::_reservedMinLobbyGateWidRange`.
    pub reserved_min_lobby_gate_wid_range: i16,
    /// PDB: `LobbyConfig::_reservedMaxLobbyGateWidRange`.
    pub reserved_max_lobby_gate_wid_range: i16,
    /// PDB: `LobbyConfig::_reservedMinGameWorldWidRange`.
    pub reserved_min_game_world_wid_range: i16,
    /// PDB: `LobbyConfig::_reservedMaxGameWorldWidRange`.
    pub reserved_max_game_world_wid_range: i16,
    /// PDB: `LobbyDaemon::_timeZoneBias`. The host reads it from the system one time.
    pub time_zone_bias: i16,
    /// PDB: `LobbyConfig::_useGrade`.
    pub use_grade: bool,
    /// PDB: `LobbyConfig::_useGradeLevel`.
    pub use_grade_level: bool,
    /// PDB: `LobbyConfig::_enableReloadGradeWhileReturnToLobby`.
    pub enable_reload_grade_while_return_to_lobby: bool,
    /// PDB: `LobbyConfig::_gradeLevelGroupId`.
    pub grade_level_group_id: i32,
    /// PDB: `LobbyConfig::_gameGradeKeyForGetLevel`.
    pub game_grade_key_for_get_level: i32,
    /// PDB: `LobbyConfig::_lobbyTokenLifeTime`. Milliseconds.
    pub lobby_token_life_time: u64,
    /// The NP part. `None` = no NP channel.
    pub np: Option<NpConfig>,
    /// PDB: `LobbyConfig::_lobbyJobTransactionLifeTime`. Milliseconds.
    pub lobby_job_transaction_life_time: i32,
    /// PDB: `LobbyConfig::_worldId`. The account inventory hello sends it.
    pub world_id: i16,
    /// PDB: `LobbyConfig::_timerInterval`. Milliseconds.
    pub timer_interval: u64,
    /// The rows of `GameWorldRegistry::Setup`. `None` = the host has no database (the registry stays empty).
    pub game_worlds: Option<game_world::GameWorldRows>,
    /// PDB: `LobbyConfig::_worldInfoListUpdatePeriod` (`"world-info-list-update-period"`, default 5000).
    /// Milliseconds.
    pub world_info_list_update_period: i32,
    /// PDB: `LobbyConfig::_gameMileageEffectiveDurationInDays` (`"game-mileage-effective-duration-in-days"`). The
    /// gamed hello ok sends it. 0 = no limit.
    pub game_mileage_effective_duration_in_days: i32,
    /// The keys of the character jobs, with `use-account-inventory`. See [`character_seam::CharacterConfig`].
    pub character: character_seam::CharacterConfig,
    /// The guild name keys. See [`lobby_game_data_handler::GuildNameConfig`].
    pub guild_name: lobby_game_data_handler::GuildNameConfig,
    /// PDB: `LobbyConfig::_applyCharge` (`apply-charge`).
    pub apply_charge: bool,
    /// PDB: `LobbyConfig::_permitEnterWorldInChangeCharacterAppearance`
    /// (`permit-enter-world-in-change-character-appearance`).
    pub permit_enter_world_in_change_character_appearance: bool,
    /// PDB: `LobbyConfig::_enableFriendMessageNotification` (`enable-friend-message-notification`).
    pub enable_friend_message_notification: bool,
    /// PDB: `LobbyConfig::_friendMessageRecipientAppIdList` (`friend-message-recipient-app-id-list`). The host
    /// parses the text in `LobbyConfig::Check`.
    pub friend_message_recipient_app_ids: Vec<Id128>,
    /// The rows of `ContentsRule.lobbyd.config.xml`. See [`lobby_config::ContentsRuleValues`].
    pub contents_rule: lobby_config::ContentsRuleValues,
    /// PDB: `LobbyDaemon::_bannedWordFilter`. The host loads `BnSFilterName.txt` from `data-path`. `None` = null:
    /// each name check then fails with `SWF_ERROR`.
    pub banned_word_filter: Option<banned_word::SharedBannedWordFilter>,
    /// PDB: `BnsCommonConfig::Config`. The host loads `bns.common.config.xml` at step 1 of
    /// `LobbyDaemon::initialize` (0x9b300). `None` = null: only the tests start with no file.
    pub bns_common_config: Option<shared::bns_common_config_definition::BnsCommonConfig>,
    /// PDB: `LobbyDaemon::_localeset`. The host makes it from `support-languages` with
    /// [`lobby_locale::LobbyLocaleSet::initialize`]. Empty = no locale: each name check then fails.
    pub localeset: lobby_locale::LobbyLocaleSet,
}

/// A message between shards, or from the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// A LobbyGate did its hello on the sender shard. Each shard adds it to its gate directory.
    LobbyGateUp {
        /// The gate.
        channel: LobbyGateChannel,
    },
    /// The session of a LobbyGate closed. Each shard removes it from its gate directory.
    LobbyGateDown {
        /// The wid of the gate.
        wid: i16,
        /// The session that closed.
        session: SessionId,
    },
    /// A request of a gate for a cli-session of the receiver shard.
    LobbyGate {
        /// The gate that sent the request.
        lgate: LobbyGateChannel,
        /// The request.
        req: GateRequest,
    },
    /// A frame `[cmd][body]` for a gate session of the receiver shard.
    GateFrame {
        /// The gate session.
        session: SessionId,
        /// The frame.
        frame: Vec<u8>,
    },
    /// LIFT: starts a `KickJob`. The C++ callers (the NP side and the manage side) are not ported. The host or a
    /// later link module posts this message.
    Kick {
        /// The session to kick.
        clikey: u64,
        /// PDB: `KickJob::_kickReason`.
        kick_reason: i32,
        /// PDB: `KickJob::_demander`.
        demander: Option<Demander>,
    },
    /// The result of a [`Job::LobbyDb`]. The handler gives it to the job that waits.
    LobbyDbDone {
        /// The job that waits.
        reply: lobby_db_call::DbReply,
        /// The result of the call.
        outcome: lobby_db_call::DbOutcome,
    },
    /// LIFT: a message for the NP channel from a job on another shard. Shard 0 sends it.
    NpSend(Box<NpSend>),
    /// LIFT: an NP response for a job of the receiver shard. PDB: the `ExecuteW` call of the NP handlers.
    NpExecute {
        /// The job.
        jobid: u64,
        /// The task.
        task: i32,
        /// The NP message.
        msg: Box<NpMessage>,
        /// The handler text for the fail log.
        what: &'static str,
    },
    /// LIFT: an NP transaction of a job of the receiver shard expired. PDB: `NPLobbyJobTransaction::Expire`.
    NpExpire(NpLobbyJobTransaction),
    /// LIFT: an NP message for an account of the receiver shard.
    NpHandle(Box<NpMessage>),
    /// The manage work of another shard. See `manage_channel`.
    Manage(ManageMsg),
    /// The cooldown work. See `cool_down`.
    CoolDown(CoolDownMsg),
    /// LIFT: a send to the account inventory channel of shard 0.
    AccountInventorySend(Box<account_inventory_channel::AccountInventorySend>),
    /// LIFT: an account inventory transaction of this shard is out of time.
    AccountInventoryExpire(transaction_channel::LobbyJobTransaction),
    /// LIFT: a post office response of shard 0 for a job of this shard. See
    /// `LobbyDaemon::post_office_execute`.
    PostOfficeExecute {
        /// The job id.
        tid: u64,
        /// The task.
        task: i32,
        /// The param.
        ack: post_office_channel::PostOfficeAck,
    },
    /// LIFT: a gamed response for a job of this shard. The shard of the gamed session sends it. See
    /// `LobbyDaemon::gamed_execute`.
    GamedExecute {
        /// The job id.
        tid: u64,
        /// The task.
        task: i32,
        /// The param.
        ack: lobby_game_job_handler::GamedAck,
    },
    /// LIFT: a gamed request that looks for a cli session by pc-id. It goes from shard to shard until one shard
    /// has the pc-id. See `LobbyDaemon::gamed_pcid_route`.
    GamedPcid {
        /// The wid of the gamed.
        wid: i16,
        /// The pc-id.
        pcid: u64,
        /// The shards that looked, the receiver included.
        hops: u16,
        /// The work after the look-up.
        req: lobby_game_pcid_handler::GamedPcidReq,
    },
    /// LIFT: a gamed enter world request for the shard of the token key. See
    /// `LobbyDaemon::gamed_enter_world`.
    GamedEnterWorld(lobby_game_world_handler::EnterWorldReq),
    /// LIFT: the result of a [`Job::GamedDbReply`]. See `lobby_game_data_handler`.
    GamedDbDone {
        /// The reply step of the handler.
        reply: Box<lobby_game_data_handler::GamedDbReply>,
        /// The result of the call.
        outcome: lobby_db_call::DbOutcome,
    },
    /// LIFT: an account inventory response for a job of this shard.
    AccountInventoryExecute {
        /// The job id.
        tid: u64,
        /// The task.
        task: i32,
        /// The param.
        ack: Box<account_inventory_lobby_packet_handler::AccountInventoryAck>,
    },
    /// LIFT: a goods inventory notify for an account of this shard.
    AccountInventoryNotify(Box<account_inventory_lobby_packet_handler::AccountInventoryNotify>),
    /// An info gate did its hello on the sender shard. Each shard adds it to its info gate directory.
    InfoGateUp {
        /// The gate.
        channel: info_gate_channel::InfoGateChannel,
    },
    /// The session of an info gate closed. Each shard removes it from its info gate directory.
    InfoGateDown {
        /// The wid of the gate.
        wid: i16,
        /// The session that closed.
        session: SessionId,
    },
    /// An `AuthTokenReq` of an info gate for a cli-session of the receiver shard.
    InfoGateAuthToken {
        /// The gate that sent the request.
        channel: info_gate_channel::InfoGateChannel,
        /// The request.
        req: proto::lobby_info_gate::LobbyInfoGateAuthTokenReq,
    },
    /// A gamed did its hello on the sender shard. Each shard adds it to its gamed directory.
    GamedUp {
        /// The gamed.
        channel: gamed_channel::GamedChannel,
    },
    /// The session of a gamed closed. Each shard removes it and sets the world to not live.
    GamedDown {
        /// The wid of the gamed.
        wid: i16,
        /// The session that closed.
        session: SessionId,
    },
    /// A gamed sent its service open notify. Each shard sets the world to live.
    GameWorldOpen {
        /// The wid of the world.
        wid: i16,
    },
    /// LIFT: `SharedChannel::Close` for a session of the receiver shard.
    CloseSession {
        /// The session.
        session: SessionId,
    },
}

/// Blocking work for the job pool. `lobby_db` runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// PDB: `LobbyDB::UpdateLastLogout` (LobbyDaemon 0xa1580).
    UpdateLastLogout {
        /// The account.
        game_account_id: Id128,
        /// PDB: `GameAccount::_botScore`.
        bot_score: i32,
    },
    /// PDB: `LobbyDB::UpdateLastPlayEnd` (LobbyDaemon 0xa5690).
    UpdateLastPlayEnd {
        /// The character.
        pcid: u64,
    },
    /// The `LobbyDB` calls of the character and guild code. See [`lobby_db_call::LobbyDbCall`].
    LobbyDb {
        /// The job that waits for the result. `None` = no answer.
        reply: Option<lobby_db_call::DbReply>,
        /// The call.
        call: lobby_db_call::LobbyDbCall,
    },
    /// LIFT: the `LobbyDB` call of a gamed guild notify handler. The job pool writes the handler log after the
    /// call. See [`lobby_game_guild_handler`].
    GamedDb {
        /// The call.
        call: lobby_db_call::LobbyDbCall,
        /// The log fields of the handler.
        log: lobby_game_guild_handler::GamedDbLog,
    },
    /// LIFT: the `LobbyDB` call of a gamed handler that sends a reply. The job pool gives the result back as
    /// [`Msg::GamedDbDone`]. See [`lobby_game_data_handler`].
    GamedDbReply {
        /// The call.
        call: lobby_db_call::LobbyDbCall,
        /// The reply step of the handler.
        reply: Box<lobby_game_data_handler::GamedDbReply>,
    },
}

/// LIFT: the parts of the daemon that the session code and the job code use. The C++ reads them from
/// `LobbyDaemon::_instance`.
pub struct Env<'a, 'c> {
    /// The context of the event.
    pub cx: &'a mut Cx<'c, Msg, Job>,
    /// The config.
    pub config: &'a Config,
    /// The indexes of the session table.
    pub index: &'a mut CliSessionIndex,
    /// The gate directory.
    pub gates: &'a LobbyGateChannelManager,
    /// The way to the NP channel.
    pub np: NpLink<'a>,
    /// The way to the account inventory channel.
    pub acciv: account_inventory_channel::AccountInventoryLink<'a>,
    /// The token desk and the gamed directory of the shard.
    pub world: WorldLink<'a>,
}

/// LIFT: the game world parts that the world jobs use: `LobbyDaemon::_tokenDesk` and `LobbyDaemon::_gamedchmgr`.
/// No PDB name.
pub struct WorldLink<'a> {
    /// PDB: `LobbyDaemon::_tokenDesk`. The tokens of the sessions of this shard.
    pub tokens: &'a mut LobbyTokenDesk,
    /// PDB: `LobbyDaemon::_gamedchmgr`.
    pub gamedchmgr: &'a gamed_channel::GamedChannelManager,
    /// PDB: `LobbyDaemon::_gameTimeScheduler`. `CliSession::logout` releases the scheduled end time in it.
    pub game_time_scheduler: &'a mut Option<game_time_schedule::GameTimeScheduler>,
}

impl<'a> WorldLink<'a> {
    /// Makes the link.
    pub const fn new(
        tokens: &'a mut LobbyTokenDesk,
        gamedchmgr: &'a gamed_channel::GamedChannelManager,
        game_time_scheduler: &'a mut Option<game_time_schedule::GameTimeScheduler>,
    ) -> Self {
        Self {
            tokens,
            gamedchmgr,
            game_time_scheduler,
        }
    }

    /// A shorter borrow of the same link.
    pub const fn reborrow(&mut self) -> WorldLink<'_> {
        WorldLink {
            tokens: &mut *self.tokens,
            gamedchmgr: self.gamedchmgr,
            game_time_scheduler: &mut *self.game_time_scheduler,
        }
    }
}

impl Env<'_, '_> {
    /// PDB: `_time64(nullptr)`: the UTC time in seconds.
    #[must_use]
    pub fn unix_now(&self) -> i64 {
        self.cx.wall.0
    }
}

/// PDB: `LobbyDaemon`. One instance for each shard.
#[derive(Debug)]
pub struct LobbyDaemon {
    /// PDB: `LobbyDaemon::_config`.
    pub(crate) config: Config,
    /// The shard of this instance.
    pub(crate) shard: ShardInfo,
    /// PDB: `LobbyDaemon::_lgatechmgr`. Each shard has all gates.
    pub(crate) lgatechmgr: LobbyGateChannelManager,
    /// PDB: `LobbyDaemon::_clisessionMgr`. Each shard has only its sessions.
    pub(crate) clisessions: CliSessionTable,
    /// PDB: `LobbyDaemon::_jobMgr`.
    pub(crate) job_mgr: LobbyJobManager,
    /// PDB: `LobbyDaemon::_tokenDesk`.
    pub(crate) token_desk: LobbyTokenDesk,
    /// PDB: `LobbyDaemon::_npServchmgr`. Only shard 0 has a channel.
    pub(crate) npservchmgr: NpServiceChannelManager,
    /// PDB: the static counter of `GenerateClikey` (LobbyDaemon 0x993c0).
    clikey_seed: u64,
    /// The manage sessions of this shard. PDB: `LobbyDaemon::_manageSessionHandler` and the session channels.
    pub(crate) manage: ManageSessions,
    /// PDB: `GCoolDown`. Only the home shard uses it.
    pub(crate) cool_down: CoolDown,
    /// PDB: `LobbyDaemon::_acciv`. Only shard 0 has it.
    pub(crate) acciv: Option<account_inventory_channel::AccountInventoryChannel>,
    /// PDB: `LobbyDaemon::_gameWorldRegistry`. Each shard has a copy.
    pub(crate) game_world_registry: game_world::GameWorldRegistry,
    /// PDB: `LobbyDaemon::_gameWorldReporter`. Only shard 0 starts it.
    pub(crate) game_world_reporter: game_world::GameWorldReporter,
    /// PDB: `LobbyDaemon::_infogatechmgr`. `None` = null (`_useInfoGate` is false). Each shard has all gates.
    pub(crate) infogatechmgr: Option<info_gate_channel::InfoGateChannelManager>,
    /// PDB: `LobbyDaemon::_gamedchmgr`. Each shard has all gameds.
    pub(crate) gamedchmgr: gamed_channel::GamedChannelManager,
    /// LIFT: the sessions of the gamed listener of this shard and their addresses. PDB: `Session::_connection`.
    pub(crate) gamed_peers: Vec<(SessionId, std::net::SocketAddr)>,
    /// PDB: `LobbyDaemon::_timeBasedPlaySeasonSchedule`.
    pub(crate) time_based_play_season_schedule: time_based_play_season_schedule::TimeBasedPlaySeasonSchedule,
    /// PDB: `LobbyDaemon::_currentRandomStoreInitSchedule`.
    pub(crate) current_random_store_init_schedule:
        lobby_game_packet_handler::RandomStoreInitializationSchedule,
    /// PDB: `LobbyDaemon::_gameTimeScheduler`. `new` makes it when [`Config::enable_game_time_schedule`] is set.
    pub(crate) game_time_scheduler: Option<game_time_schedule::GameTimeScheduler>,
    /// PDB: `LobbyDaemon::_postOfficeChannel`. Only shard 0 has it, when `enable_auction_escrow_service` is set.
    pub(crate) postoffice: Option<post_office_channel::PostOfficeChannel>,
    /// LIFT: the result of the world part of `LobbyDaemon::init`. On false, `on_start` stops the daemon.
    pub(crate) init_ok: bool,
    /// LIFT: the config and the parts that the gamed data handlers read. See `lobby_game_data_handler`.
    pub(crate) gamed_seam: lobby_game_data_handler::GamedSeam,
    /// LIFT: the config keys that `TryEnterGameWorldJob` reads. See `try_enter_game_world_job`.
    pub(crate) try_enter_seam: try_enter_game_world_job::TryEnterGameWorldSeam,
}

impl Service for LobbyDaemon {
    type Config = Config;
    type Msg = Msg;
    type Job = Job;

    fn new(config: &Config, shard: ShardInfo) -> Self {
        let mut this = Self {
            config: config.clone(),
            shard,
            lgatechmgr: LobbyGateChannelManager::default(),
            clisessions: CliSessionTable::initialize(
                config.reserved_min_lobby_gate_wid_range,
                config.reserved_max_lobby_gate_wid_range,
                config.reserved_min_game_world_wid_range,
                config.reserved_max_game_world_wid_range,
            ),
            job_mgr: LobbyJobManager::initialize(shard.id),
            token_desk: LobbyTokenDesk::new(config.lobby_token_life_time, shard.id),
            npservchmgr: NpServiceChannelManager::default(),
            clikey_seed: 0,
            manage: ManageSessions::default(),
            cool_down: CoolDown::default(),
            acciv: None,
            game_world_registry: game_world::GameWorldRegistry::new(),
            game_world_reporter: game_world::GameWorldReporter::default(),
            infogatechmgr: None,
            gamedchmgr: gamed_channel::GamedChannelManager::new(),
            gamed_peers: Vec::new(),
            time_based_play_season_schedule:
                time_based_play_season_schedule::TimeBasedPlaySeasonSchedule::new(),
            current_random_store_init_schedule:
                lobby_game_packet_handler::RandomStoreInitializationSchedule::default(),
            game_time_scheduler: config.enable_game_time_schedule.then(|| {
                // PDB: the `_enableGameTimeSchedule` step of `LobbyDaemon::initialize` (LobbyDaemon 0x9b300).
                let mut scheduler = game_time_schedule::GameTimeScheduler::new();
                let _ = scheduler.initialize();
                scheduler
            }),
            postoffice: None,
            init_ok: true,
            gamed_seam: lobby_game_data_handler::GamedSeam::from_config(config),
            try_enter_seam: try_enter_game_world_job::TryEnterGameWorldSeam::from_config(config),
        };
        this.init_ok = this.setup_game_worlds() && this.setup_gamed() && this.setup_info_gate();
        this
    }

    fn handle(&mut self, cx: &mut Cx<'_, Msg, Job>, event: Event<'_, Msg>) {
        match event {
            Event::Timer { token } if token.0 >> 56 == KIND_COOL_DOWN >> 56 => {
                self.cool_down_handle_event(cx)
            }
            Event::Start => {
                let _ = self.on_start(cx);
            }
            Event::Stop => {}
            Event::Timer { token } if token == game_world::GAME_WORLD_REPORTER_TIMER => {
                self.game_world_reporter_handle_event(cx);
            }
            Event::Timer { token } if token == game_time_schedule::GAME_TIME_SCHEDULER_TIMER => {
                let _ = self.game_time_scheduler_handle_event(cx);
            }
            Event::Timer { token } => {
                if !self.on_np_timer(cx, token)
                    && !self.on_account_inventory_timer(cx, token)
                    && !self.on_post_office_timer(cx, token)
                {
                    tracing::debug!(token = token.0, "unknown timer");
                }
            }
            Event::Accepted {
                session,
                listener,
                peer,
            } => {
                if listener == self.config.lobby_gate_listener {
                    // PDB: `LobbyGateChannelManager::OnAccept` (LobbyDaemon 0xc0f20).
                    // BUG(fixed): 0xc0f20: the C++ reads `session->_connection` with no null check. Fix: the
                    // event always has the session and the address. Client sees: same.
                    tracing::debug!(
                        session_id = session.raw(),
                        ip_address = %peer.ip(),
                        port = peer.port(),
                        "[lobby-gate], accept session"
                    );
                } else if listener == self.config.manage_listener {
                    self.manage_session_handler_on_accept(session);
                } else if listener == self.config.gamed_listener {
                    self.gamed_on_accept(session, peer);
                } else if listener == self.config.lobby_info_gate_listener && self.infogatechmgr.is_some() {
                    self.info_gate_on_accept(session, peer);
                } else {
                    // LIFT: this side is not ported. A session that stays open would look like a service.
                    tracing::error!(
                        session_id = session.raw(),
                        listener = listener.0,
                        "listener not ported; close"
                    );
                    cx.close(session, CloseMode::Graceful);
                }
            }
            Event::Connected { session, link, first }
                if link == self.config.np_game_service_link
                    && self.npservchmgr.game_serv_channel.is_some() =>
            {
                if !self.on_np_connected(cx, link, session, first) {
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Connected { session, link, .. }
                if link == self.config.account_inventory_link && self.acciv.is_some() =>
            {
                if !self.on_account_inventory_connected(cx, link, session) {
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Connected { session, link, .. }
                if link == self.config.post_office_link && self.postoffice.is_some() =>
            {
                if !self.post_office_session_handler_on_connect(cx, link, session) {
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Connected { session, link, .. } => {
                // LIFT: the link is not ported. See `Config`.
                tracing::error!(
                    session_id = session.raw(),
                    link = link.0,
                    "link not ported; close"
                );
                cx.close(session, CloseMode::Graceful);
            }
            Event::ConnectFailed { link }
                if link == self.config.account_inventory_link && self.acciv.is_some() =>
            {
                self.on_account_inventory_connect_failed(link);
            }
            Event::ConnectFailed { link }
                if link == self.config.post_office_link && self.postoffice.is_some() =>
            {
                self.on_post_office_connect_failed(link);
            }
            Event::ConnectFailed { link } => {
                tracing::debug!(link = link.0, "link connect fail; link not ported")
            }
            Event::Packet { session, frame } if self.is_np_session(session) => {
                // PDB: `RawPacketBufferHandler`: `frame.cmd` is the packet size, not a command.
                self.np_packet(cx, frame.body);
            }
            Event::Packet { session, frame } if self.is_account_inventory_session(session) => {
                if !self.account_inventory_session_handler_packet_handler(cx, session, frame) {
                    // PARITY: see the arm below.
                    tracing::error!(session_id = session.raw(), "[session], packet handler failed");
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Packet { session, frame } if self.is_post_office_session(session) => {
                if !self.post_office_session_handler_packet_handler(cx, session, frame) {
                    // PARITY: see the arm below.
                    tracing::error!(session_id = session.raw(), "[session], packet handler failed");
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Packet { session, frame } => {
                let result = if self.manage.contains(session) {
                    self.manage_session_handler_packet_handler(cx, session, frame)
                } else if self
                    .infogatechmgr
                    .as_ref()
                    .is_some_and(|m| m.peer(session).is_some())
                {
                    self.info_gate_packet_handler(cx, session, frame)
                } else if self.is_gamed_session(session) {
                    self.gamed_packet_handler(cx, session, frame)
                } else {
                    self.packet_handler(cx, session, frame)
                };
                if !result {
                    // PARITY: BloodLib `Session` stops the read when the handler gives false. The session then
                    // closes. ❓ The close mode is not sure; the core drops the session at once.
                    tracing::error!(session_id = session.raw(), "[session], packet handler failed");
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Closed { session, reason } => {
                if !self.on_np_closed(cx, session)
                    && !self.manage_session_handler_on_close(session)
                    && !self.on_account_inventory_closed(session)
                    && !self.post_office_session_handler_on_close(session)
                    && !self.info_gate_on_close(cx, session)
                    && !self.gamed_on_close(cx, session)
                {
                    self.on_close(cx, session, reason);
                }
            }
            Event::Message { from, msg } => self.on_message(cx, from, msg),
        }
    }
}

impl LobbyDaemon {
    /// The shard that owns the sessions of one account.
    #[must_use]
    pub fn owner_shard(shard: ShardInfo, game_account_id: &Id128) -> ShardId {
        shard.owner_of(game_account_id.shard_key())
    }

    /// PDB: `GenerateClikey` (LobbyDaemon 0x993c0).
    ///
    /// PARITY: the C++ has one counter for the process. Each shard has its own counter, and the shard id is in
    /// the 16 high bits. So a shard knows the owner of a cli-key with no table. A peer does not read the bits.
    pub fn generate_clikey(&mut self) -> u64 {
        self.clikey_seed = self.clikey_seed.wrapping_add(1);
        if shard_key(ShardId(0), self.clikey_seed) == 0 {
            tracing::error!("[lobby], cli-key overflow");
            self.clikey_seed = 1;
        }
        shard_key(self.shard.id, self.clikey_seed)
    }

    /// LIFT: adds a session that some other code made. PDB: `CliSessionManager::Insert`.
    ///
    /// The login with an NP token (`InitCliSessionWnpTokenJob`, `CliSession::login`, `CliSession::loadDB`) is
    /// not lifted, so the core cannot make a session. The tests and the step 3 code use this entry. The cli-key
    /// must come from [`LobbyDaemon::generate_clikey`] of this shard, and the account must belong to this shard
    /// ([`LobbyDaemon::owner_shard`]).
    pub fn insert_cli_session(&mut self, mut session: CliSession) -> bool {
        if shard_of_key(session.clikey) != self.shard.id
            || Self::owner_shard(self.shard, &session.acb.id) != self.shard.id
        {
            tracing::error!(
                cli_key = session.clikey,
                shard = self.shard.id.0,
                "insert cli-session fail; wrong shard"
            );
            return false;
        }
        if self.clisessions.select(session.clikey).is_some() {
            return false;
        }
        let index = &mut self.clisessions.index;
        if session.login && !index.insert_index_account(session.acb.id, session.clikey) {
            tracing::error!(
                cli_key = session.clikey,
                "insert cli-session fail; the account has a session"
            );
            return false;
        }
        // The presence goes into the indexes in the same way as in the C++ (`CliSession::setPresence`).
        let presence = session.presence.take().map(|p| match p {
            Presence::LobbyGate { gatewid, .. } => Presence::LobbyGate { gatewid, node: false },
            other => other,
        });
        if !session.set_presence(index, presence) {
            if session.login {
                index.delete_index_account(&session.acb.id);
            }
            return false;
        }
        self.clisessions.insert(session)
    }

    /// PDB: `CliSessionManager::Select` (read only).
    #[must_use]
    pub fn select_cli_session(&self, clikey: u64) -> Option<&CliSession> {
        self.clisessions.select(clikey)
    }

    /// LIFT: issues the token that lets a client come back from a game world. PDB: the `LeaveGameWorldToken`
    /// part of `LeaveGameWorldJob::leaveGameWorld` (LobbyDaemon 0x87e90). The job uses the desk directly; the
    /// tests use this function to make a token.
    pub fn issue_leave_game_world_token(&mut self, clikey: u64, now: contract::Millis) -> Option<u64> {
        self.token_desk.issue(Kind::TOKEN_LEAVE_GAME_WORLD, clikey, now)
    }

    /// The number of jobs that wait for an event.
    #[must_use]
    pub fn waiting_jobs(&self) -> usize {
        self.job_mgr.len()
    }

    /// The gate directory of this shard.
    #[must_use]
    pub const fn lobby_gates(&self) -> &LobbyGateChannelManager {
        &self.lgatechmgr
    }

    /// PDB: `LobbyJobManager::Start` for a job with a session owner. Returns the job id.
    pub(crate) fn start_job(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        kind: CliSessionJobKind,
        task: i32,
    ) -> u64 {
        let mut jc = JobCx {
            cx,
            config: &self.config,
            table: &mut self.clisessions,
            gates: &self.lgatechmgr,
            world: WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id),
            acciv: account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        self.job_mgr
            .start(CliSessionJob::new(clikey, kind), &mut jc, task, TaskParam::None)
    }

    /// PDB: `LobbyJobManager::ExecuteW` (LobbyDaemon 0xc20a0).
    pub(crate) fn execute_job(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        jobid: u64,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut jc = JobCx {
            cx,
            config: &self.config,
            table: &mut self.clisessions,
            gates: &self.lgatechmgr,
            world: WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id),
            acciv: account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        self.job_mgr.execute_w(jobid, &mut jc, task, param)
    }

    /// PDB: `LobbyJobManager::ResumeW` (LobbyDaemon 0xc2140).
    ///
    /// LIFT: no ported code calls it yet. A response of the NP side or of a game world will call it.
    pub fn resume_job(&mut self, cx: &mut Cx<'_, Msg, Job>, jobid: u64, state: i32, task: i32) -> bool {
        let mut jc = JobCx {
            cx,
            config: &self.config,
            table: &mut self.clisessions,
            gates: &self.lgatechmgr,
            world: WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id),
            acciv: account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        self.job_mgr.resume_w(jobid, &mut jc, state, task)
    }

    /// PDB: `LobbyGateChannelManager::OnClose` (LobbyDaemon 0xc1030).
    fn on_close(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId, reason: CloseReason) {
        if let Some(channel) = self.lgatechmgr.by_session(session) {
            tracing::error!(gate_wid = channel.wid, "[lobby-gate], lobby-gate channel closed");
            self.lgatechmgr.remove(channel.wid);
            cx.post(
                Address::AllShards,
                Msg::LobbyGateDown {
                    wid: channel.wid,
                    session,
                },
            );
            // ❓ `CliSessionManager::OnCloseLobbyGateChannel` (0x3cbd0) is not lifted. The sessions of the gate
            // stay as they are.
        }
        tracing::error!(
            session_id = session.raw(),
            ?reason,
            "[lobby-gate], session closed"
        );
    }

    fn on_message(&mut self, cx: &mut Cx<'_, Msg, Job>, from: Origin, msg: Msg) {
        match msg {
            Msg::LobbyGateUp { channel } => self.on_lobby_gate_up(cx, from, channel),
            Msg::LobbyGateDown { wid, session } => {
                if self.lgatechmgr.acquire(wid).is_some_and(|c| c.session == session) {
                    self.lgatechmgr.remove(wid);
                }
            }
            Msg::LobbyGate { lgate, req } => self.handle_gate_request(cx, lgate, req),
            Msg::GateFrame { session, frame } => {
                if let Err(error) = cx.out.send_frame(session, &frame) {
                    tracing::error!(session_id = session.raw(), %error, "[lobby-gate], send fail");
                }
            }
            Msg::Kick {
                clikey,
                kick_reason,
                demander,
            } => self.kick(cx, clikey, kick_reason, demander),
            Msg::LobbyDbDone { reply, outcome } => {
                self.execute_job(cx, reply.jobid, reply.task, TaskParam::Db(outcome));
            }
            Msg::NpSend(send) => self.on_np_send(cx, *send),
            Msg::NpExecute {
                jobid,
                task,
                msg,
                what,
            } => self.on_np_execute(cx, jobid, task, &msg, what),
            Msg::NpExpire(t) => self.np_lobby_job_transaction_expire(cx, t),
            Msg::NpHandle(msg) => self.on_np_handle(cx, &msg),
            Msg::Manage(msg) => self.on_manage_message(cx, msg),
            Msg::CoolDown(msg) => self.on_cool_down_message(cx, msg),
            Msg::AccountInventorySend(send) => self.on_account_inventory_send(cx, *send),
            Msg::AccountInventoryExpire(mut t) => {
                t.expire(self, cx);
            }
            Msg::PostOfficeExecute { tid, task, ack } => self.on_post_office_execute(cx, tid, task, ack),
            Msg::GamedExecute { tid, task, ack } => self.on_gamed_execute(cx, tid, task, &ack),
            Msg::GamedPcid { wid, pcid, hops, req } => self.gamed_pcid_route(cx, wid, pcid, hops, req),
            Msg::GamedEnterWorld(req) => self.gamed_enter_world(cx, req),
            Msg::GamedDbDone { reply, outcome } => self.gamed_db_done(cx, *reply, outcome),
            Msg::AccountInventoryExecute { tid, task, ack } => {
                self.on_account_inventory_execute(cx, tid, task, &ack);
            }
            Msg::AccountInventoryNotify(notify) => {
                self.on_account_inventory_notify(&notify.account, &notify.param)
            }
            Msg::InfoGateUp { channel } => self.on_info_gate_up(cx, from, channel),
            Msg::InfoGateDown { wid, session } => self.on_info_gate_down(wid, session),
            Msg::InfoGateAuthToken { channel, req } => {
                self.handle_lobby_info_gate_auth_token_req(cx, channel, req);
            }
            Msg::GamedUp { channel } => self.on_gamed_up(cx, from, channel),
            Msg::GamedDown { wid, session } => self.on_gamed_down(from, wid, session),
            Msg::GameWorldOpen { wid } => self.on_game_world_open(from, wid),
            Msg::CloseSession { session } => cx.close(session, CloseMode::Abort),
        }
    }

    /// LIFT: keeps the gate directories of the shards the same. No PDB name.
    ///
    /// Two gates with the same wid can do their hello on two shards at the same time. Each shard then uses one
    /// rule: the session with the smaller raw id stays. The shard that owns the other session closes it.
    fn on_lobby_gate_up(&mut self, cx: &mut Cx<'_, Msg, Job>, from: Origin, channel: LobbyGateChannel) {
        if from == Origin::Shard(self.shard.id) {
            return;
        }
        if let Some(mine) = self.lgatechmgr.acquire(channel.wid) {
            if mine.session == channel.session || mine.session.raw() < channel.session.raw() {
                return;
            }
            self.lgatechmgr.remove(mine.wid);
            if mine.session.shard() == self.shard.id {
                tracing::error!(
                    gate_wid = mine.wid,
                    "[lobby-gate], hello conflict; close the later gate"
                );
                cx.close(mine.session, CloseMode::Graceful);
            }
        }
        self.lgatechmgr.add(channel);
    }

    /// LIFT: the entry for a kick. See [`Msg::Kick`].
    ///
    /// ❓ The C++ callers are not lifted. `KickJob::work` (0x86380) does not go on after task 1, so this entry
    /// gives task 1 and then task 0.
    fn kick(&mut self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, kick_reason: i32, demander: Option<Demander>) {
        let owner = shard_of_key(clikey);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(
                Address::Shard(owner),
                Msg::Kick {
                    clikey,
                    kick_reason,
                    demander,
                },
            );
            return;
        }
        if self.clisessions.select(clikey).is_none() {
            tracing::error!(cli_key = clikey, "kick fail; no such cli-session");
            return;
        }
        let kind = CliSessionJobKind::Kick(KickJob::new(kick_reason, demander));
        let jobid = self.start_job(cx, clikey, kind, KickJob::TASK_INIT);
        if self.job_mgr.find(jobid).is_some() {
            self.execute_job(cx, jobid, 0, TaskParam::None);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_account_inventory;
#[cfg(test)]
mod tests_charge;
#[cfg(test)]
mod tests_lobby_game_job;
#[cfg(test)]
mod tests_login;
#[cfg(test)]
mod tests_manage;
#[cfg(test)]
mod tests_misc;
#[cfg(test)]
mod tests_np;
#[cfg(test)]
mod tests_post_office;
#[cfg(test)]
mod tests_session;
#[cfg(test)]
mod tests_world;
#[cfg(test)]
mod tests_world_account;
#[cfg(test)]
mod tests_world_data;
#[cfg(test)]
mod tests_world_enter;
#[cfg(test)]
mod tests_world_handler;
#[cfg(test)]
mod tests_world_other;
