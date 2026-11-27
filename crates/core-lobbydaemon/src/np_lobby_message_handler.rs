//! The handlers of the NP messages. C++ file: `NPLobbyMessageHandler.cpp`.
//!
//! Shard 0 receives each NP message and calls the handler. A handler that gives the message to a job sends it to
//! the shard of the job (the job id holds the shard). See [`LobbyDaemon::np_execute_job`].
//!
//! The C++ `NPServiceChannelManager::HandleMessage` posts the handler call as an event and does not read the
//! result of the handler. So the result of a Rust handler is only for the tests.

use bloodlib::string_util::Id128;
use contract::{Address, Cx};
use shared::np_channel2::{ECommand, EMessageType};

use crate::lobby_job::{TaskParam, shard_of_key};
use crate::np_lobby_charge_handler as charge;
use crate::np_service_channel::{self as np, NpLobbyJobTransaction, NpMessage};
use crate::{Job, LobbyDaemon, Msg};

/// PDB: `bool (*)(NPChannel*, _StsMsg*, NPTransaction*)`. The type of an NP message handler.
pub type NpHandler =
    fn(&mut LobbyDaemon, &mut Cx<'_, Msg, Job>, &NpMessage, Option<NpLobbyJobTransaction>) -> bool;

/// PDB: `DispatchNPLobbyMessageHandler` (LobbyDaemon 0xcb710).
#[must_use]
pub fn dispatch_np_lobby_message_handler(cmd: ECommand) -> Option<NpHandler> {
    let handler: NpHandler = match cmd {
        np::COMMON_PRES_USER_INFO => handle_common_pres_user_info,
        np::COMMON_SLOT_LIST_SLOTS => handle_common_slot_list_slots,
        np::COMMON_SLOT_GET_SLOT => handle_common_slot_get_slot,
        np::SRV_PROMOTIONSTAMP_LIST_CURRENT_PROMOTIONS => handle_srv_promotion_stamp_list_current_promotions,
        np::SRV_PROMOTIONSTAMP_GET_PROMOTION_POLICY => handle_srv_promotion_stamp_get_promotion_policy,
        np::SRV_PROMOTIONSTAMP_GET_USER_PROMOTION_STATUS => {
            handle_srv_promotion_stamp_get_user_promotion_status
        }
        np::SRV_PROMOTIONSTAMP_ATTEND_PROMOTION_SECURED => {
            handle_srv_promotion_stamp_attend_promotion_secured
        }
        np::COMMON_SECONDPWD_GET_STATUS => handle_common_second_password_get_status,
        np::COMMON_GRADE_LIST_GRADES => handle_common_grade_list_grades,
        np::COMMON_GRADE_GET_LEVEL => handle_common_grade_get_level,
        np::COMMON_GRADE_LIST_ALL_GRADES => handle_common_grade_list_all_grades,
        np::SRV_AUTH_CONSUME_GAME_TOKEN => handle_srv_auth_consume_game_token,
        np::SRV_AUTH_IS_USER_NAME_CHANGEABLE_INCOMPLETE => handle_srv_auth_is_user_name_changeable_incomplete,
        np::SRV_AUTH_GET_USER_NAME_CHANGEABLE_INCOMPLETE => {
            handle_srv_auth_get_user_name_changeable_incomplete
        }
        np::SRV_AUTH_CHANGE_MY_USER_NAME_INCOMPLETE => handle_srv_auth_change_my_user_name_incomplete,
        np::SRV_PRES_LOGIN => handle_srv_pres_login,
        np::SRV_PRES_LOGOUT => handle_srv_pres_logout,
        np::SRV_PRES_GET_USER_INFO => handle_srv_pres_get_user_info,
        np::SRV_PRES_LOGOUT_USER => handle_not_lifted,
        np::SRV_PRES_SET_APP_DATA => handle_srv_pres_set_app_data,
        np::SRV_PRES_MESSAGE => handle_srv_pres_message,
        np::SRV_PRES_KICK => handle_srv_pres_kick,
        np::SRV_GAMEACCOUNT_LIST_USER_LAST_PRESENCES => handle_srv_game_account_list_user_last_presences,
        np::SRV_PROFILE_GET_USER_PROFILE => handle_srv_profile_get_user_profile,
        np::SRV_GAMETIME_GET_GAME_TIME => handle_srv_game_time_get_game_time,
        np::SRV_SLOT_CREATE_SLOTS => handle_srv_slot_create_slots,
        np::SRV_SLOT_SET_DATA => handle_srv_slot_set_data,
        np::SRV_RMS_INQUIRY => handle_srv_rms_inquiry,
        np::SRV_GATE_REGISTER_SERVICE => handle_srv_gate_register_service,
        np::SRV_SECONDPWD_IS_VERIFIED => handle_srv_second_password_is_verified,
        np::SRV_GRADE_ACTIVATE_GRADE => handle_srv_grade_activate_grade,
        np::SRV_FRIEND_SEND_MESSAGE => handle_srv_friend_send_message,
        np::SRV_CONTENTBAN_LIST_USER_BANS => handle_srv_content_ban_list_user_bans,
        np::SRV_CHARGE_GET_INFO => handle_srv_charge_get_info,
        np::SRV_CHARGE_START => handle_srv_charge_start,
        np::SRV_CHARGE_STOP => handle_srv_charge_stop,
        np::SRV_CHARGE_ABANDON => handle_srv_charge_abandon,
        np::SRV_AUCTION_ESCROW | np::SRV_AUCTION_ROLLBACK_ESCROW | np::SRV_AUCTION_DELIVER => {
            handle_not_lifted
        }
        np::SRV_AUCTION_BID => handle_srv_auction_bid,
        np::SRV_VIRTUALCURRENCY_DEPOSIT => handle_srv_virtual_currency_deposit,
        // The handlers that change a cli-session. They run on the shard of the account.
        np::SRV_CHARGE_REQUEST_STOP => charge::handle_srv_charge_request_stop,
        np::SRV_CHARGE_NOTIFY_REMAIN_TIME => charge::handle_srv_charge_notify_remain_time,
        np::SRV_CHARGE_NOTIFY_APPLY_NEW_CHARGE_ITEM => charge::handle_srv_charge_notify_apply_new_charge_item,
        np::SRV_GRADE_NOTIFY_GRADE_CHANGED => charge::handle_srv_grade_notify_grade_changed,
        np::SRV_GRADE_NOTIFY_SCORE_CHANGED => charge::handle_srv_grade_notify_score_changed,
        _ => return None,
    };
    Some(handler)
}

/// LIFT: the handlers that are `LIFT_STUB` in the lift: `Handle_SrvPres_LogoutUser` (0xcc370),
/// `Handle_SrvAuction_Escrow` (0xcf0b0), `Handle_SrvAuction_RollbackEscrow` (0xcf270) and `Handle_SrvAuction_Deliver`
/// (0xcf440). // ❓ the bodies start jobs that are not lifted.
fn handle_not_lifted(
    _: &mut LobbyDaemon,
    _: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    tracing::error!(
        cmd = msg.command.0,
        txn_id = msg.txn_id,
        "[np], handler not lifted"
    );
    false
}

/// LIFT: the `"... ok, np-tid:%u, cmd:%d, type:%d, status-code:%u, reason:%s, error-code:%d"` debug log of the
/// handlers.
fn log_response_ok(what: &str, msg: &NpMessage) {
    tracing::debug!(
        np_tid = msg.txn_id,
        cmd = msg.command.0,
        r#type = msg.message_type as u32,
        status_code = msg.status_code,
        reason = msg.reason_text(),
        error_code = msg.error_code,
        "[np], handle {what} ok"
    );
}

impl LobbyDaemon {
    /// PDB: `LobbyJobManager::ExecuteW(tran->GetJobId(), task, msg)` with the fail log of the handler.
    ///
    /// LIFT: the job can be on another shard. Then this function posts [`Msg::NpExecute`] and returns true. That
    /// shard runs the job and writes the fail log.
    pub(crate) fn np_execute_job(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        jobid: u64,
        task: i32,
        msg: &NpMessage,
        what: &'static str,
    ) -> bool {
        let owner = shard_of_key(jobid);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(
                Address::Shard(owner),
                Msg::NpExecute {
                    jobid,
                    task,
                    msg: Box::new(msg.clone()),
                    what,
                },
            );
            return true;
        }
        if self.execute_job(cx, jobid, task, TaskParam::Np(msg)) {
            return true;
        }
        tracing::error!(tid = jobid, "[np], handle {what} fail; execute job fail");
        false
    }

    /// The usual handler body: a response with a job transaction goes to the job.
    fn np_response_to_job(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        msg: &NpMessage,
        t: Option<NpLobbyJobTransaction>,
        task: i32,
        what: &'static str,
    ) -> bool {
        if msg.message_type != EMessageType::Response {
            return false;
        }
        t.is_some_and(|t| self.np_execute_job(cx, t.jobid, task, msg, what))
    }

    /// The body of the handlers that also take a response with no job: `Handle_SrvPres_SetAppData`,
    /// `Handle_SrvFriend_SendMessage` and the second password handlers. `ok_log` = the job ok log of the handler.
    #[allow(clippy::too_many_arguments)] // The handler data.
    fn np_response_to_job_or_ok(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        msg: &NpMessage,
        t: Option<NpLobbyJobTransaction>,
        task: i32,
        what: &'static str,
        ok_log: bool,
    ) -> bool {
        if msg.message_type != EMessageType::Response {
            return false;
        }
        let Some(t) = t else {
            log_response_ok(what, msg);
            return true;
        };
        if !self.np_execute_job(cx, t.jobid, task, msg, what) {
            return false;
        }
        if ok_log {
            // PARITY: for a job on another shard this log comes before the job runs.
            tracing::debug!(tid = t.jobid, "[np], handle {what} ok");
        }
        true
    }

    /// LIFT: the [`Msg::NpExecute`] work on the shard of the job.
    pub(crate) fn on_np_execute(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        jobid: u64,
        task: i32,
        msg: &NpMessage,
        what: &str,
    ) {
        if !self.execute_job(cx, jobid, task, TaskParam::Np(msg)) {
            tracing::error!(tid = jobid, "[np], handle {what} fail; execute job fail");
        }
    }

    /// LIFT: sends a message to the shard of an account. Returns true when the account is on this shard.
    ///
    /// The handlers that change a cli-session use it. The shard of the account then calls the handler again
    /// ([`Msg::NpHandle`]).
    pub fn np_route_to_account(&self, cx: &mut Cx<'_, Msg, Job>, user_id: &Id128, msg: &NpMessage) -> bool {
        let owner = Self::owner_shard(self.shard, user_id);
        if owner == self.shard.id {
            return true;
        }
        cx.post(Address::Shard(owner), Msg::NpHandle(Box::new(msg.clone())));
        false
    }
}

/// PDB: `Handle_SrvGate_RegisterService` (LobbyDaemon 0xcbcb0).
pub fn handle_srv_gate_register_service(
    _: &mut LobbyDaemon,
    _: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Response {
        return false;
    }
    if msg.is_success() {
        tracing::info!("[np], Srv2GameAuction service registered");
        return true;
    }
    tracing::error!(
        np_tid = msg.txn_id,
        cmd = msg.command.0,
        r#type = msg.message_type as u32,
        status_code = msg.status_code,
        reason = msg.reason_text(),
        error_code = msg.error_code,
        "[np], register service fail"
    );
    false
}

/// PDB: `Handle_SrvProfile_GetUserProfile` (LobbyDaemon 0xcbe00).
pub fn handle_srv_profile_get_user_profile(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 93, "srv-profile get user profile")
}

/// PDB: `Handle_SrvGameTime_GetGameTime` (LobbyDaemon 0xcbea0).
pub fn handle_srv_game_time_get_game_time(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 95, "srv-gametime get game time")
}

/// PDB: `Handle_SrvAuth_ConsumeGameToken` (LobbyDaemon 0xcbf40).
pub fn handle_srv_auth_consume_game_token(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 34, "consume game-token")
}

/// PDB: `Handle_SrvAuth_IsUserNameChangeableIncomplete` (LobbyDaemon 0xcbfe0).
///
/// LIFT: the C++ has an ok log for a transaction of another kind. The LobbyDaemon has only the lobby-job kind,
/// so the log is not ported.
pub fn handle_srv_auth_is_user_name_changeable_incomplete(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 66, "is-user-name-changeable-incomplete response")
}

/// PDB: `Handle_SrvAuth_GetUserNameChangeableIncomplete` (LobbyDaemon 0xcc110). See
/// [`handle_srv_auth_is_user_name_changeable_incomplete`] for the other kind.
pub fn handle_srv_auth_get_user_name_changeable_incomplete(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 68, "get-user-name-changeable-incomplete response")
}

/// PDB: `Handle_SrvAuth_ChangeMyUserNameIncomplete` (LobbyDaemon 0xcc240). See
/// [`handle_srv_auth_is_user_name_changeable_incomplete`] for the other kind.
pub fn handle_srv_auth_change_my_user_name_incomplete(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 70, "change-my-user-name-incomplete response")
}

/// PDB: `Handle_SrvPres_SetAppData` (LobbyDaemon 0xcc900).
pub fn handle_srv_pres_set_app_data(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job_or_ok(cx, msg, t, 50, "srv-presence set-app-data", false)
}

/// PDB: `Handle_CommonSlot_GetSlot` (LobbyDaemon 0xcca30).
pub fn handle_common_slot_get_slot(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 37, "common-slot get slot")
}

/// PDB: `Handle_CommonSlot_ListSlots` (LobbyDaemon 0xccad0).
pub fn handle_common_slot_list_slots(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 39, "common-slot list slots")
}

/// PDB: `Handle_SrvSlot_CreateSlots` (LobbyDaemon 0xccb70).
pub fn handle_srv_slot_create_slots(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 41, "srv-slot create slots")
}

/// PDB: `Handle_SrvSlot_SetData` (LobbyDaemon 0xccc10).
pub fn handle_srv_slot_set_data(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 43, "srv-slot set data")
}

/// PDB: `Handle_SrvPres_Login` (LobbyDaemon 0xcccb0).
pub fn handle_srv_pres_login(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 45, "srv-presence login")
}

/// PDB: `Handle_SrvPres_Logout` (LobbyDaemon 0xccd50). A response with no job writes the ok log and gives false.
pub fn handle_srv_pres_logout(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Response {
        return false;
    }
    match t {
        Some(t) => d.np_execute_job(cx, t.jobid, 47, msg, "srv-presence logout"),
        None => {
            log_response_ok("srv-presence logout", msg);
            false
        }
    }
}

/// PDB: `Handle_SrvPres_GetUserInfo` (LobbyDaemon 0xcce80). No check of the message type. The fail log says
/// "login", as in the C++.
pub fn handle_srv_pres_get_user_info(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    t.is_some_and(|t| d.np_execute_job(cx, t.jobid, 48, msg, "srv-presence login"))
}

/// PDB: `Handle_CommonPres_UserInfo` (LobbyDaemon 0xccf10).
pub fn handle_common_pres_user_info(
    _: &mut LobbyDaemon,
    _: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Notify {
        return false;
    }
    if let np::NpMessageBody::PresenceUserInfo {
        portal_account_id,
        data_center,
        user_name,
        user_status,
        alias,
    } = &msg.body
    {
        tracing::debug!(
            user_id = %portal_account_id,
            data_center,
            user_name = user_name.as_deref().unwrap_or(""),
            user_status,
            alias = alias.as_deref().unwrap_or(""),
            "[np], handle common-presence user info notify ok"
        );
    } else {
        // LIFT: the codec gives no body. The C++ always has the body.
        tracing::debug!("[np], handle common-presence user info notify ok");
    }
    true
}

/// The body of `Handle_SrvPres_Message` and `Handle_SrvPres_Kick`. Both always give false.
fn log_presence_response(what: &str, msg: &NpMessage) -> bool {
    if msg.message_type != EMessageType::Response {
        return false;
    }
    if msg.is_success() {
        tracing::debug!(
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            r#type = msg.message_type as u32,
            "[np], presence {what} success responsed"
        );
    } else {
        tracing::debug!(
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            r#type = msg.message_type as u32,
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code,
            "[np], presence {what} fail responsed"
        );
    }
    false
}

/// PDB: `Handle_SrvPres_Message` (LobbyDaemon 0xcd070).
pub fn handle_srv_pres_message(
    _: &mut LobbyDaemon,
    _: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    log_presence_response("message", msg)
}

/// PDB: `Handle_SrvPres_Kick` (LobbyDaemon 0xcd1a0).
pub fn handle_srv_pres_kick(
    _: &mut LobbyDaemon,
    _: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    _: Option<NpLobbyJobTransaction>,
) -> bool {
    log_presence_response("kick", msg)
}

/// PDB: `Handle_SrvCharge_GetInfo` (LobbyDaemon 0xcd2d0).
pub fn handle_srv_charge_get_info(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 52, "srv-charge get info")
}

/// PDB: `Handle_SrvCharge_Start` (LobbyDaemon 0xcd370).
pub fn handle_srv_charge_start(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 54, "srv-charge start")
}

/// PDB: `Handle_SrvCharge_Stop` (LobbyDaemon 0xcd410). A response with no transaction writes the ok log.
pub fn handle_srv_charge_stop(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job_or_ok(cx, msg, t, 56, "srv-charge stop", false)
}

/// PDB: `Handle_SrvCharge_Abandon` (LobbyDaemon 0xcd540).
pub fn handle_srv_charge_abandon(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 58, "srv-charge abandon")
}

/// PDB: `Handle_SrvFriend_SendMessage` (LobbyDaemon 0xce140).
pub fn handle_srv_friend_send_message(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job_or_ok(cx, msg, t, 60, "srv-friend send-message", true)
}

/// PDB: `Handle_CommonSecondPassword_GetStatus` (LobbyDaemon 0xce280).
pub fn handle_common_second_password_get_status(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job_or_ok(cx, msg, t, 62, "common-second-password get-status", true)
}

/// PDB: `Handle_SrvSecondPassword_IsVerified` (LobbyDaemon 0xce3c0).
pub fn handle_srv_second_password_is_verified(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job_or_ok(cx, msg, t, 64, "common-second-password is-verified", true)
}

/// PDB: `Handle_SrvGameAccount_ListUserLastPresences` (LobbyDaemon 0xce500).
pub fn handle_srv_game_account_list_user_last_presences(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 72, "srv-game account listuser last presences")
}

/// PDB: `Handle_CommonGrade_ListGrades` (LobbyDaemon 0xce5a0).
pub fn handle_common_grade_list_grades(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 74, "common-grade list-grades")
}

/// PDB: `Handle_CommonGrade_ListAllGrades` (LobbyDaemon 0xce640).
pub fn handle_common_grade_list_all_grades(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 76, "common-grade list-all-grades")
}

/// PDB: `Handle_CommonGrade_GetLevel` (LobbyDaemon 0xce6e0).
pub fn handle_common_grade_get_level(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 78, "common-grade get-level")
}

/// PDB: `Handle_SrvGrade_ActivateGrade` (LobbyDaemon 0xce780).
pub fn handle_srv_grade_activate_grade(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 80, "srv-grade activate-grade")
}

/// PDB: `Handle_SrvAuction_Bid` (LobbyDaemon 0xcf570).
pub fn handle_srv_auction_bid(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    if msg.message_type != EMessageType::Response {
        return false;
    }
    let Some(t) = t else {
        return false;
    };
    if !d.np_execute_job(cx, t.jobid, 85, msg, "srv-auction bid") {
        return false;
    }
    tracing::debug!(tid = t.jobid, "[np], handle srv-auction bid ok");
    true
}

/// PDB: `Handle_SrvContentBan_ListUserBans` (LobbyDaemon 0xcf620).
pub fn handle_srv_content_ban_list_user_bans(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 87, "srv-content-ban list-user-bans")
}

/// PDB: `Handle_SrvRMS_Inquiry` (LobbyDaemon 0xcf6c0).
pub fn handle_srv_rms_inquiry(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 89, "srv-rms inquiry")
}

/// PDB: `Handle_SrvVirtualCurrency_Deposit` (LobbyDaemon 0xcf760).
pub fn handle_srv_virtual_currency_deposit(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 91, "srv-virtual-currency deposit")
}

/// PDB: `Handle_SrvPromotionStamp_ListCurrentPromotions` (LobbyDaemon 0xcf800).
pub fn handle_srv_promotion_stamp_list_current_promotions(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 97, "srv-promotion-stamp list-current-promotions")
}

/// PDB: `Handle_SrvPromotionStamp_GetPromotionPolicy` (LobbyDaemon 0xcf8a0). The fail log says
/// "list-current-promotions", as in the C++.
pub fn handle_srv_promotion_stamp_get_promotion_policy(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 99, "srv-promotion-stamp list-current-promotions")
}

/// PDB: `Handle_SrvPromotionStamp_GetUserPromotionStatus` (LobbyDaemon 0xcf940).
pub fn handle_srv_promotion_stamp_get_user_promotion_status(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 101, "srv-promotion-stamp get-promotion-status")
}

/// PDB: `Handle_SrvPromotionStamp_AttendPromotionSecured` (LobbyDaemon 0xcf9e0).
pub fn handle_srv_promotion_stamp_attend_promotion_secured(
    d: &mut LobbyDaemon,
    cx: &mut Cx<'_, Msg, Job>,
    msg: &NpMessage,
    t: Option<NpLobbyJobTransaction>,
) -> bool {
    d.np_response_to_job(cx, msg, t, 103, "srv-promotion-stamp attend-promotion-secured")
}
