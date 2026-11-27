//! The tests of card ld-session for the gate handlers. The helpers are in `tests`.

use contract::Command;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail,
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq, LobbyLobbyGateFailReason,
    LobbyLobbyGateGetEnterWorldTokenFail, LobbyLobbyGateGetEnterWorldTokenReq,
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
fn handle_lobby_lobby_gate_get_enter_world_token_req_zero_slot_is_initialize_fail() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let req = LobbyLobbyGateGetEnterWorldTokenReq {
        cli_key: clikey,
        slotid: [0; 16],
    };
    assert_eq!(
        feed_packet(&mut h, gate(), &req),
        fail(clikey, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_PARAMETER)
    );
}

#[test]
fn handle_lobby_lobby_gate_get_enter_world_token_req_starts_job() {
    // The job runs task 13 at once. The slot has no character, so `init` sends NO_SUCH_CHARACTER.
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    let req = LobbyLobbyGateGetEnterWorldTokenReq {
        cli_key: clikey,
        slotid: [3; 16],
    };
    assert_eq!(
        feed_packet(&mut h, gate(), &req),
        fail(
            clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER
        )
    );
}

// ---- HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq (dispatch) ----

fn extend_req(cli_key: u64) -> LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq {
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq {
        cli_key,
        label_id: 5,
        item_instance_id: 6,
        item_data_id: 7,
    }
}

fn extend_fail(cli_key: u64, reason: LobbyLobbyGateFailReason) -> Vec<crate::tests::Rec> {
    vec![send(
        gate(),
        &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
            cli_key,
            label_id: 5,
            item_instance_id: 6,
            reason,
        },
    )]
}

#[test]
fn extend_jumping_quota_with_item_req_dispatch_no_such_session() {
    let mut h = daemon(&config());
    assert_eq!(
        feed_packet(&mut h, gate(), &extend_req(77)),
        extend_fail(77, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_NO_SUCH_SESSION)
    );
}

#[test]
fn extend_jumping_quota_with_item_req_dispatch_starts_job() {
    let mut h = daemon(&config());
    let clikey = seed(&mut h, CliState::S2_0, at_gate());
    // The job has no account inventory channel (`CharacterSeam::DEFAULT`), so `init` sends this reason.
    assert_eq!(
        feed_packet(&mut h, gate(), &extend_req(clikey)),
        extend_fail(
            clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
        )
    );
}

#[test]
fn extend_jumping_quota_with_item_req_decompose_fail_keeps_session() {
    let mut h = daemon(&config());
    let cmd = LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq::CMD;
    // A body that is too short. The handler logs the fail, sends nothing and keeps the session.
    assert_eq!(h.packet(gate(), cmd, &[1, 2, 3]), vec![]);
}
