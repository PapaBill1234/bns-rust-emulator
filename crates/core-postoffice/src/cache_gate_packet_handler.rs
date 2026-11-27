//! The CacheGate link. C++ source: `CacheGateChannel.cpp`,
//! `CacheGatePacketHandler.cpp`, `CacheGateClientSideHandlerList.cpp`.

use contract::{Action, Address, Decode, LinkId, Reader, SessionId, ShardId};
use economy::{Pumped, RelayContextManager, tfpp_pump_packet};
use proto::cache_gate::{CacheGateHello, CacheGateHelloFail, CacheGatePacketCommand as Cmd};
use proto::fragment::FragmentPacketConcatenater;
use tracing::{error, info};

use crate::error::HandlerError;
use crate::post_office_daemon::{
    CACHEGATE_LINK, CACHEGATE_PACKET_VERSION, ECONOMY_COMMON_PACKET_VERSION, Msg, PoCx, PostOfficeDaemon,
    SessionKind, SessionState, log_send,
};
use crate::relay_context::{RelayContext, RelayReply, parse_cache_gate_relay, parse_cache_gate_relay_error};

impl PostOfficeDaemon {
    /// PDB: `CacheGateSessionHandler::OnConnect` (0x7960).
    pub(crate) fn on_connect(&mut self, cx: &mut PoCx<'_>, session: SessionId, link: LinkId, first: bool) {
        if link != CACHEGATE_LINK {
            error!("[postoffice], unknown link, link:{}", link.0);
            return;
        }
        if first {
            info!("[cachegate-channel], connected to cachegate");
        } else {
            info!("[cachegate-channel], reconnected to cachegate");
        }
        self.sessions.insert(
            session,
            SessionState {
                kind: SessionKind::CacheGate,
                fpc: FragmentPacketConcatenater::new(),
            },
        );
        // PDB: `CacheGateChannelManager::SetCacheGateChannel` (PostOfficeDaemon 0x77e0). The link has
        // one session, and `cache_gate_on_close` clears it, so "already set" can not occur.
        self.cachegate_session = Some(session);
        log_send(cx.send(
            session,
            &CacheGateHello {
                packet_version: CACHEGATE_PACKET_VERSION,
                economy_packet_version: ECONOMY_COMMON_PACKET_VERSION,
                wid: self.cfg.service_wid.cast_signed(),
            },
        ));
    }

    /// PDB: `CacheGateSessionHandler::OnClose` (0x7b50).
    pub(crate) fn cache_gate_on_close(&mut self, cx: &mut PoCx<'_>, session: SessionId) {
        if self.cachegate_session != Some(session) {
            return;
        }
        self.cachegate_session = None;
        info!("[cachegate-channel], closed connection with cachegate");
        self.broadcast_cache_gate_state(cx, false);
        // The C++ channel connects again. ❓ The host can do this by its config too; a second
        // `Connect` for a link that is in work must be harmless.
        cx.out.push(Action::Connect { link: CACHEGATE_LINK });
    }

    fn broadcast_cache_gate_state(&mut self, cx: &mut PoCx<'_>, available: bool) {
        self.set_cache_gate_state(available);
        if cx.shard.count > 1 {
            cx.post(Address::AllShards, Msg::CacheGateState { available });
        }
    }

    /// PDB: `CacheGateChannel::setServiceState`. A close also makes all watchdogs `UNAVAILABLE`.
    pub(crate) fn set_cache_gate_state(&mut self, available: bool) {
        if self.cachegate_available != available {
            self.cachegate_available = available;
            let name = if available { "AVAILABLE" } else { "UNAVAILABLE" };
            info!("[cachegate-channel], current cachegate service state:{name}");
        }
        if !available {
            self.watchdogs.set_all_service_state(false);
        }
    }

    /// PDB: `CacheGateSessionHandler::PacketHandler` (0x7d90).
    pub(crate) fn cache_gate_packet_handler(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        command: u16,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let service_wid = self.cfg.service_wid;
        let reply = match Cmd(command) {
            Cmd::CACHE_GATE_HELLO_CMD => {
                error!("[cachegate], not support packet, command:{command}");
                None
            }
            Cmd::CACHE_GATE_HELLO_OK_CMD => {
                info!("[cachegate], hello success");
                self.broadcast_cache_gate_state(cx, true);
                None
            }
            Cmd::CACHE_GATE_HELLO_FAIL_CMD => {
                // The format is `"hE"`. `E` is 2 bytes: `BloodLib/source/PacketBuffer.cpp`, `case 'E'`.
                let fail = CacheGateHelloFail::decode(&mut Reader::new(body))?;
                error!("[cachegate], hello failure, failReason:{}", fail.fail_reason.0);
                return Err(HandlerError::Refused(fail.fail_reason.0));
            }
            Cmd::CACHE_GATE_RELAY_CMD => parse_cache_gate_relay(service_wid, body),
            Cmd::CACHE_GATE_RELAY_FAIL_CMD => parse_cache_gate_relay_error(service_wid, false, body),
            Cmd::CACHE_GATE_RELAY_INVALID_CMD => parse_cache_gate_relay_error(service_wid, true, body),
            // PDB: `HandleCacheGateTheOtherSideListReq` (PostOfficeDaemon 0x9040).
            // PDB: `HandleCacheGateTheOtherSideListAck` (PostOfficeDaemon 0x90e0).
            Cmd::CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD | Cmd::CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD => {
                error!("[cachegate], not support packet, command:{command}");
                None
            }
            Cmd::CACHE_GATE_FRAGMENT_RELAY_CMD => {
                let Some(state) = self.sessions.get_mut(&session) else {
                    return Ok(());
                };
                let pumped = tfpp_pump_packet(&mut state.fpc, true, command, body, |payload| {
                    parse_cache_gate_relay(service_wid, payload)
                });
                match pumped {
                    Pumped::Fragment(reply) => reply,
                    _ => None,
                }
            }
            _ => {
                error!("[cachegate], invalid cachegate packet command, command:{command}");
                return Err(HandlerError::InvalidCommand(command));
            }
        };
        if let Some(reply) = reply {
            self.route_relay_reply(cx, reply);
        }
        Ok(())
    }

    /// Sends a parsed packet to the shard that made the relay id.
    fn route_relay_reply(&mut self, cx: &mut PoCx<'_>, reply: RelayReply) {
        let relay_tid = reply.header.relay_tid;
        let owner = u16::from(RelayContextManager::<RelayContext>::tag_of(relay_tid));
        if owner >= cx.shard.count {
            error!("[cache-economy], no such relay context, relayTid:0x{relay_tid:X}");
            return;
        }
        self.route(cx, ShardId(owner), Msg::RelayReply(reply));
    }
}
