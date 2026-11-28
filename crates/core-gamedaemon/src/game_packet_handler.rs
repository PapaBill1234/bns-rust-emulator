//! `GamePacketHandler.cpp` (lift files `gamepackethandler_1.cpp` to `gamepackethandler_4.cpp`): the 11 client
//! handlers of card gd-4.
//!
//! The handlers name no wire id. They get a [`GameClientMsg`] from a `proto::game_client` dialect and send a
//! [`GameServerMsg`] to a [`GameClientSink`]. Plan: `docs/plan/game-wire-167-vs-2019.md`.
//!
//! | Handler | Reads | Sends |
//! | --- | --- | --- |
//! | `HandleGame_PingReq` | nothing | nothing |
//! | `HandleGame_GodSay` | the command id | nothing |
//! | `HandleGame_AcquireRenewalQuestReq` | nothing | `AcquireRenewalQuestFail` |
//! | `HandleGame_CheckRoundTripTimeReq` | `data1`, `data2` | `CheckRoundTripTimeOk` |
//! | `HandleGame_CreatePartyReq` | nothing | `CreatePartyFail` |
//! | `HandleGame_ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq` | the param | the fail |
//! | `HandleGame_PickGemCardReq` | nothing | nothing |
//! | `HandleGame_RestoreVitalityReq` | nothing | nothing |
//! | `HandleGame_SaveVitalityReq` | nothing | nothing |
//! | `HandleGame_SendPetitionChatNotifyReq` | nothing | nothing |
//! | `HandleGame_UpgradeJumpingCharacterStateWithCreationQuotaReq` | nothing | the fail |
//!
//! `ClientSessionHandler::OnConnect` is in [`crate::session_handler`]. It reads and sends no command.

use proto::game_client::{GameClientMsg, GameClientMsgKind, GameDecodeError, GameServerMsg};

use crate::pc_state::PcIds;

/// PDB: `GameFailReason::GAME_FAIL_INTERNAL` (the value 2).
pub const GAME_FAIL_INTERNAL: i16 = 2;

/// LIFT: the fail reason in `HandleGame_ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq` (0x3bc2e0).
// ❓ The PDB has no enum value 1886. The name is not known.
pub const EXTEND_JUMPING_QUOTA_FAIL_REASON: i16 = 1886;

/// LIFT: the fail reason in `HandleGame_UpgradeJumpingCharacterStateWithCreationQuotaReq` (0x3bc3b0).
// ❓ The PDB has no enum value 1893. The name is not known.
pub const UPGRADE_JUMPING_STATE_FAIL_REASON: i16 = 1893;

/// The client link of one pc for the game seam messages. PDB: `Pc::Send` (the format form).
pub trait GameClientSink {
    /// Sends one message to the client of the pc.
    fn send(&mut self, msg: GameServerMsg);
}

/// PDB: `HandleGame_PingReq` (GameDaemon 0x36df20). It logs the session id.
pub fn handle_game_ping_req(session_id: u64) -> bool {
    tracing::debug!("HandleGame_PingReq: ping received, session:0x{:x}", session_id);
    true
}

/// PDB: `HandleGame_GodSay` (GameDaemon 0x36feb0).
///
/// `cmd` is the command id that the decode read. `None` is a decompose fail: the handler gives false.
pub fn handle_game_god_say(pc: PcIds, cmd: Option<i16>) -> bool {
    let Some(cmd) = cmd else {
        tracing::error!("[pc], god say req; packet decompose fail");
        return false;
    };
    tracing::debug!("pcId:{:#x}, GodSay({})", pc.id, cmd);
    true
}

/// PDB: `HandleGame_AcquireRenewalQuestReq` (GameDaemon 0x384270). The command is off: it sends the internal
/// fail.
pub fn handle_game_acquire_renewal_quest_req(pc: PcIds, out: &mut dyn GameClientSink) -> bool {
    out.send(GameServerMsg::AcquireRenewalQuestFail {
        fail_reason: GAME_FAIL_INTERNAL,
    });
    tracing::error!(
        "[game packet], HandleGame_AcquireRenewalQuestReq failed; disabled, pc:0x{:x}",
        pc.id
    );
    true
}

/// PDB: `HandleGame_CheckRoundTripTimeReq` (GameDaemon 0x39c8e0).
///
/// The server sends the two values back. `None` is a decompose fail: the handler logs and sends nothing.
pub fn handle_game_check_round_trip_time_req(
    pc: PcIds,
    req: Option<(i64, i64)>,
    out: &mut dyn GameClientSink,
) -> bool {
    let Some((data1, data2)) = req else {
        tracing::error!(
            "[game packet], HandleGame_CheckRoundTripTimeReq; decompose failed, pcid:0x{:x}",
            pc.id
        );
        return true;
    };
    out.send(GameServerMsg::CheckRoundTripTimeOk { data1, data2 });
    true
}

/// PDB: `HandleGame_CreatePartyReq` (GameDaemon 0x38c070). The command is off: it sends the internal fail.
pub fn handle_game_create_party_req(pc: PcIds, out: &mut dyn GameClientSink) -> bool {
    tracing::error!(
        "[party], create party, not available, pcid:0x{:x}, pcDbId:{:#x}",
        pc.id,
        pc.pc_db_id
    );
    out.send(GameServerMsg::CreatePartyFail {
        fail_reason: GAME_FAIL_INTERNAL,
    });
    true
}

/// PDB: `ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam {
    /// PDB: `labelId`.
    pub label_id: i64,
    /// PDB: `itemInstanceId`.
    pub item_instance_id: i64,
    /// PDB: `itemDataId`.
    pub item_data_id: i32,
}

/// PDB: `HandleGame_ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq` (GameDaemon 0x3bc2e0).
///
/// The command is off. The fail carries the label id and the item instance id back. `None` is a decompose fail.
// BUG: the C++ does not check the decompose result. On a fail it sends the stack values of the param. The port
// sends 0 for each field that it cannot read.
pub fn handle_game_extend_jumping_character_creation_quota_with_warehouse_item_req(
    pc: PcIds,
    req: Option<ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam>,
    out: &mut dyn GameClientSink,
) -> bool {
    let param = req.unwrap_or_default();
    tracing::error!(
        "HandleGame_ExtendJumpingCharacterCreationQuotaReq; not available, pcid:0x{:x}, pcDbId:{:#x}",
        pc.id,
        pc.pc_db_id
    );
    out.send(
        GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
            fail_reason: EXTEND_JUMPING_QUOTA_FAIL_REASON,
            label_id: param.label_id,
            item_instance_id: param.item_instance_id,
        },
    );
    true
}

/// PDB: `HandleGame_PickGemCardReq` (GameDaemon 0x3be660). The command is off: it logs and reads nothing.
pub fn handle_game_pick_gem_card_req(pc: PcIds) -> bool {
    tracing::error!("HandleGame_PickGemCardReq failed; pc:0x{:x}", pc.id);
    true
}

/// PDB: `HandleGame_RestoreVitalityReq` (GameDaemon 0x3bcd00). A deprecated packet.
pub fn handle_game_restore_vitality_req(pc: PcIds) -> bool {
    tracing::error!("[vitality], deprecated packet, Pc:0x{:x}", pc.id);
    true
}

/// PDB: `HandleGame_SaveVitalityReq` (GameDaemon 0x3bc9f0). A deprecated packet.
pub fn handle_game_save_vitality_req(pc: PcIds) -> bool {
    tracing::error!("[vitality], deprecated packet, Pc:0x{:x}", pc.id);
    true
}

/// PDB: `HandleGame_SendPetitionChatNotifyReq` (GameDaemon 0x39b970). Not supported.
// PARITY: the C++ log names `HandleGame_FeedbackPetitionReq`. The port keeps the text.
pub fn handle_game_send_petition_chat_notify_req() -> bool {
    tracing::debug!("[petition], HandleGame_FeedbackPetitionReq not supported");
    true
}

/// PDB: `HandleGame_UpgradeJumpingCharacterStateWithCreationQuotaReq` (GameDaemon 0x3bc3b0). The command is off:
/// it sends the fail.
pub fn handle_game_upgrade_jumping_character_state_with_creation_quota_req(
    pc: PcIds,
    out: &mut dyn GameClientSink,
) -> bool {
    tracing::error!(
        "HandleGame_UpgradeJumpingCharacterStateWithCreationQuotaReq: not available, pcid:0x{:x}, pcDbId:{:#x}",
        pc.id,
        pc.pc_db_id
    );
    out.send(GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail {
        fail_reason: UPGRADE_JUMPING_STATE_FAIL_REASON,
    });
    true
}

/// LIFT: the dispatch of the decoded seam messages to their handlers (the C++ handler table, `GamePacketHandler`).
///
/// A decode error goes to the decompose-fail path of its handler. The result is the handler result. `None`: the
/// message is not in the seam ([`GameClientMsg::Unknown`]).
pub fn dispatch_game_client_msg(
    session_id: u64,
    pc: PcIds,
    msg: Result<GameClientMsg, GameDecodeError>,
    out: &mut dyn GameClientSink,
) -> Option<bool> {
    let msg = match msg {
        Ok(m) => m,
        Err(e) => {
            return Some(match e.kind {
                GameClientMsgKind::CheckRoundTripTimeReq => {
                    handle_game_check_round_trip_time_req(pc, None, out)
                }
                GameClientMsgKind::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq => {
                    handle_game_extend_jumping_character_creation_quota_with_warehouse_item_req(pc, None, out)
                }
                GameClientMsgKind::GodSay => handle_game_god_say(pc, None),
                // The other handlers read no field, so their decode does not fail.
                _ => true,
            });
        }
    };
    Some(match msg {
        GameClientMsg::PingReq => handle_game_ping_req(session_id),
        GameClientMsg::GodSay { cmd } => handle_game_god_say(pc, Some(cmd)),
        GameClientMsg::AcquireRenewalQuestReq => handle_game_acquire_renewal_quest_req(pc, out),
        GameClientMsg::CheckRoundTripTimeReq { data1, data2 } => {
            handle_game_check_round_trip_time_req(pc, Some((data1, data2)), out)
        }
        GameClientMsg::CreatePartyReq => handle_game_create_party_req(pc, out),
        GameClientMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq {
            label_id,
            item_instance_id,
            item_data_id,
        } => handle_game_extend_jumping_character_creation_quota_with_warehouse_item_req(
            pc,
            Some(ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam {
                label_id,
                item_instance_id,
                item_data_id,
            }),
            out,
        ),
        GameClientMsg::PickGemCardReq => handle_game_pick_gem_card_req(pc),
        GameClientMsg::RestoreVitalityReq => handle_game_restore_vitality_req(pc),
        GameClientMsg::SaveVitalityReq => handle_game_save_vitality_req(pc),
        GameClientMsg::SendPetitionChatNotifyReq => handle_game_send_petition_chat_notify_req(),
        GameClientMsg::UpgradeJumpingCharacterStateWithCreationQuotaReq => {
            handle_game_upgrade_jumping_character_state_with_creation_quota_req(pc, out)
        }
        GameClientMsg::Unknown { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use contract::Frame;
    use proto::client::DialectId;
    use proto::game_client::{GameServerMsgKind, game_dialect};

    use super::*;

    #[derive(Default)]
    struct Out(Vec<GameServerMsg>);

    impl GameClientSink for Out {
        fn send(&mut self, msg: GameServerMsg) {
            self.0.push(msg);
        }
    }

    const PC: PcIds = PcIds {
        id: 0x10,
        pc_db_id: 0x20,
    };

    #[test]
    fn ping_req() {
        assert!(handle_game_ping_req(7));
    }

    #[test]
    fn god_say_branches() {
        assert!(!handle_game_god_say(PC, None));
        assert!(handle_game_god_say(PC, Some(48)));
    }

    #[test]
    fn acquire_renewal_quest_sends_internal_fail() {
        let mut out = Out::default();
        assert!(handle_game_acquire_renewal_quest_req(PC, &mut out));
        assert_eq!(out.0, [GameServerMsg::AcquireRenewalQuestFail { fail_reason: 2 }]);
    }

    #[test]
    fn check_round_trip_time_branches() {
        let mut out = Out::default();
        assert!(handle_game_check_round_trip_time_req(PC, None, &mut out));
        assert!(out.0.is_empty());
        assert!(handle_game_check_round_trip_time_req(PC, Some((1, -2)), &mut out));
        assert_eq!(
            out.0,
            [GameServerMsg::CheckRoundTripTimeOk { data1: 1, data2: -2 }]
        );
    }

    #[test]
    fn create_party_sends_internal_fail() {
        let mut out = Out::default();
        assert!(handle_game_create_party_req(PC, &mut out));
        assert_eq!(out.0, [GameServerMsg::CreatePartyFail { fail_reason: 2 }]);
    }

    #[test]
    fn extend_jumping_branches() {
        let mut out = Out::default();
        let p = ExtendJumpingCharacteCreationQuotaWithWarehouseItemReqParam {
            label_id: 3,
            item_instance_id: 4,
            item_data_id: 5,
        };
        assert!(
            handle_game_extend_jumping_character_creation_quota_with_warehouse_item_req(
                PC,
                Some(p),
                &mut out
            )
        );
        assert!(
            handle_game_extend_jumping_character_creation_quota_with_warehouse_item_req(PC, None, &mut out)
        );
        assert_eq!(
            out.0,
            [
                GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
                    fail_reason: 1886,
                    label_id: 3,
                    item_instance_id: 4
                },
                GameServerMsg::ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail {
                    fail_reason: 1886,
                    label_id: 0,
                    item_instance_id: 0
                },
            ]
        );
    }

    #[test]
    fn log_only_handlers() {
        assert!(handle_game_pick_gem_card_req(PC));
        assert!(handle_game_restore_vitality_req(PC));
        assert!(handle_game_save_vitality_req(PC));
        assert!(handle_game_send_petition_chat_notify_req());
    }

    #[test]
    fn upgrade_jumping_sends_fail() {
        let mut out = Out::default();
        assert!(handle_game_upgrade_jumping_character_state_with_creation_quota_req(PC, &mut out));
        assert_eq!(
            out.0,
            [GameServerMsg::UpgradeJumpingCharacterStateWithCreationQuotaFail { fail_reason: 1893 }]
        );
    }

    /// Each seam command goes through each dialect: decode, dispatch and encode of the reply.
    #[test]
    fn dispatch_through_each_dialect() {
        for id in [DialectId::R2019, DialectId::Kr167] {
            let d = game_dialect(id);
            for kind in GameClientMsgKind::ALL {
                let Some(cmd) = d.client_cmd(kind) else { continue };
                let mut out = Out::default();
                let got = dispatch_game_client_msg(1, PC, d.decode(Frame { cmd, body: &[0; 20] }), &mut out);
                assert_eq!(got, Some(true), "{id:?} {kind:?}");
                for msg in &out.0 {
                    let mut list = Vec::new();
                    let res = d.encode(msg, &mut list);
                    assert_eq!(res.is_ok(), d.server_cmd(msg.kind()).is_some(), "{id:?} {kind:?}");
                }
            }
            let mut out = Out::default();
            assert_eq!(
                dispatch_game_client_msg(1, PC, d.decode(Frame { cmd: 9999, body: &[] }), &mut out),
                None
            );
        }
    }

    #[test]
    fn dispatch_decode_errors() {
        let d = game_dialect(DialectId::R2019);
        let mut out = Out::default();
        let e = d.decode(Frame {
            cmd: 412,
            body: &[0; 4],
        });
        assert_eq!(dispatch_game_client_msg(1, PC, e, &mut out), Some(true));
        assert!(out.0.is_empty());
        let e = d.decode(Frame {
            cmd: 783,
            body: &[0; 4],
        });
        assert_eq!(dispatch_game_client_msg(1, PC, e, &mut out), Some(true));
        assert_eq!(out.0.len(), 1);
        let god_say = Err(GameDecodeError {
            kind: GameClientMsgKind::GodSay,
            error: contract::DecodeError {
                kind: contract::wire::DecodeErrorKind::Truncated,
                at: 0,
            },
        });
        assert_eq!(dispatch_game_client_msg(1, PC, god_say, &mut out), Some(false));
        let ping = Err(GameDecodeError {
            kind: GameClientMsgKind::PingReq,
            error: contract::DecodeError {
                kind: contract::wire::DecodeErrorKind::Truncated,
                at: 0,
            },
        });
        assert_eq!(dispatch_game_client_msg(1, PC, ping, &mut out), Some(true));
    }

    /// The upgrade fail has no `kr167` path: the reply cannot be encoded.
    #[test]
    fn upgrade_fail_has_no_167_path() {
        let mut out = Out::default();
        handle_game_upgrade_jumping_character_state_with_creation_quota_req(PC, &mut out);
        let k = game_dialect(DialectId::Kr167);
        assert_eq!(
            k.encode(&out.0[0], &mut Vec::new()),
            Err(proto::game_client::GameEncodeError::NoPath(
                GameServerMsgKind::UpgradeJumpingCharacterStateWithCreationQuotaFail
            ))
        );
    }
}
