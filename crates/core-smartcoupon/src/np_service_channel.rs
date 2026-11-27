//! The NP service channel of the daemon. C++ file: `NPServiceChannel.cpp`.
//!
//! The channel logic is `shared::np_channel2::NpChannel`. This module adds
//! the two reward requests, the job transaction and the channel manager.

use std::fmt;

use bloodlib::string_util::Id128;
use contract::{LinkId, Outbox, TimerToken};
use shared::np_channel2::{
    ECommand, EMessageType, EStsMsgError, IStsMsg, NpChannel, NpReceived, StsBody, StsMessage, StsParse,
    StsRequest,
};

use crate::Cx;
use crate::coupon_job::CouponJob;
use crate::smart_coupon_daemon::SmartCouponDaemon;

/// The body of a request that the daemon sends to the NP gateway.
// LIFT: the two C++ structs as one enum. The STS codec writes the text
// fields (`pszEventId`, `pszRequestKey`) as decimal text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpRequestBody {
    /// PDB: `_StsMsgRequestRewardBrokerEventNoti`. `pwszRequestDesc` is null.
    RewardBrokerEventNoti {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `nNotiType`. The daemon sends 1.
        noti_type: i32,
        /// PDB: `nEventId`.
        event_id: i32,
        /// PDB: `nRequestKey`. The publication id.
        request_key: i64,
    },
    /// PDB: `_StsMsgRequestRewardRequestRewardForEvent`.
    RewardRequestRewardForEvent {
        /// PDB: `pUserId`.
        user_id: Id128,
        /// PDB: `pszEventId`, as a number. The C++ writes it with `%d`.
        event_id: i32,
        /// PDB: `nRequestFromCode`. The daemon sends 9.
        request_from_code: i32,
        /// PDB: `pszRequestKey`, as a number. The C++ writes it with `%I64d`.
        request_key: i64,
    },
}

/// A message that the NP gateway sends.
///
/// PDB: `_StsMsgResponseRewardBrokerEventNoti` (base `_StsMsgResponse`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpResponse {
    /// PDB: `msgInfo.eCmd`.
    pub command: ECommand,
    /// PDB: `msgInfo.msgType`.
    pub message_type: EMessageType,
    /// PDB: `msgInfo.nTxnId`.
    pub txn_id: u32,
    /// PDB: `msgInfo.bComplete`.
    pub complete: bool,
    /// PDB: `msgInfo.errInfo.nStatusCode`.
    pub status_code: u32,
    /// PDB: `msgInfo.errInfo.pwszReason`. `None` = null.
    pub reason: Option<String>,
    /// PDB: `msgInfo.errInfo.nErrorCode`.
    pub error_code: i32,
    /// PDB: `pwszAcceptTid`. `None` = null.
    pub accept_tid: Option<String>,
}

impl StsMessage for NpResponse {
    fn command(&self) -> ECommand {
        self.command
    }
    fn transaction_id(&self) -> u32 {
        self.txn_id
    }
    fn message_type(&self) -> EMessageType {
        self.message_type
    }
    fn complete(&self) -> bool {
        self.complete
    }
}

/// The context of a request: the job that waits for the response.
///
/// PDB: `NPJobTransaction` (base `NPTransaction`, kind 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpJobTransaction {
    /// PDB: `_jobid`.
    pub jobid: u64,
    /// PDB: `_state`. The state of the job at the send.
    pub state: i32,
    /// PDB: `_task`. The task to run for the response. The C++ sets 2.
    pub task: i32,
}

/// The STS codec that the host gives to the core.
// LIFT: stand-in for the host STS codec (StsMsgSrv64.dll) until the step 3 merge.
pub type StsCodec = Box<dyn IStsMsg<Body = NpRequestBody, Message = NpResponse> + Send>;

/// A [`StsCodec`] as a value with `Debug`.
// LIFT: helper. `NpChannel` needs a sized codec type.
pub struct StsCodecBox(pub StsCodec);

impl fmt::Debug for StsCodecBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StsCodecBox")
    }
}

impl IStsMsg for StsCodecBox {
    type Body = NpRequestBody;
    type Message = NpResponse;

    fn initialize(&mut self, program_id: u32, game_code: &str) -> bool {
        self.0.initialize(program_id, game_code)
    }
    fn build(&mut self, request: &StsRequest<'_, NpRequestBody>, buffer: &mut Vec<u8>) -> EStsMsgError {
        self.0.build(request, buffer)
    }
    fn write_receive_data(&mut self, data: &[u8]) {
        self.0.write_receive_data(data);
    }
    fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpResponse> {
        self.0.parse(cmd_dispatcher)
    }
}

/// One received message with its job transaction.
pub type NpServiceReceived = NpReceived<NpResponse, NpJobTransaction>;

/// PDB: `NPServiceChannel` (base `NPChannel`).
///
/// PDB: `NPServiceChannelCmdDispatcher` (SmartCouponDaemon 0xFD80) is not a
/// function here. `NpChannel::poll_message` gives the codec the registry
/// lookup of the channel, which is the same work.
#[derive(Debug)]
pub struct NpServiceChannel {
    /// PDB: base class `NPChannel`.
    pub base: NpChannel<StsCodecBox, NpJobTransaction>,
}

impl NpServiceChannel {
    /// Sends the reward request for one publication. The response runs task 2 of `job`.
    ///
    /// PDB: `NPServiceChannel::SendRequestEventNoti` (SmartCouponDaemon 0xFF10).
    ///
    /// | `changeover` | Command |
    /// | --- | --- |
    /// | false | `SRV_REWARDBROKER_EVENT_NOTI` (0xB23) |
    /// | true | `SRV_REWARD_REQUEST_REWARD_FOR_EVENT` (0xB24) |
    // BUG(fixed): 0xFF10: the C++ does not check the allocation of the
    // transaction. Fix: the transaction is a value. Client sees: same.
    pub fn send_request_event_noti<M, J>(
        &mut self,
        out: &mut Outbox<M, J>,
        job: &CouponJob,
        game_account_id: Id128,
        coupon_event_id: i32,
        publication_id: i64,
        changeover: bool,
    ) -> bool {
        tracing::debug!(
            acc = %game_account_id,
            eventid = coupon_event_id,
            publicationid = publication_id,
            "[np], request event noti"
        );
        let (command, body) = if changeover {
            (
                ECommand::SRV_REWARD_REQUEST_REWARD_FOR_EVENT,
                NpRequestBody::RewardRequestRewardForEvent {
                    user_id: game_account_id,
                    event_id: coupon_event_id,
                    request_from_code: 9,
                    request_key: publication_id,
                },
            )
        } else {
            (
                ECommand::SRV_REWARDBROKER_EVENT_NOTI,
                NpRequestBody::RewardBrokerEventNoti {
                    user_id: game_account_id,
                    noti_type: 1,
                    event_id: coupon_event_id,
                    request_key: publication_id,
                },
            )
        };
        let mut msg = StsRequest {
            command,
            message_type: EMessageType::Request,
            txn_id: 0,
            body: StsBody::Service(body),
        };
        let tran = NpJobTransaction {
            jobid: job.id,
            state: job.state,
            task: 2,
        };
        self.base.send_msg(out, &mut msg, true, Some(tran))
    }
}

/// The values that `NpServiceChannelManager::initialize` needs.
// LIFT: the C++ gives a port id, an address, a port and a timeout. The host
// owns the socket, so the core gives only the link id.
pub struct NpServiceChannelSetup<'a> {
    /// The codec.
    pub sts: StsCodec,
    /// The timer token of the NP ping.
    pub ping_token: TimerToken,
    /// PDB: `BnsCommonConfig::_npProgramId`.
    pub program_id: u32,
    /// PDB: `BnsCommonConfig::_npGameCode`.
    pub game_code: &'a str,
    /// The local address for the initial connect message.
    pub local_ip: &'a str,
    /// The link to the NP gateway.
    pub link: LinkId,
}

impl fmt::Debug for NpServiceChannelSetup<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NpServiceChannelSetup")
            .field("program_id", &self.program_id)
            .field("game_code", &self.game_code)
            .field("local_ip", &self.local_ip)
            .field("link", &self.link)
            .finish_non_exhaustive()
    }
}

/// PDB: `NPServiceChannelManager`.
#[derive(Debug, Default)]
pub struct NpServiceChannelManager {
    /// PDB: `_init`.
    init: bool,
    /// PDB: `_npServChannel`.
    np_serv_channel: Option<NpServiceChannel>,
}

impl NpServiceChannelManager {
    /// PDB: `_npServChannel`.
    pub const fn np_serv_channel_mut(&mut self) -> Option<&mut NpServiceChannel> {
        self.np_serv_channel.as_mut()
    }

    /// PDB: `_npServChannel`.
    #[must_use]
    pub const fn np_serv_channel(&self) -> Option<&NpServiceChannel> {
        self.np_serv_channel.as_ref()
    }

    /// Makes the channel and starts the connection.
    ///
    /// PDB: `NPServiceChannelManager::Initialize` (SmartCouponDaemon 0x10340).
    /// The `NPChannel::Setup` call of `SmartCouponDaemon::initialize`
    /// (0x150E0) is here too, because the Rust channel keeps the setup values.
    pub fn initialize<M, J>(&mut self, out: &mut Outbox<M, J>, setup: NpServiceChannelSetup<'_>) -> bool {
        if self.init {
            tracing::error!("[npchmgr], initialize fail; already initailized");
            return false;
        }
        self.init = true;
        let mut base = NpChannel::new(StsCodecBox(setup.sts), setup.ping_token);
        if !base.setup(setup.program_id, setup.game_code, setup.local_ip) {
            tracing::error!("[scd], init np channel failed");
            return false;
        }
        let ch = self.np_serv_channel.insert(NpServiceChannel { base });
        if !ch.base.initialize() {
            tracing::error!("[npchmgr], initialize fail; init game-service channel fail");
            return false;
        }
        if !ch.base.connect(out, 0, setup.link, true) {
            tracing::error!("[npchmgr], initialize fail; connect game service channel fail");
            return false;
        }
        tracing::debug!(link = setup.link.0, "[npchmgr], initialize ok");
        true
    }
}

impl SmartCouponDaemon {
    /// PDB: `NPJobTransaction::Expire` (SmartCouponDaemon 0xFE70).
    // ❓ The task of the transaction is 2 (the response task). The job then
    // runs `eventNotiRes` with no response and ends with no result, so the
    // manager daemon gets UNKNOWN_ERROR. `eventNotiExpire` (TIMEOUT) is not used.
    pub(crate) fn np_job_transaction_expire(&mut self, cx: &mut Cx<'_>, tran: NpJobTransaction) {
        tracing::debug!(
            jobid = tran.jobid,
            state = tran.state,
            task = tran.task,
            "[np], np job transaction expired"
        );
        if !self.job_manager_resume_w(cx, tran.jobid, tran.state, tran.task) {
            tracing::error!(
                jobid = tran.jobid,
                state = tran.state,
                task = tran.task,
                "[np], expire np job transaction fail; execute job fail"
            );
        }
    }

    /// The work for `Event::Connected` of the NP link. Returns false when the
    /// event is not for the NP channel or the channel refused the session.
    ///
    /// PDB: `NPSessionHandler::OnConnect` (SmartCouponDaemon 0x4AD0). It logs the
    /// connect after the channel work, also when the work fails.
    pub(crate) fn np_session_handler_on_connect(
        &mut self,
        cx: &mut Cx<'_>,
        link: LinkId,
        session: contract::SessionId,
        first_connected: bool,
    ) -> bool {
        let result = self.np_service_channel_manager_on_connect(cx, link, session, first_connected);
        tracing::debug!(session_id = session.raw(), "[np-session-handler], connected");
        result
    }

    /// PDB: `NPServiceChannelManager::OnConnect` (SmartCouponDaemon 0x104A0).
    // PARITY: the `PipeConsole::SetInvalidInfo` calls are not here. The host has no pipe console.
    pub(crate) fn np_service_channel_manager_on_connect(
        &mut self,
        cx: &mut Cx<'_>,
        link: LinkId,
        session: contract::SessionId,
        first_connected: bool,
    ) -> bool {
        let Some(ch) = self.np_channel_mgr.np_serv_channel_mut() else {
            return false;
        };
        if !ch.base.on_connect(cx.out, cx.now, link, session, first_connected) {
            return false;
        }
        tracing::info!(channel_id = 0u64, "[np], np serivce channel connected");
        if first_connected {
            self.np_initial_connect_event(cx);
        }
        true
    }

    /// The work for `Event::Closed` of the NP session. Returns false when
    /// `session` is not the NP session.
    ///
    /// PDB: `NPServiceChannelManager::OnClose` (SmartCouponDaemon 0x10560).
    pub(crate) fn np_service_channel_manager_on_close(
        &mut self,
        cx: &mut Cx<'_>,
        session: contract::SessionId,
    ) -> bool {
        let Some(ch) = self.np_channel_mgr.np_serv_channel_mut() else {
            return false;
        };
        if ch.base.on_close(session).is_none() {
            return false;
        }
        tracing::error!(channel_id = 0u64, "[np], np service channel closed");
        // The close is not on the hot path, so the list can use the heap.
        let mut expired = Vec::new();
        ch.base.release_all(|tran| expired.push(tran));
        for tran in expired {
            self.np_job_transaction_expire(cx, tran);
        }
        true
    }

    /// Gives one packet of the NP session to the channel and handles each full message.
    ///
    /// PDB: `NPSessionHandler::PacketHandler` → `NPChannel::handlePacket` (SmartCouponDaemon 0x57D0).
    ///
    /// `body` is the body of the frame of a raw port: the STS bytes.
    pub(crate) fn np_service_channel_packet(&mut self, cx: &mut Cx<'_>, body: &[u8]) {
        if let Some(ch) = self.np_channel_mgr.np_serv_channel_mut() {
            ch.base.handle_packet(body);
        }
        while let Some(received) = self
            .np_channel_mgr
            .np_serv_channel_mut()
            .and_then(|ch| ch.base.poll_message())
        {
            if !self.np_service_channel_manager_handle_message(cx, &received) {
                NpChannel::<StsCodecBox, NpJobTransaction>::handle_message_failed(&received.msg);
            }
        }
    }

    /// PDB: `NPServiceChannelManager::HandleMessage` (SmartCouponDaemon 0x10700).
    /// PDB: `NPMsgHandleEvent::HandleEvent` (SmartCouponDaemon 0x102C0).
    ///
    /// The C++ posts an event to the IOCP. The core calls the handler at once.
    /// The result of the handler is not used, as in the C++.
    pub(crate) fn np_service_channel_manager_handle_message(
        &mut self,
        cx: &mut Cx<'_>,
        received: &NpServiceReceived,
    ) -> bool {
        let cmd = received.msg.command;
        if cmd.0 < ECommand::SRV_REWARDBROKER_EVENT_NOTI.0
            || cmd.0 > ECommand::SRV_REWARD_REQUEST_REWARD_FOR_EVENT.0
        {
            tracing::error!(cmd = cmd.0, "[np], DispatchNPMessageHandler, invalid command");
            return false;
        }
        let _ = self.np_handler_event_noti(cx, &received.msg, received.context.as_ref());
        true
    }
}
