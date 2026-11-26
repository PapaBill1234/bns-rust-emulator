//! `LobbyDPacketHandler.cpp`: the handlers for the packets from LobbyD.
//!
//! All handlers run on the home shard. A handler finds the client session
//! with the client key, makes the client frames and gives them to the owner
//! shard of the session with a [`ClientEffect`].
//!
//! `Err` = the C++ handler returns `false`: the LobbyD link closes.

use contract::{Command, Cx, Encode, Frame, Reader, SessionId};

use crate::client::ClientEffect;
use crate::error::HandlerError;
use crate::fragment_packet::{FragmentPacket, push_frame, push_frame_with};
use crate::lobby_d_channel::switch_cmd_lobby_daemon_to_lobby_gate;
use crate::lobby_gate_predefine::goods;
use crate::packets::{
    LobbyGateAnnounceNotify, LobbyGateFailReason, LobbyGateGetCharacterInfoListOk,
    LobbyGateGetEnterWorldTokenOk, LobbyGateGetServiceEntryListOk, LobbyGateKickNotify, LobbyGateListGoodsOk,
    LobbyGateListLobbyServiceItemInfoOk, LobbyGateLoginWithLobbyTokenFail, LobbyGateLoginWithLobbyTokenOk,
    LobbyGateLoginWithNPTokenFail, LobbyGateLoginWithNPTokenOk, LobbyGateTakeGoodsOk,
    LobbyLobbyGateAnnounceNotify, LobbyLobbyGateCloseAnonymousSessionNotify,
    LobbyLobbyGateCloseSessionNotify, LobbyLobbyGateFailReason, LobbyLobbyGateGetEnterWorldTokenOk,
    LobbyLobbyGateHelloFail, LobbyLobbyGateInitSessionWithLobbyTokenFail,
    LobbyLobbyGateInitSessionWithLobbyTokenOk, LobbyLobbyGateInitSessionWithNPTokenFail,
    LobbyLobbyGateInitSessionWithNPTokenOk, LobbyLobbyGateKickNotify,
    LobbyLobbyGateStartSessionWithLobbyTokenFail, LobbyLobbyGateStartSessionWithLobbyTokenReq,
    LobbyLobbyGateStartSessionWithNPTokenFail, LobbyLobbyGateStartSessionWithNPTokenReq,
};
use crate::pc_cafe_mileage_fever_time_schedule_list::pc_cafe_mileage_fever_time_schedule_list_set;
use crate::world_list_manager::{repeat_count, world_list_set};
use crate::{Job, LOBBY_D_STATE_ENABLE_SERVICE, LobbyGate, Msg};

// LIFT: no PDB name. Record sizes of the C++ formats. The C++ gives the same
// numbers to its reserve calls (`LobbyDFpReserve`, `4000 - size < need`).
/// `"iiiii"`: PDB `GradeLevelInfo`.
const GRADE_LEVEL_INFO_SIZE: usize = 0x14;
/// `"iiQiqq"`: PDB `GradeInfo`.
const GRADE_INFO_SIZE: usize = 0x1D;
/// `"qiq"`: PDB `AccountExpInfo`.
const ACCOUNT_EXP_INFO_SIZE: usize = 0x14;
/// `"qQoih"`: cliKey, createInitialUserName, infoGateToken, infoGatePubAddr, infoGatePubPort.
const START_SESSION_WITH_NP_TOKEN_HEAD_SIZE: usize = 31;
/// `"Qqi"`: teen, closestEndTime, remainJumpingCharacterCreationQuota.
const START_SESSION_WITH_NP_TOKEN_TAIL_SIZE: usize = 0xD;
/// `"qqqiQ"`: PDB `LobbyServiceItem` (ownerPcId, instanceId, labelId, dataId, state).
const LOBBY_SERVICE_ITEM_SIZE: usize = 29;
/// `"qQqohq"`: PDB `ServiceEntry` (serviceId, serviceKind, itemInstanceId, targetSlotId, targetWorldId, hint1).
const SERVICE_ENTRY_SIZE: usize = 43;
/// `wchar_t characterName[33]` in PDB `CharacterInfo`, less the end 0. ❓ Can be 33.
const MAX_CHARACTER_NAME: usize = 32;
/// The size of the `characterData` buffer in `HandleLobbyLobbyGate_GetCharacterInfoListOk` (0x10ab0).
const MAX_CHARACTER_DATA: usize = 1024;

/// Copies a repeat of fixed-size records (`C...;`) from LobbyD to the client packet.
fn copy_repeat(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket<'_>,
    record_size: usize,
) -> Result<usize, HandlerError> {
    fp.start_repeat()?;
    let count = repeat_count(r)?;
    for _ in 0..count {
        fp.put(r.take(record_size)?)?.inc_repeat_count()?;
    }
    fp.pop_repeat_count();
    Ok(count)
}

/// PDB: the `switch` in `HandleLobbyLobbyGate_StartSessionWithNPTokenFail` (LobbyGate 0xe810).
fn start_session_with_np_token_fail_reason(reason: LobbyLobbyGateFailReason) -> LobbyGateFailReason {
    LobbyGateFailReason(match reason.0 {
        15 => 10,
        16 => 11,
        17 => 12,
        18 => 13,
        other => other,
    })
}

/// PDB: the `switch` in `HandleLobbyLobbyGate_InitSessionWithLobbyTokenFail` (LobbyGate 0xef10).
fn init_session_with_lobby_token_fail_reason(reason: LobbyLobbyGateFailReason) -> LobbyGateFailReason {
    LobbyGateFailReason(match reason.0 {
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
    /// Sends one packet to a client session of any shard, with an effect.
    pub(crate) fn send_to_client<P: Command + Encode + ?Sized>(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        effect: ClientEffect,
        packet: &P,
    ) {
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        match push_frame(&mut list, packet) {
            Ok(()) => self.post_client(cx, session, effect, &list),
            Err(e) => {
                tracing::error!(session = %session, packet = P::NAME, error = %e, "[lobbyd], compose fail")
            }
        }
        self.scratch = list;
    }

    // LIFT: no PDB name. The frame of a fragment handler: the scratch buffer goes
    // to `build`, then the frames go to the client with `effect`.
    /// Makes the client frames of a fragment packet and sends them.
    fn fragment_to_client(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        effect: ClientEffect,
        build: impl FnOnce(&Self, &mut Vec<u8>) -> Result<Option<SessionId>, HandlerError>,
    ) -> Result<(), HandlerError> {
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        let res = build(self, &mut list);
        if let Ok(Some(session)) = res {
            self.post_client(cx, session, effect, &list);
        }
        self.scratch = list;
        res.map(|_| ())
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
        let mut r = Reader::new(payload);
        // BUG(fixed): 0xaf20: the C++ gives the text "HelloOk, worldCount:%d, ..." as a log
        // argument, so the log has no values. Fix: the log has fields. Client sees: same.
        let (world_count, world_list) = world_list_set(&mut r).inspect_err(|e| {
            tracing::error!(error = %e, "[lobbyd], world-info decompose fail, HelloOk");
        })?;
        let (schedule_count, schedule_list) = pc_cafe_mileage_fever_time_schedule_list_set(&mut r).inspect_err(|e| {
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
        match world_list_set(&mut Reader::new(payload)) {
            Ok((world_count, world_list)) => {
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
        let mut list = Vec::new();
        match push_frame(
            &mut list,
            &LobbyGateAnnounceNotify {
                message: notify.message,
            },
        ) {
            Ok(()) => {
                tracing::debug!("[client session handler], broadcast announce notify ok");
                self.broadcast(cx, Msg::BroadcastAnnounceNotify(list.into()));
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
        let (gate_key, cli_key) = (ok.gate_key, ok.cli_key);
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
        let fail = LobbyGateLoginWithNPTokenFail {
            reason: LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR,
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
        // BUG(fixed): 0xa280: the C++ gives the client ip to `SendStartSessionWithNPTokenReq`, but the
        // format "hqoo" does not use it. Fix: the port has no such argument. Client sees: same.
        let req = LobbyLobbyGateStartSessionWithNPTokenReq {
            cli_key,
            np_token: ok.np_game_token,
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
        let (gate_key, fail_reason) = (fail.gate_key, fail.fail_reason.0);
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
                let packet = LobbyGateLoginWithNPTokenFail {
                    reason: LobbyGateFailReason(fail_reason),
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
        let mut r = Reader::new(payload);
        let head = r.take(START_SESSION_WITH_NP_TOKEN_HEAD_SIZE).inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,StartSessionWithNPTokenOk");
        })?;
        let cli_key = Reader::new(head).i64()?;
        tracing::debug!(cli_key, "[lobbyd], recv ok, StartSessionWithNPTokenOk");
        let res = self.fragment_to_client(cx, ClientEffect::StartSession, |this, list| {
            let mut fp = FragmentPacket::new::<LobbyGateLoginWithNPTokenOk>(list);
            fp.put(head)?;
            // ❓ The lift has no `IncRepeatCount` call in the 2 loops of this function and of
            // 0xf230. The port writes the counts that LobbyD sent.
            copy_repeat(&mut r, &mut fp, GRADE_LEVEL_INFO_SIZE)?;
            copy_repeat(&mut r, &mut fp, GRADE_INFO_SIZE)?;
            fp.put(r.take(START_SESSION_WITH_NP_TOKEN_TAIL_SIZE)?)?;
            fp.put(r.take(ACCOUNT_EXP_INFO_SIZE)?)?;
            fp.blob(&this.broadcast_key)?;
            fp.finalize()?;
            Ok(this.client_session(cli_key))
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
        let reason = start_session_with_np_token_fail_reason(fail.fail_reason);
        if let Some(session) = self.remove_client_of_failed_start(fail.cli_key) {
            tracing::error!(
                cli_key = fail.cli_key,
                fail_reason = fail.fail_reason.0,
                "[lobbyd], SendLoginWitNPTokenFail, StartSessionWithNPTokenFail"
            );
            let packet = LobbyGateLoginWithNPTokenFail { reason };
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
        let (gate_key, cli_key) = (ok.gate_key, ok.cli_key);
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
        let fail = LobbyGateLoginWithLobbyTokenFail {
            reason: LobbyGateFailReason::LOBBYGATE_SYSTEM_ERROR,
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
        if self
            .lobby_d_send(cx, &LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key })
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
        let (gate_key, fail_reason) = (fail.gate_key, fail.fail_reason.0);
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
            let packet = LobbyGateLoginWithLobbyTokenFail {
                reason: init_session_with_lobby_token_fail_reason(fail.fail_reason),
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
        let mut r = Reader::new(payload);
        let cli_key = r.i64().inspect_err(|_| {
            tracing::error!("[lobbyd], decompose fail,StartSessionWithLobbyTokenOk");
        })?;
        tracing::debug!(cli_key, "[lobbyd], recv ok, StartSessionWithLobbyTokenOk");
        let res = self.fragment_to_client(cx, ClientEffect::StartSession, |this, list| {
            let mut fp = FragmentPacket::new::<LobbyGateLoginWithLobbyTokenOk>(list);
            fp.i64(cli_key)?;
            copy_repeat(&mut r, &mut fp, GRADE_LEVEL_INFO_SIZE)?;
            copy_repeat(&mut r, &mut fp, GRADE_INFO_SIZE)?;
            // remainJumpingCharacterCreationQuota.
            fp.i32(r.i32()?)?;
            fp.put(r.take(ACCOUNT_EXP_INFO_SIZE)?)?;
            fp.blob(&this.broadcast_key)?;
            fp.finalize()?;
            Ok(this.client_session(cli_key))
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
        if let Some(session) = self.remove_client_of_failed_start(fail.cli_key) {
            tracing::error!(
                cli_key = fail.cli_key,
                fail_reason = fail.fail_reason.0,
                "[lobbyd], SendLoginWithLobbyTokenFail, StartSessionWithLobbyTokenFail"
            );
            // The C++ does not change the reason here.
            let packet = LobbyGateLoginWithLobbyTokenFail {
                reason: LobbyGateFailReason(fail.fail_reason.0),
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
            gate_key = notify.gate_key,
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
        let cli_key = notify.cli_key;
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
        let (cli_key, reason) = (notify.cli_key, notify.reason);
        match self.client_session(cli_key) {
            Some(session) => {
                let effect = ClientEffect::AddJobTimer { reason: 1 };
                self.send_to_client(cx, session, effect, &LobbyGateKickNotify { reason });
            }
            None => tracing::error!(cli_key, reason, "[lobbyd], failed to find cliKey, KickNotify"),
        }
        Ok(())
    }

    /// PDB: `HandleLobbyLobbyGate_GetCharacterInfoListOk` (LobbyGate 0x10ab0) and
    /// `Client::SendGetCharacterInfoListOk` (0x4520).
    ///
    /// LobbyD format `"qqhCqohsbqQQi;"`, client format `"qhCqohsbqQQi;"`.
    pub(crate) fn handle_lobby_lobby_gate_get_character_info_list_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        let mut r = Reader::new(payload);
        let mut cli_key = 0;
        self.fragment_to_client(cx, ClientEffect::Send, |this, list| {
            cli_key = r.i64()?;
            let mut fp = FragmentPacket::new::<LobbyGateGetCharacterInfoListOk>(list);
            // now, timeZoneBias.
            fp.i64(r.i64()?)?.i16(r.i16()?)?;
            fp.start_repeat()?;
            for _ in 0..repeat_count(&mut r)? {
                // pcId, slotId, worldId.
                fp.put(r.take(8)?)?.put(r.take(16)?)?.put(r.take(2)?)?;
                fp.wstr(r.wstr_max(MAX_CHARACTER_NAME)?)?;
                fp.blob(r.blob_max(MAX_CHARACTER_DATA)?)?;
                // lastPlayEndDate, state, jumpingCharacterState, deleteRemainTime.
                fp.put(r.take(8)?)?
                    .put(r.take(1)?)?
                    .put(r.take(1)?)?
                    .put(r.take(4)?)?;
                fp.inc_repeat_count()?;
            }
            fp.pop_repeat_count();
            fp.finalize()?;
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
            Ok(session)
        })
        .inspect_err(|e| {
            tracing::error!(cli_key, error = %e, "[lobbyd], decompose packet fail, GetCharacterInfoListOk");
        })
    }

    // LIFT: no PDB name. The frame of the 4 list handlers that return `true` on each error.
    /// Runs a list handler. An error gives a log and keeps the LobbyD link.
    fn lenient_list(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        name: &'static str,
        build: impl FnOnce(&mut Vec<u8>) -> Result<i64, HandlerError>,
    ) -> Result<(), HandlerError> {
        let res = self.fragment_to_client(cx, ClientEffect::Send, |this, list| {
            let cli_key = build(list)?;
            let session = this.client_session(cli_key);
            if session.is_none() {
                tracing::error!(cli_key, packet = name, "[lobbyd], failed to acquire client");
            }
            Ok(session)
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
        self.lenient_list(cx, "ListGoodsOk", |list| {
            let mut r = Reader::new(payload);
            let cli_key = r.i64()?;
            let mut fp = FragmentPacket::new::<LobbyGateListGoodsOk>(list);
            fp.start_repeat()?;
            for _ in 0..repeat_count(&mut r)? {
                goods(&mut r, &mut fp)?;
                fp.inc_repeat_count()?;
            }
            fp.pop_repeat_count();
            fp.finalize()?;
            Ok(cli_key)
        })
    }

    /// PDB: `HandleLobbyLobbyGate_TakeGoodsOk` (LobbyGate 0x113e0) and `Client::SendTakeGoodsOk` (0x4b40).
    pub(crate) fn handle_lobby_lobby_gate_take_goods_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        self.lenient_list(cx, "TakeGoodsOk", |list| {
            let mut r = Reader::new(payload);
            let cli_key = r.i64()?;
            let mut fp = FragmentPacket::new::<LobbyGateTakeGoodsOk>(list);
            // goodsId.
            fp.i64(r.i64()?)?;
            copy_repeat(&mut r, &mut fp, LOBBY_SERVICE_ITEM_SIZE)?;
            fp.finalize()?;
            Ok(cli_key)
        })
    }

    /// PDB: `HandleLobbyLobbyGate_ListLobbyServiceItemInfoOk` (LobbyGate 0x117a0) and
    /// `Client::SendListLobbyServiceItemInfoOk` (0x4d60).
    pub(crate) fn handle_lobby_lobby_gate_list_lobby_service_item_info_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        self.lenient_list(cx, "ListLobbyServiceItemInfoOk", |list| {
            let mut r = Reader::new(payload);
            let cli_key = r.i64()?;
            let mut fp = FragmentPacket::new::<LobbyGateListLobbyServiceItemInfoOk>(list);
            // searchType, searchCount.
            fp.u8(r.u8()?)?.i32(r.i32()?)?;
            copy_repeat(&mut r, &mut fp, LOBBY_SERVICE_ITEM_SIZE)?;
            fp.finalize()?;
            Ok(cli_key)
        })
    }

    /// PDB: `HandleLobbyLobbyGate_GetServiceEntryListOk` (LobbyGate 0x11b60) and
    /// `Client::SendGetServiceEntryListOk` (0x4f90).
    pub(crate) fn handle_lobby_lobby_gate_get_service_entry_list_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> Result<(), HandlerError> {
        self.lenient_list(cx, "GetServiceEntryListOk", |list| {
            let mut r = Reader::new(payload);
            let cli_key = r.i64()?;
            let mut fp = FragmentPacket::new::<LobbyGateGetServiceEntryListOk>(list);
            copy_repeat(&mut r, &mut fp, SERVICE_ENTRY_SIZE)?;
            fp.finalize()?;
            Ok(cli_key)
        })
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
        let (cli_key, world_id) = (ok.cli_key, ok.world_id);
        match self.client_session(cli_key) {
            Some(session) => {
                tracing::debug!(cli_key, world_id, "[lobbyd], recv ok, GetEnterWorldTokenOk");
                let packet = LobbyGateGetEnterWorldTokenOk {
                    lobby_token: ok.lobby_token,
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
    /// gets the body with the client command.
    pub(crate) fn handle_lobby_lobby_gate_bypass_packet(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let cmd = frame.cmd;
        let mut r = frame.reader();
        let Ok(cli_key) = r.i64() else {
            tracing::error!(cmd, "[lobbyd], decompose fail");
            return Ok(());
        };
        let Some(session) = self.client_session(cli_key) else {
            tracing::error!(cmd, cli_key, "[lobbyd], failed to find cliKey");
            return Ok(());
        };
        let body = r.rest();
        let client_cmd = switch_cmd_lobby_daemon_to_lobby_gate(cmd);
        let mut list = core::mem::take(&mut self.scratch);
        list.clear();
        match push_frame_with(&mut list, client_cmd, |w| w.put(body).map(|_| ())) {
            Ok(()) => self.post_client(cx, session, ClientEffect::Send, &list),
            Err(_) => tracing::error!(cmd, cli_key, "[lobbyd], failed to compose packet cmd"),
        }
        self.scratch = list;
        Ok(())
    }
}
