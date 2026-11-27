//! The NP `SrvGate_RegisterService` handler. C++ file: `NPLobbyMessageHandler.cpp`.
//!
//! LIFT: the card ld-session owns the other handlers of `NPLobbyMessageHandler.cpp`. This handler is in its own file
//! so that the two cards do not change the same file.

use shared::string_util::wcsieq;

/// PDB: `MESSAGE_TYPE_RESPONSE`. The `_StsMsg` message type of a response.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller DispatchNPLobbyMessageHandler not ported")
)]
pub(crate) const MESSAGE_TYPE_RESPONSE: u8 = 2;

/// LIFT: no PDB name. The fields of the decoded `_StsMsg` and `_StsMsgResponse` that 0xcbcb0 reads. The crate
/// has no NP codec. The NP dispatch must fill this struct.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller DispatchNPLobbyMessageHandler not ported")
)]
pub(crate) struct SrvGateRegisterServiceMsg<'a> {
    /// PDB: `_StsMsg::GetCommand`.
    pub(crate) command: i32,
    /// PDB: `_StsMsg::GetTransactionId`.
    pub(crate) txn_id: u32,
    /// PDB: `_StsMsg::GetMessageType`.
    pub(crate) message_type: u8,
    /// PDB: `_StsMsgResponse::msgInfo.errInfo.nStatusCode`.
    pub(crate) status_code: u32,
    /// PDB: `_StsMsgResponse::msgInfo.errInfo.pwszReason`. `None` is a null pointer.
    pub(crate) reason: Option<&'a str>,
    /// PDB: `_StsMsgResponse::msgInfo.errInfo.nErrorCode`.
    pub(crate) error_code: i32,
}

/// PDB: `Handle_SrvGate_RegisterService` (LobbyDaemon 0xcbcb0).
///
/// Returns true if the message is a response and the NP server accepted the service. A status of 200 is a
/// success. A status of 400 with the reason "Success" (any case) is a success too.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller DispatchNPLobbyMessageHandler not ported")
)]
pub(crate) fn handle_srv_gate_register_service(msg: &SrvGateRegisterServiceMsg<'_>) -> bool {
    if msg.message_type != MESSAGE_TYPE_RESPONSE {
        return false;
    }
    let reason = msg.reason.unwrap_or("null");
    // LIFT: `npIsSuccess` (inline, 0xcbcb0).
    if msg.status_code == 200 || (msg.status_code == 400 && wcsieq("Success", reason)) {
        tracing::info!("[np], Srv2GameAuction service registered");
        return true;
    }
    tracing::error!(
        np_tid = msg.txn_id,
        cmd = msg.command,
        r#type = msg.message_type,
        status_code = msg.status_code,
        reason,
        error_code = msg.error_code,
        "[np], register service fail"
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status_code: u32, reason: Option<&str>) -> SrvGateRegisterServiceMsg<'_> {
        SrvGateRegisterServiceMsg {
            command: 2602,
            txn_id: 7,
            message_type: MESSAGE_TYPE_RESPONSE,
            status_code,
            reason,
            error_code: 0,
        }
    }

    #[test]
    fn handle_srv_gate_register_service_status_200() {
        assert!(handle_srv_gate_register_service(&response(200, None)));
        assert!(handle_srv_gate_register_service(&response(200, Some("Fail"))));
    }

    #[test]
    fn handle_srv_gate_register_service_status_400_success_reason() {
        assert!(handle_srv_gate_register_service(&response(400, Some("Success"))));
        assert!(handle_srv_gate_register_service(&response(400, Some("sUCCESS"))));
    }

    #[test]
    fn handle_srv_gate_register_service_status_400_other_reason() {
        assert!(!handle_srv_gate_register_service(&response(
            400,
            Some("Successful")
        )));
        assert!(!handle_srv_gate_register_service(&response(400, Some(""))));
    }

    #[test]
    fn handle_srv_gate_register_service_status_400_null_reason() {
        assert!(!handle_srv_gate_register_service(&response(400, None)));
    }

    #[test]
    fn handle_srv_gate_register_service_other_status() {
        assert!(!handle_srv_gate_register_service(&response(500, Some("Success"))));
        assert!(!handle_srv_gate_register_service(&response(0, None)));
    }

    #[test]
    fn handle_srv_gate_register_service_not_a_response() {
        let msg = SrvGateRegisterServiceMsg {
            message_type: 1,
            ..response(200, None)
        };
        assert!(!handle_srv_gate_register_service(&msg));
    }
}
