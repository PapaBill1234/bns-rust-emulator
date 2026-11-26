//! The packet types that this core reads and sends.
//!
// LIFT: stand-in for `proto` until the step 3 merge. The lead replaces this
// file with `pub(crate) use proto::...`. The form is STYLE R1 and R7: the type
// name is the command enum value with no `Cmd` and no underscore.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};

/// PDB: `LobbyGateFailReason` (enum). The fail reason in a packet to the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateFailReason(pub(crate) u16);

#[allow(dead_code)] // The full PDB list stays here. The core does not use each value.
impl LobbyGateFailReason {
    /// PDB: `LOBBYGATE_NO_ERROR`.
    pub(crate) const LOBBYGATE_NO_ERROR: Self = Self(0x0);
    /// PDB: `LOBBYGATE_UNKNOWN_ERROR`.
    pub(crate) const LOBBYGATE_UNKNOWN_ERROR: Self = Self(0x1);
    /// PDB: `LOBBYGATE_SYSTEM_ERROR`.
    pub(crate) const LOBBYGATE_SYSTEM_ERROR: Self = Self(0x2);
    /// PDB: `LOBBYGATE_DB_ERROR`.
    pub(crate) const LOBBYGATE_DB_ERROR: Self = Self(0x3);
    /// PDB: `LOBBYGATE_NO_SUCH_SESSION`.
    pub(crate) const LOBBYGATE_NO_SUCH_SESSION: Self = Self(0x4);
    /// PDB: `LOBBYGATE_INVALID_SESSION_STATE`.
    pub(crate) const LOBBYGATE_INVALID_SESSION_STATE: Self = Self(0x5);
    /// PDB: `LOBBYGATE_INVALID_PARAMETER`.
    pub(crate) const LOBBYGATE_INVALID_PARAMETER: Self = Self(0x6);
    /// PDB: `LOBBYGATE_SERVICE_NOT_AVAILABLE`.
    pub(crate) const LOBBYGATE_SERVICE_NOT_AVAILABLE: Self = Self(0x7);
    /// PDB: `LOBBYGATE_NOT_AUTHORIZED`.
    pub(crate) const LOBBYGATE_NOT_AUTHORIZED: Self = Self(0x8);
    /// PDB: `LOBBYGATE_IN_SERVICE_ENTRY`.
    pub(crate) const LOBBYGATE_IN_SERVICE_ENTRY: Self = Self(0x9);
    /// PDB: `LOBBYGATE_LOGINWITHNPTOKENFAILREASON_ACCESS_DENIED`.
    pub(crate) const LOBBYGATE_LOGINWITHNPTOKENFAILREASON_ACCESS_DENIED: Self = Self(0xA);
    /// PDB: `LOBBYGATE_LOGINWITHNPTOKENFAILREASON_DUPLICATED_USER`.
    pub(crate) const LOBBYGATE_LOGINWITHNPTOKENFAILREASON_DUPLICATED_USER: Self = Self(0xB);
    /// PDB: `LOBBYGATE_LOGINWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT`.
    pub(crate) const LOBBYGATE_LOGINWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT: Self = Self(0xC);
    /// PDB: `LOBBYGATE_LOGINWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE`.
    pub(crate) const LOBBYGATE_LOGINWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE: Self = Self(0xD);
    /// PDB: `LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED`.
    pub(crate) const LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED: Self = Self(0xE);
    /// PDB: `LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL`.
    pub(crate) const LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL: Self = Self(0xF);
    /// PDB: `LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH`.
    pub(crate) const LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH: Self = Self(0x10);
    /// PDB: `LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED`.
    pub(crate) const LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED: Self = Self(0xEA);
}

/// PDB: `LobbyLobbyGateFailReason` (enum). The fail reason in a packet from LobbyD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyLobbyGateFailReason(pub(crate) u16);

#[allow(dead_code)] // The PDB list stays here. The core does not use each value.
impl LobbyLobbyGateFailReason {
    /// PDB: `LOBBYLOBBYGATE_SYSTEM_ERROR`.
    pub(crate) const LOBBYLOBBYGATE_SYSTEM_ERROR: Self = Self(0x2);
    /// PDB: `LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE`.
    pub(crate) const LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE: Self = Self(0x7);
    /// PDB: `LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED`.
    pub(crate) const LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED: Self = Self(0xF);
    /// PDB: `LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_DUPLICATED_USER`.
    pub(crate) const LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_DUPLICATED_USER: Self = Self(0x10);
    /// PDB: `LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT`.
    pub(crate) const LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT: Self = Self(0x11);
    /// PDB: `LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE`.
    pub(crate) const LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE: Self = Self(0x12);
    /// PDB: `LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED`.
    pub(crate) const LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED: Self = Self(0x13);
    /// PDB: `LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL`.
    pub(crate) const LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL: Self =
        Self(0x14);
    /// PDB: `LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH`.
    pub(crate) const LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH: Self =
        Self(0x15);
}

// LIFT: no PDB name. One field of a fixed-size packet: the link between a
// Rust type and a C++ format letter.
trait Field: Sized {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError>;
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError>;
}

macro_rules! field {
    ($t:ty, $m:ident) => {
        impl Field for $t {
            fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                w.$m(*self).map(|_| ())
            }
            fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
                r.$m()
            }
        }
    };
}
field!(u8, u8);
field!(i16, i16);
field!(u16, u16);
field!(i32, i32);
field!(u32, u32);
field!(i64, i64);
field!(u64, u64);

impl Field for [u8; 16] {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.bytes16(self).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.bytes16()
    }
}
impl Field for LobbyGateFailReason {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.0).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.u16().map(Self)
    }
}
impl Field for LobbyLobbyGateFailReason {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.0).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.u16().map(Self)
    }
}

// LIFT: no PDB name. It writes one packet type with fixed-size fields in the
// R7 form (`Command`, `Encode`, `Decode`). The field order is the C++ format string.
macro_rules! packet {
    ($(#[$m:meta])* $name:ident = $cmd:expr, $pdb:literal { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) struct $name {
            $($(#[$fm])* pub(crate) $f: $t,)*
        }
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
        impl Encode for $name {
            fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                let _ = &w;
                $(self.$f.put(w)?;)*
                Ok(())
            }
        }
        impl<'a> Decode<'a> for $name {
            fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                let _ = &r;
                Ok(Self { $($f: Field::get(r)?,)* })
            }
        }
    };
}

// LIFT: no PDB name. A fragment packet has more than one frame, so it cannot
// be one `Encode` type. The marker gives the command id and the name. The
// composer is a function that writes into a `FragmentPacket`.
macro_rules! fragment_packet {
    ($(#[$m:meta])* $name:ident = $cmd:expr, $pdb:literal) => {
        $(#[$m])*
        #[allow(dead_code)] // A marker type. Only its `Command` impl is in use.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) struct $name;
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
    };
}

// ---------------------------------------------------------------------------
// Client <-> LobbyGate (PDB: `LobbyGatePacketCommand`).
// ---------------------------------------------------------------------------

/// PDB: `LobbyGate_HelloReqCmd`. C++ format: `"hhb"` (cmd, packetVersion, handshakeData).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateHelloReq<'a> {
    /// The packet version of the client. The server accepts 58 only.
    pub(crate) packet_version: i16,
    /// The handshake data of the client. Not more than 4000 bytes.
    pub(crate) handshake_data: &'a [u8],
}
impl LobbyGateHelloReq<'_> {
    // LIFT: no PDB name. `char handshakeData[4000]` in HandleLobbyGate_HelloReq (0x14470).
    pub(crate) const MAX_HANDSHAKE_DATA: usize = 4000;
}
impl Command for LobbyGateHelloReq<'_> {
    const CMD: u16 = 0x1;
    const NAME: &'static str = "LobbyGate_HelloReqCmd";
}
impl Encode for LobbyGateHelloReq<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.i16(self.packet_version)?.blob(self.handshake_data)?;
        Ok(())
    }
}
impl<'a> Decode<'a> for LobbyGateHelloReq<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            packet_version: r.i16()?,
            handshake_data: r.blob_max(Self::MAX_HANDSHAKE_DATA)?,
        })
    }
}

/// PDB: `LobbyGate_HelloOkCmd`. C++ format: `"hb"` (cmd, handshakeData).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateHelloOk<'a> {
    /// The handshake reply of the server.
    pub(crate) handshake_data: &'a [u8],
}
impl Command for LobbyGateHelloOk<'_> {
    const CMD: u16 = 0x2;
    const NAME: &'static str = "LobbyGate_HelloOkCmd";
}
impl Encode for LobbyGateHelloOk<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.blob(self.handshake_data)?;
        Ok(())
    }
}
impl<'a> Decode<'a> for LobbyGateHelloOk<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            handshake_data: r.blob()?,
        })
    }
}

packet! {
    /// PDB: `LobbyGate_LoginWithNPTokenReqCmd`. C++ format: `"hoo"` (cmd, npGameToken, portalAccountId).
    LobbyGateLoginWithNPTokenReq = 0x3, "LobbyGate_LoginWithNPTokenReqCmd" {
        /// The NP game token.
        np_game_token: [u8; 16],
        /// The portal account id.
        portal_account_id: [u8; 16],
    }
}
fragment_packet! {
    /// PDB: `LobbyGate_LoginWithNPTokenOkCmd`. A fragment packet.
    /// C++ format: `"hiqQoihCiiiii;CiiQiqq;QqiqiqK"`.
    LobbyGateLoginWithNPTokenOk = 0x4, "LobbyGate_LoginWithNPTokenOkCmd"
}
packet! {
    /// PDB: `LobbyGate_LoginWithNPTokenFailCmd`. C++ format: `"hh"` (cmd, reason).
    LobbyGateLoginWithNPTokenFail = 0x5, "LobbyGate_LoginWithNPTokenFailCmd" {
        /// The fail reason.
        reason: LobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyGate_LoginWithLobbyTokenReqCmd`. C++ format: `"hqq"` (cmd, cliKey, lobbyToken).
    LobbyGateLoginWithLobbyTokenReq = 0x6, "LobbyGate_LoginWithLobbyTokenReqCmd" {
        /// The client key from the earlier login.
        cli_key: i64,
        /// The lobby token.
        lobby_token: u64,
    }
}
fragment_packet! {
    /// PDB: `LobbyGate_LoginWithLobbyTokenOkCmd`. A fragment packet.
    /// C++ format: `"hiqCiiiii;CiiQiqq;iqiqK"`.
    LobbyGateLoginWithLobbyTokenOk = 0x7, "LobbyGate_LoginWithLobbyTokenOkCmd"
}
packet! {
    /// PDB: `LobbyGate_LoginWithLobbyTokenFailCmd`. C++ format: `"hh"` (cmd, reason).
    LobbyGateLoginWithLobbyTokenFail = 0x8, "LobbyGate_LoginWithLobbyTokenFailCmd" {
        /// The fail reason.
        reason: LobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyGate_PingReqCmd`. C++ format: `"h"` (cmd).
    LobbyGatePingReq = 0x9, "LobbyGate_PingReqCmd" {}
}
packet! {
    /// PDB: `LobbyGate_KickNotifyCmd`. C++ format: `"hQ"` (cmd, reason).
    LobbyGateKickNotify = 0xA, "LobbyGate_KickNotifyCmd" {
        /// The kick reason from LobbyD.
        reason: u8,
    }
}

/// PDB: `LobbyGate_AnnounceNotifyCmd`. C++ format: `"hs"` (cmd, message).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateAnnounceNotify<'a> {
    /// The announce text.
    pub(crate) message: WStr<'a>,
}
impl Command for LobbyGateAnnounceNotify<'_> {
    const CMD: u16 = 0xB;
    const NAME: &'static str = "LobbyGate_AnnounceNotifyCmd";
}
impl Encode for LobbyGateAnnounceNotify<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.wstr(self.message)?;
        Ok(())
    }
}
impl<'a> Decode<'a> for LobbyGateAnnounceNotify<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self { message: r.wstr()? })
    }
}

packet! {
    /// PDB: `LobbyGate_GetEnterWorldTokenOkCmd`. C++ format: `"hq"` (cmd, lobbyToken).
    LobbyGateGetEnterWorldTokenOk = 0xE, "LobbyGate_GetEnterWorldTokenOkCmd" {
        /// The lobby token for the world server.
        lobby_token: u64,
    }
}
packet! {
    /// PDB: `LobbyGate_GetWaitInfoFailCmd`. C++ format: `"hh"` (cmd, reason).
    LobbyGateGetWaitInfoFail = 0x13, "LobbyGate_GetWaitInfoFailCmd" {
        /// The fail reason.
        reason: LobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyGate_GetWorldInfoListReqCmd`. C++ format: `"h"` (cmd).
    LobbyGateGetWorldInfoListReq = 0x18, "LobbyGate_GetWorldInfoListReqCmd" {}
}
fragment_packet! {
    /// PDB: `LobbyGate_GetWorldInfoListOkCmd`. A fragment packet.
    /// C++ format: `"hiChhsQQihiQQQQQQQ;"`.
    LobbyGateGetWorldInfoListOk = 0x19, "LobbyGate_GetWorldInfoListOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyGate_GetCharacterInfoListOkCmd`. A fragment packet.
    /// C++ format: `"hiqhCqohsbqQQi;"`.
    LobbyGateGetCharacterInfoListOk = 0x1C, "LobbyGate_GetCharacterInfoListOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyGate_ListGoodsOkCmd`. A fragment packet.
    /// C++ format: `"hiCqiQQqqssissbbCiiibb;;"`.
    LobbyGateListGoodsOk = 0x3C, "LobbyGate_ListGoodsOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyGate_TakeGoodsOkCmd`. A fragment packet. C++ format: `"hiqCqqqiQ;"`.
    LobbyGateTakeGoodsOk = 0x3F, "LobbyGate_TakeGoodsOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyGate_ListLobbyServiceItemInfoOkCmd`. A fragment packet.
    /// C++ format: `"hiQiCqqqiQ;"`.
    LobbyGateListLobbyServiceItemInfoOk = 0x42, "LobbyGate_ListLobbyServiceItemInfoOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyGate_GetServiceEntryListOkCmd`. A fragment packet. C++ format: `"hiCqQqohq;"`.
    LobbyGateGetServiceEntryListOk = 0x48, "LobbyGate_GetServiceEntryListOkCmd"
}
packet! {
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListReqCmd`. C++ format: `"h"` (cmd).
    LobbyGateGetPcCafeMileageFeverTimeScheduleListReq = 0x67,
        "LobbyGate_GetPcCafeMileageFeverTimeScheduleListReqCmd" {}
}
fragment_packet! {
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd`. A fragment packet.
    /// C++ format: `"hiQQqCqqiQiic;"`.
    LobbyGateGetPcCafeMileageFeverTimeScheduleListOk = 0x68,
        "LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd"
}
packet! {
    /// PDB: `LobbyGate_GetPcCafeMileageFeverTimeScheduleListFailCmd`. C++ format: `"hh"` (cmd, reason).
    LobbyGateGetPcCafeMileageFeverTimeScheduleListFail = 0x69,
        "LobbyGate_GetPcCafeMileageFeverTimeScheduleListFailCmd" {
        /// The fail reason.
        reason: LobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyGate_ContentsRuleListReqCmd`. C++ format: `"h"` (cmd).
    LobbyGateContentsRuleListReq = 0x6A, "LobbyGate_ContentsRuleListReqCmd" {}
}
fragment_packet! {
    /// PDB: `LobbyGate_ContentsRuleListOkCmd`. A fragment packet. C++ format: `"hihhiCb;"`.
    LobbyGateContentsRuleListOk = 0x6B, "LobbyGate_ContentsRuleListOkCmd"
}
packet! {
    /// PDB: `LobbyGate_ContentsRuleListFailCmd`. C++ format: `"hE"` (cmd, reason).
    LobbyGateContentsRuleListFail = 0x6C, "LobbyGate_ContentsRuleListFailCmd" {
        /// The fail reason.
        reason: LobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyGate_ContentsRuleReloadNotifyCmd`. C++ format: `"hi"` (cmd, reloadCount).
    LobbyGateContentsRuleReloadNotify = 0x6D, "LobbyGate_ContentsRuleReloadNotifyCmd" {
        /// PDB: `ContentsRuleConfig::ConfigReloadCount`.
        reload_count: i32,
    }
}

// ---------------------------------------------------------------------------
// LobbyGate <-> LobbyD (PDB: `LobbyLobbyGatePacketCommand`).
// ---------------------------------------------------------------------------

packet! {
    /// PDB: `LobbyLobbyGate_HelloReqCmd`. C++ format: `"hhhh"` (cmd, predefinedWorldId, version, internalPort).
    LobbyLobbyGateHelloReq = 0x1, "LobbyLobbyGate_HelloReqCmd" {
        /// PDB: `LobbyGateConfig::_predefinedWorldId`.
        predefined_world_id: i16,
        /// The packet version: 58.
        packet_version: i16,
        /// PDB: `LobbyGateConfig::_internalPort`.
        internal_port: i16,
    }
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_HelloOkCmd`. A fragment packet.
    /// C++ format: `"hiChhsQQiihhiQQQQQQQ;QQqCqqiQiic;"`.
    LobbyLobbyGateHelloOk = 0x2, "LobbyLobbyGate_HelloOkCmd"
}
packet! {
    /// PDB: `LobbyLobbyGate_HelloFailCmd`. C++ format: `"hh"` (cmd, reason).
    LobbyLobbyGateHelloFail = 0x3, "LobbyLobbyGate_HelloFailCmd" {
        /// The fail reason.
        reason: LobbyLobbyGateFailReason,
    }
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_UpdateWorldInfoListNotifyCmd`. A fragment packet.
    /// C++ format: `"hiChhsQQiihhiQQQQQQQ;"`.
    LobbyLobbyGateUpdateWorldInfoListNotify = 0x4, "LobbyLobbyGate_UpdateWorldInfoListNotifyCmd"
}

/// PDB: `LobbyLobbyGate_AnnounceNotifyCmd`. C++ format: `"hs"` (cmd, message).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyLobbyGateAnnounceNotify<'a> {
    /// The announce text. Not more than 1024 code units.
    pub(crate) message: WStr<'a>,
}
impl LobbyLobbyGateAnnounceNotify<'_> {
    // LIFT: no PDB name. `wchar_t message[1025]` in HandleLobbyLobbyGate_AnnounceNotify (0xbce0).
    // ❓ The limit is 1024 units if `Decompose` counts the end zero, else 1025.
    pub(crate) const MAX_MESSAGE: usize = 1024;
}
impl Command for LobbyLobbyGateAnnounceNotify<'_> {
    const CMD: u16 = 0x5;
    const NAME: &'static str = "LobbyLobbyGate_AnnounceNotifyCmd";
}
impl Encode for LobbyLobbyGateAnnounceNotify<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.wstr(self.message)?;
        Ok(())
    }
}
impl<'a> Decode<'a> for LobbyLobbyGateAnnounceNotify<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            message: r.wstr_max(Self::MAX_MESSAGE)?,
        })
    }
}

packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithNPTokenReqCmd`. C++ format: `"hqooi"`
    /// (cmd, gateKey, npToken, portalAccountId, ipAddress).
    LobbyLobbyGateInitSessionWithNPTokenReq = 0x6, "LobbyLobbyGate_InitSessionWithNPTokenReqCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The NP game token.
        np_token: [u8; 16],
        /// The portal account id.
        portal_account_id: [u8; 16],
        /// The IPv4 address of the client.
        ip_address: u32,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithNPTokenOkCmd`. C++ format: `"hqqoo"`
    /// (cmd, gateKey, cliKey, npGameToken, portalAccountId).
    LobbyLobbyGateInitSessionWithNPTokenOk = 0x7, "LobbyLobbyGate_InitSessionWithNPTokenOkCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The client key that LobbyD gave.
        cli_key: i64,
        /// The NP game token.
        np_game_token: [u8; 16],
        /// The portal account id.
        portal_account_id: [u8; 16],
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithNPTokenFailCmd`. C++ format: `"hqE"` (cmd, gateKey, failReason).
    LobbyLobbyGateInitSessionWithNPTokenFail = 0x8, "LobbyLobbyGate_InitSessionWithNPTokenFailCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The fail reason.
        fail_reason: LobbyLobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithNPTokenReqCmd`. C++ format: `"hqoo"`
    /// (cmd, cliKey, npToken, portalAccountId).
    LobbyLobbyGateStartSessionWithNPTokenReq = 0x9, "LobbyLobbyGate_StartSessionWithNPTokenReqCmd" {
        /// The client key.
        cli_key: i64,
        /// The NP game token.
        np_token: [u8; 16],
        /// The portal account id.
        portal_account_id: [u8; 16],
    }
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithNPTokenOkCmd`. A fragment packet.
    /// C++ format: `"hiqQoihCiiiii;CiiQiqq;Qqiqiq"`.
    LobbyLobbyGateStartSessionWithNPTokenOk = 0xA, "LobbyLobbyGate_StartSessionWithNPTokenOkCmd"
}
packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithNPTokenFailCmd`. C++ format: `"hqE"` (cmd, cliKey, failReason).
    LobbyLobbyGateStartSessionWithNPTokenFail = 0xB, "LobbyLobbyGate_StartSessionWithNPTokenFailCmd" {
        /// The client key.
        cli_key: i64,
        /// The fail reason.
        fail_reason: LobbyLobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd`. C++ format: `"hqqqi"`
    /// (cmd, gateKey, cliKey, lobbyToken, ipAddress).
    LobbyLobbyGateInitSessionWithLobbyTokenReq = 0xC, "LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The client key from the earlier login.
        cli_key: i64,
        /// The lobby token.
        lobby_token: u64,
        /// The IPv4 address of the client.
        ip_address: u32,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenOkCmd`. C++ format: `"hqq"` (cmd, gateKey, cliKey).
    LobbyLobbyGateInitSessionWithLobbyTokenOk = 0xD, "LobbyLobbyGate_InitSessionWithLobbyTokenOkCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The client key.
        cli_key: i64,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenFailCmd`. C++ format: `"hqE"` (cmd, gateKey, failReason).
    LobbyLobbyGateInitSessionWithLobbyTokenFail = 0xE, "LobbyLobbyGate_InitSessionWithLobbyTokenFailCmd" {
        /// The gate key of the session.
        gate_key: i64,
        /// The fail reason.
        fail_reason: LobbyLobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenReqCmd`. C++ format: `"hq"` (cmd, cliKey).
    LobbyLobbyGateStartSessionWithLobbyTokenReq = 0xF, "LobbyLobbyGate_StartSessionWithLobbyTokenReqCmd" {
        /// The client key.
        cli_key: i64,
    }
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd`. A fragment packet.
    /// C++ format: `"hiqCiiiii;CiiQiqq;iqiq"`.
    LobbyLobbyGateStartSessionWithLobbyTokenOk = 0x10, "LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd"
}
packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenFailCmd`. C++ format: `"hqE"` (cmd, cliKey, failReason).
    LobbyLobbyGateStartSessionWithLobbyTokenFail = 0x11, "LobbyLobbyGate_StartSessionWithLobbyTokenFailCmd" {
        /// The client key.
        cli_key: i64,
        /// The fail reason.
        fail_reason: LobbyLobbyGateFailReason,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_LostAnonymousConnectionNotifyCmd`. C++ format: `"hq"` (cmd, gateKey).
    LobbyLobbyGateLostAnonymousConnectionNotify = 0x12, "LobbyLobbyGate_LostAnonymousConnectionNotifyCmd" {
        /// The gate key of the closed session.
        gate_key: i64,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_LostConnectionNotifyCmd`. C++ format: `"hq"` (cmd, cliKey).
    LobbyLobbyGateLostConnectionNotify = 0x13, "LobbyLobbyGate_LostConnectionNotifyCmd" {
        /// The client key of the closed session.
        cli_key: i64,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_CloseAnonymousSessionNotifyCmd`. C++ format: `"hq"` (cmd, gateKey).
    LobbyLobbyGateCloseAnonymousSessionNotify = 0x14, "LobbyLobbyGate_CloseAnonymousSessionNotifyCmd" {
        /// The gate key.
        gate_key: i64,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_CloseSessionNotifyCmd`. C++ format: `"hq"` (cmd, cliKey).
    LobbyLobbyGateCloseSessionNotify = 0x15, "LobbyLobbyGate_CloseSessionNotifyCmd" {
        /// The client key.
        cli_key: i64,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_KickNotifyCmd`. C++ format: `"hqQ"` (cmd, cliKey, reason).
    LobbyLobbyGateKickNotify = 0x16, "LobbyLobbyGate_KickNotifyCmd" {
        /// The client key.
        cli_key: i64,
        /// The kick reason.
        reason: u8,
    }
}
packet! {
    /// PDB: `LobbyLobbyGate_GetEnterWorldTokenOkCmd`. C++ format: `"hqqh"` (cmd, cliKey, lobbyToken, worldId).
    LobbyLobbyGateGetEnterWorldTokenOk = 0x19, "LobbyLobbyGate_GetEnterWorldTokenOkCmd" {
        /// The client key.
        cli_key: i64,
        /// The lobby token for the world server.
        lobby_token: u64,
        /// The world id. LobbyGate does not send it to the client.
        world_id: i16,
    }
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_GetCharacterInfoListOkCmd`. A fragment packet.
    /// C++ format: `"hiqqhCqohsbqQQi;"`.
    LobbyLobbyGateGetCharacterInfoListOk = 0x24, "LobbyLobbyGate_GetCharacterInfoListOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_ListGoodsOkCmd`. A fragment packet.
    /// C++ format: `"hiqCqiQQqqssissbbCiiibb;;"`.
    LobbyLobbyGateListGoodsOk = 0x44, "LobbyLobbyGate_ListGoodsOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_TakeGoodsOkCmd`. A fragment packet. C++ format: `"hiqqCqqqiQ;"`.
    LobbyLobbyGateTakeGoodsOk = 0x47, "LobbyLobbyGate_TakeGoodsOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_ListLobbyServiceItemInfoOkCmd`. A fragment packet.
    /// C++ format: `"hiqQiCqqqiQ;"`.
    LobbyLobbyGateListLobbyServiceItemInfoOk = 0x4A, "LobbyLobbyGate_ListLobbyServiceItemInfoOkCmd"
}
fragment_packet! {
    /// PDB: `LobbyLobbyGate_GetServiceEntryListOkCmd`. A fragment packet. C++ format: `"hiqCqQqohq;"`.
    LobbyLobbyGateGetServiceEntryListOk = 0x50, "LobbyLobbyGate_GetServiceEntryListOkCmd"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_gate_contents_rule_list_fail_bytes() {
        let mut buf = Vec::new();
        let p = LobbyGateContentsRuleListFail {
            reason: LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED,
        };
        assert!(p.encode(&mut Writer::new(&mut buf, 64)).is_ok());
        assert_eq!(buf, [0xEA, 0x00]);
        assert_eq!(
            LobbyGateContentsRuleListFail::decode(&mut Reader::new(&buf)),
            Ok(p)
        );
    }

    #[test]
    fn lobby_lobby_gate_init_session_with_np_token_req_bytes() {
        let mut buf = Vec::new();
        let p = LobbyLobbyGateInitSessionWithNPTokenReq {
            gate_key: 1,
            np_token: [0x11; 16],
            portal_account_id: [0x22; 16],
            ip_address: 0x0100_007F,
        };
        assert!(p.encode(&mut Writer::new(&mut buf, 64)).is_ok());
        assert_eq!(buf.len(), 8 + 16 + 16 + 4);
        assert_eq!(buf.get(..8), Some(&1i64.to_le_bytes()[..]));
        assert_eq!(buf.get(40..), Some(&[0x7F, 0, 0, 1][..]));
        assert_eq!(
            LobbyLobbyGateInitSessionWithNPTokenReq::decode(&mut Reader::new(&buf)),
            Ok(p)
        );
    }

    #[test]
    fn lobby_gate_hello_req_rejects_long_handshake_data() {
        let mut buf = Vec::new();
        let data = vec![0u8; 4001];
        let p = LobbyGateHelloReq {
            packet_version: 58,
            handshake_data: &data,
        };
        assert!(p.encode(&mut Writer::new(&mut buf, 8000)).is_ok());
        assert!(LobbyGateHelloReq::decode(&mut Reader::new(&buf)).is_err());
    }
}
