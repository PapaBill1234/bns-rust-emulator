//! The channel to the account inventory daemon. C++ file: `AccountInventoryChannel.cpp`.
//!
//! Shard model: the outgoing link has home shard 0. Shard 0 holds the channel, its transactions and its fragment
//! buffer. A job on another shard posts its request frame to shard 0 ([`Msg::AccountInventorySend`]). Shard 0
//! gives each response to the shard of the job ([`Msg::AccountInventoryExecute`]).

use contract::wire::{Command, Encode, EncodeError, MAX_BODY, Writer};
use contract::{Action, Address, Cx, LinkId, SessionId, ShardId, TimerToken};
use proto::FragmentPacketConcatenater;
use proto::account_inventory_lobby::{
    AccountInventoryLobbyConsumeWarehouseItemReq, AccountInventoryLobbyFailReason,
    AccountInventoryLobbyFinishWarehouseItemConsumptionReq, AccountInventoryLobbyGetGoodsCountReq,
    AccountInventoryLobbyHelloReq, AccountInventoryLobbyListGoodsReq, AccountInventoryLobbyLoginNotify,
    AccountInventoryLobbyLogoutNotify, AccountInventoryLobbyRetrieveCharacterGoodsCountReq,
    AccountInventoryLobbyRetrieveLobbyServiceItemListReq,
    AccountInventoryLobbyRetrieveSingleWarehouseItemReq, AccountInventoryLobbyTakeGoodsReq,
    AccountInventoryLobbyTryWarehouseItemConsumptionReq,
};
use shared::shared_channel::SharedChannel;

use bloodlib::string_util::Id128;

use crate::lobby_job::shard_of_key;
use crate::transaction_channel::{LobbyJobTransaction, TransactionChannel};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the timer of the `LobbyTick` part of the channel. No PDB name. The interval is `Config::timer_interval`.
pub const ACCOUNT_INVENTORY_TICK_TIMER: TimerToken = TimerToken(0x4149_0001);
/// LIFT: the timer of the start wait. No PDB name. See [`ACCOUNT_INVENTORY_START_WAIT_MS`].
pub const ACCOUNT_INVENTORY_START_TIMER: TimerToken = TimerToken(0x4149_0002);
/// PDB: the 5000 ms of the `WaitForSingleObject` call in `LobbyDaemon::onStart` (`LobbyDaemon.cpp`).
pub const ACCOUNT_INVENTORY_START_WAIT_MS: u64 = 5000;

/// PDB: `AccountInventoryChannel`. Only shard 0 has it.
#[derive(Debug, Default)]
pub struct AccountInventoryChannel {
    /// PDB: the `SharedChannel` base.
    pub channel: SharedChannel,
    /// PDB: the `TransactionChannel` base.
    pub tran: TransactionChannel,
    /// PDB: `Session::_concatenater` of the channel session. It joins the fragment packets.
    pub fpc: FragmentPacketConcatenater,
    /// LIFT: true while `onStart` waits for the hello ok. PDB: the event of `SetEvent`.
    pub start_wait: bool,
}

/// LIFT: a request of a job on another shard. Shard 0 sends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountInventorySend {
    /// The frame `[cmd][body]`.
    pub frame: Vec<u8>,
    /// The transaction of the request. `None` for a send with no transaction (`Send`, not `TSend`).
    pub tran: Option<LobbyJobTransaction>,
}

/// LIFT: makes the frame `[cmd][body]` of a packet. PDB: `Packet::Compose`.
fn compose<P: Command + Encode>(packet: &P) -> Result<Vec<u8>, EncodeError> {
    let mut frame = Vec::with_capacity(64);
    frame.extend_from_slice(&P::CMD.to_le_bytes());
    packet.encode(&mut Writer::new(&mut frame, MAX_BODY))?;
    Ok(frame)
}

impl AccountInventoryChannel {
    /// PDB: `TransactionChannel::TSend` (LobbyDaemon 0x7b2b0). Sets the expire time, adds the transaction to the
    /// manager and sends the frame.
    // ❓ 0x7b2b0: the lift body is `LIFT_STUB` (GamedChannel.cpp). The order of `add` and `Send` and the fail
    // path are not known. The port adds first, and a send fail removes the transaction again.
    pub(crate) fn t_send(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        mut t: LobbyJobTransaction,
        frame: &[u8],
    ) -> bool {
        let lifetime = i64::from(self.tran.tran_lifetime);
        let Some(mgr) = self.tran.mgr.as_mut() else {
            tracing::error!(tid = t.get_tid(), "[tran-channel], send fail; no manager");
            return false;
        };
        t.expire = i64::try_from(cx.now.0)
            .unwrap_or(i64::MAX)
            .saturating_add(lifetime);
        if !mgr.add(t) {
            return false;
        }
        if !self.channel.send_frame(cx.out, frame) {
            mgr.remove(t.get_tid());
            return false;
        }
        true
    }
}

/// LIFT: the way to the account inventory channel from a job or a handler. The C++ reads
/// `LobbyDaemon::_instance->_acciv`.
#[derive(Debug)]
pub enum AccountInventoryLink<'a> {
    /// No channel: `useAccountInventory` is off. The C++ pointer is null.
    None,
    /// Shard 0: the channel is here.
    Home(&'a mut AccountInventoryChannel),
    /// Another shard: the channel is on shard 0.
    Remote,
}

impl AccountInventoryLink<'_> {
    /// LIFT: makes the link for one shard.
    pub fn new(
        acciv: &mut Option<AccountInventoryChannel>,
        enabled: bool,
        shard: ShardId,
    ) -> AccountInventoryLink<'_> {
        if !enabled {
            return AccountInventoryLink::None;
        }
        if shard != ShardId(0) {
            return AccountInventoryLink::Remote;
        }
        acciv
            .as_mut()
            .map_or(AccountInventoryLink::None, AccountInventoryLink::Home)
    }

    /// LIFT: a shorter borrow of the same link.
    pub fn reborrow(&mut self) -> AccountInventoryLink<'_> {
        match self {
            Self::None => AccountInventoryLink::None,
            Self::Home(ch) => AccountInventoryLink::Home(ch),
            Self::Remote => AccountInventoryLink::Remote,
        }
    }

    /// PDB: the `_acciv != nullptr` checks of the callers.
    #[must_use]
    pub const fn is_available(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// PDB: `SharedChannel::IsConnected` of `_acciv`. The callers that check
    /// `_acciv == nullptr || !_acciv->IsConnected()` use it. [`AccountInventoryLink::None`] gives false.
    ///
    /// PARITY: [`AccountInventoryLink::Remote`] gives true. The channel is on shard 0, so this shard cannot read
    /// its state. If the channel is down on shard 0, the send fails there and the job gets its timeout task.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        match self {
            Self::None => false,
            Self::Home(ch) => ch.channel.is_connected(),
            Self::Remote => true,
        }
    }

    /// LIFT: sends on shard 0 (`Send` or `TSend`), or posts the frame to shard 0.
    ///
    /// PARITY: for [`AccountInventoryLink::Remote`] the function returns true at once. If the send on shard 0
    /// fails, shard 0 expires the transaction, so the job gets its timeout task (fail reason 2). The C++ job gets
    /// `false` and sends fail reason 7.
    fn post_frame(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        frame: Vec<u8>,
        tran: Option<LobbyJobTransaction>,
    ) -> bool {
        match self {
            Self::None => {
                tracing::error!("[account-inventory], send fail; no account-inventory channel");
                false
            }
            Self::Home(ch) => match tran {
                Some(t) => ch.t_send(cx, t, &frame),
                None => ch.channel.send_frame(cx.out, &frame),
            },
            Self::Remote => {
                cx.post(
                    Address::Shard(ShardId(0)),
                    Msg::AccountInventorySend(Box::new(AccountInventorySend { frame, tran })),
                );
                true
            }
        }
    }

    /// LIFT: `TransactionChannel::TRecv` (inlined in each job). It removes the transaction from the manager.
    ///
    /// PARITY: on another shard shard 0 removed the transaction before it gave the response to the job. See
    /// `account_inventory_execute`.
    pub fn t_recv(&mut self, t: &LobbyJobTransaction) {
        if let Self::Home(ch) = self
            && let Some(mgr) = ch.tran.mgr.as_mut()
        {
            mgr.remove(t.get_tid());
        }
    }

    /// PDB: `AccountInventoryChannel::SendHelloReq` (LobbyDaemon 0x66b0).
    ///
    /// LIFT: the third parameter `internalPort` is not used in the binary. The port has no parameter for it.
    pub fn send_hello_req(&mut self, cx: &mut Cx<'_, Msg, Job>, version: i16, wid: i16) -> bool {
        let Ok(frame) = compose(&AccountInventoryLobbyHelloReq {
            packet_version: 9,
            version,
            wid,
        }) else {
            tracing::error!("[account-inventory], send hello req fail; compose fail");
            return false;
        };
        self.post_frame(cx, frame, None)
    }

    /// PDB: `AccountInventoryChannel::SendLoginNotify` (LobbyDaemon 0x67b0).
    pub fn send_login_notify(&mut self, cx: &mut Cx<'_, Msg, Job>, account: &Id128) -> bool {
        let Ok(frame) = compose(&AccountInventoryLobbyLoginNotify { account: account.0 }) else {
            tracing::error!("[account-inventory], send login notify fail; compose fail");
            return false;
        };
        self.post_frame(cx, frame, None)
    }

    /// PDB: `AccountInventoryChannel::SendLogoutNotify` (LobbyDaemon 0x68a0).
    pub fn send_logout_notify(&mut self, cx: &mut Cx<'_, Msg, Job>, account: &Id128) -> bool {
        let Ok(frame) = compose(&AccountInventoryLobbyLogoutNotify { account: account.0 }) else {
            tracing::error!("[account-inventory], send logout notify fail; compose fail");
            return false;
        };
        self.post_frame(cx, frame, None)
    }

    /// PDB: `AccountInventoryChannel::SendGetGoodsCountReq` (LobbyDaemon 0x6990).
    pub fn send_get_goods_count_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        account: &Id128,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send get-goods-count req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyGetGoodsCountReq {
            tid: t.get_tid(),
            account: account.0,
        }) else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send get-goods-count req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendListGoodsReq` (LobbyDaemon 0x6bd0).
    pub fn send_list_goods_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        account: &Id128,
        language_code: u8,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send list-goods req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyListGoodsReq {
            tid: t.get_tid(),
            account: account.0,
            language_code,
        }) else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send list-goods req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendTakeGoodsReq` (LobbyDaemon 0x6e30).
    pub fn send_take_goods_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        account: &Id128,
        goods_id: u64,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                goods_id = format_args!("0x{goods_id:X}"),
                game_account_id = %account,
                "[account-inventory], send take-goods req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyTakeGoodsReq {
            tid: t.get_tid(),
            account: account.0,
            goods_id,
        }) else {
            tracing::error!(
                goods_id = format_args!("0x{goods_id:X}"),
                game_account_id = %account,
                "[account-inventory], send take-goods req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendRetrieveLobbyServiceItemListReq` (LobbyDaemon 0x7090).
    pub fn send_retrieve_lobby_service_item_list_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        account: &Id128,
        search_type: u8,
        search_key: i64,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send retrieve lobby service item list req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyRetrieveLobbyServiceItemListReq {
            tid: t.get_tid(),
            account: account.0,
            search_type,
            search_key,
        }) else {
            tracing::error!(
                game_account_id = %account,
                "[account-inventory], send retrieve lobby service item list req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendRetrieveSingleWarehouseItemReq` (LobbyDaemon 0x72f0).
    pub fn send_retrieve_single_warehouse_item_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        item_instance_id: u64,
        account: &Id128,
        owner_pc_id: u64,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                pcid = format_args!("0x{owner_pc_id:X}"),
                "[account-inventory], send retrieve single warehouse item req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyRetrieveSingleWarehouseItemReq {
            tid: t.get_tid(),
            item_instance_id,
            account: account.0,
            owner_pc_id,
        }) else {
            tracing::error!(
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                pcid = format_args!("0x{owner_pc_id:X}"),
                "[account-inventory], send retrieve single warehouse item req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendTryWarehouseItemConsumptionReq` (LobbyDaemon 0x7590).
    pub fn send_try_warehouse_item_consumption_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        label_id: u64,
        item_instance_id: u64,
        account: &Id128,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send try warehouse item consumption req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyTryWarehouseItemConsumptionReq {
            tid: t.get_tid(),
            label_id,
            item_instance_id,
            account: account.0,
        }) else {
            tracing::error!(
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send try warehouse item consumption req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendFinishWarehouseItemConsumptionReq` (LobbyDaemon 0x7810).
    ///
    /// LIFT: 0x7810: LTCG folded the constant 0 into the body. The body logs and sends 0, not `result`.
    // BUG: 0x7810: the request always has result 0. Phase 1 keeps it. Client sees: same (the peer gets 0).
    pub fn send_finish_warehouse_item_consumption_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        label_id: u64,
        item_instance_id: u64,
        account: &Id128,
        result: i16,
    ) -> bool {
        let _ = result;
        let Some(t) = t else {
            tracing::error!(
                result = 0,
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send finish warehouse item consumption req fail; invalid param"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyFinishWarehouseItemConsumptionReq {
            tid: t.get_tid(),
            label_id,
            item_instance_id,
            account: account.0,
            result: AccountInventoryLobbyFailReason(0),
        }) else {
            tracing::error!(
                result = 0,
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send finish warehouse item consumption req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendConsumeWarehouseItemReq` (LobbyDaemon 0x7ab0).
    pub fn send_consume_warehouse_item_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        label_id: u64,
        item_instance_id: u64,
        account: &Id128,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send consume-ware-house-item-req fail; null transaction"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyConsumeWarehouseItemReq {
            tid: t.get_tid(),
            label_id,
            item_instance_id,
            account: account.0,
        }) else {
            tracing::error!(
                label_id = format_args!("0x{label_id:X}"),
                item_instance_id = format_args!("0x{item_instance_id:X}"),
                game_account_id = %account,
                "[account-inventory], send consume-ware-house-item-req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }

    /// PDB: `AccountInventoryChannel::SendRetrieveCharacterGoodsCountReq` (LobbyDaemon 0x7d30).
    pub fn send_retrieve_character_goods_count_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        t: Option<LobbyJobTransaction>,
        account: &Id128,
        character_id: u64,
    ) -> bool {
        let Some(t) = t else {
            tracing::error!(
                game_account_id = %account,
                pcid = format_args!("0x{character_id:X}"),
                "[account-inventory], send retrieve-character-goods-count-req fail; null transaction"
            );
            return false;
        };
        let Ok(frame) = compose(&AccountInventoryLobbyRetrieveCharacterGoodsCountReq {
            tid: t.get_tid(),
            account: account.0,
            character_id,
        }) else {
            tracing::error!(
                tid = format_args!("0x{:X}", t.get_tid()),
                game_account_id = %account,
                pcid = format_args!("0x{character_id:X}"),
                "[account-inventory], send retrieve-character-goods-count-req fail; compose fail"
            );
            return false;
        };
        self.post_frame(cx, frame, Some(t))
    }
}

impl LobbyDaemon {
    /// LIFT: the account inventory part of `LobbyDaemon::onStart` (`LobbyDaemon.cpp`). Only shard 0 has the
    /// channel. [`LobbyDaemon::on_start_after_np`] calls it. Returns false when a step fails; the caller then
    /// stops the daemon.
    ///
    /// PDB: `Network::OpenPort(3, ..)`, `InitializeTransactionChannel`, `AccountInventoryChannel::Connect`, then the
    /// wait of 5000 ms for the hello ok. The host opens the link, so `OpenPort` cannot fail here.
    /// PARITY: the C++ start waits here. The port starts a timer: when no hello ok comes in 5000 ms, the daemon
    /// stops.
    pub(crate) fn on_start_account_inventory(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if !self.config.character.use_account_inventory || self.shard.id != ShardId(0) {
            return true;
        }
        let mut ch = AccountInventoryChannel::default();
        if !ch
            .tran
            .initialize_transaction_channel(self.config.lobby_job_transaction_life_time)
        {
            tracing::error!("[lobby], start fail; init account inventory channel fail");
            return false;
        }
        if !ch
            .channel
            .connect(cx.out, 1, self.config.account_inventory_link, true)
        {
            tracing::error!("[lobby], start fail; connect to account inventory fail");
            return false;
        }
        ch.start_wait = true;
        self.acciv = Some(ch);
        cx.set_timer_in(ACCOUNT_INVENTORY_START_TIMER, ACCOUNT_INVENTORY_START_WAIT_MS);
        cx.set_timer_in(ACCOUNT_INVENTORY_TICK_TIMER, self.config.timer_interval);
        true
    }

    /// LIFT: the timers of the channel. Returns false for a timer of another part.
    pub(crate) fn on_account_inventory_timer(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        token: TimerToken,
    ) -> bool {
        if token == ACCOUNT_INVENTORY_START_TIMER {
            if self.acciv.as_ref().is_some_and(|ch| ch.start_wait) {
                tracing::error!("[lobby], start fail; initial connect to account inventory fail");
                cx.out.push(Action::Shutdown);
            }
            return true;
        }
        if token != ACCOUNT_INVENTORY_TICK_TIMER {
            return false;
        }
        let mut expired = Vec::new();
        if let Some(ch) = self.acciv.as_mut() {
            let now = i64::try_from(cx.now.0).unwrap_or(i64::MAX);
            ch.tran.tick(now, |t| expired.push(t));
        }
        for t in expired {
            self.account_inventory_expire(cx, t);
        }
        cx.set_timer_in(ACCOUNT_INVENTORY_TICK_TIMER, self.config.timer_interval);
        true
    }

    /// LIFT: `LobbyJobTransaction::Expire` for a job of any shard.
    pub(crate) fn account_inventory_expire(&mut self, cx: &mut Cx<'_, Msg, Job>, mut t: LobbyJobTransaction) {
        let owner = shard_of_key(t.jobid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(Address::Shard(owner), Msg::AccountInventoryExpire(t));
            return;
        }
        t.expire(self, cx);
    }

    /// LIFT: sends a request of a job of another shard. See [`AccountInventoryLink::post_frame`].
    pub(crate) fn on_account_inventory_send(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        send: AccountInventorySend,
    ) {
        let AccountInventorySend { frame, tran } = send;
        let sent = match self.acciv.as_mut() {
            Some(ch) => match tran {
                Some(t) => ch.t_send(cx, t, &frame),
                None => ch.channel.send_frame(cx.out, &frame),
            },
            None => false,
        };
        if !sent {
            tracing::error!("[account-inventory], send fail; channel not connected");
            if let Some(t) = tran {
                self.account_inventory_expire(cx, t);
            }
        }
    }

    /// LIFT: true for the session of the channel.
    pub(crate) fn is_account_inventory_session(&self, session: SessionId) -> bool {
        self.acciv
            .as_ref()
            .is_some_and(|ch| ch.channel.session() == Some(session))
    }

    /// LIFT: the link of the channel connected.
    ///
    /// ❓ `AccountInventorySessionHandler::OnConnect` (LobbyDaemon 0x8080) is a stub in the lift. The port sends
    /// the hello request here, with version 0 and the world id. Only IDA can give the real values.
    pub(crate) fn on_account_inventory_connected(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        link: LinkId,
        session: SessionId,
    ) -> bool {
        let wid = self.config.world_id;
        let Some(ch) = self.acciv.as_mut() else {
            return false;
        };
        if !ch.channel.on_connect(link, session) {
            return false;
        }
        tracing::debug!(session_id = session.raw(), "[account-inventory], connected");
        AccountInventoryLink::Home(ch).send_hello_req(cx, 0, wid)
    }

    /// LIFT: the connect to the link failed. The shared channel tries again.
    pub(crate) fn on_account_inventory_connect_failed(&mut self, link: LinkId) {
        if let Some(ch) = self.acciv.as_mut() {
            ch.channel.on_connect_failed(link);
        }
        tracing::error!(link = link.0, "[account-inventory], connect fail");
    }

    /// LIFT: the session of the channel closed. Returns false for another session.
    ///
    /// ❓ `AccountInventorySessionHandler::OnClose` (LobbyDaemon 0x81b0) is a stub in the lift.
    pub(crate) fn on_account_inventory_closed(&mut self, session: SessionId) -> bool {
        let Some(ch) = self.acciv.as_mut() else {
            return false;
        };
        if !ch.channel.on_close(session) {
            return false;
        }
        ch.fpc.clear();
        tracing::error!(session_id = session.raw(), "[account-inventory], session closed");
        true
    }
}
