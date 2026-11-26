//! PDB: `MarketDealerDaemon`, `MarketDealerConfig` (MarketDealerDaemon.h).
//! The service type, its config, messages and jobs.
//!
//! One shard, the home shard ([`HOME_SHARD`]), owns all market state. The
//! other shards forward their session events to it. `STYLE.md` (R4)
//! gives the reason.

use std::collections::VecDeque;

use bloodlib::session_map::SessionMap;

use contract::{
    Action, Address, CloseMode, Command, Cx, Encode, Event, ListenerId, Origin, Service, SessionId, ShardId,
    ShardInfo, TimerToken, Writer, wire::MAX_BODY,
};

use crate::agent_channel::{AgentChannel, AgentChannelManager, CONNECTION_MARKET_AGENT};
use crate::delivery_context::DeliveryContextManager;
use crate::error::HandlerError;
use crate::manager_channel::ManagerChannel;
use crate::market_db::{DbCall, DbDone, DbOut};
use crate::sale_context::{SaleContextManager, SaleTimeContextManager};
use crate::{bid_jobs, purchase_jobs, retrieve_jobs, sale_jobs};
use proto::fragment::{FragmentPacket, FragmentPacketConcatenater};

/// PDB: `AGENT_PORT_ID`. The host opens `agent-listen-port` with this id.
pub const AGENT_PORT_ID: ListenerId = ListenerId(1);
/// PDB: `MANAGER_PORT_ID`. The host opens `manager-listen-port` with this id.
pub const MANAGER_PORT_ID: ListenerId = ListenerId(2);

/// LIFT: no PDB name. The shard that owns the market state.
pub const HOME_SHARD: ShardId = ShardId(0);

/// PDB: `TimerClass` 1 (`TimeoutTimer`), `TimerId` 0. Token layout:
/// `(TimerClass << 32) | TimerId`.
pub const TIMEOUT_TIMER: TimerToken = TimerToken(1 << 32);
/// PDB: `TimerClass` 2 (`DeliveryTimer`), `TimerId` 0.
pub const DELIVERY_TIMER: TimerToken = TimerToken(2 << 32);

/// LIFT: no PDB name. The largest count of requests that wait for a busy
/// context. A request over the limit closes its session.
pub const MAX_DEFERRED: usize = 4096;

/// PDB: `MarketDealerConfig`. The host fills this struct from the config
/// file (the parser is in `shared`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketDealerConfig {
    /// PDB: `_rootPath`.
    pub root_path: String,
    /// PDB: `_logPath`.
    pub log_path: String,
    /// PDB: `_dataPath`.
    pub data_path: String,
    /// PDB: `_certFile`. A path; the host reads the file.
    pub cert_file: String,
    /// PDB: `_workerThreadCount`.
    pub worker_thread_count: i32,
    /// PDB: `_maxAgentSessionCount`.
    pub max_agent_session_count: i32,
    /// PDB: `_dumpType`.
    pub dump_type: i32,
    /// PDB: `_timeoutCheckInterval`. Seconds.
    pub timeout_check_interval: i32,
    /// PDB: `_deliveryCheckInterval`. Seconds.
    pub delivery_check_interval: i32,
    /// PDB: `_agentListenPort`.
    pub agent_listen_port: i32,
    /// PDB: `_managerListenPort`.
    pub manager_listen_port: i32,
    /// PDB: `_serviceWorldId`.
    pub service_world_id: i32,
    /// PDB: `_ruleResetTime`.
    pub rule_reset_time: i32,
    /// PDB: `_concurrentSaleCount`.
    pub concurrent_sale_count: i32,
    /// PDB: `_accumulatedSaleCount`.
    pub accumulated_sale_count: i32,
    /// PDB: `_concurrentBidCount`.
    pub concurrent_bid_count: i32,
    /// PDB: `_bidPriceUnitRatio`.
    pub bid_price_unit_ratio: i32,
    /// PDB: `_searchPageSize`.
    pub search_page_size: i32,
}

/// The config of the service: plain data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// PDB: `MarketDealerDaemon::_config`.
    pub market_dealer: MarketDealerConfig,
    /// ❓ The marketdealer packet version of the agent hello. The agent
    /// hello handler is not in the lift (card 14).
    pub marketdealer_packet_version: i16,
    /// ❓ The economy common packet version of the agent hello. The manager
    /// hello uses 10.
    pub economy_common_packet_version: i16,
}

/// The messages between the shards, and the job results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// To the home shard: a session of an other shard is open.
    Accepted {
        /// The session.
        session: SessionId,
        /// The port of the session.
        listener: ListenerId,
    },
    /// To the home shard: a packet of a session of an other shard.
    Packet {
        /// The session.
        session: SessionId,
        /// The command id.
        cmd: u16,
        /// The bytes after the command id.
        body: Box<[u8]>,
    },
    /// To the home shard: a session of an other shard is closed.
    Closed {
        /// The session.
        session: SessionId,
    },
    /// From the home shard: send this frame to the session.
    Deliver {
        /// The session.
        session: SessionId,
        /// The command id.
        cmd: u16,
        /// The bytes after the command id.
        body: Box<[u8]>,
    },
    /// From the home shard: close the session.
    CloseSession {
        /// The session.
        session: SessionId,
    },
    /// The result of a [`Job::Db`].
    Db(Box<DbDone>),
}

/// The blocking work of the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// One DB step. See [`crate::market_db`].
    Db(DbCall),
}

/// The type of the handler context.
pub type MdCx<'a> = Cx<'a, Msg, Job>;

/// LIFT: no PDB name. What a handler did with a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    /// The request is done, or its DB job is on the way.
    Done,
    /// A context of the request is busy (the C++ thread waits on the
    /// context lock here). The dispatch keeps the request and runs it again
    /// when a DB job ends.
    Busy,
}

/// LIFT: no PDB name. The channel of a session after the hello.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// PDB: `AgentChannel`.
    Agent(AgentChannel),
    /// PDB: `ManagerChannel`.
    Manager(ManagerChannel),
}

/// LIFT: no PDB name. The state of one session on the home shard.
#[derive(Debug)]
pub(crate) struct SessionState {
    pub(crate) listener: ListenerId,
    pub(crate) channel: Option<Channel>,
    pub(crate) concatenater: FragmentPacketConcatenater,
}

/// A request that waits for a busy context.
#[derive(Debug)]
struct Deferred {
    session: SessionId,
    cmd: u16,
    body: Box<[u8]>,
}

/// PDB: `MarketDealerDaemon`.
#[derive(Debug)]
pub struct MarketDealerDaemon {
    /// PDB: `_config`.
    pub(crate) config: MarketDealerConfig,
    pub(crate) marketdealer_packet_version: i16,
    pub(crate) economy_common_packet_version: i16,
    /// PDB: `_saleContextManager`.
    pub(crate) sale_context_manager: SaleContextManager,
    /// PDB: `_saleTimeContextManager`.
    pub(crate) sale_time_context_manager: SaleTimeContextManager,
    /// PDB: `_deliveryContextManager`.
    pub(crate) delivery_context_manager: DeliveryContextManager,
    /// PDB: `_agentChannelManager`.
    pub(crate) agent_channel_manager: AgentChannelManager,
    // LIFT: no PDB name. The state that the C++ keeps behind `Session*`.
    pub(crate) sessions: SessionMap<SessionState>,
    deferred: VecDeque<Deferred>,
    /// `true` after the start load.
    loaded: bool,
    /// PDB: the stop states of the daemon (`TimeoutTimer::HandleEvent` 0x319d0).
    pub(crate) stopping: bool,
    /// The report packet of `Postman::DeliverPost`. One value: the buffers keep their capacity.
    pub(crate) fragment: FragmentPacket,
    /// The UTF-16LE bytes of one text of a packet.
    pub(crate) scratch: Vec<u8>,
}

impl Service for MarketDealerDaemon {
    type Config = Config;
    type Msg = Msg;
    type Job = Job;

    fn new(config: &Config, _shard: ShardInfo) -> Self {
        Self {
            config: config.market_dealer.clone(),
            marketdealer_packet_version: config.marketdealer_packet_version,
            economy_common_packet_version: config.economy_common_packet_version,
            sale_context_manager: SaleContextManager::default(),
            sale_time_context_manager: SaleTimeContextManager::default(),
            delivery_context_manager: DeliveryContextManager::default(),
            agent_channel_manager: AgentChannelManager::default(),
            sessions: SessionMap::new(),
            deferred: VecDeque::new(),
            loaded: false,
            stopping: false,
            fragment: FragmentPacket::default(),
            scratch: Vec::new(),
        }
    }

    fn handle(&mut self, cx: &mut MdCx<'_>, event: Event<'_, Msg>) {
        let home = cx.shard.id == HOME_SHARD;
        match event {
            Event::Start => {
                if home {
                    // ❓ The app init is not in the lift (card 15). The load
                    // order follows `MarketDB.cpp`.
                    cx.job(Job::Db(DbCall::Load));
                }
            }
            Event::Accepted {
                session, listener, ..
            } => {
                if home {
                    self.on_accept(session, listener);
                } else {
                    cx.post(Address::Shard(HOME_SHARD), Msg::Accepted { session, listener });
                }
            }
            Event::Packet { session, frame } => {
                if home {
                    self.packet_handler(cx, session, frame.cmd, frame.body);
                } else {
                    let msg = Msg::Packet {
                        session,
                        cmd: frame.cmd,
                        body: frame.body.into(),
                    };
                    cx.post(Address::Shard(HOME_SHARD), msg);
                }
            }
            Event::Closed { session, .. } => {
                if home {
                    self.on_close(session);
                } else {
                    cx.post(Address::Shard(HOME_SHARD), Msg::Closed { session });
                }
            }
            Event::Timer { token } => self.on_timer(cx, token),
            Event::Message { from, msg } => self.on_message(cx, from, msg),
            Event::Stop => self.stopping = true,
            // PDB: `OnConnect` gives `false` on the two ports. The daemon
            // makes no connection.
            Event::Connected { session, .. } => cx.close(session, CloseMode::Abort),
            Event::ConnectFailed { .. } => {}
        }
    }
}

impl MarketDealerDaemon {
    /// LIFT: no PDB name. The entry for `Event::Message`.
    fn on_message(&mut self, cx: &mut MdCx<'_>, from: Origin, msg: Msg) {
        let home = cx.shard.id == HOME_SHARD;
        match msg {
            Msg::Accepted { session, listener } if home => self.on_accept(session, listener),
            Msg::Packet { session, cmd, body } if home => self.packet_handler(cx, session, cmd, &body),
            Msg::Closed { session } if home => self.on_close(session),
            Msg::Deliver { session, cmd, body } if session.shard() == cx.shard.id => {
                if let Err(error) = cx.out.send_with(session, cmd, |w| w.put(&body).map(|_| ())) {
                    tracing::error!(%session, cmd, %error, "[md], deliver; send failed");
                }
            }
            Msg::CloseSession { session } if session.shard() == cx.shard.id => {
                cx.close(session, CloseMode::Graceful);
            }
            Msg::Db(done) if home && from == Origin::Job => self.on_db_done(cx, *done),
            other => tracing::warn!(?from, ?other, "[md], message for an other shard"),
        }
    }

    /// PDB: `AgentSessionHandler::OnAccept` and `ManagerSessionHandler::OnAccept`.
    fn on_accept(&mut self, session: SessionId, listener: ListenerId) {
        tracing::debug!(%session, port = listener.0, "[md], OnAccept");
        self.sessions.insert(
            session,
            SessionState {
                listener,
                channel: None,
                concatenater: FragmentPacketConcatenater::new(),
            },
        );
    }

    /// PDB: `AgentSessionHandler::OnClose` and `ManagerSessionHandler::OnClose`.
    fn on_close(&mut self, session: SessionId) {
        tracing::debug!(%session, "[md], OnClose");
        if let Some(state) = self.sessions.remove(session)
            && let Some(Channel::Agent(channel)) = state.channel
            && channel.connection_type == CONNECTION_MARKET_AGENT
        {
            self.agent_channel_manager.remove_market_agent_channel(session);
        }
        self.deferred.retain(|deferred| deferred.session != session);
    }

    /// LIFT: no PDB name. Sets the channel of a session after a good hello.
    pub(crate) fn set_channel(&mut self, session: SessionId, channel: Channel) -> Result<(), HandlerError> {
        let state = self
            .sessions
            .get_mut(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        state.channel = Some(channel);
        Ok(())
    }

    /// LIFT: no PDB name. The entry for a packet on the home shard. A
    /// handler error closes the session, as `PacketHandler` = `false` does.
    fn packet_handler(&mut self, cx: &mut MdCx<'_>, session: SessionId, cmd: u16, body: &[u8]) {
        if !self.loaded {
            // The C++ opens the ports after the load. The core keeps the
            // early packets.
            self.defer(cx, session, cmd, body);
            return;
        }
        match self.dispatch(cx, session, cmd, body) {
            Ok(Handled::Done) => {}
            Ok(Handled::Busy) => self.defer(cx, session, cmd, body),
            Err(error) => {
                tracing::error!(%session, cmd, %error, "[md], packet handler failed");
                self.close_session(cx, session);
            }
        }
    }

    /// LIFT: no PDB name. Calls the packet handler of the port.
    fn dispatch(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        cmd: u16,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        let state = self
            .sessions
            .get(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        match (state.listener, state.channel) {
            (MANAGER_PORT_ID, channel) => {
                self.manager_packet_handler(cx, session, channel.is_some(), cmd, body)
            }
            (AGENT_PORT_ID, None) => self.agent_packet_handler(cx, session, None, cmd, body),
            (AGENT_PORT_ID, Some(Channel::Agent(channel))) => {
                self.agent_packet_handler(cx, session, Some(channel), cmd, body)
            }
            _ => Err(HandlerError::Rejected("session on an unknown port")),
        }
    }

    /// LIFT: no PDB name. Keeps a request for a later run.
    pub(crate) fn defer(&mut self, cx: &mut MdCx<'_>, session: SessionId, cmd: u16, body: &[u8]) {
        if self.deferred.len() >= MAX_DEFERRED {
            tracing::error!(%session, cmd, "[md], too many waiting requests");
            self.close_session(cx, session);
            return;
        }
        self.deferred.push_back(Deferred {
            session,
            cmd,
            body: body.into(),
        });
    }

    /// LIFT: no PDB name. Runs the waiting requests again, in their order.
    /// A request that is busy again goes back in the queue.
    fn replay_deferred(&mut self, cx: &mut MdCx<'_>) {
        for _ in 0..self.deferred.len() {
            let Some(deferred) = self.deferred.pop_front() else {
                break;
            };
            if self.sessions.contains(deferred.session) {
                self.packet_handler(cx, deferred.session, deferred.cmd, &deferred.body);
            }
        }
    }

    /// LIFT: no PDB name. The entry for a finished DB job.
    fn on_db_done(&mut self, cx: &mut MdCx<'_>, done: DbDone) {
        let DbDone { call, result } = done;
        match (call, result) {
            (DbCall::Load, Ok(DbOut::Load(data))) => {
                self.apply_load(data);
                self.loaded = true;
                self.start_timers(cx);
            }
            (DbCall::Load, other) => {
                // ❓ The app init is not in the lift (card 15). A daemon of
                // this family stops when its init fails.
                if let Err(error) = other {
                    error.log("MarketDB::Load*List");
                }
                cx.out.push(Action::Shutdown);
                return;
            }
            (DbCall::ExpireSale { sale_id }, result) => self.instant_sale_timeout_done(cx, sale_id, result),
            (
                DbCall::ExpireAuction {
                    sale_id, array_size, ..
                },
                result,
            ) => self.auction_timeout_done(cx, sale_id, array_size, result),
            (DbCall::UpdateStatusToReporting { delivery_id }, result) => {
                self.update_status_to_reporting_done(delivery_id, result);
            }
            (DbCall::DeliveryStatus { session, job }, result) => {
                self.delivery_status_done(cx, session, &job, result.map(|_| ()));
            }
            (DbCall::RetrySingleDeliveryFailure { session, job }, result) => {
                self.retry_single_delivery_failure_done(cx, session, &job, result);
            }
            (DbCall::RetryAllDeliveryFailure { session, tid }, result) => {
                self.retry_all_delivery_failure_done(cx, session, tid, result);
            }
            (
                DbCall::UpdateStatusToReportFailure {
                    session,
                    job,
                    has_context,
                },
                result,
            ) => self.update_status_to_report_failure_done(cx, session, &job, has_context, result),
            (DbCall::Sale(call), result) => {
                let result = result.and_then(|out| match out {
                    DbOut::Sale(out) => Ok(out),
                    _ => Err(crate::error::DbError::Failed),
                });
                sale_jobs::done(self, cx, call, result);
            }
            (DbCall::Bid(call), result) => {
                let result = result.and_then(|out| match out {
                    DbOut::Bid(out) => Ok(out),
                    _ => Err(crate::error::DbError::Failed),
                });
                bid_jobs::done(self, cx, call, result);
            }
            (DbCall::Purchase(call), result) => {
                let result = result.and_then(|out| match out {
                    DbOut::Purchase(out) => Ok(out),
                    _ => Err(crate::error::DbError::Failed),
                });
                purchase_jobs::done(self, cx, call, result);
            }
            (DbCall::Retrieve(call), result) => {
                let result = result.and_then(|out| match out {
                    DbOut::Retrieve(out) => Ok(out),
                    _ => Err(crate::error::DbError::Failed),
                });
                retrieve_jobs::done(self, cx, call, result);
            }
        }
        // A DB job is the only thing that makes a context free again.
        self.replay_deferred(cx);
    }

    /// PDB: `_time64(nullptr)`.
    pub(crate) const fn time64(cx: &MdCx<'_>) -> i64 {
        cx.wall.0
    }

    /// PDB: `Session::Send`. Sends a packet to a session of any shard.
    pub(crate) fn send<P: Command + Encode>(&mut self, cx: &mut MdCx<'_>, session: SessionId, packet: &P) {
        if session.shard() == cx.shard.id {
            if let Err(error) = cx.send(session, packet) {
                tracing::error!(%session, cmd = P::NAME, %error, "[md], send failed");
            }
            return;
        }
        let mut body = Vec::new();
        match packet.encode(&mut Writer::new(&mut body, MAX_BODY)) {
            Ok(()) => self.send_body(cx, session, P::CMD, &body),
            Err(error) => tracing::error!(%session, cmd = P::NAME, %error, "[md], send failed"),
        }
    }

    /// LIFT: no PDB name. Sends a made frame body to a session of any shard.
    pub(crate) fn send_body(&mut self, cx: &mut MdCx<'_>, session: SessionId, cmd: u16, body: &[u8]) {
        if session.shard() == cx.shard.id {
            if let Err(error) = cx.out.send_with(session, cmd, |w| w.put(body).map(|_| ())) {
                tracing::error!(%session, cmd, %error, "[md], send failed");
            }
        } else {
            let msg = Msg::Deliver {
                session,
                cmd,
                body: body.into(),
            };
            cx.post(Address::Shard(session.shard()), msg);
        }
    }

    /// LIFT: no PDB name. Closes a session of any shard.
    pub(crate) fn close_session(&mut self, cx: &mut MdCx<'_>, session: SessionId) {
        if session.shard() == cx.shard.id {
            cx.close(session, CloseMode::Graceful);
        } else {
            cx.post(Address::Shard(session.shard()), Msg::CloseSession { session });
        }
    }
}
