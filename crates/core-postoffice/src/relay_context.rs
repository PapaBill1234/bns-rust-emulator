//! The relay requests of PostOfficeDaemon.
//!
//! C++ source: `RelayContext.cpp`, `PingRelay.cpp`, `PingGenerator.cpp`,
//! `RetrieveCharacterInfoRelay.cpp`, `CheckPostCapacityRelay.cpp`,
//! `DeliverPostRelay.cpp`, `RelayTimeoutChecker.cpp`,
//! `CacheEconomyPacketHandler.cpp`.
//!
//! The C++ has one `RelayContext` subclass for each request. The port has
//! one enum, [`RelayRequestData`], and the table of the `economy` crate.

use contract::{Command, Decode, Encode, EncodeError, Reader, SessionId, Writer};
use economy::{EconomyHeader, RelayHeader, RelayResponse, ResultState, fragments};
use tracing::{error, info};

use crate::packets::{
    CacheEconomyCheckPostCapacity, CacheEconomyCheckPostCapacityFail, CacheEconomyCheckPostCapacityOk,
    CacheEconomyDeliverPostFail, CacheEconomyDeliverPostOk, CacheEconomyPing, CacheEconomyPingFail,
    CacheEconomyPingOk, CacheEconomyRetrieveCharacterInfo, CacheEconomyRetrieveCharacterInfoFail,
    CacheEconomyRetrieveCharacterInfoOk, PostOfficeServiceCheckPostCapacityFail,
    PostOfficeServiceCheckPostCapacityOk, PostOfficeServiceFailReason as Reason,
    PostOfficeServiceRetrieveCharacterInfoFail, PostOfficeServiceRetrieveCharacterInfoOk, cmd,
};
use crate::post_context::{MAX_NAME_UNITS, PostStatus};
use crate::post_office_config::PostOfficeConfig;
use crate::post_office_daemon::{PoCx, PostOfficeDaemon, ping_timer};
use crate::post_office_db::Job;

/// The largest deliver payload: the header, the texts and 10 items.
const DELIVER_PAYLOAD_LIMIT: usize = 64 * 1024;

/// A character name of at most 32 units, with no heap data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterName {
    len: u8,
    units: [u16; MAX_NAME_UNITS],
}

impl CharacterName {
    /// Copies at most 32 units.
    pub fn new(units: impl Iterator<Item = u16>) -> Self {
        let mut name = Self {
            len: 0,
            units: [0; MAX_NAME_UNITS],
        };
        for (slot, unit) in name.units.iter_mut().zip(units) {
            *slot = unit;
            name.len += 1;
        }
        name
    }

    /// The units of the name.
    #[must_use]
    pub fn units(&self) -> &[u16] {
        &self.units[..usize::from(self.len)]
    }
}

/// The request data of a world request that needs a relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayRequestKind {
    /// PDB: `RetrieveCharacterInfoRelayRequest`.
    RetrieveCharacterInfo {
        /// PDB: `_targetCharacterName`.
        target_character_name: CharacterName,
    },
    /// PDB: `CheckPostCapacityRelayRequest`.
    CheckPostCapacity {
        /// PDB: `_targetPcId`.
        target_pc_id: u64,
    },
}

/// A checked world request. The session shard sends it to `owner_of(target_wid)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayRequest {
    /// The world session that asked.
    pub session: SessionId,
    /// PDB: `_requestWid`.
    pub request_wid: u16,
    /// PDB: `_gameTid`.
    pub game_tid: u64,
    /// PDB: `_targetWid`.
    pub target_wid: u16,
    /// The request data.
    pub kind: RelayRequestKind,
}

/// The body of a parsed CacheGate packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // The fields are the packet fields.
pub enum RelayReplyBody {
    /// `CacheEconomy_PingOkCmd`.
    PingOk { ping_seq: u64 },
    /// `CacheEconomy_PingFailCmd`.
    PingFail { ping_seq: u64, fail_reason: u16 },
    /// `CacheEconomy_RetrieveCharacterInfoOkCmd`.
    RetrieveCharacterInfoOk { game_tid: u64, result_pc_id: u64 },
    /// `CacheEconomy_RetrieveCharacterInfoFailCmd`.
    RetrieveCharacterInfoFail { game_tid: u64, fail_reason: u16 },
    /// `CacheEconomy_CheckPostCapacityOkCmd`.
    CheckPostCapacityOk { game_tid: u64 },
    /// `CacheEconomy_CheckPostCapacityFailCmd`.
    CheckPostCapacityFail { game_tid: u64, fail_reason: u16 },
    /// `CacheEconomy_DeliverPostOkCmd`.
    DeliverPostOk,
    /// `CacheEconomy_DeliverPostFailCmd`.
    DeliverPostFail { fail_reason: u16 },
    /// `CacheGate_RelayFailCmd`.
    RelayFail { relay_fail_reason: u16 },
    /// `CacheGate_RelayInvalidCmd`.
    RelayInvalid { relay_invalid_reason: u16 },
}

/// A parsed CacheGate packet. The link home shard sends it to the shard of the relay id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayReply {
    /// The economy header of the response. For a relay error: the ids of the relay header.
    pub header: EconomyHeader,
    /// The body.
    pub body: RelayReplyBody,
}

/// The data of one request. PDB: the `RelayContext` subclasses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RelayRequestData {
    /// PDB: `PingRelayContext`.
    Ping,
    /// PDB: `RetrieveCharacterInfoRelayContext`.
    RetrieveCharacterInfo { session: SessionId, game_tid: u64 },
    /// PDB: `CheckPostCapacityRelayContext`.
    CheckPostCapacity { session: SessionId, game_tid: u64 },
    /// PDB: `DeliverPostRelayContext`.
    DeliverPost { post_id: i64 },
}

impl RelayRequestData {
    /// The request name in the C++ relay error logs.
    const fn name(&self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::RetrieveCharacterInfo { .. } => "retrieve character info",
            Self::CheckPostCapacity { .. } => "check post capacity",
            Self::DeliverPost { .. } => "deliver post",
        }
    }

    /// True when the response belongs to this request.
    const fn accepts(&self, body: &RelayReplyBody) -> bool {
        use RelayReplyBody as B;
        matches!(
            (self, body),
            (_, B::RelayFail { .. } | B::RelayInvalid { .. })
                | (Self::Ping, B::PingOk { .. } | B::PingFail { .. })
                | (
                    Self::RetrieveCharacterInfo { .. },
                    B::RetrieveCharacterInfoOk { .. } | B::RetrieveCharacterInfoFail { .. }
                )
                | (
                    Self::CheckPostCapacity { .. },
                    B::CheckPostCapacityOk { .. } | B::CheckPostCapacityFail { .. }
                )
                | (
                    Self::DeliverPost { .. },
                    B::DeliverPostOk | B::DeliverPostFail { .. }
                )
        )
    }
}

/// PDB: `RelayContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RelayContext {
    /// PDB: `_economyHeader`.
    pub(crate) economy_header: EconomyHeader,
    pub(crate) request: RelayRequestData,
}

fn decode<'a, P: Decode<'a>>(r: &mut Reader<'a>) -> Option<P> {
    let packet = P::decode(r).ok();
    if packet.is_none() {
        error!("[cache-economy], failed to decompose packet");
    }
    packet
}

fn invalid_parameter<T>() -> Option<T> {
    error!("[cache-economy], invalid parameter");
    None
}

/// Reads the body of `CacheGate_RelayCmd` or the joined payload of
/// `CacheGate_FragmentRelayCmd`: `"hhqhqh"` and one CacheEconomy packet.
///
/// PDB: `HandleCacheGateRelay` (0x8070), `HandleCacheGateFragmentRelay`
/// (0x82c0) and the handlers of `CacheEconomyPacketHandler.cpp`.
pub(crate) fn parse_cache_gate_relay(service_wid: u16, body: &[u8]) -> Option<RelayReply> {
    use RelayReplyBody as B;
    let mut r = Reader::new(body);
    let (Ok(relay), Ok(economy_cmd)) = (RelayHeader::decode(&mut r), r.u16()) else {
        error!("[cachegate], failed to decompose packet");
        return None;
    };
    if service_wid != relay.to_wid {
        error!(
            "[cachegate], invalid destination, serviceWid:{service_wid}, fromWid:{}, toWid:{}, relayTid:0x{:X}",
            relay.from_wid, relay.to_wid, relay.relay_tid
        );
        return None;
    }
    // BUG(fixed): 0x8070, 0x82c0: the C++ uses `economyCmd - 1024` as a table index with no range check. Fix: refuse a command out of the table. Client sees: same.
    if economy_cmd.wrapping_sub(cmd::CACHEECONOMY_FIRST) >= cmd::CACHEECONOMY_COUNT {
        error!("[cachegate], invalid cache economy packet command, command:{economy_cmd}");
        return None;
    }
    let r = &mut r;
    let (header, body) = match economy_cmd {
        CacheEconomyPingOk::CMD => {
            let p: CacheEconomyPingOk = decode(r)?;
            (p.header, B::PingOk { ping_seq: p.ping_seq })
        }
        CacheEconomyPingFail::CMD => {
            let p: CacheEconomyPingFail = decode(r)?;
            (
                p.header,
                B::PingFail {
                    ping_seq: p.ping_seq,
                    fail_reason: p.fail_reason,
                },
            )
        }
        CacheEconomyRetrieveCharacterInfoOk::CMD => {
            let p: CacheEconomyRetrieveCharacterInfoOk = decode(r)?;
            if p.game_tid == 0 || p.result_pc_id == 0 {
                return invalid_parameter();
            }
            (
                p.header,
                B::RetrieveCharacterInfoOk {
                    game_tid: p.game_tid,
                    result_pc_id: p.result_pc_id,
                },
            )
        }
        CacheEconomyRetrieveCharacterInfoFail::CMD => {
            let p: CacheEconomyRetrieveCharacterInfoFail = decode(r)?;
            if p.game_tid == 0 {
                return invalid_parameter();
            }
            (
                p.header,
                B::RetrieveCharacterInfoFail {
                    game_tid: p.game_tid,
                    fail_reason: p.fail_reason,
                },
            )
        }
        CacheEconomyCheckPostCapacityOk::CMD => {
            let p: CacheEconomyCheckPostCapacityOk = decode(r)?;
            if p.game_tid == 0 {
                return invalid_parameter();
            }
            (p.header, B::CheckPostCapacityOk { game_tid: p.game_tid })
        }
        CacheEconomyCheckPostCapacityFail::CMD => {
            let p: CacheEconomyCheckPostCapacityFail = decode(r)?;
            if p.game_tid == 0 {
                return invalid_parameter();
            }
            (
                p.header,
                B::CheckPostCapacityFail {
                    game_tid: p.game_tid,
                    fail_reason: p.fail_reason,
                },
            )
        }
        CacheEconomyDeliverPostOk::CMD => {
            let p: CacheEconomyDeliverPostOk = decode(r)?;
            (p.header, B::DeliverPostOk)
        }
        CacheEconomyDeliverPostFail::CMD => {
            let p: CacheEconomyDeliverPostFail = decode(r)?;
            (
                p.header,
                B::DeliverPostFail {
                    fail_reason: p.fail_reason,
                },
            )
        }
        // HelloOk, HelloFail, Fail, RemovePawnOk, RemovePawnFail and the request commands.
        _ => {
            error!("[cache-economy], not support packet command, command:{economy_cmd}");
            return None;
        }
    };
    if header.relay_tid == 0 {
        return invalid_parameter();
    }
    Some(RelayReply { header, body })
}

/// Reads `CacheGate_RelayFailCmd` (`"hhhqhqE"`) or `CacheGate_RelayInvalidCmd` (`"hhhqhqhh"`).
///
/// PDB: `HandleCacheGateRelayFail` (0x8540), `HandleCacheGateRelayInvalid` (0x8a60).
pub(crate) fn parse_cache_gate_relay_error(
    service_wid: u16,
    invalid: bool,
    body: &[u8],
) -> Option<RelayReply> {
    let mut r = Reader::new(body);
    let parsed = (|| {
        let relay = RelayHeader::decode(&mut r)?;
        if invalid {
            let _to_wid = r.u16()?;
        }
        Ok::<_, contract::DecodeError>((relay, r.u16()?))
    })();
    let Ok((relay, reason)) = parsed else {
        error!("[cachegate], failed to decompose packet");
        return None;
    };
    if service_wid != relay.to_wid {
        error!(
            "[cachegate], invalid destination, serviceWid:{service_wid}, fromWid:{}, toWid:{}, relayTid:0x{:X}",
            relay.from_wid, relay.to_wid, relay.relay_tid
        );
        return None;
    }
    let known = [
        CacheEconomyPing::CMD,
        CacheEconomyRetrieveCharacterInfo::CMD,
        CacheEconomyCheckPostCapacity::CMD,
        cmd::CACHEECONOMY_DELIVER_POST,
    ];
    if !known.contains(&relay.hint) {
        error!(
            "[cachegate], invalid request packet command, command:{}",
            relay.hint
        );
        return None;
    }
    let header = EconomyHeader {
        from_wid: relay.from_wid,
        to_wid: relay.to_wid,
        relay_tid: relay.relay_tid,
    };
    let body = if invalid {
        RelayReplyBody::RelayInvalid {
            relay_invalid_reason: reason,
        }
    } else {
        RelayReplyBody::RelayFail {
            relay_fail_reason: reason,
        }
    };
    Some(RelayReply { header, body })
}

/// PDB: `RetrieveCharacterInfoRelayContext::convertFailReason` (0x1e410).
pub(crate) const fn convert_retrieve_character_info_fail_reason(response: RelayResponse) -> Reason {
    match (response.result_state, response.fail_reason) {
        (ResultState::FAILURE, 12) => {
            Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER
        }
        (ResultState::FAILURE, 11) => Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC,
        (ResultState::RELAY_ERROR, 3 | 9) => Reason::POSTOFFICE_SERVICE_SERVICE_NOT_AVAILABLE,
        (ResultState::RELAY_ERROR, 8) => {
            Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_WORLD
        }
        (ResultState::RELAY_ERROR, 10 | 11) => Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR,
        (ResultState::RELAY_TIMEOUT, _) => Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT,
        _ => Reason::POSTOFFICE_SERVICE_UNKNOWN_ERROR,
    }
}

/// PDB: `CheckPostCapacityRelayContext::convertFailReason` (0x9740).
pub(crate) const fn convert_check_post_capacity_fail_reason(response: RelayResponse) -> Reason {
    match (response.result_state, response.fail_reason) {
        (ResultState::FAILURE, 14) => {
            Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER
        }
        (ResultState::FAILURE, 15) => Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC,
        (ResultState::FAILURE, 16) => {
            Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS
        }
        (ResultState::RELAY_ERROR, 3 | 9) => Reason::POSTOFFICE_SERVICE_SERVICE_NOT_AVAILABLE,
        (ResultState::RELAY_ERROR, 8) => Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_WORLD,
        (ResultState::RELAY_ERROR, 10 | 11) => Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR,
        (ResultState::RELAY_TIMEOUT, _) => Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT,
        _ => Reason::POSTOFFICE_SERVICE_UNKNOWN_ERROR,
    }
}

impl PostOfficeDaemon {
    fn economy_header(&mut self, to_wid: u16) -> EconomyHeader {
        // ❓ `_fromWid` of a request: the lift shows the service wid in the relay header only.
        EconomyHeader {
            from_wid: self.cfg.service_wid,
            to_wid,
            relay_tid: self.relays.next_relay_tid(),
        }
    }

    fn relay_limit(&self, cx: &PoCx<'_>) -> Option<contract::Millis> {
        let interval = PostOfficeConfig::seconds_to_ms(self.cfg.relay_timeout_interval);
        (interval > 0).then(|| cx.now + interval)
    }

    /// Adds the context and sends one `CacheGate_RelayCmd`.
    ///
    /// PDB: `RelayContext::ProcessRelayRequest` (0x1bb30), `CacheGateChannel::SendRelayRequest` (0x7000).
    fn process_relay_request<P: Command + Encode>(
        &mut self,
        cx: &mut PoCx<'_>,
        context: RelayContext,
        packet: &P,
    ) -> bool {
        let header = context.economy_header;
        if let Err(e) = self
            .relays
            .add_context(header.relay_tid, context, self.relay_limit(cx))
        {
            error!("[relay-context], {e}");
            return false;
        }
        let relay = RelayHeader {
            from_wid: self.cfg.service_wid,
            to_wid: header.to_wid,
            relay_tid: header.relay_tid,
            hint: P::CMD,
            reserved: 0,
        };
        let sent = self.link_send(cx, cmd::CACHEGATE_RELAY, |w| {
            relay.encode(w)?;
            w.u16(P::CMD)?;
            packet.encode(w)
        });
        if !sent {
            self.relays.remove_context(header.relay_tid);
            return false;
        }
        self.relays.set_waiting(header.relay_tid);
        true
    }

    /// Starts the relay of a world request, on `owner_of(target_wid)`.
    ///
    /// PDB: the tails of `HandlePostOfficeService_RetrieveCharacterInfoReq`
    /// (0x1fdd0) and `HandlePostOfficeService_CheckPostCapacityReq` (0x20250).
    pub(crate) fn relay_request(&mut self, cx: &mut PoCx<'_>, request: RelayRequest) {
        let RelayRequest {
            session,
            game_tid,
            target_wid,
            ..
        } = request;
        let ok = if self.check_destination_service_state(target_wid) {
            let economy_header = self.economy_header(target_wid);
            match request.kind {
                RelayRequestKind::RetrieveCharacterInfo {
                    target_character_name,
                } => self.process_relay_request(
                    cx,
                    RelayContext {
                        economy_header,
                        request: RelayRequestData::RetrieveCharacterInfo { session, game_tid },
                    },
                    &CacheEconomyRetrieveCharacterInfo {
                        header: economy_header,
                        game_tid,
                        target_character_name: target_character_name.units(),
                    },
                ),
                RelayRequestKind::CheckPostCapacity { target_pc_id } => self.process_relay_request(
                    cx,
                    RelayContext {
                        economy_header,
                        request: RelayRequestData::CheckPostCapacity { session, game_tid },
                    },
                    &CacheEconomyCheckPostCapacity {
                        header: economy_header,
                        game_tid,
                        target_pc_id,
                    },
                ),
            }
            .then_some(())
            .ok_or(Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR)
        } else {
            Err(Reason::POSTOFFICE_SERVICE_SERVICE_NOT_AVAILABLE)
        };
        let Err(reason) = ok else {
            return;
        };
        match request.kind {
            RelayRequestKind::RetrieveCharacterInfo { .. } => self.send_to(
                cx,
                session,
                &PostOfficeServiceRetrieveCharacterInfoFail {
                    game_tid,
                    fail_reason: reason.0,
                },
            ),
            RelayRequestKind::CheckPostCapacity { .. } => {
                self.send_to(
                    cx,
                    session,
                    &PostOfficeServiceCheckPostCapacityFail {
                        game_tid,
                        fail_reason: reason.0,
                    },
                );
            }
        }
    }

    /// Handles a parsed CacheGate packet on the shard that made the relay id.
    ///
    /// PDB: the common tail of the handlers of `CacheEconomyPacketHandler.cpp`,
    /// `HandleCacheGateRelayFail` (0x8540) and `HandleCacheGateRelayInvalid` (0x8a60).
    pub(crate) fn relay_reply(&mut self, cx: &mut PoCx<'_>, reply: RelayReply) {
        use RelayReplyBody as B;
        let relay_tid = reply.header.relay_tid;
        let Some(context) = self.relays.get_context(relay_tid).copied() else {
            error!("[cache-economy], no such relay context, relayTid:0x{relay_tid:X}");
            return;
        };
        let name = context.request.name();
        let response = match reply.body {
            B::RelayFail { relay_fail_reason } => {
                error!(
                    "[cachegate], {name} relay error, relayTid:0x{relay_tid:X}, relayFailReason:{relay_fail_reason}"
                );
                RelayResponse {
                    result_state: ResultState::RELAY_ERROR,
                    fail_reason: relay_fail_reason,
                }
            }
            B::RelayInvalid { relay_invalid_reason } => {
                error!(
                    "[cachegate], invalid {name} relay, relayTid:0x{relay_tid:X}, relayInvalidReason:{relay_invalid_reason}"
                );
                RelayResponse {
                    result_state: ResultState::RELAY_ERROR,
                    fail_reason: relay_invalid_reason,
                }
            }
            body => {
                let request = context.economy_header;
                if request != reply.header {
                    error!(
                        "[cache-economy], economy header mismatch; invalid economy header, request:({}, {}, 0x{:X}), response:({}, {}, 0x{:X})",
                        request.from_wid,
                        request.to_wid,
                        request.relay_tid,
                        reply.header.from_wid,
                        reply.header.to_wid,
                        reply.header.relay_tid
                    );
                    return;
                }
                // LIFT: the C++ trusts that the response command fits the context class. The port checks it.
                if !context.request.accepts(&body) {
                    error!(
                        "[cache-economy], response does not fit the {name} request, relayTid:0x{relay_tid:X}"
                    );
                    return;
                }
                match body {
                    // BUG(fixed): 0x5490: the ping fail handler logs the "deliver post fail" text. Fix: log the ping text. Client sees: same.
                    B::PingFail { fail_reason, .. }
                    | B::RetrieveCharacterInfoFail { fail_reason, .. }
                    | B::CheckPostCapacityFail { fail_reason, .. }
                    | B::DeliverPostFail { fail_reason } => RelayResponse {
                        result_state: ResultState::FAILURE,
                        fail_reason,
                    },
                    _ => RelayResponse {
                        result_state: ResultState::SUCCESS,
                        fail_reason: 0,
                    },
                }
            }
        };
        match self.relays.take_waiting(relay_tid) {
            Ok(context) => self.process_relay_response(cx, context, response, reply.body),
            Err(e) => error!("[relay-context], {e}"),
        }
    }

    /// PDB: `RelayTimeoutChecker::OnTimer`, `RelayContext::ProcessRelayTimeout` (0x1c480).
    pub(crate) fn check_relay_timeout(&mut self, cx: &mut PoCx<'_>) {
        while let Some((_, context)) = self.relays.take_expired(cx.now) {
            let fail_reason = match context.request {
                RelayRequestData::RetrieveCharacterInfo { .. } => {
                    Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT.0
                }
                RelayRequestData::CheckPostCapacity { .. } => {
                    Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT.0
                }
                RelayRequestData::Ping | RelayRequestData::DeliverPost { .. } => 0,
            };
            let response = RelayResponse {
                result_state: ResultState::RELAY_TIMEOUT,
                fail_reason,
            };
            // The body is not read for a timeout.
            self.process_relay_response(
                cx,
                context,
                response,
                RelayReplyBody::RelayFail { relay_fail_reason: 0 },
            );
        }
    }

    /// PDB: `RelayContext::ProcessRelayResponse` (0x1c090) and the
    /// `processRelayResponse` of each subclass.
    fn process_relay_response(
        &mut self,
        cx: &mut PoCx<'_>,
        context: RelayContext,
        response: RelayResponse,
        body: RelayReplyBody,
    ) {
        let to_wid = context.economy_header.to_wid;
        let success = response.result_state == ResultState::SUCCESS;
        match context.request {
            RelayRequestData::Ping => {
                let ping_seq = match body {
                    RelayReplyBody::PingOk { ping_seq } | RelayReplyBody::PingFail { ping_seq, .. } => {
                        ping_seq
                    }
                    _ => 0,
                };
                self.process_ping_response(cx, to_wid, response, ping_seq);
            }
            RelayRequestData::RetrieveCharacterInfo { session, game_tid } => match body {
                RelayReplyBody::RetrieveCharacterInfoOk { result_pc_id, .. } if success => {
                    self.send_to(
                        cx,
                        session,
                        &PostOfficeServiceRetrieveCharacterInfoOk {
                            game_tid,
                            result_pc_id,
                        },
                    );
                }
                _ => {
                    let fail_reason = convert_retrieve_character_info_fail_reason(response).0;
                    self.send_to(
                        cx,
                        session,
                        &PostOfficeServiceRetrieveCharacterInfoFail {
                            game_tid,
                            fail_reason,
                        },
                    );
                }
            },
            RelayRequestData::CheckPostCapacity { session, game_tid } => {
                if success {
                    self.send_to(cx, session, &PostOfficeServiceCheckPostCapacityOk { game_tid });
                } else {
                    let fail_reason = convert_check_post_capacity_fail_reason(response).0;
                    self.send_to(
                        cx,
                        session,
                        &PostOfficeServiceCheckPostCapacityFail {
                            game_tid,
                            fail_reason,
                        },
                    );
                }
            }
            RelayRequestData::DeliverPost { post_id } => {
                self.process_deliver_post_response(cx, to_wid, post_id, response);
            }
        }
    }

    // ---- ping ----

    fn add_next_ping(&self, cx: &mut PoCx<'_>, wid: u16) {
        cx.set_timer_in(
            ping_timer(wid),
            PostOfficeConfig::seconds_to_ms(self.cfg.ping_interval),
        );
    }

    /// PDB: `PingGenerator::OnTimer` (0x4d70), `PingGenerator::sendPing` (0x4ed0).
    pub(crate) fn ping_generator_on_timer(&mut self, cx: &mut PoCx<'_>, wid: u16) {
        if !self.cachegate_available {
            error!("[ping-generator], cannot send ping relay request, wid:{wid}");
            self.add_next_ping(cx, wid);
            return;
        }
        let economy_header = self.economy_header(wid);
        let Some(watchdog) = self.watchdogs.get(wid) else {
            return;
        };
        watchdog.ping_seq += 1;
        let ping_seq = watchdog.ping_seq;
        let context = RelayContext {
            economy_header,
            request: RelayRequestData::Ping,
        };
        if !self.process_relay_request(
            cx,
            context,
            &CacheEconomyPing {
                header: economy_header,
                ping_seq,
            },
        ) {
            error!("[ping-generator], failed to process ping relay request, wid:{wid}");
            self.add_next_ping(cx, wid);
        }
    }

    /// PDB: `PingRelayContext::processRelayResponse` (0xabd0).
    fn process_ping_response(&mut self, cx: &mut PoCx<'_>, wid: u16, response: RelayResponse, ping_seq: u64) {
        let Some(current) = self.watchdogs.get(wid).map(|w| w.ping_seq) else {
            return;
        };
        let available = match response.result_state {
            ResultState::SUCCESS | ResultState::FAILURE => {
                if response.result_state == ResultState::FAILURE {
                    error!(
                        "[ping-relay], ping failure, wid:{wid}, failReason:{}",
                        response.fail_reason
                    );
                }
                if ping_seq != current {
                    // ❓ The C++ returns here and adds no next ping. The port keeps that.
                    error!(
                        "[ping-relay], exception occurred; ping sequence number mismatch, wid:{wid}, pingSeq:{ping_seq}, currentPingSeq:{current}"
                    );
                    return;
                }
                response.result_state == ResultState::SUCCESS
            }
            _ => false,
        };
        self.watchdogs.set_service_state(wid, available);
        self.add_next_ping(cx, wid);
    }

    // ---- deliver post ----

    /// Sends the post to its world with a fragment relay.
    ///
    /// PDB: `PostDeliveryEvent::deliverPost`, `CacheGateChannel::SendFragmentRelayRequest` (0x71e0).
    pub(crate) fn deliver_post(&mut self, cx: &mut PoCx<'_>, recipient_wid: u16, post_id: i64) {
        let economy_header = self.economy_header(recipient_wid);
        let relay_tid = economy_header.relay_tid;
        let relay = RelayHeader {
            from_wid: self.cfg.service_wid,
            to_wid: recipient_wid,
            relay_tid,
            hint: cmd::CACHEECONOMY_DELIVER_POST,
            reserved: 0,
        };
        let Some(post) = self.posts.get_context(post_id) else {
            error!("[post-delivery], no such post context, postId:0x{post_id:X}");
            return;
        };
        if post.post_status != PostStatus::REGISTERED && post.post_status != PostStatus::RETRY_READY {
            error!(
                "[post-delivery], invalid post status, postId:0x{post_id:X}, postStatus:{}",
                post.post_status.0
            );
            self.posts.remove_context(post_id);
            return;
        }
        let mut payload = std::mem::take(&mut self.scratch);
        payload.clear();
        let composed = (|| {
            let mut w = Writer::new(&mut payload, DELIVER_PAYLOAD_LIMIT);
            relay.encode(&mut w)?;
            w.u16(cmd::CACHEECONOMY_DELIVER_POST)?;
            economy_header.encode(&mut w)?;
            post.encode_deliver(&mut w)
        })();
        let context = RelayContext {
            economy_header,
            request: RelayRequestData::DeliverPost { post_id },
        };
        let mut sent = crate::post_office_daemon::log_send(composed)
            && self
                .relays
                .add_context(relay_tid, context, self.relay_limit(cx))
                .is_ok();
        if sent {
            for (total, chunk) in fragments(&payload) {
                let frame = |w: &mut Writer<'_>| -> Result<(), EncodeError> {
                    w.i32(total)?.put(chunk)?;
                    Ok(())
                };
                if !self.link_send(cx, cmd::CACHEGATE_FRAGMENT_RELAY, frame) {
                    sent = false;
                    break;
                }
            }
        }
        self.scratch = payload;
        if sent {
            self.relays.set_waiting(relay_tid);
            if let Some(post) = self.posts.get_context(post_id) {
                post.post_status = PostStatus::DELIVERING;
            }
        } else {
            error!("[post-delivery], failed to send deliver post relay request, postId:0x{post_id:X}");
            self.relays.remove_context(relay_tid);
            self.posts.remove_context(post_id);
            self.unsent.register_unsent_post(recipient_wid, post_id, false);
        }
    }

    /// PDB: `DeliverPostRelayContext::processRelayResponse`.
    fn process_deliver_post_response(
        &mut self,
        cx: &mut PoCx<'_>,
        recipient_wid: u16,
        post_id: i64,
        response: RelayResponse,
    ) {
        let Some(post) = self.posts.get_context(post_id) else {
            error!("[deliver-post], no such post context, postId:0x{post_id:X}");
            return;
        };
        if post.post_status != PostStatus::DELIVERING {
            error!(
                "[deliver-post], invalid post status, postId:0x{post_id:X}, postStatus:{}",
                post.post_status.0
            );
            return;
        }
        match response.result_state {
            ResultState::SUCCESS => {
                post.post_status = PostStatus::DELIVERY_SUCCESS;
                cx.job(Job::UpdateStatusToDeliverySuccess { post_id });
                info!("[deliver-post], deliver post success, postId:0x{post_id:X}");
            }
            ResultState::FAILURE if response.fail_reason == 18 => {
                post.post_status = PostStatus::DELIVERY_SUCCESS_BY_FAILURE;
                cx.job(Job::UpdateStatusToDeliverySuccess { post_id });
            }
            ResultState::FAILURE => {
                post.post_status = PostStatus::DELIVERY_FAILURE;
                error!(
                    "[deliver-post], deliver post failure, postId:0x{post_id:X}, failReason:{}",
                    response.fail_reason
                );
                cx.job(Job::UpdateStatusToDeliveryFailure { post_id });
            }
            _ => {
                post.post_status = PostStatus::REGISTERED;
                self.unsent.register_unsent_post(recipient_wid, post_id, false);
            }
        }
        self.posts.remove_context(post_id);
    }
}
