//! The NP part of the LobbyDaemon. C++ files: `LobbyDaemon.cpp` (`startNPChannel`), `NPServiceChannel.cpp`
//! (`NPServiceChannelManager`, `NPLobbyJobTransaction`) and `LobbyEvent.cpp` (`NPLobbyMessageHandleEvent`).
//!
//! LIFT: only shard 0 has the NP channel. See [`crate::np_service_channel`].

use contract::{Action, Address, Cx, LinkId, SessionId, ShardId, TimerToken};
use shared::np_channel2::{NpChannel, StsBody, StsRequest};

use crate::lobby_job::shard_of_key;
use crate::np_lobby_message_handler::dispatch_np_lobby_message_handler;
use crate::np_service_channel::{
    self as np, NpGameServiceChannel, NpLobbyJobTransaction, NpMessage, NpRequestBody, NpSend, StsCodecBox,
};
use crate::{Job, LobbyDaemon, Msg};

// LIFT: no PDB name for the timer tokens. The high bytes are "NP".
/// The timer of the NP ping. PDB: `NPPing`.
pub const NP_PING_TIMER: TimerToken = TimerToken(0x4E50_0001);
/// The timer of the wait for the first NP connect. PDB: the `WaitForSingleObject` of `startNPChannel`.
pub const NP_START_TIMER: TimerToken = TimerToken(0x4E50_0002);
/// PDB: the wait time of `LobbyDaemon::startNPChannel` (LobbyDaemon 0x9f010). Milliseconds.
pub const NP_START_WAIT_MS: u64 = 5000;

/// PDB: `NPMsgHelper::LocaleHourToUTCTime` (LobbyDaemon 0x2be0).
///
/// Returns the UTC time of `hour` o'clock (local time of `time_zone_second`) on the local day of `utc_time`.
///
/// PARITY: `_gmtime64_s` fails for a negative time and the C++ result is then not defined. This function uses the
/// same formula for all times.
#[must_use]
pub const fn locale_hour_to_utc_time(hour: i32, utc_time: i64, time_zone_second: i32) -> i64 {
    let local = utc_time + time_zone_second as i64;
    local.div_euclid(86_400) * 86_400 + hour as i64 * 3_600 - time_zone_second as i64
}

impl LobbyDaemon {
    /// The NP step of `LobbyDaemon::onStart` (LobbyDaemon 0x9dca0): `startNPChannel`, and the `"start np fail"` log.
    ///
    /// LIFT: the C++ waits for the first connect in `onStart`. The core sets [`NP_START_TIMER`] and goes on in
    /// [`Self::on_np_initial_connect`] or in [`Self::on_np_timer`].
    // LIFT: `LobbyDaemon::on_start` (in `lobby_daemon_start`) calls it. The other steps of `onStart` are there.
    ///
    /// Returns false (and pushes `Action::Shutdown`) when the start fails.
    pub(crate) fn on_start_np(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if self.shard.id != ShardId(0) {
            return true;
        }
        if self.config.np.is_none() {
            // LIFT: the C++ always has the NP channel. A config with no NP part is for the tests and the hosts
            // with no STS codec.
            tracing::warn!("[lobby], np channel off; no np config");
            return true;
        }
        if !self.start_np_channel(cx) {
            tracing::error!("[lobby], start np fail");
            cx.out.push(Action::Shutdown);
            return false;
        }
        true
    }

    /// PDB: `LobbyDaemon::startNPChannel` (LobbyDaemon 0x9f010).
    ///
    /// PARITY: the C++ `Network::OpenPort(2)` is the host link. It has no fail path here.
    fn start_np_channel(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if !self.np_service_channel_manager_initialize(cx) {
            tracing::error!("[lobby], start np channel fail; initialize np service channel manager fail");
            return false;
        }
        self.npservchmgr.start_wait = true;
        cx.set_timer_in(NP_START_TIMER, NP_START_WAIT_MS);
        true
    }

    /// PDB: `NPServiceChannelManager::Initialize` (LobbyDaemon 0xcfba0), with the `NPChannel::Setup` call.
    fn np_service_channel_manager_initialize(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        let Some(config) = &self.config.np else {
            return false;
        };
        let mgr = &mut self.npservchmgr;
        if mgr.init {
            tracing::error!("[np-servch-mgr], initialize fail; already initailized");
            return false;
        }
        let mut base = NpChannel::new(StsCodecBox((config.sts.0)()), NP_PING_TIMER);
        if !base.setup(config.program_id, &config.game_code, &config.local_ip) {
            tracing::error!("[np-servch-mgr], initialize fail; init game-service channel fail");
            return false;
        }
        let ch = mgr.game_serv_channel.insert(NpGameServiceChannel { base });
        if !ch.base.initialize() {
            tracing::error!("[np-servch-mgr], initialize fail; init game-service channel fail");
            return false;
        }
        let link = self.config.np_game_service_link;
        if !ch.base.connect(cx.out, 0, link, true) {
            tracing::error!("[np-servch-mgr], initialize fail; connect game service channel fail");
            return false;
        }
        mgr.init = true;
        tracing::debug!(port_id = link.0, timeout = 5, "[np-servch-mgr], initialize ok");
        true
    }

    /// LIFT: the first NP connect is done. PDB: the end of the wait in `startNPChannel` (LobbyDaemon 0x9f010).
    fn on_np_initial_connect(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if !self.npservchmgr.start_wait {
            return;
        }
        self.npservchmgr.start_wait = false;
        cx.out.cancel_timer(NP_START_TIMER);
        tracing::info!("[lobby], start np channel ok");
        if !self.on_start_after_np(cx) {
            cx.out.push(Action::Shutdown);
        }
    }

    /// The timers of the NP part. Returns false for a timer of another part.
    pub(crate) fn on_np_timer(&mut self, cx: &mut Cx<'_, Msg, Job>, token: TimerToken) -> bool {
        if token == NP_PING_TIMER {
            if let Some(ch) = self.npservchmgr.game_serv_channel.as_mut() {
                ch.base.on_ping_timer(cx.out, cx.now);
            }
            return true;
        }
        if token == NP_START_TIMER {
            if self.npservchmgr.start_wait {
                self.npservchmgr.start_wait = false;
                tracing::error!("[lobby], start np channel fail; wait initiali connect fail");
                tracing::error!("[lobby], start np fail");
                cx.out.push(Action::Shutdown);
            }
            return true;
        }
        false
    }

    /// True if `session` is the NP session.
    pub(crate) fn is_np_session(&self, session: SessionId) -> bool {
        self.npservchmgr
            .game_serv_channel
            .as_ref()
            .is_some_and(|ch| ch.base.session() == Some(session))
    }

    /// The work for `Event::Connected` of the NP link. False = close the session.
    ///
    /// PDB: `NPServiceChannelManager::OnConnect` (LobbyDaemon 0xcfdb0).
    // PARITY: the `PipeConsole` calls are not here. The host has no pipe console.
    pub(crate) fn on_np_connected(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        link: LinkId,
        session: SessionId,
        first: bool,
    ) -> bool {
        let Some(ch) = self.npservchmgr.game_serv_channel.as_mut() else {
            return false;
        };
        if !ch.base.on_connect(cx.out, cx.now, link, session, first) {
            return false;
        }
        tracing::info!(channel_id = 0u64, "[np], game-serivce channel connected");
        if first {
            self.on_np_initial_connect(cx);
        }
        let escrow = self
            .config
            .np
            .as_ref()
            .is_some_and(|c| c.enable_auction_escrow_service);
        if escrow {
            let Some(ch) = self.npservchmgr.game_serv_channel.as_mut() else {
                return false;
            };
            let mut msg = StsRequest {
                command: np::SRV_GATE_REGISTER_SERVICE,
                message_type: shared::np_channel2::EMessageType::Request,
                txn_id: 0,
                body: StsBody::Service(NpRequestBody::RegisterService {
                    protocol_name: "Srv2GameAuction".to_owned(),
                    world_code: None,
                    group_owner: None,
                }),
            };
            if !ch.base.send_msg(cx.out, &mut msg, true, None) {
                tracing::error!("[np], send register Srv2Auction service fail");
                return false;
            }
        }
        true
    }

    /// The work for `Event::Closed` of the NP session. False when `session` is not the NP session.
    ///
    /// PDB: `NPServiceChannelManager::OnClose` (LobbyDaemon 0xcff70).
    pub(crate) fn on_np_closed(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId) -> bool {
        let Some(ch) = self.npservchmgr.game_serv_channel.as_mut() else {
            return false;
        };
        if ch.base.on_close(session).is_none() {
            return false;
        }
        tracing::error!(channel_id = 0u64, "[np], game-service channel closed");
        // The close is not on the hot path, so the list can use the heap.
        let mut expired = Vec::new();
        ch.base.release_all(|t| expired.push(t));
        for t in expired {
            self.np_lobby_job_transaction_expire(cx, t);
        }
        true
    }

    /// PDB: `NPLobbyJobTransaction::Expire` (LobbyDaemon 0xd2250).
    ///
    /// LIFT: the job can be on another shard. Then this function posts [`Msg::NpExpire`].
    pub(crate) fn np_lobby_job_transaction_expire(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: NpLobbyJobTransaction,
    ) {
        let owner = shard_of_key(t.jobid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(Address::Shard(owner), Msg::NpExpire(t));
            return;
        }
        if !self.resume_job(cx, t.jobid, t.state, t.task) {
            tracing::error!(
                tid = t.jobid,
                state = t.state,
                task = t.task,
                "[np], expire np lobby-job transaction fail; execute job fail"
            );
        }
    }

    /// Gives one packet of the NP session to the channel and handles each full message.
    ///
    /// PDB: `NPSessionHandler::PacketHandler` and `NPChannel::handlePacket` (Shared `NPChannel2.cpp`).
    pub(crate) fn np_packet(&mut self, cx: &mut Cx<'_, Msg, Job>, body: &[u8]) {
        if let Some(ch) = self.npservchmgr.game_serv_channel.as_mut() {
            ch.base.handle_packet(body);
        }
        while let Some(received) = self
            .npservchmgr
            .game_serv_channel
            .as_mut()
            .and_then(|ch| ch.base.poll_message())
        {
            if !self.np_service_channel_manager_handle_message(cx, &received.msg, received.context) {
                NpChannel::<StsCodecBox, NpLobbyJobTransaction>::handle_message_failed(&received.msg);
            }
        }
    }

    /// PDB: `NPServiceChannelManager::HandleMessage` (LobbyDaemon 0xd0100) and
    /// PDB: `NPLobbyMessageHandleEvent::HandleEvent` (LobbyDaemon 0xbbb60).
    ///
    /// The C++ posts an event and calls the handler in the event. The core calls the handler at once. The result
    /// of the handler is not used, as in the C++.
    pub(crate) fn np_service_channel_manager_handle_message(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        msg: &NpMessage,
        t: Option<NpLobbyJobTransaction>,
    ) -> bool {
        let Some(handler) = dispatch_np_lobby_message_handler(msg.command) else {
            return false;
        };
        let _ = handler(self, cx, msg, t);
        true
    }

    /// LIFT: [`Msg::NpSend`] on shard 0. A send that fails expires the transaction, so the job takes its fail
    /// path.
    pub(crate) fn on_np_send(&mut self, cx: &mut Cx<'_, Msg, Job>, send: NpSend) {
        let tran = send.tran;
        let sent = match self.npservchmgr.game_serv_channel.as_mut() {
            Some(ch) => ch.send(cx, send).0,
            None => {
                tracing::error!(
                    cmd = send.command.0,
                    "[np], send fail; no np game-service channel"
                );
                false
            }
        };
        if !sent && let Some(t) = tran {
            self.np_lobby_job_transaction_expire(cx, t);
        }
    }

    /// LIFT: [`Msg::NpHandle`] on the shard of the account. It calls the handler again with no transaction.
    pub(crate) fn on_np_handle(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: &NpMessage) {
        if let Some(handler) = dispatch_np_lobby_message_handler(msg.command) {
            let _ = handler(self, cx, msg, None);
        }
    }
}
