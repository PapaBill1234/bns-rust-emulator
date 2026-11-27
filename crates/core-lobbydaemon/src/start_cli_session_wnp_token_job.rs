//! The job that logs a session in with an NP token. C++ file: `StartCliSessionWnpTokenJob.cpp`.
//!
//! LIFT: many steps of the job are `LIFT_STUB` in the lift (`init`, the response functions, the game-time, grade,
//! content-ban, RMS and promotion steps). Each stub here writes an error log and returns false. ❓

use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::LobbyLobbyGateFailReason;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::NpLobbyJobTransaction;

/// PDB: `StartCliSessionWnpTokenJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct StartCliSessionWnpTokenJob {
    /// PDB: `_lgate`.
    pub lgate: LobbyGateChannel,
    /// PDB: `_clikey`.
    pub clikey: u64,
    /// PDB: `_nptoken`.
    pub nptoken: Id128,
    /// PDB: `_portalAccountId`.
    pub portal_account_id: Id128,
    /// PDB: `_gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `_userId`.
    pub user_id: Id128,
    /// PDB: `_gameAccountName` (`wchar_t[65]`).
    pub game_account_name: String,
    /// PDB: `_userName` (`wchar_t[65]`).
    pub user_name: String,
    /// PDB: `_activityStatus`.
    pub activity_status: u64,
    /// PDB: `_activitySlotId`.
    pub activity_slot_id: Id128,
    /// PDB: `_lastGetUserPromotionStatusTargetType`.
    pub last_get_user_promotion_status_target_type: i8,
    /// PDB: `_lastGetUserPromotionStatusPromotionId`.
    pub last_get_user_promotion_status_promotion_id: i32,
    /// PDB: `_timeBasedPromotionIds`.
    pub time_based_promotion_ids: [i32; 2],
    // LIFT: `_gameTimeSchedule` (`IDEV612_TimeTable*`) is not here. Only the game-time steps use it, and they are
    // `LIFT_STUB`. ❓
}

impl StartCliSessionWnpTokenJob {
    /// PDB: `StartCliSessionWnpTokenJob::_def` (LobbyDaemon 0x201248).
    /// PDB: `StartCliSessionWnpTokenJob::GetDefinition` (LobbyDaemon 0xd2340) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 2,
        fin: Self::FIN,
        desc: "StartCliSessionWnpTokenJob",
    };

    /// PDB: `StartCliSessionWnpTokenJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `StartCliSessionWnpTokenJob::CONSUME_TOKEN`.
    pub const CONSUME_TOKEN: i32 = 1;
    /// PDB: `StartCliSessionWnpTokenJob::CHECK_SECOND_PASSWD`.
    pub const CHECK_SECOND_PASSWD: i32 = 2;
    /// PDB: `StartCliSessionWnpTokenJob::CHECK_ACTIVITY_LIST_USER_LAST_PRESENCES`.
    pub const CHECK_ACTIVITY_LIST_USER_LAST_PRESENCES: i32 = 3;
    /// PDB: `StartCliSessionWnpTokenJob::CHECK_ACTIVITY_LIST_SLOTS`.
    pub const CHECK_ACTIVITY_LIST_SLOTS: i32 = 4;
    /// PDB: `StartCliSessionWnpTokenJob::CHECK_ACTIVITY_CREATE_SLOTS`.
    pub const CHECK_ACTIVITY_CREATE_SLOTS: i32 = 5;
    /// PDB: `StartCliSessionWnpTokenJob::CHECK_ACTIVITY_SET_SLOT_DATA`.
    pub const CHECK_ACTIVITY_SET_SLOT_DATA: i32 = 6;
    /// PDB: `StartCliSessionWnpTokenJob::PRESENCE_LOGIN`.
    pub const PRESENCE_LOGIN: i32 = 7;
    /// PDB: `StartCliSessionWnpTokenJob::GET_USER_PROFILE`.
    pub const GET_USER_PROFILE: i32 = 8;
    /// PDB: `StartCliSessionWnpTokenJob::GET_GAME_TIME`.
    pub const GET_GAME_TIME: i32 = 9;
    /// PDB: `StartCliSessionWnpTokenJob::GET_GRADE_LEVEL`.
    pub const GET_GRADE_LEVEL: i32 = 10;
    /// PDB: `StartCliSessionWnpTokenJob::LIST_ALL_GRADES`.
    pub const LIST_ALL_GRADES: i32 = 11;
    /// PDB: `StartCliSessionWnpTokenJob::GET_CONTENT_BAN`.
    pub const GET_CONTENT_BAN: i32 = 12;
    /// PDB: `StartCliSessionWnpTokenJob::GET_RMS_INQUIRY`.
    pub const GET_RMS_INQUIRY: i32 = 13;
    /// PDB: `StartCliSessionWnpTokenJob::GET_GET_USER_PROMOTION_STATUS`.
    pub const GET_GET_USER_PROMOTION_STATUS: i32 = 14;
    /// PDB: `StartCliSessionWnpTokenJob::LOGIN_ACCOUNT`.
    pub const LOGIN_ACCOUNT: i32 = 15;
    /// PDB: `StartCliSessionWnpTokenJob::FIN`.
    pub const FIN: i32 = 16;

    /// LIFT: the first task of the job. The literal 8 is in `StartCliSessionWnpTokenJob::work` (0xd2530).
    pub const TASK_INIT: i32 = 8;
    /// LIFT: the response and expiry tasks of each NP step. The literals are in `work` (0xd2530).
    pub const TASK_CONSUME_TOKEN_RESPONSE: i32 = 34;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_CONSUME_TOKEN_EXPIRE: i32 = 35;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_SLOTS_RESPONSE: i32 = 39;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_SLOTS_EXPIRE: i32 = 40;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_CREATE_SLOTS_RESPONSE: i32 = 41;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_CREATE_SLOTS_EXPIRE: i32 = 42;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_SET_SLOT_DATA_RESPONSE: i32 = 43;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_SET_SLOT_DATA_EXPIRE: i32 = 44;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_PRESENCE_LOGIN_RESPONSE: i32 = 45;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_PRESENCE_LOGIN_EXPIRE: i32 = 46;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_USER_LAST_PRESENCES_RESPONSE: i32 = 72;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_USER_LAST_PRESENCES_EXPIRE: i32 = 73;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_ALL_GRADES_RESPONSE: i32 = 76;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_ALL_GRADES_EXPIRE: i32 = 77;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_GRADE_LEVEL_RESPONSE: i32 = 78;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_GRADE_LEVEL_EXPIRE: i32 = 79;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_USER_BANS_RESPONSE: i32 = 87;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_LIST_USER_BANS_EXPIRE: i32 = 88;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_RMS_INQUIRY_RESPONSE: i32 = 89;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_RMS_INQUIRY_EXPIRE: i32 = 90;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_USER_PROFILE_RESPONSE: i32 = 93;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_USER_PROFILE_EXPIRE: i32 = 94;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_GAME_TIME_RESPONSE: i32 = 95;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_GAME_TIME_EXPIRE: i32 = 96;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_USER_PROMOTION_STATUS_RESPONSE: i32 = 101;
    /// LIFT: see [`Self::TASK_CONSUME_TOKEN_RESPONSE`].
    pub const TASK_GET_USER_PROMOTION_STATUS_EXPIRE: i32 = 102;

    /// PDB: `StartCliSessionWnpTokenJob::StartCliSessionWnpTokenJob` (LobbyDaemon 0xd23a0).
    ///
    /// LIFT: the C++ constructor sets `_lgate` to null, and `init` (a `LIFT_STUB`) sets it. The Rust job gets the
    /// gate here, because the gate is not a pointer.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel) -> Self {
        Self {
            lgate,
            clikey: 0,
            nptoken: Id128::ZERO,
            portal_account_id: Id128::ZERO,
            game_account_id: Id128::ZERO,
            user_id: Id128::ZERO,
            game_account_name: String::new(),
            user_name: String::new(),
            activity_status: 0,
            activity_slot_id: Id128::ZERO,
            last_get_user_promotion_status_target_type: 0,
            last_get_user_promotion_status_promotion_id: 0,
            time_based_promotion_ids: [0; 2],
        }
    }

    /// PDB: `StartCliSessionWnpTokenJob::work` (LobbyDaemon 0xd2530).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        // Each NP step: task 0 sends the request, then the response task or the expiry task ends the wait.
        let steps: [(i32, i32, i32, Step); 13] = [
            (
                Self::CONSUME_TOKEN,
                Self::TASK_CONSUME_TOKEN_RESPONSE,
                Self::TASK_CONSUME_TOKEN_EXPIRE,
                Step::ConsumeToken,
            ),
            (
                Self::CHECK_ACTIVITY_LIST_USER_LAST_PRESENCES,
                Self::TASK_LIST_USER_LAST_PRESENCES_RESPONSE,
                Self::TASK_LIST_USER_LAST_PRESENCES_EXPIRE,
                Step::ListUserLastPresences,
            ),
            (
                Self::CHECK_ACTIVITY_LIST_SLOTS,
                Self::TASK_LIST_SLOTS_RESPONSE,
                Self::TASK_LIST_SLOTS_EXPIRE,
                Step::ListSlots,
            ),
            (
                Self::CHECK_ACTIVITY_CREATE_SLOTS,
                Self::TASK_CREATE_SLOTS_RESPONSE,
                Self::TASK_CREATE_SLOTS_EXPIRE,
                Step::CreateSlots,
            ),
            (
                Self::CHECK_ACTIVITY_SET_SLOT_DATA,
                Self::TASK_SET_SLOT_DATA_RESPONSE,
                Self::TASK_SET_SLOT_DATA_EXPIRE,
                Step::SetSlotData,
            ),
            (
                Self::PRESENCE_LOGIN,
                Self::TASK_PRESENCE_LOGIN_RESPONSE,
                Self::TASK_PRESENCE_LOGIN_EXPIRE,
                Step::PresenceLogin,
            ),
            (
                Self::GET_USER_PROFILE,
                Self::TASK_GET_USER_PROFILE_RESPONSE,
                Self::TASK_GET_USER_PROFILE_EXPIRE,
                Step::GetUserProfile,
            ),
            (
                Self::GET_GAME_TIME,
                Self::TASK_GET_GAME_TIME_RESPONSE,
                Self::TASK_GET_GAME_TIME_EXPIRE,
                Step::GetGameTime,
            ),
            (
                Self::GET_GRADE_LEVEL,
                Self::TASK_GET_GRADE_LEVEL_RESPONSE,
                Self::TASK_GET_GRADE_LEVEL_EXPIRE,
                Step::GetGradeLevel,
            ),
            (
                Self::LIST_ALL_GRADES,
                Self::TASK_LIST_ALL_GRADES_RESPONSE,
                Self::TASK_LIST_ALL_GRADES_EXPIRE,
                Step::ListAllGrades,
            ),
            (
                Self::GET_CONTENT_BAN,
                Self::TASK_LIST_USER_BANS_RESPONSE,
                Self::TASK_LIST_USER_BANS_EXPIRE,
                Step::ListUserBans,
            ),
            (
                Self::GET_RMS_INQUIRY,
                Self::TASK_GET_RMS_INQUIRY_RESPONSE,
                Self::TASK_GET_RMS_INQUIRY_EXPIRE,
                Step::GetRmsInquiry,
            ),
            (
                Self::GET_GET_USER_PROMOTION_STATUS,
                Self::TASK_GET_USER_PROMOTION_STATUS_RESPONSE,
                Self::TASK_GET_USER_PROMOTION_STATUS_EXPIRE,
                Step::GetUserPromotionStatus,
            ),
        ];
        for (state, response, expire, step) in steps {
            if job.state != state {
                continue;
            }
            if task == 0 {
                result = self.request(step, job, owner, env);
            } else if task == response {
                result = self.response(step, job, owner, env, param.clone());
                task = 0;
            } else if task == expire {
                result = self.expire(step, job, owner, env);
                task = 0;
            }
        }
        if job.state == Self::LOGIN_ACCOUNT && task == 0 {
            return self.login_account(job, owner);
        }
        result
    }

    /// PDB: `StartCliSessionWnpTokenJob::init` (LobbyDaemon 0xd2840).
    ///
    /// ❓ `LIFT_STUB` in the lift. The body builds a `LobbyGatePresence`.
    fn init(&mut self, job: &LobbyJob, owner: &CliSession) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], init not lifted",
            gate_wid = self.lgate.wid
        );
        false
    }

    /// PDB: `StartCliSessionWnpTokenJob::loginAccount` (LobbyDaemon 0xdb950).
    ///
    /// ❓ The lift has the body, but it needs `CliSession::login`, `CliSession::loadDB` and the
    /// `GameTimeScheduler`. They are not ported.
    fn login_account(&mut self, job: &LobbyJob, owner: &CliSession) -> bool {
        job_log!(error, job, owner, "[job], login account not ported");
        false
    }

    // LIFT: the fail tail of the steps. No PDB name.
    fn fail(&self, owner: &mut CliSession, env: &mut Env<'_, '_>, reason: LobbyLobbyGateFailReason) {
        self.lgate
            .send_start_session_with_np_token_fail(env.cx, owner.clikey, reason);
        owner.state = CliState::S6_0;
        owner.finalize(env);
    }

    // LIFT: the "np game-service channel not available" branch of the request functions. No PDB name.
    fn no_channel(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], np game-service channel not available");
        self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        false
    }

    // LIFT: the "activity status must not be normal" check of `createSlotsReq` and `setSlotDataReq`. No PDB name.
    fn check_activity_status(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if self.activity_status != 0 {
            return true;
        }
        job_log!(
            error,
            job,
            owner,
            "== CRASH == [job], in this step, activity status must not be normal."
        );
        self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        false
    }

    /// LIFT: the request function of one step. The tail of each request is the same.
    fn request(&mut self, step: Step, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        match step {
            Step::ConsumeToken => self.consume_token(job, owner, env),
            Step::ListUserLastPresences => self.list_user_last_presences_req(job, owner, env),
            Step::ListSlots => self.list_slots_req(job, owner, env),
            Step::CreateSlots => self.create_slots_req(job, owner, env),
            Step::SetSlotData => self.set_slot_data_req(job, owner, env),
            Step::PresenceLogin => self.presence_login_req(job, owner, env),
            Step::GetUserProfile => self.get_user_profile_req(job, owner, env),
            Step::GetGameTime
            | Step::GetGradeLevel
            | Step::ListAllGrades
            | Step::ListUserBans
            | Step::GetRmsInquiry
            | Step::GetUserPromotionStatus => not_lifted(job, owner, step, "request"),
        }
    }

    /// LIFT: the response function of one step.
    fn response(
        &mut self,
        step: Step,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        match step {
            Step::SetSlotData => self.set_slot_data_response(job, owner, env, param),
            _ => not_lifted(job, owner, step, "response"),
        }
    }

    /// LIFT: the expiry function of one step.
    fn expire(
        &mut self,
        step: Step,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        match step {
            Step::ConsumeToken => self.consume_token_expire(job, owner, env),
            Step::ListUserLastPresences => self.list_user_last_presences_expire(job, owner, env),
            Step::ListSlots => self.list_slots_expire(job, owner, env),
            Step::CreateSlots => self.create_slots_expire(job, owner, env),
            Step::SetSlotData => self.set_slot_data_expire(job, owner, env),
            Step::PresenceLogin => self.presence_login_expire(job, owner, env),
            _ => not_lifted(job, owner, step, "expire"),
        }
    }

    // LIFT: the tail of the expiry functions. No PDB name.
    fn expired(&self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::consumeTokenExpire` (LobbyDaemon 0xd3bc0).
    fn consume_token_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], consume game-token expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::listUserLastPresencesExpire` (LobbyDaemon 0xd46c0).
    fn list_user_last_presences_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], list user last presences expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::listSlotsExpire` (LobbyDaemon 0xd5190).
    fn list_slots_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], list slots expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::createSlotsExpire` (LobbyDaemon 0xd5db0).
    fn create_slots_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], create slots expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::setSlotDataExpire` (LobbyDaemon 0xd66b0).
    fn set_slot_data_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], set slot data expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::presenceLoginExpire` (LobbyDaemon 0xd74a0).
    fn presence_login_expire(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], presence login expired");
        self.expired(job, owner, env)
    }

    /// PDB: `StartCliSessionWnpTokenJob::consumeToken` (LobbyDaemon 0xd31e0).
    fn consume_token(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            job_log!(
                error,
                job,
                owner,
                "== CRASH == [job], game-service channel unavailable"
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_CONSUME_TOKEN_EXPIRE);
        if !env.np.send_request_consume_game_token(
            env.cx,
            Some(t),
            self.portal_account_id,
            self.nptoken,
            owner.ipv4,
        ) {
            job_log!(
                error,
                job,
                owner,
                "[job], send request consume game token fail; unsent"
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::listUserLastPresencesReq` (LobbyDaemon 0xd3ce0).
    fn list_user_last_presences_req(
        &mut self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_LIST_USER_LAST_PRESENCES_EXPIRE);
        if !env
            .np
            .send_request_list_user_last_presences(env.cx, Some(t), self.user_id)
        {
            job_log!(
                error,
                job,
                owner,
                "[job], send request list user last presences fail; unsent"
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], send request list user last presences ok"
        );
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::listSlotsReq` (LobbyDaemon 0xd47e0).
    fn list_slots_req(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_LIST_SLOTS_EXPIRE);
        if !env
            .np
            .send_request_slot_list_slots(env.cx, Some(t), self.user_id, "activity")
        {
            job_log!(error, job, owner, "[job], send request list slots fail; unsent");
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(debug, job, owner, "[job], send request list slots ok");
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::createSlotsReq` (LobbyDaemon 0xd52b0).
    ///
    /// LIFT: the C++ reads the game code from `BnsCommonConfig::Config->_npGameCode`. The Rust code reads the NP
    /// part of the config, which has the same value.
    fn create_slots_req(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !self.check_activity_status(job, owner, env) {
            return false;
        }
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let game_code = env.config.np.as_ref().map_or("", |np| np.game_code.as_str());
        let tkey = format!("/bns/{game_code}/lobby/{}", self.user_id);
        let t = NpLobbyJobTransaction::set(job, Self::TASK_CREATE_SLOTS_EXPIRE);
        if !env.np.send_request_slot_create_activity_slots(
            env.cx,
            Some(t),
            self.user_id,
            self.activity_status,
            &tkey,
        ) {
            job_log!(
                error,
                job,
                owner,
                "[job], send request create slots fail; unsent",
                activity_status = self.activity_status
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(debug, job, owner, "[job], send request create slots ok");
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::setSlotDataReq` (LobbyDaemon 0xd5ed0).
    fn set_slot_data_req(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !self.check_activity_status(job, owner, env) {
            return false;
        }
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_SET_SLOT_DATA_EXPIRE);
        if !env.np.send_request_slot_set_activity_slot_data(
            env.cx,
            Some(t),
            self.user_id,
            self.activity_slot_id,
            self.activity_status,
        ) {
            job_log!(
                error,
                job,
                owner,
                "[job], send request set slot data fail; unsent",
                activity_status = self.activity_status
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(debug, job, owner, "[job], send request set slot data ok");
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::setSlotDataResponse` (LobbyDaemon 0xd62b0).
    fn set_slot_data_response(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], response set slot data recv");
        if owner.state != CliState::S1_2 {
            job_log!(error, job, owner, "[job], not INIT.verify state");
            self.lgate.send_start_session_with_np_token_fail(
                env.cx,
                owner.clikey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        // LIFT: the C++ reads the parameter with no null check. A task with no message is a fail response here.
        let TaskParam::Np(res) = param else {
            job_log!(error, job, owner, "== CRASH == [job], invalid parameter");
            self.fail(
                owner,
                env,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED,
            );
            return false;
        };
        if res.is_success() {
            job_log!(
                debug,
                job,
                owner,
                "[job], response set slot data",
                np_tid = res.txn_id,
                cmd = res.command.0,
                r#type = res.message_type as u32,
                status_code = res.status_code,
                reason = res.reason_text(),
                error_code = res.error_code
            );
            job.transit(Self::PRESENCE_LOGIN);
            return true;
        }
        job_log!(
            error,
            job,
            owner,
            "[job], set slot data failed",
            np_tid = res.txn_id,
            cmd = res.command.0,
            r#type = res.message_type as u32,
            status_code = res.status_code,
            reason = res.reason_text(),
            error_code = res.error_code
        );
        self.fail(
            owner,
            env,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED,
        );
        false
    }

    /// PDB: `StartCliSessionWnpTokenJob::presenceLoginReq` (LobbyDaemon 0xd67d0).
    fn presence_login_req(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_PRESENCE_LOGIN_EXPIRE);
        if !env.np.send_request_presence_login(
            env.cx,
            Some(t),
            &self.game_account_name,
            &self.user_name,
            self.game_account_id,
            owner.ipv4,
        ) {
            job_log!(
                error,
                job,
                owner,
                "[job], send request presence login fail; unsent"
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(debug, job, owner, "[job], send request presence login ok");
        true
    }

    /// PDB: `StartCliSessionWnpTokenJob::getUserProfileReq` (LobbyDaemon 0xd75c0).
    fn get_user_profile_req(
        &mut self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            return self.no_channel(job, owner, env);
        }
        let t = NpLobbyJobTransaction::set(job, Self::TASK_GET_USER_PROFILE_EXPIRE);
        if !env
            .np
            .send_request_profile_get_user_profile(env.cx, Some(t), self.game_account_id)
        {
            job_log!(
                error,
                job,
                owner,
                "[job], send request profile get user profile; unsent"
            );
            self.fail(owner, env, LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], send request profile get user profile ok"
        );
        true
    }
}

/// LIFT: the NP steps of the job. No PDB name. The C++ `work` has one `if` block for each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    ConsumeToken,
    ListUserLastPresences,
    ListSlots,
    CreateSlots,
    SetSlotData,
    PresenceLogin,
    GetUserProfile,
    GetGameTime,
    GetGradeLevel,
    ListAllGrades,
    ListUserBans,
    GetRmsInquiry,
    GetUserPromotionStatus,
}

/// LIFT: a step function that is `LIFT_STUB` in the lift. ❓ The response functions of all steps except
/// `setSlotDataResponse`, `getUserProfileExpire`, and all functions of the game-time, grade, content-ban, RMS and
/// promotion steps.
fn not_lifted(job: &LobbyJob, owner: &CliSession, step: Step, part: &'static str) -> bool {
    job_log!(
        error,
        job,
        owner,
        "[job], step not lifted",
        step = format!("{step:?}"),
        part = part
    );
    false
}
