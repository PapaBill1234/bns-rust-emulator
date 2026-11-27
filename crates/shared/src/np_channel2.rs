//! `NPChannel2.cpp`: the link to the NP game gateway (STS messages).
//!
//! The channel is sans-IO. It keeps the state, and it pushes sends and the
//! ping timer into the `Outbox` of the core.
//!
//! | Core event | Call |
//! | --- | --- |
//! | `Event::Start` | [`NpChannel::setup`], [`NpChannel::initialize`], [`NpChannel::connect`] |
//! | `Event::Connected` of the NP link | [`NpChannel::on_connect`]. On `false`, close the session. |
//! | `Event::Packet` of the NP session | [`NpChannel::handle_packet`], then [`NpChannel::poll_message`] until `None` |
//! | `Event::Closed` of the NP session | [`NpChannel::on_close`], then [`NpChannel::release_all`] |
//! | `Event::Timer` with the ping token | [`NpChannel::on_ping_timer`] |
//!
//! Wire form: each BloodLib packet on the NP link is `[size: u16][STS bytes]`
//! with at most 3998 STS bytes. The STS bytes of all packets are one stream.
//! The contract frame of the link is the same packet: `Frame::cmd` is `size`
//! (the number of STS bytes + 2) and `Frame::body` is the STS bytes. The crypt
//! of the link is `crypto::packet_buffer_handler::RawPacketCrypt`
//! (`RawPacketBufferHandler`): only the STS bytes go on the socket.
//! The STS message format is in the closed `StsMsgSrv64.dll`; the core gives
//! a codec through the [`IStsMsg`] trait.

use std::collections::BTreeMap;

use contract::{LinkId, Millis, Outbox, SessionId, TimerToken};

use crate::shared_channel::SharedChannel;

/// PDB: `StsMsgLib::ECommand`. Only the values that the lifted code uses have a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ECommand(pub u32);

impl ECommand {
    /// PDB: `COMMAND_INITIAL_CONNECT`.
    pub const INITIAL_CONNECT: Self = Self(0x3E9);
    /// PDB: `COMMAND_PING`.
    pub const PING: Self = Self(0x3EA);
    /// PDB: `COMMAND_SRV_REWARDBROKER_EVENT_NOTI`.
    pub const SRV_REWARDBROKER_EVENT_NOTI: Self = Self(0xB23);
    /// PDB: `COMMAND_SRV_REWARD_REQUEST_REWARD_FOR_EVENT`.
    pub const SRV_REWARD_REQUEST_REWARD_FOR_EVENT: Self = Self(0xB24);
}

/// PDB: `StsMsgLib::EMessageType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EMessageType {
    /// PDB: `MESSAGE_TYPE_NONE`.
    None = 0,
    /// PDB: `MESSAGE_TYPE_REQUEST`.
    Request = 1,
    /// PDB: `MESSAGE_TYPE_RESPONSE`.
    Response = 2,
    /// PDB: `MESSAGE_TYPE_NOTIFY`.
    Notify = 3,
}

/// PDB: `StsMsgLib::EStsMsgError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EStsMsgError(pub i32);

impl EStsMsgError {
    /// PDB: `STS_MSG_ERROR_NONE`.
    pub const NONE: Self = Self(0);
    /// PDB: `STS_MSG_ERROR_SUCCESS`.
    pub const SUCCESS: Self = Self(1);
    /// PDB: `STS_MSG_ERROR_FAIL`.
    pub const FAIL: Self = Self(2);
    /// PDB: `STS_MSG_ERROR_WRONG_GAME_CODE`.
    pub const WRONG_GAME_CODE: Self = Self(3);
    /// PDB: `STS_MSG_ERROR_WRONG_PARAMETERS`.
    pub const WRONG_PARAMETERS: Self = Self(4);
    /// PDB: `STS_MSG_ERROR_BUFFER_SIZE_IS_NOT_ENOUGH`.
    pub const BUFFER_SIZE_IS_NOT_ENOUGH: Self = Self(5);
    /// PDB: `STS_MSG_ERROR_WRONG_MESSAGE_BODY`.
    pub const WRONG_MESSAGE_BODY: Self = Self(6);
    /// PDB: `STS_MSG_ERROR_ALLOC_FAILED`.
    pub const ALLOC_FAILED: Self = Self(7);
    /// PDB: `STS_MSG_ERROR_WRONG_KEY_DATA`.
    pub const WRONG_KEY_DATA: Self = Self(8);
    /// PDB: `STS_MSG_ERROR_WRONG_COMMAND`.
    pub const WRONG_COMMAND: Self = Self(9);
    /// PDB: `STS_MSG_ERROR_ENCRYPT_FAILED`.
    pub const ENCRYPT_FAILED: Self = Self(0xA);
    /// PDB: `STS_MSG_ERROR_DECRYPT_FAILED`.
    pub const DECRYPT_FAILED: Self = Self(0xB);
}

/// The body of a message that the daemon sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StsBody<'a, B> {
    /// PDB: `_StsMsgRequestInitialConnect` (`pszIpAddress`).
    InitialConnect {
        /// The local address of the NP session as text.
        ip_address: &'a str,
    },
    /// PDB: `_StsMsgRequestPing`.
    Ping,
    /// A message of the core (for example the reward broker event notice).
    Service(B),
}

/// One message that the daemon sends. PDB: `_StsMsgRequest` (`msgInfo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StsRequest<'a, B> {
    /// PDB: `msgInfo.eCmd`.
    pub command: ECommand,
    /// PDB: `msgInfo.msgType`.
    pub message_type: EMessageType,
    /// PDB: `msgInfo.nTxnId`. [`NpChannel::send_msg`] sets it for a request with a response.
    pub txn_id: u32,
    /// The fields of the command.
    pub body: StsBody<'a, B>,
}

/// The header of a message that the daemon receives. PDB: `_StsMsg`.
pub trait StsMessage {
    /// PDB: `_StsMsg::GetCommand`.
    fn command(&self) -> ECommand;
    /// PDB: `_StsMsg::GetTransactionId`.
    fn transaction_id(&self) -> u32;
    /// PDB: `_StsMsg::GetMessageType`.
    fn message_type(&self) -> EMessageType;
    /// PDB: `_StsMsgResponse::msgInfo.bComplete`. False for a message that is not a response.
    fn complete(&self) -> bool;
}

/// The result of one [`IStsMsg::parse`] call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StsParse<M> {
    /// No full message is in the buffer. C++ result 0.
    None,
    /// One message. C++ result 1.
    Message(M),
    /// The library refused the data. C++ result > 1.
    Error(EStsMsgError),
}

/// The STS message codec.
///
// LIFT: stand-in for StsMsgLib::IStsMsg (StsMsgSrv64.dll, closed). The real
// codec comes from the host at the step 3 merge.
pub trait IStsMsg {
    /// The message bodies of the core.
    type Body;
    /// A parsed message.
    type Message: StsMessage;

    /// PDB: `IStsMsg::Initialize`. The channel calls it on each connect. It
    /// must also drop the receive data of the old connection.
    fn initialize(&mut self, program_id: u32, game_code: &str) -> bool;

    /// PDB: `IStsMsg::Build`. Appends the bytes of one message to `buffer`.
    /// `buffer` is empty at the call.
    fn build(&mut self, request: &StsRequest<'_, Self::Body>, buffer: &mut Vec<u8>) -> EStsMsgError;

    /// PDB: `IStsMsg::WriteReceiveData`. Adds bytes from the gateway.
    fn write_receive_data(&mut self, data: &[u8]);

    /// PDB: `IStsMsg::Parse`. `cmd_dispatcher` gives the command of an open
    /// transaction; the library needs it to read a response body.
    fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<Self::Message>;
}

/// PDB: `NPTransactionRegistry::Item`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpTransactionItem<T> {
    /// The command of the request.
    pub cmd: ECommand,
    /// The context that the sender gave.
    pub context: Option<T>,
}

/// The open requests that wait for a response. PDB: `NPTransactionRegistry`.
#[derive(Clone, Debug)]
pub struct NpTransactionRegistry<T> {
    /// PDB: `NPTransactionRegistry::_seed`.
    seed: u32,
    // LIFT: the C++ uses a BloodLib hash map with a lock. One shard owns this map.
    items: BTreeMap<u32, NpTransactionItem<T>>,
}

impl<T> Default for NpTransactionRegistry<T> {
    /// PDB: `NPTransactionRegistry::NPTransactionRegistry` (SmartCouponDaemon 0x4500): seed 0, no item.
    ///
    // LIFT: the C++ keeps `_cmdDispatcher`. Here `NpChannel::poll_message` gives the registry to
    // `IStsMsg::parse` as the command dispatcher.
    fn default() -> Self {
        Self {
            seed: 0,
            items: BTreeMap::new(),
        }
    }
}

impl<T> NpTransactionRegistry<T> {
    /// PDB: `NPTransactionRegistry::Find` (SmartCouponDaemon 0x4580).
    #[must_use]
    pub fn find(&self, txn_id: u32) -> Option<&NpTransactionItem<T>> {
        self.items.get(&txn_id)
    }

    /// Makes a transaction id and keeps the context. Returns the id.
    ///
    /// PDB: `NPTransactionRegistry::Register` (SmartCouponDaemon 0x4690).
    /// The id 0 is not used. `None` when the new id is still open.
    pub fn register(&mut self, cmd: ECommand, context: Option<T>) -> Option<u32> {
        self.seed = self.seed.wrapping_add(1);
        if self.seed == 0 {
            tracing::error!("[np], txn-id overflow");
            self.seed = 1;
        }
        let txn_id = self.seed;
        if self.items.contains_key(&txn_id) {
            tracing::error!(
                np_tid = txn_id,
                cmd = cmd.0,
                "[np], register transaction fail; duplicated txn-id"
            );
            return None;
        }
        self.items.insert(txn_id, NpTransactionItem { cmd, context });
        Some(txn_id)
    }

    /// Removes a transaction and returns its item.
    ///
    /// PDB: `NPTransactionRegistry::Release` (SmartCouponDaemon 0x47D0).
    pub fn release(&mut self, txn_id: u32) -> Option<NpTransactionItem<T>> {
        self.items.remove(&txn_id)
    }

    /// Removes all transactions. Calls `expire` for each context, in id order.
    ///
    /// PDB: `NPTransactionRegistry::ReleaseAll` (SmartCouponDaemon 0x48B0).
    pub fn release_all(&mut self, mut expire: impl FnMut(T)) {
        while let Some((_, item)) = self.items.pop_first() {
            if let Some(context) = item.context {
                expire(context);
            }
        }
    }

    /// The number of open transactions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when no transaction is open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// One received message with the context of its transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpReceived<M, T> {
    /// The message.
    pub msg: M,
    /// The context of the request. `None` for a message that is not a
    /// response, and for a request that had no context.
    pub context: Option<T>,
}

/// PDB: `NPPing::_interval` (set in `NPChannel::Setup`).
pub const NP_PING_INTERVAL_MS: u64 = 30_000;
/// The most STS bytes in one packet: 3998. C++: `remain < 3998 ? remain : 3998`
/// (`NPChannel::sendMsg`, LobbyDaemon 0x53D0; lift `Server/Shared/NPChannel2.cpp`).
pub const NP_PACKET_BODY_MAX: usize = contract::wire::MAX_RAW_BODY;
/// PDB: `NPChannel::_buffer` size.
pub const NP_BUILD_BUFFER_SIZE: usize = 64_000;
/// The longest game code. C++: `wchar_t _gameCode[9]`.
pub const NP_GAME_CODE_MAX: usize = 8;
/// The most parse errors that one [`NpChannel::poll_message`] call skips.
// LIFT: the C++ loop has no limit. A codec that gives an error with no
// progress would stop the shard.
pub const NP_PARSE_ERROR_MAX: u32 = 64;

/// The link to the NP game gateway. PDB: `NPChannel`.
///
/// `S` is the STS codec. `T` is the transaction context of the core.
#[derive(Debug)]
pub struct NpChannel<S: IStsMsg, T> {
    /// PDB: `NPChannel::_sts`.
    sts: S,
    /// PDB: `SharedChannel` base class.
    channel: SharedChannel,
    /// PDB: `NPChannel::_programId`. 0 = `Setup` is not done.
    program_id: u32,
    /// PDB: `NPChannel::_gameCode`.
    game_code: String,
    /// The local address for the initial connect message.
    // LIFT: the C++ reads `session->_connection->GetLocalAddress()`. The core has no socket.
    local_ip: String,
    /// True after `Initialize`. C++: `_sts != nullptr`.
    initialized: bool,
    /// PDB: `NPChannel::_tranRegistry`.
    tran_registry: NpTransactionRegistry<T>,
    /// PDB: `NPPing::_run`.
    ping_run: bool,
    /// The timer token of the ping. The core gives it.
    ping_token: TimerToken,
    /// PDB: `NPChannel::_buffer`. Reused for each send.
    buffer: Vec<u8>,
}

impl<S: IStsMsg, T: Clone> NpChannel<S, T> {
    /// Makes a channel. `ping_token` is the timer token that the core keeps
    /// for [`Self::on_ping_timer`].
    pub fn new(sts: S, ping_token: TimerToken) -> Self {
        Self {
            sts,
            channel: SharedChannel::new(),
            program_id: 0,
            game_code: String::new(),
            local_ip: String::new(),
            initialized: false,
            tran_registry: NpTransactionRegistry::default(),
            ping_run: false,
            ping_token,
            buffer: Vec::with_capacity(NP_BUILD_BUFFER_SIZE),
        }
    }

    /// Sets the program id and the game code.
    ///
    /// PDB: `NPChannel::Setup` (SmartCouponDaemon 0x4D40).
    // PARITY: the DLL load and the DLL version check (0.119.0) are not here. The codec is a Rust value.
    // BUG(fixed): 0x4D40: a game code of more than 8 characters stops the
    // process in `wcscpy_s`. Fix: return false. Client sees: same.
    pub fn setup(&mut self, program_id: u32, game_code: &str, local_ip: &str) -> bool {
        if program_id == 0 {
            tracing::error!(program_id, "[np], setup np channel fail; invalid program id");
            return false;
        }
        if game_code.chars().count() > NP_GAME_CODE_MAX {
            tracing::error!(game_code, "[np], setup np channel failed; invalid game code");
            return false;
        }
        self.program_id = program_id;
        game_code.clone_into(&mut self.game_code);
        local_ip.clone_into(&mut self.local_ip);
        tracing::info!("[np], setup np channel success");
        true
    }

    /// PDB: `NPChannel::Initialize` (SmartCouponDaemon 0x5120).
    /// Returns false when `setup` is not done or the channel is initialized.
    pub fn initialize(&mut self) -> bool {
        if self.initialized {
            tracing::error!("== CRASH == [np], initialize fail; already initialized");
            return false;
        }
        if self.program_id == 0 {
            tracing::error!("[np], connect fail; sts interface not ready");
            return false;
        }
        self.initialized = true;
        tracing::debug!("[np], initialize ok");
        true
    }

    /// PDB: `NPChannel::Cleanup` (SmartCouponDaemon 0x4F50). The channel can
    /// be set up again after this call. Open transactions are dropped with no
    /// expire call; call [`Self::release_all`] first when the jobs must end.
    pub fn cleanup(&mut self) {
        self.initialized = false;
        self.program_id = 0;
        self.ping_run = false;
        self.tran_registry = NpTransactionRegistry::default();
        self.channel = SharedChannel::new();
    }

    /// Starts the connection to the gateway.
    ///
    /// PDB: `NPChannel::Connect` (SmartCouponDaemon 0x5300).
    pub fn connect<M, J>(&mut self, out: &mut Outbox<M, J>, id: u64, link: LinkId, reconnect: bool) -> bool {
        let result = self.initialized && self.channel.connect(out, id, link, reconnect);
        if result {
            tracing::debug!("[np], try connect success");
        } else {
            tracing::error!("[np], try connect fail");
        }
        result
    }

    /// The core calls this for `Event::Connected` of the NP link.
    ///
    /// PDB: `NPChannel::onConnect` (SmartCouponDaemon 0x5AD0),
    /// `NPSessionHandler::OnConnect` (0x4AD0). On `false` the core must close
    /// the session, as BloodLib does for a handler that returns false. On
    /// `true` the core runs its `NPMessageHandler::OnConnect` work.
    pub fn on_connect<M, J>(
        &mut self,
        out: &mut Outbox<M, J>,
        now: Millis,
        link: LinkId,
        session: SessionId,
        first_connected: bool,
    ) -> bool {
        if !self.channel.on_connect(link, session) {
            return false;
        }
        tracing::debug!("[np], connected to np game gateway");
        if !self.sts.initialize(self.program_id, &self.game_code) {
            tracing::error!("[np], onConnect failed; initialize sts interface failed");
            return false;
        }
        if !self.send_initial_connect_message(out) {
            tracing::error!("[np], send initial connect message fail");
            return false;
        }
        if first_connected && !self.ping_run {
            self.ping_run = true;
            out.set_timer(self.ping_token, now + NP_PING_INTERVAL_MS);
        }
        tracing::debug!(session = %session, "[np], np channel connected");
        true
    }

    /// PDB: `NPChannel::sendInitialConnectMessage` (SmartCouponDaemon 0x5C40).
    fn send_initial_connect_message<M, J>(&mut self, out: &mut Outbox<M, J>) -> bool {
        // The C++ copies the address text into `char localIP[17]`.
        let local_ip = core::mem::take(&mut self.local_ip);
        tracing::debug!(local_ip = %local_ip, "[np], send initial connect message");
        let mut msg = StsRequest {
            command: ECommand::INITIAL_CONNECT,
            message_type: EMessageType::Request,
            txn_id: 0,
            body: StsBody::InitialConnect {
                ip_address: &local_ip,
            },
        };
        let result = self.send_msg(out, &mut msg, false, None);
        self.local_ip = local_ip;
        result
    }

    /// The core calls this for `Event::Closed`. Returns `None` when `session`
    /// is not the NP session. Else it returns the `tryReconnect` flag.
    ///
    /// PDB: `NPSessionHandler::OnClose` (SmartCouponDaemon 0x4BC0). The core
    /// then runs its `NPMessageHandler::OnClose` work (for example
    /// [`Self::release_all`]).
    pub fn on_close(&mut self, session: SessionId) -> Option<bool> {
        let try_reconnect = self.channel.raw_channel().is_some_and(|raw| raw.reconnect());
        if !self.channel.on_close(session) {
            return None;
        }
        tracing::error!("[np], session-closed, disconnected to np game gateway");
        if !try_reconnect {
            self.ping_run = false;
        }
        tracing::error!(session = %session, "[np-session-handler], closed");
        Some(try_reconnect)
    }

    /// Ends all open transactions. Calls `expire` for each context.
    ///
    /// PDB: `NPTransactionRegistry::ReleaseAll` (SmartCouponDaemon 0x48B0).
    pub fn release_all(&mut self, expire: impl FnMut(T)) {
        self.tran_registry.release_all(expire);
    }

    /// The core calls this for `Event::Timer` with the ping token.
    ///
    /// PDB: `NPPing::HandleEvent` (SmartCouponDaemon 0x4490). When the ping runs,
    /// it sends `COMMAND_PING` and sets the timer again.
    pub fn on_ping_timer<M, J>(&mut self, out: &mut Outbox<M, J>, now: Millis) {
        if !self.ping_run {
            return;
        }
        let mut msg = StsRequest {
            command: ECommand::PING,
            message_type: EMessageType::Request,
            txn_id: 0,
            body: StsBody::Ping,
        };
        let _ = self.send_msg(out, &mut msg, false, None);
        out.set_timer(self.ping_token, now + NP_PING_INTERVAL_MS);
    }

    /// Sends one message.
    ///
    /// PDB: `NPChannel::SendMsg` (SmartCouponDaemon 0x53D0).
    ///
    /// | Case | Result |
    /// | --- | --- |
    /// | Not connected | `false` |
    /// | `response` and a request, register fails | `false` |
    /// | The codec refuses the message | `true` (as the C++), nothing is sent |
    /// | Else | `true`, packets of at most 3998 bytes |
    ///
    /// For `response = true` the function sets `msg.txn_id` and keeps
    /// `context` until the response comes or the session closes.
    // BUG(fixed): 0x53D0: the session reference leaks when the session is
    // not connected at the send. Fix: no reference counts. Client sees: same.
    // BUG(fixed): 0x53D0: when the codec refuses the message, the open
    // transaction stays until the session closes. Fix: release it at once.
    // Client sees: same. The caller still gets `true`.
    pub fn send_msg<M, J>(
        &mut self,
        out: &mut Outbox<M, J>,
        msg: &mut StsRequest<'_, S::Body>,
        response: bool,
        context: Option<T>,
    ) -> bool {
        let Some(session) = self.channel.session().filter(|_| self.channel.is_connected()) else {
            tracing::error!("[np], send fail; not connected session");
            return false;
        };
        let mut registered = None;
        if response && msg.message_type == EMessageType::Request {
            let Some(txn_id) = self.tran_registry.register(msg.command, context) else {
                tracing::error!("== CRASH == [np], register transaction failed");
                return false;
            };
            msg.txn_id = txn_id;
            registered = Some(txn_id);
        }
        self.buffer.clear();
        let mut err = self.sts.build(msg, &mut self.buffer);
        if err == EStsMsgError::SUCCESS && self.buffer.len() > NP_BUILD_BUFFER_SIZE {
            err = EStsMsgError::BUFFER_SIZE_IS_NOT_ENOUGH;
        }
        if err != EStsMsgError::SUCCESS {
            tracing::error!(error_code = err.0, "[np], build sts msg failed");
            if !Self::check_lib_error(err) {
                tracing::error!(
                    error_code = err.0,
                    "== CRASH == [np], critical sts msg lib error occurs"
                );
            }
            if let Some(txn_id) = registered {
                self.tran_registry.release(txn_id);
            }
            return true;
        }
        // PDB: the packet loop of `NPChannel::sendMsg` (0x53D0): `size` = 2 + the bytes.
        for chunk in self.buffer.chunks(NP_PACKET_BODY_MAX) {
            if out.send_raw(session, chunk).is_err() {
                tracing::error!("[np], send fail; packet overflow");
                break;
            }
        }
        tracing::debug!(
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            r#type = msg.message_type as u8,
            "[np], sts msg sent"
        );
        true
    }

    /// PDB: `NPChannel::checkLibError` (SmartCouponDaemon 0x5D50).
    /// False for the two errors that the C++ reports as critical.
    #[must_use]
    pub fn check_lib_error(err: EStsMsgError) -> bool {
        !matches!(
            err,
            EStsMsgError::WRONG_MESSAGE_BODY | EStsMsgError::WRONG_KEY_DATA
        )
    }

    /// Gives the bytes of one received packet to the codec.
    ///
    /// PDB: `NPChannel::handlePacket` (SmartCouponDaemon 0x57D0), first part.
    /// `body` is the body of the contract frame: the bytes after the `size` field
    /// (C++ `&packet->CurHeader[1]`, `CurHeader->size - 2` bytes).
    pub fn handle_packet(&mut self, body: &[u8]) {
        tracing::debug!(size = body.len(), "[np], recvd");
        self.sts.write_receive_data(body);
    }

    /// Returns the next full message, or `None` when the codec has no more.
    ///
    /// PDB: `NPChannel::handlePacket` (SmartCouponDaemon 0x57D0), the parse loop.
    ///
    /// - A parse error is logged and skipped.
    /// - A complete response releases its transaction and gives the context.
    /// - A response that is not complete keeps the transaction and gives a copy of the context.
    /// - A response with an unknown transaction id is logged and dropped.
    ///
    /// The core gives each message to its `NPMessageHandler::HandleMessage`.
    /// When that returns false, call [`Self::handle_message_failed`].
    pub fn poll_message(&mut self) -> Option<NpReceived<S::Message, T>> {
        let mut errors = 0u32;
        loop {
            let registry = &self.tran_registry;
            let msg = match self
                .sts
                .parse(&|txn_id| registry.find(txn_id).map(|item| item.cmd))
            {
                StsParse::None => return None,
                StsParse::Message(msg) => msg,
                StsParse::Error(err) => {
                    tracing::error!(error = err.0, "[np], parse failed");
                    errors += 1;
                    if errors >= NP_PARSE_ERROR_MAX {
                        return None;
                    }
                    continue;
                }
            };
            let (cmd, txn_id, message_type) = (msg.command(), msg.transaction_id(), msg.message_type());
            tracing::debug!(
                np_tid = txn_id,
                cmd = cmd.0,
                r#type = message_type as u8,
                "[np], sts msg received"
            );
            let mut context = None;
            if message_type == EMessageType::Response {
                if msg.complete() {
                    context = self.tran_registry.release(txn_id).and_then(|item| item.context);
                } else {
                    let Some(item) = self.tran_registry.find(txn_id) else {
                        tracing::error!(
                            np_tid = txn_id,
                            cmd = cmd.0,
                            r#type = 2,
                            "== CRASH == [np], handle sts msg failed; not registered response msg; txn id not found"
                        );
                        continue;
                    };
                    context.clone_from(&item.context);
                }
            }
            return Some(NpReceived { msg, context });
        }
    }

    /// Writes the log line for a message that the core handler refused.
    ///
    /// PDB: `NPChannel::handlePacket` (SmartCouponDaemon 0x57D0), log line 578.
    pub fn handle_message_failed(msg: &S::Message) {
        tracing::error!(
            np_tid = msg.transaction_id(),
            cmd = msg.command().0,
            r#type = msg.message_type() as u8,
            "[np], handle sts msg failed"
        );
    }

    /// PDB: `SharedChannel::IsConnected` (SmartCouponDaemon 0x67B0).
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.channel.is_connected()
    }

    /// The NP session, when there is one.
    #[must_use]
    pub fn session(&self) -> Option<SessionId> {
        self.channel.session()
    }

    /// The shared channel part. PDB: `SharedChannel` base class.
    #[must_use]
    pub const fn channel(&self) -> &SharedChannel {
        &self.channel
    }

    /// The shared channel part, for `Close` and `StopReconnect`.
    pub const fn channel_mut(&mut self) -> &mut SharedChannel {
        &mut self.channel
    }

    /// PDB: `NPChannel::_tranRegistry`.
    #[must_use]
    pub const fn tran_registry(&self) -> &NpTransactionRegistry<T> {
        &self.tran_registry
    }

    /// PDB: `NPPing::_run`.
    #[must_use]
    pub const fn ping_run(&self) -> bool {
        self.ping_run
    }

    /// The codec.
    pub const fn sts_mut(&mut self) -> &mut S {
        &mut self.sts
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use contract::testing::session;
    use contract::{Action, ActionRef};

    use super::*;

    /// A received message of the test codec.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Msg {
        command: ECommand,
        txn: u32,
        message_type: EMessageType,
        complete: bool,
    }

    impl StsMessage for Msg {
        fn command(&self) -> ECommand {
            self.command
        }
        fn transaction_id(&self) -> u32 {
            self.txn
        }
        fn message_type(&self) -> EMessageType {
            self.message_type
        }
        fn complete(&self) -> bool {
            self.complete
        }
    }

    /// Wire form of the test codec, one record of 8 bytes:
    /// `[type: u8][complete: u8][error: u8][0][txn: u32]`.
    /// A response gets its command from the dispatcher.
    #[derive(Debug, Default)]
    struct FakeSts {
        init: Option<(u32, String)>,
        init_ok: bool,
        build_result: Option<EStsMsgError>,
        recv: VecDeque<u8>,
        built: Vec<(ECommand, u32, String)>,
    }

    impl IStsMsg for FakeSts {
        type Body = usize;
        type Message = Msg;

        fn initialize(&mut self, program_id: u32, game_code: &str) -> bool {
            self.init = Some((program_id, game_code.to_owned()));
            self.recv.clear();
            self.init_ok
        }

        fn build(&mut self, request: &StsRequest<'_, usize>, buffer: &mut Vec<u8>) -> EStsMsgError {
            if let Some(err) = self.build_result {
                return err;
            }
            let (text, size) = match request.body {
                StsBody::InitialConnect { ip_address } => (ip_address.to_owned(), 8),
                StsBody::Ping => ("ping".to_owned(), 8),
                StsBody::Service(size) => ("service".to_owned(), size),
            };
            self.built.push((request.command, request.txn_id, text));
            buffer.extend((0..size).map(|i| i.to_le_bytes()[0]));
            EStsMsgError::SUCCESS
        }

        fn write_receive_data(&mut self, data: &[u8]) {
            self.recv.extend(data);
        }

        fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<Msg> {
            if self.recv.len() < 8 {
                return StsParse::None;
            }
            let r: Vec<u8> = self.recv.drain(..8).collect();
            if r[2] != 0 {
                return StsParse::Error(EStsMsgError(i32::from(r[2])));
            }
            let txn = u32::from_le_bytes([r[4], r[5], r[6], r[7]]);
            let message_type = match r[0] {
                1 => EMessageType::Request,
                2 => EMessageType::Response,
                3 => EMessageType::Notify,
                _ => EMessageType::None,
            };
            let command = cmd_dispatcher(txn).unwrap_or(ECommand(0));
            StsParse::Message(Msg {
                command,
                txn,
                message_type,
                complete: r[1] != 0,
            })
        }
    }

    fn record(message_type: u8, complete: bool, error: u8, txn: u32) -> Vec<u8> {
        let mut v = vec![message_type, u8::from(complete), error, 0];
        v.extend(txn.to_le_bytes());
        v
    }

    type Out = Outbox<(), ()>;
    type Ch = NpChannel<FakeSts, u64>;

    const PING: TimerToken = TimerToken(77);
    const LINK: LinkId = LinkId(1);

    #[derive(Debug, PartialEq, Eq)]
    enum Rec {
        Send(usize),
        Timer(u64),
        Other(String),
    }

    fn drain(out: &mut Out) -> Vec<Rec> {
        let mut v = Vec::new();
        out.drain_with(|a| {
            v.push(match a {
                ActionRef::Send { frame, .. } => {
                    // The frame is `[size][STS bytes]`. The record is the number of STS bytes.
                    let size = usize::from(u16::from_le_bytes([frame[0], frame[1]]));
                    assert_eq!(size, frame.len());
                    Rec::Send(size - 2)
                }
                ActionRef::Other(Action::SetTimer { token, at }) if token == PING => Rec::Timer(at.0),
                ActionRef::Other(a) => Rec::Other(format!("{a:?}")),
            });
        });
        v
    }

    fn connected() -> (Ch, Out) {
        let mut out = Out::new();
        let mut ch = Ch::new(
            FakeSts {
                init_ok: true,
                ..FakeSts::default()
            },
            PING,
        );
        assert!(ch.setup(302, "bns", "10.0.0.5"));
        assert!(ch.initialize());
        assert!(ch.connect(&mut out, 1, LINK, true));
        assert!(ch.on_connect(&mut out, Millis(100), LINK, session(9), true));
        drain(&mut out);
        (ch, out)
    }

    fn feed(ch: &mut Ch, bytes: &[u8]) {
        ch.handle_packet(bytes);
    }

    fn service(command: ECommand, size: usize) -> StsRequest<'static, usize> {
        StsRequest {
            command,
            message_type: EMessageType::Request,
            txn_id: 0,
            body: StsBody::Service(size),
        }
    }

    #[test]
    fn setup_invalid_program_id() {
        let mut ch = Ch::new(FakeSts::default(), PING);
        assert!(!ch.setup(0, "bns", ""));
        assert!(!ch.setup(1, "ninechars", ""));
        assert!(!ch.initialize());
        assert!(ch.setup(1, "bnsprog", ""));
    }

    #[test]
    fn initialize_already_initialized() {
        let mut ch = Ch::new(FakeSts::default(), PING);
        ch.setup(1, "bns", "");
        assert!(ch.initialize());
        assert!(!ch.initialize());
        ch.cleanup();
        assert!(!ch.initialize());
    }

    #[test]
    fn connect_needs_initialize_and_refuses_second() {
        let mut out = Out::new();
        let mut ch = Ch::new(FakeSts::default(), PING);
        assert!(!ch.connect(&mut out, 1, LINK, true));
        ch.setup(1, "bns", "");
        ch.initialize();
        assert!(ch.connect(&mut out, 1, LINK, true));
        assert!(!ch.connect(&mut out, 1, LINK, true));
        assert_eq!(drain(&mut out), [Rec::Other("Connect(LinkId(1))".into())]);
    }

    #[test]
    fn on_connect_sends_initial_connect_and_starts_ping() {
        let mut out = Out::new();
        let mut ch = Ch::new(
            FakeSts {
                init_ok: true,
                ..FakeSts::default()
            },
            PING,
        );
        ch.setup(302, "bns", "10.0.0.5");
        ch.initialize();
        ch.connect(&mut out, 1, LINK, true);
        drain(&mut out);
        assert!(ch.on_connect(&mut out, Millis(100), LINK, session(9), true));
        assert_eq!(drain(&mut out), [Rec::Send(8), Rec::Timer(30_100)]);
        assert_eq!(ch.sts_mut().init, Some((302, "bns".to_owned())));
        assert_eq!(
            ch.sts_mut().built,
            [(ECommand::INITIAL_CONNECT, 0, "10.0.0.5".to_owned())]
        );
        assert!(ch.is_connected() && ch.ping_run());
        assert_eq!(ch.session(), Some(session(9)));
    }

    #[test]
    fn on_connect_reconnect_does_not_start_second_ping() {
        let (mut ch, mut out) = connected();
        assert_eq!(ch.on_close(session(9)), Some(true));
        assert!(ch.ping_run());
        assert!(ch.on_connect(&mut out, Millis(500), LINK, session(10), false));
        assert_eq!(drain(&mut out), [Rec::Send(8)]);
    }

    #[test]
    fn on_connect_sts_initialize_fail() {
        let mut out = Out::new();
        let mut ch = Ch::new(FakeSts::default(), PING);
        ch.setup(302, "bns", "");
        ch.initialize();
        ch.connect(&mut out, 1, LINK, true);
        drain(&mut out);
        assert!(!ch.on_connect(&mut out, Millis(0), LINK, session(9), true));
        assert!(drain(&mut out).is_empty());
        assert!(!ch.ping_run());
    }

    #[test]
    fn on_connect_other_link() {
        let (mut ch, mut out) = connected();
        assert!(!ch.on_connect(&mut out, Millis(0), LinkId(5), session(3), true));
        assert_eq!(ch.session(), Some(session(9)));
    }

    #[test]
    fn on_close_other_session() {
        let (mut ch, _) = connected();
        assert_eq!(ch.on_close(session(1)), None);
        assert!(ch.is_connected());
    }

    #[test]
    fn on_close_without_reconnect_stops_ping() {
        let (mut ch, mut out) = connected();
        ch.channel_mut().stop_reconnect(&mut out);
        drain(&mut out);
        assert_eq!(ch.on_close(session(9)), Some(false));
        assert!(!ch.ping_run());
        ch.on_ping_timer(&mut out, Millis(30_100));
        assert!(drain(&mut out).is_empty());
    }

    #[test]
    fn np_ping_on_timer_sends_ping_and_sets_timer() {
        let (mut ch, mut out) = connected();
        ch.on_ping_timer(&mut out, Millis(30_100));
        assert_eq!(drain(&mut out), [Rec::Send(8), Rec::Timer(60_100)]);
        assert_eq!(
            ch.sts_mut().built.last(),
            Some(&(ECommand::PING, 0, "ping".to_owned()))
        );
        assert!(ch.tran_registry().is_empty());
    }

    #[test]
    fn np_ping_on_timer_not_connected_keeps_timer() {
        let (mut ch, mut out) = connected();
        ch.on_close(session(9));
        ch.on_ping_timer(&mut out, Millis(30_100));
        assert_eq!(drain(&mut out), [Rec::Timer(60_100)]);
    }

    #[test]
    fn send_msg_not_connected() {
        let mut out = Out::new();
        let mut ch = Ch::new(FakeSts::default(), PING);
        let mut msg = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        assert!(!ch.send_msg(&mut out, &mut msg, true, Some(1)));
        assert!(ch.tran_registry().is_empty());
        assert!(out.is_empty());
    }

    #[test]
    fn send_msg_registers_transaction() {
        let (mut ch, mut out) = connected();
        let mut msg = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        assert!(ch.send_msg(&mut out, &mut msg, true, Some(0xAB)));
        assert_eq!(msg.txn_id, 1);
        assert_eq!(
            ch.tran_registry().find(1),
            Some(&NpTransactionItem {
                cmd: ECommand::SRV_REWARDBROKER_EVENT_NOTI,
                context: Some(0xAB)
            })
        );
        assert_eq!(drain(&mut out), [Rec::Send(10)]);
        let mut second = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        ch.send_msg(&mut out, &mut second, true, None);
        assert_eq!(second.txn_id, 2);
    }

    #[test]
    fn send_msg_without_response_has_no_transaction() {
        let (mut ch, mut out) = connected();
        let mut msg = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        assert!(ch.send_msg(&mut out, &mut msg, false, Some(1)));
        assert_eq!(msg.txn_id, 0);
        assert!(ch.tran_registry().is_empty());
        let mut notify = StsRequest {
            message_type: EMessageType::Notify,
            ..service(ECommand(5), 10)
        };
        assert!(ch.send_msg(&mut out, &mut notify, true, Some(1)));
        assert!(ch.tran_registry().is_empty());
    }

    #[test]
    fn send_msg_splits_at_the_packet_body_max() {
        let (mut ch, mut out) = connected();
        for (size, want) in [
            (1, vec![1]),
            (3998, vec![3998]),
            (3999, vec![3998, 1]),
            (8000, vec![3998, 3998, 4]),
        ] {
            let mut msg = service(ECommand(5), size);
            assert!(ch.send_msg(&mut out, &mut msg, false, None));
            let got: Vec<usize> = drain(&mut out)
                .into_iter()
                .map(|r| match r {
                    Rec::Send(n) => n,
                    other => panic!("{other:?}"),
                })
                .collect();
            assert_eq!(got, want, "size {size}");
        }
    }

    #[test]
    fn send_msg_build_fail_returns_true_and_releases() {
        let (mut ch, mut out) = connected();
        for err in [EStsMsgError::WRONG_PARAMETERS, EStsMsgError::WRONG_MESSAGE_BODY] {
            ch.sts_mut().build_result = Some(err);
            let mut msg = service(ECommand(5), 10);
            assert!(ch.send_msg(&mut out, &mut msg, true, Some(1)));
            assert!(out.is_empty());
            assert!(ch.tran_registry().is_empty());
        }
    }

    #[test]
    fn send_msg_buffer_size_is_not_enough() {
        let (mut ch, mut out) = connected();
        let mut msg = service(ECommand(5), NP_BUILD_BUFFER_SIZE + 1);
        assert!(ch.send_msg(&mut out, &mut msg, false, None));
        assert!(out.is_empty());
    }

    #[test]
    fn check_lib_error_critical_codes() {
        assert!(!Ch::check_lib_error(EStsMsgError::WRONG_MESSAGE_BODY));
        assert!(!Ch::check_lib_error(EStsMsgError::WRONG_KEY_DATA));
        assert!(Ch::check_lib_error(EStsMsgError::FAIL));
        assert!(Ch::check_lib_error(EStsMsgError::DECRYPT_FAILED));
    }

    #[test]
    fn handle_packet_complete_response_releases_transaction() {
        let (mut ch, mut out) = connected();
        let mut msg = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        ch.send_msg(&mut out, &mut msg, true, Some(0xAB));
        feed(&mut ch, &record(2, true, 0, 1));
        let got = ch.poll_message().unwrap();
        assert_eq!(got.context, Some(0xAB));
        assert_eq!(got.msg.command, ECommand::SRV_REWARDBROKER_EVENT_NOTI);
        assert!(ch.tran_registry().is_empty());
        assert!(ch.poll_message().is_none());
        Ch::handle_message_failed(&got.msg);
    }

    #[test]
    fn handle_packet_partial_response_keeps_transaction() {
        let (mut ch, mut out) = connected();
        let mut msg = service(ECommand::SRV_REWARDBROKER_EVENT_NOTI, 10);
        ch.send_msg(&mut out, &mut msg, true, Some(0xAB));
        feed(&mut ch, &record(2, false, 0, 1));
        assert_eq!(ch.poll_message().unwrap().context, Some(0xAB));
        assert_eq!(ch.tran_registry().len(), 1);
    }

    #[test]
    fn handle_packet_partial_response_txn_not_found_is_dropped() {
        let (mut ch, _) = connected();
        let mut bytes = record(2, false, 0, 55);
        bytes.extend(record(3, false, 0, 0));
        feed(&mut ch, &bytes);
        let got = ch.poll_message().unwrap();
        assert_eq!(got.msg.message_type, EMessageType::Notify);
        assert_eq!(got.context, None);
    }

    #[test]
    fn handle_packet_complete_response_txn_not_found_has_no_context() {
        let (mut ch, _) = connected();
        feed(&mut ch, &record(2, true, 0, 55));
        let got = ch.poll_message().unwrap();
        assert_eq!((got.msg.txn, got.context), (55, None));
    }

    #[test]
    fn handle_packet_parse_error_is_skipped() {
        let (mut ch, _) = connected();
        let mut bytes = record(0, false, 9, 0);
        bytes.extend(record(1, false, 0, 7));
        feed(&mut ch, &bytes);
        assert_eq!(ch.poll_message().unwrap().msg.txn, 7);
    }

    #[test]
    fn handle_packet_parse_error_limit() {
        let (mut ch, _) = connected();
        let mut bytes = Vec::new();
        for _ in 0..NP_PARSE_ERROR_MAX {
            bytes.extend(record(0, false, 9, 0));
        }
        bytes.extend(record(1, false, 0, 7));
        feed(&mut ch, &bytes);
        assert!(ch.poll_message().is_none());
        assert_eq!(ch.poll_message().unwrap().msg.txn, 7);
    }

    #[test]
    fn handle_packet_message_over_two_packets() {
        let (mut ch, _) = connected();
        let bytes = record(3, false, 0, 4);
        feed(&mut ch, &bytes[..5]);
        assert!(ch.poll_message().is_none());
        feed(&mut ch, &bytes[5..]);
        assert_eq!(ch.poll_message().unwrap().msg.txn, 4);
    }

    #[test]
    fn release_all_expires_each_context() {
        let (mut ch, mut out) = connected();
        for (context, response) in [(Some(10), true), (None, true), (Some(30), true)] {
            let mut msg = service(ECommand(5), 10);
            ch.send_msg(&mut out, &mut msg, response, context);
        }
        let mut expired = Vec::new();
        ch.release_all(|c| expired.push(c));
        assert_eq!(expired, [10, 30]);
        assert!(ch.tran_registry().is_empty());
    }

    #[test]
    fn np_transaction_registry_new_is_empty_and_starts_at_one() {
        let mut reg = NpTransactionRegistry::<u8>::default();
        assert!(reg.is_empty());
        assert_eq!(reg.find(0), None);
        assert_eq!(reg.register(ECommand::PING, None), Some(1));
    }

    #[test]
    fn np_transaction_registry_register_skips_zero_and_duplicate() {
        let mut reg = NpTransactionRegistry::<u8> {
            seed: u32::MAX - 1,
            items: BTreeMap::new(),
        };
        assert_eq!(reg.register(ECommand(1), None), Some(u32::MAX));
        assert_eq!(reg.register(ECommand(1), Some(2)), Some(1));
        reg.seed = u32::MAX - 1;
        assert_eq!(reg.register(ECommand(1), None), None);
        assert_eq!(reg.release(1).and_then(|i| i.context), Some(2));
        assert!(reg.release(1).is_none());
        assert_eq!(reg.len(), 1);
    }
}
