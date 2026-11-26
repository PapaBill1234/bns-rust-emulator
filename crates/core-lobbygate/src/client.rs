//! `Client.cpp`: the client sessions, the gate keys and the client dispatch.

use std::collections::BTreeMap;

use contract::{CloseMode, Command, Cx, Frame, SessionId, TimerToken};

use proto::lobby_gate::{
    LobbyGateContentsRuleListReq, LobbyGateContentsRuleReloadNotify,
    LobbyGateGetPcCafeMileageFeverTimeScheduleListReq, LobbyGateGetWorldInfoListReq, LobbyGateHelloReq,
    LobbyGateLoginWithLobbyTokenReq, LobbyGateLoginWithNPTokenReq, LobbyGatePingReq,
};

use crate::error::HandlerError;
use crate::frame_list::send_frames;
use crate::{HomeMsg, Job, KIND_CLIENT_SESSION_TIMER_JOB, LobbyGate, Msg};

/// PDB: `Client::_state` value after `StartSessionWith*Ok`: the client is authed.
pub(crate) const CLIENT_STATE_AUTHED: u8 = 1;

/// The state of one client session. The owner shard keeps it.
///
/// PDB: `Client` (the channel of an authed session), `GateKeyEntry` and the
/// `Session::_extraData` of a client session, in one struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Client {
    /// The session. It tells a new session from an old one in the same slot.
    pub(crate) session: SessionId,
    /// PDB: `Client::_gateKey`. 0 = no login is open.
    pub(crate) gate_key: i64,
    /// PDB: `Client::GetId` (the client key from LobbyD). 0 = the C++ session has no `Client` channel.
    pub(crate) cli_key: i64,
    /// PDB: `Session::_extraData` (a `long long`): the time of the last
    /// contents rule list, in ms from the daemon start.
    pub(crate) contents_rule_last_send_time: i64,
    /// PDB: `Connection::_ip`.
    pub(crate) ip: u32,
    /// PDB: `Client::_state`. 1 = authed.
    pub(crate) state: u8,
    /// PDB: `Client::_broadcast`. The client gets the announce packets.
    pub(crate) broadcast: bool,
    /// PDB: `ClientSessionTimerJob::_timerReason`. 0 (`TR_NONE`) = no timer runs.
    pub(crate) timer_reason: u8,
}

impl Client {
    /// PDB: `ClientSessionHandler::OnAccept` (LobbyGate 0x6950) sets `_extraData` to 0.
    pub(crate) fn new(session: SessionId, ip: u32) -> Self {
        Self {
            session,
            gate_key: 0,
            cli_key: 0,
            contents_rule_last_send_time: 0,
            ip,
            state: 0,
            broadcast: false,
            timer_reason: 0,
        }
    }

    /// The C++ test `session->_channel != nullptr && client->_state == 1`.
    pub(crate) fn is_authed(&self) -> bool {
        self.cli_key != 0 && self.state == CLIENT_STATE_AUTHED
    }
}

// LIFT: no PDB name. The C++ keeps the state in the `Session` object. The
// core keeps a table with one entry for each session slot of the shard.
/// The client sessions of one shard, by session slot.
#[derive(Debug, Default)]
pub(crate) struct ClientTable {
    slots: Vec<Option<Client>>,
}

impl ClientTable {
    fn index(session: SessionId) -> usize {
        usize::try_from(session.slot()).unwrap_or(usize::MAX)
    }

    /// Adds the state of a new session.
    pub(crate) fn insert(&mut self, client: Client) {
        let index = Self::index(client.session);
        if self.slots.len() <= index {
            self.slots.resize(index + 1, None);
        }
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = Some(client);
        }
    }

    /// Gives the state of a session.
    pub(crate) fn get(&self, session: SessionId) -> Option<&Client> {
        self.slots
            .get(Self::index(session))?
            .as_ref()
            .filter(|c| c.session == session)
    }

    /// Gives the state of a session for a change.
    pub(crate) fn get_mut(&mut self, session: SessionId) -> Option<&mut Client> {
        self.slots
            .get_mut(Self::index(session))?
            .as_mut()
            .filter(|c| c.session == session)
    }

    /// Gives the state in a slot. A timer token has the slot only.
    pub(crate) fn get_slot(&self, slot: u32) -> Option<&Client> {
        self.slots.get(usize::try_from(slot).ok()?)?.as_ref()
    }

    /// Removes the state of a closed session.
    pub(crate) fn remove(&mut self, session: SessionId) -> Option<Client> {
        let slot = self.slots.get_mut(Self::index(session))?;
        if slot.as_ref().is_some_and(|c| c.session == session) {
            slot.take()
        } else {
            None
        }
    }

    /// Gives each client session.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Client> {
        self.slots.iter().flatten()
    }
}

/// PDB: `GateKeyEntry`. The home shard keeps one for each open login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GateKeyEntry {
    /// PDB: `GateKeyEntry::_session`.
    pub(crate) session: SessionId,
    /// PDB: `GateKeyEntry::_cliKey`. 0 = LobbyD gave no client key yet.
    pub(crate) cli_key: i64,
}

/// PDB: `GateKeyManager`. The home shard owns it.
///
/// PARITY: the C++ also has a map from session id to gate key (`_sgkMap`).
/// Here the owner shard keeps that link in `Client::gate_key`.
#[derive(Debug, Default)]
pub(crate) struct GateKeyManager {
    /// PDB: `GateKeyManager::_gkMap`.
    gk_map: BTreeMap<i64, GateKeyEntry>,
}

impl GateKeyManager {
    /// The home part of PDB `GateKeyManager::MakeGateKey` (LobbyGate 0x3ec0).
    /// `false` = the key is in use.
    pub(crate) fn add_gate_key(&mut self, gate_key: i64, session: SessionId) -> bool {
        if gate_key < 1 || self.gk_map.contains_key(&gate_key) {
            return false;
        }
        self.gk_map.insert(gate_key, GateKeyEntry { session, cli_key: 0 });
        true
    }

    /// PDB: `GateKeyManager::RemoveGateKey` (LobbyGate 0x4170).
    pub(crate) fn remove_gate_key(&mut self, gate_key: i64) -> Option<GateKeyEntry> {
        if gate_key < 1 {
            return None;
        }
        self.gk_map.remove(&gate_key)
    }

    /// PDB: `GateKeyManager::GetGKEntry` (LobbyGate 0x4330).
    pub(crate) fn get_gk_entry(&self, gate_key: i64) -> Option<&GateKeyEntry> {
        self.gk_map.get(&gate_key)
    }

    /// PDB: `GateKeyManager::GetGKEntry` (LobbyGate 0x4330), to set `GateKeyEntry::_cliKey`.
    pub(crate) fn get_gk_entry_mut(&mut self, gate_key: i64) -> Option<&mut GateKeyEntry> {
        self.gk_map.get_mut(&gate_key)
    }
}

/// PDB: `ClientManager`. The home shard owns it. It maps a client key to the
/// gate key; the gate key entry has the session.
#[derive(Debug, Default)]
pub(crate) struct ClientManager {
    /// PDB: `ClientManager::_cliMap`.
    cli_map: BTreeMap<i64, i64>,
}

impl ClientManager {
    /// PDB: `ClientManager::AddClient` (LobbyGate 0x5b40). `false` = the client key is in use.
    pub(crate) fn add_client(&mut self, gate_key: i64, cli_key: i64) -> bool {
        if self.cli_map.contains_key(&cli_key) {
            return false;
        }
        self.cli_map.insert(cli_key, gate_key);
        true
    }

    /// PDB: `ClientManager::RemoveClient` (LobbyGate 0x5d60).
    pub(crate) fn remove_client(&mut self, cli_key: i64) -> bool {
        self.cli_map.remove(&cli_key).is_some()
    }

    /// PDB: `ClientManager::AcquireClient` (LobbyGate 0x5ec0). Gives the gate key of the client.
    pub(crate) fn acquire_client(&self, cli_key: i64) -> Option<i64> {
        self.cli_map.get(&cli_key).copied()
    }
}

/// A change that the home shard asks for on the owner shard of a client
/// session. The frames of the same message go to the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientEffect {
    /// Send the frames only.
    Send,
    /// PDB: `ClientManager::AddClient`: the session gets its `Client` channel.
    AddClient {
        /// The client key from LobbyD.
        cli_key: i64,
    },
    /// PDB: `GateKeyManager::RemoveGateKey`: the login failed before the client key.
    RemoveGateKey,
    /// PDB: `Client::_state = 1` and `Client::_broadcast = true`: the client is authed.
    StartSession,
    /// PDB: `ClientManager::RemoveClient` and `RemoveGateKey`: the login failed after the client key.
    RemoveClient,
    /// PDB: `LobbyGate::AddJobTimer(gateKey, reason)`.
    AddJobTimer {
        /// PDB: `ClientSessionTimerJob::_timerReason` (1 = kick, 3 = close).
        reason: u8,
    },
    /// Close the session. PDB: a handler that returns `false`.
    Close,
}

/// PDB: `ClientSessionHandler::SwitchCmdLobbyGateToLobbyDaemon` (LobbyGate 0x6f10).
///
/// Gives the LobbyD command for a client command. 0 = no command.
// PARITY: the C++ table has no case for 33 (`CheckCharacterNameReq`) and has `41 => 41`.
// 41 is not a client request. The table is the C++ text (`LobbyGate/Client.cpp:831`), not changed.
pub(crate) fn switch_cmd_lobby_gate_to_lobby_daemon(lobby_gate_cmd: u16) -> u16 {
    match lobby_gate_cmd {
        12 => 23,
        13 => 24,
        17 => 28,
        20 => 31,
        27 => 35,
        30 => 38,
        36 => 44,
        39 => 47,
        41 => 41,
        43 => 51,
        46 => 54,
        49 => 57,
        52 => 60,
        56 => 64,
        59 => 67,
        62 => 70,
        65 => 73,
        68 => 76,
        71 => 79,
        74 => 82,
        77 => 85,
        80 => 88,
        83 => 91,
        86 => 94,
        89 => 97,
        92 => 100,
        95 => 103,
        98 => 106,
        _ => 0,
    }
}

/// PDB: `AuthedLobbyGatePacketHandlerList` (LobbyGate 0x921e0): the entries
/// that go to `HandleLobbyGate_BypassPacket`.
fn is_authed_bypass_cmd(cmd: u16) -> bool {
    matches!(
        cmd,
        12 | 13
            | 17
            | 20
            | 27
            | 30
            | 33
            | 36
            | 39
            | 43
            | 46
            | 49
            | 52
            | 56
            | 59
            | 62
            | 65
            | 68
            | 71
            | 74
            | 77
            | 80
            | 83
            | 86
            | 89
            | 92
            | 95
            | 98
    )
}

impl LobbyGate {
    /// PDB: `GateKeyManager::MakeGateKey` (LobbyGate 0x3ec0), the part on the
    /// owner shard. 0 = the session has a gate key (the C++ insert in `_sgkMap` fails).
    ///
    /// PARITY: the C++ key is `++_tidSeed`. Here bits 62..48 are the shard id,
    /// so that two shards never make the same key. Shard 0 gives the C++ values.
    pub(crate) fn make_gate_key(&mut self, session: SessionId) -> i64 {
        let Some(client) = self.clients.get_mut(session) else {
            return 0;
        };
        if client.gate_key != 0 {
            return 0;
        }
        self.tid_seed += 1;
        let gate_key = (i64::from(self.shard.id.0 & 0x7FFF) << 48) | (self.tid_seed & 0xFFFF_FFFF_FFFF);
        client.gate_key = gate_key;
        gate_key
    }

    /// PDB: `ClientSessionHandler::OnAccept` (LobbyGate 0x6950).
    pub(crate) fn client_session_handler_on_accept(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        ip: u32,
    ) {
        // LIFT: the C++ `LobbyGate::cooldown` closes the client port
        // (`Network::ClosePort(1)`). The contract has no such action, thus the
        // core refuses each new session after the cooldown start.
        if self.cooldown.is_some() {
            cx.close(session, CloseMode::Abort);
            return;
        }
        self.clients.insert(Client::new(session, ip));
    }

    /// PDB: `ClientSessionHandler::OnClose` (LobbyGate 0x69a0).
    ///
    /// Tells the home shard, which sends `LostConnectionNotify` or
    /// `LostAnonymousConnectionNotify` to LobbyD and removes the keys.
    pub(crate) fn client_session_handler_on_close(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId) {
        let Some(client) = self.clients.remove(session) else {
            return;
        };
        if client.timer_reason != 0 {
            cx.out.cancel_timer(TimerToken(
                KIND_CLIENT_SESSION_TIMER_JOB | u64::from(session.slot()),
            ));
        }
        if client.cli_key != 0 {
            tracing::debug!(session = %session, gate_key = client.gate_key, cli_key = client.cli_key,
                "[client session handler], OnClose; authed session");
        } else {
            tracing::debug!(session = %session, gate_key = client.gate_key,
                "[client session handler], OnClose; not authed session");
        }
        if client.gate_key > 0 {
            self.post_home(
                cx,
                HomeMsg::SessionClosed {
                    session,
                    gate_key: client.gate_key,
                },
            );
        }
    }

    /// PDB: `ClientSessionHandler::PacketHandler` (LobbyGate 0x6b70).
    ///
    /// The three C++ lists are one `match` for each state:
    ///
    /// | C++ list | Session state | Commands |
    /// | --- | --- | --- |
    /// | `AnyAuthedLobbyGatePacketHandlerList` | all | 9, 0x6A |
    /// | `AuthedLobbyGatePacketHandlerList` | `Client::_state == 1` | 24, 103, the bypass commands |
    /// | `NotAuthedLobbyGatePacketHandlerList` | all other | 1, 3, 6 |
    pub(crate) fn client_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        // BUG(fixed): 0x6b70: the C++ tests `cmd <= 0x6E` and then reads entry 0x6E of the
        // lists with 110 entries (the last index is 0x6D). Fix: a `match` has no index, a
        // command with no arm is not known. Client sees: same (the session closes).
        match frame.cmd {
            LobbyGatePingReq::CMD => return self.handle_lobby_gate_ping_req(session),
            LobbyGateContentsRuleListReq::CMD => {
                return self.handle_lobby_gate_contents_rule_list_req(cx, session);
            }
            _ => {}
        }
        let client = *self
            .clients
            .get(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        if client.is_authed() {
            return match frame.cmd {
                LobbyGateGetWorldInfoListReq::CMD => {
                    self.handle_lobby_gate_get_world_info_list_req(cx, &client)
                }
                LobbyGateGetPcCafeMileageFeverTimeScheduleListReq::CMD => {
                    self.handle_lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_req(cx, &client)
                }
                cmd if is_authed_bypass_cmd(cmd) => self.handle_lobby_gate_bypass_packet(cx, &client, frame),
                cmd => {
                    tracing::error!(session = %session, cli_key = client.cli_key, cmd, "Unknown packet command");
                    Err(HandlerError::UnknownCommand(cmd))
                }
            };
        }
        match frame.cmd {
            LobbyGateHelloReq::CMD => self.handle_lobby_gate_hello_req(cx, session, frame),
            LobbyGateLoginWithNPTokenReq::CMD => {
                self.handle_lobby_gate_login_with_np_token_req(cx, session, frame)
            }
            LobbyGateLoginWithLobbyTokenReq::CMD => {
                self.handle_lobby_gate_login_with_lobby_token_req(cx, session, frame)
            }
            cmd => {
                tracing::error!(session = %session, cmd, "[N/A], Unknown packet command");
                Err(HandlerError::UnknownCommand(cmd))
            }
        }
    }

    // LIFT: no PDB name. The owner-shard half of the LobbyD handlers
    // (LobbyDPacketHandler.cpp): the C++ changes the `Client` and sends to the
    // session in the LobbyD thread. Here the home shard sends a `ClientEffect`.
    /// Applies a change from the home shard and sends its frames to the client.
    pub(crate) fn apply_client_effect(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        effect: ClientEffect,
        frames: &[u8],
    ) {
        let Some(client) = self.clients.get_mut(session) else {
            // The session closed in the time between. `OnClose` told the home shard.
            tracing::debug!(session = %session, ?effect, "[lobbyd], invalid session");
            return;
        };
        match effect {
            ClientEffect::Send | ClientEffect::AddJobTimer { .. } | ClientEffect::Close => {}
            ClientEffect::AddClient { cli_key } => {
                client.cli_key = cli_key;
                client.state = 0;
            }
            ClientEffect::RemoveGateKey => client.gate_key = 0,
            ClientEffect::StartSession => client.state = CLIENT_STATE_AUTHED,
            ClientEffect::RemoveClient => {
                client.gate_key = 0;
                client.cli_key = 0;
                client.state = 0;
                client.broadcast = false;
            }
        }
        let last_send_time = client.contents_rule_last_send_time;
        if let Err(e) = send_frames(cx.out, session, frames) {
            tracing::error!(session = %session, error = %e, "[lobbyd], client send fail");
            return;
        }
        match effect {
            ClientEffect::StartSession => {
                if let Some(client) = self.clients.get_mut(session) {
                    client.broadcast = true;
                }
                // PDB: `sendContentsRuleReloadNotify` is inlined (LobbyGate 0xe6d0).
                if last_send_time > 0 && last_send_time < self.contents_rule.config_last_reload_time {
                    let notify = LobbyGateContentsRuleReloadNotify {
                        config_reload_count: self.contents_rule.config_reload_count,
                    };
                    if let Err(e) = cx.send(session, &notify) {
                        tracing::error!(session = %session, error = %e, "[lobbyd], client send fail");
                    }
                }
            }
            ClientEffect::AddJobTimer { reason } => self.add_job_timer(cx, session, reason),
            ClientEffect::Close => cx.close(session, CloseMode::Abort),
            _ => {}
        }
    }

    /// PDB: `ClientSessionTimerJob::HandleEvent` (LobbyGate 0x6fa0).
    ///
    /// The close timer of a kicked or closed client fired. The C++ removes the
    /// gate key and the client and closes the session. Here the close gives
    /// `OnClose`, which removes the keys on the home shard.
    // ❓ The C++ removes the keys first, so its `OnClose` can find no gate key and
    // then sends no `LostConnectionNotify`. Here LobbyD gets the notify.
    pub(crate) fn client_session_timer_job_handle_event(&mut self, cx: &mut Cx<'_, Msg, Job>, slot: u32) {
        let Some(client) = self.clients.get_slot(slot).copied() else {
            return;
        };
        if client.timer_reason == 0 {
            return;
        }
        if client.gate_key < 1 {
            tracing::error!(
                key = client.gate_key,
                timer_reason = client.timer_reason,
                "[TimerJob], timer expired, invalid gatekeyManger"
            );
        }
        cx.close(client.session, CloseMode::Abort);
    }

    /// PDB: `ClientManager::DisconnectAll` (LobbyGate 0x7180), for the clients of this shard.
    pub(crate) fn disconnect_all(&mut self, cx: &mut Cx<'_, Msg, Job>) -> usize {
        let mut count = 0;
        for client in self.clients.iter().filter(|c| c.cli_key != 0) {
            tracing::debug!(gate_key = client.gate_key, cli_key = client.cli_key, session = %client.session,
                "[lobbygate], disconnect session");
            cx.out.close(client.session, CloseMode::Abort);
            count += 1;
        }
        count
    }

    /// PDB: `ClientManager::broadcast` (LobbyGate 0x6470), for the clients of this shard.
    // ❓ The C++ encrypts the packet once with `LobbyGate::_broadcastCrypt`. The
    // contract has no send that keeps a ready cipher text, so the host
    // encrypts the frames with the session crypt (see the style doc).
    pub(crate) fn client_manager_broadcast(&mut self, cx: &mut Cx<'_, Msg, Job>, frames: &[u8]) {
        for client in self.clients.iter().filter(|c| c.cli_key != 0 && c.broadcast) {
            if let Err(e) = send_frames(cx.out, client.session, frames) {
                tracing::error!(session = %client.session, error = %e, "[lobbygate], broadcast send fail");
            }
        }
    }
}
