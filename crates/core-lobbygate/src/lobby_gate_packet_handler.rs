//! `LobbyGatePacketHandler.cpp`: the handlers of the client packets.

use std::fmt;

use contract::{Action, Cx, Entropy, PacketCrypt, SessionId};
use crypto::handshake::HandshakeServer;
use proto::client::{FailReason, ServerMsg};

use crate::client::Client;
use crate::error::HandlerError;
use crate::{HomeMsg, Job, LOBBY_D_STATE_ENABLE_SERVICE, LobbyGate, Msg};
use proto::fragment::send_frames;

// LIFT: no PDB name. The literal 30000 is in HandleLobbyGate_ContentsRuleListReq (0x142e0).
const CONTENTS_RULE_LIST_INTERVAL_MS: i64 = 30_000;

// LIFT: no PDB name. The literal 58 is in `LobbyD::hello` (LobbyGate 0x9d80): the
// server-to-server version. `HandleLobbyGate_HelloReq` (0x14470) has the same
// literal for the client; that value comes from the client dialect
// (`ClientDialect::packet_version`).
pub(crate) const PACKET_VERSION: i16 = 58;

// LIFT: no PDB name. `4000 - reply.CurHeader->size` in HandleLobbyGate_HelloReq
// (0x14470): 4000 less the size field, the command and the blob size.
const HELLO_OK_MAX_HANDSHAKE_DATA: usize = 3994;

/// The handshake failed. PDB: `Session::SetHandshakeParameter` returns `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("SetHandshakeParameter fail")]
pub struct HandshakeError;

/// The crypts of a good handshake.
// LIFT: no PDB name. The C++ session keeps them in `_handshakeCrypt` and `_sessionCrypt`.
#[derive(Default)]
pub struct HandshakeCrypts {
    /// The crypt of the reply packet (`LobbyGate_HelloOkCmd`). `None` = the wire format stays.
    pub reply_crypt: Option<Box<dyn PacketCrypt>>,
    /// The crypt of all packets after the reply (PDB: `Session::completeHandshake`).
    /// `None` = the wire format stays.
    pub session_crypt: Option<Box<dyn PacketCrypt>>,
}

impl fmt::Debug for HandshakeCrypts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandshakeCrypts")
            .field("reply_crypt", &self.reply_crypt.as_ref().map(|c| c.name()))
            .field("session_crypt", &self.session_crypt.as_ref().map(|c| c.name()))
            .finish()
    }
}

// LIFT: no PDB name. The seam between the core and the crypto of a client
// session. The real type is `crypto::handshake::HandshakeServer`; a test gives a fake.
/// The crypto handshake of a client session.
/// PDB: `Session::SetHandshakeParameter` and `Session::completeHandshake`.
pub trait Handshake: Send + Sync + fmt::Debug {
    /// Reads the handshake data of the client and appends the reply of the
    /// server to `reply`. Gives the crypt of the reply packet and the crypt
    /// of all later packets. The reply must not be longer than `max_reply` bytes.
    fn handshake(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<HandshakeCrypts, HandshakeError>;
}

/// The C++ handshake: `Session::SetHandshakeParameter`
/// (`BloodLib/source/Session.cpp`) with the crypts of `BloodPacketCrypt`.
impl Handshake for HandshakeServer {
    fn handshake(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<HandshakeCrypts, HandshakeError> {
        let accept = self.accept(data, entropy).map_err(|e| {
            tracing::error!(error = %e, "[lobbygate], helloreq, handshake crypt fail");
            HandshakeError
        })?;
        let param = accept.reply_param();
        if param.len() > max_reply {
            return Err(HandshakeError);
        }
        reply.extend_from_slice(param);
        Ok(HandshakeCrypts {
            reply_crypt: Some(accept.reply_crypt),
            session_crypt: Some(accept.session_crypt),
        })
    }
}

impl LobbyGate {
    // LIFT: no PDB name. `Session::Send` of one client packet: the dialect of the
    // session writes the frames, then they go to the session.
    /// Sends one message to a client session of this shard.
    pub(crate) fn send_client_msg(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        msg: &ServerMsg<'_>,
    ) -> Result<(), HandlerError> {
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        let res = self
            .dialect
            .encode_with(msg, &mut self.encode_scratch, &mut list)
            .map_err(HandlerError::from)
            .and_then(|()| send_frames(cx.out, session, &list).map_err(HandlerError::from));
        self.scratch = list;
        res
    }

    /// PDB: `HandleLobbyGate_PingReq` (LobbyGate 0x142a0).
    pub(crate) fn handle_lobby_gate_ping_req(&mut self, session: SessionId) -> Result<(), HandlerError> {
        tracing::debug!(session = %session, "[lobbygate], ping recv ok");
        Ok(())
    }

    /// PDB: `HandleLobbyGate_ContentsRuleListReq` (LobbyGate 0x142e0).
    ///
    /// Sends the cached contents rule list. A client may ask once in 30 s,
    /// except after a config reload or in the first 30 s after start.
    pub(crate) fn handle_lobby_gate_contents_rule_list_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
    ) -> Result<(), HandlerError> {
        let client = self
            .clients
            .get_mut(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        let now = cx.now.as_i64();
        let last_send_time = client.contents_rule_last_send_time;
        if last_send_time <= 0
            || last_send_time <= self.contents_rule.config_last_reload_time
            || now <= CONTENTS_RULE_LIST_INTERVAL_MS
            || now - last_send_time >= CONTENTS_RULE_LIST_INTERVAL_MS
        {
            client.contents_rule_last_send_time = now;
            // BUG(fixed): 0x1438a: the C++ reads a null ListHead when ListPacket is null and
            // stops the daemon. Fix: send nothing. Client sees: no reply (the C++ crashed).
            if let Some(list) = self.contents_rule.list_packet.as_deref() {
                send_frames(cx.out, session, list)?;
                tracing::debug!(session = %session, "[lobbygate], sent LobbyGate_ContentsRuleListOk");
            }
        } else {
            let reason = FailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED;
            self.send_client_msg(cx, session, &ServerMsg::ContentsRuleListFail { reason })?;
            tracing::debug!(session = %session, reason = reason.0, "[lobbygate], sent LobbyGate_ContentsRuleListFail");
        }
        Ok(())
    }

    /// PDB: `HandleLobbyGate_HelloReq` (LobbyGate 0x14470).
    ///
    /// Checks the packet version, runs the crypto handshake and sends
    /// `LobbyGate_HelloOkCmd`. Each error closes the session
    /// (PDB: `Session::FailHandshake`).
    pub(crate) fn handle_lobby_gate_hello_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        packet_version: i16,
        handshake_data: &[u8],
    ) -> Result<(), HandlerError> {
        // The C++ compares with its literal 58; here the dialect of the session gives the value.
        let current = self.dialect.packet_version();
        if packet_version != current {
            tracing::error!(session = %session, version = packet_version, current,
                "[lobbygate], helloreq, Invalid version");
            return Err(HandlerError::InvalidVersion(packet_version));
        }
        if handshake_data.is_empty() {
            tracing::error!(session = %session, "[lobbygate], helloreq, Invalid handshake data");
            return Err(HandlerError::Handshake);
        }
        let mut reply = core::mem::take(&mut self.handshake_reply);
        reply.clear();
        let res = self.hello_ok(cx, session, handshake_data, &mut reply);
        self.handshake_reply = reply;
        res
    }

    // LIFT: no PDB name. The second half of `HandleLobbyGate_HelloReq` (0x14470):
    // the handshake and the reply. `reply` is a buffer of the shard.
    fn hello_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        handshake_data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), HandlerError> {
        let crypts = self
            .handshake
            .handshake(cx.entropy, handshake_data, reply, HELLO_OK_MAX_HANDSHAKE_DATA)
            .ok()
            .filter(|_| reply.len() <= HELLO_OK_MAX_HANDSHAKE_DATA)
            .ok_or_else(|| {
                tracing::error!(session = %session, "[lobbygate], helloreq, SetHandshakeParameter fail");
                HandlerError::Handshake
            })?;
        // PDB: `Session::SetHandshakeParameter` sets `_cryptMode = 2`: the reply
        // packet uses `_handshakeCrypt` with the key of the client.
        if let Some(crypt) = crypts.reply_crypt {
            cx.out.push(Action::SetCrypt { session, crypt });
        }
        self.send_client_msg(
            cx,
            session,
            &ServerMsg::HelloOk {
                handshake_data: reply,
            },
        )?;
        // PDB: `Session::completeHandshake` (the C++ calls it when `_cryptMode == 3`).
        if let Some(crypt) = crypts.session_crypt {
            cx.out.push(Action::SetCrypt { session, crypt });
        }
        Ok(())
    }

    /// PDB: `HandleLobbyGate_LoginWithNPTokenReq` (LobbyGate 0x148e0).
    ///
    /// Makes a gate key and asks LobbyD to open the session
    /// (`LobbyLobbyGate_InitSessionWithNPTokenReqCmd`).
    pub(crate) fn handle_lobby_gate_login_with_np_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        np_game_token: [u8; 16],
        portal_account_id: [u8; 16],
    ) -> Result<(), HandlerError> {
        tracing::debug!(session = %session, "[lobbygate], recv: LoginWithNPTokenReq");
        let gate_key = self.make_gate_key(session);
        if gate_key == 0 {
            tracing::error!(session = %session, "[lobbygate], failed to MakeGateKey, LoginWithNPTokenReq");
            let reason = FailReason::LOBBYGATE_SYSTEM_ERROR;
            self.send_client_msg(cx, session, &ServerMsg::LoginWithNPTokenFail { reason })?;
            return Ok(());
        }
        let ip = self.clients.get(session).map_or(0, |c| c.ip);
        self.post_home(
            cx,
            HomeMsg::InitSessionWithNPTokenReq {
                session,
                gate_key,
                np_token: np_game_token,
                portal_account_id,
                ip,
            },
        );
        Ok(())
    }

    /// PDB: `HandleLobbyGate_LoginWithLobbyTokenReq` (LobbyGate 0x14ae0).
    ///
    /// Makes a gate key and asks LobbyD to open the session again
    /// (`LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd`).
    pub(crate) fn handle_lobby_gate_login_with_lobby_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        cli_key: u64,
        lobby_token: u64,
    ) -> Result<(), HandlerError> {
        let cli_key = cli_key.cast_signed();
        tracing::debug!(session = %session, cli_key, "[lobbygate], recv: LoginWithLobbyTokenReq");
        let gate_key = self.make_gate_key(session);
        if gate_key == 0 {
            tracing::error!(session = %session, cli_key,
                "[lobbygate], failed to MakeGateKey, LoginWithLobbyTokenReq");
            let reason = FailReason::LOBBYGATE_SYSTEM_ERROR;
            self.send_client_msg(cx, session, &ServerMsg::LoginWithLobbyTokenFail { reason })?;
            return Ok(());
        }
        let ip = self.clients.get(session).map_or(0, |c| c.ip);
        self.post_home(
            cx,
            HomeMsg::InitSessionWithLobbyTokenReq {
                session,
                gate_key,
                cli_key,
                lobby_token,
                ip,
            },
        );
        Ok(())
    }

    /// PDB: `HandleLobbyGate_BypassPacket` (LobbyGate 0x14c90).
    ///
    /// Sends the packet of an authed client to LobbyD: the LobbyD command,
    /// the client key, then the client body with no change. The client dialect
    /// gave the LobbyD command (PDB: `SwitchCmdLobbyGateToLobbyDaemon`).
    pub(crate) fn handle_lobby_gate_bypass_packet(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        client: &Client,
        lobby_d_cmd: u16,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        if client.cli_key == 0 {
            tracing::error!("[lobbygate], failed to handle bypasspacket, invalid clikey");
            return Err(HandlerError::InvalidCliKey);
        }
        let cmd = lobby_d_cmd;
        if !self.lobby_d_connected {
            tracing::error!(
                cli_key = client.cli_key,
                cmd,
                "[lobbygate], failed to get lobbyd session"
            );
            return Err(HandlerError::LobbyDNotConnected);
        }
        if self.home.is_some() {
            // The hot path on the home shard: no copy to the heap.
            self.lobby_d_send_bypass(cx, cmd, client.cli_key, body)?;
            tracing::debug!(cmd, cli_key = client.cli_key, "[lobbygate], send ok");
        } else {
            let body = body.into();
            let msg = HomeMsg::Bypass {
                session: client.session,
                cmd,
                cli_key: client.cli_key,
                body,
            };
            self.post_home(cx, msg);
        }
        Ok(())
    }

    /// PDB: `HandleLobbyGate_GetWorldInfoListReq` (LobbyGate 0x14f40).
    ///
    /// Sends the cached world list.
    // PARITY: the fail packet is `LobbyGate_GetWaitInfoFailCmd` in the C++ (0x14fe3), not a
    // world list fail command. The port keeps it.
    pub(crate) fn handle_lobby_gate_get_world_info_list_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        client: &Client,
    ) -> Result<(), HandlerError> {
        if client.cli_key == 0 {
            tracing::error!("[lobbygate], GetWorldInfoListReq, invalid clikey");
            return Err(HandlerError::InvalidCliKey);
        }
        tracing::debug!(cli_key = client.cli_key, "[lobbygate], recv: GetWorldInfoListReq");
        if self.lobby_d_state != LOBBY_D_STATE_ENABLE_SERVICE {
            // BUG(fixed): 0x14fd5: the C++ gives the log format in two arguments, so the client key
            // is not in the log. Fix: one log line. Client sees: same.
            tracing::error!(
                cli_key = client.cli_key,
                "[lobbygate], fail to get world list, service not avaliable, GetWorldInfoListReq"
            );
            let reason = FailReason::LOBBYGATE_SERVICE_NOT_AVAILABLE;
            self.send_client_msg(cx, client.session, &ServerMsg::GetWorldInfoListFail { reason })?;
        } else if let Some(list) = self.world_list_manager.acquire_world_list() {
            send_frames(cx.out, client.session, list)?;
        } else {
            tracing::error!(
                cli_key = client.cli_key,
                "[lobbygate], fail to get world list, GetWorldInfoListReq"
            );
            let reason = FailReason::LOBBYGATE_SYSTEM_ERROR;
            self.send_client_msg(cx, client.session, &ServerMsg::GetWorldInfoListFail { reason })?;
        }
        Ok(())
    }

    /// PDB: `HandleLobbyGate_GetPcCafeMileageFeverTimeScheduleListReq` (LobbyGate 0x150f0).
    ///
    /// Sends the cached PC cafe mileage fever time schedule list.
    pub(crate) fn handle_lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        client: &Client,
    ) -> Result<(), HandlerError> {
        if client.cli_key == 0 {
            tracing::error!("[lobbygate], GetPcCafeMileageFeverTimeScheduleListReq, invalid clikey");
            return Err(HandlerError::InvalidCliKey);
        }
        if self.lobby_d_state != LOBBY_D_STATE_ENABLE_SERVICE {
            tracing::error!(
                cli_key = client.cli_key,
                "[lobbygate], fail to get schedule list, service not avaliable, GetPcCafeMileageFeverTimeScheduleListReq"
            );
            let reason = FailReason::LOBBYGATE_SERVICE_NOT_AVAILABLE;
            let msg = ServerMsg::GetPcCafeMileageFeverTimeScheduleListFail { reason };
            self.send_client_msg(cx, client.session, &msg)?;
        } else if let Some(list) = self
            .pc_cafe_mileage_fever_time_schedule_list_manager
            .acquire_schedule_list()
        {
            send_frames(cx.out, client.session, list)?;
        } else {
            tracing::error!(
                cli_key = client.cli_key,
                "[lobbygate], fail to get schedule list, GetPcCafeMileageFeverTimeScheduleListReq"
            );
            let reason = FailReason::LOBBYGATE_SYSTEM_ERROR;
            let msg = ServerMsg::GetPcCafeMileageFeverTimeScheduleListFail { reason };
            self.send_client_msg(cx, client.session, &msg)?;
        }
        Ok(())
    }
}
