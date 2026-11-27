//! The service object. C++ source: `PostOfficeDaemon.cpp`.
//!
//! # State and its owner shard
//!
//! | State | C++ object | Owner shard |
//! | --- | --- | --- |
//! | Session kind, channel, fragment buffer | `Session`, `AgentChannel`, `WorldChannel` | The shard of the session |
//! | CacheGate session | `CacheGateChannel` | `Config::link_home_shard` |
//! | CacheGate state (a copy) | `CacheGateChannel::_serviceState` | Each shard; the home shard sends changes |
//! | Watchdog, ping, unsent list, world channel entry | per-wid managers | `owner_of(wid)` |
//! | Post context | `PostContextManager` | `owner_of(recipientWid)` |
//! | Relay context | `RelayContextManager` | The shard that made it (`owner_of(toWid)`) |
//!
//! # Timer tokens
//!
//! | Bits 63..56 | Bits 15..0 | Timer | Period |
//! | --- | --- | --- | --- |
//! | 1 | 0 | `RelayTimeoutChecker` | 1000 ms |
//! | 2 | 0 | `UnsentPostChecker` | 1000 ms, then `delivery_retry_interval` |
//! | 3 | wid | `PingGenerator` | 1000 ms, then `ping_interval` |

use std::collections::HashMap;
use std::sync::Arc;

use contract::wire::MAX_BODY;
use contract::{
    Action, Address, CloseMode, Command, Cx, Encode, EncodeError, Event, LinkId, ListenerId, Service,
    SessionId, ShardId, ShardInfo, TimerToken, Writer,
};
use economy::RelayContextManager;
use proto::fragment::{FragmentPacket, FragmentPacketConcatenater};
use tracing::{debug, error, info};

use crate::cached_watchdog::CachedWatchdogManager;
use crate::error::HandlerError;
use crate::post_context::{PostContextManager, PostInfo, PostStatus};
use crate::post_office_config::PostOfficeConfig;
use crate::post_office_db::{DbRetValue, Job};
use crate::relay_context::{RelayContext, RelayReply, RelayRequest};
use crate::unsent_post_context::{UnsentPostContext, UnsentPostContextManager};
use crate::world_config_manager::{WorldConfig, WorldConfigManager};

/// PDB: `PostOfficeDaemon::ShortName` (PostOfficeDaemon 0x12bb0). The module name of the config file too.
pub const SHORT_NAME: &str = "postofficed";
/// PDB: `PostOfficeDaemon::Name` (PostOfficeDaemon 0x12bc0).
pub const NAME: &str = "PostOfficeDaemon";
/// PDB: `PostOfficeDaemon::ServiceName` (PostOfficeDaemon 0x12bd0).
pub const SERVICE_NAME: &str = "BnS postofficed";
/// PDB: `PostOfficeDaemon::Descriptions` (PostOfficeDaemon 0x12be0).
pub const DESCRIPTIONS: &str = "Blade&Soul PostOffice Daemon";
/// The name of the option file. PDB: the string in `PostOfficeDaemon::initLog` (0x130c0).
pub const CONFIG_FILE: &str = "postofficed.config.xml";
/// PDB: `PostOfficeDaemon::GetTimerInterval` (PostOfficeDaemon 0x12bf0). Host value, in ms.
pub const TIMER_INTERVAL: u32 = 1000;
/// PDB: `PostOfficeDaemon::GetTimerMaxTime` (PostOfficeDaemon 0x12c00). Host value.
pub const TIMER_MAX_TIME: u32 = 20;

/// The text that `--version` prints after the version lines.
///
/// PDB: `PostOfficeDaemon::PrintDependency` (PostOfficeDaemon 0x12f50). One `wprintf` for each line.
// LIFT: the host `--version` (launch.rs) prints the clap version only. It does not print this text.
#[must_use]
pub fn print_dependency() -> String {
    format!(
        "packet postoffice {POSTOFFICE_PACKET_VERSION}.0\n\
         packet postoffice-service {POSTOFFICE_SERVICE_PACKET_VERSION}.0\n\
         packet cachegate {CACHEGATE_PACKET_VERSION}.0\n\
         packet cache-economy {CACHE_ECONOMY_PACKET_VERSION}.0\n\
         packet economy-common {ECONOMY_COMMON_PACKET_VERSION}.0\n\
         lib xmlreader 15.0\n\
         config bns-common-config 2\n"
    )
}

/// PDB: `CACHE_ECONOMY_PACKET_VERSION`. The text of `PrintDependency` gives it.
pub const CACHE_ECONOMY_PACKET_VERSION: i16 = 15;
/// PDB: `POSTOFFICE_PACKET_VERSION`.
pub const POSTOFFICE_PACKET_VERSION: i16 = 15;
/// PDB: `POSTOFFICE_SERVICE_PACKET_VERSION`.
pub const POSTOFFICE_SERVICE_PACKET_VERSION: i16 = 16;
/// PDB: `ECONOMY_COMMON_PACKET_VERSION`.
pub const ECONOMY_COMMON_PACKET_VERSION: i16 = 10;
/// PDB: `CACHEGATE_PACKET_VERSION`.
pub const CACHEGATE_PACKET_VERSION: i16 = 4;

/// The agent listener. C++ port slot 2 (`agent-listen-port`, 20500).
pub const AGENT_LISTENER: ListenerId = ListenerId(2);
/// The world listener. C++ port slot 3 (`world-listen-port`, 20501).
pub const WORLD_LISTENER: ListenerId = ListenerId(3);
/// The management listener. C++ port slot 4 (`manage-port`, 30500).
pub const MANAGEMENT_LISTENER: ListenerId = ListenerId(4);
/// The CacheGate link. C++ port slot 1 (`cachegate-ip-address`, 20800).
pub const CACHEGATE_LINK: LinkId = LinkId(1);

const TIMER_KIND_SHIFT: u32 = 56;
/// PDB: `RelayTimeoutChecker`.
pub const TIMER_RELAY_TIMEOUT_CHECKER: TimerToken = TimerToken(1 << TIMER_KIND_SHIFT);
/// PDB: `UnsentPostChecker`.
pub const TIMER_UNSENT_POST_CHECKER: TimerToken = TimerToken(2 << TIMER_KIND_SHIFT);
const TIMER_KIND_PING_GENERATOR: u64 = 3;

/// The token of the ping timer of a world. PDB: `PingGenerator`.
#[must_use]
pub const fn ping_timer(wid: u16) -> TimerToken {
    TimerToken((TIMER_KIND_PING_GENERATOR << TIMER_KIND_SHIFT) | wid as u64)
}

/// The context type of the core.
pub(crate) type PoCx<'a> = Cx<'a, Msg, Job>;

/// Which listener a register request came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostSource {
    /// `PostOffice_RegisterPostReqCmd` from an agent.
    Agent,
    /// `PostOfficeService_RegisterPostReqCmd` from a world.
    World,
}

/// Who gets the reply of a register request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostOrigin {
    /// The session of the request.
    pub session: SessionId,
    /// The listener family.
    pub source: PostSource,
    /// The transaction id of the request.
    pub tid: u64,
}

/// The management commands that go to the database with a post id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManagementCommand {
    /// `ResetPostStatus`.
    ResetPostStatus,
    /// `LoadRetryReadySinglePost`.
    LoadRetryReadySinglePost,
}

/// One management request with a post id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagementRequest {
    /// The management session.
    pub session: SessionId,
    /// The command.
    pub command: ManagementCommand,
    /// The post id.
    pub post_id: i64,
    /// The invoice id.
    pub invoice_id: i64,
    /// The recipient character id.
    pub recipient_pc_id: i64,
}

/// Messages between shards and job results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// Send a frame on a session of the target shard.
    Forward {
        /// The session.
        session: SessionId,
        /// The command field.
        cmd: u16,
        /// The frame body.
        body: Vec<u8>,
    },
    /// Close a session of the target shard. A world channel was kicked.
    CloseSession {
        /// The session.
        session: SessionId,
    },
    /// Send a frame on the CacheGate link. To the link home shard.
    LinkSend {
        /// The CacheGate command.
        cmd: u16,
        /// The frame body.
        body: Vec<u8>,
    },
    /// The CacheGate state changed. From the link home shard to all shards.
    CacheGateState {
        /// True = `AVAILABLE`.
        available: bool,
    },
    /// A world said hello. To `owner_of(wid)`. PDB: `WorldChannelManager::AddWorldChannel`.
    AddWorldChannel {
        /// The world id.
        wid: u16,
        /// The world session.
        session: SessionId,
    },
    /// The result of `AddWorldChannel`. To the shard of the session.
    WorldHelloResult {
        /// The world session.
        session: SessionId,
        /// The world id.
        wid: u16,
        /// A `PostOfficeServiceFailReason` value. 0 = ok.
        fail_reason: u16,
    },
    /// A world session closed. To `owner_of(wid)`. PDB: `WorldChannelManager::RemoveWorldChannel`.
    RemoveWorldChannel {
        /// The world id.
        wid: u16,
        /// The closed session.
        session: SessionId,
    },
    /// A checked world request that needs a relay. To `owner_of(target_wid)`.
    RelayRequest(RelayRequest),
    /// A parsed CacheGate packet. From the link home shard to the shard of the relay id.
    RelayReply(RelayReply),
    /// The response packet of a relay. To `owner_of(request_wid)`. PDB: `WorldChannel::SendRelayResponse`.
    RelayResponse {
        /// PDB: `_requestWid`.
        request_wid: u16,
        /// PDB: `_relayTid`.
        relay_tid: u64,
        /// The world command.
        cmd: u16,
        /// The packet body.
        body: Vec<u8>,
    },
    /// A new post is in the database. To `owner_of(recipient_wid)`.
    DeliverNewPost {
        /// The post with its id.
        post: Box<PostInfo>,
    },
    /// A post from a database list. To `owner_of(recipient_wid)`.
    AddLoadedPost {
        /// The post.
        post: Box<PostInfo>,
    },
    /// Look for the post context of a management request. Goes from shard 0 to the last shard.
    ManagementCheck(ManagementRequest),
    /// Result of `Job::LoadPostList`.
    PostListLoaded {
        /// The posts or the `dbRetValue`.
        result: Result<Vec<PostInfo>, DbRetValue>,
    },
    /// Result of `Job::LoadSinglePost`.
    SinglePostLoaded {
        /// The post id.
        post_id: i64,
        /// The world of the unsent list.
        recipient_wid: u16,
        /// The post or the `dbRetValue`.
        result: Result<Box<PostInfo>, DbRetValue>,
    },
    /// Result of `Job::RegisterPost`.
    RegisterPostDone {
        /// Who gets the reply.
        origin: PostOrigin,
        /// The post of the request.
        post: Box<PostInfo>,
        /// The new post id or the `dbRetValue`.
        result: Result<i64, DbRetValue>,
    },
    /// A delivery status update failed.
    UpdateStatusFailed {
        /// The post id.
        post_id: i64,
        /// True for `UpdateStatusToDeliverySuccess`.
        success: bool,
        /// The `dbRetValue`.
        db_ret_value: DbRetValue,
    },
    /// Result of `Job::UpdateStatusToRetryReady`.
    RetryReadyUpdated {
        /// The management request.
        request: ManagementRequest,
        /// Ok or the `dbRetValue`.
        result: Result<(), DbRetValue>,
    },
    /// Result of `Job::LoadRetryReadySinglePost`.
    RetryReadySinglePostLoaded {
        /// The management request.
        request: ManagementRequest,
        /// The post or the `dbRetValue`.
        result: Result<Box<PostInfo>, DbRetValue>,
    },
    /// Result of `Job::LoadRetryReadyPostList`.
    RetryReadyPostListLoaded {
        /// The management session.
        session: SessionId,
        /// The posts or the `dbRetValue`.
        result: Result<Vec<PostInfo>, DbRetValue>,
    },
    /// Result of `Job::ResetAllDeliveryFailurePost`.
    AllDeliveryFailureReset {
        /// The management session.
        session: SessionId,
        /// Ok or the `dbRetValue`.
        result: Result<(), DbRetValue>,
    },
    /// Reload the world list. To each shard. PDB: `PostOfficeDaemon::reload`.
    // LIFT: the core does no file I/O. The sender reads the file (`loadWorldConfigFile`) and gives
    // the list, or `None` when the read failed.
    Reload {
        /// The new world list.
        worlds: Option<Arc<Vec<WorldConfig>>>,
    },
}

/// What a session is. PDB: the `SessionHandler` classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionKind {
    /// PDB: `AgentChannel`. `authorized` is true after `HelloOk`.
    Agent { authorized: bool },
    /// PDB: `WorldChannel`. `wid` is set after `HelloOk`.
    World { wid: Option<u16> },
    /// PDB: `ManagementSessionHandler`.
    Management,
    /// PDB: `CacheGateSessionHandler`.
    CacheGate,
}

#[derive(Debug)]
pub(crate) struct SessionState {
    pub(crate) kind: SessionKind,
    /// PDB: the `FragmentPacketConcatenater` of the session.
    pub(crate) fpc: FragmentPacketConcatenater,
}

/// PDB: `PostOfficeDaemon`.
#[derive(Debug)]
pub struct PostOfficeDaemon {
    pub(crate) cfg: PostOfficeConfig,
    pub(crate) sessions: HashMap<SessionId, SessionState>,
    /// PDB: `CacheGateChannel::_session`. Only on the link home shard.
    pub(crate) cachegate_session: Option<SessionId>,
    /// PDB: `CacheGateChannel::_serviceState`.
    pub(crate) cachegate_available: bool,
    /// PDB: `_cachedWatchdogManager`.
    pub(crate) watchdogs: CachedWatchdogManager,
    /// PDB: `_worldChannelManager`.
    pub(crate) world_channels: HashMap<u16, SessionId>,
    /// PDB: `_unsentPostContextManager`.
    pub(crate) unsent: UnsentPostContextManager,
    /// PDB: `_worldConfigManager`. Each shard holds the full list.
    pub(crate) world_configs: WorldConfigManager,
    /// PDB: `_postContextManager`.
    pub(crate) posts: PostContextManager,
    /// PDB: `_relayContextManager` and `_relayTimeContextManager`.
    pub(crate) relays: RelayContextManager<RelayContext>,
    /// The worlds of the world config that this shard owns, in wid order.
    pub(crate) wids: Vec<u16>,
    /// The result of `initWorldConfigDependencyManager`. False: `on_start` stops the daemon.
    pub(crate) init_ok: bool,
    /// Scratch buffer for the UTF-16LE texts of the deliver packet.
    pub(crate) scratch: Vec<u8>,
    /// The deliver packet. PDB: the `FragmentPacket` of `CacheGateChannel::SendFragmentRelayRequest`.
    pub(crate) fragment: FragmentPacket,
    /// Scratch text of the management port.
    pub(crate) text: String,
}

impl Service for PostOfficeDaemon {
    type Config = PostOfficeConfig;
    type Msg = Msg;
    type Job = Job;

    fn new(config: &PostOfficeConfig, shard: ShardInfo) -> Self {
        // BUG(fixed): 0x1a6f0, 0x1aaa0, 0x1f890, 0x1fdd0, 0x20250, 0x20720, 0x105b0, 0x108c0, 0x1db40, 0x46b0, 0x4ed0, 0xc3b0, 0xc5a0, 0xce80, 0x14e50, 0x16f20: the C++ uses the result of `Alloc` with no null check. Fix: the Rust objects are values; there is no null. Client sees: same.
        let mut daemon = Self {
            cfg: config.clone(),
            sessions: HashMap::new(),
            cachegate_session: None,
            cachegate_available: false,
            watchdogs: CachedWatchdogManager::default(),
            world_channels: HashMap::new(),
            unsent: UnsentPostContextManager::default(),
            world_configs: WorldConfigManager::default(),
            posts: PostContextManager::default(),
            // The relay id holds the shard id in 8 bits.
            relays: RelayContextManager::new(u8::try_from(shard.id.0).unwrap_or(u8::MAX)),
            wids: Vec::new(),
            init_ok: false,
            scratch: Vec::new(),
            fragment: FragmentPacket::default(),
            text: String::new(),
        };
        let owned: Vec<u16> = config
            .worlds
            .iter()
            .map(|world| world.wid)
            .filter(|&wid| shard.owner_of(u64::from(wid)) == shard.id)
            .collect();
        daemon.init_ok = daemon.init_world_config_dependency_manager(&owned);
        daemon
    }

    fn handle(&mut self, cx: &mut PoCx<'_>, event: Event<'_, Msg>) {
        match event {
            Event::Start => self.on_start(cx),
            Event::Accepted {
                session, listener, ..
            } => self.on_accept(cx, session, listener),
            Event::Connected { session, link, first } => self.on_connect(cx, session, link, first),
            Event::ConnectFailed { .. } => {}
            Event::Packet { session, frame } => self.packet_handler(cx, session, frame.cmd, frame.body),
            Event::Closed { session, .. } => self.on_close(cx, session),
            Event::Timer { token } => self.on_timer(cx, token),
            Event::Message { msg, .. } => self.on_message(cx, msg),
            Event::Stop => self.shutdown(),
        }
    }
}

impl PostOfficeDaemon {
    /// PDB: `PostOfficeDaemon::initWorldConfigDependencyManager` (PostOfficeDaemon 0x13d30), the
    /// manager part. The host reads and checks the world config file before (`make_config`).
    fn init_world_config_dependency_manager(&mut self, owned: &[u16]) -> bool {
        if !self.world_configs.update_world_list(&self.cfg.worlds) {
            error!("[postoffice], failed to update world config manager");
            return false;
        }
        let mut added = Vec::new();
        if !self.watchdogs.init_watchdog_manager(owned, &mut added) {
            error!("[postoffice], failed to initialize cached watchdog manager");
            return false;
        }
        if !self.unsent.init_context_manager(owned) {
            error!("[postoffice], failed to initialize unsent post context manager");
            return false;
        }
        added.sort_unstable();
        self.wids = added;
        true
    }

    /// PDB: `PostOfficeDaemon::onStart` (PostOfficeDaemon 0x13ca0).
    fn on_start(&mut self, cx: &mut PoCx<'_>) {
        if !self.cfg.check_validity() {
            error!("[postoffice], invalid configuration");
            cx.out.push(Action::Shutdown);
            return;
        }
        if !self.init_ok {
            cx.out.push(Action::Shutdown);
            return;
        }
        if cx.shard.id == self.cfg.link_home_shard {
            cx.out.push(Action::Connect { link: CACHEGATE_LINK });
        }
        // PARITY: the C++ loads the unsent posts before it opens the ports.
        // The port loads them with a job on shard 0; the host opens the ports.
        if cx.shard.id == ShardId(0) {
            // PDB: `PostOfficeDaemon::loadAllUnsentPostFromDB` (PostOfficeDaemon 0x14460), the call.
            cx.job(Job::LoadPostList);
        }
        // PDB: `PostOfficeDaemon::startTimer` (PostOfficeDaemon 0x14660). The relay timeout checker
        // runs only with a positive interval. `AddTimer` cannot fail in the port.
        if self.cfg.relay_timeout_interval > 0 {
            cx.set_timer_in(TIMER_RELAY_TIMEOUT_CHECKER, 1000);
        }
        cx.set_timer_in(TIMER_UNSENT_POST_CHECKER, 1000);
        // PDB: the `addTimer(true)` of `CachedWatchdogManager::addCachedWatchdog` (0x46b0).
        for &wid in &self.wids {
            self.add_timer(cx, wid, true);
        }
        info!("[postoffice], service ready");
    }

    /// PDB: `PostOfficeDaemon::shutdown`. The host closes the ports.
    fn shutdown(&mut self) {
        info!("[postoffice], service shutdown");
        self.watchdogs.set_all_service_state(false);
        self.cachegate_available = false;
    }

    /// PDB: `PostOfficeDaemon::reload` (PostOfficeDaemon 0x14b80). Each step stops the reload
    /// when it fails. A world that is no more in the list keeps its state (as in the C++).
    fn reload(&mut self, cx: &mut PoCx<'_>, worlds: Option<&[WorldConfig]>) {
        debug!("[postoffice], Reload start");
        let Some(worlds) = worlds else {
            error!("[postoffice], failed to load world config file");
            return;
        };
        let owned: Vec<u16> = worlds
            .iter()
            .map(|world| world.wid)
            .filter(|&wid| cx.shard.owner_of(u64::from(wid)) == cx.shard.id)
            .collect();
        if !self.unsent.update_world_list(&owned) {
            error!("[postoffice], failed to update world list of unsent post context manager");
            return;
        }
        let mut added = Vec::new();
        let ok = self.watchdogs.update_world_list(&owned, &mut added);
        // The C++ adds the timer of each new watchdog at once (`addCachedWatchdog`).
        for &wid in &added {
            self.add_timer(cx, wid, true);
        }
        self.wids.extend(added);
        self.wids.sort_unstable();
        if !ok {
            error!("[postoffice], failed to update world list of cached watchdog manager");
            return;
        }
        if !self.world_configs.update_world_list(worlds) {
            error!("[postoffice], failed to update world list of world config manager");
            return;
        }
        info!("[postoffice], bns common config reloading...");
        // LIFT: `BnsCommonConfig::ReloadBnsCommonConfig` belongs to the crate `shared`. The
        // PostOffice core reads no value of it.
        debug!("[postoffice], Reload success");
    }

    fn on_accept(&mut self, cx: &mut PoCx<'_>, session: SessionId, listener: ListenerId) {
        let kind = match listener {
            // PDB: `AgentSessionHandler::OnAccept` (PostOfficeDaemon 0x3760).
            AGENT_LISTENER => {
                info!("[agent-channel], accepted agent session, sessionId:{session}");
                SessionKind::Agent { authorized: false }
            }
            // PDB: `WorldSessionHandler::OnAccept` (PostOfficeDaemon 0x1f060).
            WORLD_LISTENER => {
                info!("[world-channel], accepted world session, sessionId:{session}");
                SessionKind::World { wid: None }
            }
            // PDB: `ManagementSessionHandler::OnAccept` (PostOfficeDaemon 0x10be0).
            MANAGEMENT_LISTENER => {
                info!("[management-session], accepted management session, sessionId:{session}");
                SessionKind::Management
            }
            _ => {
                // LIFT: the C++ has one handler object for each port. An unknown listener is a host error.
                error!("[postoffice], unknown listener, listener:{}", listener.0);
                cx.close(session, CloseMode::Abort);
                return;
            }
        };
        self.sessions.insert(
            session,
            SessionState {
                kind,
                fpc: FragmentPacketConcatenater::new(),
            },
        );
    }

    /// The dispatch of all packets. A handler error closes the session, as a
    /// C++ `false` return does.
    fn packet_handler(&mut self, cx: &mut PoCx<'_>, session: SessionId, cmd: u16, body: &[u8]) {
        let Some(state) = self.sessions.get(&session) else {
            return;
        };
        let result = match state.kind {
            SessionKind::Agent { authorized } => {
                self.agent_packet_handler(cx, session, authorized, cmd, body)
            }
            // PDB: `WorldChannel::GetWid` (PostOfficeDaemon 0x1e490) reads the wid of the session channel.
            SessionKind::World { wid } => self.world_packet_handler(cx, session, wid, cmd, body),
            SessionKind::Management => self.management_packet_handler(cx, session, cmd, body),
            SessionKind::CacheGate => self.cache_gate_packet_handler(cx, session, cmd, body),
        };
        if let Err(e) = result {
            match e {
                HandlerError::Refused(_) => tracing::debug!("[postoffice], close session: {e}"),
                _ => error!("[postoffice], close session: {e}"),
            }
            cx.close(session, CloseMode::Graceful);
        }
    }

    fn on_close(&mut self, cx: &mut PoCx<'_>, session: SessionId) {
        let Some(state) = self.sessions.remove(&session) else {
            return;
        };
        match state.kind {
            SessionKind::Agent { .. } => self.agent_on_close(),
            SessionKind::World { wid } => self.world_on_close(cx, session, wid),
            // PDB: `ManagementSessionHandler::OnClose` (PostOfficeDaemon 0x10ca0).
            SessionKind::Management => {
                info!("[management-session], closed management session, sessionId:{session}");
            }
            SessionKind::CacheGate => self.cache_gate_on_close(cx, session),
        }
    }

    fn on_timer(&mut self, cx: &mut PoCx<'_>, token: TimerToken) {
        match token.0 >> TIMER_KIND_SHIFT {
            // PDB: `RelayTimeoutChecker::HandleEvent` (PostOfficeDaemon 0x1d700).
            1 => {
                debug!("[relay-timeout-checker], <BEGIN TIMER HANDLER>");
                self.check_relay_timeout(cx);
                debug!("[relay-timeout-checker], <END TIMER HANDLER>");
                cx.set_timer_in(TIMER_RELAY_TIMEOUT_CHECKER, 1000);
            }
            // PDB: `UnsentPostChecker::HandleEvent` (PostOfficeDaemon 0xd770).
            2 => {
                debug!("[unsent-post-checker], <BEGIN TIMER HANDLER>");
                self.check_unsent_post(cx);
                debug!("[unsent-post-checker], <END TIMER HANDLER>");
                let period = PostOfficeConfig::seconds_to_ms(self.cfg.delivery_retry_interval);
                cx.set_timer_in(TIMER_UNSENT_POST_CHECKER, period);
            }
            TIMER_KIND_PING_GENERATOR => self.ping_generator_on_timer(cx, (token.0 & 0xFFFF) as u16),
            _ => {}
        }
    }

    fn on_message(&mut self, cx: &mut PoCx<'_>, msg: Msg) {
        match msg {
            Msg::Forward { session, cmd, body } => {
                if self.sessions.contains_key(&session) {
                    let sent = cx.out.send_with(session, cmd, |w| w.put(&body).map(|_| ()));
                    log_send(sent);
                }
            }
            Msg::CloseSession { session } => self.close_session(cx, session),
            Msg::LinkSend { cmd, body } => {
                if !self.link_send(cx, cmd, |w| w.put(&body).map(|_| ())) {
                    error!("[cachegate-channel], failed to send packet, command:{cmd}");
                }
            }
            Msg::CacheGateState { available } => self.set_cache_gate_state(available),
            Msg::AddWorldChannel { wid, session } => self.add_world_channel(cx, wid, session),
            Msg::WorldHelloResult {
                session,
                wid,
                fail_reason,
            } => {
                self.world_hello_result(cx, session, wid, fail_reason);
            }
            Msg::RemoveWorldChannel { wid, session } => self.remove_world_channel(wid, session),
            Msg::RelayRequest(request) => self.relay_request(cx, request),
            Msg::RelayReply(reply) => self.relay_reply(cx, reply),
            Msg::Reload { worlds } => self.reload(cx, worlds.as_deref().map(Vec::as_slice)),
            Msg::RelayResponse {
                request_wid,
                relay_tid,
                cmd,
                body,
            } => self.relay_response(cx, request_wid, relay_tid, cmd, body),
            Msg::DeliverNewPost { post } => self.deliver_new_post(cx, post),
            Msg::AddLoadedPost { post } => {
                self.add_loaded_post(post);
            }
            Msg::ManagementCheck(request) => self.management_check(cx, request),
            // PDB: `PostOfficeDaemon::loadAllUnsentPostFromDB` (0x14460), the result. A failure
            // stops the start (`onStart` returns false).
            // LIFT: the C++ logs the "database loading time". The job gives no time, so the port does not log it.
            Msg::PostListLoaded { result } => match result {
                Ok(posts) => self.route_loaded_posts(cx, posts),
                Err(v) => {
                    error!("[postoffice], failed to load unsent post list, dbRetValue:{v}");
                    cx.out.push(Action::Shutdown);
                }
            },
            Msg::SinglePostLoaded {
                post_id,
                recipient_wid,
                result,
            } => {
                self.single_post_loaded(cx, post_id, recipient_wid, result);
            }
            Msg::RegisterPostDone { origin, post, result } => {
                self.register_post_done(cx, origin, post, result)
            }
            Msg::UpdateStatusFailed {
                post_id,
                success,
                db_ret_value,
            } => {
                let what = if success { "success" } else { "failure" };
                error!(
                    "[deliver-post], failed to update post status [delivery {what} status], dbRetValue:{db_ret_value}, postId:0x{post_id:X}"
                );
            }
            Msg::RetryReadyUpdated { request, result } => self.retry_ready_updated(cx, request, result),
            Msg::RetryReadySinglePostLoaded { request, result } => {
                self.retry_ready_single_post_loaded(cx, request, result);
            }
            Msg::RetryReadyPostListLoaded { session, result } => {
                self.retry_ready_post_list_loaded(cx, session, result);
            }
            Msg::AllDeliveryFailureReset { session, result } => {
                self.all_delivery_failure_reset(cx, session, result);
            }
        }
    }

    // ---- routing helpers ----

    /// Runs `msg` here when this shard is the owner, else posts it.
    ///
    // LIFT: replaces a direct C++ call into a global manager. With one shard
    // the call order is the C++ order.
    pub(crate) fn route(&mut self, cx: &mut PoCx<'_>, owner: ShardId, msg: Msg) {
        if owner == cx.shard.id {
            self.on_message(cx, msg);
        } else {
            cx.post(Address::Shard(owner), msg);
        }
    }

    pub(crate) fn owner_of(cx: &PoCx<'_>, wid: u16) -> ShardId {
        cx.shard.owner_of(u64::from(wid))
    }

    /// Sends a packet to a session of this shard or of a different shard.
    pub(crate) fn send_to<P: Command + Encode>(&self, cx: &mut PoCx<'_>, session: SessionId, packet: &P) {
        if session.shard() == cx.shard.id {
            log_send(cx.send(session, packet));
            return;
        }
        let mut body = Vec::new();
        match packet.encode(&mut Writer::new(&mut body, MAX_BODY)) {
            Ok(()) => cx.post(
                Address::SessionOwner(session),
                Msg::Forward {
                    session,
                    cmd: P::CMD,
                    body,
                },
            ),
            Err(e) => {
                log_send(Err(e));
            }
        }
    }

    /// Closes a session of this shard or of a different shard.
    pub(crate) fn close_session(&mut self, cx: &mut PoCx<'_>, session: SessionId) {
        if session.shard() != cx.shard.id {
            cx.post(Address::SessionOwner(session), Msg::CloseSession { session });
            return;
        }
        if let Some(state) = self.sessions.get_mut(&session) {
            // The owner already removed the channel entry.
            if let SessionKind::World { wid } = &mut state.kind {
                *wid = None;
            }
            cx.close(session, CloseMode::Graceful);
        }
    }

    /// Sends a frame on the CacheGate link. Returns `false` only when the frame does not encode.
    ///
    /// When the link is down, the frame is not sent and the result is `true`. The caller keeps
    /// its relay context in the `WAITING` state, and the relay timeout ends the request. This is
    /// the C++ result: `GetSession` gives null, the C++ skips the send and returns true.
    ///
    /// PDB: `Channel::Send(Packet const*, Session const*)` (PostOfficeDaemon 0x2c160), called by
    /// `CacheGateChannel::SendFragmentRelayRequest` (0x71e0), and the same send inline in
    /// `CacheGateChannel::SendRelayRequest` (0x7000). The session reference count has no Rust
    /// equivalent.
    ///
    // PARITY: on a different shard the frame goes to the home shard first. If the link is down
    // there, the home shard skips the send in the same way.
    pub(crate) fn link_send(
        &self,
        cx: &mut PoCx<'_>,
        cmd: u16,
        f: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>,
    ) -> bool {
        if cx.shard.id == self.cfg.link_home_shard {
            return match self.cachegate_session {
                Some(session) => log_send(cx.out.send_with(session, cmd, f)),
                None => true,
            };
        }
        let mut body = Vec::new();
        if !log_send(f(&mut Writer::new(&mut body, MAX_BODY))) {
            return false;
        }
        cx.post(
            Address::Shard(self.cfg.link_home_shard),
            Msg::LinkSend { cmd, body },
        );
        true
    }

    /// PDB: `PostOfficeDaemon::checkDestinationServiceState`. Call it on `owner_of(wid)`.
    pub(crate) fn check_destination_service_state(&self, wid: u16) -> bool {
        if wid == 0 {
            error!("== CRASH == [postoffice], invalid parameter, destinationWid:0");
            return false;
        }
        if !self.watchdogs.is_available(wid) {
            error!("[postoffice], cached service state is unavailable, destinationWid:{wid}");
            return false;
        }
        self.check_cache_gate_service_state()
    }

    /// PDB: `PostOfficeDaemon::checkCacheGateServiceState` (PostOfficeDaemon 0x14930). The C++
    /// returns the channel with a reference. The port has one channel, so it returns its state.
    pub(crate) fn check_cache_gate_service_state(&self) -> bool {
        if !self.cachegate_available {
            error!("[postoffice], cachegate service state is unavailable");
            return false;
        }
        true
    }

    // ---- posts ----

    fn route_loaded_posts(&mut self, cx: &mut PoCx<'_>, posts: Vec<PostInfo>) {
        for post in posts {
            let owner = Self::owner_of(cx, post.recipient_wid);
            self.route(cx, owner, Msg::AddLoadedPost { post: Box::new(post) });
        }
    }

    /// Adds a post of a database list and puts it in the unsent list.
    ///
    /// PDB: the row loop of `PostOfficeDB::LoadPostList` and `LoadRetryReadySinglePost`.
    pub(crate) fn add_loaded_post(&mut self, post: Box<PostInfo>) -> bool {
        let (wid, post_id) = (post.recipient_wid, post.post_id);
        if !self.posts.add_context(post) {
            error!("[postoffice-db], post context duplication, postId:0x{post_id:X}");
            return false;
        }
        if !self.unsent.register_unsent_post(wid, post_id, true) {
            self.posts.remove_context(post_id);
            return false;
        }
        true
    }

    /// Delivers the post now or keeps it as unsent. The tail of
    /// `HandlePostOfficeServiceRegisterPostReq` (PostOfficeDaemon 0x20720) and
    /// `HandlePostOfficeRegisterPostReq` (0x1aaa0) after the database call.
    fn deliver_new_post(&mut self, cx: &mut PoCx<'_>, mut post: Box<PostInfo>) {
        let (wid, post_id) = (post.recipient_wid, post.post_id);
        post.post_status = PostStatus::REGISTERED;
        if self.check_destination_service_state(wid) {
            if !self.posts.add_context(post) {
                // PARITY: the C++ logs and still sends the new context. The port keeps the old
                // context and sends nothing. The database gives a new post id, so this cannot occur.
                error!(
                    "== CRASH == [postoffice], exception occurred; failed to add post context, postId:0x{post_id:X}"
                );
                return;
            }
            self.post_delivery_event(cx, wid, post_id);
        } else {
            error!(
                "[postoffice], cannot send deliver post relay request, recipientWid:{wid}, postId:0x{post_id:X}"
            );
            if !self.unsent.register_unsent_post(wid, post_id, false) {
                error!(
                    "[postoffice], exception occurred; failed to register unsent post, recipientWid:{wid}, postId:0x{post_id:X}"
                );
            }
        }
    }

    /// Takes one post of each world in each pass. A new pass starts while a pass delivers a post.
    ///
    /// PDB: `UnsentPostContextManager::CheckUnsentPost` (PostOfficeDaemon 0xd330).
    fn check_unsent_post(&mut self, cx: &mut PoCx<'_>) {
        loop {
            let mut delivered = false;
            for i in 0..self.wids.len() {
                let wid = self.wids[i];
                if self.unsent.count(wid) == 0 || !self.check_destination_service_state(wid) {
                    continue;
                }
                if let Some(unsent) = self.unsent.pop(wid) {
                    delivered |= self.deliver_unsent_post(cx, wid, unsent);
                }
            }
            if !delivered {
                break;
            }
        }
    }

    /// PDB: `UnsentPostContextManager::deliverUnsentPost` (PostOfficeDaemon 0xd510).
    fn deliver_unsent_post(&mut self, cx: &mut PoCx<'_>, wid: u16, unsent: UnsentPostContext) -> bool {
        let post_id = unsent.post_id;
        if !unsent.has_post_context {
            // LIFT: the C++ calls `LoadSinglePost` here and waits. The port starts a job, and
            // `single_post_loaded` delivers the post. The C++ counts the post as delivered.
            cx.job(Job::LoadSinglePost {
                post_id,
                recipient_wid: wid,
            });
            return true;
        }
        if self.posts.get_context(post_id).is_none() {
            error!("[unsent-post], no such post context, postId:0x{post_id:X}");
            return false;
        }
        self.post_delivery_event(cx, wid, post_id);
        true
    }

    /// PDB: `UnsentPostChecker::deliverUnsentPost`, after `LoadSinglePost`.
    fn single_post_loaded(
        &mut self,
        cx: &mut PoCx<'_>,
        post_id: i64,
        wid: u16,
        result: Result<Box<PostInfo>, DbRetValue>,
    ) {
        let post = match result {
            Ok(post) => post,
            Err(v) => {
                error!(
                    "[unsent-post], exception occurred; failed to load single post, dbRetValue:{v}, postId:0x{post_id:X}"
                );
                return;
            }
        };
        if !self.posts.add_context(post) {
            error!("[postoffice-db], post context duplication, postId:0x{post_id:X}");
            return;
        }
        // LIFT: the state can change while the job runs. Then the post waits in the list again.
        if self.check_destination_service_state(wid) {
            self.post_delivery_event(cx, wid, post_id);
        } else if !self.unsent.register_unsent_post(wid, post_id, true) {
            self.posts.remove_context(post_id);
        }
    }
}

/// Logs a send error. Returns `true` on success.
pub(crate) fn log_send(result: Result<(), EncodeError>) -> bool {
    match result {
        Ok(()) => true,
        Err(e) => {
            error!("[postoffice], failed to compose packet: {e}");
            false
        }
    }
}
