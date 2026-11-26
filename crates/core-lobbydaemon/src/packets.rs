//! The LobbyLobbyGate packets that the core uses (STYLE R1, R7).
//!
//! PDB: `LobbyLobbyGateMainPacketCommand` (`Packet/LobbyLobbyGatePacketCommand.h`).
//! The type name is the enum value without `Cmd` and without the underscore.
//! The doc of each type gives the C++ format string. The first `h` is the command.
//!
//! LIFT: stand-in for `proto::lobby_lobby_gate` until the step 3 merge.

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, Writer};

/// PDB: `id128`. Format char `o`: 16 bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id128(pub [u8; 16]);

impl Id128 {
    /// PDB: `ID128_ID_ZERO`.
    pub const ZERO: Self = Self([0; 16]);

    /// Makes an id from the two 64-bit halves. PDB: `id128::id[0]`, `id128::id[1]`.
    #[must_use]
    pub fn from_halves(lo: u64, hi: u64) -> Self {
        let mut b = [0u8; 16];
        let (l, h) = b.split_at_mut(8);
        l.copy_from_slice(&lo.to_le_bytes());
        h.copy_from_slice(&hi.to_le_bytes());
        Self(b)
    }

    /// True if all bytes are zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 16]
    }

    /// LIFT: the key for `ShardInfo::owner_of`. It is the XOR of the two halves.
    #[must_use]
    pub fn shard_key(&self) -> u64 {
        let (mut lo, mut hi) = ([0u8; 8], [0u8; 8]);
        let (l, h) = self.0.split_at(8);
        lo.copy_from_slice(l);
        hi.copy_from_slice(h);
        u64::from_le_bytes(lo) ^ u64::from_le_bytes(hi)
    }
}

/// PDB: `LobbyLobbyGateFailReason`. Format char `E` (2 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateFailReason(pub u16);

impl LobbyLobbyGateFailReason {
    /// PDB: `LOBBYLOBBYGATE_SYSTEM_ERROR`.
    pub const SYSTEM_ERROR: Self = Self(2);
    /// PDB: `LOBBYLOBBYGATE_NO_SUCH_SESSION`.
    pub const NO_SUCH_SESSION: Self = Self(4);
    /// PDB: `LOBBYLOBBYGATE_INVALID_SESSION_STATE`.
    pub const INVALID_SESSION_STATE: Self = Self(5);
    /// PDB: `LOBBYLOBBYGATE_INVALID_PARAMETER`.
    pub const INVALID_PARAMETER: Self = Self(6);
    /// PDB: `LOBBYLOBBYGATE_HELLOFAIL_INVALID_PACKET_VERSION`.
    pub const HELLOFAIL_INVALID_PACKET_VERSION: Self = Self(0xA);
    /// PDB: `LOBBYLOBBYGATE_HELLOFAIL_NO_SUCH_LOBBY_GATE`.
    pub const HELLOFAIL_NO_SUCH_LOBBY_GATE: Self = Self(0xB);
    /// PDB: `LOBBYLOBBYGATE_HELLOFAIL_ALREADY_EXISTS`.
    pub const HELLOFAIL_ALREADY_EXISTS: Self = Self(0xE);
}

/// PDB: the `lobbylobbygatepacket-version` that LobbyGate sends in `HelloReq` (`LobbyD::hello`, LobbyGate 0x9d80).
pub const LOBBYLOBBYGATE_PACKET_VERSION: i16 = 58;

/// PDB: the first valid command, `LobbyLobbyGate_HelloReqCmd`.
pub const CMD_MIN: u16 = 0x1;
/// PDB: `LobbyLobbyGate_ChangedGradeLevelNotifyCmd`, the last valid command.
pub const CMD_LAST: u16 = 0x6E;

/// LIFT: the payload limit of one fragment. `Packet` holds 4000 bytes; the size, the command and the
/// total-size field use 8 bytes (`FragmentPacketSplitter::AddBuffer`).
pub const FRAGMENT_PAYLOAD_MAX: usize = 4000 - 8;

/// LIFT: one wire field of a fixed size. It lets `lobby_packet!` write `Encode` and `Decode`.
pub trait WireField: Sized {
    /// Writes the field.
    ///
    /// # Errors
    /// The frame is full.
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError>;
    /// Reads the field.
    ///
    /// # Errors
    /// The body is too short.
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError>;
}

macro_rules! wire_field {
    ($($t:ty => $m:ident),*) => {$(
        impl WireField for $t {
            fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                w.$m(*self).map(|_| ())
            }
            fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
                r.$m()
            }
        }
    )*};
}
wire_field!(u8 => u8, i8 => i8, i16 => i16, u16 => u16, i32 => i32, u32 => u32, i64 => i64, u64 => u64);

impl WireField for Id128 {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.bytes16(&self.0).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.bytes16().map(Self)
    }
}

impl WireField for LobbyLobbyGateFailReason {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.0).map(|_| ())
    }
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.u16().map(Self)
    }
}

/// LIFT: makes one packet type with fields of a fixed size. Copy this form for a new packet.
macro_rules! lobby_packet {
    ($(#[$m:meta])* $name:ident = $cmd:literal, $pdb:literal { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$fm])* pub $f: $t,)*
        }
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
        impl Encode for $name {
            fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                $(WireField::put(&self.$f, w)?;)*
                Ok(())
            }
        }
        impl<'a> Decode<'a> for $name {
            fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                Ok(Self { $($f: WireField::get(r)?,)* })
            }
        }
    };
}

lobby_packet! {
    /// PDB: `LobbyLobbyGate_HelloReqCmd`. Format `"hhhh"` (`LobbyD::hello`, LobbyGate 0x9d80).
    LobbyLobbyGateHelloReq = 0x1, "LobbyLobbyGate_HelloReqCmd" {
        /// The predefined world id of the gate.
        gate_wid: i16,
        /// The packet version. See [`LOBBYLOBBYGATE_PACKET_VERSION`].
        packet_version: i16,
        /// The internal port of the gate.
        internal_port: i16,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_HelloFailCmd`. Format `"hh"` (`HandleLobbyLobbyGate_HelloFail`, LobbyGate).
    LobbyLobbyGateHelloFail = 0x3, "LobbyLobbyGate_HelloFailCmd" {
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd`. Format `"hqqqi"`
    /// (`LobbyD::SendInitSessionWithLobbyTokenReq`, LobbyGate).
    LobbyLobbyGateInitSessionWithLobbyTokenReq = 0xC, "LobbyLobbyGate_InitSessionWithLobbyTokenReqCmd" {
        /// The key of the anonymous client at the gate.
        gatekey: u64,
        /// The cli-session key.
        clikey: u64,
        /// The lobby token.
        lobby_token: u64,
        /// The IPv4 address of the client.
        ip_address: u32,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenOkCmd`. Format `"hqq"` (0xbc080).
    LobbyLobbyGateInitSessionWithLobbyTokenOk = 0xD, "LobbyLobbyGate_InitSessionWithLobbyTokenOkCmd" {
        /// The gate key.
        gatekey: u64,
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_InitSessionWithLobbyTokenFailCmd`. Format `"hqE"` (0xbc150).
    LobbyLobbyGateInitSessionWithLobbyTokenFail = 0xE, "LobbyLobbyGate_InitSessionWithLobbyTokenFailCmd" {
        /// The gate key.
        gatekey: u64,
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenReqCmd`. Format `"hq"`
    /// (`LobbyD::SendStartSessionWithLobbyTokenReq`, LobbyGate 0xa920).
    LobbyLobbyGateStartSessionWithLobbyTokenReq = 0xF, "LobbyLobbyGate_StartSessionWithLobbyTokenReqCmd" {
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenFailCmd`. Format `"hqE"` (0xbc8f0).
    LobbyLobbyGateStartSessionWithLobbyTokenFail = 0x11, "LobbyLobbyGate_StartSessionWithLobbyTokenFailCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_LostConnectionNotifyCmd`. Format `"hq"` (`LobbyD::SendLostConnectionNotify`, LobbyGate 0xad20).
    LobbyLobbyGateLostConnectionNotify = 0x13, "LobbyLobbyGate_LostConnectionNotifyCmd" {
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_CloseAnonymousSessionNotifyCmd`. Format `"hq"` (0xbc9c0).
    LobbyLobbyGateCloseAnonymousSessionNotify = 0x14, "LobbyLobbyGate_CloseAnonymousSessionNotifyCmd" {
        /// The gate key.
        gatekey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_CloseSessionNotifyCmd`. Format `"hq"` (0xbca80).
    LobbyLobbyGateCloseSessionNotify = 0x15, "LobbyLobbyGate_CloseSessionNotifyCmd" {
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_KickNotifyCmd`. Format `"hqQ"` (0xbcb40).
    LobbyLobbyGateKickNotify = 0x16, "LobbyLobbyGate_KickNotifyCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The lobby-gate kick reason. PDB: `GetLobbyGateKickReason`.
        reason: i8,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetCharacterInfoListReqCmd`. Format `"hq"` (0xc5360).
    LobbyLobbyGateGetCharacterInfoListReq = 0x23, "LobbyLobbyGate_GetCharacterInfoListReqCmd" {
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetCharacterInfoListFailCmd`. Format `"hqE"` (0xbcc10).
    LobbyLobbyGateGetCharacterInfoListFail = 0x25, "LobbyLobbyGate_GetCharacterInfoListFailCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetCharacterInfoReqCmd`. Format `"hqo"` (0xc5630).
    LobbyLobbyGateGetCharacterInfoReq = 0x26, "LobbyLobbyGate_GetCharacterInfoReqCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The character slot.
        slotid: Id128,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetCharacterInfoFailCmd`. Format `"hqoE"` (0xbcce0).
    LobbyLobbyGateGetCharacterInfoFail = 0x28, "LobbyLobbyGate_GetCharacterInfoFailCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The character slot.
        slotid: Id128,
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetServiceEntryListReqCmd`. Format `"hq"` (0xc8aa0).
    LobbyLobbyGateGetServiceEntryListReq = 0x4F, "LobbyLobbyGate_GetServiceEntryListReqCmd" {
        /// The cli-session key.
        clikey: u64,
    }
}
lobby_packet! {
    /// PDB: `LobbyLobbyGate_GetServiceEntryListFailCmd`. Format `"hqE"` (0xbf3c0).
    LobbyLobbyGateGetServiceEntryListFail = 0x51, "LobbyLobbyGate_GetServiceEntryListFailCmd" {
        /// The cli-session key.
        clikey: u64,
        /// The reason.
        reason: LobbyLobbyGateFailReason,
    }
}

/// LIFT: writes the head of a `FragmentPacket` that has one fragment: the total payload size (`i`).
/// PDB: `FragmentPacketSplitter::AddBuffer` and `Finalize` (`Packet/FragmentPacket.cpp`).
///
/// ❓ A payload above [`FRAGMENT_PAYLOAD_MAX`] needs more fragments. The splitter is not ported: the call
/// fails with `EncodeError::Overflow` and the caller sends its fail packet.
fn fragment_head(w: &mut Writer<'_>, payload: usize) -> Result<(), EncodeError> {
    if payload > FRAGMENT_PAYLOAD_MAX {
        return Err(EncodeError::Overflow);
    }
    w.i32(i32::try_from(payload).map_err(|_| EncodeError::Overflow)?)?;
    Ok(())
}

/// One character on the wire. Format `"qohsbqQQi"`.
/// PDB: `Character::FetchCharacterInfo` (LobbyDaemon 0x310c0 and 0x31380).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterInfo<'a> {
    /// PDB: `Character::DB::pcid`.
    pub pcid: u64,
    /// PDB: `Character::DB::slotid`.
    pub slotid: Id128,
    /// PDB: `Character::DB::belongingWorld`.
    pub belonging_world: i16,
    /// PDB: `Character::DB::name`, without the end zero.
    pub name: &'a [u16],
    /// PDB: `Character::DB::showcase`.
    pub showcase: &'a [u8],
    /// PDB: `Character::DB::lastPlayEndTime`.
    pub last_play_end_time: i64,
    /// 1 = usual, 2 = wait deletion, 3 = stuck, 0 = unknown. PDB: `Character::ClientState`.
    pub client_state: i8,
    /// PDB: `Character::DB::jumpingCharacterState`.
    pub jumping_character_state: i8,
    /// The seconds until the deletion. 0 if the character does not wait for deletion.
    pub deletion_remain: i32,
}

impl CharacterInfo<'_> {
    fn wire_len(&self) -> usize {
        8 + 16 + 2 + (2 + self.name.len() * 2) + (2 + self.showcase.len()) + 8 + 1 + 1 + 4
    }

    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.pcid)?
            .bytes16(&self.slotid.0)?
            .i16(self.belonging_world)?;
        w.wstr_units(self.name)?
            .blob(self.showcase)?
            .i64(self.last_play_end_time)?;
        w.i8(self.client_state)?
            .i8(self.jumping_character_state)?
            .i32(self.deletion_remain)?;
        Ok(())
    }
}

/// PDB: `LobbyLobbyGate_GetCharacterInfoListOkCmd`. Fragment format `"hiqqhCqohsbqQQi;"` (0xc5360).
///
/// LIFT: encode only. The list borrows the session data, so the type has no `Decode`.
#[derive(Clone, Copy, Debug)]
pub struct LobbyLobbyGateGetCharacterInfoListOk<'a, I> {
    /// The cli-session key.
    pub clikey: u64,
    /// The server time in Unix seconds. PDB: `_time64`.
    pub now: i64,
    /// PDB: `LobbyDaemon::_timeZoneBias`.
    pub time_zone_bias: i16,
    /// The characters.
    pub characters: I,
    /// LIFT: makes the lifetime of the items visible.
    pub marker: core::marker::PhantomData<&'a ()>,
}

impl<'a, I: Iterator<Item = CharacterInfo<'a>> + Clone> Command
    for LobbyLobbyGateGetCharacterInfoListOk<'a, I>
{
    const CMD: u16 = 0x24;
    const NAME: &'static str = "LobbyLobbyGate_GetCharacterInfoListOkCmd";
}

impl<'a, I: Iterator<Item = CharacterInfo<'a>> + Clone> Encode
    for LobbyLobbyGateGetCharacterInfoListOk<'a, I>
{
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        let (mut count, mut len) = (0usize, 8 + 8 + 2 + 2);
        for c in self.characters.clone() {
            count += 1;
            len += c.wire_len();
        }
        fragment_head(w, len)?;
        w.u64(self.clikey)?.i64(self.now)?.i16(self.time_zone_bias)?;
        w.u16(u16::try_from(count).map_err(|_| EncodeError::TooLong)?)?;
        for c in self.characters.clone() {
            c.encode(w)?;
        }
        Ok(())
    }
}

/// PDB: `LobbyLobbyGate_GetCharacterInfoOkCmd`. Format `"hqqohsbqQQi"` (0xc5630).
///
/// LIFT: encode only. The character borrows the session data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateGetCharacterInfoOk<'a> {
    /// The cli-session key.
    pub clikey: u64,
    /// The character.
    pub character: CharacterInfo<'a>,
}

impl Command for LobbyLobbyGateGetCharacterInfoOk<'_> {
    const CMD: u16 = 0x27;
    const NAME: &'static str = "LobbyLobbyGate_GetCharacterInfoOkCmd";
}

impl Encode for LobbyLobbyGateGetCharacterInfoOk<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.clikey)?;
        self.character.encode(w)
    }
}

/// PDB: `LobbyLobbyGate_GetServiceEntryListOkCmd`. Fragment format `"hiqCqQqohq;"` (0xc8aa0).
///
/// LIFT: `LobbyService::Fetch` is not ported, and no ported code adds a service entry. The list is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateGetServiceEntryListOk {
    /// The cli-session key.
    pub clikey: u64,
}

impl Command for LobbyLobbyGateGetServiceEntryListOk {
    const CMD: u16 = 0x50;
    const NAME: &'static str = "LobbyLobbyGate_GetServiceEntryListOkCmd";
}

impl Encode for LobbyLobbyGateGetServiceEntryListOk {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        fragment_head(w, 8 + 2)?;
        w.u64(self.clikey)?.u16(0)?;
        Ok(())
    }
}

/// PDB: `LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd`. Fragment format `"hiqCiiiii;CiiQiqq;iqiq"` (0xbc610).
///
/// LIFT: `GradeService` is not ported. The two grade lists are empty; this is the C++ form for
/// `enableGrade == false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateStartSessionWithLobbyTokenOk {
    /// The cli-session key.
    pub clikey: u64,
    /// PDB: `creationQuota - creationCount` of `JumpingCharacterCreationQuota`.
    pub remain_jumping_character_creation_quota: i32,
    /// PDB: `GameAccountExpInfo::ExpInfo::exp`.
    pub exp: i64,
    /// PDB: `GameAccountExpInfo::ExpInfo::expQuotaPerDay`.
    pub exp_quota_per_day: i32,
    /// PDB: `GameAccountExpInfo::ExpInfo::lastUpdateTime`.
    pub last_update_time: i64,
}

impl Command for LobbyLobbyGateStartSessionWithLobbyTokenOk {
    const CMD: u16 = 0x10;
    const NAME: &'static str = "LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd";
}

impl Encode for LobbyLobbyGateStartSessionWithLobbyTokenOk {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        fragment_head(w, 8 + 2 + 2 + 4 + 8 + 4 + 8)?;
        w.u64(self.clikey)?.u16(0)?.u16(0)?;
        w.i32(self.remain_jumping_character_creation_quota)?;
        w.i64(self.exp)?
            .i32(self.exp_quota_per_day)?
            .i64(self.last_update_time)?;
        Ok(())
    }
}

/// PDB: `LobbyLobbyGate_HelloOkCmd`. Fragment format `"hiChhsQQiihhiQQQQQQQ;QQqCqqiQiic;"`
/// (`HandleLobbyLobbyGate_HelloOk`, LobbyGate).
///
/// ❓ The sender (`HandleLobbyLobbyGate_HelloReq`, 0xc25c0) is a stub in the lift. The world list and the
/// PC cafe mileage data are not ported: the two lists are empty and the three mileage fields are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLobbyGateHelloOk;

impl Command for LobbyLobbyGateHelloOk {
    const CMD: u16 = 0x2;
    const NAME: &'static str = "LobbyLobbyGate_HelloOkCmd";
}

impl Encode for LobbyLobbyGateHelloOk {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        fragment_head(w, 2 + 1 + 1 + 8 + 2)?;
        w.u16(0)?.u8(0)?.u8(0)?.i64(0)?.u16(0)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body<P: Encode>(p: &P) -> Vec<u8> {
        let mut buf = Vec::new();
        assert!(
            p.encode(&mut Writer::new(&mut buf, contract::wire::MAX_BODY))
                .is_ok()
        );
        buf
    }

    #[test]
    fn lobby_packet_round_trip() {
        let p = LobbyLobbyGateInitSessionWithLobbyTokenReq {
            gatekey: 1,
            clikey: 2,
            lobby_token: 3,
            ip_address: 0x0100_007F,
        };
        let b = body(&p);
        assert_eq!(b.len(), 8 + 8 + 8 + 4);
        assert_eq!(
            LobbyLobbyGateInitSessionWithLobbyTokenReq::decode(&mut Reader::new(&b)),
            Ok(p)
        );
        let f = LobbyLobbyGateGetCharacterInfoFail {
            clikey: 9,
            slotid: Id128::from_halves(1, 2),
            reason: LobbyLobbyGateFailReason::NO_SUCH_SESSION,
        };
        assert_eq!(
            LobbyLobbyGateGetCharacterInfoFail::decode(&mut Reader::new(&body(&f))),
            Ok(f)
        );
    }

    #[test]
    fn fragment_head_holds_payload_size() {
        let b = body(&LobbyLobbyGateGetServiceEntryListOk { clikey: 7 });
        assert_eq!(b, [10, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn fragment_head_too_large_fails() {
        let showcase = vec![0u8; FRAGMENT_PAYLOAD_MAX];
        let c = CharacterInfo {
            pcid: 1,
            slotid: Id128::ZERO,
            belonging_world: 1,
            name: &[],
            showcase: &showcase,
            last_play_end_time: 0,
            client_state: 1,
            jumping_character_state: 0,
            deletion_remain: 0,
        };
        let p = LobbyLobbyGateGetCharacterInfoListOk {
            clikey: 1,
            now: 0,
            time_zone_bias: 0,
            characters: core::iter::once(c),
            marker: core::marker::PhantomData,
        };
        let mut buf = Vec::new();
        assert_eq!(
            p.encode(&mut Writer::new(&mut buf, contract::wire::MAX_BODY)),
            Err(EncodeError::Overflow)
        );
    }

    #[test]
    fn id128_shard_key_is_xor_of_halves() {
        assert_eq!(Id128::from_halves(0xF0, 0x0F).shard_key(), 0xFF);
        assert!(Id128::ZERO.is_zero());
    }
}
