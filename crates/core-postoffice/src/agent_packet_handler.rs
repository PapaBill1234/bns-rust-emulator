//! The agent port. C++ source: `AgentChannel.cpp`, `AgentPacketHandler.cpp`,
//! `PostOfficePacketServerSideHandlerList.cpp`.

use contract::{Command, Decode, Reader, SessionId};
use economy::{Pumped, tfpp_pump_packet};
use proto::post_office::{
    PostOfficeFailReason as Reason, PostOfficeHelloFail, PostOfficeHelloOk, PostOfficeHelloReq,
    PostOfficeRegisterPostReq,
};
use tracing::{error, info};

use crate::error::HandlerError;
use crate::post_context::decompose_register_post;
use crate::post_office_daemon::{
    ECONOMY_COMMON_PACKET_VERSION, POSTOFFICE_PACKET_VERSION, PoCx, PostOfficeDaemon, PostSource, SessionKind,
};

impl PostOfficeDaemon {
    /// PDB: `AgentSessionHandler::PacketHandler` (PostOfficeDaemon 0x3a00).
    pub(crate) fn agent_packet_handler(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        authorized: bool,
        command: u16,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        if !authorized && command != PostOfficeHelloReq::CMD {
            error!("[agent-channel], invalid packet command of not authorized session, command:{command}");
            return Err(HandlerError::InvalidCommand(command));
        }
        match command {
            PostOfficeHelloReq::CMD => self.handle_post_office_hello_req(cx, session, body),
            PostOfficeRegisterPostReq::CMD => {
                let Some(state) = self.sessions.get_mut(&session) else {
                    return Ok(());
                };
                let pumped = tfpp_pump_packet(&mut state.fpc, true, command, body, |payload| {
                    decompose_register_post(PostSource::Agent, payload)
                });
                if let Pumped::Fragment((tid, parsed)) = pumped {
                    self.handle_register_post_req(cx, session, PostSource::Agent, tid, parsed);
                }
                Ok(())
            }
            _ => {
                error!("[agent-channel], invalid clientagent packet command, command:{command}");
                Err(HandlerError::InvalidCommand(command))
            }
        }
    }

    /// PDB: `HandlePostOfficeHelloReq` (PostOfficeDaemon 0x1a6f0).
    fn handle_post_office_hello_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let reason = match PostOfficeHelloReq::decode(&mut Reader::new(body)) {
            Err(_) => {
                error!("[agent-packet], failed to decompose packet");
                Reason::POSTOFFICE_SYSTEM_ERROR
            }
            Ok(req) if req.connection_type != 0 => Reason::POSTOFFICE_HELLOFAIL_INVALID_CONNECTION_TYPE,
            Ok(req)
                if req.postoffice_packet_version != POSTOFFICE_PACKET_VERSION
                    || req.economy_common_packet_version != ECONOMY_COMMON_PACKET_VERSION =>
            {
                Reason::POSTOFFICE_HELLOFAIL_INVALID_PACKET_VERSION
            }
            Ok(req) => {
                info!(
                    "[agent-packet], hello success, agentWid:{}",
                    req.agent_wid.cast_unsigned()
                );
                Reason::POSTOFFICE_NO_ERROR
            }
        };
        if reason != Reason::POSTOFFICE_NO_ERROR {
            error!("[agent-packet], hello failure, failReason:{}", reason.0);
            cx.send(session, &PostOfficeHelloFail { fail_reason: reason })?;
            return Err(HandlerError::Refused(reason.0));
        }
        if let Some(state) = self.sessions.get_mut(&session) {
            state.kind = SessionKind::Agent { authorized: true };
        }
        cx.send(session, &PostOfficeHelloOk {})?;
        Ok(())
    }

    /// PDB: `AgentSessionHandler::OnClose`.
    // LIFT: `_postAgentChannel` (connection type 1) is never set, because the hello accepts type 0 only.
    pub(crate) fn agent_on_close(&mut self) {
        info!("[agent-channel], closed connection with agent session");
    }
}
