//! `BoardGacha.cpp`: the `SendFail` slots of the board gacha world server objects.
//!
//! All four ignore the reason argument and send the constant 2. `None` is a null pc. The messages go through the
//! game dialect seam (`proto::game_client`). The `kr167` dialect has no path for them (no 167 row).

use proto::game_client::GameServerMsg;

use crate::game_packet_handler::GameClientSink;

/// LIFT: the constant fail reason of the four `SendFail` bodies.
// ❓ failReason is not used. The original sends the constant 2. The PDB enumerator name is not looked up.
const BOARD_GACHA_FAIL_REASON: i16 = 2;

/// PDB: `BoardGachaRetrieveSeasonInfoWSO::SendFail` (GameDaemon 0xd9e0).
pub fn board_gacha_retrieve_season_info_wso_send_fail(pc: Option<&mut dyn GameClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(GameServerMsg::BoardGachaRetrieveSeasonFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaSessionCloseWSO::SendFail` (GameDaemon 0xde40).
pub fn board_gacha_session_close_wso_send_fail(pc: Option<&mut dyn GameClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(GameServerMsg::BoardGachaSessionCloseFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaBoardInfoReqWSO::SendFail` (GameDaemon 0xdff0).
pub fn board_gacha_board_info_req_wso_send_fail(pc: Option<&mut dyn GameClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(GameServerMsg::BoardGachaBoardInfoFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaRetrieveParticipationInfoAllWSO::SendFail` (GameDaemon 0xe200).
pub fn board_gacha_retrieve_participation_info_all_wso_send_fail(
    pc: Option<&mut dyn GameClientSink>,
    fail_reason: i16,
) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sink(Vec<GameServerMsg>);

    impl GameClientSink for Sink {
        fn send(&mut self, msg: GameServerMsg) {
            self.0.push(msg);
        }
    }

    type SendFail = fn(Option<&mut dyn GameClientSink>, i16);

    #[test]
    fn send_fail_sends_constant_or_nothing() {
        let cases: [(SendFail, GameServerMsg); 4] = [
            (
                board_gacha_retrieve_season_info_wso_send_fail,
                GameServerMsg::BoardGachaRetrieveSeasonFail { fail_reason: 2 },
            ),
            (
                board_gacha_session_close_wso_send_fail,
                GameServerMsg::BoardGachaSessionCloseFail { fail_reason: 2 },
            ),
            (
                board_gacha_board_info_req_wso_send_fail,
                GameServerMsg::BoardGachaBoardInfoFail { fail_reason: 2 },
            ),
            (
                board_gacha_retrieve_participation_info_all_wso_send_fail,
                GameServerMsg::BoardGachaRetrieveParticipationInfoAllFail { fail_reason: 2 },
            ),
        ];
        for (f, want) in cases {
            let mut sink = Sink::default();
            f(Some(&mut sink), 9);
            assert_eq!(sink.0, [want]);
            f(None, 9);
        }
    }

    /// The `r2019` dialect encodes the four fails. The `kr167` dialect has no path (the 167 draft has no board
    /// gacha row).
    #[test]
    fn send_fail_has_no_167_path() {
        use proto::client::DialectId;
        use proto::game_client::{GameEncodeError, game_dialect};

        let fails: [SendFail; 4] = [
            board_gacha_retrieve_season_info_wso_send_fail,
            board_gacha_session_close_wso_send_fail,
            board_gacha_board_info_req_wso_send_fail,
            board_gacha_retrieve_participation_info_all_wso_send_fail,
        ];
        let mut sink = Sink::default();
        for f in fails {
            f(Some(&mut sink), 9);
        }
        let r = game_dialect(DialectId::R2019);
        let k = game_dialect(DialectId::Kr167);
        for msg in &sink.0 {
            assert_eq!(r.encode(msg, &mut Vec::new()), Ok(()));
            assert_eq!(
                k.encode(msg, &mut Vec::new()),
                Err(GameEncodeError::NoPath(msg.kind()))
            );
        }
        assert_eq!(sink.0.len(), 4);
    }
}
