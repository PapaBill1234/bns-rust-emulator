//! The relay requests of PostOfficeDaemon.
//!
//! C++ source: `RelayContext.cpp`, `PingRelay.cpp`, `PingGenerator.cpp`,
//! `RetrieveCharacterInfoRelay.cpp`, `CheckPostCapacityRelay.cpp`,
//! `DeliverPostRelay.cpp`, `RelayTimeoutChecker.cpp`,
//! `CacheEconomyPacketHandler.cpp`.
//!
//! The C++ has one `RelayContext` subclass for each request. The port has
//! one enum, [`RelayRequestData`], and the table of the `economy` crate.

use contract::{Command, Decode, Encode, EncodeError, Reader, SessionId, WStr};
use economy::{EconomyHeader, RelayResponse, ResultState};
use proto::cache_economy::{
    CacheEconomyCheckPostCapacityFail, CacheEconomyCheckPostCapacityOk, CacheEconomyCheckPostCapacityReq,
    CacheEconomyDeliverPostFail, CacheEconomyDeliverPostItem, CacheEconomyDeliverPostOk,
    CacheEconomyDeliverPostReq, CacheEconomyPacketCommand, CacheEconomyPingFail, CacheEconomyPingOk,
    CacheEconomyPingReq, CacheEconomyRetrieveCharacterInfoFail, CacheEconomyRetrieveCharacterInfoOk,
    CacheEconomyRetrieveCharacterInfoReq,
};
use proto::cache_gate::{
    CacheGatePacketCommand, CacheGateRelayFail, CacheGateRelayInvalid, OuterWorldDdataHeader,
};
use proto::fragment::FragmentPacket;
use proto::post_office_service::{
    PostOfficeServiceCheckPostCapacityFail, PostOfficeServiceCheckPostCapacityOk,
    PostOfficeServiceFailReason as Reason, PostOfficeServiceRetrieveCharacterInfoFail,
    PostOfficeServiceRetrieveCharacterInfoOk,
};
use proto::{FieldSink, Fields};
use tracing::{debug, error, info};

use crate::post_context::{AttachedItemInfo, MAX_NAME_UNITS, PostInfo, PostStatus};
use crate::post_office_config::PostOfficeConfig;
use crate::post_office_daemon::{PoCx, PostOfficeDaemon};
use crate::post_office_db::Job;

/// The first command of the CacheEconomy table. PDB: `CACHEECONOMY_CMD_MIN` is the entry before it.
const CACHEECONOMY_FIRST: u16 = CacheEconomyPacketCommand::CACHE_ECONOMY_HELLO_REQ_CMD.0 - 1;

/// The fixed bytes of one item of the deliver packet (`"QQqihq"`). The C++ constant in
/// `PostContext::ComposeDeliveryPacket` is `2 * (wcslen(xml) + 1) + 24`.
const DELIVER_ITEM_FIXED: usize = 24;

/// The economy header of a decoded packet. PDB: `EconomyHeader`; the C++ fields are `unsigned short`
/// and `unsigned long long`.
const fn economy_header(from_wid: i16, to_wid: i16, relay_tid: i64) -> EconomyHeader {
    EconomyHeader {
        from_wid: from_wid.cast_unsigned(),
        to_wid: to_wid.cast_unsigned(),
        relay_tid: relay_tid.cast_unsigned(),
    }
}

/// Adds the UTF-16LE bytes of a text to `buf`. Returns the range of the text.
fn push_wide(buf: &mut Vec<u8>, units: &[u16]) -> std::ops::Range<usize> {
    let start = buf.len();
    buf.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    start..buf.len()
}

/// The text with no units.
// LIFT: `WStr` has no empty constant. An empty slice has an even length, so `None` can not occur.
const EMPTY: WStr<'static> = match WStr::from_bytes(&[]) {
    Some(text) => text,
    None => unreachable!(),
};

/// A view of a text in `buf`.
fn wide<'a>(buf: &'a [u8], range: &std::ops::Range<usize>) -> WStr<'a> {
    buf.get(range.clone()).and_then(WStr::from_bytes).unwrap_or(EMPTY)
}

/// A character name of at most 32 units, with no heap data. The bytes are UTF-16LE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterName {
    /// The length in bytes.
    len: u8,
    bytes: [u8; 2 * MAX_NAME_UNITS],
}

impl CharacterName {
    /// Copies at most 32 units.
    #[must_use]
    pub fn new(name: WStr<'_>) -> Self {
        let mut copy = Self {
            len: 0,
            bytes: [0; 2 * MAX_NAME_UNITS],
        };
        for (slot, byte) in copy.bytes.iter_mut().zip(name.as_bytes()) {
            *slot = *byte;
            copy.len += 1;
        }
        copy.len &= !1;
        copy
    }

    /// The name as a packet field.
    #[must_use]
    pub fn wstr(&self) -> WStr<'_> {
        self.bytes
            .get(..usize::from(self.len))
            .and_then(WStr::from_bytes)
            .unwrap_or(EMPTY)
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
        target_pc_id: i64,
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
    RetrieveCharacterInfoOk { game_tid: u64, result_pc_id: i64 },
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
    RetrieveCharacterInfo { request_wid: u16, game_tid: u64 },
    /// PDB: `CheckPostCapacityRelayContext`.
    CheckPostCapacity { request_wid: u16, game_tid: u64 },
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
/// PDB: `HandleCacheGateRelay` (PostOfficeDaemon 0x8070), `HandleCacheGateFragmentRelay` (0x82c0).
/// The table `CacheEconomyPacketClientSideHandlerList` (0x976c0) picks the handler. A null entry
/// gives "invalid cache economy packet command".
pub(crate) fn parse_cache_gate_relay(service_wid: u16, body: &[u8]) -> Option<RelayReply> {
    use CacheEconomyPacketCommand as C;
    use RelayReplyBody as B;
    let mut r = Reader::new(body);
    let (Ok(relay), Ok(economy_cmd)) = (OuterWorldDdataHeader::decode(&mut r), r.u16()) else {
        error!("[cachegate], failed to decompose packet");
        return None;
    };
    debug!(
        "[cachegate], decomposed packet, fromWid:{}, toWid:{}, relayTid:0x{:X}, hint:{}, reserved:{}, economyCmd:{economy_cmd}",
        relay.from_wid, relay.to_wid, relay.tid, relay.hint, relay.reserved
    );
    if service_wid != relay.to_wid {
        error!(
            "[cachegate], invalid destination, serviceWid:{service_wid}, fromWid:{}, toWid:{}, relayTid:0x{:X}",
            relay.from_wid, relay.to_wid, relay.tid
        );
        return None;
    }
    // BUG(fixed): 0x8070, 0x82c0: the C++ uses `economyCmd - 1024` as a table index with no range check. Fix: refuse a command out of the table. Client sees: same.
    if !(CACHEECONOMY_FIRST..C::CACHEECONOMY_CMD_MAX.0).contains(&economy_cmd) {
        error!("[cachegate], invalid cache economy packet command, command:{economy_cmd}");
        return None;
    }
    let r = &mut r;
    let (header, body) = match C(economy_cmd) {
        // PDB: `HandleCacheEconomyPingOk` (0x5120), "hhhqq".
        C::CACHE_ECONOMY_PING_OK_CMD => {
            let p: CacheEconomyPingOk = decode(r)?;
            let body = B::PingOk {
                ping_seq: p.ping_seq.cast_unsigned(),
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyPingFail` (0x5490), "hhhqqE".
        C::CACHE_ECONOMY_PING_FAIL_CMD => {
            let p: CacheEconomyPingFail = decode(r)?;
            let body = B::PingFail {
                ping_seq: p.ping_seq.cast_unsigned(),
                fail_reason: p.fail_reason.0,
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyRetrieveCharacterInfoOk` (0x57f0), "hhhqqq".
        C::CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_OK_CMD => {
            let p: CacheEconomyRetrieveCharacterInfoOk = decode(r)?;
            let body = B::RetrieveCharacterInfoOk {
                game_tid: p.game_tid.cast_unsigned(),
                result_pc_id: p.result_pc_id,
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyRetrieveCharacterInfoFail` (0x5b80), "hhhqqE".
        C::CACHE_ECONOMY_RETRIEVE_CHARACTER_INFO_FAIL_CMD => {
            let p: CacheEconomyRetrieveCharacterInfoFail = decode(r)?;
            let body = B::RetrieveCharacterInfoFail {
                game_tid: p.game_tid.cast_unsigned(),
                fail_reason: p.fail_reason.0,
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyCheckPostCapacityOk` (0x5ee0), "hhhqq".
        C::CACHE_ECONOMY_CHECK_POST_CAPACITY_OK_CMD => {
            let p: CacheEconomyCheckPostCapacityOk = decode(r)?;
            let body = B::CheckPostCapacityOk {
                game_tid: p.game_tid.cast_unsigned(),
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyCheckPostCapacityFail` (0x6260), "hhhqqE".
        C::CACHE_ECONOMY_CHECK_POST_CAPACITY_FAIL_CMD => {
            let p: CacheEconomyCheckPostCapacityFail = decode(r)?;
            let body = B::CheckPostCapacityFail {
                game_tid: p.game_tid.cast_unsigned(),
                fail_reason: p.fail_reason.0,
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyDeliverPostOk` (0x65c0), "hhhq".
        C::CACHE_ECONOMY_DELIVER_POST_OK_CMD => {
            let p: CacheEconomyDeliverPostOk = decode(r)?;
            (
                economy_header(p.from_wid, p.to_wid, p.relay_tid),
                B::DeliverPostOk,
            )
        }
        // PDB: `HandleCacheEconomyDeliverPostFail` (0x6920), "hhhqE".
        C::CACHE_ECONOMY_DELIVER_POST_FAIL_CMD => {
            let p: CacheEconomyDeliverPostFail = decode(r)?;
            let body = B::DeliverPostFail {
                fail_reason: p.fail_reason.0,
            };
            (economy_header(p.from_wid, p.to_wid, p.relay_tid), body)
        }
        // PDB: `HandleCacheEconomyHelloOk` (0x6c90), `HandleCacheEconomyHelloFail` (0x6d30),
        // PDB: `HandleCacheEconomyFail` (0x6dd0), `HandleCacheEconomyRemovePawnOk` (0x6e70),
        // PDB: `HandleCacheEconomyRemovePawnFail` (0x6f10). Each logs and does nothing.
        C::CACHE_ECONOMY_HELLO_OK_CMD
        | C::CACHE_ECONOMY_HELLO_FAIL_CMD
        | C::CACHE_ECONOMY_FAIL_CMD
        | C::CACHE_ECONOMY_REMOVE_PAWN_OK_CMD
        | C::CACHE_ECONOMY_REMOVE_PAWN_FAIL_CMD => {
            error!("[cache-economy], not support packet command, command:{economy_cmd}");
            return None;
        }
        // The null entries of the table: the request commands and the free slots.
        _ => {
            error!("[cachegate], invalid cache economy packet command, command:{economy_cmd}");
            return None;
        }
    };
    debug!(
        "[cache-economy], decomposed packet, fromWid:{}, toWid:{}, relayTid:0x{:X}, {body:?}",
        header.from_wid, header.to_wid, header.relay_tid
    );
    let invalid = header.relay_tid == 0
        || match body {
            B::RetrieveCharacterInfoOk {
                game_tid,
                result_pc_id,
            } => game_tid == 0 || result_pc_id == 0,
            B::RetrieveCharacterInfoFail { game_tid, .. }
            | B::CheckPostCapacityOk { game_tid }
            | B::CheckPostCapacityFail { game_tid, .. } => game_tid == 0,
            _ => false,
        };
    if invalid {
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
    // The fail reason has the format letter `E`. `E` is 2 bytes: `BloodLib/source/PacketBuffer.cpp`,
    // `case 'E'` (with `'h'`).
    let mut r = Reader::new(body);
    let parsed = if invalid {
        CacheGateRelayInvalid::decode(&mut r).map(|p| {
            (
                economy_header(p.from_wid, p.to_wid, p.relay_tid),
                p.hint.cast_unsigned(),
                p.relay_invalid_reason.cast_unsigned(),
            )
        })
    } else {
        CacheGateRelayFail::decode(&mut r).map(|p| {
            (
                economy_header(p.from_wid, p.to_wid, p.relay_tid),
                p.hint.cast_unsigned(),
                p.relay_fail_reason.0,
            )
        })
    };
    let Ok((header, hint, reason)) = parsed else {
        error!("[cachegate], failed to decompose packet");
        return None;
    };
    if service_wid != header.to_wid {
        error!(
            "[cachegate], invalid destination, serviceWid:{service_wid}, fromWid:{}, toWid:{}, relayTid:0x{:X}",
            header.from_wid, header.to_wid, header.relay_tid
        );
        return None;
    }
    let known = [
        CacheEconomyPingReq::CMD,
        CacheEconomyRetrieveCharacterInfoReq::CMD,
        CacheEconomyCheckPostCapacityReq::CMD,
        CacheEconomyDeliverPostReq::CMD,
    ];
    if !known.contains(&hint) {
        error!("[cachegate], invalid request packet command, command:{hint}");
        return None;
    }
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
            Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER
        }
        (ResultState::FAILURE, 11) => Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC,
        (ResultState::RELAY_ERROR, 3 | 9) => Reason::POSTOFFICESERVICE_SERVICE_NOT_AVAILABLE,
        (ResultState::RELAY_ERROR, 8) => {
            Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_WORLD
        }
        (ResultState::RELAY_ERROR, 10 | 11) => Reason::POSTOFFICESERVICE_SYSTEM_ERROR,
        (ResultState::RELAY_TIMEOUT, _) => Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT,
        _ => Reason::POSTOFFICESERVICE_UNKNOWN_ERROR,
    }
}

/// PDB: `CheckPostCapacityRelayContext::convertFailReason` (0x9740).
pub(crate) const fn convert_check_post_capacity_fail_reason(response: RelayResponse) -> Reason {
    match (response.result_state, response.fail_reason) {
        (ResultState::FAILURE, 14) => Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER,
        (ResultState::FAILURE, 15) => Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC,
        (ResultState::FAILURE, 16) => {
            Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS
        }
        (ResultState::RELAY_ERROR, 3 | 9) => Reason::POSTOFFICESERVICE_SERVICE_NOT_AVAILABLE,
        (ResultState::RELAY_ERROR, 8) => Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_WORLD,
        (ResultState::RELAY_ERROR, 10 | 11) => Reason::POSTOFFICESERVICE_SYSTEM_ERROR,
        (ResultState::RELAY_TIMEOUT, _) => Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT,
        _ => Reason::POSTOFFICESERVICE_UNKNOWN_ERROR,
    }
}

/// Composes `CacheGate_FragmentRelayCmd` with `CacheEconomy_DeliverPostReqCmd`:
/// `"hihhqhq"` + `"hhhqqQcqqoQhqosshqsssCQQqihqs;"`.
///
/// The caller is `CacheGateChannel::SendFragmentRelayRequest` (PostOfficeDaemon 0x71e0).
///
/// PDB: `CacheGateChannel::composeRelayHeader` (PostOfficeDaemon 0x7670, the `FragmentPacket` form).
/// PDB: `CacheGateChannel::combineFragmentRelayFormat` (0x7410). It joins the two formats above.
/// The port composes the two parts one after the other. The joined format has no overflow case.
/// PDB: `DeliverPostRelayContext::ComposeRequestPacket` (0x10350).
/// PDB: `PostContext::ComposeDeliveryPacket` (0x116e0).
fn compose_delivery_packet(
    packet: &mut FragmentPacket,
    texts: &mut Vec<u8>,
    relay: &OuterWorldDdataHeader,
    economy_header: EconomyHeader,
    post: &PostInfo,
) -> Result<(), EncodeError> {
    texts.clear();
    let ranges = [
        push_wide(texts, &post.sender_world_name),
        push_wide(texts, &post.sender_name),
        push_wide(texts, &post.recipient_name),
        push_wide(texts, &post.post_title),
        push_wide(texts, &post.post_message),
    ];
    let [
        sender_world_name,
        sender_name,
        recipient_name,
        post_title,
        post_message,
    ] = ranges.each_ref().map(|range| wide(texts, range));
    packet.compose(relay)?;
    packet.field(&CacheEconomyDeliverPostReq::CMD)?;
    packet.compose(&CacheEconomyDeliverPostReq {
        from_wid: economy_header.from_wid.cast_signed(),
        to_wid: economy_header.to_wid.cast_signed(),
        relay_tid: economy_header.relay_tid.cast_signed(),
        post_id: post.post_id,
        post_type: post.post_type.cast_unsigned(),
        delivery_reason: post.delivery_reason.cast_unsigned(),
        invoice_id: post.invoice_id,
        post_hint: post.post_hint,
        reserved_hint: post.reserved_hint,
        sender_service_type: post.sender_service_type.cast_unsigned(),
        sender_wid: post.sender_wid.cast_signed(),
        sender_pc_id: post.sender_pc_id,
        sender_account_id: post.sender_account_id,
        sender_world_name,
        sender_name,
        recipient_wid: post.recipient_wid.cast_signed(),
        recipient_pc_id: post.recipient_pc_id,
        recipient_name,
        post_title,
        post_message,
    })?;
    packet.start_repeat()?;
    for item in &post.items {
        compose_delivery_item(packet, texts, item)?;
        packet.inc_repeat_count()?;
    }
    packet.pop_repeat_count()
}

/// One turn of the item loop of `PostContext::ComposeDeliveryPacket`.
fn compose_delivery_item(
    packet: &mut FragmentPacket,
    texts: &mut Vec<u8>,
    item: &AttachedItemInfo,
) -> Result<(), EncodeError> {
    texts.clear();
    let xml = push_wide(texts, &item.item_xml_data);
    // C++: `if ((unsigned short)FreeSize() <= 2 * (wcslen(xml) + 1) + 24) Allocate();`
    if packet.free_size() <= 2 * (item.item_xml_data.len() + 1) + DELIVER_ITEM_FIXED {
        packet.allocate();
    }
    packet.compose(&CacheEconomyDeliverPostItem {
        item_type: item.item_type.cast_unsigned(),
        item_category: item.item_category.cast_unsigned(),
        item_instance_id: item.item_instance_id,
        item_data_id: item.item_data_id,
        item_level: item.item_level,
        item_amount: item.item_amount,
        item_xml_data: wide(texts, &xml),
    })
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

    /// The time limit of a new relay context. `None` when `relay-timeout-interval` is 0.
    ///
    // PARITY: the C++ limit is `_time64(nullptr) + interval` in seconds (0x1bb30), and the 1 s
    // checker ends a request when `limit < now`: 0 to 2 s after the interval. The port counts in
    // ms: 0 to 1 s after the interval. The peer sees the same timeout result.
    fn relay_limit(&self, cx: &PoCx<'_>) -> Option<contract::Millis> {
        let interval = PostOfficeConfig::seconds_to_ms(self.cfg.relay_timeout_interval);
        (interval > 0).then(|| cx.now + interval)
    }

    /// Adds the context and sends one `CacheGate_RelayCmd`. The C++ `processRelayRequest` of
    /// each subclass is the same code with an other name in the logs.
    ///
    /// PDB: `RelayContext::ProcessRelayRequest` (0x1bb30), `CacheGateChannel::SendRelayRequest` (0x7000).
    /// PDB: `PingRelayContext::processRelayRequest` (PostOfficeDaemon 0xaad0).
    /// PDB: `RetrieveCharacterInfoRelayContext::processRelayRequest` (0x1de30).
    /// PDB: `CheckPostCapacityRelayContext::processRelayRequest` (0x9180).
    fn process_relay_request<P: Command + Encode>(
        &mut self,
        cx: &mut PoCx<'_>,
        context: RelayContext,
        packet: &P,
    ) -> bool {
        let header = context.economy_header;
        let name = context.request.name();
        if let Err(e) = self
            .relays
            .add_context(header.relay_tid, context, self.relay_limit(cx))
        {
            error!("[relay-context], {e}");
            return false;
        }
        // PDB: `CacheGateChannel::composeRelayHeader` (0x75a0, the `Packet` form) writes this header.
        // PDB: `PingRelayContext::MakeRelayHeader` (0xaf30), hint 1031.
        // PDB: `RetrieveCharacterInfoRelayContext::MakeRelayHeader` (0x1e110), hint 1037.
        // PDB: `CheckPostCapacityRelayContext::MakeRelayHeader` (0x9450), hint 1040.
        let relay = OuterWorldDdataHeader {
            from_wid: self.cfg.service_wid,
            to_wid: header.to_wid,
            tid: header.relay_tid,
            hint: P::CMD,
            reserved: 0,
        };
        let sent = self.link_send(cx, CacheGatePacketCommand::CACHE_GATE_RELAY_CMD.0, |w| {
            relay.fields(w)?;
            w.u16(P::CMD)?;
            packet.encode(w)
        });
        let relay_tid = header.relay_tid;
        if !sent {
            error!("[relay-context], failed to send {name} relay request, relayTid:0x{relay_tid:X}");
            error!("[relay-context], failed to send relay request packet, relayTid:0x{relay_tid:X}");
            self.relays.remove_context(relay_tid);
            return false;
        }
        info!("[relay-context], sent {name} relay request, relayTid:0x{relay_tid:X}");
        self.relays.set_waiting(relay_tid);
        true
    }

    /// Starts the relay of a world request, on `owner_of(target_wid)`.
    ///
    /// The tails of `HandlePostOfficeServiceRetrieveCharacterInfoReq` (PostOfficeDaemon 0x1fdd0)
    /// and `HandlePostOfficeServiceCheckPostCapacityReq` (0x20250).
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
                    // PDB: `RetrieveCharacterInfoRelayContext::RetrieveCharacterInfoRelayContext` (0x1f650).
                    RelayContext {
                        economy_header,
                        request: RelayRequestData::RetrieveCharacterInfo {
                            request_wid: request.request_wid,
                            game_tid,
                        },
                    },
                    // PDB: `RetrieveCharacterInfoRelayContext::ComposeRequestPacket` (0x1e150), "hhhqqs".
                    &CacheEconomyRetrieveCharacterInfoReq {
                        from_wid: economy_header.from_wid.cast_signed(),
                        to_wid: economy_header.to_wid.cast_signed(),
                        relay_tid: economy_header.relay_tid.cast_signed(),
                        game_tid: game_tid.cast_signed(),
                        target_character_name: target_character_name.wstr(),
                    },
                ),
                RelayRequestKind::CheckPostCapacity { target_pc_id } => self.process_relay_request(
                    cx,
                    RelayContext {
                        economy_header,
                        request: RelayRequestData::CheckPostCapacity {
                            request_wid: request.request_wid,
                            game_tid,
                        },
                    },
                    // PDB: `CheckPostCapacityRelayContext::ComposeRequestPacket` (0x9490), "hhhqqq".
                    &CacheEconomyCheckPostCapacityReq {
                        from_wid: economy_header.from_wid.cast_signed(),
                        to_wid: economy_header.to_wid.cast_signed(),
                        relay_tid: economy_header.relay_tid.cast_signed(),
                        game_tid: game_tid.cast_signed(),
                        target_pc_id,
                    },
                ),
            }
            .then_some(())
            .ok_or(Reason::POSTOFFICESERVICE_SYSTEM_ERROR)
        } else {
            Err(Reason::POSTOFFICESERVICE_SERVICE_NOT_AVAILABLE)
        };
        let Err(reason) = ok else {
            return;
        };
        let name = match request.kind {
            RelayRequestKind::RetrieveCharacterInfo { .. } => "retrieve character info",
            RelayRequestKind::CheckPostCapacity { .. } => "check post capacity",
        };
        if reason == Reason::POSTOFFICESERVICE_SERVICE_NOT_AVAILABLE {
            error!("[world-packet], cannot send {name} relay request");
        } else {
            error!("[world-packet], failed to send {name} relay request, gameTid:0x{game_tid:X}");
        }
        info!(
            "[world-packet], sent {name} failure ack, requestWid:{}, gameTid:0x{game_tid:X}, failReason:{}",
            request.request_wid, reason.0
        );
        match request.kind {
            RelayRequestKind::RetrieveCharacterInfo { .. } => self.send_to(
                cx,
                session,
                &PostOfficeServiceRetrieveCharacterInfoFail {
                    game_tid: game_tid.cast_signed(),
                    fail_reason: reason,
                },
            ),
            RelayRequestKind::CheckPostCapacity { .. } => {
                self.send_to(
                    cx,
                    session,
                    &PostOfficeServiceCheckPostCapacityFail {
                        game_tid: game_tid.cast_signed(),
                        fail_reason: reason,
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

    /// Ends each relay request after its limit. The C++ checker posts one `RelayTimeoutEvent` to
    /// the IOCP queue for each request. The port handles the request at once on the same shard.
    ///
    /// PDB: `RelayTimeoutChecker::checkRelayTimeout` (PostOfficeDaemon 0x1d830).
    /// PDB: `RelayTimeoutChecker::occurTimeoutEvent` (0x1db40), `RelayTimeoutEvent::HandleEvent` (0x1dd60).
    /// PDB: `RelayContext::ProcessRelayTimeout` (0x1c480).
    pub(crate) fn check_relay_timeout(&mut self, cx: &mut PoCx<'_>) {
        while let Some((relay_tid, context)) = self.relays.take_expired(cx.now) {
            let fail_reason = match context.request {
                // PDB: `RetrieveCharacterInfoRelayContext::processRelayTimeout` (0x1e0b0).
                RelayRequestData::RetrieveCharacterInfo { .. } => {
                    Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT.0
                }
                // PDB: `CheckPostCapacityRelayContext::processRelayTimeout` (0x9400).
                RelayRequestData::CheckPostCapacity { .. } => {
                    Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT.0
                }
                // PDB: `PingRelayContext::processRelayTimeout` (0xaed0).
                // PDB: `DeliverPostRelayContext::processRelayTimeout` (0x102c0).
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
            // LIFT: the C++ logs this text at the error level (RelayContext.cpp line 145).
            error!("[relay-context], succeeded to process relay timeout, relayTid:0x{relay_tid:X}");
        }
    }

    /// PDB: `RelayContext::ProcessRelayResponse` (0x1c090) and the
    /// `processRelayResponse` of each subclass. The client packet of each subclass is its
    /// `ComposeResponsePacket(Packet&)`: `RetrieveCharacterInfoRelayContext::ComposeResponsePacket`
    /// (PostOfficeDaemon 0x1e230) and `CheckPostCapacityRelayContext::ComposeResponsePacket`
    /// (0x9570). See the arms below.
    fn process_relay_response(
        &mut self,
        cx: &mut PoCx<'_>,
        context: RelayContext,
        response: RelayResponse,
        body: RelayReplyBody,
    ) {
        let to_wid = context.economy_header.to_wid;
        let relay_tid = context.economy_header.relay_tid;
        let success = response.result_state == ResultState::SUCCESS;
        match context.request {
            RelayRequestData::Ping => {
                let ping_seq = match body {
                    RelayReplyBody::PingOk { ping_seq } | RelayReplyBody::PingFail { ping_seq, .. } => {
                        ping_seq
                    }
                    _ => 0,
                };
                self.process_ping_response(cx, &context, response, ping_seq);
            }
            // PDB: `RetrieveCharacterInfoRelayContext::processRelayResponse` (0x1df30).
            // PDB: `RetrieveCharacterInfoRelayContext::ComposeResponsePacket` (0x1e230). SUCCESS gives
            // cmd 5 "hqq". FAILURE, RELAY_ERROR and RELAY_TIMEOUT give cmd 6 with `convertFailReason`.
            // LIFT: the C++ default case (an other result state: CRASH log, no packet) has no Rust
            // equivalent. `relay_reply` and `check_relay_timeout` make only the 4 states.
            RelayRequestData::RetrieveCharacterInfo {
                request_wid,
                game_tid,
            } => match body {
                RelayReplyBody::RetrieveCharacterInfoOk { result_pc_id, .. } if success => {
                    self.send_relay_response(
                        cx,
                        request_wid,
                        relay_tid,
                        &PostOfficeServiceRetrieveCharacterInfoOk {
                            game_tid: game_tid.cast_signed(),
                            result_pc_id,
                        },
                    );
                }
                _ => {
                    let fail_reason = convert_retrieve_character_info_fail_reason(response);
                    self.send_relay_response(
                        cx,
                        request_wid,
                        relay_tid,
                        &PostOfficeServiceRetrieveCharacterInfoFail {
                            game_tid: game_tid.cast_signed(),
                            fail_reason,
                        },
                    );
                }
            },
            // PDB: `CheckPostCapacityRelayContext::processRelayResponse` (0x9280).
            // PDB: `CheckPostCapacityRelayContext::ComposeResponsePacket` (0x9570). SUCCESS gives
            // cmd 8 "hq". FAILURE, RELAY_ERROR and RELAY_TIMEOUT give cmd 9 with `convertFailReason`.
            // LIFT: the C++ default case has no Rust equivalent (see above).
            RelayRequestData::CheckPostCapacity {
                request_wid,
                game_tid,
            } => {
                if success {
                    self.send_relay_response(
                        cx,
                        request_wid,
                        relay_tid,
                        &PostOfficeServiceCheckPostCapacityOk {
                            game_tid: game_tid.cast_signed(),
                        },
                    );
                } else {
                    let fail_reason = convert_check_post_capacity_fail_reason(response);
                    self.send_relay_response(
                        cx,
                        request_wid,
                        relay_tid,
                        &PostOfficeServiceCheckPostCapacityFail {
                            game_tid: game_tid.cast_signed(),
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

    /// PDB: `PingGenerator::HandleEvent` (PostOfficeDaemon 0x4d70), `PingGenerator::sendPing` (0x4ed0).
    pub(crate) fn ping_generator_on_timer(&mut self, cx: &mut PoCx<'_>, wid: u16) {
        debug!("[ping-generator], <BEGIN TIMER HANDLER>");
        if !self.check_cache_gate_service_state() {
            error!("[ping-generator], cannot send ping relay request, wid:{wid}");
            debug!("[ping-generator], <END TIMER HANDLER>");
            self.add_timer(cx, wid, false);
            return;
        }
        let economy_header = self.economy_header(wid);
        let Some(watchdog) = self.watchdogs.get_cached_watchdog(wid) else {
            // LIFT: the C++ timer object holds the sequence, so it always has one.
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
            // PDB: `PingRelayContext::ComposeRequestPacket` (0xaf70), "hhhqq".
            &CacheEconomyPingReq {
                from_wid: economy_header.from_wid.cast_signed(),
                to_wid: economy_header.to_wid.cast_signed(),
                relay_tid: economy_header.relay_tid.cast_signed(),
                ping_seq: ping_seq.cast_signed(),
            },
        ) {
            let relay_tid = economy_header.relay_tid;
            error!(
                "[ping-generator], failed to send ping relay request, relayTid:0x{relay_tid:X}, wid:{wid}, pingSeq:{ping_seq}"
            );
            debug!("[ping-generator], <END TIMER HANDLER>");
            self.add_timer(cx, wid, false);
            return;
        }
        debug!("[ping-generator], <END TIMER HANDLER>");
    }

    /// PDB: `PingRelayContext::processRelayResponse` (0xabd0).
    fn process_ping_response(
        &mut self,
        cx: &mut PoCx<'_>,
        context: &RelayContext,
        response: RelayResponse,
        ping_seq: u64,
    ) {
        let wid = context.economy_header.to_wid;
        let relay_tid = context.economy_header.relay_tid;
        // LIFT: `CachedWatchdogManager::GetCurrentPingSeq` is inlined here (0xabd0). It gives 0
        // when there is no watchdog. The name comes from the log text.
        let current = match self.watchdogs.get_cached_watchdog(wid) {
            Some(w) => w.ping_seq,
            None => {
                error!("[cached-watchdog], no such cached watchdog, wid:{wid}, cachedWatchdog:0x0");
                0
            }
        };
        let available = match response.result_state {
            ResultState::SUCCESS | ResultState::FAILURE => {
                if response.result_state == ResultState::FAILURE {
                    error!(
                        "[relay-context], exception occurred; received ping failure ack, relayTid:0x{relay_tid:X}, destinationWid:{wid}"
                    );
                }
                if ping_seq != current {
                    // BUG: 0xabd0: on a sequence mismatch the C++ returns and adds no next ping. The
                    // watchdog of this world then sends no more pings and keeps its last state.
                    // Phase 1 keeps it.
                    error!(
                        "[relay-context], exception occurred; ping sequence number mismatch, relayTid:0x{relay_tid:X}, destinationWid:{wid}, currentPingSeq:{current}, responsePingSeq:{ping_seq}"
                    );
                    return;
                }
                response.result_state == ResultState::SUCCESS
            }
            ResultState::RELAY_ERROR | ResultState::RELAY_TIMEOUT => false,
            ResultState(state) => {
                error!(
                    "== CRASH == [relay-context], invalid result state, relayTid:0x{relay_tid:X}, resultState:{state}"
                );
                return;
            }
        };
        self.watchdogs.set_service_state(wid, available);
        if !self.add_next_ping(cx, wid) {
            error!("== CRASH == [relay-context], failed to add next ping, destinationWid:{wid}");
        }
    }

    // ---- deliver post ----

    /// Delivers one post. `PostDeliveryEvent::OccurEvent` (0x105b0) posts the event to the IOCP queue.
    /// The port runs the event at once on the shard that owns the post.
    ///
    /// PDB: `PostDeliveryEvent::HandleEvent` (PostOfficeDaemon 0x10730).
    /// PDB: `PostDeliveryEvent::OccurEvent` (0x105b0), `PostDeliveryEvent::PostDeliveryEvent` (0x10480).
    pub(crate) fn post_delivery_event(&mut self, cx: &mut PoCx<'_>, recipient_wid: u16, post_id: i64) {
        // LIFT: the C++ event holds a reference to the post context. The port finds it by id.
        if self.posts.get_context(post_id).is_none() {
            error!("[post-delivery], no such post context, postId:0x{post_id:X}");
            return;
        }
        if self.deliver_post(cx, recipient_wid, post_id) {
            return;
        }
        self.posts.remove_context(post_id);
        if !self.unsent.register_unsent_post(recipient_wid, post_id, false) {
            error!(
                "[post-delivery], exception occurred; failed to register unsent post, recipientWid:{recipient_wid}, postId:0x{post_id:X}"
            );
        }
    }

    /// Sends the post to its world with a fragment relay. Returns `false` when the caller must
    /// keep the post as unsent.
    ///
    /// PDB: `PostDeliveryEvent::deliverPost` (PostOfficeDaemon 0x108c0).
    /// PDB: `DeliverPostRelayContext::processRelayRequest` (0xfd00).
    /// PDB: `DeliverPostRelayContext::DeliverPostRelayContext` (0xfb80).
    /// PDB: `DeliverPostRelayContext::MakeRelayHeader` (0x10310), hint 1043.
    /// The send is `CacheGateChannel::SendFragmentRelayRequest` (0x71e0).
    fn deliver_post(&mut self, cx: &mut PoCx<'_>, recipient_wid: u16, post_id: i64) -> bool {
        let Some(post) = self.posts.get_context(post_id) else {
            return false;
        };
        if post.post_status != PostStatus::REGISTERED && post.post_status != PostStatus::RETRY_READY {
            error!(
                "[post-delivery], invalid post status, postId:0x{post_id:X}, postStatus:{}",
                post.post_status.0
            );
            return false;
        }
        let economy_header = self.economy_header(recipient_wid);
        let relay_tid = economy_header.relay_tid;
        let relay = OuterWorldDdataHeader {
            from_wid: self.cfg.service_wid,
            to_wid: recipient_wid,
            tid: relay_tid,
            hint: CacheEconomyDeliverPostReq::CMD,
            reserved: 0,
        };
        let Some(post) = self.posts.get_context(post_id) else {
            return false;
        };
        // BUG(fixed): the first port cut the joined bytes at the frame size. The C++ `FragmentPacket`
        // starts a new frame at a field edge (`Packet::ComposeV`) or before an item
        // (`PostContext::ComposeDeliveryPacket`). `proto::fragment::FragmentPacket` does the C++ split.
        let mut fragment = std::mem::take(&mut self.fragment);
        let mut texts = std::mem::take(&mut self.scratch);
        fragment.reset(CacheGatePacketCommand::CACHE_GATE_FRAGMENT_RELAY_CMD.0);
        let composed = compose_delivery_packet(&mut fragment, &mut texts, &relay, economy_header, post);
        self.scratch = texts;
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
            sent = match fragment.frames() {
                // A frame is `[cmd][marker][payload]`. `link_send` writes the command.
                Ok(mut frames) => frames.all(|frame| {
                    let body = frame.get(2..).unwrap_or(&[]);
                    self.link_send(cx, CacheGatePacketCommand::CACHE_GATE_FRAGMENT_RELAY_CMD.0, |w| {
                        w.put(body).map(|_| ())
                    })
                }),
                Err(e) => crate::post_office_daemon::log_send(Err(e)),
            };
        }
        self.fragment = fragment;
        if !sent {
            error!("[relay-context], failed to send deliver post relay request, relayTid:0x{relay_tid:X}");
            error!("[relay-context], failed to send relay request packet, relayTid:0x{relay_tid:X}");
            error!("[post-delivery], failed to send deliver post relay request, relayTid:0x{relay_tid:X}");
            self.relays.remove_context(relay_tid);
            return false;
        }
        info!("[relay-context], sent deliver post relay request, relayTid:0x{relay_tid:X}");
        self.relays.set_waiting(relay_tid);
        if let Some(post) = self.posts.get_context(post_id) {
            post.post_status = PostStatus::DELIVERING;
        }
        true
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
