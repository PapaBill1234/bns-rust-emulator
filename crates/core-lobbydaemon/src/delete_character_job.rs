//! The deletion of a character. C++ file: `DeleteCharacterJob.cpp`.
//!
//! LIFT: the C++ calls `LobbyDB` in a step and waits. The Rust job sends the call as a job and waits for the
//! result in a LIFT task (1000 and up). The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves.
//!
//! LIFT: the gate send functions (`SendDeleteCharacterOk`, `SendDeleteCharacterFail`) are in the scope of the
//! card ld-session. This module makes the `proto::lobby_lobby_gate` packets and calls [`LobbyGateChannel::send`].
//!
//! The account inventory step uses the real link (`Env::acciv`) with the job transaction `_tran`. The answer comes
//! from the handlers of `account_inventory_lobby_packet_handler.rs`. The expire task comes from the transaction
//! manager of the channel.
//!
//! LIFT: the gamed send of the C++ also uses `_tran` (task 110). The gamed stand-in has no transaction timer, so
//! it does not take `_tran`, and no task 110 comes.

use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateDeleteCharacterFail, LobbyLobbyGateDeleteCharacterOk, LobbyLobbyGateFailReason as Reason,
};

use crate::Env;
use crate::character::{Character, ClientState};
use crate::character_ops::ErrCode;
use crate::character_seam::{
    CharacterSeam, GamedChannel, call_lobby_db, client_state_code, get_character_in_slot,
    query_lobby_service, remove_character,
};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_db_call::DbOutcome;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{NpLobbyJobTransaction, NpMessageBody, ResponseSecondPasswordGetStatus};
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `DeleteCharacterReqParam`. The parameter of task 11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteCharacterReqParam {
    /// PDB: `lgate`.
    pub lgate: Option<LobbyGateChannel>,
    /// PDB: `slotid`.
    pub slotid: Id128,
}

/// PDB: `DeleteCharacterOkParam`. The parameter of task 108.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteCharacterOkParam {
    /// PDB: `level`.
    pub level: i16,
}

/// PDB: `StsMsgLib::_StsMsgResponseSecondPasswordGetStatus::EBLOCKSTATUS_BLOCKED`.
const EBLOCKSTATUS_BLOCKED: i32 = 1;

/// LIFT: the NP error code of `checkSecondPasswordStatusResponse` (0x46760) for "the account does not use a
/// second password". The literal 3333 is in the function.
const NP_ERROR_SECOND_PASSWORD_NOT_USED: i32 = 3333;

/// LIFT: the `LobbyDB` call that the job waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// `Character::TryDeletion` in `deleteReq`.
    TryDeletion,
    /// `Character::CancelDeletion` in `deleteReq`, after the gamed send fails.
    CancelDeletionUnsent,
    /// `Character::CancelDeletion` in `deleteFail`, with the gamed reason.
    CancelDeletionFail(i16),
    /// `Character::FinishDeletion` in `directDelete` or `scheduleDelete`, with `remain`.
    FinishDeletion(i32),
}

/// PDB: `DeleteCharacterJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct DeleteCharacterJob {
    /// LIFT: the parts of the daemon that are not ported. See [`CharacterSeam`].
    seam: CharacterSeam,
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_tran`.
    ///
    /// LIFT: the C++ makes `_tran` in `init`. The Rust job holds it from the start.
    tran: LobbyJobTransaction,
    // LIFT: no `_acciv` field. `init` checks `Env::acciv` where the C++ sets `_acciv`, and `getCharacterGoodsReq`
    // (0x47710) uses `Env::acciv` where the C++ uses `_acciv`.
    /// PDB: `_slotid`.
    slotid: Id128,
    /// PDB: `_level`.
    level: i16,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

impl DeleteCharacterJob {
    /// PDB: `DeleteCharacterJob::_def` (LobbyDaemon 0x201d30).
    ///
    /// PDB: `DeleteCharacterJob::GetDefinition` (LobbyDaemon 0x45040).
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 6,
        fin: Self::FIN,
        desc: "DeleteCharacterJob",
    };

    /// PDB: `DeleteCharacterJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `DeleteCharacterJob::CHECK_SECOND_PASSWORD_STATUS`.
    pub const CHECK_SECOND_PASSWORD_STATUS: i32 = 1;
    /// PDB: `DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED`.
    pub const CHECK_SECOND_PASSWORD_VERIFIED: i32 = 2;
    /// PDB: `DeleteCharacterJob::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS`.
    pub const CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS: i32 = 3;
    /// PDB: `DeleteCharacterJob::TRY_DELETION`.
    pub const TRY_DELETION: i32 = 4;
    /// PDB: `DeleteCharacterJob::DIRECT_DELETION`.
    pub const DIRECT_DELETION: i32 = 5;
    /// PDB: `DeleteCharacterJob::SCHEDULE_DELETION`.
    pub const SCHEDULE_DELETION: i32 = 6;
    /// PDB: `DeleteCharacterJob::FIN`.
    pub const FIN: i32 = 7;

    /// LIFT: `TASK_DELETE_CHARACTER_REQ`. The literal 11 is in `work` (0x45240).
    pub const TASK_INIT: i32 = 11;
    /// LIFT: the NP second password status response. The literal 62 is in `work`.
    pub const TASK_SECOND_PASSWORD_STATUS_RESPONSE: i32 = 62;
    /// LIFT: the NP second password status expire. The literal 63 is in `work` and `checkSecondPasswordStatus`.
    pub const TASK_SECOND_PASSWORD_STATUS_EXPIRE: i32 = 63;
    /// LIFT: the NP second password verified response. The literal 64 is in `work`.
    pub const TASK_SECOND_PASSWORD_VERIFIED_RESPONSE: i32 = 64;
    /// LIFT: the NP second password verified expire. The literal 65 is in `work` and
    /// `checkSecondPasswordVerified`.
    pub const TASK_SECOND_PASSWORD_VERIFIED_EXPIRE: i32 = 65;
    /// LIFT: the character goods count ok. The literal 168 is in `work`.
    pub const TASK_GET_CHARACTER_GOODS_COUNT_OK: i32 = 168;
    /// LIFT: the character goods count fail. The literal 169 is in `work`.
    pub const TASK_GET_CHARACTER_GOODS_COUNT_FAIL: i32 = 169;
    /// LIFT: the character goods count expire. The literal 170 is in `work` and `getCharacterGoodsReq`.
    pub const TASK_GET_CHARACTER_GOODS_COUNT_EXPIRE: i32 = 170;
    /// LIFT: `TASK_DELETE_CHARACTER_OK`. The literal 108 is in `work`.
    pub const TASK_DELETE_CHARACTER_OK: i32 = 108;
    /// LIFT: `TASK_DELETE_CHARACTER_FAIL`. The literal 109 is in `work`.
    pub const TASK_DELETE_CHARACTER_FAIL: i32 = 109;
    /// LIFT: `TASK_DELETE_CHARACTER_EXPIRE`. The literal 110 is in `work` and `deleteReq`.
    pub const TASK_DELETE_CHARACTER_EXPIRE: i32 = 110;
    /// LIFT: the result of `LobbyDB::TryCharacterDeletion`. No C++ task.
    pub const TASK_TRY_DELETION_DONE: i32 = 1000;
    /// LIFT: the result of `LobbyDB::CancelCharacterDeletion`. No C++ task.
    pub const TASK_CANCEL_DELETION_DONE: i32 = 1001;
    /// LIFT: the result of `LobbyDB::FinishCharacterDeletion`. No C++ task.
    pub const TASK_FINISH_DELETION_DONE: i32 = 1002;

    /// PDB: `DeleteCharacterJob::DeleteCharacterJob` (LobbyDaemon 0x45120).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyLobbyGate_DeleteCharacterReq not ported"
        )
    )]
    pub(crate) const fn new(seam: CharacterSeam) -> Self {
        Self {
            seam,
            lgate: None,
            gamed: None,
            tran: LobbyJobTransaction::EMPTY,
            slotid: Id128::ZERO,
            level: 0,
            pending: None,
        }
    }

    /// PDB: `DeleteCharacterJob::work` (LobbyDaemon 0x45240).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type does nothing, and `LobbyJob::execute` ends the job.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        mut param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            let req = match std::mem::replace(&mut param, TaskParam::None) {
                TaskParam::DeleteCharacterReq(req) => Some(req),
                _ => None,
            };
            result = self.init(job, owner, env, req);
            task = 0;
        }
        if job.state == Self::CHECK_SECOND_PASSWORD_STATUS {
            match task {
                0 => result = self.check_second_password_status(job, owner, env),
                Self::TASK_SECOND_PASSWORD_STATUS_RESPONSE => {
                    let param = std::mem::replace(&mut param, TaskParam::None);
                    result = self.check_second_password_status_response(job, owner, env, param);
                    task = 0;
                }
                Self::TASK_SECOND_PASSWORD_STATUS_EXPIRE => {
                    result = self.check_second_password_status_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::CHECK_SECOND_PASSWORD_VERIFIED {
            match task {
                0 => result = self.check_second_password_verified(job, owner, env),
                Self::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE => {
                    let param = std::mem::replace(&mut param, TaskParam::None);
                    result = self.check_second_password_verified_response(job, owner, env, param);
                    task = 0;
                }
                Self::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE => {
                    result = self.check_second_password_verified_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS {
            match task {
                0 => result = self.get_character_goods_req(job, owner, env),
                Self::TASK_GET_CHARACTER_GOODS_COUNT_OK => {
                    let param = std::mem::replace(&mut param, TaskParam::None);
                    result = self.get_character_goods_count_ok(job, owner, env, param);
                    task = 0;
                }
                Self::TASK_GET_CHARACTER_GOODS_COUNT_FAIL => {
                    let param = std::mem::replace(&mut param, TaskParam::None);
                    result = self.get_character_goods_count_fail(job, owner, env, param);
                    task = 0;
                }
                Self::TASK_GET_CHARACTER_GOODS_COUNT_EXPIRE => {
                    result = self.get_character_goods_count_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::TRY_DELETION {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.delete_req(job, owner, env),
                (Self::TASK_TRY_DELETION_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::TryDeletion) =>
                {
                    result = self.delete_req_done(job, owner, env, outcome);
                    task = 0;
                }
                (Self::TASK_CANCEL_DELETION_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::CancelDeletionUnsent) =>
                {
                    result = self.delete_req_cancel_done(job, owner, env, outcome);
                    task = 0;
                }
                (Self::TASK_CANCEL_DELETION_DONE, TaskParam::Db(outcome))
                    if matches!(self.pending, Some(Pending::CancelDeletionFail(_))) =>
                {
                    result = self.delete_fail_done(job, owner, env, outcome);
                    task = 0;
                }
                (Self::TASK_DELETE_CHARACTER_OK, param) => {
                    result = self.delete_ok(job, owner, param);
                    task = 0;
                }
                (Self::TASK_DELETE_CHARACTER_FAIL, param) => {
                    let reason = match param {
                        TaskParam::Short(reason) => Some(reason),
                        _ => None,
                    };
                    result = self.delete_fail(job, owner, env, reason);
                    task = 0;
                }
                (Self::TASK_DELETE_CHARACTER_EXPIRE, _) => {
                    result = self.delete_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::DIRECT_DELETION {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.direct_delete(job, owner, env),
                (Self::TASK_FINISH_DELETION_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::FinishDeletion(0)) =>
                {
                    result = self.direct_delete_done(job, owner, env, outcome);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::SCHEDULE_DELETION {
            return match (task, param) {
                (0, _) => self.schedule_delete(job, owner, env),
                (Self::TASK_FINISH_DELETION_DONE, TaskParam::Db(outcome))
                    if matches!(self.pending, Some(Pending::FinishDeletion(_))) =>
                {
                    self.schedule_delete_done(job, owner, env, outcome)
                }
                _ => result,
            };
        }
        result
    }

    /// PDB: `DeleteCharacterJob::init` (LobbyDaemon 0x453a0).
    fn init(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: Option<Box<DeleteCharacterReqParam>>,
    ) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session not in lobby");
            job.transit(Self::FIN);
            return true;
        }
        let Some(req) = param else {
            job_log!(error, job, owner, "== CRASH == [job], invalid task parameter");
            job.transit(Self::FIN);
            return true;
        };
        let gate_wid = req.lgate.map_or(0, |g| g.wid);
        if req.lgate.is_none() || req.slotid.is_zero() {
            job_log!(
                error,
                job,
                owner,
                "[job], invalid parameter",
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER);
        }
        let Some(pc) = get_character_in_slot(owner, &req.slotid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], no such character",
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT,
            );
        };
        if query_lobby_service(owner, pc).is_some() {
            job_log!(
                error,
                job,
                owner,
                "[job], pc in service-entry",
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY);
        }
        let wid = pc.db.belonging_world;
        let Some(world) = self.seam.game_world_registry.get(wid) else {
            job_log!(
                error,
                job,
                owner,
                "[job], world not registered",
                wid = wid,
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        };
        if let Err(error) = world.permit_character_management(owner, false) {
            job_log!(
                error,
                job,
                owner,
                "[job], world denied",
                error = error.0,
                wid = wid,
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(job, owner, env, &req, permit_fail_reason(error));
        }
        self.gamed = self.seam.gamedchmgr.acquire(wid);
        if self.gamed.is_none() {
            job_log!(
                error,
                job,
                owner,
                "[job], world not available",
                wid = wid,
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        }
        if self.seam.config.checks_character_goods()
            && !(env.acciv.is_available() && env.acciv.is_connected())
        {
            job_log!(
                error,
                job,
                owner,
                "[job], account-inventory not available",
                wid = wid,
                gate_wid = gate_wid,
                slot_id = tracing::field::display(req.slotid)
            );
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
        }
        self.lgate = req.lgate;
        self.slotid = req.slotid;
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            gate_wid = gate_wid,
            slot_id = tracing::field::display(req.slotid)
        );
        let next = if self.seam.config.enable_second_password {
            Self::CHECK_SECOND_PASSWORD_STATUS
        } else {
            self.after_second_password()
        };
        job.transit(next);
        true
    }

    /// The fail branches of `DeleteCharacterJob::init` (0x453a0): a fail send with `CLIENTSTATE_UNKNOWN` and
    /// `transit(FIN)`.
    fn init_fail(
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        req: &DeleteCharacterReqParam,
        reason: Reason,
    ) -> bool {
        send_fail(
            req.lgate,
            env,
            owner.clikey,
            &req.slotid,
            ClientState::CLIENTSTATE_UNKNOWN,
            reason,
        );
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the state after the second password check. The C++ repeats the test inline.
    const fn after_second_password(&self) -> i32 {
        if self.seam.config.checks_character_goods() {
            Self::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS
        } else {
            Self::TRY_DELETION
        }
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordStatus` (LobbyDaemon 0x46440).
    ///
    /// PARITY: the C++ returns false and does not transit. `LobbyJob::execute` then transits to FIN.
    fn check_second_password_status(
        &self,
        job: &LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            job_log!(error, job, owner, "[job], channel not available");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
            return false;
        }
        let tran = Some(NpLobbyJobTransaction::set(
            job,
            Self::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
        ));
        if !env.np.send_request_second_password_get_status(
            env.cx,
            tran,
            owner.acb.userid,
            self.seam.config.second_password_type,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
            return false;
        }
        job_log!(debug, job, owner, "[job], get status sent");
        true
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordStatusResponse` (LobbyDaemon 0x46760).
    fn check_second_password_status_response(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], get status response recv");
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        let TaskParam::Np(msg) = param else {
            // BUG(fixed): 0x46760: the C++ does not check the param for null and reads a null pointer. Fix: the job
            // ends with no send. Client sees: diff (no answer; the C++ daemon stops).
            return false;
        };
        // LIFT: a message with no `_StsMsgResponseSecondPasswordGetStatus` body reads as the zero struct.
        let res = if let NpMessageBody::SecondPasswordGetStatus(res) = msg.body {
            res
        } else {
            ResponseSecondPasswordGetStatus::default()
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], get status response recv",
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        let reason = if msg.is_success() {
            if res.action_mask & 1 == 0 {
                job_log!(debug, job, owner, "[job], character lock disabled");
                job.transit(self.after_second_password());
                return true;
            }
            if res.block_status != EBLOCKSTATUS_BLOCKED {
                job.transit(Self::CHECK_SECOND_PASSWORD_VERIFIED);
                return true;
            }
            job_log!(error, job, owner, "[job], in block", until = res.blocked_until);
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_BLOCKED
        } else {
            if msg.error_code == NP_ERROR_SECOND_PASSWORD_NOT_USED {
                job_log!(debug, job, owner, "[job], not use second-password");
                job.transit(self.after_second_password());
                return true;
            }
            job_log!(
                error,
                job,
                owner,
                "[job], unknown error-code",
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.send_fail(env, owner, ClientState::CLIENTSTATE_UNKNOWN, reason);
        false
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordStatusExpire` (LobbyDaemon 0x46d20).
    fn check_second_password_status_expire(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], get status expired");
        self.expire(job, owner, env, false)
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordVerified` (LobbyDaemon 0x46ed0).
    ///
    /// PARITY: the C++ returns false and does not transit. `LobbyJob::execute` then transits to FIN.
    fn check_second_password_verified(
        &self,
        job: &LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            job_log!(error, job, owner, "[job], channel not available");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
            return false;
        }
        let tran = Some(NpLobbyJobTransaction::set(
            job,
            Self::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
        ));
        if !env.np.send_request_second_password_is_verified(
            env.cx,
            tran,
            owner.acb.userid,
            self.seam.config.second_password_type,
            0,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
            return false;
        }
        job_log!(debug, job, owner, "[job], req sent");
        true
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordVerifiedResponse` (LobbyDaemon 0x47200).
    fn check_second_password_verified_response(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], invalid parameter");
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
            return false;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], recv response",
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        if !msg.is_success() {
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                verified_fail_reason(msg.error_code),
            );
            return false;
        }
        job.transit(self.after_second_password());
        true
    }

    /// PDB: `DeleteCharacterJob::checkSecondPasswordVerifiedExpire` (LobbyDaemon 0x47560).
    fn check_second_password_verified_expire(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], expired");
        self.expire(job, owner, env, true)
    }

    /// LIFT: the common part of `checkSecondPasswordStatusExpire` (0x46d20) and
    /// `checkSecondPasswordVerifiedExpire` (0x47560). Only the log text of the state check is different. `verified`
    /// selects the text of `checkSecondPasswordVerifiedExpire`.
    fn expire(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>, verified: bool) -> bool {
        if owner.state != CliState::S2_0 {
            if verified {
                job_log!(error, job, owner, "[job], invalid session state");
            } else {
                job_log!(error, job, owner, "[job], invalid cli-session state");
            }
            self.send_fail(
                env,
                owner,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        self.fail_fin(
            job,
            owner,
            env,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
        )
    }

    /// PDB: `DeleteCharacterJob::getCharacterGoodsReq` (LobbyDaemon 0x47710).
    fn get_character_goods_req(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env);
        };
        let (wid, pcid, state) = (pc.db.belonging_world, pc.db.pcid, pc.get_client_state());
        let t = *self.tran.set(job, Self::TASK_GET_CHARACTER_GOODS_COUNT_EXPIRE);
        if !env
            .acciv
            .send_retrieve_character_goods_count_req(env.cx, Some(t), &owner.acb.id, pcid)
        {
            job_log!(
                error,
                job,
                owner,
                "[job], get character goods count req fail; unsent"
            );
            return self.fail_fin(
                job,
                owner,
                env,
                state,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], send get character goods count req ok",
            wid = wid,
            pcid = pcid
        );
        true
    }

    /// PDB: `DeleteCharacterJob::getCharacterGoodsCountOk` (LobbyDaemon 0x47ac0).
    fn get_character_goods_count_ok(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::CharacterGoodsCount {
            goods_count,
            taked_goods_count,
        } = param
        else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], ok recv",
            goods_count = goods_count,
            taked_goods_count = taked_goods_count
        );
        if goods_count > 0 || taked_goods_count > 0 {
            job_log!(
                error,
                job,
                owner,
                "[job], exist character goods",
                goods_count = goods_count,
                taked_goods_count = taked_goods_count
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_EXISTS_CHARACTER_GOODS,
            );
        }
        job.transit(Self::TRY_DELETION);
        true
    }

    /// PDB: `DeleteCharacterJob::getCharacterGoodsCountFail` (LobbyDaemon 0x47d80).
    fn get_character_goods_count_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::Short(acciv_reason) = param else {
            job_log!(error, job, owner, "[job], invalid param on fail ack");
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], get character goods count fail recv",
            acciv_reason = acciv_reason
        );
        let reason = if acciv_reason == 3 || acciv_reason == 5 {
            Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
        } else {
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.fail_fin(job, owner, env, ClientState::CLIENTSTATE_UNKNOWN, reason)
    }

    /// PDB: `DeleteCharacterJob::getCharacterGoodsCountExpire` (LobbyDaemon 0x47fa0).
    fn get_character_goods_count_expire(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], get character goods count expired");
        self.reply_expire(job, owner, env)
    }

    /// PDB: `DeleteCharacterJob::deleteReq` (LobbyDaemon 0x482b0). The part up to `LobbyDB::TryCharacterDeletion`.
    fn delete_req(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.no_such_character(job, owner, env);
        };
        if query_lobby_service(owner, pc).is_some() {
            job_log!(
                error,
                job,
                owner,
                "[job], pc in service-entry",
                slot_id = tracing::field::display(self.slotid)
            );
            return self.fail_fin(
                job,
                owner,
                env,
                ClientState::CLIENTSTATE_UNKNOWN,
                Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY,
            );
        }
        match pc.try_deletion() {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_TRY_DELETION_DONE, call);
                self.pending = Some(Pending::TryDeletion);
                true
            }
            Err(err) => {
                let (pcid, state) = (pc.db.pcid, pc.get_client_state());
                self.try_delete_fail(job, owner, env, err, pcid, state)
            }
        }
    }

    /// PDB: `DeleteCharacterJob::deleteReq` (LobbyDaemon 0x482b0). The part after `LobbyDB::TryCharacterDeletion`.
    fn delete_req_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "no such character" path.
            return self.no_such_character(job, owner, env);
        };
        let err = pc.try_deletion_done(outcome);
        let (wid, pcid, state) = (pc.db.belonging_world, pc.db.pcid, pc.get_client_state());
        if err != ErrCode::ERR_OK {
            return self.try_delete_fail(job, owner, env, err, pcid, state);
        }
        if !self.gamed.is_some_and(|g| {
            g.send_delete_character_req(
                env.cx,
                job.id,
                pcid,
                &owner.external_account_key,
                owner.ipv4.cast_signed(),
            )
        }) {
            job_log!(
                error,
                job,
                owner,
                "[job], send delete character req fail; deletion canceled",
                wid = wid,
                pcid = pcid
            );
            return self.cancel_unsent(job, owner, env);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], send delete character req ok",
            wid = wid,
            pcid = pcid
        );
        true
    }

    /// The `pc->CancelDeletion()` of `DeleteCharacterJob::deleteReq` (0x482b0) after the gamed send fails. The
    /// part up to `LobbyDB::CancelCharacterDeletion`.
    fn cancel_unsent(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.unsent_fail(job, owner, env, ClientState::CLIENTSTATE_UNKNOWN);
        };
        match pc.cancel_deletion() {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_CANCEL_DELETION_DONE, call);
                self.pending = Some(Pending::CancelDeletionUnsent);
                true
            }
            // PARITY: the C++ does not read the result of `CancelDeletion`.
            Err(_) => {
                let state = pc.get_client_state();
                self.unsent_fail(job, owner, env, state)
            }
        }
    }

    /// The `pc->CancelDeletion()` of `DeleteCharacterJob::deleteReq` (0x482b0) after the gamed send fails. The
    /// part after `LobbyDB::CancelCharacterDeletion`.
    fn delete_req_cancel_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then sends the reason with `CLIENTSTATE_UNKNOWN`.
            return self.unsent_fail(job, owner, env, ClientState::CLIENTSTATE_UNKNOWN);
        };
        // PARITY: the C++ does not read the result of `CancelDeletion`.
        pc.cancel_deletion_done(outcome);
        let state = pc.get_client_state();
        self.unsent_fail(job, owner, env, state)
    }

    /// The end of the "send delete character req fail" branch of `DeleteCharacterJob::deleteReq` (0x482b0).
    fn unsent_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        state: ClientState,
    ) -> bool {
        // The reason 138 comes from the disassembly (0x48689).
        self.fail_fin(
            job,
            owner,
            env,
            state,
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
        )
    }

    /// The "try delete pc fail" branch of `DeleteCharacterJob::deleteReq` (0x482b0).
    fn try_delete_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
        pcid: u64,
        state: ClientState,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], try delete pc fail",
            error = err.0,
            pcid = pcid
        );
        self.fail_fin(job, owner, env, state, try_delete_fail_reason(err))
    }

    /// PDB: `DeleteCharacterJob::deleteOk` (LobbyDaemon 0x48890).
    fn delete_ok(&mut self, job: &mut LobbyJob, owner: &CliSession, param: TaskParam<'_>) -> bool {
        let level = match param {
            TaskParam::DeleteCharacterOk(ok) => ok.level,
            _ => 0,
        };
        job_log!(debug, job, owner, "[job], delete ok recv", level = level);
        self.level = level;
        job.transit(if self.seam.config.wait_character_deletion {
            Self::SCHEDULE_DELETION
        } else {
            Self::DIRECT_DELETION
        });
        true
    }

    /// PDB: `DeleteCharacterJob::deleteFail` (LobbyDaemon 0x48a10). The part up to
    /// `LobbyDB::CancelCharacterDeletion`.
    fn delete_fail(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        reason: Option<i16>,
    ) -> bool {
        let reason = if let Some(reason) = reason {
            job_log!(error, job, owner, "[job], delete fail recv", reason = reason);
            reason
        } else {
            job_log!(
                error,
                job,
                owner,
                "== CRASH == [job], delete fail recv; invalid parameter"
            );
            1
        };
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.character_disappear(job, owner, env);
        };
        match pc.cancel_deletion() {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_CANCEL_DELETION_DONE, call);
                self.pending = Some(Pending::CancelDeletionFail(reason));
                true
            }
            Err(err) => {
                let (pcid, state) = (pc.db.pcid, pc.get_client_state());
                self.cancel_deletion_fail(job, owner, env, err, pcid, state)
            }
        }
    }

    /// PDB: `DeleteCharacterJob::deleteFail` (LobbyDaemon 0x48a10). The part after
    /// `LobbyDB::CancelCharacterDeletion`.
    fn delete_fail_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(Pending::CancelDeletionFail(reason)) = self.pending.take() else {
            return false;
        };
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "character disappear" path.
            return self.character_disappear(job, owner, env);
        };
        let err = pc.cancel_deletion_done(outcome);
        let (pcid, state) = (pc.db.pcid, pc.get_client_state());
        if err != ErrCode::ERR_OK {
            return self.cancel_deletion_fail(job, owner, env, err, pcid, state);
        }
        job_log!(debug, job, owner, "[job], cancel deletion ok", pcid = pcid);
        self.fail_fin(job, owner, env, state, delete_fail_reason(reason))
    }

    /// The "cancel deletion fail" branch of `DeleteCharacterJob::deleteFail` (0x48a10).
    fn cancel_deletion_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
        pcid: u64,
        state: ClientState,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], cancel deletion fail",
            error = err.0,
            pcid = pcid
        );
        self.fail_fin(job, owner, env, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// PDB: `DeleteCharacterJob::deleteExpire` (LobbyDaemon 0x49090).
    fn delete_expire(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], delete expired");
        self.reply_expire(job, owner, env)
    }

    /// LIFT: the common part of `getCharacterGoodsCountExpire` (0x47fa0) and `deleteExpire` (0x49090).
    fn reply_expire(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.character_disappear(job, owner, env);
        };
        let state = pc.get_client_state();
        self.fail_fin(job, owner, env, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// PDB: `DeleteCharacterJob::directDelete` (LobbyDaemon 0x493a0). The part up to
    /// `LobbyDB::FinishCharacterDeletion`.
    fn direct_delete(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.character_disappear(job, owner, env);
        };
        self.finish_deletion(job, owner, env, pc, 0)
    }

    /// PDB: `DeleteCharacterJob::directDelete` (LobbyDaemon 0x493a0). The part after
    /// `LobbyDB::FinishCharacterDeletion`.
    ///
    /// LIFT: the C++ frees the character by hand. Rust drops it in `remove_character`.
    fn direct_delete_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "character disappear" path.
            return self.character_disappear(job, owner, env);
        };
        let err = pc.finish_deletion_done(0, outcome);
        let (pcid, state) = (pc.db.pcid, pc.get_client_state());
        if err != ErrCode::ERR_OK {
            return self.finish_deletion_fail(job, owner, env, err, pcid, state);
        }
        remove_character(owner, pcid);
        job_log!(debug, job, owner, "[job], delete ok", pcid = pcid);
        self.send_ok(env, owner, 0, 0);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `DeleteCharacterJob::scheduleDelete` (LobbyDaemon 0x49770). The part up to
    /// `LobbyDB::FinishCharacterDeletion`.
    fn schedule_delete(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            return self.character_disappear(job, owner, env);
        };
        let config = &self.seam.config;
        let remain = if pc.db.jumping_character_state == 1
            || i32::from(self.level) < config.long_term_wait_character_deletion_criteria_level
        {
            config.short_term_wait_character_deletion_time
        } else {
            config.long_term_wait_character_deletion_time
        };
        self.finish_deletion(job, owner, env, pc, remain)
    }

    /// PDB: `DeleteCharacterJob::scheduleDelete` (LobbyDaemon 0x49770). The part after
    /// `LobbyDB::FinishCharacterDeletion`.
    fn schedule_delete_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(Pending::FinishDeletion(remain)) = self.pending.take() else {
            return false;
        };
        let Some(pc) = find_in_slot(owner, &self.slotid) else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "character disappear" path.
            return self.character_disappear(job, owner, env);
        };
        let err = pc.finish_deletion_done(remain, outcome);
        let (pcid, state) = (pc.db.pcid, pc.get_client_state());
        if err != ErrCode::ERR_OK {
            return self.finish_deletion_fail(job, owner, env, err, pcid, state);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], wait delete ok",
            remain = remain,
            pcid = pcid
        );
        self.send_ok(env, owner, 1, remain);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the `pc->FinishDeletion(remain)` call of `directDelete` (0x493a0) and `scheduleDelete` (0x49770). The
    /// part up to `LobbyDB::FinishCharacterDeletion`.
    fn finish_deletion(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        pc: &Character,
        remain: i32,
    ) -> bool {
        match pc.finish_deletion(remain) {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_FINISH_DELETION_DONE, call);
                self.pending = Some(Pending::FinishDeletion(remain));
                true
            }
            Err(err) => {
                let (pcid, state) = (pc.db.pcid, pc.get_client_state());
                self.finish_deletion_fail(job, owner, env, err, pcid, state)
            }
        }
    }

    /// The "finish deletion fail" branch of `directDelete` (0x493a0) and `scheduleDelete` (0x49770).
    fn finish_deletion_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
        pcid: u64,
        state: ClientState,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], finish deletion fail",
            error = err.0,
            pcid = pcid
        );
        self.fail_fin(job, owner, env, state, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// LIFT: the "no such character" branch. The C++ repeats it in `getCharacterGoodsReq` and `deleteReq`.
    fn no_such_character(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], no such character",
            slot_id = tracing::field::display(self.slotid)
        );
        self.fail_fin(
            job,
            owner,
            env,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT,
        )
    }

    /// LIFT: the "character disappear" branch. The C++ repeats it in the functions after `deleteReq`.
    fn character_disappear(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], character disappear",
            slot_id = tracing::field::display(self.slotid)
        );
        self.fail_fin(
            job,
            owner,
            env,
            ClientState::CLIENTSTATE_UNKNOWN,
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        )
    }

    /// LIFT: `_lgate->SendDeleteCharacterFail(_owner->_clikey, _slotid, state, reason)` and `transit(FIN)`.
    fn fail_fin(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        state: ClientState,
        reason: Reason,
    ) -> bool {
        self.send_fail(env, owner, state, reason);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: `_lgate->SendDeleteCharacterFail(_owner->_clikey, _slotid, state, reason)`.
    fn send_fail(&self, env: &mut Env<'_, '_>, owner: &CliSession, state: ClientState, reason: Reason) {
        send_fail(self.lgate, env, owner.clikey, &self.slotid, state, reason);
    }

    /// LIFT: the body of `LobbyGateChannel::SendDeleteCharacterOk` (card ld-session).
    fn send_ok(
        &self,
        env: &mut Env<'_, '_>,
        owner: &CliSession,
        delete_action_type: u8,
        delete_remain_time: i32,
    ) {
        if let Some(lgate) = self.lgate {
            lgate.send(
                env.cx,
                &LobbyLobbyGateDeleteCharacterOk {
                    cli_key: owner.clikey,
                    slot: self.slotid.0,
                    delete_action_type,
                    delete_remain_time,
                },
            );
        }
    }
}

/// LIFT: `CliSession::getCharacterInSlot` (inline in the PDB), for a change of the character.
fn find_in_slot<'a>(owner: &'a mut CliSession, slotid: &Id128) -> Option<&'a mut Character> {
    if slotid.is_zero() {
        return None;
    }
    owner.characters.iter_mut().find(|c| c.db.slotid == *slotid)
}

/// LIFT: the reason of the "world denied" branch of `DeleteCharacterJob::init` (0x453a0).
const fn permit_fail_reason(error: LobbyError) -> Reason {
    match error {
        LobbyError::LOBERR_GAMEWORLD_NOT_USABLE => {
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
        }
        LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED => {
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_DELETION_NOT_AVAILABLE
        }
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the reason of a NP fail in `DeleteCharacterJob::checkSecondPasswordVerifiedResponse` (0x47200).
const fn verified_fail_reason(error_code: i32) -> Reason {
    match error_code {
        0xD05 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_NOT_FOUND,
        0xD06 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_BLOCKED,
        0xD11 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_ACTION_DISABLED,
        0xD12 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_NOT_VERIFIED,
        _ => Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR,
    }
}

/// LIFT: the reason of the "try delete pc fail" branch of `DeleteCharacterJob::deleteReq` (0x482b0).
const fn try_delete_fail_reason(err: ErrCode) -> Reason {
    match err {
        ErrCode::ERR_BLOCKED => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_BLOCKED,
        ErrCode::ERR_STUCK => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_STUCK,
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the reason of the gamed fail in `DeleteCharacterJob::deleteFail` (0x48a10).
// ❓ The PDB has no names for the gamed reasons 28 to 32. Only IDA of the GameDaemon can name them.
const fn delete_fail_reason(reason: i16) -> Reason {
    match reason {
        28 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_GUILD_MEMBER,
        29 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_USING_ECONOMY_SERVICE,
        30 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_EXISTS_POST,
        31 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_CHALLENGE_PARTY_MEMBER,
        32 => Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_MENTORING_MEMBER,
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the body of `LobbyGateChannel::SendDeleteCharacterFail` (card ld-session).
fn send_fail(
    lgate: Option<LobbyGateChannel>,
    env: &mut Env<'_, '_>,
    clikey: u64,
    slotid: &Id128,
    state: ClientState,
    reason: Reason,
) {
    if let Some(lgate) = lgate {
        lgate.send(
            env.cx,
            &LobbyLobbyGateDeleteCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code: client_state_code(state),
                reason,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use bloodlib::string_util::Id128;
    use contract::Event;
    use proto::account_inventory_lobby::{
        AccountInventoryLobbyRetrieveCharacterGoodsCountOk,
        AccountInventoryLobbyRetrieveCharacterGoodsCountReq,
    };
    use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as Reason;

    use super::*;
    use crate::account_inventory_channel::{ACCOUNT_INVENTORY_TICK_TIMER, AccountInventoryLink};
    use crate::character::CharacterState;
    use crate::character_seam::testing::{
        acciv_session, acciv_tran_count, assert_gamed_sent, db, deny_world, exec, link_daemon, np_daemon,
        np_request, owner, seam, start,
    };
    use crate::character_seam::{GameWorldRegistry, GamedChannelManager};
    use crate::cli_session_table::CliSessionTable;
    use crate::lobby_db_call::{DbOut, LobbyDbCall};
    use crate::lobby_job::CliSessionJobKind;
    use crate::np_service_channel::{self as np, NpLink, NpMessage, NpRequestBody};
    use crate::tests::{H, Rec, at_gate, config, daemon, drive, feed_packet, gate, lgate, seed, send};
    use crate::tests_np::{receive, response};
    use contract::Command as _;

    const PCID: u64 = 0x100;
    const UNKNOWN: u8 = 0;
    const USUAL: u8 = 1;
    const WAIT: u8 = 2;
    const STUCK: u8 = 3;
    /// The job id of [`run`].
    const RUN_ID: u64 = 7;

    fn slot() -> Id128 {
        Id128::from_halves(PCID, 0x51)
    }

    /// The `_acb._userid` of the session. It is not the same as `_acb._id`.
    fn user() -> Id128 {
        Id128::from_halves(0x5553_4552, 0x0001)
    }

    fn req() -> DeleteCharacterReqParam {
        DeleteCharacterReqParam {
            lgate: Some(lgate()),
            slotid: slot(),
        }
    }

    fn kind(seam: CharacterSeam) -> CliSessionJobKind {
        CliSessionJobKind::DeleteCharacter(Box::new(DeleteCharacterJob::new(seam)))
    }

    fn fail_at(clikey: u64, slotid: Id128, state_code: u8, reason: Reason) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateDeleteCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                state_code,
                reason,
            },
        )
    }

    fn fail(clikey: u64, state_code: u8, reason: Reason) -> Rec {
        fail_at(clikey, slot(), state_code, reason)
    }

    fn ok(clikey: u64, delete_action_type: u8, delete_remain_time: i32) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateDeleteCharacterOk {
                cli_key: clikey,
                slot: slot().0,
                delete_action_type,
                delete_remain_time,
            },
        )
    }

    fn try_call(clikey: u64, jobid: u64) -> Rec {
        db(
            clikey,
            jobid,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            LobbyDbCall::TryCharacterDeletion { pcid: PCID },
        )
    }

    fn cancel_call(clikey: u64, jobid: u64) -> Rec {
        db(
            clikey,
            jobid,
            DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
            LobbyDbCall::CancelCharacterDeletion { pcid: PCID },
        )
    }

    fn finish_call(clikey: u64, jobid: u64, remain: i32) -> Rec {
        db(
            clikey,
            jobid,
            DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
            LobbyDbCall::FinishCharacterDeletion { pcid: PCID, remain },
        )
    }

    fn waits(h: &H, jobid: u64) -> Option<i32> {
        h.service.job_mgr.find(jobid).map(|j| j.base.state)
    }

    fn pc(h: &mut H, clikey: u64) -> Option<&mut Character> {
        owner(h, clikey).characters.iter_mut().find(|c| c.db.pcid == PCID)
    }

    fn pc_state(h: &mut H, clikey: u64) -> Option<CharacterState> {
        pc(h, clikey).map(|c| c.db.state)
    }

    fn set_pc_state(h: &mut H, clikey: u64, state: CharacterState) {
        if let Some(c) = pc(h, clikey) {
            c.db.state = state;
        }
    }

    fn remove_pc(h: &mut H, clikey: u64) {
        owner(h, clikey).characters.retain(|c| c.db.pcid != PCID);
    }

    /// A seam with the character goods check.
    fn goods_seam() -> CharacterSeam {
        let mut s = seam();
        s.config.use_account_inventory = true;
        s.config.check_character_goods_for_character_deletion = true;
        s
    }

    /// A seam with the second password check.
    fn second_password_seam() -> CharacterSeam {
        let mut s = seam();
        s.config.enable_second_password = true;
        s
    }

    /// A lobby session on `h`. Starts the job with `r`.
    fn begin_on(mut h: H, s: CharacterSeam, r: DeleteCharacterReqParam) -> (H, u64, u64, Vec<Rec>) {
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        owner(&mut h, clikey).acb.userid = user();
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(s),
            DeleteCharacterJob::TASK_INIT,
            TaskParam::DeleteCharacterReq(Box::new(r)),
        );
        (h, clikey, jobid, rec)
    }

    /// A daemon with connected NP and account inventory links and a lobby session. Starts the job with `r`.
    fn begin_with(s: CharacterSeam, r: DeleteCharacterReqParam) -> (H, u64, u64, Vec<Rec>) {
        begin_on(link_daemon(Some(true), Some(true)), s, r)
    }

    fn begin(s: CharacterSeam) -> (H, u64, u64, Vec<Rec>) {
        begin_with(s, req())
    }

    /// A job with the fields that `init` sets.
    fn ready(s: CharacterSeam) -> DeleteCharacterJob {
        let mut j = DeleteCharacterJob::new(s);
        j.lgate = Some(lgate());
        j.slotid = slot();
        j.gamed = j.seam.gamedchmgr.acquire(1101);
        j
    }

    /// Runs `f` on `job` in `state`, out of the job manager. Returns the result, the new state and the actions.
    fn run(
        h: &mut H,
        clikey: u64,
        job: &mut DeleteCharacterJob,
        state: i32,
        f: impl FnOnce(&mut DeleteCharacterJob, &mut LobbyJob, &mut CliSession, &mut Env<'_, '_>) -> bool,
    ) -> (bool, i32, Vec<Rec>) {
        let ((result, state), rec) = drive(h, |d, cx| {
            let CliSessionTable { sessions, index } = &mut d.clisessions;
            let mut env = Env {
                acciv: AccountInventoryLink::new(
                    &mut d.acciv,
                    d.config.character.use_account_inventory,
                    d.shard.id,
                ),
                cx,
                config: &d.config,
                index,
                gates: &d.lgatechmgr,
                world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
                np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
            };
            let owner = sessions
                .get_mut(&clikey)
                .unwrap_or_else(|| unreachable!("the session exists"));
            let mut base = LobbyJob {
                id: RUN_ID,
                state,
                last_state: 0,
                def: &DeleteCharacterJob::DEF,
            };
            let result = f(job, &mut base, owner, &mut env);
            (result, base.state)
        });
        (result, state, rec)
    }

    /// Runs `work` with `task` on `job` in `state`.
    fn run_work(
        h: &mut H,
        clikey: u64,
        job: &mut DeleteCharacterJob,
        state: i32,
        task: i32,
        param: TaskParam<'_>,
    ) -> (bool, i32, Vec<Rec>) {
        run(h, clikey, job, state, |j, base, owner, env| {
            j.work(base, owner, env, task, param)
        })
    }

    /// A job that waits for the result of `TryCharacterDeletion`.
    fn at_try(s: CharacterSeam) -> (H, u64, u64) {
        let (h, clikey, jobid, rec) = begin(s);
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
        (h, clikey, jobid)
    }

    /// A job that waits for the game world (the character is in `IN_TRY_DELETE`).
    fn at_gamed(s: CharacterSeam) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_try(s);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_gamed_sent(&rec, proto::lobby_game::LobbyGameDeleteCharacterReq::CMD);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_TRY_DELETE));
        (h, clikey, jobid)
    }

    /// A job that waits for the result of `FinishCharacterDeletion`.
    fn at_finish(s: CharacterSeam, level: i16, remain: i32) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_gamed(s);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_OK,
            TaskParam::DeleteCharacterOk(DeleteCharacterOkParam { level }),
        );
        assert_eq!(rec, vec![finish_call(clikey, jobid, remain)]);
        (h, clikey, jobid)
    }

    /// A direct deletion (no wait) that waits for the result of `FinishCharacterDeletion`.
    fn at_direct() -> (H, u64, u64) {
        let mut s = seam();
        s.config.wait_character_deletion = false;
        let (h, clikey, jobid) = at_finish(s, 45, 0);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::DIRECT_DELETION));
        (h, clikey, jobid)
    }

    /// A scheduled deletion that waits for the result of `FinishCharacterDeletion`.
    fn at_schedule() -> (H, u64, u64) {
        let (h, clikey, jobid) = at_finish(seam(), 45, 86400);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::SCHEDULE_DELETION));
        (h, clikey, jobid)
    }

    /// A job that waits for the result of `CancelCharacterDeletion` after a gamed fail with `reason`.
    fn at_cancel_fail(reason: TaskParam<'_>) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_gamed(seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_FAIL,
            reason,
        );
        assert_eq!(rec, vec![cancel_call(clikey, jobid)]);
        (h, clikey, jobid)
    }

    /// A job that waits for the NP second password status. Gives the transaction id of the request.
    fn at_status_txn(s: CharacterSeam) -> (H, u64, u64, u32) {
        let (h, clikey, jobid, rec) = begin(s);
        let (request, tran) = np_request(&h, &rec, np::COMMON_SECONDPWD_GET_STATUS);
        assert_eq!(
            request.3,
            Some(NpRequestBody::SecondPasswordGetStatus {
                user_id: user(),
                r#type: 3,
            })
        );
        assert_eq!(
            tran,
            Some(NpLobbyJobTransaction {
                jobid,
                state: DeleteCharacterJob::CHECK_SECOND_PASSWORD_STATUS,
                task: DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
            })
        );
        assert_eq!(
            waits(&h, jobid),
            Some(DeleteCharacterJob::CHECK_SECOND_PASSWORD_STATUS)
        );
        (h, clikey, jobid, request.1)
    }

    /// A job that waits for the NP second password status.
    fn at_status(s: CharacterSeam) -> (H, u64, u64) {
        let (h, clikey, jobid, _) = at_status_txn(s);
        (h, clikey, jobid)
    }

    /// The NP answer to the status request.
    fn status(
        status_code: u32,
        reason: Option<&str>,
        error_code: i32,
        block_status: i32,
        action_mask: u64,
    ) -> NpMessage {
        NpMessage {
            status_code,
            reason: reason.map(str::to_owned),
            error_code,
            body: NpMessageBody::SecondPasswordGetStatus(ResponseSecondPasswordGetStatus {
                block_status,
                blocked_until: 99,
                action_mask,
                ..ResponseSecondPasswordGetStatus::default()
            }),
            ..response(np::COMMON_SECONDPWD_GET_STATUS)
        }
    }

    /// The NP answer to the verified request.
    fn verified(status_code: u32, error_code: i32) -> NpMessage {
        NpMessage {
            status_code,
            error_code,
            ..response(np::SRV_SECONDPWD_IS_VERIFIED)
        }
    }

    /// Checks the verified request in `rec`. Gives its transaction id.
    fn verified_request(h: &H, rec: &[Rec], jobid: u64) -> u32 {
        let (request, tran) = np_request(h, rec, np::SRV_SECONDPWD_IS_VERIFIED);
        assert_eq!(
            request.3,
            Some(NpRequestBody::SecondPasswordIsVerified {
                user_id: user(),
                r#type: 3,
                action_index: 0,
            })
        );
        assert_eq!(
            tran,
            Some(NpLobbyJobTransaction {
                jobid,
                state: DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED,
                task: DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
            })
        );
        request.1
    }

    /// A job that waits for the NP second password verified answer.
    fn at_verified() -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_status(second_password_seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&status(200, None, 0, 0, 1)),
        );
        let _ = verified_request(&h, &rec, jobid);
        assert_eq!(
            waits(&h, jobid),
            Some(DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED)
        );
        (h, clikey, jobid)
    }

    /// The request of `getCharacterGoodsReq` (0x47710) for the job `jobid`.
    fn goods_req(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let account = owner(h, clikey).acb.id.0;
        send(
            acciv_session(),
            &AccountInventoryLobbyRetrieveCharacterGoodsCountReq {
                tid: jobid,
                account,
                character_id: PCID,
            },
        )
    }

    /// A job that waits for the character goods count.
    fn at_goods() -> (H, u64, u64) {
        let (mut h, clikey, jobid, rec) = begin(goods_seam());
        assert_eq!(rec, vec![goods_req(&mut h, clikey, jobid)]);
        assert_eq!(
            waits(&h, jobid),
            Some(DeleteCharacterJob::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS)
        );
        assert_eq!(acciv_tran_count(&h), 1);
        (h, clikey, jobid)
    }

    // init

    #[test]
    fn init_session_not_in_lobby_ends_with_no_send() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S3_1, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam()),
            DeleteCharacterJob::TASK_INIT,
            TaskParam::DeleteCharacterReq(Box::new(req())),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_invalid_task_parameter_ends_with_no_send() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam()),
            DeleteCharacterJob::TASK_INIT,
            TaskParam::None,
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_gate_ends_with_no_send() {
        let r = DeleteCharacterReqParam { lgate: None, ..req() };
        let (h, _, jobid, rec) = begin_with(seam(), r);
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_zero_slot_sends_invalid_parameter() {
        let r = DeleteCharacterReqParam {
            slotid: Id128::ZERO,
            ..req()
        };
        let (h, clikey, jobid, rec) = begin_with(seam(), r);
        assert_eq!(
            rec,
            vec![fail_at(
                clikey,
                Id128::ZERO,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_PARAMETER
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_such_character_sends_invalid_slot() {
        let other = Id128::from_halves(0x999, 0x51);
        let r = DeleteCharacterReqParam {
            slotid: other,
            ..req()
        };
        let (h, clikey, jobid, rec) = begin_with(seam(), r);
        assert_eq!(
            rec,
            vec![fail_at(
                clikey,
                other,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_service_entry_does_not_block_with_the_stand_in() {
        // ❓ The stand-in `query_lobby_service` gives `None`. The "pc in service-entry" branch (reason 9) is not
        // reachable until the overrides of `LobbyService::IsServiceTarget` are known.
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        owner(&mut h, clikey)
            .service_entries
            .push(crate::lobby_service::tests::entry(1, 1));
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam()),
            DeleteCharacterJob::TASK_INIT,
            TaskParam::DeleteCharacterReq(Box::new(req())),
        );
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
    }

    #[test]
    fn init_world_not_registered_sends_world_not_available() {
        let mut s = seam();
        s.game_world_registry = GameWorldRegistry::new();
        let (h, clikey, jobid, rec) = begin(s);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_world_denied_maps_each_error() {
        for (error, reason) in [
            (
                LobbyError::LOBERR_GAMEWORLD_NOT_USABLE,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            ),
            (
                LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_DELETION_NOT_AVAILABLE,
            ),
        ] {
            let mut s = seam();
            deny_world(&mut s, error);
            let (h, clikey, jobid, rec) = begin(s);
            assert_eq!(rec, vec![fail(clikey, UNKNOWN, reason)], "{error:?}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_no_gamed_sends_world_not_available() {
        let mut s = seam();
        s.gamedchmgr = GamedChannelManager::new();
        let (h, clikey, jobid, rec) = begin(s);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_no_account_inventory_sends_service_not_available() {
        // No channel, and a channel with no session.
        for acciv in [None, Some(false)] {
            let (h, clikey, jobid, rec) = begin_on(link_daemon(Some(true), acciv), goods_seam(), req());
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    UNKNOWN,
                    Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
                )],
                "{acciv:?}"
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_no_account_inventory_is_ok_without_goods_check() {
        let (h, clikey, jobid, rec) = begin_on(link_daemon(Some(true), None), seam(), req());
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
    }

    #[test]
    fn init_goes_to_each_next_state() {
        at_status(second_password_seam());
        at_goods();
        at_try(seam());
    }

    // checkSecondPasswordStatus

    #[test]
    fn status_no_channel_sends_service_not_available() {
        let (h, clikey, jobid, rec) = begin_on(daemon(&config()), second_password_seam(), req());
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn status_send_fail_sends_service_not_available() {
        // The NP session is not up, so the send fails.
        let (h, clikey, jobid, rec) = begin_on(np_daemon(false), second_password_seam(), req());
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // checkSecondPasswordStatusResponse

    #[test]
    fn status_response_not_in_lobby_sends_invalid_session_state() {
        let (mut h, clikey, jobid) = at_status(second_password_seam());
        owner(&mut h, clikey).state = CliState::S3_1;
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&status(200, None, 0, 0, 0)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn status_response_no_parameter_ends_with_no_send() {
        let (mut h, _, jobid) = at_status(second_password_seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::None,
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn status_response_lock_disabled_goes_on() {
        // A message with no status body reads as the zero struct: the action mask is 0.
        let no_body = NpMessage {
            body: NpMessageBody::None,
            ..status(200, None, 0, 1, 1)
        };
        for p in [
            status(200, None, 0, 1, 2),
            status(400, Some("sUcCeSs"), 0, 1, 0),
            no_body,
        ] {
            let (mut h, clikey, jobid) = at_status(second_password_seam());
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
                TaskParam::Np(&p),
            );
            assert_eq!(rec, vec![try_call(clikey, jobid)]);
            assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
        }
    }

    #[test]
    fn status_response_not_blocked_checks_verified() {
        at_verified();
    }

    #[test]
    fn status_response_blocked_sends_second_password_blocked() {
        let (mut h, clikey, jobid) = at_status(second_password_seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&status(200, None, 0, EBLOCKSTATUS_BLOCKED, 1)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_BLOCKED
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn status_response_not_used_goes_on() {
        let mut s = second_password_seam();
        s.config.use_account_inventory = true;
        s.config.check_character_goods_for_character_deletion = true;
        let (mut h, clikey, jobid) = at_status(s);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
            TaskParam::Np(&status(500, None, NP_ERROR_SECOND_PASSWORD_NOT_USED, 0, 1)),
        );
        assert_eq!(rec, vec![goods_req(&mut h, clikey, jobid)]);
        assert_eq!(
            waits(&h, jobid),
            Some(DeleteCharacterJob::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS)
        );
    }

    #[test]
    fn status_response_unknown_error_sends_system_error() {
        // A status 400 with a null reason is not a success.
        for p in [status(500, None, 1, 0, 1), status(400, None, 0, 0, 0)] {
            let (mut h, clikey, jobid) = at_status(second_password_seam());
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_RESPONSE,
                TaskParam::Np(&p),
            );
            assert_eq!(
                rec,
                vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // checkSecondPasswordStatusExpire

    #[test]
    fn status_expire_not_in_lobby_sends_invalid_session_state() {
        let (mut h, clikey, jobid) = at_status(second_password_seam());
        owner(&mut h, clikey).state = CliState::S3_1;
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn status_expire_sends_service_not_available() {
        let (mut h, clikey, jobid) = at_status(second_password_seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // checkSecondPasswordVerified

    #[test]
    fn verified_no_channel_or_send_fail_sends_service_not_available() {
        // No NP link, then an NP link with no session (the send fails).
        for mut h in [daemon(&config()), np_daemon(false)] {
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            let mut job = ready(second_password_seam());
            let (result, state, rec) = run_work(
                &mut h,
                clikey,
                &mut job,
                DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED,
                0,
                TaskParam::None,
            );
            assert!(!result);
            assert_eq!(state, DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED);
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    UNKNOWN,
                    Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
                )]
            );
        }
    }

    // checkSecondPasswordVerifiedResponse

    #[test]
    fn verified_response_not_in_lobby_sends_invalid_session_state() {
        let (mut h, clikey, jobid) = at_verified();
        owner(&mut h, clikey).state = CliState::S3_1;
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
            TaskParam::Np(&verified(200, 0)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn verified_response_no_parameter_sends_system_error() {
        let (mut h, clikey, jobid) = at_verified();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn verified_response_fail_maps_each_error_code() {
        for (code, reason) in [
            (
                0xD05,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_NOT_FOUND,
            ),
            (
                0xD06,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_BLOCKED,
            ),
            (
                0xD11,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_ACTION_DISABLED,
            ),
            (
                0xD12,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_SECOND_PASSWORD_NOT_VERIFIED,
            ),
            (1, Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR),
        ] {
            let (mut h, clikey, jobid) = at_verified();
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
                TaskParam::Np(&verified(500, code)),
            );
            assert_eq!(rec, vec![fail(clikey, UNKNOWN, reason)], "{code:#x}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn verified_response_ok_goes_on() {
        let (mut h, clikey, jobid) = at_verified();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_RESPONSE,
            TaskParam::Np(&verified(200, 0)),
        );
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
    }

    // checkSecondPasswordVerifiedExpire

    #[test]
    fn verified_expire_not_in_lobby_sends_invalid_session_state() {
        let (mut h, clikey, jobid) = at_verified();
        owner(&mut h, clikey).state = CliState::S3_1;
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn verified_expire_sends_service_not_available() {
        let (mut h, clikey, jobid) = at_verified();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // The NP answers through the NP message handlers

    #[test]
    fn np_answers_through_handlers_go_on_to_try_deletion() {
        let (mut h, clikey, jobid, txn) = at_status_txn(second_password_seam());
        // Task 62: `handle_common_second_password_get_status`.
        let rec = receive(
            &mut h,
            NpMessage {
                txn_id: txn,
                ..status(200, None, 0, 0, 1)
            },
        );
        let txn = verified_request(&h, &rec, jobid);
        assert_eq!(
            waits(&h, jobid),
            Some(DeleteCharacterJob::CHECK_SECOND_PASSWORD_VERIFIED)
        );
        // Task 64: `handle_srv_second_password_is_verified`.
        let rec = receive(
            &mut h,
            NpMessage {
                txn_id: txn,
                ..verified(200, 0)
            },
        );
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
    }

    // getCharacterGoodsReq

    #[test]
    fn goods_req_no_such_character_sends_invalid_slot() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        remove_pc(&mut h, clikey);
        let mut job = ready(goods_seam());
        let (result, state, rec) = run_work(
            &mut h,
            clikey,
            &mut job,
            DeleteCharacterJob::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS,
            0,
            TaskParam::None,
        );
        assert!(result);
        assert_eq!(state, DeleteCharacterJob::FIN);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT
            )]
        );
    }

    #[test]
    fn goods_req_unsent_sends_service_not_available() {
        // `init` saw a connected channel. The channel loses its session before the send.
        let mut h = link_daemon(Some(true), Some(false));
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let mut job = ready(goods_seam());
        let (result, state, rec) = run_work(
            &mut h,
            clikey,
            &mut job,
            DeleteCharacterJob::CHECK_ACCOUNT_INVENTORY_CHARACTER_GOODS,
            0,
            TaskParam::None,
        );
        assert!(result);
        assert_eq!(state, DeleteCharacterJob::FIN);
        assert_eq!(
            rec,
            vec![fail(clikey, USUAL, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
        );
        // The failed send removes its transaction.
        assert_eq!(acciv_tran_count(&h), 0);
    }

    // getCharacterGoodsCountOk

    #[test]
    fn goods_ok_no_parameter_sends_system_error() {
        let (mut h, clikey, jobid) = at_goods();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_OK,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn goods_ok_with_goods_sends_exists_character_goods() {
        for (goods_count, taked_goods_count) in [(1, 0), (0, 1)] {
            let (mut h, clikey, jobid) = at_goods();
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_OK,
                TaskParam::CharacterGoodsCount {
                    goods_count,
                    taked_goods_count,
                },
            );
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    UNKNOWN,
                    Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_EXISTS_CHARACTER_GOODS
                )]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn goods_ok_without_goods_goes_on() {
        let (mut h, clikey, jobid) = at_goods();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_OK,
            TaskParam::CharacterGoodsCount {
                goods_count: 0,
                taked_goods_count: 0,
            },
        );
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
        // The ok task takes the transaction out of the channel.
        assert_eq!(acciv_tran_count(&h), 0);
    }

    #[test]
    fn goods_ok_through_the_account_inventory_handler_goes_on() {
        let (mut h, clikey, jobid) = at_goods();
        // HandleAccountInventoryLobby_RetrieveCharacterGoodsCountOk gives task 168.
        let rec = feed_packet(
            &mut h,
            acciv_session(),
            &AccountInventoryLobbyRetrieveCharacterGoodsCountOk {
                tid: jobid,
                goods_count: 0,
                taked_goods_count: 0,
            },
        );
        assert_eq!(rec, vec![try_call(clikey, jobid)]);
        assert_eq!(waits(&h, jobid), Some(DeleteCharacterJob::TRY_DELETION));
        assert_eq!(acciv_tran_count(&h), 0);
    }

    // getCharacterGoodsCountFail

    #[test]
    fn goods_fail_maps_each_reason() {
        for (param, reason) in [
            (TaskParam::None, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (TaskParam::Short(3), Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
            (TaskParam::Short(5), Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE),
            (TaskParam::Short(4), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ] {
            let (mut h, clikey, jobid) = at_goods();
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_FAIL,
                param.clone(),
            );
            assert_eq!(rec, vec![fail(clikey, UNKNOWN, reason)], "{param:?}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // getCharacterGoodsCountExpire

    #[test]
    fn goods_expire_sends_system_error_with_the_character_state() {
        let (mut h, clikey, jobid) = at_goods();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, USUAL, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn goods_expire_through_the_tick_timer_sends_system_error() {
        let (mut h, clikey, jobid) = at_goods();
        let expired = fail(clikey, USUAL, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        h.advance(29_999);
        let rec = h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_TICK_TIMER,
        });
        assert!(!rec.contains(&expired));
        h.advance(1);
        // The expired transaction gives task 170.
        let rec = h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_TICK_TIMER,
        });
        assert!(rec.contains(&expired));
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(acciv_tran_count(&h), 0);
    }

    #[test]
    fn goods_expire_character_disappear_sends_system_error() {
        let (mut h, clikey, jobid) = at_goods();
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_GET_CHARACTER_GOODS_COUNT_EXPIRE,
            TaskParam::None,
        );
        assert_eq!(
            rec,
            vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // deleteReq

    #[test]
    fn delete_req_no_such_character_sends_invalid_slot() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        remove_pc(&mut h, clikey);
        let mut job = ready(seam());
        let (result, state, rec) = run_work(
            &mut h,
            clikey,
            &mut job,
            DeleteCharacterJob::TRY_DELETION,
            0,
            TaskParam::None,
        );
        assert!(result);
        assert_eq!(state, DeleteCharacterJob::FIN);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT
            )]
        );
    }

    #[test]
    fn delete_req_try_fail_maps_each_error() {
        for (block, state, code, reason) in [
            (
                true,
                CharacterState::IN_NORMAL,
                USUAL,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_BLOCKED,
            ),
            (
                false,
                CharacterState::IN_TRY_RESTORE,
                STUCK,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_STUCK,
            ),
            (
                false,
                CharacterState::IN_WAIT_DELETE,
                WAIT,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            ),
        ] {
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            set_pc_state(&mut h, clikey, state);
            if let Some(c) = pc(&mut h, clikey) {
                c.db.block = block;
            }
            let (jobid, rec) = start(
                &mut h,
                clikey,
                kind(seam()),
                DeleteCharacterJob::TASK_INIT,
                TaskParam::DeleteCharacterReq(Box::new(req())),
            );
            assert_eq!(rec, vec![fail(clikey, code, reason)], "{state:?}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn try_delete_fail_reason_maps_each_code() {
        assert_eq!(
            try_delete_fail_reason(ErrCode::ERR_BLOCKED),
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_BLOCKED
        );
        assert_eq!(
            try_delete_fail_reason(ErrCode::ERR_STUCK),
            Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_STUCK
        );
        assert_eq!(
            try_delete_fail_reason(ErrCode::ERR_DB_ERROR),
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        );
    }

    #[test]
    fn delete_req_db_fail_sends_system_error() {
        let (mut h, clikey, jobid) = at_try(seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            TaskParam::Db(Err(-1)),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, USUAL, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_NORMAL));
    }

    #[test]
    fn delete_req_done_character_gone_sends_invalid_slot() {
        let (mut h, clikey, jobid) = at_try(seam());
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_INVALID_SLOT
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn delete_req_sent_waits_for_the_game_world() {
        at_gamed(seam());
    }

    /// A gamed send fail: the job cancels the deletion. Returns the job that waits for the cancel.
    fn at_cancel_unsent() -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_try(seam());
        // An external key that is too long for the packet: the send fails.
        owner(&mut h, clikey).external_account_key = vec![0x31; 5000];
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![cancel_call(clikey, jobid)]);
        (h, clikey, jobid)
    }

    #[test]
    fn delete_req_unsent_cancel_sends_world_not_available() {
        for (outcome, code) in [(Ok(DbOut::None), USUAL), (Err(-1), STUCK)] {
            let (mut h, clikey, jobid) = at_cancel_unsent();
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
                TaskParam::Db(outcome),
            );
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    code,
                    Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
                )],
                "{outcome:?}"
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn delete_req_unsent_cancel_character_gone_sends_world_not_available() {
        let (mut h, clikey, jobid) = at_cancel_unsent();
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                UNKNOWN,
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn delete_req_no_gamed_cancels_the_deletion() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let mut job = ready(seam());
        job.gamed = None;
        job.pending = Some(Pending::TryDeletion);
        let (result, state, rec) = run_work(
            &mut h,
            clikey,
            &mut job,
            DeleteCharacterJob::TRY_DELETION,
            DeleteCharacterJob::TASK_TRY_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert!(result);
        assert_eq!(state, DeleteCharacterJob::TRY_DELETION);
        assert_eq!(rec, vec![cancel_call(clikey, RUN_ID)]);
        assert_eq!(job.pending, Some(Pending::CancelDeletionUnsent));
    }

    #[test]
    fn cancel_unsent_without_the_cancel_sends_world_not_available() {
        // The character is not in `IN_TRY_DELETE` (the cancel fails), or it is gone.
        for gone in [false, true] {
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            if gone {
                remove_pc(&mut h, clikey);
            }
            let mut job = ready(seam());
            let (result, state, rec) = run(
                &mut h,
                clikey,
                &mut job,
                DeleteCharacterJob::TRY_DELETION,
                |j, base, owner, env| j.cancel_unsent(base, owner, env),
            );
            assert!(result);
            assert_eq!(state, DeleteCharacterJob::FIN);
            let code = if gone { UNKNOWN } else { USUAL };
            assert_eq!(
                rec,
                vec![fail(
                    clikey,
                    code,
                    Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
                )],
                "gone {gone}"
            );
        }
    }

    // deleteOk, directDelete and scheduleDelete

    #[test]
    fn delete_ok_goes_to_direct_or_schedule() {
        at_direct();
        at_schedule();
    }

    #[test]
    fn schedule_delete_picks_the_wait_time() {
        // A low level or no parameter (level 0) gives the short wait.
        at_finish(seam(), 9, 600);
        let (mut h, clikey, jobid) = at_gamed(seam());
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_OK,
            TaskParam::None,
        );
        assert_eq!(rec, vec![finish_call(clikey, jobid, 600)]);
        // A jumping character gives the short wait at each level.
        let (mut h, clikey, jobid) = at_gamed(seam());
        if let Some(c) = pc(&mut h, clikey) {
            c.db.jumping_character_state = 1;
        }
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_OK,
            TaskParam::DeleteCharacterOk(DeleteCharacterOkParam { level: 45 }),
        );
        assert_eq!(rec, vec![finish_call(clikey, jobid, 600)]);
    }

    #[test]
    fn direct_delete_ok_removes_the_character() {
        let (mut h, clikey, jobid) = at_direct();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![ok(clikey, 0, 0)]);
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), None);
    }

    #[test]
    fn schedule_delete_ok_sends_the_wait_time() {
        let (mut h, clikey, jobid) = at_schedule();
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::Until(5000))),
        );
        assert_eq!(rec, vec![ok(clikey, 1, 86400)]);
        assert_eq!(waits(&h, jobid), None);
        assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_WAIT_DELETE));
        assert_eq!(pc(&mut h, clikey).map(|c| c.db.deletion_delay_time), Some(5000));
    }

    #[test]
    fn finish_db_fail_sends_system_error() {
        for (mut h, clikey, jobid) in [at_direct(), at_schedule()] {
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
                TaskParam::Db(Err(-1)),
            );
            assert_eq!(
                rec,
                vec![fail(clikey, STUCK, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn finish_done_character_gone_sends_system_error() {
        for (mut h, clikey, jobid) in [at_direct(), at_schedule()] {
            remove_pc(&mut h, clikey);
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(
                rec,
                vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn finish_first_half_fail_sends_system_error() {
        // The character is not in `IN_TRY_DELETE` (the finish fails), or it is gone.
        for state in [
            DeleteCharacterJob::DIRECT_DELETION,
            DeleteCharacterJob::SCHEDULE_DELETION,
        ] {
            for gone in [false, true] {
                let mut h = daemon(&config());
                let clikey = seed(&mut h, CliState::S2_0, at_gate());
                if gone {
                    remove_pc(&mut h, clikey);
                }
                let mut job = ready(seam());
                let (result, to, rec) = run_work(&mut h, clikey, &mut job, state, 0, TaskParam::None);
                assert!(result);
                assert_eq!(to, DeleteCharacterJob::FIN);
                let code = if gone { UNKNOWN } else { USUAL };
                assert_eq!(
                    rec,
                    vec![fail(clikey, code, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                    "state {state} gone {gone}"
                );
            }
        }
    }

    // deleteFail

    #[test]
    fn delete_fail_maps_each_reason() {
        for (param, reason) in [
            (
                TaskParam::Short(28),
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_GUILD_MEMBER,
            ),
            (
                TaskParam::Short(29),
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_USING_ECONOMY_SERVICE,
            ),
            (
                TaskParam::Short(30),
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_EXISTS_POST,
            ),
            (
                TaskParam::Short(31),
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_CHALLENGE_PARTY_MEMBER,
            ),
            (
                TaskParam::Short(32),
                Reason::LOBBYLOBBYGATE_DELETECHARACTERFAILREASON_MENTORING_MEMBER,
            ),
            (TaskParam::Short(27), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (TaskParam::None, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ] {
            let (mut h, clikey, jobid) = at_cancel_fail(param.clone());
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(rec, vec![fail(clikey, USUAL, reason)], "{param:?}");
            assert_eq!(waits(&h, jobid), None);
            assert_eq!(pc_state(&mut h, clikey), Some(CharacterState::IN_NORMAL));
        }
    }

    #[test]
    fn delete_fail_character_disappear_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(seam());
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_FAIL,
            TaskParam::Short(28),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn delete_fail_cancel_fail_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(seam());
        set_pc_state(&mut h, clikey, CharacterState::IN_NORMAL);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_DELETE_CHARACTER_FAIL,
            TaskParam::Short(28),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, USUAL, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn delete_fail_cancel_db_fail_sends_system_error() {
        let (mut h, clikey, jobid) = at_cancel_fail(TaskParam::Short(28));
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
            TaskParam::Db(Err(-1)),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, STUCK, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn delete_fail_cancel_done_character_gone_sends_system_error() {
        let (mut h, clikey, jobid) = at_cancel_fail(TaskParam::Short(28));
        remove_pc(&mut h, clikey);
        let rec = exec(
            &mut h,
            jobid,
            DeleteCharacterJob::TASK_CANCEL_DELETION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, UNKNOWN, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    // deleteExpire

    #[test]
    fn delete_expire_sends_system_error() {
        for gone in [false, true] {
            let (mut h, clikey, jobid) = at_gamed(seam());
            if gone {
                remove_pc(&mut h, clikey);
            }
            let rec = exec(
                &mut h,
                jobid,
                DeleteCharacterJob::TASK_DELETE_CHARACTER_EXPIRE,
                TaskParam::None,
            );
            let code = if gone { UNKNOWN } else { STUCK };
            assert_eq!(
                rec,
                vec![fail(clikey, code, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                "gone {gone}"
            );
            assert_eq!(waits(&h, jobid), None);
        }
    }

    // work

    #[test]
    fn work_other_task_ends_with_no_send() {
        // A task that the state does not know, or a `LobbyDB` result that the job does not wait for.
        for (task, param) in [
            (999, TaskParam::None),
            (
                DeleteCharacterJob::TASK_FINISH_DELETION_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            ),
        ] {
            let (mut h, _, jobid) = at_gamed(seam());
            let rec = exec(&mut h, jobid, task, param);
            assert_eq!(rec, vec![]);
            assert_eq!(waits(&h, jobid), None);
        }
    }
}
