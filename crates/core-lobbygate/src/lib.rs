//! LobbyGate logic as a sans-IO `contract::Service`.
//!
//! LobbyGate is the door between the game client and LobbyDaemon (LobbyD).
//! It does the crypto handshake and the login relay, and it copies each
//! other packet between the client and LobbyD.
//!
//! | C++ file | Module |
//! | --- | --- |
//! | `Client.cpp` | [`client`] |
//! | `LobbyGatePacketHandler.cpp` | [`lobby_gate_packet_handler`] |
//! | `LobbyDChannel.cpp` | [`lobby_d_channel`] |
//! | `LobbyDPacketHandler.cpp` | [`lobby_d_packet_handler`] |
//! | `LobbyGate.cpp` | [`lobby_gate`] |
//! | `LobbyGateConfig.cpp` | [`lobby_gate_config`] |
//! | `ContentsRuleConfigDefinition.cpp` | [`contents_rule_config_definition`] |
//! | `WorldListManager.cpp` | [`world_list_manager`] |
//! | `PcCafeMileageFeverTimeScheduleList.cpp` | [`pc_cafe_mileage_fever_time_schedule_list`] |
//!
//! The packet types and the fragment packet are in the crate `proto`. The
//! client wire (the packets, the command switch tables and the fragment
//! frames) is in `proto::client`: the core talks to the client only through
//! `ClientMsg`, `ServerMsg` and the `ClientDialect` of the client listener.
//!
//! Shards: each shard owns its client sessions. Shard 0 (the home shard)
//! owns the LobbyD link, the gate key map and the client key map. See
//! `STYLE.md` (the root of the repo).
#![forbid(unsafe_code)]

mod client;
mod contents_rule_config_definition;
mod error;
mod lobby_d_channel;
mod lobby_d_packet_handler;
mod lobby_gate;
mod lobby_gate_config;
mod lobby_gate_packet_handler;
mod pc_cafe_mileage_fever_time_schedule_list;
mod store;
mod world_list_manager;

#[cfg(test)]
mod tests;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use contract::{
    Action, Address, CloseMode, Cx, Event, LinkId, ListenerId, Origin, Service, SessionId, ShardId, ShardInfo,
};
use proto::client::{ClientDialect, EncodeScratch, dialect};
/// The types of [`Config::client_listener`], for the host.
pub use proto::client::{ClientListener, DialectId};

pub use crate::client::ClientEffect;
pub use crate::contents_rule_config_definition::CONTENTS_RULE_CONFIG_FILENAME;
pub use crate::error::HandlerError;
pub use crate::lobby_gate::{DESCRIPTIONS, NAME, PRINT_DEPENDENCY, SERVICE_NAME, SHORT_NAME};
pub use crate::lobby_gate_config::LobbyGateConfig;
pub use crate::lobby_gate_packet_handler::{Handshake, HandshakeCrypts, HandshakeError};
pub use crate::store::{Job, MemoryStore, Store, StoreRunner};

use crate::client::ClientTable;
use crate::contents_rule_config_definition::{ContentsRuleConfig, make_list_packet};
use crate::lobby_d_channel::Home;
use crate::lobby_gate::LobbyGateCooldownTimer;
use crate::pc_cafe_mileage_fever_time_schedule_list::PcCafeMileageFeverTimeScheduleListManager;
use crate::world_list_manager::WorldListManager;

// LIFT: no PDB name. Timer token kinds (STYLE R10): bits 63..56 = kind, bits 31..0 = session slot.
/// PDB: `ClientSessionTimerJob`.
pub(crate) const KIND_CLIENT_SESSION_TIMER_JOB: u64 = 1 << 56;
/// PDB: `LobbyGateCooldownTimer`.
pub(crate) const KIND_LOBBY_GATE_COOLDOWN_TIMER: u64 = 2 << 56;

/// PDB: `LobbyD::_state` value 1: LobbyD answered the hello with `HelloOk`.
pub(crate) const LOBBY_D_STATE_ENABLE_SERVICE: u8 = 1;

// LIFT: no PDB name. The shard that owns the LobbyD link (ARCHITECTURE: links).
const HOME_SHARD: ShardId = ShardId(0);

// LIFT: no PDB name for the two constants. The values are the C++ port ids: the first argument of
// `Network::OpenPort` in `LobbyGate::initNetwork` (LobbyGate 0x13220). The C++ opens no listen socket for
// `internal-port`: that value only goes to LobbyD in the hello (`LobbyD::hello`).
/// PDB: `Network::OpenPort(1, _clientPort, ..)`. The id of the `client-port` listener.
pub const CLIENT_LISTENER: ListenerId = ListenerId(1);
/// PDB: `Network::OpenPort(2, 0, ..)` and port id 2 in `LobbyD::Hello`. The id of the `lobby-daemon-port` link.
pub const LOBBY_D_LINK: LinkId = LinkId(2);

/// The config of the LobbyGate core. Plain data; the host makes it.
#[derive(Clone, Debug)]
pub struct Config {
    /// The listener for game clients (C++ port id 1) and its client dialect.
    ///
    /// One dialect for each listener. A GM dialect (`gm419`) is a separate
    /// listener with separate sessions; it does not exist yet.
    pub client_listener: ClientListener,
    /// The outgoing link to LobbyDaemon. Its home shard is shard 0.
    pub lobby_d_link: LinkId,
    /// PDB: `LobbyGate::_config`.
    pub lobby_gate: LobbyGateConfig,
    /// The crypto handshake of `HandleLobbyGate_HelloReq`. The host gives
    /// `crypto::handshake::HandshakeServer`.
    pub handshake: Arc<dyn Handshake>,
    /// PDB: `LobbyGate::_broadcastCrypt` (`key`, `size`). The login OK packets
    /// carry it to the client (format `K`). The host makes it at start with
    /// `crypto::broadcast_packet_crypt::BroadcastPacketCrypt::initialize`.
    pub broadcast_key: Arc<[u8]>,
}

/// A message to the home shard from the shard that owns a client session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeMsg {
    /// PDB: `LobbyD::SendInitSessionWithNPTokenReq` with `GateKeyManager::MakeGateKey`.
    InitSessionWithNPTokenReq {
        /// The client session.
        session: SessionId,
        /// The gate key that the owner shard made.
        gate_key: i64,
        /// The NP token of the client.
        np_token: [u8; 16],
        /// The portal account id of the client.
        portal_account_id: [u8; 16],
        /// The client IPv4 address.
        ip: u32,
    },
    /// PDB: `LobbyD::SendInitSessionWithLobbyTokenReq` with `GateKeyManager::MakeGateKey`.
    InitSessionWithLobbyTokenReq {
        /// The client session.
        session: SessionId,
        /// The gate key that the owner shard made.
        gate_key: i64,
        /// The client key from the client packet.
        cli_key: i64,
        /// The lobby token from the client packet.
        lobby_token: u64,
        /// The client IPv4 address.
        ip: u32,
    },
    /// PDB: `ClientSessionHandler::OnClose`: a session with a gate key closed.
    SessionClosed {
        /// The client session.
        session: SessionId,
        /// Its gate key.
        gate_key: i64,
    },
    /// PDB: `HandleLobbyGate_BypassPacket`: a client packet for LobbyD.
    Bypass {
        /// The client session.
        session: SessionId,
        /// The LobbyD command.
        cmd: u16,
        /// The client key.
        cli_key: i64,
        /// The client packet body.
        body: Box<[u8]>,
    },
}

/// The messages of LobbyGate: between its shards, from a job and from the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// Owner shard to home shard.
    Home(HomeMsg),
    /// Home shard to the owner shard of `session` (`Address::SessionOwner`).
    Client {
        /// The client session.
        session: SessionId,
        /// The change of the client state.
        effect: ClientEffect,
        /// A frame list (`[len: u16][cmd: u16][body]`, 0 or more times) for the client.
        frames: Box<[u8]>,
    },
    /// Home shard to all shards. PDB: `LobbyD::_state` and the connect state of the link.
    LobbyDState {
        /// True when the LobbyD link is up.
        connected: bool,
        /// PDB: `LobbyD::_state`. 1 = service enabled.
        state: u8,
    },
    /// Home shard to all shards. PDB: `WorldListManager::SetWorldList`.
    SetWorldList(Arc<[u8]>),
    /// Home shard to all shards. PDB:
    /// `PcCafeMileageFeverTimeScheduleListManager::SetPcCafeMileageFeverTimeScheduleList`.
    SetPcCafeMileageFeverTimeScheduleList(Arc<[u8]>),
    /// Home shard to all shards. PDB: `ClientManager::BroadcastAnnounceNotify`.
    BroadcastAnnounceNotify(Arc<[u8]>),
    /// Home shard to all shards. PDB: `ContentsRuleConfig::ListPacket`.
    SetContentsRuleConfig(Arc<[u8]>),
    /// The result of [`Job::LoadContentsRuleConfig`]. `None` = no file.
    ContentsRuleConfigLoaded(Option<String>),
    /// Host to each shard. PDB: `LobbyGate::cooldown` (the console command).
    Cooldown,
    /// A shard to the home shard: its cooldown is complete.
    CooldownCompleted,
}

/// PDB: `LobbyGate`. One instance for each shard.
#[derive(Debug)]
pub struct LobbyGate {
    /// PDB: `LobbyGate::_config`.
    pub(crate) config: LobbyGateConfig,
    client_listener: ListenerId,
    /// The client dialect of `client_listener`.
    // ❓ The cached client lists (world list, pc cafe list, contents rule list) hold the
    // bytes of this one dialect. A second client listener needs a cache for each dialect
    // and the dialect in `Client` and `GateKeyEntry`.
    pub(crate) dialect: &'static dyn ClientDialect,
    lobby_d_link: LinkId,
    pub(crate) handshake: Arc<dyn Handshake>,
    /// PDB: `LobbyGate::_broadcastCrypt.key`.
    pub(crate) broadcast_key: Arc<[u8]>,
    pub(crate) shard: ShardInfo,
    /// The client sessions of this shard.
    pub(crate) clients: ClientTable,
    /// PDB: `GateKeyManager::_tidSeed`.
    pub(crate) tid_seed: i64,
    /// PDB: `LobbyGateCooldownTimer`. `Some` after the cooldown start.
    pub(crate) cooldown: Option<LobbyGateCooldownTimer>,
    /// The number of shards with a complete cooldown. Home shard only.
    pub(crate) cooldowned_shards: u16,
    /// PDB: the `ContentsRuleConfig` globals.
    pub(crate) contents_rule: ContentsRuleConfig,
    /// A buffer for packets in work. No handler keeps data in it.
    pub(crate) scratch: Vec<u8>,
    /// The client encode state in work. No handler keeps data in it.
    pub(crate) encode_scratch: EncodeScratch,
    /// The handshake reply in work (`HelloOk`). No handler keeps data in it.
    pub(crate) handshake_reply: Vec<u8>,
    /// True when the LobbyD link is up. A copy of the home shard state.
    pub(crate) lobby_d_connected: bool,
    /// PDB: `LobbyD::_state`. A copy of the home shard state.
    pub(crate) lobby_d_state: u8,
    /// The state that only the home shard has.
    pub(crate) home: Option<Box<Home>>,
    /// PDB: `LobbyGate::_worldListManger`.
    pub(crate) world_list_manager: WorldListManager,
    /// PDB: `LobbyGate::_pcCafeMileageFeverTimeScheduleListManager`.
    pub(crate) pc_cafe_mileage_fever_time_schedule_list_manager: PcCafeMileageFeverTimeScheduleListManager,
}

/// PDB: `Connection::_ip`: the IPv4 address as the C++ `unsigned long`.
///
/// The C++ value is `sin_addr.s_addr` (`BloodLib/source/Connection.cpp:117`,
/// `BloodLib/include/Connection.h:81`): the 4 address bytes in network order
/// in memory, read on a little-endian host.
// LIFT: an IPv6 peer gives 0. The C++ has IPv4 only.
fn peer_ip(peer: SocketAddr) -> u32 {
    match peer.ip() {
        IpAddr::V4(ip) => u32::from_le_bytes(ip.octets()),
        IpAddr::V6(_) => 0,
    }
}

impl Service for LobbyGate {
    type Config = Config;
    type Msg = Msg;
    type Job = Job;

    fn new(config: &Config, shard: ShardInfo) -> Self {
        Self {
            config: config.lobby_gate.clone(),
            client_listener: config.client_listener.listener,
            dialect: dialect(config.client_listener.dialect),
            lobby_d_link: config.lobby_d_link,
            handshake: Arc::clone(&config.handshake),
            broadcast_key: Arc::clone(&config.broadcast_key),
            shard,
            clients: ClientTable::default(),
            tid_seed: 0,
            cooldown: None,
            cooldowned_shards: 0,
            contents_rule: ContentsRuleConfig::default(),
            scratch: Vec::new(),
            encode_scratch: EncodeScratch::default(),
            handshake_reply: Vec::new(),
            lobby_d_connected: false,
            lobby_d_state: 0,
            home: (shard.id == HOME_SHARD).then(Box::default),
            world_list_manager: WorldListManager::default(),
            pc_cafe_mileage_fever_time_schedule_list_manager:
                PcCafeMileageFeverTimeScheduleListManager::default(),
        }
    }

    fn handle(&mut self, cx: &mut Cx<'_, Msg, Job>, event: Event<'_, Msg>) {
        match event {
            Event::Start => self.init_network(cx),
            Event::Accepted {
                session,
                listener,
                peer,
            } => {
                if listener == self.client_listener {
                    self.client_session_handler_on_accept(cx, session, peer_ip(peer));
                } else {
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Connected { session, link, .. } => {
                if link == self.lobby_d_link {
                    self.lobby_d_session_handler_on_connect(cx, session);
                } else {
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::ConnectFailed { link } => {
                tracing::warn!(?link, "[lobbyd], connect fail");
            }
            Event::Packet { session, frame } => {
                let res = if self.is_lobby_d_session(session) {
                    self.lobby_d_session_handler_packet_handler(cx, frame)
                } else {
                    self.client_session_handler_packet_handler(cx, session, frame)
                };
                // A C++ handler that returns `false` closes the session.
                if let Err(e) = res {
                    tracing::debug!(session = %session, cmd = frame.cmd, error = %e, "handler fail, close session");
                    cx.close(session, CloseMode::Abort);
                }
            }
            Event::Closed { session, .. } => {
                if self.is_lobby_d_session(session) {
                    self.lobby_d_session_handler_on_close(cx);
                } else {
                    self.client_session_handler_on_close(cx, session);
                }
            }
            Event::Timer { token } => match token.0 >> 56 {
                1 => {
                    let slot = u32::try_from(token.0 & 0xFFFF_FFFF).unwrap_or(u32::MAX);
                    self.client_session_timer_job_handle_event(cx, slot);
                }
                2 => self.lobby_gate_cooldown_timer_handle_event(cx),
                _ => tracing::error!(?token, "[lobbygate], timer with no handler"),
            },
            Event::Message { from, msg } => self.message(cx, from, msg),
            Event::Stop => self.shutdown(),
        }
    }
}

// LIFT: no PDB name. The functions below are the shard plumbing of the port.
impl LobbyGate {
    /// Gives a message to the home shard. On the home shard it runs at once.
    pub(crate) fn post_home(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: HomeMsg) {
        if self.home.is_some() {
            self.handle_home(cx, msg);
        } else {
            cx.post(Address::Shard(HOME_SHARD), Msg::Home(msg));
        }
    }

    /// Gives an effect and a frame list to the shard that owns `session`.
    pub(crate) fn post_client(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        effect: ClientEffect,
        frames: &[u8],
    ) {
        if session.shard() == self.shard.id {
            self.apply_client_effect(cx, session, effect, frames);
        } else {
            cx.post(
                Address::SessionOwner(session),
                Msg::Client {
                    session,
                    effect,
                    frames: frames.into(),
                },
            );
        }
    }

    /// Applies a shard-wide message on this shard now and posts it to the
    /// other shards. `Address::AllShards` includes this shard: [`Self::message`]
    /// drops the copy that comes back.
    pub(crate) fn broadcast(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: Msg) {
        if cx.shard.count > 1 {
            cx.post(Address::AllShards, msg.clone());
        }
        self.apply_shard_msg(cx, msg);
    }

    fn apply_shard_msg(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: Msg) {
        match msg {
            Msg::LobbyDState { connected, state } => {
                self.lobby_d_connected = connected;
                self.lobby_d_state = state;
            }
            Msg::SetWorldList(list) => self.world_list_manager.set_world_list(list),
            Msg::SetPcCafeMileageFeverTimeScheduleList(list) => {
                self.pc_cafe_mileage_fever_time_schedule_list_manager
                    .set_schedule_list(list);
            }
            Msg::BroadcastAnnounceNotify(frames) => self.client_manager_broadcast(cx, &frames),
            Msg::SetContentsRuleConfig(list) => self.contents_rule.list_packet = Some(list),
            other => tracing::error!(?other, "[lobbygate], not a shard-wide message"),
        }
    }

    fn message(&mut self, cx: &mut Cx<'_, Msg, Job>, from: Origin, msg: Msg) {
        match msg {
            Msg::Home(msg) => self.handle_home(cx, msg),
            Msg::Client {
                session,
                effect,
                frames,
            } => self.apply_client_effect(cx, session, effect, &frames),
            Msg::ContentsRuleConfigLoaded(text) => self.contents_rule_config_loaded(cx, text.as_deref()),
            Msg::Cooldown => self.cooldown(cx),
            Msg::CooldownCompleted => {
                if self.home.is_some() {
                    self.cooldown_completed(cx);
                }
            }
            // The sender applied its own copy in `broadcast`.
            _ if from == Origin::Shard(self.shard.id) => {}
            msg => self.apply_shard_msg(cx, msg),
        }
    }

    /// PDB: `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220) and
    /// `ContentsRuleConfig::MakeListPacket` (0x8a40), after the file read.
    ///
    /// A load error stops the daemon: the C++ `LobbyGate::initialize` fails.
    fn contents_rule_config_loaded(&mut self, cx: &mut Cx<'_, Msg, Job>, text: Option<&str>) {
        let Some(text) = text else {
            tracing::error!(
                file = CONTENTS_RULE_CONFIG_FILENAME,
                "[lobbygate], contents rule config load fail"
            );
            cx.out.push(Action::Shutdown);
            return;
        };
        // PDB: `ContentsRuleConfig::LoadContentsRuleConfig` (LobbyGate 0x82c0). The shared reader logs the load
        // and boundary fails. `LobbyGate::initialize` then calls `ContentsRuleConfig::Dump`.
        let list = shared::contents_rule_config_definition::ContentsRuleConfig::load_contents_rule_config(
            shared::contents_rule_config_definition::LOBBY_GATE,
            text,
        )
        .map_err(|e| e.to_string())
        .and_then(|config| {
            let list = make_list_packet(self.dialect, &config, self.contents_rule.config_reload_count)
                .map_err(|e| {
                    tracing::error!("[ContentsRuleConfig::LoadContentsRuleConfig], packet make failed");
                    e.to_string()
                })?;
            config.dump(self.contents_rule.config_reload_count);
            Ok(list)
        });
        match list {
            Ok(list) => self.broadcast(cx, Msg::SetContentsRuleConfig(list)),
            Err(error) => {
                tracing::error!(
                    file = CONTENTS_RULE_CONFIG_FILENAME,
                    error,
                    "[lobbygate], contents rule config load fail"
                );
                cx.out.push(Action::Shutdown);
            }
        }
    }
}
