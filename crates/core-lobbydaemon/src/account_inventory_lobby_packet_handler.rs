//! The packets from the account inventory daemon. C++ files: `AccountInventoryLobbyPacketHandler.cpp`,
//! `AccountInventoryLobbyPacketLobbySideHandlerList.cpp` and the session handler part of
//! `AccountInventoryChannel.cpp`.
//!
//! Shard 0 reads each packet. A response for a job of another shard goes to that shard as
//! [`Msg::AccountInventoryExecute`]. A notify for an account of another shard goes to that shard as
//! [`Msg::AccountInventoryNotify`].

use std::net::SocketAddr;

use contract::{Address, Command, Cx, Decode, Frame, Reader, SessionId};
use proto::FragmentAdd;
use proto::account_inventory_lobby::{
    AccountInventoryLobbyBlob, AccountInventoryLobbyChangedItem, AccountInventoryLobbyConsumeWarehouseItemOk,
    AccountInventoryLobbyFinishWarehouseItemConsumptionOk, AccountInventoryLobbyGetGoodsCountOk,
    AccountInventoryLobbyGoods, AccountInventoryLobbyGoodsInventoryChangedNotify,
    AccountInventoryLobbyGoodsInventoryChangedTail, AccountInventoryLobbyGoodsItem,
    AccountInventoryLobbyHelloFail, AccountInventoryLobbyListGoodsOk,
    AccountInventoryLobbyMainPacketCommand as C, AccountInventoryLobbyRetrieveCharacterGoodsCountOk,
    AccountInventoryLobbyRetrieveLobbyServiceItemListOk, AccountInventoryLobbyRetrieveSingleWarehouseItemOk,
    AccountInventoryLobbyServiceItem, AccountInventoryLobbyTakeGoodsOk,
    AccountInventoryLobbyTryWarehouseItemConsumptionOk,
};
use proto::fragment::repeat_count;
use proto::lobby_lobby_gate::LobbyLobbyGateLobbyServiceItem;

use bloodlib::string_util::Id128;

use crate::account_inventory::{Goods, GoodsItem};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_job::{TaskParam, shard_of_key};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the param of an `ExecuteW` call of a handler, as an owned value. It can go to another shard. The C++
/// gives a pointer to a stack value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountInventoryAck {
    /// PDB: `nullptr`.
    None,
    /// PDB: an `int*` (a count).
    Int(i32),
    /// PDB: a `short*` (a fail reason).
    Short(i16),
    /// PDB: `ListGoodsOkParam`.
    Goods(Vec<Goods>),
    /// PDB: `RetrieveLobbyServiceItemListOkParam`.
    ServiceItemList {
        /// PDB: `searchCount`.
        search_count: i32,
        /// PDB: `items`.
        items: Vec<LobbyLobbyGateLobbyServiceItem>,
    },
    /// PDB: `TakeGoodsOkParam`.
    TakeGoods(Vec<LobbyLobbyGateLobbyServiceItem>),
    /// PDB: `RetrieveSingleWarehouseItemOkParam` (the item).
    Item(LobbyLobbyGateLobbyServiceItem),
    /// PDB: `GetCharacterGoodsCountOkParam` (`LobbyJobParams.h`).
    CharacterGoodsCount {
        /// PDB: `goodsCount`.
        goods_count: i32,
        /// PDB: `takedGoodsCount`.
        taked_goods_count: i32,
    },
}

impl AccountInventoryAck {
    /// LIFT: the task param view of the value.
    #[must_use]
    pub fn param(&self) -> TaskParam<'_> {
        match self {
            Self::None => TaskParam::None,
            Self::Int(v) => TaskParam::Int(*v),
            Self::Short(v) => TaskParam::Short(*v),
            Self::Goods(goods) => TaskParam::Goods(goods),
            Self::ServiceItemList { search_count, items } => TaskParam::ServiceItemList {
                search_count: *search_count,
                items,
            },
            Self::TakeGoods(items) => TaskParam::TakeGoods(items),
            Self::Item(item) => TaskParam::Item(Some(item)),
            Self::CharacterGoodsCount {
                goods_count,
                taked_goods_count,
            } => TaskParam::CharacterGoodsCount {
                goods_count: *goods_count,
                taked_goods_count: *taked_goods_count,
            },
        }
    }
}

/// PDB: `CharacterInventoryItem`, the part that the notify reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterInventoryItem {
    /// PDB: `instanceId`.
    pub instance_id: u64,
    /// PDB: `labelId`.
    pub label_id: u64,
    /// PDB: `dataId`.
    pub data_id: u32,
}

/// PDB: `GoodsInventoryChangedNotifyParam`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoodsInventoryChangedNotifyParam {
    /// PDB: `changedActionType`.
    pub changed_action_type: u8,
    /// PDB: `items` and `itemCount`.
    pub items: Vec<CharacterInventoryItem>,
    /// PDB: `itemRemain`.
    pub item_remain: u8,
    /// PDB: `goodsLabelIdMin`.
    pub goods_label_id_min: u64,
    /// PDB: `goodsItemInsIdMin`.
    pub goods_item_ins_id_min: u64,
}

/// LIFT: a notify for an account of another shard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountInventoryNotify {
    /// The account.
    pub account: Id128,
    /// The notify.
    pub param: GoodsInventoryChangedNotifyParam,
}

/// LIFT: a handler of the list. The body is the bytes after the command id, or the joined payload of a fragment
/// packet.
type Handler = fn(&mut LobbyDaemon, &mut Cx<'_, Msg, Job>, &[u8]) -> bool;

/// PDB: `AccountInventoryLobbyPacketLobbySideHandlerList` (.data 0x203520): the handler and the fragment flag.
/// All entries have auth 1. A request command has no handler.
fn handler_def(cmd: u16) -> Option<(Handler, bool)> {
    let def: (Handler, bool) = match C(cmd) {
        C::ACCOUNT_INVENTORY_LOBBY_HELLO_OK_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_hello_ok, false)
        }
        C::ACCOUNT_INVENTORY_LOBBY_HELLO_FAIL_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_hello_fail, false)
        }
        C::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_get_goods_count_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_get_goods_count_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_OK_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_list_goods_ok, true)
        }
        C::ACCOUNT_INVENTORY_LOBBY_LIST_GOODS_FAIL_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_list_goods_fail, false)
        }
        C::ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_OK_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_take_goods_ok, true)
        }
        C::ACCOUNT_INVENTORY_LOBBY_TAKE_GOODS_FAIL_CMD => {
            (LobbyDaemon::handle_account_inventory_lobby_take_goods_fail, false)
        }
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_lobby_service_item_list_ok,
            true,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_LOBBY_SERVICE_ITEM_LIST_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_lobby_service_item_list_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_single_warehouse_item_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_SINGLE_WAREHOUSE_ITEM_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_single_warehouse_item_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_try_warehouse_item_consumption_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_TRY_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_try_warehouse_item_consumption_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_finish_warehouse_item_consumption_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_FINISH_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_finish_warehouse_item_consumption_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_cancel_warehouse_item_consumption_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_CANCEL_WAREHOUSE_ITEM_CONSUMPTION_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_cancel_warehouse_item_consumption_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_consume_warehouse_item_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_CONSUME_WAREHOUSE_ITEM_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_consume_warehouse_item_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_OK_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_character_goods_count_ok,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_RETRIEVE_CHARACTER_GOODS_COUNT_FAIL_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_retrieve_character_goods_count_fail,
            false,
        ),
        C::ACCOUNT_INVENTORY_LOBBY_GOODS_INVENTORY_CHANGED_NOTIFY_CMD => (
            LobbyDaemon::handle_account_inventory_lobby_goods_inventory_changed_notify,
            true,
        ),
        _ => return None,
    };
    Some(def)
}

/// LIFT: reads `"hqE"` with a `PacketDecomposer`. The fields that the read gets stay set when a later field
/// fails. Returns `(ok, tid, reason)`.
fn decompose_tid_reason(body: &[u8], reason: i16) -> (bool, u64, i16) {
    let mut r = Reader::new(body);
    let Ok(tid) = r.u64() else {
        return (false, 0, reason);
    };
    match r.u16() {
        Ok(v) => (true, tid, v.cast_signed()),
        Err(_) => (false, tid, reason),
    }
}

/// LIFT: the service item of the gate packets. The C++ copies the same struct `LobbyServiceItem`.
const fn service_item(item: &AccountInventoryLobbyServiceItem) -> LobbyLobbyGateLobbyServiceItem {
    LobbyLobbyGateLobbyServiceItem {
        owner_pc_id: item.owner_pc_id,
        instance_id: item.instance_id,
        label_id: item.label_id,
        data_id: item.data_id.cast_signed(),
        state: item.state,
    }
}

/// LIFT: `pushRepeatCount`. The PDB gives `PushRepeatCount` a short return value; the callers sign-extend it.
// ❓ The C++ result when the read of the count fails is not known. The port uses 0.
fn push_repeat_count(r: &mut Reader<'_>) -> i16 {
    repeat_count(r).map_or(0, u16::cast_signed)
}

/// LIFT: `CliSession::NotifyGoodsInventoryChangedAlongPresence` (LobbyDaemon 0x392c0) is a `CliSession` function of
/// the lead. No port exists yet.
// ❓ The real function sends the notify to the gate or to the game world of the session. Until the port exists,
// the stub gives `LOBERR_SYSTEM`.
fn notify_goods_inventory_changed_along_presence(
    session: &CliSession,
    param: &GoodsInventoryChangedNotifyParam,
) -> Result<(), LobbyError> {
    let _ = (session, param);
    Err(LobbyError::LOBERR_SYSTEM)
}

impl LobbyDaemon {
    /// PDB: `AccountInventorySessionHandler::OnAccept` (LobbyDaemon 0x8020). The channel does not accept.
    pub fn account_inventory_session_handler_on_accept(session: SessionId, peer: SocketAddr) -> bool {
        tracing::error!(
            session_id = session.raw(),
            ip_address = %peer.ip(),
            port = peer.port(),
            "[account-inventory], accept N/A"
        );
        false
    }

    /// PDB: `AccountInventorySessionHandler::PacketHandler` (LobbyDaemon 0x82f0).
    ///
    /// LIFT: the null argument check and the size check cannot occur: the event has the session and the command.
    /// PARITY: the C++ runs the handlers (other than the hello handlers) later on an IOCP thread. The port runs
    /// them at once.
    pub(crate) fn account_inventory_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let cmd = frame.cmd;
        if cmd.wrapping_sub(1) > 0x23 {
            tracing::error!(
                cmd,
                session_id = session.raw(),
                "[account-inventory], handle packet failed; invalid packet command"
            );
            return false;
        }
        let Some((handler, fragment)) = handler_def(cmd) else {
            tracing::error!(
                cmd,
                session_id = session.raw(),
                "[account-inventory], handle packet failed; handler not exists"
            );
            return false;
        };
        if cmd == C::ACCOUNT_INVENTORY_LOBBY_HELLO_OK_CMD.0
            || cmd == C::ACCOUNT_INVENTORY_LOBBY_HELLO_FAIL_CMD.0
        {
            tracing::debug!(
                cmd,
                session_id = session.raw(),
                "[account-inventory], handle begin"
            );
            let result = handler(self, cx, frame.body);
            tracing::debug!(cmd, session_id = session.raw(), "[account-inventory], handle end");
            return result;
        }
        if !fragment {
            let _ = handler(self, cx, frame.body);
            return true;
        }
        let mut fpc = self
            .acciv
            .as_mut()
            .map(|ch| std::mem::take(&mut ch.fpc))
            .unwrap_or_default();
        match fpc.add(cmd, frame.body) {
            Ok(FragmentAdd::Completed(payload)) => {
                let _ = handler(self, cx, payload);
                fpc.clear();
            }
            Ok(FragmentAdd::More) => {}
            Err(error) => {
                // ❓ `ConcatenatePacket` (in `Session`) is not lifted. Its log text is not known.
                tracing::error!(cmd, %error, "[account-inventory], handle packet fail; concatenate fail");
                fpc.clear();
            }
        }
        if let Some(ch) = self.acciv.as_mut() {
            ch.fpc = fpc;
        }
        true
    }

    /// LIFT: `LobbyJobManager::ExecuteW` for a job of any shard.
    ///
    /// PARITY: for a job of another shard, shard 0 removes the transaction (`TRecv`) and posts the response. The
    /// function then returns true, also when that shard has no such job.
    pub(crate) fn account_inventory_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: AccountInventoryAck,
    ) -> bool {
        let owner = shard_of_key(tid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            if let Some(mgr) = self.acciv.as_mut().and_then(|ch| ch.tran.mgr.as_mut()) {
                mgr.remove(tid);
            }
            cx.post(
                Address::Shard(owner),
                Msg::AccountInventoryExecute {
                    tid,
                    task,
                    ack: Box::new(ack),
                },
            );
            return true;
        }
        self.execute_job(cx, tid, task, ack.param())
    }

    /// LIFT: a response of shard 0 for a job of this shard.
    pub(crate) fn on_account_inventory_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: &AccountInventoryAck,
    ) {
        if !self.execute_job(cx, tid, task, ack.param()) {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                task,
                "[account-inventory], handle ack fail; execute job fail"
            );
        }
    }

    /// PDB: `HandleAccountInventoryLobby_HelloOk` (LobbyDaemon 0x87d0).
    pub(crate) fn handle_account_inventory_lobby_hello_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        _body: &[u8],
    ) -> bool {
        // PDB: `SetEvent`. The start wait ends.
        if let Some(ch) = self.acciv.as_mut() {
            ch.start_wait = false;
        }
        cx.out
            .cancel_timer(crate::account_inventory_channel::ACCOUNT_INVENTORY_START_TIMER);
        tracing::debug!("[account-inventory], handle hello ok ok");
        true
    }

    /// PDB: `HandleAccountInventoryLobby_HelloFail` (LobbyDaemon 0x8820). It always returns false.
    pub(crate) fn handle_account_inventory_lobby_hello_fail(
        &mut self,
        _cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let cmd = AccountInventoryLobbyHelloFail::CMD;
        match AccountInventoryLobbyHelloFail::decode(&mut Reader::new(body)) {
            Ok(p) => tracing::debug!(
                cmd,
                reason = p.reason,
                "[account-inventory], handle hello fail ok"
            ),
            Err(_) => tracing::error!(
                cmd,
                reason = 0,
                "[account-inventory], handle hello fail fail; decompose fail"
            ),
        }
        false
    }

    /// PDB: `HandleAccountInventoryLobby_GetGoodsCountOk` (LobbyDaemon 0x88b0).
    pub(crate) fn handle_account_inventory_lobby_get_goods_count_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let cmd = AccountInventoryLobbyGetGoodsCountOk::CMD;
        let Ok(p) = AccountInventoryLobbyGetGoodsCountOk::decode(&mut Reader::new(body)) else {
            tracing::error!(
                cmd,
                tid = "0x0",
                count = 0,
                "[account-inventory], handle get goods count ok fail; decompose fail"
            );
            return true;
        };
        let tid = format_args!("0x{:X}", p.tid);
        if !self.account_inventory_execute(cx, p.tid, 144, AccountInventoryAck::Int(p.count)) {
            // BUG: 0x88b0: the log text has "acocunt". Phase 1 keeps it. Client sees: same.
            tracing::error!(
                cmd,
                tid,
                count = p.count,
                "[acocunt-inventory], handle get goods count ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            cmd,
            tid,
            count = p.count,
            "[account-inventory], handle get goods count ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_GetGoodsCountFail` (LobbyDaemon 0x8ad0).
    pub(crate) fn handle_account_inventory_lobby_get_goods_count_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let cmd = C::ACCOUNT_INVENTORY_LOBBY_GET_GOODS_COUNT_FAIL_CMD.0;
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                cmd,
                tid = tidx,
                reason,
                "[account-inventory], handle get goods count fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 145, AccountInventoryAck::Short(reason)) {
            // BUG: 0x8ad0: the log text has "acocunt". Phase 1 keeps it. Client sees: same.
            tracing::error!(
                cmd,
                tid = tidx,
                reason,
                "[acocunt-inventory], handle get goods count fail fail; execute job fail"
            );
            return true;
        }
        // BUG: 0x8ad0: the text says "ok fail". Phase 1 keeps it. Client sees: same.
        tracing::debug!(
            cmd,
            tid = tidx,
            reason,
            "[account-inventory], handle get goods count ok fail"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_ListGoodsOk` (LobbyDaemon 0x8d00).
    pub(crate) fn handle_account_inventory_lobby_list_goods_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> bool {
        let mut r = Reader::new(payload);
        let Ok(head) = AccountInventoryLobbyListGoodsOk::decode(&mut r) else {
            tracing::error!(
                tid = "0x0",
                goods_count = 0,
                "[account-inventory], handle list goods ok fail; decompose tid fail"
            );
            return true;
        };
        let tid = head.tid;
        let tidx = format_args!("0x{tid:X}");
        let goods_count = push_repeat_count(&mut r);
        let mut goods_list = Vec::with_capacity(usize::try_from(goods_count).unwrap_or(0));
        for i in 0..goods_count {
            let Ok(g) = AccountInventoryLobbyGoods::decode(&mut r) else {
                tracing::error!(
                    goods = i,
                    tid = tidx,
                    goods_count,
                    "[account-inventory], handle list goods ok fail; decompose goods #%d body fail"
                );
                return true;
            };
            let Ok(restriction) = AccountInventoryLobbyBlob::decode(&mut r) else {
                tracing::error!(
                    goods = i,
                    tid = tidx,
                    goods_count,
                    "[account-inventory], handle list goods ok fail; decompose goods #%d goods-restriction-condition fail"
                );
                return true;
            };
            let Ok(attribute) = AccountInventoryLobbyBlob::decode(&mut r) else {
                tracing::error!(
                    goods = i,
                    tid = tidx,
                    goods_count,
                    "[account-inventory], handle list goods ok fail; decompose goods #%d customized-goods-attribute fail"
                );
                return true;
            };
            let item_count = push_repeat_count(&mut r);
            let mut goods_item_list = Vec::with_capacity(usize::try_from(item_count).unwrap_or(0));
            for j in 0..item_count {
                let Ok(item) = AccountInventoryLobbyGoodsItem::decode(&mut r) else {
                    tracing::error!(
                        goods = i,
                        goods_item = j,
                        tid = tidx,
                        goods_count,
                        "[account-inventory], handle list goods ok fail; decompose goods #%d goods-item #%d body fail"
                    );
                    return true;
                };
                let Ok(attribute_1) = AccountInventoryLobbyBlob::decode(&mut r) else {
                    tracing::error!(
                        goods = i,
                        goods_item = j,
                        tid = tidx,
                        goods_count,
                        "[account-inventory], handle list goods ok fail; decompose goods #%d goods-item #%d customized-item-attribute-1 fail"
                    );
                    return true;
                };
                let Ok(attribute_2) = AccountInventoryLobbyBlob::decode(&mut r) else {
                    tracing::error!(
                        goods = i,
                        goods_item = j,
                        tid = tidx,
                        goods_count,
                        "[account-inventory], handle list goods ok fail; decompose goods #%d goods-item #%d customized-item-attribute-2 fail"
                    );
                    return true;
                };
                goods_item_list.push(GoodsItem {
                    item_number: item.item_number,
                    item_amount: item.item_amount,
                    item_data_id: item.item_data_id,
                    customized_item_attribute_1: attribute_1.data.to_vec(),
                    customized_item_attribute_2: attribute_2.data.to_vec(),
                });
            }
            goods_list.push(Goods {
                goods_id: g.goods_id,
                goods_number: g.goods_number,
                is_refundable: g.is_refundable,
                use_refund_expiration_date: g.use_refund_expiration_date,
                refund_expiration_date: g.refund_expiration_date,
                delivery_date: g.delivery_date,
                sender_desc: g.sender_desc.as_bytes().to_vec(),
                sender_message: g.sender_message.as_bytes().to_vec(),
                goods_icon_id: g.goods_icon_id,
                goods_name: g.goods_name.as_bytes().to_vec(),
                goods_desc: g.goods_desc.as_bytes().to_vec(),
                goods_restriction_condition: restriction.data.to_vec(),
                customized_goods_attribute: attribute.data.to_vec(),
                goods_item_list,
            });
        }
        if !self.account_inventory_execute(cx, tid, 147, AccountInventoryAck::Goods(goods_list)) {
            tracing::error!(
                tid = tidx,
                goods_count,
                "[account-inventory], handle list goods ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            goods_count,
            "[account-inventory], handle list goods ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_ListGoodsFail` (LobbyDaemon 0x9550).
    pub(crate) fn handle_account_inventory_lobby_list_goods_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle list goods fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 148, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle list goods fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle list goods fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_TakeGoodsOk` (LobbyDaemon 0x9750).
    pub(crate) fn handle_account_inventory_lobby_take_goods_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> bool {
        let mut r = Reader::new(payload);
        let Ok(head) = AccountInventoryLobbyTakeGoodsOk::decode(&mut r) else {
            tracing::error!(
                tid = "0x0",
                item_count = 0,
                "[account-inventory], handle take-goods ok fail; decompose item tid fail"
            );
            return true;
        };
        let tid = head.tid;
        let tidx = format_args!("0x{tid:X}");
        let item_count = push_repeat_count(&mut r);
        let mut items = Vec::with_capacity(usize::try_from(item_count).unwrap_or(0));
        for i in 0..item_count {
            let Ok(item) = AccountInventoryLobbyServiceItem::decode(&mut r) else {
                tracing::error!(
                    item = i,
                    tid = tidx,
                    item_count,
                    "[account-inventory], handle take-goods ok fail; decompose item #%d body fail"
                );
                return true;
            };
            items.push(service_item(&item));
        }
        if !self.account_inventory_execute(cx, tid, 150, AccountInventoryAck::TakeGoods(items)) {
            tracing::error!(
                tid = tidx,
                item_count,
                "[account-inventory], handle take-goods ok fail; start job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            item_count,
            "[account-inventory], handle take-goods ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_TakeGoodsFail` (LobbyDaemon 0x9a60).
    pub(crate) fn handle_account_inventory_lobby_take_goods_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle take goods fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 151, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle take goods fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle take goods fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveLobbyServiceItemListOk` (LobbyDaemon 0x9c60).
    pub(crate) fn handle_account_inventory_lobby_retrieve_lobby_service_item_list_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> bool {
        let mut r = Reader::new(payload);
        // BUG: 0x9c60: the result of the head read is not checked. Phase 1 keeps it. Client sees: the job gets
        // tid 0 (no such job).
        let (tid, search_count) = AccountInventoryLobbyRetrieveLobbyServiceItemListOk::decode(&mut r)
            .map_or((0, 0), |h| (h.tid, h.search_count));
        let tidx = format_args!("0x{tid:X}");
        let item_count = push_repeat_count(&mut r);
        let mut items = Vec::with_capacity(usize::try_from(item_count).unwrap_or(0));
        for i in 0..item_count {
            let Ok(item) = AccountInventoryLobbyServiceItem::decode(&mut r) else {
                tracing::error!(
                    item = i,
                    tid = tidx,
                    search_count,
                    item_count,
                    "[account-inventory], handle retrieve lobby serivce item list ok fail; decompose item #%d body fail"
                );
                return true;
            };
            items.push(service_item(&item));
        }
        let ack = AccountInventoryAck::ServiceItemList { search_count, items };
        if !self.account_inventory_execute(cx, tid, 153, ack) {
            tracing::error!(
                tid = tidx,
                search_count,
                item_count,
                "[account-inventory], handle retrieve lobby serivce item list ok fail; start job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            search_count,
            item_count,
            "[account-inventory], handle retrieve lobby serivce item list ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveLobbyServiceItemListFail` (LobbyDaemon 0x9f60).
    pub(crate) fn handle_account_inventory_lobby_retrieve_lobby_service_item_list_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve lobby service item list fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 154, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve lobby service item list fail; start job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle retrieve lobby service item list fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveSingleWarehouseItemOk` (LobbyDaemon 0xa160).
    // BUG: 0xa160: the two fail texts say "item fail", not "item ok fail". Phase 1 keeps them. Client sees: same.
    pub(crate) fn handle_account_inventory_lobby_retrieve_single_warehouse_item_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = AccountInventoryLobbyRetrieveSingleWarehouseItemOk::decode(&mut Reader::new(body)) else {
            tracing::error!(
                tid = "0x0",
                "[account-inventory], handle retrieve single warehouse item fail; decompose fail"
            );
            return true;
        };
        let tidx = format_args!("0x{:X}", p.tid);
        let pcid = format_args!("0x{:X}", p.owner_pc_id);
        let item_instance_id = format_args!("0x{:X}", p.instance_id);
        let label_id = format_args!("0x{:X}", p.label_id);
        let item = LobbyLobbyGateLobbyServiceItem {
            owner_pc_id: p.owner_pc_id,
            instance_id: p.instance_id,
            label_id: p.label_id,
            data_id: p.data_id.cast_signed(),
            state: p.state,
        };
        if !self.account_inventory_execute(cx, p.tid, 156, AccountInventoryAck::Item(item)) {
            tracing::error!(
                tid = tidx,
                pcid,
                item_instance_id,
                label_id,
                item_data_id = p.data_id,
                state = p.state,
                "[account-inventory], handle retrieve single warehouse item fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            pcid,
            item_instance_id,
            label_id,
            item_data_id = p.data_id,
            state = p.state,
            "[account-inventory], handle retrieve single warehouse item ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveSingleWarehouseItemFail` (LobbyDaemon 0xa440).
    pub(crate) fn handle_account_inventory_lobby_retrieve_single_warehouse_item_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve single warehouse item fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 157, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve single warehouse item fail fail; start job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle retrieve single warehouse item fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_TryWarehouseItemConsumptionOk` (LobbyDaemon 0xa680).
    pub(crate) fn handle_account_inventory_lobby_try_warehouse_item_consumption_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = AccountInventoryLobbyTryWarehouseItemConsumptionOk::decode(&mut Reader::new(body)) else {
            tracing::error!(
                tid = "0x0",
                "[account-inventory], handle try warehouse item consumption ok fail; decompose fail"
            );
            return true;
        };
        let tidx = format_args!("0x{:X}", p.tid);
        if !self.account_inventory_execute(cx, p.tid, 159, AccountInventoryAck::None) {
            tracing::error!(
                tid = tidx,
                "[account-inventory], handle try warehouse item consumption ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            "[account-inventory], handle try warehouse item consumption ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_TryWarehouseItemConsumptionFail` (LobbyDaemon 0xa780).
    pub(crate) fn handle_account_inventory_lobby_try_warehouse_item_consumption_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 1);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle try warehouse item consumption fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 160, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle try warehouse item consumption fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle try warehouse item consumption fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_FinishWarehouseItemConsumptionOk` (LobbyDaemon 0xa9c0).
    pub(crate) fn handle_account_inventory_lobby_finish_warehouse_item_consumption_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = AccountInventoryLobbyFinishWarehouseItemConsumptionOk::decode(&mut Reader::new(body))
        else {
            tracing::error!(
                tid = "0x0",
                "[account-inventory], handle finish warehouse item consumption ok fail; decompose fail"
            );
            return true;
        };
        let tidx = format_args!("0x{:X}", p.tid);
        if !self.account_inventory_execute(cx, p.tid, 162, AccountInventoryAck::None) {
            tracing::error!(
                tid = tidx,
                "[account-inventory], handle finish warehouse item consumption ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            "[account-inventory], handle finish warehouse item consumption ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_FinishWarehouseItemConsumptionFail` (LobbyDaemon 0xaac0).
    pub(crate) fn handle_account_inventory_lobby_finish_warehouse_item_consumption_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 1);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle finish warehouse item consumption fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 163, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle finish warehouse item consumption fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle finish warehouse item consumption fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_CancelWarehouseItemConsumptionOk` (LobbyDaemon 0xad00).
    pub(crate) fn handle_account_inventory_lobby_cancel_warehouse_item_consumption_ok(
        &mut self,
        _cx: &mut Cx<'_, Msg, Job>,
        _body: &[u8],
    ) -> bool {
        tracing::error!(
            handler = "HandleAccountInventoryLobby_CancelWarehouseItemConsumptionOk",
            "[account-inventory], %s; N/A"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_CancelWarehouseItemConsumptionFail` (LobbyDaemon 0xad40).
    pub(crate) fn handle_account_inventory_lobby_cancel_warehouse_item_consumption_fail(
        &mut self,
        _cx: &mut Cx<'_, Msg, Job>,
        _body: &[u8],
    ) -> bool {
        tracing::error!(
            handler = "HandleAccountInventoryLobby_CancelWarehouseItemConsumptionFail",
            "[account-inventory], %s; N/A"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_ConsumeWarehouseItemOk` (LobbyDaemon 0xad80).
    pub(crate) fn handle_account_inventory_lobby_consume_warehouse_item_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = AccountInventoryLobbyConsumeWarehouseItemOk::decode(&mut Reader::new(body)) else {
            tracing::error!(
                tid = "0x0",
                "[account-inventory], handle consume-warehouse-item-ok fail; decompose fail"
            );
            return true;
        };
        let tidx = format_args!("0x{:X}", p.tid);
        if !self.account_inventory_execute(cx, p.tid, 165, AccountInventoryAck::None) {
            tracing::error!(
                tid = tidx,
                "[account-inventory], handle consume-warehouse-item-ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            "[account-inventory], handle consume-warehouse-item-ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_ConsumeWarehouseItemFail` (LobbyDaemon 0xae80).
    pub(crate) fn handle_account_inventory_lobby_consume_warehouse_item_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 1);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle consume-warehouse-item-fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 166, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle consume-warehouse-item-fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle consume-warehouse-item-fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveCharacterGoodsCountOk` (LobbyDaemon 0xb0c0).
    pub(crate) fn handle_account_inventory_lobby_retrieve_character_goods_count_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let cmd = AccountInventoryLobbyRetrieveCharacterGoodsCountOk::CMD;
        let Ok(p) = AccountInventoryLobbyRetrieveCharacterGoodsCountOk::decode(&mut Reader::new(body)) else {
            tracing::error!(
                cmd,
                tid = "0x0",
                count = 0,
                taked_count = 0,
                "[account-inventory], handle retrieve character goods count ok fail; decompose fail"
            );
            return true;
        };
        let tidx = format_args!("0x{:X}", p.tid);
        let ack = AccountInventoryAck::CharacterGoodsCount {
            goods_count: p.goods_count,
            taked_goods_count: p.taked_goods_count,
        };
        if !self.account_inventory_execute(cx, p.tid, 168, ack) {
            // BUG: 0xb0c0: the log text has "acocunt". Phase 1 keeps it. Client sees: same.
            tracing::error!(
                cmd,
                tid = tidx,
                count = p.goods_count,
                taked_count = p.taked_goods_count,
                "[acocunt-inventory], handle retrieve character goods count ok fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            cmd,
            tid = tidx,
            count = p.goods_count,
            taked_count = p.taked_goods_count,
            "[account-inventory], handle retrieve character goods count ok ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_RetrieveCharacterGoodsCountFail` (LobbyDaemon 0xb310).
    pub(crate) fn handle_account_inventory_lobby_retrieve_character_goods_count_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let (ok, tid, reason) = decompose_tid_reason(body, 0);
        let tidx = format_args!("0x{tid:X}");
        if !ok {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve character goods count fail fail; decompose fail"
            );
            return true;
        }
        if !self.account_inventory_execute(cx, tid, 169, AccountInventoryAck::Short(reason)) {
            tracing::error!(
                tid = tidx,
                reason,
                "[account-inventory], handle retrieve character goods count fail fail; execute job fail"
            );
            return true;
        }
        tracing::debug!(
            tid = tidx,
            reason,
            "[account-inventory], handle retrieve character goods count fail ok"
        );
        true
    }

    /// PDB: `HandleAccountInventoryLobby_GoodsInventoryChangedNotify` (LobbyDaemon 0xb510).
    ///
    /// LIFT: shard 0 reads the packet. The shard of the account does the rest
    /// ([`LobbyDaemon::on_account_inventory_notify`]).
    pub(crate) fn handle_account_inventory_lobby_goods_inventory_changed_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        payload: &[u8],
    ) -> bool {
        let mut r = Reader::new(payload);
        // BUG: 0xb510: the results of the head read and the tail read are not checked. Phase 1 keeps it. Client
        // sees: a notify with zero fields.
        let (account, changed_action_type) = AccountInventoryLobbyGoodsInventoryChangedNotify::decode(&mut r)
            .map_or((Id128::ZERO, 0), |h| {
                (Id128(h.game_account_id), h.changed_action_type)
            });
        let item_count = push_repeat_count(&mut r);
        let mut items = Vec::with_capacity(usize::try_from(item_count).unwrap_or(0));
        for i in 0..item_count {
            let Ok(item) = AccountInventoryLobbyChangedItem::decode(&mut r) else {
                // BUG: 0xb510: the log text names the retrieve-lobby-service-item-list handler. Phase 1 keeps it.
                // Client sees: same.
                tracing::error!(
                    item = i,
                    cmd = 0,
                    game_account_id = %account,
                    changed_action_type,
                    "[account-inventory], handle retrieve lobby serivce item list ok fail; decompose item #%d body fail"
                );
                return true;
            };
            items.push(CharacterInventoryItem {
                instance_id: item.instance_id,
                label_id: item.label_id,
                data_id: item.data_id,
            });
        }
        let tail = AccountInventoryLobbyGoodsInventoryChangedTail::decode(&mut r).unwrap_or(
            AccountInventoryLobbyGoodsInventoryChangedTail {
                item_remain: 0,
                goods_label_id_min: 0,
                goods_item_ins_id_min: 0,
            },
        );
        let param = GoodsInventoryChangedNotifyParam {
            changed_action_type,
            items,
            item_remain: tail.item_remain,
            goods_label_id_min: tail.goods_label_id_min,
            goods_item_ins_id_min: tail.goods_item_ins_id_min,
        };
        let owner = Self::owner_shard(self.shard, &account);
        if owner == self.shard.id {
            self.on_account_inventory_notify(&account, &param);
        } else {
            cx.post(
                Address::Shard(owner),
                Msg::AccountInventoryNotify(Box::new(AccountInventoryNotify { account, param })),
            );
        }
        true
    }

    /// LIFT: the part of `HandleAccountInventoryLobby_GoodsInventoryChangedNotify` (0xb510) after the read. It runs
    /// on the shard of the account.
    pub(crate) fn on_account_inventory_notify(
        &mut self,
        account: &Id128,
        param: &GoodsInventoryChangedNotifyParam,
    ) {
        let changed_action_type = param.changed_action_type;
        let session = self
            .clisessions
            .index
            .select_index_account(account)
            .and_then(|clikey| self.clisessions.select(clikey));
        let Some(session) = session else {
            tracing::debug!(
                cmd = 0,
                game_account_id = %account,
                changed_action_type,
                "[account-inventory], handle goods inventory changed notify fail; unknown account"
            );
            return;
        };
        match notify_goods_inventory_changed_along_presence(session, param) {
            Ok(()) | Err(LobbyError::LOBERR_INVALID_SESSION_STATE) => tracing::debug!(
                cmd = 0,
                game_account_id = %account,
                changed_action_type,
                "[account-inventory], handle goods inventory changed notify ok"
            ),
            Err(error) => {
                // ❓ The port has no `LobbyErrorDesc` table. The log gives the number; 28 or more is
                // "LOBERR_UNDEFINED".
                tracing::error!(
                    error = error.0,
                    cmd = 0,
                    game_account_id = %account,
                    changed_action_type,
                    "[account-inventory], handle goods inventory changed notify fail"
                );
            }
        }
    }
}

impl LobbyDaemon {
    /// LIFT: `LobbyJobManager::Start` with a task param. `LobbyDaemon::start_job` always gives `nullptr`.
    /// `ListGoodsJob` reads the language code from the param of its first task.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "The LobbyGate handlers that start these jobs are not in this card."
        )
    )]
    pub(crate) fn start_job_with_param(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        kind: crate::lobby_job::CliSessionJobKind,
        task: i32,
        param: TaskParam<'_>,
    ) -> u64 {
        let mut jc = crate::lobby_job::JobCx {
            cx,
            config: &self.config,
            table: &mut self.clisessions,
            gates: &self.lgatechmgr,
            world: crate::WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: crate::np_service_channel::NpLink::new(
                &mut self.npservchmgr,
                self.config.np.is_some(),
                self.shard.id,
            ),
            acciv: crate::account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        self.job_mgr.start(
            crate::lobby_job::CliSessionJob::new(clikey, kind),
            &mut jc,
            task,
            param,
        )
    }
}
