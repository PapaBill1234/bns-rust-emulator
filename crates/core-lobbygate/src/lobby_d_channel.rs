//! `LobbyDChannel.cpp`: the link to LobbyDaemon. Only the home shard has it.

use contract::{CloseMode, Command, Cx, Encode, Frame, SessionId};
use proto::lobby_gate::{
    LobbyGateFailReason, LobbyGateLoginWithLobbyTokenFail, LobbyGateLoginWithNPTokenFail,
};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAnnounceNotify, LobbyLobbyGateBypassPacket, LobbyLobbyGateCloseAnonymousSessionNotify,
    LobbyLobbyGateCloseSessionNotify, LobbyLobbyGateGetCharacterInfoListOk,
    LobbyLobbyGateGetEnterWorldTokenOk, LobbyLobbyGateGetServiceEntryListOk, LobbyLobbyGateHelloFail,
    LobbyLobbyGateHelloOk, LobbyLobbyGateHelloReq, LobbyLobbyGateInitSessionWithLobbyTokenFail,
    LobbyLobbyGateInitSessionWithLobbyTokenOk, LobbyLobbyGateInitSessionWithLobbyTokenReq,
    LobbyLobbyGateInitSessionWithNPTokenFail, LobbyLobbyGateInitSessionWithNPTokenOk,
    LobbyLobbyGateInitSessionWithNPTokenReq, LobbyLobbyGateKickNotify, LobbyLobbyGateListGoodsOk,
    LobbyLobbyGateListLobbyServiceItemInfoOk, LobbyLobbyGateLostAnonymousConnectionNotify,
    LobbyLobbyGateLostConnectionNotify, LobbyLobbyGateStartSessionWithLobbyTokenFail,
    LobbyLobbyGateStartSessionWithLobbyTokenOk, LobbyLobbyGateStartSessionWithNPTokenFail,
    LobbyLobbyGateStartSessionWithNPTokenOk, LobbyLobbyGateTakeGoodsOk,
    LobbyLobbyGateUpdateWorldInfoListNotify,
};
use proto::{FragmentAdd, FragmentPacketConcatenater, Rest};

use crate::client::{ClientEffect, ClientManager, GateKeyManager};
use crate::error::HandlerError;
use crate::lobby_gate_packet_handler::PACKET_VERSION;
use crate::{HomeMsg, Job, LOBBY_D_STATE_ENABLE_SERVICE, LobbyGate, Msg};

/// PDB: `LobbyD` (a `Channel`) with the state of the home shard.
#[derive(Debug, Default)]
pub(crate) struct Home {
    /// PDB: `Channel::_session` of `LobbyD`. `None` = not connected.
    pub(crate) lobby_d_session: Option<SessionId>,
    /// PDB: the `FragmentPacketConcatenater` of the LobbyD session (`TFPP_PumpPacket`).
    pub(crate) concatenater: FragmentPacketConcatenater,
    /// PDB: `LobbyGate::_gatekeyManager`.
    pub(crate) gatekey_manager: GateKeyManager,
    /// PDB: `LobbyGate::_clientManager`.
    pub(crate) client_manager: ClientManager,
}

/// PDB: `LobbyDSessionHandler::isBypassPacket` (LobbyGate 0x9530).
pub(crate) fn is_bypass_packet(cmd: u16) -> bool {
    matches!(
        cmd,
        26 | 27
            | 29
            | 30
            | 32
            | 33
            | 34
            | 37
            | 39
            | 40
            | 42
            | 43
            | 45
            | 46
            | 48
            | 49
            | 50
            | 52
            | 53
            | 55
            | 56
            | 58
            | 59
            | 61
            | 62
            | 63
            | 65
            | 66
            | 69
            | 72
            | 75
            | 77
            | 78
            | 81
            | 83
            | 84
            | 86
            | 87
            | 89
            | 90
            | 92
            | 93
            | 95
            | 96
            | 98
            | 99
            | 101
            | 102
            | 104
            | 105
            | 107
            | 108
            | 109
            | 110
    )
}

/// PDB: `LobbyDSessionHandler::SwitchCmdLobbyDaemonToLobbyGate` (LobbyGate 0x98a0).
///
/// Gives the client command for a LobbyD command. 0 = no command.
// PARITY: the C++ table has no case for 42 and 43 (`CheckCharacterNameOk`, `Fail`), but
// `isBypassPacket` has them. The client then gets command 0. The table is the
// C++ text (`LobbyGate/LobbyDChannel.cpp:247`), not changed.
pub(crate) fn switch_cmd_lobby_daemon_to_lobby_gate(cmd: u16) -> u16 {
    match cmd {
        26 => 15,
        27 => 16,
        29 => 18,
        30 => 19,
        32 => 21,
        33 => 22,
        34 => 23,
        37 => 29,
        39 => 31,
        40 => 32,
        45 => 37,
        46 => 38,
        48 => 40,
        49 => 41,
        50 => 42,
        52 => 44,
        53 => 45,
        55 => 47,
        56 => 48,
        58 => 50,
        59 => 51,
        61 => 53,
        62 => 54,
        63 => 55,
        65 => 57,
        66 => 58,
        69 => 61,
        72 => 64,
        75 => 67,
        77 => 69,
        78 => 70,
        81 => 73,
        83 => 75,
        84 => 76,
        86 => 78,
        87 => 79,
        89 => 81,
        90 => 82,
        92 => 84,
        93 => 85,
        95 => 87,
        96 => 88,
        98 => 90,
        99 => 91,
        101 => 93,
        102 => 94,
        104 => 96,
        105 => 97,
        107 => 99,
        108 => 100,
        109 => 101,
        110 => 102,
        _ => 0,
    }
}

/// PDB: `LobbyLobbyGatePacketLobbyGateSideFragmentHandlerList`: the 9
/// commands that come as fragment packets.
fn is_fragment_cmd(cmd: u16) -> bool {
    matches!(
        cmd,
        LobbyLobbyGateHelloOk::CMD
            | LobbyLobbyGateUpdateWorldInfoListNotify::CMD
            | LobbyLobbyGateStartSessionWithNPTokenOk::CMD
            | LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD
            | LobbyLobbyGateGetCharacterInfoListOk::CMD
            | LobbyLobbyGateListGoodsOk::CMD
            | LobbyLobbyGateTakeGoodsOk::CMD
            | LobbyLobbyGateListLobbyServiceItemInfoOk::CMD
            | LobbyLobbyGateGetServiceEntryListOk::CMD
    )
}

impl LobbyGate {
    /// Gives the home state. Only the home shard has it.
    pub(crate) fn home_mut(&mut self) -> Result<&mut Home, HandlerError> {
        self.home.as_deref_mut().ok_or(HandlerError::LobbyDNotConnected)
    }

    /// Tells if `session` is the LobbyD link.
    pub(crate) fn is_lobby_d_session(&self, session: SessionId) -> bool {
        self.home
            .as_ref()
            .is_some_and(|h| h.lobby_d_session == Some(session))
    }

    /// PDB: `Channel::Send` of `LobbyD`, with the test of each `LobbyD::Send*`
    /// function: the log text `send fail, not connected`.
    pub(crate) fn lobby_d_send<P: Command + Encode + ?Sized>(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        packet: &P,
    ) -> Result<(), HandlerError> {
        let Some(session) = self.home.as_ref().and_then(|h| h.lobby_d_session) else {
            tracing::error!(packet = P::NAME, "[lobbyd], send fail, not connected");
            return Err(HandlerError::LobbyDNotConnected);
        };
        cx.send(session, packet)?;
        Ok(())
    }

    /// The send of PDB `HandleLobbyGate_BypassPacket` (LobbyGate 0x14c90):
    /// C++ format `"hq"` (cmd, cliKey), then the client body.
    pub(crate) fn lobby_d_send_bypass(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        cmd: u16,
        cli_key: i64,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let Some(session) = self.home.as_ref().and_then(|h| h.lobby_d_session) else {
            tracing::error!(cli_key, cmd, "[lobbygate], failed to send, not connected");
            return Err(HandlerError::LobbyDNotConnected);
        };
        let packet = LobbyLobbyGateBypassPacket {
            cli_key: cli_key.cast_unsigned(),
            body: Rest(body),
        };
        cx.out
            .send_with(session, cmd, |w| packet.encode(w))
            .inspect_err(|_| {
                tracing::error!(cli_key, cmd, "[lobbygate], failed to compose packet");
            })?;
        Ok(())
    }

    /// PDB: `LobbyDSessionHandler::OnConnect` (LobbyGate 0x9480) and `LobbyD::hello` (0x9d80).
    pub(crate) fn lobby_d_session_handler_on_connect(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
    ) {
        let Some(home) = self.home.as_deref_mut() else {
            // BUG(fixed): 0x9d80: the C++ `hello` uses the session with no null test. Fix: only the
            // home shard has the link; all other shards close it. Client sees: same.
            cx.close(session, CloseMode::Abort);
            return;
        };
        // LIFT: the C++ has one `LobbyD::_session`. An older session can stay only
        // when the host gives no `Closed` for it; close it.
        if let Some(old) = home.lobby_d_session.replace(session)
            && old != session
        {
            cx.close(old, CloseMode::Abort);
        }
        home.concatenater.clear();
        self.set_lobby_d_state(cx, true, 0);
        let hello = LobbyLobbyGateHelloReq {
            predefined_world_id: self.config.predefined_world_id,
            packet_version: PACKET_VERSION,
            internal_port: self.config.internal_port,
        };
        if self.lobby_d_send(cx, &hello).is_err() {
            tracing::error!("[lobbyd], hello, send fail");
        }
    }

    /// PDB: `LobbyDSessionHandler::OnClose` (LobbyGate 0x94d0): `LobbyD::_state = 0`.
    pub(crate) fn lobby_d_session_handler_on_close(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if let Some(home) = self.home.as_deref_mut() {
            home.lobby_d_session = None;
            home.concatenater.clear();
        }
        tracing::warn!("[lobbyd], OnClose; the service is not available");
        self.set_lobby_d_state(cx, false, 0);
    }

    /// PDB: `LobbyDSessionHandler::PacketHandler` (LobbyGate 0x9660).
    ///
    /// A bypass command goes to the client with no decode. A fragment command
    /// goes to the concatenater first (PDB: `TFPP_PumpPacket`).
    pub(crate) fn lobby_d_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let cmd = frame.cmd;
        if is_bypass_packet(cmd) {
            return self.handle_lobby_lobby_gate_bypass_packet(cx, frame);
        }
        if is_fragment_cmd(cmd) {
            // The concatenater leaves the home state for the time of the
            // handler: the handler needs `self` and the joined packet.
            let mut concatenater = core::mem::take(&mut self.home_mut()?.concatenater);
            let res = match concatenater.add(cmd, frame.body) {
                Ok(FragmentAdd::More) => {
                    self.home_mut()?.concatenater = concatenater;
                    return Ok(());
                }
                Ok(FragmentAdd::Completed(payload)) => self.lobby_d_fragment_handler(cx, cmd, payload),
                Err(_) => Err(HandlerError::Fragment),
            };
            // PDB: `FragmentPacketConcatenater::Clear` after each complete
            // packet and each error (`Packet/FragmentPacket.cpp:307`).
            concatenater.clear();
            if let Some(home) = self.home.as_deref_mut() {
                home.concatenater = concatenater;
            }
            return res;
        }
        match cmd {
            LobbyLobbyGateHelloFail::CMD => self.handle_lobby_lobby_gate_hello_fail(frame),
            LobbyLobbyGateAnnounceNotify::CMD => self.handle_lobby_lobby_gate_announce_notify(cx, frame),
            LobbyLobbyGateInitSessionWithNPTokenOk::CMD => {
                self.handle_lobby_lobby_gate_init_session_with_np_token_ok(cx, frame)
            }
            LobbyLobbyGateInitSessionWithNPTokenFail::CMD => {
                self.handle_lobby_lobby_gate_init_session_with_np_token_fail(cx, frame)
            }
            LobbyLobbyGateStartSessionWithNPTokenFail::CMD => {
                self.handle_lobby_lobby_gate_start_session_with_np_token_fail(cx, frame)
            }
            LobbyLobbyGateInitSessionWithLobbyTokenOk::CMD => {
                self.handle_lobby_lobby_gate_init_session_with_lobby_token_ok(cx, frame)
            }
            LobbyLobbyGateInitSessionWithLobbyTokenFail::CMD => {
                self.handle_lobby_lobby_gate_init_session_with_lobby_token_fail(cx, frame)
            }
            LobbyLobbyGateStartSessionWithLobbyTokenFail::CMD => {
                self.handle_lobby_lobby_gate_start_session_with_lobby_token_fail(cx, frame)
            }
            LobbyLobbyGateCloseAnonymousSessionNotify::CMD => {
                self.handle_lobby_lobby_gate_close_anonymous_session_notify(frame)
            }
            LobbyLobbyGateCloseSessionNotify::CMD => {
                self.handle_lobby_lobby_gate_close_session_notify(cx, frame)
            }
            LobbyLobbyGateKickNotify::CMD => self.handle_lobby_lobby_gate_kick_notify(cx, frame),
            LobbyLobbyGateGetEnterWorldTokenOk::CMD => {
                self.handle_lobby_lobby_gate_get_enter_world_token_ok(cx, frame)
            }
            // BUG(fixed): 0x9660: the C++ reads `_lobbydHandlerList[cmd]` with no test of the index
            // (111 entries). Fix: a `match`; a command with no arm is not known. Client sees: same.
            cmd => {
                tracing::error!(cmd, "[channel], handle fail, no such cmd");
                Err(HandlerError::UnknownCommand(cmd))
            }
        }
    }

    /// The fragment handlers of PDB `LobbyLobbyGatePacketLobbyGateSideFragmentHandlerList`.
    /// `payload` is the joined chunks.
    fn lobby_d_fragment_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        cmd: u16,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        match cmd {
            LobbyLobbyGateHelloOk::CMD => self.handle_lobby_lobby_gate_hello_ok(cx, payload),
            LobbyLobbyGateUpdateWorldInfoListNotify::CMD => {
                self.handle_lobby_lobby_gate_update_world_info_list_notify(cx, payload)
            }
            LobbyLobbyGateStartSessionWithNPTokenOk::CMD => {
                self.handle_lobby_lobby_gate_start_session_with_np_token_ok(cx, payload)
            }
            LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD => {
                self.handle_lobby_lobby_gate_start_session_with_lobby_token_ok(cx, payload)
            }
            LobbyLobbyGateGetCharacterInfoListOk::CMD => {
                self.handle_lobby_lobby_gate_get_character_info_list_ok(cx, payload)
            }
            LobbyLobbyGateListGoodsOk::CMD => self.handle_lobby_lobby_gate_list_goods_ok(cx, payload),
            LobbyLobbyGateTakeGoodsOk::CMD => self.handle_lobby_lobby_gate_take_goods_ok(cx, payload),
            LobbyLobbyGateListLobbyServiceItemInfoOk::CMD => {
                self.handle_lobby_lobby_gate_list_lobby_service_item_info_ok(cx, payload)
            }
            LobbyLobbyGateGetServiceEntryListOk::CMD => {
                self.handle_lobby_lobby_gate_get_service_entry_list_ok(cx, payload)
            }
            cmd => Err(HandlerError::UnknownCommand(cmd)),
        }
    }

    // LIFT: no PDB name. The home half of the client handlers and of
    // `ClientSessionHandler::OnClose`: the C++ calls `LobbyD::Send*` and the
    // managers from the client thread. Here the owner shard sends a `HomeMsg`.
    /// Handles a message of an owner shard on the home shard.
    pub(crate) fn handle_home(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: HomeMsg) {
        let Some(home) = self.home.as_deref_mut() else {
            tracing::error!("[lobbygate], a home message came to a shard that is not the home shard");
            return;
        };
        match msg {
            // PDB: `LobbyD::SendInitSessionWithNPTokenReq` (LobbyGate 0x9f20).
            HomeMsg::InitSessionWithNPTokenReq {
                session,
                gate_key,
                np_token,
                portal_account_id,
                ip,
            } => {
                let req = LobbyLobbyGateInitSessionWithNPTokenReq {
                    gate_key: gate_key.cast_unsigned(),
                    np_token,
                    portal_account_id,
                    ip_address: ip.cast_signed(),
                };
                if !home.gatekey_manager.add_gate_key(gate_key, session)
                    || self.lobby_d_send(cx, &req).is_err()
                {
                    tracing::error!(session = %session, gate_key,
                        "[lobbygate], failed to sendInitSessionWithNPTokenReq, LoginWithNPTokenReq");
                    let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
                    self.send_to_client(
                        cx,
                        session,
                        ClientEffect::Send,
                        &LobbyGateLoginWithNPTokenFail { reason },
                    );
                }
            }
            // PDB: `LobbyD::SendInitSessionWithLobbyTokenReq` (LobbyGate 0xa2b0).
            HomeMsg::InitSessionWithLobbyTokenReq {
                session,
                gate_key,
                cli_key,
                lobby_token,
                ip,
            } => {
                let req = LobbyLobbyGateInitSessionWithLobbyTokenReq {
                    gate_key: gate_key.cast_unsigned(),
                    cli_key: cli_key.cast_unsigned(),
                    lobby_token,
                    ip_address: ip.cast_signed(),
                };
                if !home.gatekey_manager.add_gate_key(gate_key, session)
                    || self.lobby_d_send(cx, &req).is_err()
                {
                    tracing::error!(session = %session, cli_key, gate_key,
                        "[lobbygate], failed to sendInitSessionWithLobbyTokenReq, LoginWithLobbyTokenReq");
                    let reason = LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR;
                    self.send_to_client(
                        cx,
                        session,
                        ClientEffect::Send,
                        &LobbyGateLoginWithLobbyTokenFail { reason },
                    );
                }
            }
            // PDB: the home half of `ClientSessionHandler::OnClose` (LobbyGate 0x69a0).
            HomeMsg::SessionClosed { session, gate_key } => {
                let Some(entry) = home.gatekey_manager.remove_gate_key(gate_key) else {
                    return;
                };
                if entry.cli_key != 0 {
                    home.client_manager.remove_client(entry.cli_key);
                    let notify = LobbyLobbyGateLostConnectionNotify {
                        cli_key: entry.cli_key.cast_unsigned(),
                    };
                    if self.lobby_d_send(cx, &notify).is_err() {
                        tracing::error!(session = %session, gate_key, cli_key = entry.cli_key,
                            "[client session handler], OnClose; sendLostConnectionNotify fail");
                    }
                } else {
                    let notify = LobbyLobbyGateLostAnonymousConnectionNotify {
                        gate_key: gate_key.cast_unsigned(),
                    };
                    if self.lobby_d_send(cx, &notify).is_err() {
                        tracing::error!(session = %session, gate_key,
                            "[client session handler], OnClose; sendLostAnonymousConnectionNotify fail");
                    }
                }
            }
            // PDB: `HandleLobbyGate_BypassPacket` (LobbyGate 0x14c90), for a client of an other shard.
            HomeMsg::Bypass {
                session,
                cmd,
                cli_key,
                body,
            } => {
                if self.lobby_d_send_bypass(cx, cmd, cli_key, &body).is_err() {
                    // The C++ handler returns `false`: the client session closes.
                    self.post_client(cx, session, ClientEffect::Close, &[]);
                } else {
                    tracing::debug!(cmd, cli_key, "[lobbygate], send ok");
                }
            }
        }
    }

    // LIFT: no PDB name. `LobbyD::_state` is one global in the C++. Each shard has a copy.
    /// Sets the LobbyD state on each shard.
    pub(crate) fn set_lobby_d_state(&mut self, cx: &mut Cx<'_, Msg, Job>, connected: bool, state: u8) {
        if state == LOBBY_D_STATE_ENABLE_SERVICE {
            tracing::info!("[lobbyd], enable service");
        }
        self.broadcast(cx, Msg::LobbyDState { connected, state });
    }
}
