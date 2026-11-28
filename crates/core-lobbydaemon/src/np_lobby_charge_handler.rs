//! The NP handlers that change the charge or the grade of a cli-session. C++ file: `NPLobbyMessageHandler.cpp`.
//!
//! LIFT: the handlers are in a second module, so that parallel work on `np_lobby_message_handler.rs` has no
//! conflicts. Each handler runs on the shard of the account ([`LobbyDaemon::np_route_to_account`]).

use bloodlib::string_util::Id128;
use contract::Cx;
use shared::np_channel2::EMessageType;

use crate::cli_session::CliSession;
use crate::np_service_channel::{
    self as np, NpLink, NpLobbyJobTransaction, NpMessage, NpMessageBody, NpRequestBody, NpSend,
};
use crate::{Env, Job, LobbyDaemon, Msg};

impl LobbyDaemon {
    // LIFT: no PDB name. `CliSessionTable::Select_index_account` and the call on the session that it gives. The
    // function gives `None` when no session has the account.
    fn with_account_session<R>(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        user_id: &Id128,
        f: impl FnOnce(&mut CliSession, &mut Env<'_, '_>) -> R,
    ) -> Option<R> {
        let clikey = self.clisessions.index.select_index_account(user_id)?;
        let session = self.clisessions.sessions.get_mut(&clikey)?;
        let mut env = Env {
            cx,
            config: &self.config,
            index: &mut self.clisessions.index,
            gates: &self.lgatechmgr,
            world: crate::WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id),
            acciv: crate::account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        Some(f(session, &mut env))
    }

    // LIFT: no PDB name. The NP link of this shard, for a handler with no session.
    fn np_link(&mut self) -> NpLink<'_> {
        NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id)
    }
}

/// LIFT: the stop-play reason of an NP stop request. The `wcscmp` chain is in `Handle_SrvCharge_RequestStop`
/// (0xcd5e0).
fn stop_play_reason(reason: Option<&str>) -> i32 {
    match reason {
        Some("Already Charge") => 1,
        Some("Terminate") => 2,
        Some("Suspend") => 3,
        Some("Abandon") => 4,
        Some("IPKick") => 5,
        _ => 0,
    }
}

/// PDB: `Handle_SrvCharge_RequestStop` (LobbyDaemon 0xcd5e0).
///
/// LIFT: a request with no `ChargeRequestStop` body (the NP codec gave none) gives false.
pub fn handle_srv_charge_request_stop(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Request {
        return false;
    }
    let NpMessageBody::ChargeRequestStop { user_id, reason } = &msg.body else {
        return false;
    };
    if !d.np_route_to_account(cx, user_id, msg) {
        return true;
    }
    let txnid = msg.txn_id;
    let req_reason = reason.as_deref().unwrap_or("null");
    let done = d.with_account_session(cx, user_id, |cs, env| {
        let stop_play_reason = stop_play_reason(reason.as_deref());
        if let Err(error) = cs.on_charge_stop_requested(txnid) {
            tracing::error!(
                error = error.0,
                txn_id = txnid,
                req_reason,
                user_id = %user_id,
                "[np], handle srv-charge request stop fail; denied by cli-session"
            );
            let _ = env
                .np
                .send_response_charge_request_stop_fail(env.cx, txnid, Some("ErrBadData"), 4);
            return;
        }
        // PARITY: the C++ does not read the result of `ReserveStopPlay`.
        let _ = cs.reserve_stop_play(false, stop_play_reason, 9);
        tracing::debug!(
            txn_id = txnid,
            req_reason,
            user_id = %user_id,
            "[np], handle srv-charge request stop ok"
        );
    });
    if done.is_none() {
        tracing::error!(
            txn_id = txnid,
            req_reason,
            user_id = %user_id,
            "[np], handle srv-charge request stop fail; no such cli-session"
        );
        let send = NpSend {
            command: np::SRV_CHARGE_REQUEST_STOP,
            message_type: EMessageType::Response,
            txn_id: txnid,
            body: NpRequestBody::ResponseChargeRequestStop {
                status_code: 400,
                reason: Some("ErrUserNotOnline".to_owned()),
                error_code: 3007,
            },
            response: false,
            tran: None,
        };
        let _ = d.np_link().send(cx, send);
    }
    true
}

/// PDB: `Handle_SrvCharge_NotifyApplyNewChargeItem` (LobbyDaemon 0xcdaa0).
///
/// LIFT: a notify with no `ChargeNotifyApplyNewItem` body (the NP codec gave none) gives false.
pub fn handle_srv_charge_notify_apply_new_charge_item(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Notify {
        return false;
    }
    let NpMessageBody::ChargeNotifyApplyNewItem {
        user_id,
        remain_play_time,
        reservations,
        item_id,
        charge_key,
        ..
    } = &msg.body
    else {
        return false;
    };
    if !d.np_route_to_account(cx, user_id, msg) {
        return true;
    }
    // PARITY: the C++ gives the `unsigned int` time as a `long` and cuts the reservations to a `short`.
    let applied = d.with_account_session(cx, user_id, |cs, _| {
        cs.apply_new_charge_item(
            charge_key,
            remain_play_time.cast_signed(),
            *item_id,
            crate::gamed_channel_stub::short(reservations.cast_signed()),
        )
    });
    match applied {
        None => tracing::error!(
            user_id = %user_id,
            charge_key = charge_key.as_str(),
            "[np], handle srv-charge notify apply new charge item fail; no such cli-session"
        ),
        // PARITY: `CliSession::ApplyNewChargeItem` always gives true. So the "apply fail" log of the C++ never
        // comes.
        Some(false) => tracing::error!(
            user_id = %user_id,
            charge_key = charge_key.as_str(),
            "[np], handle srv-charge notify apply new charge item fail; apply fail"
        ),
        Some(true) => tracing::debug!(
            user_id = %user_id,
            charge_key = charge_key.as_str(),
            "[np], handle srv-charge notify apply new charge item ok"
        ),
    }
    true
}

/// PDB: `Handle_SrvCharge_NotifyRemainTime` (LobbyDaemon 0xcdda0).
///
/// LIFT: a notify with no `ChargeNotifyRemainTime` body (the NP codec gave none) gives false.
pub fn handle_srv_charge_notify_remain_time(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Notify {
        return false;
    }
    let NpMessageBody::ChargeNotifyRemainTime {
        user_id,
        remain_play_time,
        reservations,
        item_id,
        computation_basis,
    } = &msg.body
    else {
        return false;
    };
    if !d.np_route_to_account(cx, user_id, msg) {
        return true;
    }
    // PARITY: the C++ gives the `unsigned int` time as a `long` and cuts the reservations to a `short`.
    let notified = d.with_account_session(cx, user_id, |cs, _| {
        cs.notify_charge_remain_time(
            remain_play_time.cast_signed(),
            crate::gamed_channel_stub::short(reservations.cast_signed()),
            *item_id,
        )
    });
    let Some(notified) = notified else {
        tracing::error!(
            user_id = %user_id,
            remain_play_time,
            reservations,
            item_id,
            computation_basis,
            "[np], handle srv-charge notify remain time fail; no such cli-session"
        );
        return true;
    };
    if !notified {
        tracing::error!(
            user_id = %user_id,
            remain_play_time,
            reservations,
            item_id,
            computation_basis,
            "[np], handle srv-charge notify remain time fail; notify fail"
        );
    }
    // PARITY: the C++ writes the "ok" log also after the "notify fail" log.
    tracing::debug!(
        user_id = %user_id,
        remain_play_time,
        reservations,
        item_id,
        computation_basis,
        "[np], handle srv-charge notify remain time ok"
    );
    true
}

/// PDB: `Handle_SrvGrade_NotifyGradeChanged` (LobbyDaemon 0xce820).
///
/// LIFT: a notify with no `GradeNotifyGradeChanged` body (the NP codec gave none) gives false.
pub fn handle_srv_grade_notify_grade_changed(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Notify {
        return false;
    }
    let NpMessageBody::GradeNotifyGradeChanged(noti) = &msg.body else {
        return false;
    };
    let user_id = &noti.user_id;
    if !d.np_route_to_account(cx, user_id, msg) {
        return true;
    }
    let use_grade = d.config.use_grade;
    let result = d.with_account_session(cx, user_id, |cs, env| {
        let handled = !use_grade || cs.notify_changed_grade(env, noti).is_ok();
        (cs.clikey, handled)
    });
    match result {
        None => tracing::error!(
            user_id = %user_id,
            grade_id = noti.grade_id,
            game_grade_key = noti.game_grade_key.as_str(),
            "[np], handle srv-grade notify grade changed fail; no such cli-session"
        ),
        Some((clikey, false)) => tracing::error!(
            cli_key = clikey,
            user_id = %user_id,
            grade_id = noti.grade_id,
            game_grade_key = noti.game_grade_key.as_str(),
            "[np], handle srv-grade notify grade changed fail; handle fail"
        ),
        Some((clikey, true)) => tracing::debug!(
            cli_key = clikey,
            user_id = %user_id,
            grade_id = noti.grade_id,
            game_grade_key = noti.game_grade_key.as_str(),
            "[np], handle srv-grade notify grade changed ok"
        ),
    }
    true
}

/// PDB: `Handle_SrvGrade_NotifyScoreChanged` (LobbyDaemon 0xced00).
///
/// LIFT: a notify with no `GradeNotifyScoreChanged` body (the NP codec gave none) gives false.
pub fn handle_srv_grade_notify_score_changed(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Notify {
        return false;
    }
    let NpMessageBody::GradeNotifyScoreChanged(noti) = &msg.body else {
        return false;
    };
    let user_id = &noti.user_id;
    if !d.np_route_to_account(cx, user_id, msg) {
        return true;
    }
    let use_grade_level = d.config.use_grade_level;
    let result = d.with_account_session(cx, user_id, |cs, env| {
        let handled = !use_grade_level || cs.notify_changed_grade_level(env, noti).is_ok();
        (cs.clikey, handled)
    });
    match result {
        None => tracing::error!(
            user_id = %user_id,
            level_id = noti.level_id,
            accumulate_grade_score = noti.accumulate_grade_score,
            "[np], handle srv-grade notify grade score changed fail; no such cli-session"
        ),
        Some((clikey, false)) => tracing::error!(
            cli_key = clikey,
            user_id = %user_id,
            level_id = noti.level_id,
            accumulate_grade_score = noti.accumulate_grade_score,
            "[np], handle srv-grade notify grade score changed fail; handle fail"
        ),
        Some((clikey, true)) => tracing::debug!(
            cli_key = clikey,
            user_id = %user_id,
            level_id = noti.level_id,
            accumulate_grade_score = noti.accumulate_grade_score,
            "[np], handle srv-grade notify grade score changed ok"
        ),
    }
    true
}
