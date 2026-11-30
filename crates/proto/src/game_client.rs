//! The game client edge: the version-neutral game messages of the cards gd-4, gd-5 and gd-12 and the two dialects
//! that read and write them. Card gd-5 adds the `Pc::Send*` messages and the board gacha fails of
//! `core-gamedaemon`. Card gd-12 adds `RetrieveRankingRewardListOk` and `AcquireSkill2Notify`.
//!
//! The model is the LobbyGate seam ([`crate::client`]). A GameDaemon core never names a game wire id. It gets a
//! [`GameClientMsg`] from [`GameClientDialect::decode`] and gives a [`GameServerMsg`] to
//! [`GameClientDialect::encode`]. Plan: `docs/plan/game-wire-167-vs-2019.md`.
//!
//! ```text
//!  client bytes ─▶ net ─▶ PacketCrypt ─▶ GameClientDialect::decode ─▶ GameClientMsg ─▶ core-gamedaemon
//!  client bytes ◀─ net ◀─ PacketCrypt ◀─ GameClientDialect::encode ◀─ GameServerMsg ◀─ core-gamedaemon
//! ```
//!
//! | Dialect | Ids |
//! | --- | --- |
//! | [`GameR2019`] | The 2019 ids (`Game_*Cmd`, `bns-server/Docs/Client/RE/neo/commands-2019.tsv`). |
//! | [`GameKr167`] | The ids of the 2016 KR client 0.0.167.5864 (`game-commands-167-draft.tsv` of bns-client-lift). |
//!
//! Both dialects use the 2019 field formats. The 167 draft gives the same field count for each command with a
//! 167 row. A command with no 167 row has no `kr167` path: decode gives [`GameClientMsg::Unknown`] and encode gives
//! [`GameEncodeError::NoPath`].
// LIFT: no PDB name for the items of this module. The C++ server has one client build, so its handlers read and
// write the `Game_*Cmd` packets directly.

use core::fmt;

use contract::wire::MAX_BODY;
use contract::{DecodeError, EncodeError, Frame, Reader, Writer};

use crate::client::DialectId;
use crate::fragment::push_bypass_frame;

/// A game packet from the client, in neutral form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameClientMsg {
    /// PDB: `Game_PingReqCmd`. The handler reads no field.
    PingReq,
    /// PDB: `Game_GodSayCmd`. The handler reads only the command id (`Decompose("h")`).
    GodSay {
        /// The command id that the client sent. The C++ handler logs it.
        cmd: i16,
    },
    /// PDB: `Game_AcquireRenewalQuestReqCmd`. The handler reads no field.
    AcquireRenewalQuestReq,
    /// PDB: `Game_CheckRoundTripTimeReqCmd`. Format `"hqq"`.
    CheckRoundTripTimeReq {
        /// The first value. The server sends it back.
        data1: i64,
        /// The second value. The server sends it back.
        data2: i64,
    },
    /// PDB: `Game_CreatePartyReqCmd`. The handler reads no field.
    CreatePartyReq,
    /// PDB: `Game_ExtendJumpingCharacterCreationQuotaWithWarehouseItemReqCmd`. Format `"hqqi"`.
    ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq {
        /// PDB: `ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam::labelId`.
        label_id: i64,
        /// PDB: `ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam::itemInstanceId`.
        item_instance_id: i64,
        /// PDB: `ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam::itemDataId`.
        item_data_id: i32,
    },
    /// PDB: `Game_PickGemCardReqCmd`. The handler reads no field.
    PickGemCardReq,
    /// PDB: `Game_RestoreVitalityReqCmd`. The handler reads no field.
    RestoreVitalityReq,
    /// PDB: `Game_SaveVitalityReqCmd`. The handler reads no field.
    SaveVitalityReq,
    /// PDB: `Game_SendPetitionChatNotifyReqCmd`. The handler reads no field.
    SendPetitionChatNotifyReq,
    /// PDB: `Game_UpgradeJumpingCharacterStateWithCreationQuotaReqCmd`. The handler reads no field.
    UpgradeJumpingCharacterStateWithCreationQuotaReq,
    /// A command that the dialect does not know (or that is not in the seam yet).
    Unknown {
        /// The command id.
        cmd: u16,
    },
}

/// The kind of a [`GameClientMsg`], with no fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)] // Each kind has the name of its message.
pub enum GameClientMsgKind {
    PingReq,
    GodSay,
    AcquireRenewalQuestReq,
    CheckRoundTripTimeReq,
    CreatePartyReq,
    ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq,
    PickGemCardReq,
    RestoreVitalityReq,
    SaveVitalityReq,
    SendPetitionChatNotifyReq,
    UpgradeJumpingCharacterStateWithCreationQuotaReq,
}

impl GameClientMsgKind {
    /// All kinds, in the order of the plan table.
    pub const ALL: [Self; 11] = [
        Self::PingReq,
        Self::GodSay,
        Self::CreatePartyReq,
        Self::SendPetitionChatNotifyReq,
        Self::CheckRoundTripTimeReq,
        Self::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq,
        Self::UpgradeJumpingCharacterStateWithCreationQuotaReq,
        Self::SaveVitalityReq,
        Self::RestoreVitalityReq,
        Self::PickGemCardReq,
        Self::AcquireRenewalQuestReq,
    ];
}

/// One entry of [`GameServerMsg::RetrieveRankingRewardListOk`].
///
/// Format `"ciciqq"` inside `"hCciciqq;"` (`Pc::SendRetrieveRankingRewardListOk`, GameDaemon 0x5d7f30).
// LIFT: no PDB name for the wire entry struct. The C++ composes the 6 fields from the map key and
// `RankingRewardInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RankingRewardListItem {
    /// The season contents type (byte 7 of the ranking reward map key).
    pub season_contents_type: i8,
    /// The season contents schedule number (bits 24..55 of the ranking reward map key).
    pub season_contents_schedule_number: i32,
    /// The season contents result schedule number (byte 2 of the ranking reward map key).
    pub season_contents_result_schedule_number: i8,
    /// PDB: `RankingRewardInfo::rankingPerJob`.
    pub ranking_per_job: i32,
    /// PDB: `RankingRewardInfo::lastAccumulationRequestTime`.
    pub last_accumulation_request_time: i64,
    /// PDB: `RankingRewardInfo::accumulatedPrimaryScore`.
    pub accumulated_primary_score: i64,
}

/// A game packet to the client, in neutral form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameServerMsg {
    /// PDB: `Game_AcquireRenewalQuestFailCmd`. Format `"hE"`.
    AcquireRenewalQuestFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_AcquireSkill2NotifyCmd`. Format `"hiccc"`. `SkillContainer::responseAcquire2` sends it.
    AcquireSkill2Notify {
        /// The skill data id.
        skill_id: i32,
        /// The skill variation id.
        variation_id: i8,
        /// The build-up level.
        build_up_level: i8,
        /// The skill page.
        page: i8,
    },
    /// PDB: `Game_CheckRoundTripTimeOkCmd`. Format `"hqq"`.
    CheckRoundTripTimeOk {
        /// The first value of the request.
        data1: i64,
        /// The second value of the request.
        data2: i64,
    },
    /// PDB: `Game_CreatePartyFailCmd`. Format `"hE"`.
    CreatePartyFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_ExtendJumpingCharacterCreationQuotaWithWarehouseItemFailCmd`. Format `"hEqq"`.
    ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
        /// The fail reason.
        fail_reason: i16,
        /// The label id of the request.
        label_id: i64,
        /// The item instance id of the request.
        item_instance_id: i64,
    },
    /// PDB: `Game_UpgradeJumpingCharacterStateWithCreationQuotaFailCmd`. Format `"hE"`.
    UpgradeJumpingCharacterStateWithCreationQuotaFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_InitializeSeasonContentsInfoFailCmd`. Format `"hh"`. `Pc::SendInitializeSeasonContentsRecordFail`
    /// sends it.
    InitializeSeasonContentsInfoFail {
        /// The fail reason. The C++ sends the constant 2.
        fail_reason: i16,
    },
    /// PDB: `Game_TurnBackFromPortalFailCmd`. Format `"hi"`. `Pc::AvailableTurnBack` sends it.
    TurnBackFromPortalFail {
        /// The fail reason (1185 or 1186).
        fail_reason: i32,
    },
    /// PDB: `Game_LeaveArenaLobbyOkCmd`. Format `"hQ"` (`Q` is one byte). `Pc::ReturnToGameByEnterFail` sends it.
    LeaveArenaLobbyOk {
        /// The C++ sends the constant 3.
        // ❓ No PDB name for the field.
        value: i8,
    },
    /// PDB: `Game_RetrieveGuildRankingInfoFailCmd`. Format `"hE"`.
    RetrieveGuildRankingInfoFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_RetrieveRankingRewardListOkCmd`. Format `"hCciciqq;"`. `Pc::SendRetrieveRankingRewardListOk` sends
    /// it.
    RetrieveRankingRewardListOk {
        /// The rewards that the pc has not taken yet.
        items: Vec<RankingRewardListItem>,
    },
    /// PDB: `Game_RetrieveRankingRewardListFailCmd`. Format `"hE"`.
    RetrieveRankingRewardListFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_TakeRankingRewardFailCmd`. Format `"hE"`.
    TakeRankingRewardFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_RetrieveChallengePartyRankingInfoFailCmd`. Format `"hE"`.
    RetrieveChallengePartyRankingInfoFail {
        /// The fail reason.
        fail_reason: i16,
    },
    /// PDB: `Game_BoardGachaRetrieveSeasonFailCmd`. Format `"hE"`. `BoardGachaRetrieveSeasonInfoWSO::SendFail`
    /// sends it.
    BoardGachaRetrieveSeasonFail {
        /// The fail reason. The C++ sends the constant 2.
        fail_reason: i16,
    },
    /// PDB: `Game_BoardGachaSessionCloseFailCmd`. Format `"hE"`. `BoardGachaSessionCloseWSO::SendFail` sends it.
    BoardGachaSessionCloseFail {
        /// The fail reason. The C++ sends the constant 2.
        fail_reason: i16,
    },
    /// PDB: `Game_BoardGachaBoardInfoFailCmd`. Format `"hE"`. `BoardGachaBoardInfoReqWSO::SendFail` sends it.
    BoardGachaBoardInfoFail {
        /// The fail reason. The C++ sends the constant 2.
        fail_reason: i16,
    },
    /// PDB: `Game_BoardGachaRetrieveParticipationInfoAllFailCmd`. Format `"hE"`.
    /// `BoardGachaRetrieveParticipationInfoAllWSO::SendFail` sends it.
    BoardGachaRetrieveParticipationInfoAllFail {
        /// The fail reason. The C++ sends the constant 2.
        fail_reason: i16,
    },
    /// PDB: `Game_RegisterCraftFailCmd`. Format `"hEi"`.
    RegisterCraftFail {
        /// The fail reason.
        fail_reason: i16,
        /// The recipe id.
        recipe_id: i32,
    },
    /// PDB: `Game_TakeCraftFailCmd`. Format `"hEq"`.
    TakeCraftFail {
        /// The fail reason.
        fail_reason: i16,
        /// The craft id.
        craft_id: u64,
    },
    /// PDB: `Game_AbortCraftFailCmd`. Format `"hEq"`.
    AbortCraftFail {
        /// The fail reason. The C++ sends the constant 3.
        fail_reason: i16,
        /// The craft id.
        craft_id: u64,
    },
    /// PDB: `Game_JoinCraftUnionFailCmd`. Format `"hEc"`.
    JoinCraftUnionFail {
        /// The fail reason.
        fail_reason: i16,
        /// The union type.
        union_type: i8,
    },
    /// PDB: `Game_LeaveCraftUnionFailCmd`. Format `"hEc"`.
    LeaveCraftUnionFail {
        /// The fail reason.
        fail_reason: i16,
        /// The union type.
        union_type: i8,
    },
}

/// The kind of a [`GameServerMsg`], with no fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)] // Each kind has the name of its message.
pub enum GameServerMsgKind {
    AcquireRenewalQuestFail,
    AcquireSkill2Notify,
    CheckRoundTripTimeOk,
    CreatePartyFail,
    ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail,
    UpgradeJumpingCharacterStateWithCreationQuotaFail,
    InitializeSeasonContentsInfoFail,
    TurnBackFromPortalFail,
    LeaveArenaLobbyOk,
    RetrieveGuildRankingInfoFail,
    RetrieveRankingRewardListOk,
    RetrieveRankingRewardListFail,
    TakeRankingRewardFail,
    RetrieveChallengePartyRankingInfoFail,
    BoardGachaRetrieveSeasonFail,
    BoardGachaSessionCloseFail,
    BoardGachaBoardInfoFail,
    BoardGachaRetrieveParticipationInfoAllFail,
    RegisterCraftFail,
    TakeCraftFail,
    AbortCraftFail,
    JoinCraftUnionFail,
    LeaveCraftUnionFail,
}

impl GameServerMsgKind {
    /// All kinds, in the order of the plan table (the 2019 id).
    pub const ALL: [Self; 23] = [
        Self::InitializeSeasonContentsInfoFail,
        Self::CreatePartyFail,
        Self::TurnBackFromPortalFail,
        Self::CheckRoundTripTimeOk,
        Self::LeaveArenaLobbyOk,
        Self::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail,
        Self::UpgradeJumpingCharacterStateWithCreationQuotaFail,
        Self::RetrieveGuildRankingInfoFail,
        Self::RetrieveRankingRewardListOk,
        Self::RetrieveRankingRewardListFail,
        Self::TakeRankingRewardFail,
        Self::RetrieveChallengePartyRankingInfoFail,
        Self::BoardGachaRetrieveSeasonFail,
        Self::BoardGachaSessionCloseFail,
        Self::BoardGachaBoardInfoFail,
        Self::BoardGachaRetrieveParticipationInfoAllFail,
        Self::AcquireRenewalQuestFail,
        Self::AcquireSkill2Notify,
        Self::RegisterCraftFail,
        Self::TakeCraftFail,
        Self::AbortCraftFail,
        Self::JoinCraftUnionFail,
        Self::LeaveCraftUnionFail,
    ];
}

impl GameServerMsg {
    /// The kind of the message.
    #[must_use]
    pub const fn kind(&self) -> GameServerMsgKind {
        match self {
            Self::AcquireRenewalQuestFail { .. } => GameServerMsgKind::AcquireRenewalQuestFail,
            Self::AcquireSkill2Notify { .. } => GameServerMsgKind::AcquireSkill2Notify,
            Self::CheckRoundTripTimeOk { .. } => GameServerMsgKind::CheckRoundTripTimeOk,
            Self::CreatePartyFail { .. } => GameServerMsgKind::CreatePartyFail,
            Self::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail { .. } => {
                GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail
            }
            Self::UpgradeJumpingCharacterStateWithCreationQuotaFail { .. } => {
                GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail
            }
            Self::InitializeSeasonContentsInfoFail { .. } => {
                GameServerMsgKind::InitializeSeasonContentsInfoFail
            }
            Self::TurnBackFromPortalFail { .. } => GameServerMsgKind::TurnBackFromPortalFail,
            Self::LeaveArenaLobbyOk { .. } => GameServerMsgKind::LeaveArenaLobbyOk,
            Self::RetrieveGuildRankingInfoFail { .. } => GameServerMsgKind::RetrieveGuildRankingInfoFail,
            Self::RetrieveRankingRewardListOk { .. } => GameServerMsgKind::RetrieveRankingRewardListOk,
            Self::RetrieveRankingRewardListFail { .. } => GameServerMsgKind::RetrieveRankingRewardListFail,
            Self::TakeRankingRewardFail { .. } => GameServerMsgKind::TakeRankingRewardFail,
            Self::RetrieveChallengePartyRankingInfoFail { .. } => {
                GameServerMsgKind::RetrieveChallengePartyRankingInfoFail
            }
            Self::BoardGachaRetrieveSeasonFail { .. } => GameServerMsgKind::BoardGachaRetrieveSeasonFail,
            Self::BoardGachaSessionCloseFail { .. } => GameServerMsgKind::BoardGachaSessionCloseFail,
            Self::BoardGachaBoardInfoFail { .. } => GameServerMsgKind::BoardGachaBoardInfoFail,
            Self::BoardGachaRetrieveParticipationInfoAllFail { .. } => {
                GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail
            }
            Self::RegisterCraftFail { .. } => GameServerMsgKind::RegisterCraftFail,
            Self::TakeCraftFail { .. } => GameServerMsgKind::TakeCraftFail,
            Self::AbortCraftFail { .. } => GameServerMsgKind::AbortCraftFail,
            Self::JoinCraftUnionFail { .. } => GameServerMsgKind::JoinCraftUnionFail,
            Self::LeaveCraftUnionFail { .. } => GameServerMsgKind::LeaveCraftUnionFail,
        }
    }
}

/// A game packet from the client that the dialect cannot read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameDecodeError {
    /// The message that the command id names.
    pub kind: GameClientMsgKind,
    /// The error of the body.
    pub error: DecodeError,
}

impl fmt::Display for GameDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.error)
    }
}

impl core::error::Error for GameDecodeError {}

/// A game message that the dialect cannot write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEncodeError {
    /// The client packet does not fit.
    Wire(EncodeError),
    /// The client build has no command for this message.
    NoPath(GameServerMsgKind),
    /// The client build has no command for this fragment packet.
    NoFragmentPath(GameFragmentKind),
}

impl fmt::Display for GameEncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(e) => e.fmt(f),
            Self::NoPath(k) => write!(f, "{k:?}: no command in this client build"),
            Self::NoFragmentPath(k) => write!(f, "{k:?}: no fragment command in this client build"),
        }
    }
}

impl core::error::Error for GameEncodeError {}

impl From<EncodeError> for GameEncodeError {
    fn from(e: EncodeError) -> Self {
        Self::Wire(e)
    }
}

/// The kind of a fragment packet that a game daemon builds once and sends to many clients.
///
/// A fragment packet has many frames. It does not fit [`GameServerMsg`], which has one frame. The dialect gives
/// only the command id ([`GameClientDialect::fragment_cmd`]). The core composes the frames with
/// `proto::fragment::FragmentPacket`.
// LIFT: no PDB name for the kind. The C++ sets the id in `FragmentPacketSplitter::Command`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameFragmentKind {
    /// The badge synthesis result table that `Data::DataManager::makeBadgeSynthesisResultDataPacket` builds.
    BadgeSynthesisResultData,
}

/// The game wire of one client build.
pub trait GameClientDialect: Send + Sync + fmt::Debug {
    /// The id of the dialect.
    fn id(&self) -> DialectId;

    /// The command id of a client message. `None`: the client build has no such command.
    fn client_cmd(&self, kind: GameClientMsgKind) -> Option<u16>;

    /// The command id of a server message. `None`: the client build has no such command.
    fn server_cmd(&self, kind: GameServerMsgKind) -> Option<u16>;

    /// The command id of a fragment packet. `None`: the client build has no such command.
    fn fragment_cmd(&self, kind: GameFragmentKind) -> Option<u16>;

    /// The command id of a fragment packet, or the error that says the build has none.
    ///
    /// # Errors
    ///
    /// [`GameEncodeError::NoFragmentPath`] when [`GameClientDialect::fragment_cmd`] gives `None`.
    fn fragment_command(&self, kind: GameFragmentKind) -> Result<u16, GameEncodeError> {
        self.fragment_cmd(kind)
            .ok_or(GameEncodeError::NoFragmentPath(kind))
    }

    /// Reads one client frame. A command that the dialect does not know gives [`GameClientMsg::Unknown`], not an
    /// error.
    fn decode(&self, frame: Frame<'_>) -> Result<GameClientMsg, GameDecodeError> {
        let kind = GameClientMsgKind::ALL
            .into_iter()
            .find(|&k| self.client_cmd(k) == Some(frame.cmd));
        match kind {
            Some(kind) => decode_body(kind, frame).map_err(|error| GameDecodeError { kind, error }),
            None => Ok(GameClientMsg::Unknown { cmd: frame.cmd }),
        }
    }

    /// Appends the frame of `msg` (`[len: u16][cmd: u16][body]`) to `list`. On error `list` does not change.
    fn encode(&self, msg: &GameServerMsg, list: &mut Vec<u8>) -> Result<(), GameEncodeError> {
        let kind = msg.kind();
        let cmd = self.server_cmd(kind).ok_or(GameEncodeError::NoPath(kind))?;
        let mut body = Vec::new();
        encode_body(msg, &mut Writer::new(&mut body, MAX_BODY))?;
        push_bypass_frame(list, cmd, &body)?;
        Ok(())
    }
}

/// Gives the game dialect of an id. Each dialect is a `static`; no dialect has state.
#[must_use]
pub fn game_dialect(id: DialectId) -> &'static dyn GameClientDialect {
    match id {
        DialectId::R2019 => &GameR2019,
        DialectId::Kr167 => &GameKr167,
    }
}

/// Reads the body of one known command. The formats are the 2019 formats.
fn decode_body(kind: GameClientMsgKind, frame: Frame<'_>) -> Result<GameClientMsg, DecodeError> {
    let mut r = Reader::new(frame.body);
    Ok(match kind {
        GameClientMsgKind::PingReq => GameClientMsg::PingReq,
        GameClientMsgKind::GodSay => GameClientMsg::GodSay {
            cmd: frame.cmd.cast_signed(),
        },
        GameClientMsgKind::AcquireRenewalQuestReq => GameClientMsg::AcquireRenewalQuestReq,
        GameClientMsgKind::CheckRoundTripTimeReq => GameClientMsg::CheckRoundTripTimeReq {
            data1: r.i64()?,
            data2: r.i64()?,
        },
        GameClientMsgKind::CreatePartyReq => GameClientMsg::CreatePartyReq,
        GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq => {
            GameClientMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq {
                label_id: r.i64()?,
                item_instance_id: r.i64()?,
                item_data_id: r.i32()?,
            }
        }
        GameClientMsgKind::PickGemCardReq => GameClientMsg::PickGemCardReq,
        GameClientMsgKind::RestoreVitalityReq => GameClientMsg::RestoreVitalityReq,
        GameClientMsgKind::SaveVitalityReq => GameClientMsg::SaveVitalityReq,
        GameClientMsgKind::SendPetitionChatNotifyReq => GameClientMsg::SendPetitionChatNotifyReq,
        GameClientMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaReq => {
            GameClientMsg::UpgradeJumpingCharacterStateWithCreationQuotaReq
        }
    })
}

/// Writes the body of one server message. The formats are the 2019 formats.
fn encode_body(msg: &GameServerMsg, w: &mut Writer<'_>) -> Result<(), EncodeError> {
    match msg {
        &GameServerMsg::AcquireRenewalQuestFail { fail_reason }
        | &GameServerMsg::CreatePartyFail { fail_reason }
        | &GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail { fail_reason }
        | &GameServerMsg::InitializeSeasonContentsInfoFail { fail_reason }
        | &GameServerMsg::RetrieveGuildRankingInfoFail { fail_reason }
        | &GameServerMsg::RetrieveRankingRewardListFail { fail_reason }
        | &GameServerMsg::TakeRankingRewardFail { fail_reason }
        | &GameServerMsg::RetrieveChallengePartyRankingInfoFail { fail_reason }
        | &GameServerMsg::BoardGachaRetrieveSeasonFail { fail_reason }
        | &GameServerMsg::BoardGachaSessionCloseFail { fail_reason }
        | &GameServerMsg::BoardGachaBoardInfoFail { fail_reason }
        | &GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail { fail_reason } => {
            w.i16(fail_reason)?;
        }
        &GameServerMsg::AcquireSkill2Notify {
            skill_id,
            variation_id,
            build_up_level,
            page,
        } => {
            w.i32(skill_id)?.i8(variation_id)?.i8(build_up_level)?.i8(page)?;
        }
        GameServerMsg::RetrieveRankingRewardListOk { items } => {
            let count = u16::try_from(items.len()).map_err(|_| EncodeError::TooLong)?;
            w.u16(count)?;
            for item in items {
                w.i8(item.season_contents_type)?
                    .i32(item.season_contents_schedule_number)?
                    .i8(item.season_contents_result_schedule_number)?
                    .i32(item.ranking_per_job)?
                    .i64(item.last_accumulation_request_time)?
                    .i64(item.accumulated_primary_score)?;
            }
        }
        &GameServerMsg::TurnBackFromPortalFail { fail_reason } => {
            w.i32(fail_reason)?;
        }
        &GameServerMsg::LeaveArenaLobbyOk { value } => {
            w.i8(value)?;
        }
        &GameServerMsg::RegisterCraftFail {
            fail_reason,
            recipe_id,
        } => {
            w.i16(fail_reason)?.i32(recipe_id)?;
        }
        &GameServerMsg::TakeCraftFail {
            fail_reason,
            craft_id,
        }
        | &GameServerMsg::AbortCraftFail {
            fail_reason,
            craft_id,
        } => {
            w.i16(fail_reason)?.u64(craft_id)?;
        }
        &GameServerMsg::JoinCraftUnionFail {
            fail_reason,
            union_type,
        }
        | &GameServerMsg::LeaveCraftUnionFail {
            fail_reason,
            union_type,
        } => {
            w.i16(fail_reason)?.i8(union_type)?;
        }
        &GameServerMsg::CheckRoundTripTimeOk { data1, data2 } => {
            w.i64(data1)?.i64(data2)?;
        }
        &GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
            fail_reason,
            label_id,
            item_instance_id,
        } => {
            w.i16(fail_reason)?.i64(label_id)?.i64(item_instance_id)?;
        }
    }
    Ok(())
}

/// The game wire of the 2019 server lift. The ids are the `Game_*Cmd` ids of the 2019 dispatch table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameR2019;

impl GameClientDialect for GameR2019 {
    fn id(&self) -> DialectId {
        DialectId::R2019
    }

    fn fragment_cmd(&self, kind: GameFragmentKind) -> Option<u16> {
        Some(match kind {
            // The literal 1113 is in Data::DataManager::makeBadgeSynthesisResultDataPacket (GameDaemon 0x63eb40).
            GameFragmentKind::BadgeSynthesisResultData => 1113,
        })
    }

    fn client_cmd(&self, kind: GameClientMsgKind) -> Option<u16> {
        Some(match kind {
            GameClientMsgKind::PingReq => 14,
            GameClientMsgKind::GodSay => 48,
            GameClientMsgKind::CreatePartyReq => 153,
            GameClientMsgKind::SendPetitionChatNotifyReq => 393,
            GameClientMsgKind::CheckRoundTripTimeReq => 412,
            GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq => 783,
            GameClientMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaReq => 786,
            GameClientMsgKind::SaveVitalityReq => 795,
            GameClientMsgKind::RestoreVitalityReq => 801,
            GameClientMsgKind::PickGemCardReq => 807,
            GameClientMsgKind::AcquireRenewalQuestReq => 1417,
        })
    }

    fn server_cmd(&self, kind: GameServerMsgKind) -> Option<u16> {
        Some(match kind {
            // The literal 154 is in HandleGame_CreatePartyReq (GameDaemon 0x38c070).
            GameServerMsgKind::CreatePartyFail => 154,
            // The literal 413 is in HandleGame_CheckRoundTripTimeReq (GameDaemon 0x39c8e0).
            GameServerMsgKind::CheckRoundTripTimeOk => 413,
            // The literal 785 is in HandleGame_ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq (0x3bc2e0).
            GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail => 785,
            // The literal 788 is in HandleGame_UpgradeJumpingCharacterStateWithCreationQuotaReq (0x3bc3b0).
            GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail => 788,
            // The literal 1419 is in HandleGame_AcquireRenewalQuestReq (GameDaemon 0x384270).
            GameServerMsgKind::AcquireRenewalQuestFail => 1419,
            // The literal 1426 is in SkillContainer::responseAcquire2 (GameDaemon 0x592fa0).
            GameServerMsgKind::AcquireSkill2Notify => 1426,
            // The literal 105 is in Pc::SendInitializeSeasonContentsRecordFail (GameDaemon 0x60b880).
            GameServerMsgKind::InitializeSeasonContentsInfoFail => 105,
            // The literal 297 is in Pc::AvailableTurnBack (GameDaemon 0x5fa2a0).
            GameServerMsgKind::TurnBackFromPortalFail => 297,
            // The literal 620 is in Pc::ReturnToGameByEnterFail (GameDaemon 0x600e20).
            GameServerMsgKind::LeaveArenaLobbyOk => 620,
            // The literal 963 is in Pc::SendRetrieveGuildRankingInfoFail (GameDaemon 0x5d8390).
            GameServerMsgKind::RetrieveGuildRankingInfoFail => 963,
            // The literal 965 is in Pc::SendRetrieveRankingRewardListOk (GameDaemon 0x5d7f30).
            GameServerMsgKind::RetrieveRankingRewardListOk => 965,
            // The literal 966 is in Pc::SendRetrieveRankingRewardListFail (GameDaemon 0x5d8320).
            GameServerMsgKind::RetrieveRankingRewardListFail => 966,
            // The literal 969 is in Pc::SendTakeRankingRewardFail (GameDaemon 0x5d8490).
            GameServerMsgKind::TakeRankingRewardFail => 969,
            // The literal 1056 is in Pc::SendRetrieveChallengePartyRankingInfoFail (GameDaemon 0x5d8400).
            GameServerMsgKind::RetrieveChallengePartyRankingInfoFail => 1056,
            // The literal 1120 is in BoardGachaRetrieveSeasonInfoWSO::SendFail (GameDaemon 0xd9e0).
            GameServerMsgKind::BoardGachaRetrieveSeasonFail => 1120,
            // The literal 1130 is in BoardGachaSessionCloseWSO::SendFail (GameDaemon 0xde40).
            GameServerMsgKind::BoardGachaSessionCloseFail => 1130,
            // The literal 1132 is in BoardGachaBoardInfoReqWSO::SendFail (GameDaemon 0xdff0).
            GameServerMsgKind::BoardGachaBoardInfoFail => 1132,
            // The literal 1141 is in BoardGachaRetrieveParticipationInfoAllWSO::SendFail (GameDaemon 0xe200).
            GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail => 1141,
            // The literal 1462 is in Pc::SendRegisterCraftFail (GameDaemon 0x5d8500).
            GameServerMsgKind::RegisterCraftFail => 1462,
            // The literal 1465 is in Pc::SendTakeCraftFail (GameDaemon 0x5d8590).
            GameServerMsgKind::TakeCraftFail => 1465,
            // The literal 1468 is in Pc::SendAbortCraftFail (GameDaemon 0x5d8620).
            GameServerMsgKind::AbortCraftFail => 1468,
            // The literal 1471 is in Pc::SendJoinCraftUnionFail (GameDaemon 0x5d86a0).
            GameServerMsgKind::JoinCraftUnionFail => 1471,
            // The literal 1474 is in Pc::SendLeaveCraftUnionFail (GameDaemon 0x5d8730).
            GameServerMsgKind::LeaveCraftUnionFail => 1474,
        })
    }
}

/// The game wire of the 2016 KR client 0.0.167.5864. The ids come from the 167 draft. Each low row passed the
/// delta check (the 381 id of the row minus the 2019 id is the shift of its run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameKr167;

impl GameClientDialect for GameKr167 {
    fn id(&self) -> DialectId {
        DialectId::Kr167
    }

    fn fragment_cmd(&self, kind: GameFragmentKind) -> Option<u16> {
        match kind {
            // ❓ The 167 draft has no row for the 2019 id 1113 (the badge synthesis result table).
            GameFragmentKind::BadgeSynthesisResultData => None,
        }
    }

    fn client_cmd(&self, kind: GameClientMsgKind) -> Option<u16> {
        match kind {
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::PingReq => Some(13),
            // ❓ The 381 and 167 rows give S2C, the 2019 table gives C2S (handler HandleGame_GodSay).
            GameClientMsgKind::GodSay => Some(45),
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::CreatePartyReq => Some(137),
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::SendPetitionChatNotifyReq => Some(387),
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::CheckRoundTripTimeReq => Some(406),
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::SaveVitalityReq => Some(706),
            // ❓ 167 id from draft (conf low)
            GameClientMsgKind::RestoreVitalityReq => Some(712),
            GameClientMsgKind::PickGemCardReq => Some(718),
            GameClientMsgKind::AcquireRenewalQuestReq => Some(1118),
            // The draft has no 167 row for the 381 ids 809 and 812.
            GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq
            | GameClientMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaReq => None,
        }
    }

    fn server_cmd(&self, kind: GameServerMsgKind) -> Option<u16> {
        match kind {
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::CreatePartyFail => Some(138),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::CheckRoundTripTimeOk => Some(407),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail => Some(699),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::AcquireRenewalQuestFail => Some(1120),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::TurnBackFromPortalFail => Some(280),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::LeaveArenaLobbyOk => Some(570),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::RetrieveRankingRewardListFail => Some(882),
            // ❓ 167 id from draft (conf low)
            GameServerMsgKind::TakeRankingRewardFail => Some(885),
            // ❓ In game-commands-167-draft.tsv, row 881 between 880 and 882 is ❓ with empty matched_381_id and
            // empty conf (381 id 999).
            GameServerMsgKind::RetrieveRankingRewardListOk => None,
            // ❓ In game-commands-167-draft.tsv, row 1124 between 1123 and 1126 is ❓ with 3 fields and empty
            // matched_381_id (381 id 1481).
            GameServerMsgKind::AcquireSkill2Notify => None,
            // The draft has no 167 row for the 381 id 814.
            GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail => None,
            // The draft has no 167 row for these 381 ids: 107, 997, 1090, 1154, 1164, 1166, 1175 and 1517 to 1529.
            // The 2016 client has no season contents info fail, guild ranking, challenge party ranking, board
            // gacha or craft fail command (the 167 ids skip these 381 runs).
            GameServerMsgKind::InitializeSeasonContentsInfoFail
            | GameServerMsgKind::RetrieveGuildRankingInfoFail
            | GameServerMsgKind::RetrieveChallengePartyRankingInfoFail
            | GameServerMsgKind::BoardGachaRetrieveSeasonFail
            | GameServerMsgKind::BoardGachaSessionCloseFail
            | GameServerMsgKind::BoardGachaBoardInfoFail
            | GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail
            | GameServerMsgKind::RegisterCraftFail
            | GameServerMsgKind::TakeCraftFail
            | GameServerMsgKind::AbortCraftFail
            | GameServerMsgKind::JoinCraftUnionFail
            | GameServerMsgKind::LeaveCraftUnionFail => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use contract::wire::DecodeErrorKind;

    use super::*;

    const DIALECTS: [DialectId; 2] = [DialectId::R2019, DialectId::Kr167];

    fn client_msg(kind: GameClientMsgKind, cmd: u16) -> GameClientMsg {
        match kind {
            GameClientMsgKind::PingReq => GameClientMsg::PingReq,
            GameClientMsgKind::GodSay => GameClientMsg::GodSay {
                cmd: cmd.cast_signed(),
            },
            GameClientMsgKind::AcquireRenewalQuestReq => GameClientMsg::AcquireRenewalQuestReq,
            GameClientMsgKind::CheckRoundTripTimeReq => GameClientMsg::CheckRoundTripTimeReq {
                data1: -2,
                data2: 0x0102_0304_0506_0708,
            },
            GameClientMsgKind::CreatePartyReq => GameClientMsg::CreatePartyReq,
            GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq => {
                GameClientMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq {
                    label_id: 5,
                    item_instance_id: -6,
                    item_data_id: 7,
                }
            }
            GameClientMsgKind::PickGemCardReq => GameClientMsg::PickGemCardReq,
            GameClientMsgKind::RestoreVitalityReq => GameClientMsg::RestoreVitalityReq,
            GameClientMsgKind::SaveVitalityReq => GameClientMsg::SaveVitalityReq,
            GameClientMsgKind::SendPetitionChatNotifyReq => GameClientMsg::SendPetitionChatNotifyReq,
            GameClientMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaReq => {
                GameClientMsg::UpgradeJumpingCharacterStateWithCreationQuotaReq
            }
        }
    }

    /// The client body of a message in the 2019 format (the test side of `decode_body`).
    fn client_body(msg: &GameClientMsg) -> Vec<u8> {
        let mut b = Vec::new();
        match *msg {
            GameClientMsg::CheckRoundTripTimeReq { data1, data2 } => {
                b.extend_from_slice(&data1.to_le_bytes());
                b.extend_from_slice(&data2.to_le_bytes());
            }
            GameClientMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq {
                label_id,
                item_instance_id,
                item_data_id,
            } => {
                b.extend_from_slice(&label_id.to_le_bytes());
                b.extend_from_slice(&item_instance_id.to_le_bytes());
                b.extend_from_slice(&item_data_id.to_le_bytes());
            }
            _ => {}
        }
        b
    }

    fn server_msg(kind: GameServerMsgKind) -> GameServerMsg {
        match kind {
            GameServerMsgKind::AcquireRenewalQuestFail => {
                GameServerMsg::AcquireRenewalQuestFail { fail_reason: 2 }
            }
            GameServerMsgKind::AcquireSkill2Notify => GameServerMsg::AcquireSkill2Notify {
                skill_id: 0x0102_0304,
                variation_id: 2,
                build_up_level: 5,
                page: 1,
            },
            GameServerMsgKind::CheckRoundTripTimeOk => {
                GameServerMsg::CheckRoundTripTimeOk { data1: 1, data2: -1 }
            }
            GameServerMsgKind::CreatePartyFail => GameServerMsg::CreatePartyFail { fail_reason: 2 },
            GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail => {
                GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
                    fail_reason: 1886,
                    label_id: 3,
                    item_instance_id: 4,
                }
            }
            GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail => {
                GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail { fail_reason: 1893 }
            }
            GameServerMsgKind::InitializeSeasonContentsInfoFail => {
                GameServerMsg::InitializeSeasonContentsInfoFail { fail_reason: 2 }
            }
            GameServerMsgKind::RetrieveGuildRankingInfoFail => {
                GameServerMsg::RetrieveGuildRankingInfoFail { fail_reason: 2 }
            }
            GameServerMsgKind::RetrieveRankingRewardListOk => GameServerMsg::RetrieveRankingRewardListOk {
                items: vec![RankingRewardListItem {
                    season_contents_type: 3,
                    season_contents_schedule_number: 100,
                    season_contents_result_schedule_number: 2,
                    ranking_per_job: 7,
                    last_accumulation_request_time: 1_500_000_000,
                    accumulated_primary_score: 9_999,
                }],
            },
            GameServerMsgKind::RetrieveRankingRewardListFail => {
                GameServerMsg::RetrieveRankingRewardListFail { fail_reason: 2 }
            }
            GameServerMsgKind::TakeRankingRewardFail => {
                GameServerMsg::TakeRankingRewardFail { fail_reason: 2 }
            }
            GameServerMsgKind::RetrieveChallengePartyRankingInfoFail => {
                GameServerMsg::RetrieveChallengePartyRankingInfoFail { fail_reason: 2 }
            }
            GameServerMsgKind::BoardGachaRetrieveSeasonFail => {
                GameServerMsg::BoardGachaRetrieveSeasonFail { fail_reason: 2 }
            }
            GameServerMsgKind::BoardGachaSessionCloseFail => {
                GameServerMsg::BoardGachaSessionCloseFail { fail_reason: 2 }
            }
            GameServerMsgKind::BoardGachaBoardInfoFail => {
                GameServerMsg::BoardGachaBoardInfoFail { fail_reason: 2 }
            }
            GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail => {
                GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail { fail_reason: 2 }
            }
            GameServerMsgKind::TurnBackFromPortalFail => {
                GameServerMsg::TurnBackFromPortalFail { fail_reason: 1186 }
            }
            GameServerMsgKind::LeaveArenaLobbyOk => GameServerMsg::LeaveArenaLobbyOk { value: 3 },
            GameServerMsgKind::RegisterCraftFail => GameServerMsg::RegisterCraftFail {
                fail_reason: 5,
                recipe_id: -7,
            },
            GameServerMsgKind::TakeCraftFail => GameServerMsg::TakeCraftFail {
                fail_reason: 6,
                craft_id: 0x0102_0304_0506_0708,
            },
            GameServerMsgKind::AbortCraftFail => GameServerMsg::AbortCraftFail {
                fail_reason: 3,
                craft_id: u64::MAX,
            },
            GameServerMsgKind::JoinCraftUnionFail => GameServerMsg::JoinCraftUnionFail {
                fail_reason: 7,
                union_type: 14,
            },
            GameServerMsgKind::LeaveCraftUnionFail => GameServerMsg::LeaveCraftUnionFail {
                fail_reason: 8,
                union_type: -1,
            },
        }
    }

    /// The test side of `encode_body`: read a server frame back.
    fn read_server(kind: GameServerMsgKind, body: &[u8]) -> GameServerMsg {
        let mut r = Reader::new(body);
        let msg = match kind {
            GameServerMsgKind::AcquireRenewalQuestFail => GameServerMsg::AcquireRenewalQuestFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::AcquireSkill2Notify => GameServerMsg::AcquireSkill2Notify {
                skill_id: r.i32().unwrap(),
                variation_id: r.i8().unwrap(),
                build_up_level: r.i8().unwrap(),
                page: r.i8().unwrap(),
            },
            GameServerMsgKind::CheckRoundTripTimeOk => GameServerMsg::CheckRoundTripTimeOk {
                data1: r.i64().unwrap(),
                data2: r.i64().unwrap(),
            },
            GameServerMsgKind::CreatePartyFail => GameServerMsg::CreatePartyFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail => {
                GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
                    fail_reason: r.i16().unwrap(),
                    label_id: r.i64().unwrap(),
                    item_instance_id: r.i64().unwrap(),
                }
            }
            GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail => {
                GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail {
                    fail_reason: r.i16().unwrap(),
                }
            }
            GameServerMsgKind::InitializeSeasonContentsInfoFail => {
                GameServerMsg::InitializeSeasonContentsInfoFail {
                    fail_reason: r.i16().unwrap(),
                }
            }
            GameServerMsgKind::RetrieveGuildRankingInfoFail => GameServerMsg::RetrieveGuildRankingInfoFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::RetrieveRankingRewardListOk => {
                let count = usize::from(r.u16().unwrap());
                let items = (0..count)
                    .map(|_| RankingRewardListItem {
                        season_contents_type: r.i8().unwrap(),
                        season_contents_schedule_number: r.i32().unwrap(),
                        season_contents_result_schedule_number: r.i8().unwrap(),
                        ranking_per_job: r.i32().unwrap(),
                        last_accumulation_request_time: r.i64().unwrap(),
                        accumulated_primary_score: r.i64().unwrap(),
                    })
                    .collect();
                GameServerMsg::RetrieveRankingRewardListOk { items }
            }
            GameServerMsgKind::RetrieveRankingRewardListFail => {
                GameServerMsg::RetrieveRankingRewardListFail {
                    fail_reason: r.i16().unwrap(),
                }
            }
            GameServerMsgKind::TakeRankingRewardFail => GameServerMsg::TakeRankingRewardFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::RetrieveChallengePartyRankingInfoFail => {
                GameServerMsg::RetrieveChallengePartyRankingInfoFail {
                    fail_reason: r.i16().unwrap(),
                }
            }
            GameServerMsgKind::BoardGachaRetrieveSeasonFail => GameServerMsg::BoardGachaRetrieveSeasonFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::BoardGachaSessionCloseFail => GameServerMsg::BoardGachaSessionCloseFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::BoardGachaBoardInfoFail => GameServerMsg::BoardGachaBoardInfoFail {
                fail_reason: r.i16().unwrap(),
            },
            GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail => {
                GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail {
                    fail_reason: r.i16().unwrap(),
                }
            }
            GameServerMsgKind::TurnBackFromPortalFail => GameServerMsg::TurnBackFromPortalFail {
                fail_reason: r.i32().unwrap(),
            },
            GameServerMsgKind::LeaveArenaLobbyOk => GameServerMsg::LeaveArenaLobbyOk {
                value: r.i8().unwrap(),
            },
            GameServerMsgKind::RegisterCraftFail => GameServerMsg::RegisterCraftFail {
                fail_reason: r.i16().unwrap(),
                recipe_id: r.i32().unwrap(),
            },
            GameServerMsgKind::TakeCraftFail => GameServerMsg::TakeCraftFail {
                fail_reason: r.i16().unwrap(),
                craft_id: r.u64().unwrap(),
            },
            GameServerMsgKind::AbortCraftFail => GameServerMsg::AbortCraftFail {
                fail_reason: r.i16().unwrap(),
                craft_id: r.u64().unwrap(),
            },
            GameServerMsgKind::JoinCraftUnionFail => GameServerMsg::JoinCraftUnionFail {
                fail_reason: r.i16().unwrap(),
                union_type: r.i8().unwrap(),
            },
            GameServerMsgKind::LeaveCraftUnionFail => GameServerMsg::LeaveCraftUnionFail {
                fail_reason: r.i16().unwrap(),
                union_type: r.i8().unwrap(),
            },
        };
        assert_eq!(r.remaining(), 0);
        msg
    }

    #[test]
    fn client_ids_2019() {
        let d = game_dialect(DialectId::R2019);
        let ids: Vec<_> = GameClientMsgKind::ALL.iter().map(|&k| d.client_cmd(k)).collect();
        let want = [14, 48, 153, 393, 412, 783, 786, 795, 801, 807, 1417].map(Some);
        assert_eq!(ids, want);
        assert_eq!(d.id(), DialectId::R2019);
    }

    #[test]
    fn client_ids_167() {
        let d = game_dialect(DialectId::Kr167);
        let ids: Vec<_> = GameClientMsgKind::ALL.iter().map(|&k| d.client_cmd(k)).collect();
        let want = [
            Some(13),
            Some(45),
            Some(137),
            Some(387),
            Some(406),
            None,
            None,
            Some(706),
            Some(712),
            Some(718),
            Some(1118),
        ];
        assert_eq!(ids, want);
        assert_eq!(d.id(), DialectId::Kr167);
    }

    #[test]
    fn server_ids() {
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);
        let r_ids: Vec<_> = GameServerMsgKind::ALL.iter().map(|&x| r.server_cmd(x)).collect();
        let k_ids: Vec<_> = GameServerMsgKind::ALL.iter().map(|&x| k.server_cmd(x)).collect();
        let r_want = [
            105, 154, 297, 413, 620, 785, 788, 963, 965, 966, 969, 1056, 1120, 1130, 1132, 1141, 1419, 1426,
            1462, 1465, 1468, 1471, 1474,
        ];
        assert_eq!(r_ids, r_want.map(Some));
        let k_want = [
            None,
            Some(138),
            Some(280),
            Some(407),
            Some(570),
            Some(699),
            None,
            None,
            None,
            Some(882),
            Some(885),
            None,
            None,
            None,
            None,
            None,
            Some(1120),
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(k_ids, k_want);
    }

    /// The `Pc` sends of card gd-5: a fixed frame for each message, built by hand from the C++ format.
    /// `None` in the `kr167` column: the 167 draft has no row, so encode gives `NoPath`.
    #[test]
    fn pc_sends_fixed_bytes_in_each_dialect() {
        let cases: [(GameServerMsg, u16, Option<u16>, &[u8]); 16] = [
            (
                GameServerMsg::InitializeSeasonContentsInfoFail { fail_reason: 2 },
                105,
                None,
                &[2, 0],
            ),
            (
                GameServerMsg::TurnBackFromPortalFail { fail_reason: 1186 },
                297,
                Some(280),
                &[0xA2, 0x04, 0, 0],
            ),
            (
                GameServerMsg::LeaveArenaLobbyOk { value: 3 },
                620,
                Some(570),
                &[3],
            ),
            (
                GameServerMsg::RetrieveGuildRankingInfoFail { fail_reason: 9 },
                963,
                None,
                &[9, 0],
            ),
            (
                GameServerMsg::RetrieveRankingRewardListFail { fail_reason: 10 },
                966,
                Some(882),
                &[10, 0],
            ),
            (
                GameServerMsg::TakeRankingRewardFail { fail_reason: 11 },
                969,
                Some(885),
                &[11, 0],
            ),
            (
                GameServerMsg::RetrieveChallengePartyRankingInfoFail { fail_reason: 12 },
                1056,
                None,
                &[12, 0],
            ),
            (
                GameServerMsg::BoardGachaRetrieveSeasonFail { fail_reason: 2 },
                1120,
                None,
                &[2, 0],
            ),
            (
                GameServerMsg::BoardGachaSessionCloseFail { fail_reason: 2 },
                1130,
                None,
                &[2, 0],
            ),
            (
                GameServerMsg::BoardGachaBoardInfoFail { fail_reason: 2 },
                1132,
                None,
                &[2, 0],
            ),
            (
                GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail { fail_reason: 2 },
                1141,
                None,
                &[2, 0],
            ),
            (
                GameServerMsg::RegisterCraftFail {
                    fail_reason: 4,
                    recipe_id: 0x0102_0304,
                },
                1462,
                None,
                &[4, 0, 4, 3, 2, 1],
            ),
            (
                GameServerMsg::TakeCraftFail {
                    fail_reason: 5,
                    craft_id: 0x0102_0304_0506_0708,
                },
                1465,
                None,
                &[5, 0, 8, 7, 6, 5, 4, 3, 2, 1],
            ),
            (
                GameServerMsg::AbortCraftFail {
                    fail_reason: 3,
                    craft_id: 1,
                },
                1468,
                None,
                &[3, 0, 1, 0, 0, 0, 0, 0, 0, 0],
            ),
            (
                GameServerMsg::JoinCraftUnionFail {
                    fail_reason: 6,
                    union_type: 2,
                },
                1471,
                None,
                &[6, 0, 2],
            ),
            (
                GameServerMsg::LeaveCraftUnionFail {
                    fail_reason: -1,
                    union_type: -2,
                },
                1474,
                None,
                &[0xFF, 0xFF, 0xFE],
            ),
        ];
        let frame = |cmd: u16, body: &[u8]| {
            let mut f = u16::try_from(body.len() + 2).unwrap().to_le_bytes().to_vec();
            f.extend_from_slice(&cmd.to_le_bytes());
            f.extend_from_slice(body);
            f
        };
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);
        for (msg, r_cmd, k_cmd, body) in cases {
            let mut list = Vec::new();
            r.encode(&msg, &mut list).unwrap();
            assert_eq!(list, frame(r_cmd, body), "r2019 {msg:?}");
            let mut list = Vec::new();
            match k_cmd {
                Some(cmd) => {
                    k.encode(&msg, &mut list).unwrap();
                    assert_eq!(list, frame(cmd, body), "kr167 {msg:?}");
                }
                None => {
                    assert_eq!(
                        k.encode(&msg, &mut list),
                        Err(GameEncodeError::NoPath(msg.kind())),
                        "kr167 {msg:?}"
                    );
                    assert!(list.is_empty());
                }
            }
        }
    }

    #[test]
    fn each_client_msg_decodes_in_each_dialect() {
        for id in DIALECTS {
            let d = game_dialect(id);
            for kind in GameClientMsgKind::ALL {
                let Some(cmd) = d.client_cmd(kind) else { continue };
                let want = client_msg(kind, cmd);
                let body = client_body(&want);
                assert_eq!(d.decode(Frame { cmd, body: &body }), Ok(want), "{id:?} {kind:?}");
            }
        }
    }

    #[test]
    fn short_body_is_a_decode_error() {
        for id in DIALECTS {
            let d = game_dialect(id);
            let cmd = d.client_cmd(GameClientMsgKind::CheckRoundTripTimeReq).unwrap();
            let e = d.decode(Frame { cmd, body: &[0; 15] }).unwrap_err();
            assert_eq!(e.kind, GameClientMsgKind::CheckRoundTripTimeReq);
            assert_eq!(e.error.kind, DecodeErrorKind::Truncated);
            assert!(e.to_string().contains("CheckRoundTripTimeReq"));
        }
        let d = game_dialect(DialectId::R2019);
        let e = d
            .decode(Frame {
                cmd: 783,
                body: &[0; 19],
            })
            .unwrap_err();
        assert_eq!(
            e.kind,
            GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq
        );
    }

    #[test]
    fn each_server_msg_encodes_in_each_dialect() {
        for id in DIALECTS {
            let d = game_dialect(id);
            for kind in GameServerMsgKind::ALL {
                let msg = server_msg(kind);
                let mut list = Vec::new();
                match d.server_cmd(kind) {
                    Some(cmd) => {
                        d.encode(&msg, &mut list).unwrap();
                        let len = usize::from(u16::from_le_bytes([list[0], list[1]]));
                        assert_eq!(len, list.len() - 2);
                        assert_eq!(u16::from_le_bytes([list[2], list[3]]), cmd);
                        assert_eq!(read_server(kind, &list[4..]), msg, "{id:?} {kind:?}");
                    }
                    None => {
                        assert_eq!(d.encode(&msg, &mut list), Err(GameEncodeError::NoPath(kind)));
                        assert!(list.is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn unknown_command() {
        for id in DIALECTS {
            let d = game_dialect(id);
            assert_eq!(
                d.decode(Frame { cmd: 9999, body: &[] }),
                Ok(GameClientMsg::Unknown { cmd: 9999 })
            );
        }
    }

    /// The commands with no 167 row have no `kr167` path. The 2019 id is unknown in `kr167` or means another
    /// command there.
    #[test]
    fn no_167_path() {
        let k = game_dialect(DialectId::Kr167);
        for kind in [
            GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq,
            GameClientMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaReq,
        ] {
            assert_eq!(k.client_cmd(kind), None);
            let cmd = game_dialect(DialectId::R2019).client_cmd(kind).unwrap();
            let got = k.decode(Frame { cmd, body: &[0; 20] }).unwrap();
            assert!(!matches!(
                got,
                GameClientMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq { .. }
                    | GameClientMsg::UpgradeJumpingCharacterStateWithCreationQuotaReq
            ));
        }
        let msg = server_msg(GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail);
        let e = k.encode(&msg, &mut Vec::new()).unwrap_err();
        assert!(e.to_string().contains("no command"));
    }

    /// The `Pc` sends of card gd-5 with no 167 row have no `kr167` path. The `r2019` dialect encodes each one.
    #[test]
    fn pc_sends_with_no_167_path() {
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);
        for kind in [
            GameServerMsgKind::InitializeSeasonContentsInfoFail,
            GameServerMsgKind::RetrieveGuildRankingInfoFail,
            GameServerMsgKind::RetrieveRankingRewardListOk,
            GameServerMsgKind::RetrieveChallengePartyRankingInfoFail,
            GameServerMsgKind::BoardGachaRetrieveSeasonFail,
            GameServerMsgKind::BoardGachaSessionCloseFail,
            GameServerMsgKind::BoardGachaBoardInfoFail,
            GameServerMsgKind::BoardGachaRetrieveParticipationInfoAllFail,
            GameServerMsgKind::AcquireSkill2Notify,
            GameServerMsgKind::RegisterCraftFail,
            GameServerMsgKind::TakeCraftFail,
            GameServerMsgKind::AbortCraftFail,
            GameServerMsgKind::JoinCraftUnionFail,
            GameServerMsgKind::LeaveCraftUnionFail,
        ] {
            let msg = server_msg(kind);
            assert_eq!(k.server_cmd(kind), None, "{kind:?}");
            let mut list = Vec::new();
            assert_eq!(
                k.encode(&msg, &mut list),
                Err(GameEncodeError::NoPath(kind)),
                "{kind:?}"
            );
            assert!(list.is_empty());
            assert_eq!(r.encode(&msg, &mut list), Ok(()), "{kind:?}");
        }
    }

    #[test]
    fn ids_are_unique_in_each_dialect() {
        for id in DIALECTS {
            let d = game_dialect(id);
            let mut ids: Vec<u16> = GameClientMsgKind::ALL
                .iter()
                .filter_map(|&k| d.client_cmd(k))
                .collect();
            let n = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), n, "{id:?}");
            let mut ids: Vec<u16> = GameServerMsgKind::ALL
                .iter()
                .filter_map(|&k| d.server_cmd(k))
                .collect();
            let n = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), n, "{id:?} server");
        }
    }

    /// The fragment packet of card gd-9: 2019 has the id, 167 has no path.
    #[test]
    fn fragment_commands_in_each_dialect() {
        let kind = GameFragmentKind::BadgeSynthesisResultData;
        assert_eq!(game_dialect(DialectId::R2019).fragment_command(kind), Ok(1113));
        assert_eq!(
            game_dialect(DialectId::Kr167).fragment_command(kind),
            Err(GameEncodeError::NoFragmentPath(kind))
        );
    }

    /// Fixed byte vectors and frame capacity check for the card gd-12 server messages.
    #[test]
    fn gd12_sends_fixed_bytes_and_max_body() {
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);

        let acquire = GameServerMsg::AcquireSkill2Notify {
            skill_id: 0x0102_0304,
            variation_id: -2,
            build_up_level: 7,
            page: 3,
        };
        let mut list = Vec::new();
        r.encode(&acquire, &mut list).unwrap();
        // [len 9: u16][cmd 1426 (0x0592): u16][skill_id: i32][variation_id: i8][build_up_level: i8][page: i8]
        assert_eq!(list, [9, 0, 0x92, 0x05, 4, 3, 2, 1, 0xFE, 7, 3]);
        assert_eq!(
            k.encode(&acquire, &mut Vec::new()),
            Err(GameEncodeError::NoPath(GameServerMsgKind::AcquireSkill2Notify))
        );

        let item = RankingRewardListItem {
            season_contents_type: 2,
            season_contents_schedule_number: 0x0102_0304,
            season_contents_result_schedule_number: 5,
            ranking_per_job: -1,
            last_accumulation_request_time: 0x1112_1314_1516_1718,
            accumulated_primary_score: 0x2122_2324_2526_2728,
        };
        let ok = GameServerMsg::RetrieveRankingRewardListOk { items: vec![item] };
        let mut list = Vec::new();
        r.encode(&ok, &mut list).unwrap();
        // [len 30: u16][cmd 965 (0x03C5): u16][count 1: u16][item: 26 bytes]
        assert_eq!(
            list,
            [
                30, 0, 0xC5, 0x03, 1, 0, 2, 4, 3, 2, 1, 5, 0xFF, 0xFF, 0xFF, 0xFF, 0x18, 0x17, 0x16, 0x15,
                0x14, 0x13, 0x12, 0x11, 0x28, 0x27, 0x26, 0x25, 0x24, 0x23, 0x22, 0x21,
            ]
        );
        assert_eq!(
            k.encode(&ok, &mut Vec::new()),
            Err(GameEncodeError::NoPath(
                GameServerMsgKind::RetrieveRankingRewardListOk
            ))
        );

        // 153 items fit in MAX_BODY (2 + 153 * 26 = 3980 <= 3996); 154 items overflow (4006 > 3996).
        let fits = GameServerMsg::RetrieveRankingRewardListOk {
            items: vec![item; 153],
        };
        assert_eq!(r.encode(&fits, &mut Vec::new()), Ok(()));
        let too_big = GameServerMsg::RetrieveRankingRewardListOk {
            items: vec![item; 154],
        };
        let mut keep = vec![0xAA];
        assert_eq!(
            r.encode(&too_big, &mut keep),
            Err(GameEncodeError::Wire(EncodeError::Overflow))
        );
        assert_eq!(keep, [0xAA]);
    }
}
