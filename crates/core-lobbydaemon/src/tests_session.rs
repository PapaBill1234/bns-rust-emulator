//! The tests of card ld-session for the gate handlers. The helpers are in `tests`.

use proto::lobby_lobby_gate::{
    LobbyLobbyGateFailReason, LobbyLobbyGateGetEnterWorldTokenFail, LobbyLobbyGateGetEnterWorldTokenReq,
};

use crate::lobby_predefine::CliState;
use crate::tests::{at_gate, config, daemon, feed_packet, gate, seed, send};

fn fail(cli_key: u64, reason: LobbyLobbyGateFailReason) -> Vec<crate::tests::Rec> {
    vec![send(
        gate(),
        &LobbyLobbyGateGetEnterWorldTokenFail { cli_key, reason },
    )]
}

#[test]
fn handle_lobby_lobby_gate_get_enter_world_token_req_no_such_session() {
    let mut h = daemon(&config());
    let req = LobbyLobbyGateGetEnterWorldTokenReq {
        cli_key: 77,
        slotid: [3; 16],
    };
    assert_eq!(
        feed_packet(&mut h, gate(), &req),
        fail(77, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

#[test]
fn handle_lobby_lobby_gate_get_enter_world_token_req_job_not_ported_is_initialize_fail() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let req = LobbyLobbyGateGetEnterWorldTokenReq {
        cli_key: clikey,
        slotid: [3; 16],
    };
    assert_eq!(
        feed_packet(&mut h, gate(), &req),
        fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER)
    );
}
