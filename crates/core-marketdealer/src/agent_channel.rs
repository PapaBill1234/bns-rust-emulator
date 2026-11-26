//! PDB: `AgentChannel`, `AgentChannelManager`, `AgentSessionHandler`
//! (AgentChannel.obj).

use contract::{Command, Decode, Reader, SessionId};
use economy::{Pumped, tfpp_pump_packet};

use crate::error::HandlerError;
use crate::market_dealer_daemon::{Channel, Handled, MarketDealerDaemon, MdCx};
use crate::market_dealer_define::{MarketDealerFailReason as Reason, MarketDealerPacketCommand};
use crate::packets::*;
use crate::{bid_jobs, purchase_jobs, retrieve_jobs, sale_jobs};

/// PDB: `AgentChannel::CONNECTION_MARKET_AGENT`.
pub const CONNECTION_MARKET_AGENT: i8 = 1;

/// PDB: the first command id of the MarketAgent client-side handler list
/// (`AgentSessionHandler::PacketHandler` 0x3cd0: index = cmd - 3072).
pub const MARKET_AGENT_CMD_BASE: u16 = 3072;
/// PDB: the last command id of the MarketAgent client-side handler list.
pub const MARKET_AGENT_CMD_LAST: u16 = 3076;

/// PDB: `AgentChannel`. The state of an agent session after the hello.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentChannel {
    /// PDB: `_agentWid`.
    pub agent_wid: u16,
    /// PDB: `_connectionType`.
    pub connection_type: i8,
}

/// PDB: `AgentChannelManager`. It holds the one market agent channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentChannelManager {
    market_agent_channel: Option<SessionId>,
}

impl AgentChannelManager {
    /// PDB: `AgentChannelManager::GetMarketAgentChannel` (0x38b0).
    ///
    /// BUG(fixed): 0x38b0: the C++ reads `_marketAgentChannel` after it
    /// releases the lock. Fix: one shard owns the value; no lock. Client
    /// sees: same.
    #[must_use]
    pub const fn market_agent_channel(&self) -> Option<SessionId> {
        self.market_agent_channel
    }

    /// PDB: `AgentChannelManager::SetMarketAgentChannel`. `false`: a market
    /// agent channel is set already.
    pub const fn set_market_agent_channel(&mut self, session: SessionId) -> bool {
        if self.market_agent_channel.is_some() {
            return false;
        }
        self.market_agent_channel = Some(session);
        true
    }

    /// PDB: `AgentChannelManager::RemoveMarketAgentChannel`.
    pub fn remove_market_agent_channel(&mut self, session: SessionId) {
        if self.market_agent_channel == Some(session) {
            self.market_agent_channel = None;
        }
    }
}

/// The commands of the agent port that come as fragment packets
/// (`RegisterSaleJob::Initialize` reads a `FragmentPacket`).
const FRAGMENT_COMMANDS: [u16; 1] = [MarketDealerPacketCommand::MarketDealer_RegisterSaleReqCmd.0];

impl MarketDealerDaemon {
    /// PDB: `AgentSessionHandler::PacketHandler` (0x3cd0).
    pub(crate) fn agent_packet_handler(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        channel: Option<AgentChannel>,
        cmd: u16,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        let Some(channel) = channel else {
            if cmd != MarketDealerHelloReq::CMD {
                return Err(HandlerError::Rejected("agent: command before hello"));
            }
            return self.handle_market_dealer_hello_req(cx, session, body);
        };
        let dealer_command = (1..MarketDealerPacketCommand::MAX).contains(&cmd);
        if channel.connection_type == CONNECTION_MARKET_AGENT
            && (MARKET_AGENT_CMD_BASE + 1..=MARKET_AGENT_CMD_LAST).contains(&cmd)
        {
            // ❓ The MarketAgent client-side handler list is not in the lift
            // (card 14). The core logs the packet and keeps the session.
            tracing::debug!(
                cmd,
                "[md], market agent client-side packet; no handler in the lift"
            );
            return Ok(Handled::Done);
        }
        if !dealer_command {
            return Err(HandlerError::UnknownCommand(cmd));
        }
        if FRAGMENT_COMMANDS.contains(&cmd) {
            return self.agent_fragment(cx, session, cmd, body);
        }
        self.agent_dispatch(cx, session, cmd, body)
    }

    /// The fragment path of the packet pump. PDB: `TFPP_PumpPacket` with `__pump_fragment_packet`
    /// (`Economy/Shared/ThreadFreePacketPump.cpp`).
    fn agent_fragment(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        cmd: u16,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        let state = self
            .sessions
            .get_mut(&session)
            .ok_or(HandlerError::UnknownSession(session))?;
        // The handler needs `self`, so the pump gives a copy of the joined payload.
        match tfpp_pump_packet(&mut state.concatenater, true, cmd, body, <[u8]>::to_vec) {
            Pumped::Pending => Ok(Handled::Done),
            Pumped::Failed(_) => Err(HandlerError::Rejected("agent: bad fragment")),
            Pumped::Packet => self.agent_dispatch(cx, session, cmd, body),
            Pumped::Fragment(payload) => {
                if self.agent_dispatch(cx, session, cmd, &payload)? == Handled::Busy {
                    // The frames are gone. The request waits as one frame:
                    // `[i32 total][payload]`.
                    let total = i32::try_from(payload.len()).unwrap_or(i32::MAX);
                    let mut frame = Vec::with_capacity(4 + payload.len());
                    frame.extend_from_slice(&total.to_le_bytes());
                    frame.extend_from_slice(&payload);
                    self.defer(cx, session, cmd, &frame);
                }
                Ok(Handled::Done)
            }
        }
    }

    /// PDB: the MarketDealer server-side handler list. ❓ The list is not in
    /// the lift (card 14). The port maps each `*ReqCmd` to the job class of
    /// the same name. A command with no job gives `UnknownCommand`, as a
    /// null slot of the list does.
    pub(crate) fn agent_dispatch(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        cmd: u16,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        if cmd == MarketDealerHelloReq::CMD {
            return self.handle_market_dealer_hello_req(cx, session, body);
        }
        if let Some(result) = self.handle_delivery_status(cx, session, cmd, body) {
            return result;
        }
        if let Some(result) = sale_jobs::handle(self, cx, session, cmd, body) {
            return result;
        }
        if let Some(result) = bid_jobs::handle(self, cx, session, cmd, body) {
            return result;
        }
        if let Some(result) = purchase_jobs::handle(self, cx, session, cmd, body) {
            return result;
        }
        if let Some(result) = retrieve_jobs::handle(self, cx, session, cmd, body) {
            return result;
        }
        Err(HandlerError::UnknownCommand(cmd))
    }

    /// ❓ The agent hello handler is not in the lift (card 14). The port
    /// follows `HandleMarketManagerHelloReq` (0x1a940) and the fail reasons
    /// `MARKETDEALER_HELLOFAIL_*`. The packet versions come from the config.
    fn handle_market_dealer_hello_req(
        &mut self,
        cx: &mut MdCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Result<Handled, HandlerError> {
        let mut fail = |svc: &mut Self, reason: Reason, text: &'static str| {
            svc.send(
                cx,
                session,
                &MarketDealerHelloFail {
                    fail_reason: reason.0,
                },
            );
            Err(HandlerError::Rejected(text))
        };
        let Ok(req) = MarketDealerHelloReq::decode(&mut Reader::new(body)) else {
            return fail(self, Reason::MARKETDEALER_SYSTEM_ERROR, "agent hello: decompose");
        };
        if req.marketdealer_packet_version != self.marketdealer_packet_version
            || req.economy_common_packet_version != self.economy_common_packet_version
        {
            return fail(
                self,
                Reason::MARKETDEALER_HELLOFAIL_INVALID_PACKET_VERSION,
                "agent hello: packet version",
            );
        }
        if req.connection_type <= 0 {
            return fail(
                self,
                Reason::MARKETDEALER_HELLOFAIL_INVALID_CONNECTION_TYPE,
                "agent hello: connection type",
            );
        }
        if self
            .sessions
            .get(&session)
            .is_some_and(|state| state.channel.is_some())
        {
            return fail(
                self,
                Reason::MARKETDEALER_SYSTEM_ERROR,
                "agent hello: second hello",
            );
        }
        if req.connection_type == CONNECTION_MARKET_AGENT
            && !self.agent_channel_manager.set_market_agent_channel(session)
        {
            return fail(
                self,
                Reason::MARKETDEALER_SYSTEM_ERROR,
                "agent hello: second market agent",
            );
        }
        let channel = Channel::Agent(AgentChannel {
            agent_wid: req.agent_wid,
            connection_type: req.connection_type,
        });
        self.set_channel(session, channel)?;
        self.send(cx, session, &MarketDealerHelloOk {});
        Ok(Handled::Done)
    }
}
