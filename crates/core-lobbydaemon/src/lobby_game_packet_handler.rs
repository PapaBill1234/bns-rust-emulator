//! PDB: the session handler of `GamedChannelManager` (`OnAccept`, `OnClose`, `PacketHandler`) and the
//! `HandleLobbyGame_*` handlers of the gamed hello (LobbyGamePacketHandler.cpp).
//!
//! LIFT: each shard has a copy of the gamed directory and of the `GameWorld::_live` flags. The shard that owns the
//! gamed session runs the handlers. It posts [`Msg::GamedUp`], [`Msg::GamedDown`] and [`Msg::GameWorldOpen`] to
//! the other shards.

use std::net::SocketAddr;

use contract::service::Origin;
use contract::{Address, CloseMode, Command, Cx, Frame, SessionId};
use proto::lobby_game::{
    LobbyGameFailReason, LobbyGameHelloFail, LobbyGameHelloReq, LobbyGameMainPacketCommand,
    LobbyGameServiceOpenNotify, command_name,
};

use crate::bl_daemon_info::{BLDaemonId, bl_daemon_kind};
use crate::gamed_channel::{GamedChannel, GamedChannelManager};
use crate::info_gate_channel::peer_ipv4;
use crate::{Job, LobbyDaemon, Msg};

/// PDB: the literal 83 in `HandleLobbyGame_HelloReq` (LobbyDaemon 0x88260). The packet version of the gamed link.
pub const LOBBYGAME_PACKET_VERSION: i16 = 83;

/// PDB: `RandomStoreInitializationSchedule`. The hello ok to a gamed sends it.
///
/// LIFT: `LobbyDaemon::initialize` (0x9b300), which reads it from the database, is not ported. The values stay 0.
/// // ❓ The values stay 0 until the reader is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomStoreInitializationSchedule {
    /// PDB: `scheduleNumber`.
    pub schedule_number: i64,
    /// PDB: `slotCountInitScheduleNumber`.
    pub slot_count_init_schedule_number: i64,
    /// PDB: `premiumDrawCountInitScheduleNumber`.
    pub premium_draw_count_init_schedule_number: i64,
}

/// LIFT: the commands that have a handler in `LobbyGamePacketLobbySideHandlerList`. The C++ lift has the table as a
/// null placeholder (ld-18). This list has the 53 `HandleLobbyGame_*` names of the PDB. // ❓ The `auth` and
/// `fragment` flags of the table are not known. The port gives `auth` to each command except the hello and the
/// service open notify (their handlers take a `Session`, not a `SharedChannel`), and `fragment` to none.
const HANDLER_NAMES: [&str; 53] = [
    "HelloReq",
    "ServiceOpenNotify",
    "NPPresenceKickReq",
    "EnterWorldReq",
    "LeaveWorldReq",
    "UpdateBotScoreNotify",
    "LogoutNotify",
    "KickOk",
    "KickFail",
    "CreateCharacterOk",
    "CreateCharacterFail",
    "DeleteCharacterOk",
    "DeleteCharacterFail",
    "RestoreCharacterOk",
    "RestoreCharacterFail",
    "StartChargeReq",
    "StopChargeReq",
    "AbandonChargeNotify",
    "UpdateCharacterDataReq",
    "UpdateAccountDataReq",
    "TryRegisterGuildReq",
    "FinishRegisterGuildNotify",
    "CancelRegisterGuildNotify",
    "TryRenameGuildReq",
    "FinishRenameGuildNotify",
    "CancelRenameGuildNotify",
    "DeleteGuildNotify",
    "ChangeCharacterAppearanceOk",
    "ChangeCharacterAppearanceFail",
    "ChangeCharacterSexOk",
    "ChangeCharacterSexFail",
    "ChangeCharacterRaceOk",
    "ChangeCharacterRaceFail",
    "RenameCharacterOk",
    "RenameCharacterFail",
    "ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq",
    "UpgradeJumpingCharacterStateWithCreationQuotaReq",
    "UpdateJumpingCharacterStateReq",
    "SetAppDataNotify",
    "FriendMessageNotify",
    "SecondPasswordGetStatusReq",
    "SecondPasswordIsVerifiedReq",
    "AuctionEscrowOk",
    "AuctionEscrowFail",
    "AuctionBidReq",
    "GetGradeListReq",
    "ActivateGradeReq",
    "DepositGameMileageReq",
    "BoastEventInWorldNotify",
    "TakeAccountTimeBasedPlayRewardReq",
    "UpdateAccountExpReq",
    "UpdateAccountContentQuotaReq",
    "UpdateAccountRecycleTimeReq",
];

/// LIFT: true if the command has a handler in the table. See [`HANDLER_NAMES`].
/// LIFT: the ported handlers that are not in `lobby_game_job_handler`. No PDB name.
fn other_handler(cmd: u16) -> Option<crate::lobby_game_job_handler::Handler> {
    use LobbyGameMainPacketCommand as C;
    let h: crate::lobby_game_job_handler::Handler = match LobbyGameMainPacketCommand(cmd) {
        C::LOBBY_GAME_UPDATE_BOT_SCORE_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_update_bot_score_notify,
        C::LOBBY_GAME_START_CHARGE_REQ_CMD => LobbyDaemon::handle_lobby_game_start_charge_req,
        C::LOBBY_GAME_STOP_CHARGE_REQ_CMD => LobbyDaemon::handle_lobby_game_stop_charge_req,
        C::LOBBY_GAME_ABANDON_CHARGE_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_abandon_charge_notify,
        C::LOBBY_GAME_FINISH_REGISTER_GUILD_NOTIFY_CMD => {
            LobbyDaemon::handle_lobby_game_finish_register_guild_notify
        }
        C::LOBBY_GAME_CANCEL_REGISTER_GUILD_NOTIFY_CMD => {
            LobbyDaemon::handle_lobby_game_cancel_register_guild_notify
        }
        C::LOBBY_GAME_FINISH_RENAME_GUILD_NOTIFY_CMD => {
            LobbyDaemon::handle_lobby_game_finish_rename_guild_notify
        }
        C::LOBBY_GAME_CANCEL_RENAME_GUILD_NOTIFY_CMD => {
            LobbyDaemon::handle_lobby_game_cancel_rename_guild_notify
        }
        C::LOBBY_GAME_DELETE_GUILD_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_delete_guild_notify,
        C::LOBBY_GAME_ENTER_WORLD_REQ_CMD => LobbyDaemon::handle_lobby_game_enter_world_req,
        C::LOBBY_GAME_LEAVE_WORLD_REQ_CMD => LobbyDaemon::handle_lobby_game_leave_world_req,
        C::LOBBY_GAME_LOGOUT_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_logout_notify,
        C::LOBBY_GAME_TRY_REGISTER_GUILD_REQ_CMD => LobbyDaemon::handle_lobby_game_try_register_guild_req,
        C::LOBBY_GAME_TRY_RENAME_GUILD_REQ_CMD => LobbyDaemon::handle_lobby_game_try_rename_guild_req,
        C::LOBBY_GAME_UPDATE_CHARACTER_DATA_REQ_CMD => {
            LobbyDaemon::handle_lobby_game_update_character_data_req
        }
        C::LOBBY_GAME_NP_PRESENCE_KICK_REQ_CMD => LobbyDaemon::handle_lobby_game_np_presence_kick_req,
        C::LOBBY_GAME_UPGRADE_JUMPING_CHARACTER_STATE_WITH_CREATION_QUOTA_REQ_CMD => {
            LobbyDaemon::handle_lobby_game_upgrade_jumping_character_state_with_creation_quota_req
        }
        C::LOBBY_GAME_UPDATE_JUMPING_CHARACTER_STATE_REQ_CMD => {
            LobbyDaemon::handle_lobby_game_update_jumping_character_state_req
        }
        C::LOBBY_GAME_SET_APP_DATA_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_set_app_data_notify,
        C::LOBBY_GAME_FRIEND_MESSAGE_NOTIFY_CMD => LobbyDaemon::handle_lobby_game_friend_message_notify,
        C::LOBBY_GAME_UPDATE_ACCOUNT_DATA_REQ_CMD => LobbyDaemon::handle_lobby_game_update_account_data_req,
        _ => return None,
    };
    Some(h)
}

fn has_handler(cmd: u16) -> bool {
    command_name(cmd)
        .and_then(|n| n.strip_prefix("LobbyGame_"))
        .and_then(|n| n.strip_suffix("Cmd"))
        .is_some_and(|n| HANDLER_NAMES.contains(&n))
}

impl LobbyDaemon {
    /// LIFT: the gamed part of `LobbyDaemon::initNetwork` (LobbyDaemon 0x9d520). Returns false on a fail; then the
    /// daemon stops at the start.
    pub(crate) fn setup_gamed(&mut self) -> bool {
        let mut mgr = GamedChannelManager::new();
        if !mgr.initialize(
            self.config.reserved_min_game_world_wid_range,
            self.config.reserved_max_game_world_wid_range,
        ) {
            tracing::error!("[lobby], setup gamed port fail; init gamed channel manager fail");
            return false;
        }
        self.gamedchmgr = mgr;
        true
    }

    /// LIFT: true if the session came in on the gamed listener of this shard.
    pub(crate) fn is_gamed_session(&self, session: SessionId) -> bool {
        self.gamed_peers.iter().any(|(s, _)| *s == session)
    }

    /// PDB: `GamedChannelManager::OnAccept` (LobbyDaemon 0x80680).
    pub(crate) fn gamed_on_accept(&mut self, session: SessionId, peer: SocketAddr) {
        tracing::debug!(
            session_id = session.raw(),
            ip_address = %peer.ip(),
            port = peer.port(),
            "[gamed], accept session"
        );
        self.gamed_peers.push((session, peer));
    }

    /// PDB: `GamedChannelManager::OnClose` (LobbyDaemon 0x80790). Returns false if the session is not a gamed
    /// session.
    pub(crate) fn gamed_on_close(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId) -> bool {
        let Some(at) = self.gamed_peers.iter().position(|(s, _)| *s == session) else {
            return false;
        };
        self.gamed_peers.swap_remove(at);
        if let Some(channel) = self.gamedchmgr.by_session(session) {
            tracing::error!(wid = channel.wid, "[gamed], gamed channel closed");
            self.gamedchmgr.remove(channel.wid);
            if channel.wid != 0 {
                self.gamed_world_down(channel.wid);
            }
            cx.post(
                Address::AllShards,
                Msg::GamedDown {
                    wid: channel.wid,
                    session,
                },
            );
        }
        tracing::error!(session_id = session.raw(), "[gamed], session closed");
        true
    }

    /// LIFT: the world part of `GamedChannelManager::OnClose` (0x80790).
    fn gamed_world_down(&mut self, wid: i16) {
        if let Some(world) = self.game_world_registry.get_mut(wid) {
            world.live = false;
        }
        // ❓ `CliSessionManager::OnCloseGamedChannel` (0x3cdd0) is a lift stub. The port has no call.
    }

    /// LIFT: keeps the gamed directories of the shards the same. No PDB name. The rule is the rule of the lobby
    /// gates: the session with the smaller raw id stays.
    pub(crate) fn on_gamed_up(&mut self, cx: &mut Cx<'_, Msg, Job>, from: Origin, channel: GamedChannel) {
        if from == Origin::Shard(self.shard.id) {
            return;
        }
        let mine = self.gamedchmgr.iter().find(|c| c.wid == channel.wid).copied();
        if let Some(mine) = mine {
            if mine.session == channel.session || mine.session.raw() < channel.session.raw() {
                return;
            }
            self.gamedchmgr.remove(mine.wid);
            if mine.session.shard() == self.shard.id {
                tracing::error!(wid = mine.wid, "[gamed], hello conflict; close the later gamed");
                cx.close(mine.session, CloseMode::Graceful);
            }
        }
        self.gamedchmgr.add(channel);
    }

    /// LIFT: the [`Msg::GamedDown`] of another shard.
    pub(crate) fn on_gamed_down(&mut self, from: Origin, wid: i16, session: SessionId) {
        if from == Origin::Shard(self.shard.id) {
            return;
        }
        if self
            .gamedchmgr
            .iter()
            .any(|c| c.wid == wid && c.session == session)
        {
            self.gamedchmgr.remove(wid);
            self.gamed_world_down(wid);
        }
    }

    /// LIFT: the [`Msg::GameWorldOpen`] of another shard: the `_live = true` of
    /// `HandleLobbyGame_ServiceOpenNotify` (0x88cd0).
    pub(crate) fn on_game_world_open(&mut self, from: Origin, wid: i16) {
        if from == Origin::Shard(self.shard.id) {
            return;
        }
        if let Some(world) = self.game_world_registry.get_mut(wid) {
            world.live = true;
        }
    }

    /// PDB: `GamedChannelManager::PacketHandler` (LobbyDaemon 0x80980). A `false` result closes the session.
    ///
    /// LIFT: the C++ test "packet size below 2" is in the framing of the host (`Frame::parse`).
    pub(crate) fn gamed_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        let cmd = frame.cmd;
        if cmd.wrapping_sub(1) > 0x72 {
            tracing::error!(
                cmd,
                session_id,
                "[gamed], handle packet failed; invalid packet command"
            );
            return false;
        }
        if !has_handler(cmd) {
            tracing::error!(
                cmd,
                session_id,
                "[gamed], handle packet failed; handler not exists"
            );
            return false;
        }
        if cmd == LobbyGameHelloReq::CMD || cmd == LobbyGameServiceOpenNotify::CMD {
            tracing::debug!(cmd, session_id, "[gamed], handle begin");
            let result = if cmd == LobbyGameHelloReq::CMD {
                self.handle_lobby_game_hello_req(cx, session, frame)
            } else {
                self.handle_lobby_game_service_open_notify(cx, session, frame)
            };
            tracing::debug!(cmd, session_id, "[gamed], handle end");
            return result;
        }
        let Some(channel) = self.gamedchmgr.by_session(session) else {
            tracing::error!("== CRASH == [gamed], handle packet fail; unknown handler type");
            return false;
        };
        tracing::debug!(cmd, channel_id = channel.wid, "[gamed], handle begin");
        if let Some(handler) = crate::lobby_game_job_handler::job_handler(cmd).or_else(|| other_handler(cmd))
        {
            // The C++ result of an auth handler is always true.
            let _ = handler(self, cx, channel, frame.body);
            tracing::debug!(cmd, channel_id = channel.wid, "[gamed], handle end");
            return true;
        }
        // ❓ The other `HandleLobbyGame_*` handlers are not ported. The C++ result of an auth handler is always
        // true, so the port keeps the session.
        tracing::error!(
            cmd,
            name = command_name(cmd),
            channel_id = channel.wid,
            "[gamed], handler not ported; packet dropped"
        );
        tracing::debug!(cmd, channel_id = channel.wid, "[gamed], handle end");
        true
    }

    /// PDB: `HandleLobbyGame_HelloReq` (LobbyDaemon 0x88260). A `false` result closes the session.
    fn handle_lobby_game_hello_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        let peer = self
            .gamed_peers
            .iter()
            .find(|(s, _)| *s == session)
            .map(|(_, p)| *p);
        let send_fail = |cx: &mut Cx<'_, Msg, Job>, reason: LobbyGameFailReason| {
            if let Err(error) = cx.send(session, &LobbyGameHelloFail { reason }) {
                tracing::error!(session_id, %error, "[gamed], send fail");
            }
            false
        };
        let p = match frame.decode::<LobbyGameHelloReq>() {
            Ok(p) => p,
            Err(error) => {
                tracing::error!(session_id, %error, "[gamed], handle hello fail; decompose fail");
                return send_fail(cx, LobbyGameFailReason::LOBBYGAME_UNKNOWN_ERROR);
            }
        };
        let fail_log = |what: &str| {
            tracing::error!(
                session_id,
                world_cluster_id = p.world_cluster_id,
                wid = p.world_id,
                packet_version = p.packet_version,
                internal_port = p.internal_port,
                "[gamed], handle hello fail; {what}"
            );
        };
        if p.packet_version != LOBBYGAME_PACKET_VERSION {
            fail_log("packet version mismatch");
            return send_fail(
                cx,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_INVALID_PACKET_VERSION,
            );
        }
        let id = BLDaemonId {
            kind: bl_daemon_kind::GAMED,
            wid: p.world_id,
        };
        let Some(info) = self.config.daemon_info_table.find(&id).copied() else {
            fail_log("unknown gamed");
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_NOT_CONFIGURED);
        };
        if peer.as_ref().and_then(peer_ipv4) != Some(info.internal_ipv4) {
            tracing::error!(
                accept = ?peer.map(|p| p.ip()),
                expect = %std::net::Ipv4Addr::from(info.internal_ipv4.to_le_bytes()),
                session_id,
                world_cluster_id = p.world_cluster_id,
                wid = p.world_id,
                packet_version = p.packet_version,
                internal_port = p.internal_port,
                "[gamed], handle hello fail; ip address mismatch"
            );
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_IP_ADDRESS_MISMATCH);
        }
        let Some(world) = self.game_world_registry.get(p.world_id) else {
            fail_log("game-world information not registered");
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_UNKNOWN_GAME_WORLD);
        };
        if p.world_cluster_id != world.get_db().cluster_id {
            fail_log("world-cluster-id mismatch");
            return send_fail(
                cx,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_GAME_WORLD_CLUSTER_MISMATCH,
            );
        }
        if world.live {
            fail_log("channel duplicated; close both channel");
            if let Some(old) = self.gamedchmgr.acquire(p.world_id) {
                self.close_gamed(cx, old);
            }
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_ALREADY_EXISTS);
        }
        // LIFT: `TransactionChannel::InitializeTransactionChannel` (0x7b040) fails only on a second call or when
        // `LobbyTick::Add` fails. The port keeps no transaction list (see `GamedChannel::tsend`), so the
        // "initialize channel fail" path is not possible.
        // PDB: `SharedChannel::Accept` fails on an id of 0.
        if p.world_id == 0 {
            fail_log("accept session fail");
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_SYSTEM_ERROR);
        }
        let channel = GamedChannel {
            session,
            wid: p.world_id,
        };
        if !self.gamedchmgr.add(channel) {
            fail_log("already exists");
            return send_fail(cx, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_ALREADY_EXISTS);
        }
        let frame = self.compose_lobby_game_hello_ok();
        if let Err(error) = cx.out.send_frame(session, &frame) {
            // PARITY: the C++ compose fail paths send fail 2 and keep the channel in the manager. The frame is at
            // most 312 bytes, so no compose fails here.
            tracing::error!(session_id, %error, "[gamed], send fail");
        }
        cx.post(Address::AllShards, Msg::GamedUp { channel });
        tracing::info!(
            session_id,
            world_cluster_id = p.world_cluster_id,
            wid = p.world_id,
            packet_version = p.packet_version,
            internal_port = p.internal_port,
            "[gamed], handle hello ok"
        );
        true
    }

    /// LIFT: the `HelloOk` frame of `HandleLobbyGame_HelloReq` (0x88260). Format `"hCQiiiqqChiiii;;qqqi"`.
    pub(crate) fn compose_lobby_game_hello_ok(&self) -> Vec<u8> {
        let mut frame = Vec::with_capacity(320);
        frame.extend_from_slice(
            &LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_OK_CMD
                .0
                .to_le_bytes(),
        );
        self.time_based_play_season_schedule.compose(&mut frame);
        let rs = &self.current_random_store_init_schedule;
        frame.extend_from_slice(&rs.schedule_number.to_le_bytes());
        frame.extend_from_slice(&rs.slot_count_init_schedule_number.to_le_bytes());
        frame.extend_from_slice(&rs.premium_draw_count_init_schedule_number.to_le_bytes());
        frame.extend_from_slice(&self.config.game_mileage_effective_duration_in_days.to_le_bytes());
        frame
    }

    /// LIFT: `SharedChannel::Close` on a gamed. The owner shard closes the session.
    fn close_gamed(&self, cx: &mut Cx<'_, Msg, Job>, channel: GamedChannel) {
        if channel.session.shard() == self.shard.id {
            cx.close(channel.session, CloseMode::Abort);
        } else {
            cx.post(
                Address::SessionOwner(channel.session),
                Msg::CloseSession {
                    session: channel.session,
                },
            );
        }
    }

    /// PDB: `HandleLobbyGame_ServiceOpenNotify` (LobbyDaemon 0x88cd0). A `false` result closes the session.
    fn handle_lobby_game_service_open_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        let p = match frame.decode::<LobbyGameServiceOpenNotify>() {
            Ok(p) => p,
            Err(error) => {
                // PARITY: the C++ gives true here: the session stays.
                tracing::error!(session_id, %error, "[gamed], handle service open notify fail; decompose fail");
                return true;
            }
        };
        let log = |what: &str| {
            tracing::error!(
                session_id,
                world_cluster_id = p.world_cluster_id,
                world_id = p.world_id,
                "[gamed], handle service open notify fail; {what}"
            );
        };
        let Some(world) = self.game_world_registry.get(p.world_id) else {
            log("game-world information not registered");
            return false;
        };
        if p.world_cluster_id != world.get_db().cluster_id {
            log("world-cluster-id mismatch");
            return false;
        }
        if world.live {
            log("channel duplicated; close both channel");
            if let Some(old) = self.gamedchmgr.acquire(p.world_id) {
                self.close_gamed(cx, old);
            }
            return false;
        }
        if let Some(world) = self.game_world_registry.get_mut(p.world_id) {
            world.live = true;
        }
        cx.post(Address::AllShards, Msg::GameWorldOpen { wid: p.world_id });
        tracing::debug!(
            session_id,
            world_cluster_id = p.world_cluster_id,
            world_id = p.world_id,
            "[gamed], handle service open notify; set live ok"
        );
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use contract::testing::{Recorded, session};
    use contract::{Event, ListenerId, ShardId};

    use super::*;
    use crate::Config;
    use crate::bl_daemon_info::{BLDaemonInfo, BLDaemonInfoTable};
    use crate::tests::{H, Rec, config, feed_packet, send};

    pub(crate) const WID: i16 = 1101;

    pub(crate) fn gamed() -> SessionId {
        session(6)
    }

    pub(crate) fn peer() -> SocketAddr {
        "10.0.0.8:5100".parse().unwrap_or_else(|_| unreachable!())
    }

    fn channel() -> GamedChannel {
        GamedChannel {
            session: gamed(),
            wid: WID,
        }
    }

    pub(crate) fn gconfig() -> Config {
        let mut c = config();
        let mut table = BLDaemonInfoTable::default();
        for wid in [WID, 1104] {
            assert!(table.add(BLDaemonInfo {
                id: BLDaemonId {
                    kind: bl_daemon_kind::GAMED,
                    wid,
                },
                internal_ipv4: u32::from_le_bytes([10, 0, 0, 8]),
                internal_port: 5100,
            }));
        }
        c.daemon_info_table = table;
        c.game_worlds = Some(crate::game_world::tests::rows());
        c.game_mileage_effective_duration_in_days = 30;
        c
    }

    pub(crate) fn accept(h: &mut H, s: SessionId, peer: SocketAddr) -> Vec<Rec> {
        h.feed(Event::Accepted {
            session: s,
            listener: ListenerId(2),
            peer,
        })
    }

    pub(crate) fn hello_req(cluster: i16, wid: i16, version: i16) -> LobbyGameHelloReq {
        LobbyGameHelloReq {
            world_cluster_id: cluster,
            world_id: wid,
            packet_version: version,
            internal_port: 5100,
        }
    }

    fn hello_fail(s: SessionId, reason: LobbyGameFailReason) -> Rec {
        send(s, &LobbyGameHelloFail { reason })
    }

    fn abort(s: SessionId) -> Rec {
        Recorded::Close {
            session: s,
            mode: CloseMode::Abort,
        }
    }

    fn hello_ok_body() -> Vec<u8> {
        let mut body = vec![2, 0];
        for target in [0u8, 1] {
            body.push(target);
            body.extend_from_slice(&[0; 12 + 16 + 2]);
        }
        body.extend_from_slice(&[0; 24]);
        body.extend_from_slice(&30i32.to_le_bytes());
        body
    }

    fn open(wid: i16) -> Rec {
        Recorded::Post {
            to: Address::AllShards,
            msg: Msg::GameWorldOpen { wid },
        }
    }

    fn live(h: &H, wid: i16) -> bool {
        h.service.game_world_registry.get(wid).is_some_and(|w| w.live)
    }

    /// A daemon with one gamed that did its hello.
    pub(crate) fn daemon() -> H {
        let mut h = H::new(&gconfig());
        assert_eq!(accept(&mut h, gamed(), peer()), vec![]);
        assert_eq!(
            feed_packet(&mut h, gamed(), &hello_req(1, WID, LOBBYGAME_PACKET_VERSION)),
            vec![
                Recorded::Send {
                    session: gamed(),
                    cmd: LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_OK_CMD.0,
                    body: hello_ok_body(),
                },
                Recorded::Post {
                    to: Address::AllShards,
                    msg: Msg::GamedUp { channel: channel() },
                },
            ]
        );
        h
    }

    #[test]
    fn handler_names_have_commands() {
        assert!(HANDLER_NAMES.iter().all(|n| {
            (1..=0x74).any(|cmd| command_name(cmd) == Some(format!("LobbyGame_{n}Cmd").as_str()))
        }));
        assert!(has_handler(LobbyGameHelloReq::CMD));
        assert!(!has_handler(
            LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_OK_CMD.0
        ));
    }

    #[test]
    fn setup_fails_on_bad_range() {
        let mut c = config();
        c.reserved_min_game_world_wid_range = 1111;
        assert!(!H::new(&c).service.init_ok);
    }

    #[test]
    fn hello_ok_adds_gamed() {
        let h = daemon();
        assert_eq!(h.service.gamedchmgr.acquire(WID), Some(channel()));
        assert!(!live(&h, WID));
    }

    #[test]
    fn hello_fails() {
        let mut h = H::new(&gconfig());
        assert_eq!(accept(&mut h, gamed(), peer()), vec![]);
        let fails = [
            (
                1,
                WID,
                82,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_INVALID_PACKET_VERSION,
            ),
            (
                1,
                1105,
                83,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_NOT_CONFIGURED,
            ),
            (
                1,
                1104,
                83,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_UNKNOWN_GAME_WORLD,
            ),
            (
                2,
                WID,
                83,
                LobbyGameFailReason::LOBBYGAME_HELLOFAIL_GAME_WORLD_CLUSTER_MISMATCH,
            ),
        ];
        for (cluster, wid, version, reason) in fails {
            assert_eq!(
                feed_packet(&mut h, gamed(), &hello_req(cluster, wid, version)),
                vec![hello_fail(gamed(), reason), abort(gamed())]
            );
        }
        assert_eq!(
            h.packet(gamed(), LobbyGameHelloReq::CMD, &[1, 0]),
            vec![
                hello_fail(gamed(), LobbyGameFailReason::LOBBYGAME_UNKNOWN_ERROR),
                abort(gamed())
            ]
        );
        let other = session(7);
        let far = "10.0.0.9:5100".parse().unwrap_or_else(|_| unreachable!());
        assert_eq!(accept(&mut h, other, far), vec![]);
        assert_eq!(
            feed_packet(&mut h, other, &hello_req(1, WID, 83)),
            vec![
                hello_fail(
                    other,
                    LobbyGameFailReason::LOBBYGAME_HELLOFAIL_IP_ADDRESS_MISMATCH
                ),
                abort(other)
            ]
        );
        assert_eq!(h.service.gamedchmgr.acquire(WID), None);
    }

    #[test]
    fn hello_twice_and_service_open() {
        let mut h = daemon();
        let other = session(7);
        assert_eq!(accept(&mut h, other, peer()), vec![]);
        // No service open yet: the second add fails.
        assert_eq!(
            feed_packet(&mut h, other, &hello_req(1, WID, 83)),
            vec![
                hello_fail(other, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_ALREADY_EXISTS),
                abort(other)
            ]
        );
        let notify = LobbyGameServiceOpenNotify {
            world_cluster_id: 1,
            world_id: WID,
        };
        assert_eq!(feed_packet(&mut h, gamed(), &notify), vec![open(WID)]);
        assert!(live(&h, WID));
        // The world is live: the hello closes the old gamed and fails.
        assert_eq!(
            feed_packet(&mut h, other, &hello_req(1, WID, 83)),
            vec![
                abort(gamed()),
                hello_fail(other, LobbyGameFailReason::LOBBYGAME_HELLOFAIL_ALREADY_EXISTS),
                abort(other)
            ]
        );
        // A second service open closes the gamed.
        assert_eq!(
            feed_packet(&mut h, gamed(), &notify),
            vec![abort(gamed()), abort(gamed())]
        );
    }

    #[test]
    fn service_open_fails() {
        let mut h = daemon();
        let bad = |cluster, wid| LobbyGameServiceOpenNotify {
            world_cluster_id: cluster,
            world_id: wid,
        };
        assert_eq!(feed_packet(&mut h, gamed(), &bad(1, 1104)), vec![abort(gamed())]);
        assert_eq!(feed_packet(&mut h, gamed(), &bad(2, WID)), vec![abort(gamed())]);
        // A decompose fail keeps the session.
        assert_eq!(h.packet(gamed(), LobbyGameServiceOpenNotify::CMD, &[1]), vec![]);
        assert!(!live(&h, WID));
    }

    #[test]
    fn packet_handler_rejects_bad_commands() {
        let mut h = daemon();
        for cmd in [0, 0x74, LobbyGameMainPacketCommand::LOBBY_GAME_HELLO_OK_CMD.0] {
            assert_eq!(h.packet(gamed(), cmd, &[]), vec![abort(gamed())]);
        }
        // An auth command from a gamed with no hello.
        let other = session(7);
        assert_eq!(accept(&mut h, other, peer()), vec![]);
        let kick_ok = LobbyGameMainPacketCommand::LOBBY_GAME_KICK_OK_CMD.0;
        assert_eq!(h.packet(other, kick_ok, &[]), vec![abort(other)]);
        // An auth command from the registered gamed: not ported, the session stays.
        assert_eq!(h.packet(gamed(), kick_ok, &[]), vec![]);
    }

    #[test]
    fn close_removes_gamed_and_world_is_not_live() {
        let mut h = daemon();
        let notify = LobbyGameServiceOpenNotify {
            world_cluster_id: 1,
            world_id: WID,
        };
        assert_eq!(feed_packet(&mut h, gamed(), &notify), vec![open(WID)]);
        assert_eq!(
            h.feed(Event::Closed {
                session: gamed(),
                reason: contract::CloseReason::Remote,
            }),
            vec![Recorded::Post {
                to: Address::AllShards,
                msg: Msg::GamedDown {
                    wid: WID,
                    session: gamed(),
                },
            }]
        );
        assert_eq!(h.service.gamedchmgr.acquire(WID), None);
        assert!(!live(&h, WID));
        assert!(!h.service.is_gamed_session(gamed()));
    }

    #[test]
    fn up_open_and_down_from_another_shard() {
        let mut h = H::new(&gconfig());
        let from = Origin::Shard(ShardId(1));
        let msg = |h: &mut H, msg| h.feed(Event::Message { from, msg });
        assert_eq!(msg(&mut h, Msg::GamedUp { channel: channel() }), vec![]);
        assert_eq!(h.service.gamedchmgr.acquire(WID), Some(channel()));
        let later = GamedChannel {
            session: session(9),
            ..channel()
        };
        assert_eq!(msg(&mut h, Msg::GamedUp { channel: later }), vec![]);
        assert_eq!(h.service.gamedchmgr.acquire(WID), Some(channel()));
        assert_eq!(msg(&mut h, Msg::GameWorldOpen { wid: WID }), vec![]);
        assert!(live(&h, WID));
        let down = |s| Msg::GamedDown { wid: WID, session: s };
        assert_eq!(msg(&mut h, down(session(9))), vec![]);
        assert!(live(&h, WID));
        assert_eq!(msg(&mut h, down(gamed())), vec![]);
        assert_eq!(h.service.gamedchmgr.acquire(WID), None);
        assert!(!live(&h, WID));
    }
}
