//! `LobbyDPacketHandler.cpp`: the handlers for the packets from LobbyD.
//!
//! All handlers run on the home shard. A handler finds the client session
//! with the client key, makes the client frames and gives them to the owner
//! shard of the session with a [`ClientEffect`].
//!
//! `Err` = the C++ handler returns `false`: the LobbyD link closes.

use std::sync::Arc;

use contract::{Cx, Decode, DecodeError, Frame, Reader, SessionId};
use proto::client::{FailReason, ServerMsg};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAnnounceNotify, LobbyLobbyGateBypassPacket, LobbyLobbyGateCloseAnonymousSessionNotify,
    LobbyLobbyGateCloseSessionNotify, LobbyLobbyGateFailReason, LobbyLobbyGateGetCharacterInfoListOk,
    LobbyLobbyGateGetEnterWorldTokenOk, LobbyLobbyGateGetServiceEntryListOk, LobbyLobbyGateHelloFail,
    LobbyLobbyGateInitSessionWithLobbyTokenFail, LobbyLobbyGateInitSessionWithLobbyTokenOk,
    LobbyLobbyGateInitSessionWithNPTokenFail, LobbyLobbyGateInitSessionWithNPTokenOk,
    LobbyLobbyGateKickNotify, LobbyLobbyGateListGoodsOk, LobbyLobbyGateListLobbyServiceItemInfoOk,
    LobbyLobbyGateStartSessionWithLobbyTokenFail, LobbyLobbyGateStartSessionWithLobbyTokenOk,
    LobbyLobbyGateStartSessionWithLobbyTokenReq, LobbyLobbyGateStartSessionWithNPTokenFail,
    LobbyLobbyGateStartSessionWithNPTokenOk, LobbyLobbyGateStartSessionWithNPTokenReq,
    LobbyLobbyGateTakeGoodsOk,
};

use crate::client::ClientEffect;
use crate::error::HandlerError;
use crate::pc_cafe_mileage_fever_time_schedule_list::pc_cafe_mileage_fever_time_schedule_count;
use crate::world_list_manager::world_info_list_size;
use crate::{Job, LOBBY_D_STATE_ENABLE_SERVICE, LobbyGate, Msg};

/// PDB: the `switch` in `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` (LobbyGate 0xe810).
fn start_session_with_np_token_fail_reason(reason: LobbyLobbyGateFailReason) -> FailReason {
    FailReason(match reason.0 {
        15 => 10,
        16 => 11,
        17 => 12,
        18 => 13,
        other => other,
    })
}

/// PDB: the `switch` in `HandleLobbyLobbyGate_InitSessionWithLobbyTokenFail` (LobbyGate 0xef10).
fn init_session_with_lobby_token_fail_reason(reason: LobbyLobbyGateFailReason) -> FailReason {
    FailReason(match reason.0 {
        19 => 14,
        20 => 15,
        21 => 16,
        other => other,
    })
}

impl LobbyGate {
    /// PDB: `ClientManager::AcquireClient` and `Client::GetSession`: the
    /// session of a client key. Home shard only.
    fn client_session(&self, cli_key: i64) -> Option<SessionId> {
        let home = self.home.as_deref()?;
        let gate_key = home.client_manager.acquire_client(cli_key)?;
        home.gatekey_manager.get_gk_entry(gate_key).map(|e| e.session)
    }

    // LIFT: no PDB name. `Session::Send` to a client from the LobbyD thread.
    /// Sends one message to a client session of any shard, with an effect.
    pub(crate) fn send_to_client(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        effect: ClientEffect,
        msg: &ServerMsg<'_>,
    ) {
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        match self.dialect.encode_with(msg, &mut self.encode_scratch, &mut list) {
            Ok(()) => self.post_client(cx, session, effect, &list),
            Err(e) => {
                tracing::error!(session = %session, packet = msg.name(), error = %e, "[lobbyd], compose fail");
            }
        }
        self.scratch = list;
    }

    // LIFT: no PDB name. The frame of a fragment handler: the client dialect
    // writes the frames of `msg`, then `session` finds the client session, then
    // the frames go to the client with `effect`.
    /// Makes the client frames of a fragment packet and sends them.
    fn encode_to_client(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        effect: ClientEffect,
        msg: &ServerMsg<'_>,
        session: impl FnOnce(&Self) -> Option<SessionId>,
    ) -> Result<(), HandlerError> {
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        let res = self
            .dialect
            .encode_with(msg, &mut self.encode_scratch, &mut list)
            .map_err(HandlerError::from);
        if res.is_ok()
            && let Some(session) = session(self)
        {
            self.post_client(cx, session, effect, &list);
        }
        self.scratch = list;
        res
    }

    // LIFT: no PDB name. One client frame list for the cache of each shard.
    /// Makes the client frames of `msg` in a new buffer.
    fn encode_list(&mut self, msg: &ServerMsg<'_>) -> Result<Arc<[u8]>, HandlerError> {
        let mut list = Vec::new();
        self.dialect
            .encode_with(msg, &mut self.encode_scratch, &mut list)?;
        Ok(list.into())
    }

    // LIFT: no PDB name. The world half of `HandleLobbyLobbyGate_HelloOk` (0xaf20) and
    // of `_UpdateWorldInfoListNotify` (0xb890). PDB: `WorldList::Set` (0x16280).
    /// Reads the world records and makes the client world list. Gives the world
    /// count, the size of the records and the frame list.
    fn world_list_set(&mut self, payload: &[u8]) -> Result<(usize, usize, Arc<[u8]>), HandlerError> {
        let (world_count, end) = world_info_list_size(payload)?;
        let lobby_d = payload.get(..end).unwrap_or_default();
        let list = self.encode_list(&ServerMsg::GetWorldInfoListOk { lobby_d })?;
        Ok((world_count, end, list))
    }

    /// PDB: `HandleLobbyLobbyGate_HelloOk` (LobbyGate 0xaf20).
    ///
    /// Enables the service and keeps the world list and the PC cafe schedule list.
    pub(crate) fn handle_lobby_lobby_gate_hello_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        self.set_lobby_d_state(cx, true, LOBBY_D_STATE_ENABLE_SERVICE);
        // BUG(fixed): 0xaf20: the C++ gives the text "HelloOk, worldCount:%d, ..." as a log
        // argument, so the log has no values. Fix: the log has fields. Client sees: same.
        let (world_count, end, world_list) = self.world_list_set(payload).inspect_err(|e| {
            tracing::error!(error = %e, "[lobbyd], world-info decompose fail, HelloOk");
        })?;
        let rest = payload.get(end..).unwrap_or_default();
        let (schedule_count, schedule_list) = pc_cafe_mileage_fever_time_schedule_count(rest)
            .map_err(HandlerError::from)
            .and_then(|count| {
                let msg = ServerMsg::GetPcCafeMileageFeverTimeScheduleListOk { lobby_d: rest };
                Ok((count, self.encode_list(&msg)?))
            })
            .inspect_err(|e| {
                tracing::error!(error = %e, "[lobbyd], pc-cafe-mileage-fever-time-schedule-info decompose fail, HelloOk");
            })?;
        tracing::debug!(world_count, schedule_count, "[lobbyd], recv ok, HelloOk");
        self.broadcast(cx, Msg::SetWorldList(world_list));
        self.broadcast(cx, Msg::SetPcCafeMileageFeverTimeScheduleList(schedule_list));
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_HelloFail` (LobbyGate 0xb750).
    pub(crate) fn handle_lobby_lobby_gate_hello_fail(
        &mut self,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        // The C++ does not test the decode result.
        let reason = frame
            .decode::<LobbyLobbyGateHelloFail>()
            .map_or(0, |p| p.reason.0);
        tracing::error!(reason, "[lobbyd], hello fail");
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_UpdateWorldInfoListNotify` (LobbyGate 0xb890).
    pub(crate) fn handle_lobby_lobby_gate_update_world_info_list_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        match self.world_list_set(payload) {
            Ok((world_count, _, world_list)) => {
                tracing::debug!(world_count, "[lobbyd], recv ok, UpdateWorldInfoListNotify");
                self.broadcast(cx, Msg::SetWorldList(world_list));
            }
            // The C++ handler returns `true` here: the link stays, the old list stays.
            Err(e) => {
                tracing::error!(error = %e, "[lobbyd], world-info decompose fail, UpdateWorldInfoListNotify")
            }
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_AnnounceNotify` (LobbyGate 0xbce0) and
    /// `ClientManager::BroadcastAnnounceNotify` (0x65d0).
    pub(crate) fn handle_lobby_lobby_gate_announce_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let Ok(notify) = frame.decode::<LobbyLobbyGateAnnounceNotify<'_>>() else {
            tracing::error!("[lobbyd], decompose fail,AnnounceNotify");
            return Ok(());
        };
        tracing::debug!(message = ?notify.message, "[lobbyd], recv ok, AnnounceNotify");
        match self.encode_list(&ServerMsg::AnnounceNotify {
            message: notify.message,
        }) {
            Ok(list) => {
                tracing::debug!("[client session handler], broadcast announce notify ok");
                self.broadcast(cx, Msg::BroadcastAnnounceNotify(list));
            }
            Err(_) => {
                tracing::error!("[client session handler], broadcast announce notify fail; compose fail")
            }
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_InitSessionWithNPTokenOk` (LobbyGate 0xbe90).
    ///
    /// LobbyD made the client key. Adds the client and sends
    /// `LobbyLobbyGate_StartSessionWithNPTokenReqCmd`.
    pub(crate) fn handle_lobby_lobby_gate_init_session_with_np_token_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let ok: LobbyLobbyGateInitSessionWithNPTokenOk = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,InitSessionWithNPTokenOk");
        })?;
        let (gate_key, cli_key) = (ok.gate_key.cast_signed(), ok.cli_key.cast_signed());
        tracing::debug!(gate_key, cli_key, "[lobbyd], recv ok, InitSessionWithNPTokenOk");
        let home = self.home_mut()?;
        let Some(entry) = home.gatekey_manager.get_gk_entry_mut(gate_key) else {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to find gatekeyInitSessionWithNPTokenOk"
            );
            return Ok(());
        };
        let session = entry.session;
        // BUG(fixed): 0xbe90: the C++ sends `LoginWithNPTokenFail` with format "hh" and no reason
        // argument (2 fail paths). Fix: the reason is LOBBYGATE_SYSTEM_ERROR. Client sees: a
        // defined reason, not stack data.
        let fail = ServerMsg::LoginWithNPTokenFail {
            reason: FailReason::LOBBYGATE_SYSTEM_ERROR,
        };
        if !home.client_manager.add_client(gate_key, cli_key) {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to add clien in climgrInitSessionWithNPTokenOk"
            );
            self.send_to_client(cx, session, ClientEffect::Send, &fail);
            return Ok(());
        }
        entry.cli_key = cli_key;
        self.post_client(cx, session, ClientEffect::AddClient { cli_key }, &[]);
        // PDB: `LobbyD::SendStartSessionWithNPTokenReq` (LobbyGate 0xa280).
        // BUG(fixed): 0xa280: the C++ gives the client ip to `SendStartSessionWithNPTokenReq`, but the
        // format "hqoo" does not use it. Fix: the port has no such argument. Client sees: same.
        let req = LobbyLobbyGateStartSessionWithNPTokenReq {
            cli_key: ok.cli_key,
            np_token: ok.np_token,
            portal_account_id: ok.portal_account_id,
        };
        if self.lobby_d_send(cx, &req).is_err() {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to SendStartSessionWithNPTokenReqInitSessionWithNPTokenOk"
            );
            self.send_to_client(cx, session, ClientEffect::Send, &fail);
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_InitSessionWithNPTokenFail` (LobbyGate 0xca10).
    pub(crate) fn handle_lobby_lobby_gate_init_session_with_np_token_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let fail: LobbyLobbyGateInitSessionWithNPTokenFail = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,InitSessionWithNPTokenFail");
        })?;
        let (gate_key, fail_reason) = (fail.gate_key.cast_signed(), fail.reason.0);
        tracing::debug!(
            gate_key,
            fail_reason,
            "[lobbyd], recv ok, InitSessionWithNPTokenFail"
        );
        match self.home_mut()?.gatekey_manager.remove_gate_key(gate_key) {
            Some(entry) => {
                // The C++ writes this text with the error level.
                tracing::error!(
                    gate_key,
                    fail_reason,
                    "[lobbyd], SendLoginWitNPTokenFail, InitSessionWithNPTokenFail"
                );
                let packet = ServerMsg::LoginWithNPTokenFail {
                    reason: FailReason(fail_reason),
                };
                self.send_to_client(cx, entry.session, ClientEffect::RemoveGateKey, &packet);
            }
            None => tracing::error!(
                gate_key,
                fail_reason,
                "[lobbyd], fail to SendLoginWitNPTokenFail, InitSessionWithNPTokenFail"
            ),
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` (LobbyGate 0xcd00).
    ///
    /// The login is complete. Sends `LobbyGate_LoginWithNPTokenOkCmd`: the
    /// LobbyD fields and then the broadcast key (format `K`).
    pub(crate) fn handle_lobby_lobby_gate_start_session_with_np_token_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let head =
            LobbyLobbyGateStartSessionWithNPTokenOk::decode(&mut Reader::new(payload)).inspect_err(|_| {
                tracing::error!("[lobbyd], decompose fail,StartSessionWithNPTokenOk");
            })?;
        let cli_key = head.cli_key.cast_signed();
        tracing::debug!(cli_key, "[lobbyd], recv ok, StartSessionWithNPTokenOk");
        let broadcast_key = Arc::clone(&self.broadcast_key);
        let msg = ServerMsg::LoginWithNPTokenOk {
            lobby_d: payload,
            broadcast_key: &broadcast_key,
        };
        let res = self.encode_to_client(cx, ClientEffect::StartSession, &msg, |this| {
            this.client_session(cli_key)
        });
        // The C++ handler returns `true` after the first fields: the link stays.
        if let Err(e) = res {
            tracing::error!(cli_key, error = %e, "[lobbyd], decompose or compose fail, StartSessionWithNPTokenOk");
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` (LobbyGate 0xe810).
    pub(crate) fn handle_lobby_lobby_gate_start_session_with_np_token_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let fail: LobbyLobbyGateStartSessionWithNPTokenFail = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,StartSessionWithNPTokenFail");
        })?;
        let reason = start_session_with_np_token_fail_reason(fail.reason);
        let cli_key = fail.cli_key.cast_signed();
        if let Some(session) = self.remove_client_of_failed_start(cli_key) {
            tracing::error!(
                cli_key,
                fail_reason = fail.reason.0,
                "[lobbyd], SendLoginWitNPTokenFail, StartSessionWithNPTokenFail"
            );
            let packet = ServerMsg::LoginWithNPTokenFail { reason };
            self.send_to_client(cx, session, ClientEffect::RemoveClient, &packet);
        }
        Ok(())
    }

    // LIFT: no PDB name. The same code is in 0xe810 and 0xffc0: `AcquireClient`,
    // `RemoveClient`, `RemoveGateKey`.
    /// Removes the client and its gate key after a start-session fail.
    fn remove_client_of_failed_start(&mut self, cli_key: i64) -> Option<SessionId> {
        let home = self.home.as_deref_mut()?;
        let gate_key = home.client_manager.acquire_client(cli_key)?;
        home.client_manager.remove_client(cli_key);
        home.gatekey_manager.remove_gate_key(gate_key).map(|e| e.session)
    }

    /// PDB: `HandleLobbyLobbyGate_InitSessionWithLobbyTokenOk` (LobbyGate 0xeb30).
    pub(crate) fn handle_lobby_lobby_gate_init_session_with_lobby_token_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let ok: LobbyLobbyGateInitSessionWithLobbyTokenOk = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,InitSessionWithLobbyTokenOk");
        })?;
        let (gate_key, cli_key) = (ok.gate_key.cast_signed(), ok.cli_key.cast_signed());
        tracing::debug!(
            gate_key,
            cli_key,
            "[lobbyd], recv ok, InitSessionWithLobbyTokenOk"
        );
        if gate_key == 0 || cli_key == 0 {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], invalid parameter, InitSessionWithLobbyTokenOk"
            );
            return Ok(());
        }
        let home = self.home_mut()?;
        let Some(entry) = home.gatekey_manager.get_gk_entry_mut(gate_key) else {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to find gatekeyInitSessionWithLobbyTokenOk"
            );
            return Ok(());
        };
        let session = entry.session;
        // BUG(fixed): 0xeb30: the C++ sends `LoginWithLobbyTokenFail` with format "hh" and no reason
        // argument (2 fail paths). Fix: the reason is LOBBYGATE_SYSTEM_ERROR. Client sees: a
        // defined reason, not stack data.
        let fail = ServerMsg::LoginWithLobbyTokenFail {
            reason: FailReason::LOBBYGATE_SYSTEM_ERROR,
        };
        if !home.client_manager.add_client(gate_key, cli_key) {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to AddClientInitSessionWithLobbyTokenOk"
            );
            self.send_to_client(cx, session, ClientEffect::Send, &fail);
            return Ok(());
        }
        entry.cli_key = cli_key;
        self.post_client(cx, session, ClientEffect::AddClient { cli_key }, &[]);
        // PDB: `LobbyD::SendStartSessionWithLobbyTokenReq` (LobbyGate 0xa920).
        if self
            .lobby_d_send(
                cx,
                &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: ok.cli_key },
            )
            .is_err()
        {
            tracing::error!(
                gate_key,
                cli_key,
                "[lobbyd], failed to SendStartSessionWithLobbyTokenReqInitSessionWithLobbyTokenOk"
            );
            self.send_to_client(cx, session, ClientEffect::Send, &fail);
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_InitSessionWithLobbyTokenFail` (LobbyGate 0xef10).
    pub(crate) fn handle_lobby_lobby_gate_init_session_with_lobby_token_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let fail: LobbyLobbyGateInitSessionWithLobbyTokenFail = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,InitSessionWithLobbyTokenFail");
        })?;
        let (gate_key, fail_reason) = (fail.gate_key.cast_signed(), fail.reason.0);
        tracing::debug!(
            gate_key,
            fail_reason,
            "[lobbyd], recv ok, InitSessionWithLobbyTokenFail"
        );
        if let Some(entry) = self.home_mut()?.gatekey_manager.remove_gate_key(gate_key) {
            tracing::error!(
                gate_key,
                fail_reason,
                "[lobbyd], SendLoginWithLobbyTokenFail, InitSessionWithLobbyTokenFail"
            );
            let packet = ServerMsg::LoginWithLobbyTokenFail {
                reason: init_session_with_lobby_token_fail_reason(fail.reason),
            };
            self.send_to_client(cx, entry.session, ClientEffect::RemoveGateKey, &packet);
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate 0xf230).
    ///
    /// Sends `LobbyGate_LoginWithLobbyTokenOkCmd`: the LobbyD fields (with the
    /// client key) and then the broadcast key (format `K`).
    pub(crate) fn handle_lobby_lobby_gate_start_session_with_lobby_token_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let head = LobbyLobbyGateStartSessionWithLobbyTokenOk::decode(&mut Reader::new(payload))
            .inspect_err(|_| {
                tracing::error!("[lobbyd], decompose fail,StartSessionWithLobbyTokenOk");
            })?;
        let cli_key = head.cli_key.cast_signed();
        tracing::debug!(cli_key, "[lobbyd], recv ok, StartSessionWithLobbyTokenOk");
        let broadcast_key = Arc::clone(&self.broadcast_key);
        let msg = ServerMsg::LoginWithLobbyTokenOk {
            lobby_d: payload,
            broadcast_key: &broadcast_key,
        };
        let res = self.encode_to_client(cx, ClientEffect::StartSession, &msg, |this| {
            this.client_session(cli_key)
        });
        if let Err(e) = res {
            tracing::error!(cli_key, error = %e, "[lobbyd], decompose or compose fail, StartSessionWithLobbyTokenOk");
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_StartSessionWithLobbyTokenFail` (LobbyGate 0xffc0).
    pub(crate) fn handle_lobby_lobby_gate_start_session_with_lobby_token_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let fail: LobbyLobbyGateStartSessionWithLobbyTokenFail = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,StartSessionWithLobbyTokenFail");
        })?;
        let cli_key = fail.cli_key.cast_signed();
        if let Some(session) = self.remove_client_of_failed_start(cli_key) {
            tracing::error!(
                cli_key,
                fail_reason = fail.reason.0,
                "[lobbyd], SendLoginWithLobbyTokenFail, StartSessionWithLobbyTokenFail"
            );
            // The C++ does not change the reason here.
            let packet = ServerMsg::LoginWithLobbyTokenFail {
                reason: FailReason(fail.reason.0),
            };
            self.send_to_client(cx, session, ClientEffect::RemoveClient, &packet);
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_CloseAnonymousSessionNotify` (LobbyGate 0x102b0).
    /// The C++ handler only writes a log.
    pub(crate) fn handle_lobby_lobby_gate_close_anonymous_session_notify(
        &mut self,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let notify: LobbyLobbyGateCloseAnonymousSessionNotify = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,CloseAnonymousSessionNotify");
        })?;
        tracing::debug!(
            gate_key = notify.gate_key.cast_signed(),
            "[lobbyd], recv ok, CloseAnonymousSessionNotify"
        );
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_CloseSessionNotify` (LobbyGate 0x10440).
    pub(crate) fn handle_lobby_lobby_gate_close_session_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let notify: LobbyLobbyGateCloseSessionNotify = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,CloseSessionNotify");
        })?;
        let cli_key = notify.cli_key.cast_signed();
        match self.client_session(cli_key) {
            Some(session) => self.post_client(cx, session, ClientEffect::AddJobTimer { reason: 3 }, &[]),
            None => tracing::error!(cli_key, "[lobbyd], failed to find cliKey, CloseSessionNotify"),
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_KickNotify` (LobbyGate 0x10660).
    pub(crate) fn handle_lobby_lobby_gate_kick_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let notify: LobbyLobbyGateKickNotify = frame.decode().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,KickNotify");
        })?;
        let (cli_key, reason) = (notify.cli_key.cast_signed(), notify.reason);
        match self.client_session(cli_key) {
            Some(session) => {
                let effect = ClientEffect::AddJobTimer { reason: 1 };
                self.send_to_client(cx, session, effect, &ServerMsg::KickNotify { reason });
            }
            None => tracing::error!(cli_key, reason, "[lobbyd], failed to find cliKey, KickNotify"),
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_GetCharacterInfoListOk` (LobbyGate 0x10ab0).
    /// PDB: `Client::SendGetCharacterInfoListOk` (LobbyGate 0x4500).
    ///
    /// LobbyD format `"qqhCqohsbqQQi;"`, client format `"qhCqohsbqQQi;"`.
    pub(crate) fn handle_lobby_lobby_gate_get_character_info_list_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let head = LobbyLobbyGateGetCharacterInfoListOk::decode(&mut Reader::new(payload)).inspect_err(|e| {
            tracing::error!(cli_key = 0, error = %e, "[lobbyd], decompose packet fail, GetCharacterInfoListOk");
        })?;
        let cli_key = head.cli_key.cast_signed();
        let msg = ServerMsg::GetCharacterInfoListOk { lobby_d: payload };
        self.encode_to_client(cx, ClientEffect::Send, &msg, |this| {
            let session = this.client_session(cli_key);
            if session.is_none() {
                // BUG(fixed): 0x10ab0: the C++ returns `false` when the client is not found, so a
                // client that closes at this time closes the LobbyD link for all clients.
                // Fix: write the log and keep the link. Client sees: no LobbyD reconnect.
                tracing::error!(
                    cli_key,
                    "[lobbyd], failed to acquire client, GetCharacterInfoListOk"
                );
            }
            session
        })
        .inspect_err(|e| {
            tracing::error!(cli_key, error = %e, "[lobbyd], decompose packet fail, GetCharacterInfoListOk");
        })
    }

    // LIFT: no PDB name. The frame of the 4 list handlers that return `true` on each error.
    /// Runs a list handler. `cli_key` is the head decode of the LobbyD packet. An
    /// error gives a log and keeps the LobbyD link.
    fn lenient_list(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        name: &'static str,
        cli_key: Result<u64, DecodeError>,
        msg: &ServerMsg<'_>,
    ) -> Result<(), HandlerError> {
        let res = cli_key.map_err(HandlerError::from).and_then(|cli_key| {
            let cli_key = cli_key.cast_signed();
            self.encode_to_client(cx, ClientEffect::Send, msg, |this| {
                let session = this.client_session(cli_key);
                if session.is_none() {
                    tracing::error!(cli_key, packet = name, "[lobbyd], failed to acquire client");
                }
                session
            })
        });
        if let Err(e) = res {
            tracing::error!(packet = name, error = %e, "[lobbyd], decompose packet fail");
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_ListGoodsOk` (LobbyGate 0x11060) and `Client::SendListGoodsOk` (0x4990).
    pub(crate) fn handle_lobby_lobby_gate_list_goods_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let cli_key = LobbyLobbyGateListGoodsOk::decode(&mut Reader::new(payload)).map(|head| head.cli_key);
        let msg = ServerMsg::ListGoodsOk { lobby_d: payload };
        self.lenient_list(cx, "ListGoodsOk", cli_key, &msg)
    }

    /// PDB: `HandleLobbyLobbyGate_TakeGoodsOk` (LobbyGate 0x113e0) and `Client::SendTakeGoodsOk` (0x4b40).
    pub(crate) fn handle_lobby_lobby_gate_take_goods_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let cli_key = LobbyLobbyGateTakeGoodsOk::decode(&mut Reader::new(payload)).map(|head| head.cli_key);
        let msg = ServerMsg::TakeGoodsOk { lobby_d: payload };
        self.lenient_list(cx, "TakeGoodsOk", cli_key, &msg)
    }

    /// PDB: `HandleLobbyLobbyGate_ListLobbyServiceItemInfoOk` (LobbyGate 0x117a0).
    /// PDB: `Client::SendListLobbyServiceItemInfoOk` (LobbyGate 0x5320).
    pub(crate) fn handle_lobby_lobby_gate_list_lobby_service_item_info_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let cli_key = LobbyLobbyGateListLobbyServiceItemInfoOk::decode(&mut Reader::new(payload))
            .map(|head| head.cli_key);
        let msg = ServerMsg::ListLobbyServiceItemInfoOk { lobby_d: payload };
        self.lenient_list(cx, "ListLobbyServiceItemInfoOk", cli_key, &msg)
    }

    /// PDB: `HandleLobbyLobbyGate_GetServiceEntryListOk` (LobbyGate 0x11b60).
    /// PDB: `Client::SendGetServiceEntryListOk` (LobbyGate 0x5760).
    pub(crate) fn handle_lobby_lobby_gate_get_service_entry_list_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let cli_key =
            LobbyLobbyGateGetServiceEntryListOk::decode(&mut Reader::new(payload)).map(|head| head.cli_key);
        let msg = ServerMsg::GetServiceEntryListOk { lobby_d: payload };
        self.lenient_list(cx, "GetServiceEntryListOk", cli_key, &msg)
    }

    /// PDB: `HandleLobbyLobbyGate_GetEnterWorldTokenOk` (LobbyGate 0x11ee0).
    pub(crate) fn handle_lobby_lobby_gate_get_enter_world_token_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let Ok(ok) = frame.decode::<LobbyLobbyGateGetEnterWorldTokenOk>() else {
            tracing::error!("[lobbyd], decompose fail, GetEnterWorldTokenOk");
            return Ok(());
        };
        let (cli_key, world_id) = (ok.cli_key.cast_signed(), ok.world_id);
        match self.client_session(cli_key) {
            Some(session) => {
                tracing::debug!(cli_key, world_id, "[lobbyd], recv ok, GetEnterWorldTokenOk");
                let packet = ServerMsg::GetEnterWorldTokenOk {
                    lobby_token: ok.token,
                };
                self.send_to_client(cx, session, ClientEffect::Send, &packet);
            }
            None => tracing::error!(
                cli_key,
                world_id,
                "[lobbyd], failed to find cliKey, GetEnterWorldTokenOk"
            ),
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_BypassPacket` (LobbyGate 0x121d0).
    ///
    /// The packet is `"hq"` (cmd, cliKey) and then the client body. The client
    /// dialect gives the client command (PDB: `SwitchCmdLobbyDaemonToLobbyGate`,
    /// LobbyGate 0x98a0) and writes the frame.
    pub(crate) fn handle_lobby_lobby_gate_bypass_packet(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let cmd = frame.cmd;
        let Ok(packet) = LobbyLobbyGateBypassPacket::decode(&mut frame.reader()) else {
            tracing::error!(cmd, "[lobbyd], decompose fail");
            return Ok(());
        };
        let cli_key = packet.cli_key.cast_signed();
        let Some(session) = self.client_session(cli_key) else {
            tracing::error!(cmd, cli_key, "[lobbyd], failed to find cliKey");
            return Ok(());
        };
        let msg = ServerMsg::Bypass {
            lobby_d_cmd: cmd,
            body: packet.body.0,
        };
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        match self
            .dialect
            .encode_with(&msg, &mut self.encode_scratch, &mut list)
        {
            Ok(()) => self.post_client(cx, session, ClientEffect::Send, &list),
            Err(_) => tracing::error!(cmd, cli_key, "[lobbyd], failed to compose packet cmd"),
        }
        self.scratch = list;
        Ok(())
    }
}
