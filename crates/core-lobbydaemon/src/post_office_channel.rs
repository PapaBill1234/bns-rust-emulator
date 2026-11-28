//! The channel to the post office daemon. C++ files: `PostOfficeChannel.cpp`, `PostOfficePacketHandler.cpp` and
//! `PostOfficeClientSideHandlerList.cpp`.
//!
//! Shard model: the outgoing link has home shard 0. Shard 0 holds the channel and its transactions. A response
//! for a job of another shard goes to that shard as [`Msg::PostOfficeExecute`].
//!
//! ❓ No ported job sends a post (`SendRegisterPostReq` has no caller). The way of a request from a job of
//! another shard to shard 0 is not ported. The `LobbyTick` of the transactions of the channel is not ported.

use std::net::SocketAddr;

use contract::wire::{Decode, Reader};
use contract::{Action, Address, Cx, Frame, LinkId, SessionId, ShardId, TimerToken};
use proto::FragmentPacket;
use proto::post_office::{
    PostOfficeAttachedItemInfo, PostOfficeHelloFail, PostOfficeHelloReq, PostOfficePacketCommand as C,
    PostOfficeRegisterPostFail, PostOfficeRegisterPostOk, PostOfficeRegisterPostReq,
};
use shared::shared_channel::SharedChannel;

use crate::lobby_job::{TaskParam, shard_of_key};
use crate::transaction_channel::{LobbyJobTransaction, TransactionChannel};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the timer of the start wait. No PDB name. See [`POST_OFFICE_START_WAIT_MS`].
pub const POST_OFFICE_START_TIMER: TimerToken = TimerToken(0x504F_0002);
/// PDB: the 5000 ms of the `WaitForSingleObject` call in `LobbyDaemon::onStart` (`LobbyDaemon.cpp`).
pub const POST_OFFICE_START_WAIT_MS: u64 = 5000;

/// PDB: the task of `ExecuteW` in `HandlePostOfficeRegisterPostOk` (0x647f0).
pub const TASK_REGISTER_POST_OK: i32 = 171;
/// PDB: the task of `ExecuteW` in `HandlePostOfficeRegisterPostFail` (0x64a20).
pub const TASK_REGISTER_POST_FAIL: i32 = 172;

/// PDB: `PostOfficeChannel`. Only shard 0 has it.
#[derive(Debug, Default)]
pub struct PostOfficeChannel {
    /// PDB: the `SharedChannel` base.
    pub channel: SharedChannel,
    /// PDB: the `TransactionChannel` base.
    pub tran: TransactionChannel,
    /// PDB: `_daemonInvalidInfoKey`.
    pub daemon_invalid_info_key: String,
    /// LIFT: true while `onStart` waits for the hello ok. PDB: `_postOfficeInitialConnectEvent`.
    pub start_wait: bool,
}

impl PostOfficeChannel {
    /// PDB: `PostOfficeChannel::Connect` (LobbyDaemon 0x639f0).
    ///
    /// PARITY: the C++ key has the address and the port. The core knows only the link, so the key has the link
    /// id. The C++ also adds the key to the invalid list of the `PipeConsole`. The host has no pipe console.
    /// LIFT: the `_connectLock` of the session handler is not necessary. The core has one thread.
    pub fn connect<M, J>(
        &mut self,
        out: &mut contract::Outbox<M, J>,
        id: u64,
        link: LinkId,
        reconnect: bool,
    ) -> bool {
        self.daemon_invalid_info_key =
            format!("[post-office], post-office disconnected {id}(link:{})", link.0);
        if self.channel.connect(out, id, link, reconnect) {
            tracing::debug!("[post-office], try connect success");
            return true;
        }
        tracing::error!("[post-office], try connect fail");
        false
    }

    /// PDB: `PostOfficeChannel::SendHelloReq` (LobbyDaemon 0x63ba0). Versions 15, 0 and 10, the world id and
    /// connection type 0.
    pub fn send_hello_req<M, J>(&self, out: &mut contract::Outbox<M, J>, world_id: i16) -> bool {
        self.channel.send(
            out,
            &PostOfficeHelloReq {
                postoffice_packet_version: 15,
                postoffice_agent_packet_version: 0,
                economy_common_packet_version: 10,
                agent_wid: world_id,
                connection_type: 0,
            },
        )
    }

    /// PDB: `PostOfficeChannel::SendRegisterPostReq` (LobbyDaemon 0x63cb0). The head, then a repeat of the
    /// items. The function sets `head.tid` from the transaction.
    ///
    /// LIFT: the null checks of the transaction and of the item list cannot occur. The C++ arguments
    /// (`invoiceId`, `postType`, ..., `postMessage`) are the fields of `head`.
    /// The caller gives the C++ values by name (`head.post_type` = `postType`, `head.delivery_reason` =
    /// `deliveryReason`). The C++ writes `deliveryReason` before `postType`. The proto type uses the read order of
    /// the PostOfficeDaemon (see the ❓ in `proto::post_office`), so this function swaps the two fields.
    ///
    /// ❓ No lifted C++ code calls `SendRegisterPostReq` (`/INCLUDE` "keep until the caller is lifted" at
    /// f0f057a). So no ported job sends a post.
    /// ❓ `TransactionChannel::TSend` (0x7b2b0) is `LIFT_STUB` in the lift. See `AccountInventoryChannel::t_send`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller (the auction escrow jobs) not ported")
    )]
    pub(crate) fn send_register_post_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        mut t: LobbyJobTransaction,
        head: &PostOfficeRegisterPostReq<'_>,
        items: &[PostOfficeAttachedItemInfo<'_>],
    ) -> bool {
        let invoice_id = head.invoice_id;
        let head = PostOfficeRegisterPostReq {
            tid: t.get_tid().cast_signed(),
            // The C++ send order: `deliveryReason`, then `postType`.
            post_type: head.delivery_reason,
            delivery_reason: head.post_type,
            ..*head
        };
        let mut fp = FragmentPacket::new(C::POST_OFFICE_REGISTER_POST_REQ_CMD.0);
        if fp.compose(&head).is_err() {
            tracing::error!(
                invoice_id = format_args!("0x{invoice_id:X}"),
                "[post-office], send register post req fail; compose fail"
            );
            return false;
        }
        if fp.start_repeat().is_err() {
            return false;
        }
        for (index, item) in items.iter().enumerate() {
            if fp.compose(item).is_err() || fp.inc_repeat_count().is_err() {
                tracing::error!(
                    index,
                    invoice_id = format_args!("0x{invoice_id:X}"),
                    "[post-office], send register post req fail; compose item fail"
                );
                return false;
            }
        }
        if fp.pop_repeat_count().is_err() {
            return false;
        }
        let Ok(frames) = fp.frames() else {
            return false;
        };
        let frames: Vec<Vec<u8>> = frames.map(<[u8]>::to_vec).collect();
        // PDB: `TSend`: the transaction, then the send.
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
        if !frames.iter().all(|f| self.channel.send_frame(cx.out, f)) {
            mgr.remove(t.get_tid());
            return false;
        }
        true
    }
}

/// LIFT: the param of an `ExecuteW` call of a register post handler, as an owned value. It can go to another
/// shard. The C++ gives a pointer to a stack value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostOfficeAck {
    /// PDB: the `unsigned long long*` receipt id of `HandlePostOfficeRegisterPostOk`.
    RegisterPostOk(u64),
    /// PDB: `PostOfficeRegisterPostFailParam`.
    RegisterPostFail {
        /// PDB: `receiptId`.
        receipt_id: u64,
        /// PDB: `reason`.
        reason: i16,
    },
}

impl PostOfficeAck {
    /// LIFT: the task param view of the value.
    #[must_use]
    pub const fn param(self) -> TaskParam<'static> {
        match self {
            Self::RegisterPostOk(receipt_id) => TaskParam::RegisterPostOk(receipt_id),
            Self::RegisterPostFail { receipt_id, reason } => {
                TaskParam::RegisterPostFail { receipt_id, reason }
            }
        }
    }
}

/// LIFT: one handler of `PostOfficePacketClientSideHandlerList`.
type Handler = fn(&mut LobbyDaemon, &mut Cx<'_, Msg, Job>, &[u8]) -> bool;

/// PDB: `PostOfficePacketClientSideHandlerList` (LobbyDaemon 0x203770). The index is the command. Entries 0, 1
/// and 4 are empty.
const HANDLERS: [Option<Handler>; 7] = [
    None,
    None,
    Some(LobbyDaemon::handle_post_office_hello_ok),
    Some(LobbyDaemon::handle_post_office_hello_fail),
    None,
    Some(LobbyDaemon::handle_post_office_register_post_ok),
    Some(LobbyDaemon::handle_post_office_register_post_fail),
];

impl LobbyDaemon {
    /// LIFT: the post office part of `LobbyDaemon::onStart` (`LobbyDaemon.cpp`). Only shard 0 has the channel.
    /// Returns false when a step fails; the caller then stops the daemon.
    ///
    /// PDB: `Network::OpenPort(7)`, `InitializeTransactionChannel`, `PostOfficeChannel::Connect`, then the wait of
    /// 5000 ms for the hello ok. The host opens the link, so `OpenPort` cannot fail here.
    /// PARITY: the C++ start waits here. The port starts a timer: when no hello ok comes in 5000 ms, the daemon
    /// stops.
    pub(crate) fn on_start_post_office(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        if !self.config.enable_auction_escrow_service || self.shard.id != ShardId(0) {
            return true;
        }
        let mut ch = PostOfficeChannel::default();
        if !ch
            .tran
            .initialize_transaction_channel(self.config.lobby_job_transaction_life_time)
        {
            tracing::error!("[lobby], start fail; init post-office channel fail");
            return false;
        }
        if !ch.connect(cx.out, 1, self.config.post_office_link, true) {
            tracing::error!("[lobby], start fail; connect to post-office fail");
            return false;
        }
        ch.start_wait = true;
        self.postoffice = Some(ch);
        cx.set_timer_in(POST_OFFICE_START_TIMER, POST_OFFICE_START_WAIT_MS);
        true
    }

    /// LIFT: the start wait timer of the channel. Returns false for a timer of another part.
    pub(crate) fn on_post_office_timer(&mut self, cx: &mut Cx<'_, Msg, Job>, token: TimerToken) -> bool {
        if token != POST_OFFICE_START_TIMER {
            return false;
        }
        if self.postoffice.as_ref().is_some_and(|ch| ch.start_wait) {
            tracing::error!("[lobby], start fail; initial connect to post-office fail");
            cx.out.push(Action::Shutdown);
        }
        true
    }

    /// LIFT: true for the session of the channel.
    pub(crate) fn is_post_office_session(&self, session: SessionId) -> bool {
        self.postoffice
            .as_ref()
            .is_some_and(|ch| ch.channel.session() == Some(session))
    }

    /// PDB: `PostOfficeSessionHandler::OnAccept` (LobbyDaemon 0x64170). The channel does not accept.
    pub fn post_office_session_handler_on_accept(session: SessionId, peer: SocketAddr) -> bool {
        tracing::error!(
            session_id = format_args!("0x{:X}", session.raw()),
            ip_address = %peer.ip(),
            port = peer.port(),
            "[post-office], accept N/A"
        );
        false
    }

    /// PDB: `PostOfficeSessionHandler::OnConnect` (LobbyDaemon 0x641d0). Sends the hello request.
    ///
    /// PARITY: the C++ then removes the key from the invalid list of the `PipeConsole`. The host has no pipe
    /// console.
    pub(crate) fn post_office_session_handler_on_connect(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        link: LinkId,
        session: SessionId,
    ) -> bool {
        let wid = self.config.world_id;
        let connected = self
            .postoffice
            .as_mut()
            .is_some_and(|ch| ch.channel.on_connect(link, session));
        let Some(ch) = self.postoffice.as_ref().filter(|_| connected) else {
            tracing::error!(
                session_id = format_args!("0x{:016X}", session.raw()),
                "[post-office], connected; empty channel"
            );
            return false;
        };
        tracing::debug!(
            session_id = format_args!("0x{:016X}", session.raw()),
            "[post-office], connected"
        );
        ch.send_hello_req(cx.out, wid)
    }

    /// LIFT: the connect to the link failed. The shared channel tries again.
    pub(crate) fn on_post_office_connect_failed(&mut self, link: LinkId) {
        if let Some(ch) = self.postoffice.as_mut() {
            ch.channel.on_connect_failed(link);
        }
        tracing::error!(link = link.0, "[post-office], connect fail");
    }

    /// PDB: `PostOfficeSessionHandler::OnClose` (LobbyDaemon 0x642e0). Returns false for another session.
    ///
    /// PARITY: the C++ adds the key to the invalid list of the `PipeConsole`. The host has no pipe console.
    pub(crate) fn post_office_session_handler_on_close(&mut self, session: SessionId) -> bool {
        let Some(ch) = self.postoffice.as_mut() else {
            return false;
        };
        if !ch.channel.on_close(session) {
            return false;
        }
        tracing::error!(
            session_id = format_args!("0x{:016X}", session.raw()),
            "[post-office], closed"
        );
        true
    }

    /// PDB: `PostOfficeSessionHandler::PacketHandler` (LobbyDaemon 0x64420).
    ///
    /// LIFT: the null argument check and the size check cannot occur: the event has the session and the command.
    /// PARITY: the C++ runs the register post handlers later on an IOCP thread and returns true. The port runs
    /// them at once and also returns true.
    pub(crate) fn post_office_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let cmd = frame.cmd;
        if cmd.wrapping_sub(1) > 5 {
            tracing::error!(
                cmd,
                session_id = format_args!("0x{:X}", session.raw()),
                "[post-office], handle packet failed; invalid packet command"
            );
            return false;
        }
        let Some(handler) = HANDLERS.get(usize::from(cmd)).copied().flatten() else {
            tracing::error!(
                cmd,
                session_id = format_args!("0x{:X}", session.raw()),
                "[post-office], handle packet failed; handler not exists"
            );
            return false;
        };
        if cmd == C::POST_OFFICE_HELLO_OK_CMD.0 || cmd == C::POST_OFFICE_HELLO_FAIL_CMD.0 {
            tracing::debug!(
                cmd,
                session_id = format_args!("0x{:X}", session.raw()),
                "[post-office], handle begin"
            );
            let result = handler(self, cx, frame.body);
            tracing::debug!(
                cmd,
                session_id = format_args!("0x{:X}", session.raw()),
                "[post-office], handle end"
            );
            return result;
        }
        let _ = handler(self, cx, frame.body);
        true
    }

    /// PDB: `HandlePostOfficeHelloOk` (LobbyDaemon 0x646f0). The start wait ends.
    pub(crate) fn handle_post_office_hello_ok(&mut self, _cx: &mut Cx<'_, Msg, Job>, _body: &[u8]) -> bool {
        if let Some(ch) = self.postoffice.as_mut() {
            ch.start_wait = false;
        }
        tracing::debug!("[post-office], handle hello ok ok");
        true
    }

    /// PDB: `HandlePostOfficeHelloFail` (LobbyDaemon 0x64740). Only a log.
    pub(crate) fn handle_post_office_hello_fail(&mut self, _cx: &mut Cx<'_, Msg, Job>, body: &[u8]) -> bool {
        let Ok(p) = PostOfficeHelloFail::decode(&mut Reader::new(body)) else {
            tracing::error!(
                reason = 0,
                "[post-office], handle hello fail fail; decompose fail"
            );
            return false;
        };
        tracing::debug!(
            reason = p.fail_reason.0.cast_signed(),
            "[post-office], handle hello fail ok"
        );
        true
    }

    /// PDB: `HandlePostOfficeRegisterPostOk` (LobbyDaemon 0x647f0). Gives the receipt id to the job (task 171).
    pub(crate) fn handle_post_office_register_post_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = PostOfficeRegisterPostOk::decode(&mut Reader::new(body)) else {
            tracing::error!("[post-office], handle register post ok fail; decompose fail");
            return false;
        };
        let tid = p.tid.cast_unsigned();
        let receipt_id = p.post_id.cast_unsigned();
        if !self.post_office_execute(
            cx,
            tid,
            TASK_REGISTER_POST_OK,
            PostOfficeAck::RegisterPostOk(receipt_id),
        ) {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                receipt_id = format_args!("0x{receipt_id:X}"),
                "[post-office], handle register post ok fail; execute job fail"
            );
            return false;
        }
        tracing::debug!(
            tid = format_args!("0x{tid:X}"),
            receipt_id = format_args!("0x{receipt_id:X}"),
            "[post-office], handle register post ok ok"
        );
        true
    }

    /// PDB: `HandlePostOfficeRegisterPostFail` (LobbyDaemon 0x64a20). Gives the receipt id and the reason to the
    /// job (task 172).
    ///
    /// PARITY: on a decompose fail the C++ log can print a receipt id and a reason that are not set. The port logs
    /// no values.
    pub(crate) fn handle_post_office_register_post_fail(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        body: &[u8],
    ) -> bool {
        let Ok(p) = PostOfficeRegisterPostFail::decode(&mut Reader::new(body)) else {
            tracing::error!("[post-office], handle register post fail fail; decompose fail");
            return false;
        };
        let tid = p.tid.cast_unsigned();
        let receipt_id = p.post_id.cast_unsigned();
        let reason = p.fail_reason.0.cast_signed();
        let ack = PostOfficeAck::RegisterPostFail { receipt_id, reason };
        if !self.post_office_execute(cx, tid, TASK_REGISTER_POST_FAIL, ack) {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                receipt_id = format_args!("0x{receipt_id:X}"),
                reason,
                "[post-office], handle register post fail fail; execute job fail"
            );
            return false;
        }
        tracing::debug!(
            tid = format_args!("0x{tid:X}"),
            receipt_id = format_args!("0x{receipt_id:X}"),
            reason,
            "[post-office], handle register post fail ok"
        );
        true
    }

    /// LIFT: `LobbyJobManager::ExecuteW` for a job of any shard.
    ///
    /// PARITY: for a job of another shard, shard 0 removes the transaction (`TRecv`) and posts the response. The
    /// function then returns true, also when that shard has no such job.
    pub(crate) fn post_office_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: PostOfficeAck,
    ) -> bool {
        let owner = shard_of_key(tid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            if let Some(mgr) = self.postoffice.as_mut().and_then(|ch| ch.tran.mgr.as_mut()) {
                mgr.remove(tid);
            }
            cx.post(Address::Shard(owner), Msg::PostOfficeExecute { tid, task, ack });
            return true;
        }
        self.execute_job(cx, tid, task, ack.param())
    }

    /// LIFT: a response of shard 0 for a job of this shard.
    pub(crate) fn on_post_office_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        task: i32,
        ack: PostOfficeAck,
    ) {
        if !self.execute_job(cx, tid, task, ack.param()) {
            tracing::error!(
                tid = format_args!("0x{tid:X}"),
                task,
                "[post-office], handle ack fail; execute job fail"
            );
        }
    }
}
