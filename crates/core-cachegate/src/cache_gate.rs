//! `CacheGate.cpp`: the daemon object, its config, and the event entry.

use crate::cache_d::{CacheD, CacheDList, CachedListEntry, CachedListFile};
use crate::client_manager::ClientManager;
use crate::error::CachedListError;
use bloodlib::session_map::SessionMap;
use contract::{
    Action, Address, CloseMode, Cx, Event, LinkId, ListenerId, Origin, Service, SessionId, ShardId, ShardInfo,
};
use core::net::Ipv4Addr;
use proto::cache_gate::CacheGateFailReason;
use proto::fragment::{SendFragmentPacketConcatenater, frame_list};
use std::sync::Arc;

/// LIFT: no PDB name. The port id 1 of `Network::OpenPort`
/// (`CacheGate::initNetwork` 0x4770): the public listener for the clients.
/// The handler is `CacheGateSessionHandler`.
pub const PUBLIC_PORT_ID: ListenerId = ListenerId(1);
/// LIFT: no PDB name. The port id 2 of `Network::OpenPort`: the outgoing
/// CacheD links. The handler is `CacheDChannel`. The host has no listener
/// with this id; a session on it comes only from `Event::Connected`.
pub const CACHED_PORT_ID: ListenerId = ListenerId(2);

/// LIFT: no PDB name. The CacheGate packet version in the hello
/// (`HandleCacheGateHello` 0x4c00, `CacheGate::PrintDependency` 0x4b90).
pub const CACHEGATE_PACKET_VERSION: i16 = 4;
/// LIFT: no PDB name. The economy packet version in the hello.
pub const CACHE_ECONOMY_PACKET_VERSION: i16 = 10;

/// PDB: `CacheGateConfig` (CacheGate PDB). The values of `_Def`
/// (CacheGate 0x596c0). The parser of the config file is in `shared`
/// (`Config::Load`); the host fills this struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheGateConfig {
    /// Key `root-path`. PDB: `_rootPath`.
    pub root_path: String,
    /// Key `log-path`. PDB: `_logPath`.
    pub log_path: String,
    /// Key `config-path`. PDB: `_configPath`. Required in the C++.
    pub config_path: String,
    /// Key `worker-thread`. PDB: `_workerThreadCount`. The host uses it for
    /// the shard count.
    pub worker_thread_count: i32,
    /// Key `dump-type`. PDB: `_dumpType`. Default 1.
    pub dump_type: i32,
    /// Key `max-cached-session-count`. PDB: `_maxCachedSessionCount`.
    /// Required. The host limit is this value + 1 when it is above 0.
    pub max_cached_session_count: u32,
    /// Key `max-public-session-count`. PDB: `_maxPublicSessionCount`.
    /// Required. The host limit is this value + 1 when it is above 0.
    pub max_public_session_count: u32,
    /// Key `public-port`. PDB: `_publicPort`. Default 20800.
    pub public_port: u16,
    /// Key `wid`. PDB: `_wid`. The world id of this CacheGate. It is the
    /// `fromWid` of `CacheGate_RelayFailCmd`.
    pub wid: u16,
}

impl Default for CacheGateConfig {
    fn default() -> Self {
        Self {
            root_path: String::new(),
            log_path: String::new(),
            config_path: String::new(),
            worker_thread_count: 0,
            dump_type: 1,
            max_cached_session_count: 0,
            max_public_session_count: 0,
            public_port: 20800,
            wid: 0,
        }
    }
}

/// The config of the core. Plain data. The host loads the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The daemon config file.
    pub cache_gate: CacheGateConfig,
    /// The entries of `cached-list.config.xml` at the start
    /// (`crate::store::init_cached_list`). The host opens `LinkId(wid)` to
    /// `addr:port` of the entry.
    pub cached_list: Vec<CachedListEntry>,
    /// LIFT: no PDB name. The most bytes that one session can hold while it
    /// joins the fragments of a relay. The C++ has no limit, so a peer can
    /// make the daemon hold memory with no end. Above the limit the session
    /// gets the "concatenate fail" path (closed).
    pub max_fragment_packet_size: usize,
}

impl Config {
    /// The default of [`Config::max_fragment_packet_size`]: 4 MiB.
    pub const DEFAULT_MAX_FRAGMENT_PACKET_SIZE: usize = 4 << 20;
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cache_gate: CacheGateConfig::default(),
            cached_list: Vec::new(),
            max_fragment_packet_size: Self::DEFAULT_MAX_FRAGMENT_PACKET_SIZE,
        }
    }
}

/// LIFT: no PDB name. The result of `ClientManager::AddSession` on the
/// owner shard of the wid, for the hello handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddSessionResult {
    /// The wid was free. The session has it now.
    Ok,
    /// The wid had a session (`current != nullptr`). The owner closed it.
    Duplicate,
    /// `AddSession` failed: the session has a wid already.
    Fail,
}

/// The messages of CacheGate between shards, from jobs and from the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// From the host, to one shard. PDB: `CacheGate::reload`
    /// (CacheGate 0x4970), the console command.
    Reload,
    /// From the job. The result of `Job::LoadCachedListConfigFile`.
    CachedListLoaded {
        /// The `reload` value of the job.
        reload: bool,
        /// The parsed file.
        result: Result<Arc<CachedListFile>, CachedListError>,
    },
    /// To all shards. Apply the parsed file to the `CacheDList` copy.
    ApplyCachedList {
        /// The `reload` argument of `LoadCachedListConfigFile`.
        reload: bool,
        /// The parsed file.
        file: Arc<CachedListFile>,
    },
    /// To the owner shard of `wid`. The `GetSession` + `AddSession` part of
    /// `HandleCacheGateHello`.
    AddSession {
        /// The wid of the hello.
        wid: u16,
        /// The session that sent the hello.
        session: SessionId,
        /// True when the session is in `_idIndexMap` already.
        indexed: bool,
    },
    /// To the home shard of `session`. The answer to `AddSession`.
    AddSessionResult {
        /// The wid of the hello.
        wid: u16,
        /// The session that sent the hello.
        session: SessionId,
        /// The result.
        result: AddSessionResult,
    },
    /// To the owner shard of `wid`. PDB: `ClientManager::ReleaseSession`.
    ReleaseSession {
        /// The wid of the session.
        wid: u16,
        /// The session.
        session: SessionId,
    },
    /// To the home shard of `session`. `current->Close(false)` of
    /// `HandleCacheGateHello`.
    CloseSession {
        /// The session to close.
        session: SessionId,
    },
    /// To all shards. The owner shard changed the route of a client wid.
    ClientRoute {
        /// The wid.
        wid: u16,
        /// The session, or `None` after a release.
        session: Option<SessionId>,
    },
    /// To all shards. The home shard of a CacheD link changed its state.
    CacheDStatus {
        /// The wid of the CacheD.
        wid: u16,
        /// PDB: `CacheD::_status`.
        status: u8,
        /// The link session.
        session: Option<SessionId>,
    },
    /// To the home shard of `session`. Send these frames to it. The bytes
    /// are `[u16 frame size][frame]` records.
    Deliver {
        /// The target session.
        session: SessionId,
        /// The frames.
        frames: Box<[u8]>,
    },
}

/// The blocking work of CacheGate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// PDB: the file read of `CacheDList::LoadCachedListConfigFile`
    /// (CacheGate 0x2b20).
    LoadCachedListConfigFile {
        /// PDB: the `reload` argument. True: connect the new entries.
        reload: bool,
    },
}

/// LIFT: no PDB name. The state that the C++ keeps behind `Session*`.
#[derive(Debug, Default)]
pub(crate) struct SessionState {
    /// PDB: `(session->_id >> 32) == 1`: the session is on the public port.
    pub(crate) is_client: bool,
    /// PDB: `Session::_channel`: the wid of the `CacheD` of a link session.
    pub(crate) channel: Option<u16>,
    /// PDB: `ClientManager::_idIndexMap`: the wid of this client session.
    pub(crate) hello_wid: Option<u16>,
    /// LIFT: no PDB name. True while `Msg::AddSession` is on its way.
    pub(crate) hello_pending: bool,
    /// PDB: `Session::_concatenater`.
    pub(crate) concatenater: SendFragmentPacketConcatenater,
}

/// The context type of the CacheGate handlers.
pub(crate) type CgCx<'a> = Cx<'a, Msg, Job>;

/// PDB: `CacheGate` (CacheGate PDB). One instance for each shard.
///
/// | State | Authority | Other shards |
/// | --- | --- | --- |
/// | Client wid to session | `ShardInfo::owner_of(wid)` | read-only route copy |
/// | `CacheD` status and session | the home shard of the link session | read-only copy |
/// | Per-session state | the home shard of the session | none |
#[derive(Debug)]
pub struct CacheGate {
    /// PDB: `_config`.
    pub(crate) config: CacheGateConfig,
    /// See [`Config::max_fragment_packet_size`].
    pub(crate) max_fragment_packet_size: usize,
    /// PDB: `_cachedList`.
    pub(crate) cached_list: CacheDList,
    /// PDB: `_clientManager`.
    pub(crate) client_manager: ClientManager,
    /// LIFT: no PDB name. See [`SessionState`].
    pub(crate) sessions: SessionMap<SessionState>,
}

impl Service for CacheGate {
    type Config = Config;
    type Msg = Msg;
    type Job = Job;

    /// PDB: `CacheGate::initialize` (CacheGate 0x4510), the part after the
    /// file load (`crate::store::init_cached_list`). `CacheDList::Initialize`
    /// (CacheGate 0x2660) only makes the empty map: `CacheDList::default`.
    fn new(config: &Config, _shard: ShardInfo) -> Self {
        let mut cached_list = CacheDList::default();
        for entry in &config.cached_list {
            // PDB: `LoadCachedListConfigFile(file, false)`: a second entry
            // with the same wid and address gives a log line only.
            if cached_list.find(entry.wid).is_none() {
                cached_list.add_cache_d(entry.wid, entry.addr, entry.port);
            }
        }
        Self {
            config: config.cache_gate.clone(),
            max_fragment_packet_size: config.max_fragment_packet_size,
            cached_list,
            client_manager: ClientManager::default(),
            sessions: SessionMap::default(),
        }
    }

    fn handle(&mut self, cx: &mut Cx<'_, Msg, Job>, event: Event<'_, Msg>) {
        match event {
            Event::Start => self.init_network(cx),
            Event::Accepted {
                session, listener, ..
            } => self.on_accept(cx, session, listener),
            Event::Connected { session, link, first } => self.on_connect(cx, session, link, first),
            Event::ConnectFailed { link } => {
                tracing::debug!(wid = link.0, "[cg], cached connect fail");
            }
            Event::Packet { session, frame } => self.packet_handler(cx, session, frame),
            Event::Closed { session, .. } => self.on_close(cx, session),
            Event::Timer { .. } => {}
            Event::Message { from, msg } => self.on_message(cx, from, msg),
            Event::Stop => self.shutdown(cx),
        }
    }
}

impl CacheGate {
    /// PDB: `CacheGate::ShortName` (CacheGate 0x4050).
    pub const SHORT_NAME: &'static str = "cacheGate";
    /// PDB: `CacheGate::Name` (CacheGate 0x4060).
    pub const NAME: &'static str = "CacheGate";
    /// PDB: `CacheGate::ServiceName` (CacheGate 0x4070).
    pub const SERVICE_NAME: &'static str = "BnS CacheGate";
    /// PDB: `CacheGate::Descriptions` (CacheGate 0x4080).
    pub const DESCRIPTIONS: &'static str = "Blade&Soul OuterWorld CacheGate";
    /// PDB: `CacheGate::GetTimerInterval` (CacheGate 0x4090). CacheGate adds
    /// no timer job, so the core sets no timer.
    pub const TIMER_INTERVAL: u32 = 1000;
    /// PDB: `CacheGate::GetTimerMaxTime` (CacheGate 0x40a0).
    pub const TIMER_MAX_TIME: u32 = 20;
    /// PDB: `CacheGate::PrintDependency` (CacheGate 0x4b90). The lines that
    /// `--version` prints after the version line.
    pub const PRINT_DEPENDENCY: &'static str =
        "packet cachegate 4.0\nlib xmlreader 15.0\nconfig bns-common-config 2\n";

    /// PDB: `CacheGate::initNetwork` (CacheGate 0x4770), the
    /// `CacheDList::MakeSessionAll` call (CacheGate 0x27d0). The host opens
    /// the ports. Shard 0 asks for all links, so each link has one request.
    fn init_network(&mut self, cx: &mut CgCx<'_>) {
        if cx.shard.id != ShardId(0) {
            return;
        }
        // LIFT: no lock; the shard owns the list (C++ `CacheDList::_lock`, 0x27d0).
        let ids: Vec<(u16, Ipv4Addr)> = self.cached_list.iter().map(|c| (c.id, c.addr)).collect();
        for (id, addr) in ids {
            if self.try_connect(cx, id) {
                tracing::debug!(wid = id, ip_address = %addr, "[cached list], connect");
            } else {
                tracing::debug!(wid = id, ip_address = %addr, "[cached list], try connect fail");
            }
        }
    }

    /// PDB: `CacheD::TryConnect` (CacheGate 0x23e0). `MakeSession(2, ..)`
    /// becomes a connect request for `LinkId(wid)`. Only shard 0 asks, so
    /// each link has one request.
    ///
    /// LIFT: no lock; the shard owns the entry (C++ `CacheD::_lock`). The
    /// request cannot fail in a sans-IO core, so the result is `true`. A
    /// failed connect comes later as `Event::ConnectFailed`.
    pub(crate) fn try_connect(&mut self, cx: &mut CgCx<'_>, wid: u16) -> bool {
        if cx.shard.id == ShardId(0) {
            cx.out.push(Action::Connect { link: LinkId(wid) });
        }
        true
    }

    /// PDB: `DaemonChannel::OnAccept` (CacheGate 0x108b0) and
    /// `CacheGateSessionHandler::OnAccept` (returns true). On port 2 the
    /// C++ calls `ClientSideDaemonChannel::onAccept` (CacheGate 0x40b0). It
    /// returns false, so `OnAccept` returns false and the session closes. The
    /// `ConnectedSessionCount` add happens only on `true`.
    fn on_accept(&mut self, cx: &mut CgCx<'_>, session: SessionId, listener: ListenerId) {
        if listener != PUBLIC_PORT_ID {
            cx.close(session, CloseMode::Abort);
            return;
        }
        self.sessions.insert(
            session,
            SessionState {
                is_client: true,
                ..SessionState::default()
            },
        );
    }

    /// PDB: `DaemonChannel::OnClose` (CacheGate 0x10910) and `CacheDChannel::onClose` for a link.
    ///
    /// `CacheGateSessionHandler::OnClose` (CacheGate 0x4b40) for a client,
    /// `CacheDChannel::onClose` (CacheGate 0x3e40) for a link.
    fn on_close(&mut self, cx: &mut CgCx<'_>, session: SessionId) {
        let Some(state) = self.sessions.remove(session) else {
            return;
        };
        if let Some(wid) = state.channel {
            self.cache_d_channel_on_close(cx, session, wid);
        }
        // The C++ calls `ReleaseSession` only for the public port. A link
        // session cannot have a wid here (`handle_cache_gate_hello`).
        if let Some(wid) = state.hello_wid {
            self.route(
                cx,
                cx.shard.owner_of(u64::from(wid)),
                Msg::ReleaseSession { wid, session },
            );
        }
    }

    /// PDB: `CacheGate::shutdown` (CacheGate 0x4930). The host closes the
    /// ports (`Network::ClosePort`) and all sessions after `Event::Stop`.
    fn shutdown(&mut self, cx: &mut CgCx<'_>) {
        self.remove_session_all(cx);
        self.client_manager.release_all_session();
    }

    /// PDB: `CacheDList::RemoveSessionAll` (CacheGate 0x2940).
    ///
    /// For each `CacheD` with a link session on this shard: stop the
    /// reconnect (`Session::StopReconnect`), then close the session
    /// (`CacheD::Close`). Then clear the map.
    ///
    /// LIFT: no lock; the shard owns the list (C++ `CacheDList::_lock`). The
    /// C++ `Close` calls `CacheDChannel::onClose` with `tryReconnect` false.
    /// Here the session forgets its `CacheD` first, so this function writes
    /// the `closed` log lines of `onClose`. `closeAll` is true for the last
    /// link (`DaemonChannel::ConnectedSessionCount` is 0).
    pub(crate) fn remove_session_all(&mut self, cx: &mut CgCx<'_>) {
        let links: Vec<(u16, SessionId)> = self
            .cached_list
            .iter()
            .filter_map(|c| c.session.map(|s| (c.id, s)))
            .filter(|&(_, s)| self.sessions.get(s).is_some())
            .collect();
        let count = links.len();
        for (n, (wid, session)) in links.into_iter().enumerate() {
            cx.out.push(Action::StopReconnect { link: LinkId(wid) });
            if let Some(state) = self.sessions.get_mut(session) {
                state.channel = None;
            }
            cx.close(session, CloseMode::Graceful);
            tracing::debug!(%session, channel = wid, "Cached channel closed");
            if n + 1 == count {
                tracing::debug!(%session, channel = wid, "Cached channel closed(All)");
            }
        }
        self.cached_list.clear();
        tracing::debug!("[cached list], RemoveSessionAll success,");
    }

    /// LIFT: no PDB name. Gives a message to a shard. When the shard is this
    /// one, the call is direct: a host with one shard has no message hop.
    pub(crate) fn route(&mut self, cx: &mut CgCx<'_>, shard: ShardId, msg: Msg) {
        if shard == cx.shard.id {
            self.on_message(cx, Origin::Shard(shard), msg);
        } else {
            cx.post(Address::Shard(shard), msg);
        }
    }

    /// LIFT: no PDB name. Gives a message to all other shards. A shard
    /// ignores its own broadcast (`on_message`).
    pub(crate) fn broadcast(cx: &mut CgCx<'_>, msg: Msg) {
        if cx.shard.count > 1 {
            cx.post(Address::AllShards, msg);
        }
    }

    /// LIFT: no PDB name. The entry for `Event::Message`.
    fn on_message(&mut self, cx: &mut CgCx<'_>, from: Origin, msg: Msg) {
        let own = from == Origin::Shard(cx.shard.id);
        match msg {
            Msg::Reload => self.reload(cx),
            Msg::CachedListLoaded { reload, result } => self.cached_list_loaded(cx, reload, result),
            Msg::ApplyCachedList { reload, file } => {
                if !own {
                    self.load_cached_list_config_file(cx, &file, reload);
                }
            }
            Msg::AddSession {
                wid,
                session,
                indexed,
            } => self.add_session(cx, wid, session, indexed),
            Msg::AddSessionResult { wid, session, result } => {
                self.add_session_result(cx, wid, session, result)
            }
            Msg::ReleaseSession { wid, session } => {
                if self.client_manager.release_session(wid, session) {
                    Self::broadcast(cx, Msg::ClientRoute { wid, session: None });
                }
            }
            Msg::CloseSession { session } => {
                if self.sessions.get(session).is_some() {
                    cx.close(session, CloseMode::Graceful);
                }
            }
            Msg::ClientRoute { wid, session } => {
                if !own {
                    self.client_manager.set_route(wid, session);
                }
            }
            Msg::CacheDStatus { wid, status, session } => {
                if !own && let Some(cached) = self.cached_list.find_mut(wid) {
                    cached.status = status;
                    cached.session = session;
                    cached.invalid = session.is_none();
                }
            }
            Msg::Deliver {
                session,
                frames: bytes,
            } => {
                if self.sessions.get(session).is_none() {
                    return;
                }
                for frame in frame_list(&bytes) {
                    if let Err(error) = cx.out.send_frame(session, frame) {
                        tracing::error!(%session, %error, "[cg], relay send fail");
                    }
                }
            }
        }
    }

    /// PDB: `CacheGate::reload` (CacheGate 0x4970).
    fn reload(&mut self, cx: &mut CgCx<'_>) {
        tracing::debug!("[cg], reload start");
        cx.job(Job::LoadCachedListConfigFile { reload: true });
    }

    /// PDB: `CacheGate::reload` (CacheGate 0x4970), after the file read.
    fn cached_list_loaded(
        &mut self,
        cx: &mut CgCx<'_>,
        reload: bool,
        result: Result<Arc<CachedListFile>, CachedListError>,
    ) {
        let file = match result {
            Ok(file) => file,
            Err(error) => {
                tracing::error!(%error, "[cg], reload fail; failed to load cached list config file");
                return;
            }
        };
        self.load_cached_list_config_file(cx, &file, reload);
        Self::broadcast(
            cx,
            Msg::ApplyCachedList {
                reload,
                file: Arc::clone(&file),
            },
        );
        if !file.result {
            tracing::error!("[cg], reload fail; failed to load cached list config file");
            return;
        }
        // The C++ reloads `BnsCommonConfig` here. That config belongs to the
        // crate `shared`; CacheGate reads no value of it.
        tracing::debug!("[cg], reload success");
    }

    /// PDB: the apply part of `CacheDList::LoadCachedListConfigFile`
    /// (CacheGate 0x2b20).
    ///
    /// | Entry | Action |
    /// | --- | --- |
    /// | new wid | `addCacheD`; connect when `reload` |
    /// | same address and port | log only |
    /// | other address or port | `del`, `addCacheD` with connect, stop the old link |
    ///
    /// An entry that is no more in the file stays (as in the C++).
    fn load_cached_list_config_file(&mut self, cx: &mut CgCx<'_>, file: &CachedListFile, reload: bool) {
        for entry in &file.entries {
            let old = self.cached_list.find(entry.wid).copied();
            let connect = match old {
                None => {
                    if !self.cached_list.add_cache_d(entry.wid, entry.addr, entry.port) {
                        continue;
                    }
                    reload
                }
                Some(old) if old.addr == entry.addr && old.port == entry.port => {
                    tracing::debug!(
                        wid = entry.wid,
                        "[cached list], already exist cached, same address and port"
                    );
                    continue;
                }
                Some(old) => {
                    self.cached_list.del(entry.wid);
                    self.cached_list.add_cache_d(entry.wid, entry.addr, entry.port);
                    // PDB: `session->StopReconnect()` + `existing->Close()`.
                    // The host stops the old link when it gets the connect
                    // request for the changed `LinkId`.
                    if let Some(session) = old.session
                        && let Some(state) = self.sessions.get_mut(session)
                    {
                        // The close event must not change the new entry.
                        state.channel = None;
                        cx.close(session, CloseMode::Graceful);
                    }
                    true
                }
            };
            if connect {
                // PDB: `CacheDList::addCacheD` (CacheGate 0x3700) calls `CacheD::TryConnect`.
                self.try_connect(cx, entry.wid);
            }
        }
    }

    /// The `GetSession` + `AddSession` part of `HandleCacheGateHello`
    /// (CacheGate 0x4c00). Runs on the owner shard of `wid`.
    fn add_session(&mut self, cx: &mut CgCx<'_>, wid: u16, session: SessionId, indexed: bool) {
        let result = if let Some(current) = self.client_manager.get_session(wid) {
            // PDB: `current->Close(false)`.
            self.route(cx, current.shard(), Msg::CloseSession { session: current });
            AddSessionResult::Duplicate
        } else if indexed || !self.client_manager.add_session(wid, session) {
            AddSessionResult::Fail
        } else {
            Self::broadcast(
                cx,
                Msg::ClientRoute {
                    wid,
                    session: Some(session),
                },
            );
            AddSessionResult::Ok
        };
        self.route(
            cx,
            session.shard(),
            Msg::AddSessionResult { wid, session, result },
        );
    }

    /// PDB: `CacheGate::_instance->_config->_wid`.
    #[must_use]
    pub const fn wid(&self) -> u16 {
        self.config.wid
    }

    /// PDB: `CacheDList::Find` (CacheGate 0x2710). For the host console and
    /// for tests.
    #[must_use]
    pub fn find_cached(&self, wid: u16) -> Option<&CacheD> {
        self.cached_list.find(wid)
    }

    /// PDB: `ClientManager::GetSession` (CacheGate 0x6050). For the host
    /// console and for tests.
    #[must_use]
    pub fn get_session(&self, wid: u16) -> Option<SessionId> {
        self.client_manager.get_session(wid)
    }

    /// The `PipeConsole` invalid list: the keys of the links that are down.
    ///
    /// PDB: `PipeConsole::SetInvalidInfo` (CacheGate 0x15d90). The C++ adds or removes the key in
    /// the console list. Here the `invalid` flag of each `CacheD` is the list.
    pub fn invalid_info(&self) -> impl Iterator<Item = String> + '_ {
        self.cached_list
            .iter()
            .filter(|c| c.invalid)
            .map(CacheD::daemon_invalid_info_key)
    }
}

/// LIFT: no PDB name. The fail reason of a hello that the C++ rejects with
/// no reason field. See the `BUG(fixed)` note of `handle_cache_gate_hello`.
pub(crate) const fn hello_fail_reason(result: AddSessionResult) -> CacheGateFailReason {
    match result {
        AddSessionResult::Duplicate => CacheGateFailReason::CACHEGATE_HELLOFAIL_DUPLICATE_SERVER_ID,
        AddSessionResult::Ok | AddSessionResult::Fail => CacheGateFailReason::CACHEGATE_SYSTEM_ERROR,
    }
}
