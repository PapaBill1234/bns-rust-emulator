//! The client edge: version-neutral client messages and the dialects that
//! read and write them.
//!
//! A core never names a client wire type. It gets a [`ClientMsg`] from
//! [`ClientDialect::decode`] and gives a [`ServerMsg`] to
//! [`ClientDialect::encode`]. Only a dialect knows the bytes of one client
//! build. Plan: `docs/plan/client-167-target.md`, section 2.
//!
//! ```text
//!  client bytes ─▶ net ─▶ PacketCrypt ─▶ ClientDialect::decode ─▶ ClientMsg ─▶ core
//!  client bytes ◀─ net ◀─ PacketCrypt ◀─ ClientDialect::encode ◀─ ServerMsg ◀─ core
//! ```
//!
//! | Module | Item |
//! | --- | --- |
//! | [`ids`] | Content ids (race, job, world, item, ...) as integer newtypes. |
//! | [`caps`] | [`ClientCaps`]: the content that a client knows. |
//! | `r2019` | [`R2019`]: the client wire of the 2019 server lift (`proto::lobby_gate`). |
//! | `kr167` | [`Kr167`]: the wire of the 2016 KR client 0.0.167.5864. It shares the unchanged code with `r2019`. |
//!
//! One listener has one dialect ([`ClientListener`]). Each session uses the
//! dialect of the listener that accepted it. A GM dialect (`gm419`) comes
//! later as a separate listener and session. GM commands run only for
//! accounts with builder rights.
// LIFT: no PDB name for the items of this module. The C++ server has one client
// build, so its handlers write `proto::lobby_gate` packets directly.

use core::fmt;

use contract::wire::WStr;
use contract::{Frame, ListenerId};

use crate::FragmentPacket;

pub mod caps;
pub mod ids;
mod kr167;
mod r2019;

pub use caps::{ClientCaps, Known};
pub use ids::{GeoZoneId, GoodsId, ItemId, JobId, RaceId, SexId, WorldId};
pub use kr167::Kr167;
pub use r2019::R2019;

/// The fail reason of a client packet.
///
/// The numbers of the 2019 PDB (`LobbyGateFailReason`) are the neutral
/// numbers. A dialect with other numbers maps them in its encode.
pub use crate::lobby_gate::LobbyGateFailReason as FailReason;

/// The client dialects (one client build each).
///
/// Reserved: `Gm419`, the 2019 GameDaemon GM wire (GameBuilder 69 slots,
/// GameDebug 171 slots, `docs/plan/client-167-target.md` section 5). It is not here yet.
// `non_exhaustive`: the match in `dialect` is in this crate, so it stays
// exhaustive. A core never matches on a dialect id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DialectId {
    /// The client wire of the 2019 server lift: [`R2019`]. It is the test reference.
    R2019,
    /// The wire of the 2016 KR client 0.0.167.5864: [`Kr167`]. It is the default.
    Kr167,
}

/// Gives the dialect of an id. Each dialect is a `static`; no dialect has state.
#[must_use]
pub fn dialect(id: DialectId) -> &'static dyn ClientDialect {
    match id {
        DialectId::R2019 => &R2019,
        DialectId::Kr167 => &Kr167,
    }
}

/// A client listener and its dialect. Plain data in a core config.
///
/// Each session uses the dialect of the listener that accepted it. A second
/// listener (`gm419`) comes later. Nothing assumes one dialect for each process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientListener {
    /// The listener id of the host.
    pub listener: ListenerId,
    /// The dialect of each session of this listener.
    pub dialect: DialectId,
}

/// A packet from the client, in neutral form. Zero-copy: the slices point into the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientMsg<'a> {
    /// PDB: `LobbyGate_HelloReq`. The version check and the crypto handshake.
    Hello {
        /// The client packet version. Compare it with [`ClientDialect::packet_version`].
        packet_version: i16,
        /// The handshake data of the client.
        handshake_data: &'a [u8],
    },
    /// PDB: `LobbyGate_LoginWithNPTokenReq`.
    LoginWithNPToken {
        /// The NP game token.
        np_game_token: [u8; 16],
        /// The portal account id.
        portal_account_id: [u8; 16],
    },
    /// PDB: `LobbyGate_LoginWithLobbyTokenReq`.
    LoginWithLobbyToken {
        /// The client key of the last session.
        cli_key: u64,
        /// The lobby token.
        lobby_token: u64,
    },
    /// PDB: `LobbyGate_PingReq`.
    Ping,
    /// PDB: `LobbyGate_ContentsRuleListReq`.
    ContentsRuleList,
    /// PDB: `LobbyGate_GetWorldInfoListReq`.
    WorldInfoList,
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListReq`.
    PcCafeMileageFeverTimeScheduleList,
    /// A packet that goes to LobbyD with no change of the body.
    /// PDB: the entries of `AuthedLobbyGatePacketHandlerList` for `HandleLobbyGate_BypassPacket`.
    Bypass {
        /// The LobbyD command (2019 LobbyD numbers). 0 = the C++ table has no case.
        lobby_d_cmd: u16,
        /// The client body, with no change.
        body: &'a [u8],
    },
    /// A command that the dialect does not know.
    Unknown {
        /// The client command id.
        cmd: u16,
    },
}

/// The kind of a [`ClientMsg`], for a decode error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClientMsgKind {
    /// [`ClientMsg::Hello`].
    Hello,
    /// [`ClientMsg::LoginWithNPToken`].
    LoginWithNPToken,
    /// [`ClientMsg::LoginWithLobbyToken`].
    LoginWithLobbyToken,
    /// [`ClientMsg::Ping`].
    Ping,
    /// [`ClientMsg::ContentsRuleList`].
    ContentsRuleList,
    /// [`ClientMsg::WorldInfoList`].
    WorldInfoList,
    /// [`ClientMsg::PcCafeMileageFeverTimeScheduleList`].
    PcCafeMileageFeverTimeScheduleList,
    /// [`ClientMsg::Bypass`].
    Bypass,
}

/// One option of the contents rule list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentsRuleOption<'a> {
    /// PDB: `XmlCfgDef::name`.
    pub name: &'a str,
    /// The value.
    pub value: ContentsRuleValue,
}

/// The value of a contents rule option. PDB: `XmlCfgDef::CFG_INT`, `XmlCfgDef::CFG_BOOL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentsRuleValue {
    /// A number.
    Int(i32),
    /// A boolean.
    Bool(bool),
}

/// A packet to the client, in neutral form.
///
/// A variant with `lobby_d` carries the payload of the 2019 LobbyD fragment
/// packet (`proto::lobby_lobby_gate`, head included). The dialect reads it and
/// writes its own client packet. Thus each field of LobbyD is an input, also a
/// field that one client build does not show (for example the account exp
/// info of the login OK packets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerMsg<'a> {
    /// PDB: `LobbyGate_HelloOk`.
    HelloOk {
        /// The handshake reply of the server.
        handshake_data: &'a [u8],
    },
    /// PDB: `LobbyGate_ContentsRuleListOk` (`ContentsRuleConfig::MakeListPacket`).
    ContentsRuleListOk {
        /// PDB: `ContentsRuleConfig::ConfigReloadCount`.
        config_reload_count: i32,
        /// The options in the sequence of `ContentsRuleConfig::_Def`.
        options: &'a [ContentsRuleOption<'a>],
    },
    /// PDB: `LobbyGate_ContentsRuleListFail`.
    ContentsRuleListFail {
        /// The reason.
        reason: FailReason,
    },
    /// PDB: `LobbyGate_ContentsRuleReloadNotify`.
    ContentsRuleReloadNotify {
        /// PDB: `ContentsRuleConfig::ConfigReloadCount`.
        config_reload_count: i32,
    },
    /// PDB: `LobbyGate_LoginWithNPTokenOk`.
    LoginWithNPTokenOk {
        /// The payload of `LobbyLobbyGate_StartSessionWithNPTokenOk`.
        lobby_d: &'a [u8],
        /// PDB: `LobbyGate::_broadcastCrypt.key`.
        broadcast_key: &'a [u8],
    },
    /// PDB: `LobbyGate_LoginWithNPTokenFail`.
    LoginWithNPTokenFail {
        /// The reason.
        reason: FailReason,
    },
    /// PDB: `LobbyGate_LoginWithLobbyTokenOk`.
    LoginWithLobbyTokenOk {
        /// The payload of `LobbyLobbyGate_StartSessionWithLobbyTokenOk`.
        lobby_d: &'a [u8],
        /// PDB: `LobbyGate::_broadcastCrypt.key`.
        broadcast_key: &'a [u8],
    },
    /// PDB: `LobbyGate_LoginWithLobbyTokenFail`.
    LoginWithLobbyTokenFail {
        /// The reason.
        reason: FailReason,
    },
    /// PDB: `LobbyGate_GetWorldInfoListOk` (`WorldList::Set`).
    GetWorldInfoListOk {
        /// The world records of `LobbyLobbyGate_HelloOk` or
        /// `_UpdateWorldInfoListNotify`: the repeat count and the records.
        lobby_d: &'a [u8],
    },
    /// The fail of `HandleLobbyGate_GetWorldInfoListReq`.
    // PARITY: the C++ sends `LobbyGate_GetWaitInfoFailCmd` (0x14fe3), not a world list
    // fail command. The `r2019` dialect keeps it.
    GetWorldInfoListFail {
        /// The reason.
        reason: FailReason,
    },
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListOk`.
    GetPcCafeMileageFeverTimeScheduleListOk {
        /// The PC cafe part of `LobbyLobbyGate_HelloOk`: the head and the schedules.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListFail`.
    GetPcCafeMileageFeverTimeScheduleListFail {
        /// The reason.
        reason: FailReason,
    },
    /// PDB: `LobbyGate_GetCharacterInfoListOk`.
    GetCharacterInfoListOk {
        /// The payload of `LobbyLobbyGate_GetCharacterInfoListOk`.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_ListGoodsOk`.
    ListGoodsOk {
        /// The payload of `LobbyLobbyGate_ListGoodsOk`.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_TakeGoodsOk`.
    TakeGoodsOk {
        /// The payload of `LobbyLobbyGate_TakeGoodsOk`.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_ListLobbyServiceItemInfoOk`.
    ListLobbyServiceItemInfoOk {
        /// The payload of `LobbyLobbyGate_ListLobbyServiceItemInfoOk`.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_GetServiceEntryListOk`.
    GetServiceEntryListOk {
        /// The payload of `LobbyLobbyGate_GetServiceEntryListOk`.
        lobby_d: &'a [u8],
    },
    /// PDB: `LobbyGate_KickNotify`.
    KickNotify {
        /// The reason of LobbyD.
        reason: u8,
    },
    /// PDB: `LobbyGate_AnnounceNotify`.
    AnnounceNotify {
        /// The text.
        message: WStr<'a>,
    },
    /// PDB: `LobbyGate_GetEnterWorldTokenOk`.
    GetEnterWorldTokenOk {
        /// The lobby token for the world.
        lobby_token: u64,
    },
    /// A LobbyD packet for the client with no change of the body.
    /// PDB: `HandleLobbyLobbyGate_BypassPacket`. A dialect may write the body again.
    Bypass {
        /// The LobbyD command (2019 LobbyD numbers).
        lobby_d_cmd: u16,
        /// The LobbyD body after the client key.
        body: &'a [u8],
    },
}

impl ServerMsg<'_> {
    /// The name of the variant, for logs.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::HelloOk { .. } => "HelloOk",
            Self::ContentsRuleListOk { .. } => "ContentsRuleListOk",
            Self::ContentsRuleListFail { .. } => "ContentsRuleListFail",
            Self::ContentsRuleReloadNotify { .. } => "ContentsRuleReloadNotify",
            Self::LoginWithNPTokenOk { .. } => "LoginWithNPTokenOk",
            Self::LoginWithNPTokenFail { .. } => "LoginWithNPTokenFail",
            Self::LoginWithLobbyTokenOk { .. } => "LoginWithLobbyTokenOk",
            Self::LoginWithLobbyTokenFail { .. } => "LoginWithLobbyTokenFail",
            Self::GetWorldInfoListOk { .. } => "GetWorldInfoListOk",
            Self::GetWorldInfoListFail { .. } => "GetWorldInfoListFail",
            Self::GetPcCafeMileageFeverTimeScheduleListOk { .. } => "GetPcCafeMileageFeverTimeScheduleListOk",
            Self::GetPcCafeMileageFeverTimeScheduleListFail { .. } => {
                "GetPcCafeMileageFeverTimeScheduleListFail"
            }
            Self::GetCharacterInfoListOk { .. } => "GetCharacterInfoListOk",
            Self::ListGoodsOk { .. } => "ListGoodsOk",
            Self::TakeGoodsOk { .. } => "TakeGoodsOk",
            Self::ListLobbyServiceItemInfoOk { .. } => "ListLobbyServiceItemInfoOk",
            Self::GetServiceEntryListOk { .. } => "GetServiceEntryListOk",
            Self::KickNotify { .. } => "KickNotify",
            Self::AnnounceNotify { .. } => "AnnounceNotify",
            Self::GetEnterWorldTokenOk { .. } => "GetEnterWorldTokenOk",
            Self::Bypass { .. } => "Bypass",
        }
    }
}

/// A client packet that the dialect cannot read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError {
    /// The message that the command id names.
    pub kind: ClientMsgKind,
    /// The error of the body.
    pub error: contract::DecodeError,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.error)
    }
}

impl core::error::Error for DecodeError {}

/// A server message that the dialect cannot write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// The client packet does not fit.
    Wire(contract::EncodeError),
    /// The LobbyD input (`lobby_d`) is not valid.
    Input(contract::DecodeError),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(e) => e.fmt(f),
            Self::Input(e) => e.fmt(f),
        }
    }
}

impl core::error::Error for EncodeError {}

impl From<contract::EncodeError> for EncodeError {
    fn from(e: contract::EncodeError) -> Self {
        Self::Wire(e)
    }
}

impl From<contract::DecodeError> for EncodeError {
    fn from(e: contract::DecodeError) -> Self {
        Self::Input(e)
    }
}

/// The buffers that a dialect uses in an encode. A core keeps one and gives it
/// to each [`ClientDialect::encode_with`], so a reply makes no new allocation (STYLE R14).
#[derive(Debug, Default)]
pub struct EncodeScratch {
    fragment_packet: FragmentPacket,
    /// A LobbyD body with a client key in front, for a typed decode (`kr167` bypass rewrite).
    lobby_d: Vec<u8>,
}

/// The wire format of one client build.
pub trait ClientDialect: Send + Sync + fmt::Debug {
    /// The id of the dialect.
    fn id(&self) -> DialectId;

    /// The content that the client knows.
    fn caps(&self) -> &ClientCaps;

    /// The packet version that the client sends in [`ClientMsg::Hello`].
    /// PDB: the literal in `HandleLobbyGate_HelloReq` (LobbyGate 0x14470).
    fn packet_version(&self) -> i16;

    /// Reads one client frame. A command that the dialect does not know gives
    /// [`ClientMsg::Unknown`], not an error.
    fn decode<'a>(&self, frame: Frame<'a>) -> Result<ClientMsg<'a>, DecodeError>;

    /// Appends the frames of `msg` (`[len: u16][cmd: u16][body]` each) to
    /// `list`. On error `list` does not change.
    fn encode_with(
        &self,
        msg: &ServerMsg<'_>,
        scratch: &mut EncodeScratch,
        list: &mut Vec<u8>,
    ) -> Result<(), EncodeError>;

    /// [`Self::encode_with`] with new buffers. Use it on a cold path only.
    fn encode(&self, msg: &ServerMsg<'_>, list: &mut Vec<u8>) -> Result<(), EncodeError> {
        self.encode_with(msg, &mut EncodeScratch::default(), list)
    }
}
