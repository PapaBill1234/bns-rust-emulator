//! The game client edge: the version-neutral game messages of card gd-4 and the two dialects that read and write
//! them.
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

/// A game packet to the client, in neutral form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameServerMsg {
    /// PDB: `Game_AcquireRenewalQuestFailCmd`. Format `"hE"`.
    AcquireRenewalQuestFail {
        /// The fail reason.
        fail_reason: i16,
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
}

/// The kind of a [`GameServerMsg`], with no fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)] // Each kind has the name of its message.
pub enum GameServerMsgKind {
    AcquireRenewalQuestFail,
    CheckRoundTripTimeOk,
    CreatePartyFail,
    ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail,
    UpgradeJumpingCharacterStateWithCreationQuotaFail,
}

impl GameServerMsgKind {
    /// All kinds, in the order of the plan table.
    pub const ALL: [Self; 5] = [
        Self::CreatePartyFail,
        Self::CheckRoundTripTimeOk,
        Self::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail,
        Self::UpgradeJumpingCharacterStateWithCreationQuotaFail,
        Self::AcquireRenewalQuestFail,
    ];
}

impl GameServerMsg {
    /// The kind of the message.
    #[must_use]
    pub const fn kind(&self) -> GameServerMsgKind {
        match self {
            Self::AcquireRenewalQuestFail { .. } => GameServerMsgKind::AcquireRenewalQuestFail,
            Self::CheckRoundTripTimeOk { .. } => GameServerMsgKind::CheckRoundTripTimeOk,
            Self::CreatePartyFail { .. } => GameServerMsgKind::CreatePartyFail,
            Self::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail { .. } => {
                GameServerMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail
            }
            Self::UpgradeJumpingCharacterStateWithCreationQuotaFail { .. } => {
                GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail
            }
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
}

impl fmt::Display for GameEncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(e) => e.fmt(f),
            Self::NoPath(k) => write!(f, "{k:?}: no command in this client build"),
        }
    }
}

impl core::error::Error for GameEncodeError {}

impl From<EncodeError> for GameEncodeError {
    fn from(e: EncodeError) -> Self {
        Self::Wire(e)
    }
}

/// The game wire of one client build.
pub trait GameClientDialect: Send + Sync + fmt::Debug {
    /// The id of the dialect.
    fn id(&self) -> DialectId;

    /// The command id of a client message. `None`: the client build has no such command.
    fn client_cmd(&self, kind: GameClientMsgKind) -> Option<u16>;

    /// The command id of a server message. `None`: the client build has no such command.
    fn server_cmd(&self, kind: GameServerMsgKind) -> Option<u16>;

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
    match *msg {
        GameServerMsg::AcquireRenewalQuestFail { fail_reason }
        | GameServerMsg::CreatePartyFail { fail_reason }
        | GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail { fail_reason } => {
            w.i16(fail_reason)?;
        }
        GameServerMsg::CheckRoundTripTimeOk { data1, data2 } => {
            w.i64(data1)?.i64(data2)?;
        }
        GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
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
            // The draft has no 167 row for the 381 id 814.
            GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail => None,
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
        }
    }

    /// The test side of `encode_body`: read a server frame back.
    fn read_server(kind: GameServerMsgKind, body: &[u8]) -> GameServerMsg {
        let mut r = Reader::new(body);
        let msg = match kind {
            GameServerMsgKind::AcquireRenewalQuestFail => GameServerMsg::AcquireRenewalQuestFail {
                fail_reason: r.i16().unwrap(),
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
        assert_eq!(r_ids, [154, 413, 785, 788, 1419].map(Some));
        assert_eq!(k_ids, [Some(138), Some(407), Some(699), None, Some(1120)]);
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
        }
    }
}
