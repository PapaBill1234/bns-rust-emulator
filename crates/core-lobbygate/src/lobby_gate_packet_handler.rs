//! `LobbyGatePacketHandler.cpp`: the handlers of the client packets.

use std::fmt;

use contract::{Action, Cx, Entropy, Frame, PacketCrypt, SessionId};
use crypto::handshake::HandshakeServer;
use proto::lobby_gate::{
    LobbyGateContentsRuleListFail, LobbyGateFailReason, LobbyGateGetPcCafeMileageFeverTimeScheduleListFail,
    LobbyGateGetWaitInfoFail, LobbyGateHelloOk, LobbyGateHelloReq, LobbyGateLoginWithLobbyTokenFail,
    LobbyGateLoginWithLobbyTokenReq, LobbyGateLoginWithNPTokenFail, LobbyGateLoginWithNPTokenReq,
};

use crate::client::{Client, switch_cmd_lobby_gate_to_lobby_daemon};
use crate::error::HandlerError;
use crate::frame_list::send_frames;
use crate::{HomeMsg, Job, LOBBY_D_STATE_ENABLE_SERVICE, LobbyGate, Msg};

// LIFT: no PDB name. The literal 30000 is in HandleLobbyGate_ContentsRuleListReq (0x142e0).
const CONTENTS_RULE_LIST_INTERVAL_MS: i64 = 30_000;

// LIFT: no PDB name. The literal 58 is in HandleLobbyGate_HelloReq (0x14470)
// and in `LobbyD::hello` (0x9d80).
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
    /// server to `reply`. The reply must not be longer than `max_reply` bytes.
    ///
    /// `Some(crypt)` = the session uses `crypt` after the reply
    /// (PDB: `Session::_cryptMode == 3`). `None` = the wire format stays.
    // LIFT: the first form of the seam. It cannot give the crypt of the reply
    // packet. The core calls `handshake`; remove this function when no caller
    // implements it.
    fn set_handshake_parameter(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<Option<Box<dyn PacketCrypt>>, HandshakeError>;

    /// Reads the handshake data of the client and appends the reply of the
    /// server to `reply`. Gives the crypt of the reply packet and the crypt
    /// of all later packets.
    ///
    /// The default calls [`Handshake::set_handshake_parameter`]: the reply
    /// packet keeps the wire format.
    fn handshake(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<HandshakeCrypts, HandshakeError> {
        let session_crypt = self.set_handshake_parameter(entropy, data, reply, max_reply)?;
        Ok(HandshakeCrypts {
            reply_crypt: None,
            session_crypt,
        })
    }
}

/// The C++ handshake: `Session::SetHandshakeParameter`
/// (`BloodLib/source/Session.cpp`) with the crypts of `BloodPacketCrypt`.
impl Handshake for HandshakeServer {
    // The reply packet of this function has the wrong crypt: the caller gets
    // only the session crypt. Use `handshake`.
    fn set_handshake_parameter(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<Option<Box<dyn PacketCrypt>>, HandshakeError> {
        Ok(self.handshake(entropy, data, reply, max_reply)?.session_crypt)
    }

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
            let reason = LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED;
            cx.send(session, &LobbyGateContentsRuleListFail { reason })?;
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
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let req: LobbyGateHelloReq<'_> = frame.decode().inspect_err(|_| {
            tracing::error!(session = %session, "[lobbygate], helloreq, decompose packet fail");
        })?;
        if req.packet_version != PACKET_VERSION {
            tracing::error!(session = %session, version = req.packet_version, current = PACKET_VERSION,
                "[lobbygate], helloreq, Invalid version");
            return Err(HandlerError::InvalidVersion(req.packet_version));
        }
        if req.handshake_data.is_empty() {
            tracing::error!(session = %session, "[lobbygate], helloreq, Invalid handshake data");
            return Err(HandlerError::Handshake);
        }
        self.scratch.clear();
        let crypts = self
            .handshake
            .handshake(
                cx.entropy,
                req.handshake_data,
                &mut self.scratch,
                HELLO_OK_MAX_HANDSHAKE_DATA,
            )
            .ok()
            .filter(|_| self.scratch.len() <= HELLO_OK_MAX_HANDSHAKE_DATA)
            .ok_or_else(|| {
                tracing::error!(session = %session, "[lobbygate], helloreq, SetHandshakeParameter fail");
                HandlerError::Handshake
            })?;
        // PDB: `Session::SetHandshakeParameter` sets `_cryptMode = 2`: the reply
        // packet uses `_handshakeCrypt` with the key of the client.
        if let Some(crypt) = crypts.reply_crypt {
            cx.out.push(Action::SetCrypt { session, crypt });
        }
        cx.send(
            session,
            &LobbyGateHelloOk {
                handshake_data: &self.scratch,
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
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let req: LobbyGateLoginWithNPTokenReq = frame.decode().inspect_err(|_| {
            tracing::error!(session = %session, "[lobbygate], decompose fail, LoginWithNPTokenReq");
        })?;
        tracing::debug!(session = %session, "[lobbygate], recv: LoginWithNPTokenReq");
        let gate_key = self.make_gate_key(session);
        if gate_key == 0 {
            tracing::error!(session = %session, "[lobbygate], failed to MakeGateKey, LoginWithNPTokenReq");
            let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
            cx.send(session, &LobbyGateLoginWithNPTokenFail { reason })?;
            return Ok(());
        }
        let ip = self.clients.get(session).map_or(0, |c| c.ip);
        self.post_home(
            cx,
            HomeMsg::InitSessionWithNPTokenReq {
                session,
                gate_key,
                np_token: req.np_game_token,
                portal_account_id: req.portal_account_id,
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
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let req: LobbyGateLoginWithLobbyTokenReq = frame.decode().inspect_err(|_| {
            tracing::error!(session = %session, "[lobbygate], decompose fail, LoginWithLobbyTokenReq");
        })?;
        let cli_key = req.cli_key.cast_signed();
        tracing::debug!(session = %session, cli_key, "[lobbygate], recv: LoginWithLobbyTokenReq");
        let gate_key = self.make_gate_key(session);
        if gate_key == 0 {
            tracing::error!(session = %session, cli_key,
                "[lobbygate], failed to MakeGateKey, LoginWithLobbyTokenReq");
            let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
            cx.send(session, &LobbyGateLoginWithLobbyTokenFail { reason })?;
            return Ok(());
        }
        let ip = self.clients.get(session).map_or(0, |c| c.ip);
        self.post_home(
            cx,
            HomeMsg::InitSessionWithLobbyTokenReq {
                session,
                gate_key,
                cli_key,
                lobby_token: req.lobby_token,
                ip,
            },
        );
        Ok(())
    }

    /// PDB: `HandleLobbyGate_BypassPacket` (LobbyGate 0x14c90).
    ///
    /// Sends the packet of an authed client to LobbyD: the LobbyD command,
    /// the client key, then the client body with no change.
    pub(crate) fn handle_lobby_gate_bypass_packet(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        client: &Client,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        if client.cli_key == 0 {
            tracing::error!("[lobbygate], failed to handle bypasspacket, invalid clikey");
            return Err(HandlerError::InvalidCliKey);
        }
        let cmd = switch_cmd_lobby_gate_to_lobby_daemon(frame.cmd);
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
            self.lobby_d_send_bypass(cx, cmd, client.cli_key, frame.body)?;
            tracing::debug!(cmd, cli_key = client.cli_key, "[lobbygate], send ok");
        } else {
            let body = frame.body.into();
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
            let reason = LobbyGateFailReason::LOBBYGATE_SERVICE_NOT_AVAILABLE;
            cx.send(client.session, &LobbyGateGetWaitInfoFail { reason })?;
        } else if let Some(list) = self.world_list_manager.acquire_world_list() {
            send_frames(cx.out, client.session, list)?;
        } else {
            tracing::error!(
                cli_key = client.cli_key,
                "[lobbygate], fail to get world list, GetWorldInfoListReq"
            );
            let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
            cx.send(client.session, &LobbyGateGetWaitInfoFail { reason })?;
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
            let reason = LobbyGateFailReason::LOBBYGATE_SERVICE_NOT_AVAILABLE;
            cx.send(
                client.session,
                &LobbyGateGetPcCafeMileageFeverTimeScheduleListFail { reason },
            )?;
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
            let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
            cx.send(
                client.session,
                &LobbyGateGetPcCafeMileageFeverTimeScheduleListFail { reason },
            )?;
        }
        Ok(())
    }
}
