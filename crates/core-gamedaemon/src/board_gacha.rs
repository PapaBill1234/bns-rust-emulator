//! `BoardGacha.cpp`: the `SendFail` slots of the board gacha world server objects.
//!
//! All four ignore the reason argument and send the constant 2. `None` is a null pc.

use crate::pc_state::{PcClientMsg, PcClientSink};

/// LIFT: the constant fail reason of the four `SendFail` bodies.
// ❓ failReason is not used. The original sends the constant 2. The PDB enumerator name is not looked up.
const BOARD_GACHA_FAIL_REASON: i16 = 2;

/// PDB: `BoardGachaRetrieveSeasonInfoWSO::SendFail` (GameDaemon 0xd9e0).
pub fn board_gacha_retrieve_season_info_wso_send_fail(pc: Option<&mut dyn PcClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(PcClientMsg::BoardGachaRetrieveSeasonInfoFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaSessionCloseWSO::SendFail` (GameDaemon 0xde40).
pub fn board_gacha_session_close_wso_send_fail(pc: Option<&mut dyn PcClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(PcClientMsg::BoardGachaSessionCloseFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaBoardInfoReqWSO::SendFail` (GameDaemon 0xdff0).
pub fn board_gacha_board_info_req_wso_send_fail(pc: Option<&mut dyn PcClientSink>, fail_reason: i16) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(PcClientMsg::BoardGachaBoardInfoFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

/// PDB: `BoardGachaRetrieveParticipationInfoAllWSO::SendFail` (GameDaemon 0xe200).
pub fn board_gacha_retrieve_participation_info_all_wso_send_fail(
    pc: Option<&mut dyn PcClientSink>,
    fail_reason: i16,
) {
    let _ = fail_reason;
    if let Some(pc) = pc {
        pc.send(PcClientMsg::BoardGachaRetrieveParticipationInfoAllFail {
            fail_reason: BOARD_GACHA_FAIL_REASON,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sink(Vec<PcClientMsg>);

    impl PcClientSink for Sink {
        fn send(&mut self, msg: PcClientMsg) {
            self.0.push(msg);
        }
    }

    type SendFail = fn(Option<&mut dyn PcClientSink>, i16);

    #[test]
    fn send_fail_sends_constant_or_nothing() {
        let cases: [(SendFail, PcClientMsg); 4] = [
            (
                board_gacha_retrieve_season_info_wso_send_fail,
                PcClientMsg::BoardGachaRetrieveSeasonInfoFail { fail_reason: 2 },
            ),
            (
                board_gacha_session_close_wso_send_fail,
                PcClientMsg::BoardGachaSessionCloseFail { fail_reason: 2 },
            ),
            (
                board_gacha_board_info_req_wso_send_fail,
                PcClientMsg::BoardGachaBoardInfoFail { fail_reason: 2 },
            ),
            (
                board_gacha_retrieve_participation_info_all_wso_send_fail,
                PcClientMsg::BoardGachaRetrieveParticipationInfoAllFail { fail_reason: 2 },
            ),
        ];
        for (f, want) in cases {
            let mut sink = Sink::default();
            f(Some(&mut sink), 9);
            assert_eq!(sink.0, [want]);
            f(None, 9);
        }
    }
}
