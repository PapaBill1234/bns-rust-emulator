//! The handlers for the packets of a LobbyGate. C++ files: `LobbyLobbyGatePacketHandler.cpp`,
//! `LobbyLobbyGatePacketLobbySideHandlerList.cpp` and the dispatch of `LobbyGateChannel.cpp`.
//!
//! A handler has two steps. Step 1 runs on the shard of the gate session: it decodes the packet. Step 2 runs
//! on the shard that owns the cli-session: it does the work and sends the reply.

use contract::service::Frame;
use contract::{Address, Command, Cx, Decode, EncodeError, SessionId};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateFailReason, LobbyLobbyGateGetCharacterInfoListOk, LobbyLobbyGateGetCharacterInfoListReq,
    LobbyLobbyGateGetCharacterInfoOk, LobbyLobbyGateGetCharacterInfoReq, LobbyLobbyGateGetEnterWorldTokenReq,
    LobbyLobbyGateGetServiceEntryListOk, LobbyLobbyGateGetServiceEntryListReq, LobbyLobbyGateHelloFail,
    LobbyLobbyGateHelloOk, LobbyLobbyGateHelloOkPcCafeMileage, LobbyLobbyGateHelloReq,
    LobbyLobbyGateInitSessionWithLobbyTokenReq, LobbyLobbyGateLostConnectionNotify,
    LobbyLobbyGateMainPacketCommand, LobbyLobbyGateStartSessionWithLobbyTokenReq,
};

use crate::cli_session::{ErrCode, LobbyError};
use crate::init_cli_session_wlobby_token_job::InitCliSessionWlobbyTokenJob;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{CliSessionJobKind, shard_of_key};
use crate::lobby_token::Kind;
use crate::logout_job::LogoutJob;
use crate::start_cli_session_wlobby_token_job::StartCliSessionWlobbyTokenJob;
use crate::try_enter_game_world_job::TryEnterGameWorldJob;
use crate::{Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// PDB: the commands of `LobbyLobbyGatePacketLobbySideHandlerList` (LobbyDaemon) that have a handler.
///
/// Command 1 is the hello. Each other command needs a gate that did its hello (`auth`).
const HANDLER_CMDS: [u16; 35] = [
    1, 6, 9, 12, 15, 18, 19, 23, 24, 28, 31, 35, 38, 41, 44, 47, 51, 54, 57, 60, 64, 67, 70, 73, 76, 79, 82,
    85, 88, 91, 94, 97, 100, 103, 106,
];

/// PDB: the `lobbylobbygatepacket-version` that LobbyGate sends in `HelloReq` (`LobbyD::hello`, LobbyGate 0x9d80).
pub const LOBBYLOBBYGATE_PACKET_VERSION: i16 = 58;

/// PDB: `LOBBYLOBBYGATE_CMD_MIN`, the first valid command.
const CMD_MIN: u16 = LobbyLobbyGateMainPacketCommand::LOBBYLOBBYGATE_CMD_MIN.0;
/// PDB: `LOBBYLOBBYGATE_CMD_MAX`, one after the last valid command.
const CMD_MAX: u16 = LobbyLobbyGateMainPacketCommand::LOBBYLOBBYGATE_CMD_MAX.0;

/// PDB: `LobbyLobbyGate_CheckCharacterNameReqCmd`.
const CMD_CHECK_CHARACTER_NAME_REQ: u16 = 41;

/// LIFT: a decoded request of a gate for one cli-session. It goes to the shard that owns the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateRequest {
    /// Command 12.
    InitSessionWithLobbyToken(LobbyLobbyGateInitSessionWithLobbyTokenReq),
    /// Command 15.
    StartSessionWithLobbyToken(LobbyLobbyGateStartSessionWithLobbyTokenReq),
    /// Command 19.
    LostConnection(LobbyLobbyGateLostConnectionNotify),
    /// Command 24.
    GetEnterWorldToken(LobbyLobbyGateGetEnterWorldTokenReq),
    /// Command 35.
    GetCharacterInfoList(LobbyLobbyGateGetCharacterInfoListReq),
    /// Command 38.
    GetCharacterInfo(LobbyLobbyGateGetCharacterInfoReq),
    /// Command 79.
    GetServiceEntryList(LobbyLobbyGateGetServiceEntryListReq),
    /// Command 100.
    ExtendJumpingCharacterCreationQuotaWithAccountInventoryItem(
        proto::lobby_lobby_gate::LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq,
    ),
}

impl GateRequest {
    /// The cli-key of the request. It selects the shard.
    #[must_use]
    pub const fn clikey(&self) -> u64 {
        match self {
            Self::InitSessionWithLobbyToken(p) => p.cli_key,
            Self::StartSessionWithLobbyToken(p) => p.cli_key,
            Self::LostConnection(p) => p.cli_key,
            Self::GetEnterWorldToken(p) => p.cli_key,
            Self::GetCharacterInfoList(p) => p.cli_key,
            Self::GetCharacterInfo(p) => p.cli_key,
            Self::GetServiceEntryList(p) => p.cli_key,
            Self::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItem(p) => p.cli_key,
        }
    }
}

// LIFT: decodes one request. `what` is the start of the C++ "decompose fail" log of the handler.
fn decompose<'a, P: Command + Decode<'a>>(
    frame: Frame<'a>,
    lgate: LobbyGateChannel,
    what: &'static str,
) -> Option<P> {
    match frame.decode::<P>() {
        Ok(p) => Some(p),
        Err(error) => {
            tracing::error!(gate_wid = lgate.wid, name = P::NAME, %error, "[lobby-gate], {what} fail; decompose fail");
            None
        }
    }
}

impl LobbyDaemon {
    /// PDB: `LobbyGateChannelManager::PacketHandler` (LobbyDaemon 0xc11d0). A `false` result closes the
    /// session.
    ///
    /// LIFT: the C++ test "packet size below 2" is in the framing of the host (`Frame::parse`).
    pub(crate) fn packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        if !(CMD_MIN..CMD_MAX).contains(&frame.cmd) {
            tracing::error!(
                cmd = frame.cmd,
                session_id,
                "[lobby-gate], handle packet failed; invalid packet command"
            );
            return false;
        }
        if !HANDLER_CMDS.contains(&frame.cmd) {
            tracing::error!(
                cmd = frame.cmd,
                session_id,
                "[lobby-gate], handle packet failed; handler not exists"
            );
            return false;
        }
        if frame.cmd == LobbyLobbyGateHelloReq::CMD {
            tracing::debug!(cmd = frame.cmd, session_id, "[lobby-gate], handle begin");
            let result = self.handle_lobby_lobby_gate_hello_req(cx, session, frame);
            tracing::debug!(cmd = frame.cmd, session_id, "[lobby-gate], handle end");
            return result;
        }
        // PARITY: a packet from a gate with no hello gives `false` and no log.
        let Some(lgate) = self.lgatechmgr.by_session(session) else {
            return false;
        };
        let req = match frame.cmd {
            LobbyLobbyGateInitSessionWithLobbyTokenReq::CMD => {
                decompose(frame, lgate, "init session with lobby token")
                    .map(GateRequest::InitSessionWithLobbyToken)
            }
            LobbyLobbyGateStartSessionWithLobbyTokenReq::CMD => {
                decompose(frame, lgate, "start session with lobby token")
                    .map(GateRequest::StartSessionWithLobbyToken)
            }
            LobbyLobbyGateLostConnectionNotify::CMD => {
                decompose(frame, lgate, "lost connection notify").map(GateRequest::LostConnection)
            }
            LobbyLobbyGateGetEnterWorldTokenReq::CMD => {
                decompose(frame, lgate, "handle get enter world token").map(GateRequest::GetEnterWorldToken)
            }
            LobbyLobbyGateGetCharacterInfoListReq::CMD => {
                decompose(frame, lgate, "get character list").map(GateRequest::GetCharacterInfoList)
            }
            LobbyLobbyGateGetCharacterInfoReq::CMD => {
                decompose(frame, lgate, "get character info").map(GateRequest::GetCharacterInfo)
            }
            LobbyLobbyGateGetServiceEntryListReq::CMD => {
                decompose(frame, lgate, "handle get service-entry list req")
                    .map(GateRequest::GetServiceEntryList)
            }
            proto::lobby_lobby_gate::LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq::CMD => {
                // PDB: the step 1 of `HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq`
                // (LobbyDaemon 0x8fb00).
                decompose(
                    frame,
                    lgate,
                    "handle extend-jumping-character-creation-quota-with-account-inventory-item req",
                )
                .map(GateRequest::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItem)
            }
            CMD_CHECK_CHARACTER_NAME_REQ => {
                // PDB: `HandleLobbyLobbyGate_CheckCharacterNameReq` (LobbyDaemon 0xc5ae0). This is the full C++.
                tracing::error!("[lobby-gate], check character name req fail; N/A");
                None
            }
            cmd => {
                // LIFT: the C++ handler is not lifted, or it needs a side that is not ported. The gate gets no
                // reply. See the "left" table in the style file.
                tracing::error!(cmd, gate_wid = lgate.wid, "[lobby-gate], handler not ported");
                None
            }
        };
        // PARITY: a handler gives `true` after a decompose failure. The session stays open.
        if let Some(req) = req {
            // LIFT: the cli-key holds the owner shard. A key with a bad shard stays here; the handler then
            // finds no session and sends the usual "no such session" reply.
            let owner = shard_of_key(req.clikey());
            if owner != self.shard.id && owner.0 < self.shard.count {
                cx.post(Address::Shard(owner), Msg::LobbyGate { lgate, req });
            } else {
                self.handle_gate_request(cx, lgate, req);
            }
        }
        true
    }

    /// LIFT: step 2 of a handler. It runs on the shard that owns the cli-session.
    pub(crate) fn handle_gate_request(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        req: GateRequest,
    ) {
        match req {
            GateRequest::InitSessionWithLobbyToken(p) => {
                self.handle_lobby_lobby_gate_init_session_with_lobby_token_req(cx, lgate, p);
            }
            GateRequest::StartSessionWithLobbyToken(p) => {
                self.handle_lobby_lobby_gate_start_session_with_lobby_token_req(cx, lgate, p);
            }
            GateRequest::LostConnection(p) => {
                self.handle_lobby_lobby_gate_lost_connection_notify(cx, lgate, p)
            }
            GateRequest::GetEnterWorldToken(p) => {
                self.handle_lobby_lobby_gate_get_enter_world_token_req(cx, lgate, p);
            }
            GateRequest::GetCharacterInfoList(p) => {
                self.handle_lobby_lobby_gate_get_character_info_list_req(cx, lgate, p);
            }
            GateRequest::GetCharacterInfo(p) => {
                self.handle_lobby_lobby_gate_get_character_info_req(cx, lgate, p)
            }
            GateRequest::GetServiceEntryList(p) => {
                self.handle_lobby_lobby_gate_get_service_entry_list_req(cx, lgate, p);
            }
            GateRequest::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItem(p) => {
                self.handle_lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_req(
                    cx, lgate, p,
                );
            }
        }
    }

    /// PDB: `HandleLobbyLobbyGate_HelloReq` (LobbyDaemon 0xc25c0).
    ///
    /// ❓ The C++ body is not lifted. This function is the smallest hello that agrees with the LobbyGate side
    /// (`LobbyD::hello`, `HandleLobbyLobbyGate_HelloOk`, `HandleLobbyLobbyGate_HelloFail`): it checks the packet
    /// version and the wid, adds the gate, and sends a `HelloOk` with no world. The log texts are not from the
    /// C++.
    fn handle_lobby_lobby_gate_hello_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let p = match frame.decode::<LobbyLobbyGateHelloReq>() {
            Ok(p) => p,
            Err(error) => {
                tracing::error!(session_id = session.raw(), %error, "[lobby-gate], hello fail; decompose fail");
                return false;
            }
        };
        let fail = |cx: &mut Cx<'_, Msg, Job>, reason: LobbyLobbyGateFailReason| {
            tracing::error!(
                gate_wid = p.predefined_world_id,
                reason = reason.0,
                "[lobby-gate], hello fail"
            );
            if let Err(error) = cx.send(session, &LobbyLobbyGateHelloFail { reason }) {
                tracing::error!(%error, "[lobby-gate], send fail");
            }
            // The gate cannot work after a hello failure. The session stays open; the gate closes it.
            true
        };
        if self.lgatechmgr.by_session(session).is_some() {
            return fail(
                cx,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_ALREADY_EXISTS,
            );
        }
        if p.packet_version != LOBBYLOBBYGATE_PACKET_VERSION {
            return fail(
                cx,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_INVALID_PACKET_VERSION,
            );
        }
        let range =
            self.config.reserved_min_lobby_gate_wid_range..=self.config.reserved_max_lobby_gate_wid_range;
        if p.predefined_world_id <= 0 || !range.contains(&p.predefined_world_id) {
            return fail(
                cx,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_NO_SUCH_LOBBY_GATE,
            );
        }
        let channel = LobbyGateChannel {
            session,
            wid: p.predefined_world_id,
        };
        if !self.lgatechmgr.add(channel) {
            return fail(
                cx,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_HELLOFAIL_ALREADY_EXISTS,
            );
        }
        cx.post(Address::AllShards, Msg::LobbyGateUp { channel });
        // LIFT: the world list and the PC cafe mileage data are not ported. The two lists are empty and the
        // three mileage fields are zero. Fragment format `"hiChhsQQiihhiQQQQQQQ;QQqCqqiQiic;"`
        // (`LobbyGate/LobbyDPacketHandler.cpp`, `HandleLobbyLobbyGate_HelloOk`).
        channel.send_fragment(
            cx,
            LobbyLobbyGateHelloOk::CMD,
            LobbyLobbyGateHelloOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateHelloOk {})?;
                fp.start_repeat()?;
                fp.pop_repeat_count()?;
                fp.compose(&LobbyLobbyGateHelloOkPcCafeMileage {
                    enable_pc_cafe_mileage: 0,
                    enable_pc_cafe_mileage_deposit: 0,
                    pc_cafe_mileage_season_expire_time: 0,
                })?;
                fp.start_repeat()?;
                fp.pop_repeat_count()
            },
        );
        tracing::debug!(
            gate_wid = p.predefined_world_id,
            session_id = session.raw(),
            "[lobby-gate], hello ok"
        );
        true
    }

    /// PDB: `HandleLobbyLobbyGate_InitSessionWithLobbyTokenReq` (LobbyDaemon 0xc3890).
    ///
    /// ❓ The C++ body is not lifted. This function uses the pattern of the lifted job handlers
    /// (`HandleLobbyLobbyGate_GetEnterWorldTokenReq`, 0xc48b0): select, initialize, start. It adds the token
    /// check (`LobbyTokenDesk::Verify`), because the job itself does not check the token. The fail reason of a
    /// bad token and the use of `ip_address` are not known. The log texts are not from the C++.
    fn handle_lobby_lobby_gate_init_session_with_lobby_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateInitSessionWithLobbyTokenReq,
    ) {
        let (gate_wid, gate_key, cli_key) = (lgate.wid, p.gate_key, p.cli_key);
        if self.clisessions.select(p.cli_key).is_none() {
            tracing::error!(
                gate_wid,
                gate_key,
                cli_key,
                "[lobby-gate], init session with lobby token fail; no such cli-session"
            );
            lgate.send_init_session_with_lobby_token_fail(
                cx,
                p.gate_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        }
        if !self
            .token_desk
            .verify(Kind::TOKEN_LEAVE_GAME_WORLD, p.lobby_token, p.cli_key, cx.now)
        {
            tracing::error!(
                gate_wid,
                gate_key,
                cli_key,
                "[lobby-gate], init session with lobby token fail; invalid token"
            );
            lgate.send_init_session_with_lobby_token_fail(
                cx,
                p.gate_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER,
            );
            return;
        }
        let Some(job) = InitCliSessionWlobbyTokenJob::initialize(lgate, p.gate_key) else {
            lgate.send_init_session_with_lobby_token_fail(
                cx,
                p.gate_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER,
            );
            return;
        };
        let kind = CliSessionJobKind::InitCliSessionWlobbyToken(job);
        self.start_job(cx, p.cli_key, kind, InitCliSessionWlobbyTokenJob::TASK_INIT);
        tracing::debug!(
            gate_wid,
            gate_key,
            cli_key,
            "[lobby-gate], init session with lobby token req ok"
        );
    }

    /// PDB: `HandleLobbyLobbyGate_StartSessionWithLobbyTokenReq` (LobbyDaemon 0xc3e70).
    ///
    /// ❓ The C++ body is not lifted. This function uses the pattern of the lifted job handlers (0xc48b0).
    /// The session must be at this gate with the anonymous presence that the init step made; if not, the job
    /// refuses the state (5.2 only). The log texts are not from the C++.
    fn handle_lobby_lobby_gate_start_session_with_lobby_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateStartSessionWithLobbyTokenReq,
    ) {
        let (gate_wid, cli_key) = (lgate.wid, p.cli_key);
        let Some(session) = self.clisessions.select(p.cli_key) else {
            tracing::error!(
                gate_wid,
                cli_key,
                "[lobby-gate], start session with lobby token fail; no such cli-session"
            );
            lgate.send_start_session_with_lobby_token_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        };
        // A safety check: only the gate that did the init step can start the session.
        if !session.is_anonymous_at(lgate.wid) {
            tracing::error!(
                gate_wid,
                cli_key,
                "[lobby-gate], start session with lobby token fail; not at this gate"
            );
            lgate.send_start_session_with_lobby_token_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return;
        }
        let kind =
            CliSessionJobKind::StartCliSessionWlobbyToken(StartCliSessionWlobbyTokenJob::initialize(lgate));
        self.start_job(cx, p.cli_key, kind, StartCliSessionWlobbyTokenJob::TASK_INIT);
        tracing::debug!(
            gate_wid,
            cli_key,
            "[lobby-gate], start session with lobby token req ok"
        );
    }

    /// PDB: `HandleLobbyLobbyGate_LostConnectionNotify` (LobbyDaemon 0xc43f0).
    ///
    /// ❓ The C++ body is not lifted. The gate sends this packet when its client is gone, so the function
    /// starts a `LogoutJob` that does not ask the gate to close the client (`close` false). The log texts are
    /// not from the C++.
    fn handle_lobby_lobby_gate_lost_connection_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateLostConnectionNotify,
    ) {
        let (gate_wid, cli_key) = (lgate.wid, p.cli_key);
        let Some(session) = self.clisessions.select(p.cli_key) else {
            tracing::error!(
                gate_wid,
                cli_key,
                "[lobby-gate], lost connection notify fail; no such cli-session"
            );
            return;
        };
        // A safety check: a gate can only log out a session that is at this gate.
        if !session.is_at_gate(lgate.wid) {
            tracing::error!(
                gate_wid,
                cli_key,
                "[lobby-gate], lost connection notify fail; not at this gate"
            );
            return;
        }
        let kind = CliSessionJobKind::Logout(LogoutJob::new(Some(lgate), false));
        self.start_job(cx, p.cli_key, kind, LogoutJob::TASK_INIT);
        tracing::debug!(gate_wid, cli_key, "[lobby-gate], lost connection notify ok");
    }

    /// PDB: `HandleLobbyLobbyGate_GetCharacterInfoListReq` (LobbyDaemon 0xc5360).
    fn handle_lobby_lobby_gate_get_character_info_list_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateGetCharacterInfoListReq,
    ) {
        let (gate_wid, cli_key) = (lgate.wid, p.cli_key);
        let Some(session) = self.clisessions.select(p.cli_key) else {
            tracing::error!(
                gate_wid,
                cli_key,
                "[lobby-gate], get character list fail; no such cli-session"
            );
            lgate.send_get_character_info_list_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        };
        // PDB: `_time64(nullptr)`. C++: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp:161`,
        // `FragmentPacket fp(36, "hiqqhCqohsbqQQi;")`.
        let now = cx.wall.0;
        let fetched = session.fetch_character_info_list().and_then(|characters| {
            let head = LobbyLobbyGateGetCharacterInfoListOk {
                cli_key: p.cli_key,
                now,
                time_zone_bias: self.config.time_zone_bias,
            };
            let sent = lgate.send_fragment(
                cx,
                LobbyLobbyGateGetCharacterInfoListOk::CMD,
                LobbyLobbyGateGetCharacterInfoListOk::NAME,
                |fp| {
                    fp.compose(&head)?;
                    fp.start_repeat()?;
                    for character in characters {
                        let item = character.fetch_character_info(now).ok_or(EncodeError::TooLong)?;
                        fp.compose(&item)?;
                        fp.inc_repeat_count()?;
                    }
                    fp.pop_repeat_count()
                },
            );
            // LIFT: a compose failure is `ERR_SYSTEM`, as in `CliSession::FetchCharacterInfoList` (0x379b0).
            if sent { Ok(()) } else { Err(ErrCode::ERR_SYSTEM) }
        });
        if let Err(err) = fetched {
            tracing::error!(
                error = err.0,
                gate_wid,
                cli_key,
                "[lobby-gate], get character list fail; fetch fail"
            );
            let reason = if err == ErrCode::ERR_INVALID_STATE {
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            } else {
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR
            };
            lgate.send_get_character_info_list_fail(cx, p.cli_key, reason);
            return;
        }
        tracing::debug!(gate_wid, cli_key, "[lobby-gate], get character info list ok");
    }

    /// PDB: `HandleLobbyLobbyGate_GetEnterWorldTokenReq` (LobbyDaemon 0xc48b0).
    ///
    /// The handler starts a `TryEnterGameWorldJob` with job task 13.
    ///
    /// LIFT: the C++ gets the job from `_pool` and calls `Register` and `Execute`. Register cannot fail in Rust.
    fn handle_lobby_lobby_gate_get_enter_world_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateGetEnterWorldTokenReq,
    ) {
        let (gate_wid, cli_key, slotid) = (lgate.wid, p.cli_key, Id128(p.slotid));
        if self.clisessions.select(p.cli_key).is_none() {
            tracing::error!(gate_wid, cli_key, slot_id = ?slotid, "[lobby-gate], handle get enter world token fail; no such cli-session");
            lgate.send_get_enter_world_token_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        }
        let mut job = TryEnterGameWorldJob::new(self.try_enter_seam);
        if !job.initialize(Some(lgate), slotid) {
            tracing::error!(gate_wid, cli_key, slot_id = ?slotid, "[lobby-gate], handle get enter world token fail; initialize job fail");
            lgate.send_get_enter_world_token_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER,
            );
            return;
        }
        let kind = CliSessionJobKind::TryEnterGameWorld(Box::new(job));
        self.start_job(cx, p.cli_key, kind, TryEnterGameWorldJob::TASK_INIT);
        tracing::debug!(gate_wid, cli_key, slot_id = ?slotid, "[lobby-gate], handle get enter world token ok");
    }

    /// PDB: `HandleLobbyLobbyGate_GetCharacterInfoReq` (LobbyDaemon 0xc5630).
    ///
    /// BUG(fixed): 0xc5630: the "fetch fail" path does not release its reference to the cli-session, so the
    /// session object never goes away. Fix: Rust has no reference count here. Client sees: same.
    fn handle_lobby_lobby_gate_get_character_info_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateGetCharacterInfoReq,
    ) {
        let (gate_wid, cli_key, slotid) = (lgate.wid, p.cli_key, Id128(p.slotid));
        let Some(session) = self.clisessions.select(p.cli_key) else {
            tracing::error!(gate_wid, cli_key, slot_id = ?p.slotid, "[lobby-gate], get character info fail; no such cli-session");
            lgate.send_get_character_info_fail(
                cx,
                p.cli_key,
                slotid,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        };
        // PDB: `_time64(nullptr)`. C++: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp:248`.
        let now = cx.wall.0;
        let fetched = session.fetch_character_info(&slotid).and_then(|character| {
            // LIFT: a compose failure is `LOBERR_SYSTEM`, as in `CliSession::FetchCharacterInfo` (0x37af0).
            let c = character
                .fetch_character_info(now)
                .ok_or(LobbyError::LOBERR_SYSTEM)?;
            let packet = LobbyLobbyGateGetCharacterInfoOk {
                cli_key: p.cli_key,
                pcid: c.pcid,
                slotid: c.slotid,
                belonging_world: c.belonging_world,
                name: c.name,
                showcase: c.showcase,
                last_play_end_time: c.last_play_end_time,
                state: c.state,
                jumping_character_state: c.jumping_character_state,
                delete_remain_time: c.delete_remain_time,
            };
            if lgate.send(cx, &packet) {
                Ok(())
            } else {
                Err(LobbyError::LOBERR_SYSTEM)
            }
        });
        if let Err(err) = fetched {
            tracing::error!(error = err.0, gate_wid, cli_key, slot_id = ?p.slotid, "[lobby-gate], get character info fail; fetch fail");
            let reason = match err {
                LobbyError::LOBERR_INVALID_SESSION_STATE => {
                    LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
                }
                LobbyError::LOBERR_NO_SUCH_CHARACTER => {
                    LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER
                }
                _ => LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            };
            lgate.send_get_character_info_fail(cx, p.cli_key, slotid, reason);
            return;
        }
        tracing::debug!(gate_wid, cli_key, slot_id = ?p.slotid, "[lobby-gate], get character info ok");
    }

    /// PDB: `HandleLobbyLobbyGate_GetServiceEntryListReq` (LobbyDaemon 0xc8aa0).
    fn handle_lobby_lobby_gate_get_service_entry_list_req(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateGetServiceEntryListReq,
    ) {
        let cli_key = p.cli_key;
        let Some(session) = self.clisessions.select(p.cli_key) else {
            tracing::error!(
                cli_key,
                "[lobby-gate], handle get service-entry list req fail; no such cli-session"
            );
            lgate.send_get_service_entry_list_fail(
                cx,
                p.cli_key,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
            );
            return;
        };
        let fetched = session.fetch_service_entry_list().and_then(|()| {
            // C++: `LobbyDaemon/LobbyLobbyGatePacketHandler.cpp:364`, `FragmentPacket fp(80, "hiqCqQqohq;")`.
            // LIFT: `LobbyService::Fetch` is not ported, and no ported code adds a service entry. The list is
            // empty.
            let sent = lgate.send_fragment(
                cx,
                LobbyLobbyGateGetServiceEntryListOk::CMD,
                LobbyLobbyGateGetServiceEntryListOk::NAME,
                |fp| {
                    fp.compose(&LobbyLobbyGateGetServiceEntryListOk { cli_key: p.cli_key })?;
                    fp.start_repeat()?;
                    fp.pop_repeat_count()
                },
            );
            if sent {
                Ok(())
            } else {
                Err(LobbyError::LOBERR_SYSTEM)
            }
        });
        if let Err(err) = fetched {
            // PARITY: the C++ text has the typing error "lsit".
            tracing::error!(
                error = err.0,
                cli_key,
                "[lobby-gate], handle get service-entry list req fail; compose lsit fail"
            );
            let reason = if err == LobbyError::LOBERR_INVALID_SESSION_STATE {
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            } else {
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR
            };
            lgate.send_get_service_entry_list_fail(cx, p.cli_key, reason);
            return;
        }
        tracing::debug!(cli_key, "[lobby-gate], handle get service-entry list req ok");
    }
}
