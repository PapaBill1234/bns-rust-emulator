//! The try of a session at a lobby gate to enter a game world. C++ file: `TryEnterGameWorldJob.cpp`.
//!
//! LIFT: the C++ calls `LobbyDB` in `Character::FinishRestore` and waits. The Rust job sends the call as a job and
//! waits for the result in a LIFT task (1000). The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves.
//!
//! LIFT: the job has no `_tran`. The gamed port has no transaction timer, so the task 113 (restore expired) comes
//! only from the tests. The NP sends use [`NpLobbyJobTransaction`].

use bloodlib::string_util::Id128;
use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as Reason;

use crate::Env;
use crate::character::CharacterState;
use crate::character_ops::ErrCode;
use crate::character_seam::GamedChannel;
use crate::character_seam::{call_lobby_db, find_character, get_character_in_slot};
use crate::cli_session::CliSession;
use crate::lobby_db_call::DbOutcome;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{
    NpLobbyJobTransaction, NpMessageBody, ResponseSecondPasswordGetStatus, ResponseSlotGetSlot,
};

/// PDB: `StsMsgLib::_StsMsgResponseSecondPasswordGetStatus::EBLOCKSTATUS_BLOCKED`.
const EBLOCKSTATUS_BLOCKED: i32 = 1;

/// The NP error code "the account does not use a second password". The literal 3333 is in
/// `checkSecondPasswordStatusResponse` (0x7d400).
const NP_ERROR_SECOND_PASSWORD_NOT_USED: i32 = 3333;

/// PDB: `GameServiceLocation::ChargeApplyType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeApplyType(pub i32);

impl ChargeApplyType {
    /// PDB: `CHARGEAPPLYTYPE_INVALID`.
    pub const CHARGEAPPLYTYPE_INVALID: Self = Self(0);
    /// PDB: `CHARGEAPPLYTYPE_NEEDTOCHARGE`.
    pub const CHARGEAPPLYTYPE_NEEDTOCHARGE: Self = Self(1);
    /// PDB: `CHARGEAPPLYTYPE_TRIAL`.
    pub const CHARGEAPPLYTYPE_TRIAL: Self = Self(2);
    /// PDB: `CHARGEAPPLYTYPE_FREETOPLAY`.
    pub const CHARGEAPPLYTYPE_FREETOPLAY: Self = Self(3);
}

/// LIFT: the config keys that the job reads. The daemon holds one copy (`LobbyDaemon::try_enter_seam`,
/// [`TryEnterGameWorldSeam::from_config`]). The tests change it. No PDB name.
///
/// PARITY: the C++ reads the live config at each step. The job reads the copy that it got at its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TryEnterGameWorldSeam {
    /// PDB: `LobbyConfig::_enableSecondPassword` (`enable-second-password`).
    pub enable_second_password: bool,
    /// PDB: `LobbyConfig::_secondPasswordType` (`second-password-type`).
    pub second_password_type: i32,
    /// PDB: `LobbyConfig::_applyCharge` (`apply-charge`).
    pub apply_charge: bool,
    /// PDB: `LobbyConfig::_permitEnterWorldInChangeCharacterAppearance`
    /// (`permit-enter-world-in-change-character-appearance`).
    pub permit_enter_world_in_change_character_appearance: bool,
    /// PDB: `ContentsRuleConfig::GetEnablePlayWarrior`.
    pub enable_play_warrior: bool,
}

impl TryEnterGameWorldSeam {
    /// The C++ config defaults. Tests use it.
    pub const DEFAULT: Self = Self {
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        enable_second_password: false,
        second_password_type: 3,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        apply_charge: false,
        // `LobbyConfigDef.cpp`: DEFAULT_TRUE.
        permit_enter_world_in_change_character_appearance: true,
        // ❓ The daemon does not load `ContentsRuleConfig` (see `on_start_after_np`). The port uses false.
        enable_play_warrior: false,
    };

    /// The production value: the config keys of `config`.
    #[must_use]
    pub const fn from_config(config: &crate::Config) -> Self {
        Self {
            enable_second_password: config.character.enable_second_password,
            second_password_type: config.character.second_password_type,
            apply_charge: config.apply_charge,
            permit_enter_world_in_change_character_appearance: config
                .permit_enter_world_in_change_character_appearance,
            enable_play_warrior: Self::DEFAULT.enable_play_warrior,
        }
    }
}

/// LIFT: the `LobbyDB` call that the job waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// `Character::FinishRestore` in `restorePcOk` (false) or in `restorePcFail` with reason 35 (true).
    FinishRestore {
        /// True for `restorePcFail`: the character was already restored.
        already: bool,
    },
}

/// PDB: `TryEnterGameWorldJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct TryEnterGameWorldJob {
    /// LIFT: the config keys that the job reads. See [`TryEnterGameWorldSeam`].
    seam: TryEnterGameWorldSeam,
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_slotid`.
    slotid: Id128,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_belongingWorld`.
    belonging_world: i16,
    /// PDB: `_chargeApplyType`.
    charge_apply_type: ChargeApplyType,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

impl TryEnterGameWorldJob {
    /// PDB: `TryEnterGameWorldJob::_def` (LobbyDaemon 0x201930).
    /// PDB: `TryEnterGameWorldJob::GetDefinition` (LobbyDaemon 0x7b840) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 8,
        fin: Self::FIN,
        desc: "TryEnterGameWorldJob",
    };

    /// PDB: `TryEnterGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `TryEnterGameWorldJob::RESTORE_PC`.
    pub const RESTORE_PC: i32 = 1;
    /// PDB: `TryEnterGameWorldJob::CHECK_SECOND_PASSWORD_STATUS`.
    pub const CHECK_SECOND_PASSWORD_STATUS: i32 = 2;
    /// PDB: `TryEnterGameWorldJob::CHECK_SECOND_PASSWORD_VERIFIED`.
    pub const CHECK_SECOND_PASSWORD_VERIFIED: i32 = 3;
    /// PDB: `TryEnterGameWorldJob::GET_SLOT`.
    pub const GET_SLOT: i32 = 4;
    /// PDB: `TryEnterGameWorldJob::GET_CHARGE_INFO`.
    pub const GET_CHARGE_INFO: i32 = 5;
    /// PDB: `TryEnterGameWorldJob::TRY_ENTER_GAME_WORLD`.
    pub const TRY_ENTER_GAME_WORLD: i32 = 6;
    /// PDB: `TryEnterGameWorldJob::ISSUE_GAME_WORLD_TOKEN`.
    pub const ISSUE_GAME_WORLD_TOKEN: i32 = 7;
    /// PDB: `TryEnterGameWorldJob::FIN`.
    pub const FIN: i32 = 8;

    /// LIFT: `TASK_TRY_ENTER_GAME_WORLD`. The literal 13 is in `work` (0x7bb70) and in the gate handler (0xc48b0).
    pub const TASK_INIT: i32 = 13;
    /// LIFT: `TASK_RESTORE_CHARACTER_OK`. The literal 111 is in `work`.
    pub const TASK_RESTORE_CHARACTER_OK: i32 = 111;
    /// LIFT: `TASK_RESTORE_CHARACTER_FAIL`. The literal 112 is in `work`.
    pub const TASK_RESTORE_CHARACTER_FAIL: i32 = 112;
    /// LIFT: `TASK_RESTORE_CHARACTER_EXPIRE`. The literal 113 is in `work` and `restorePcReq`.
    pub const TASK_RESTORE_CHARACTER_EXPIRE: i32 = 113;
    /// LIFT: the second password status response. The literal 62 is in `work`.
    pub const TASK_SECOND_PASSWORD_STATUS_RESPONSE: i32 = 62;
    /// LIFT: the second password status expiry. The literal 63 is in `work` and `checkSecondPasswordStatus`.
    pub const TASK_SECOND_PASSWORD_STATUS_EXPIRE: i32 = 63;
    /// LIFT: the second password verified response. The literal 64 is in `work`.
    pub const TASK_SECOND_PASSWORD_VERIFIED_RESPONSE: i32 = 64;
    /// LIFT: the second password verified expiry. The literal 65 is in `work` and `checkSecondPasswordVerified`.
    pub const TASK_SECOND_PASSWORD_VERIFIED_EXPIRE: i32 = 65;
    /// LIFT: the get slot response. The literal 37 is in `work`.
    pub const TASK_GET_SLOT_RESPONSE: i32 = 37;
    /// LIFT: the get slot expiry. The literal 38 is in `work` and `requestGetSlot`.
    pub const TASK_GET_SLOT_EXPIRE: i32 = 38;
    /// LIFT: the charge info response. The literal 52 is in `work`.
    pub const TASK_CHARGE_INFO_RESPONSE: i32 = 52;
    /// LIFT: the charge info expiry. The literal 53 is in `work` and `requestChargeGetInfo`.
    pub const TASK_CHARGE_INFO_EXPIRE: i32 = 53;
    /// LIFT: the result of `LobbyDB::FinishCharacterRestoration`. No C++ task.
    pub const TASK_FINISH_RESTORE_DONE: i32 = 1000;

    /// PDB: `TryEnterGameWorldJob::TryEnterGameWorldJob` (LobbyDaemon 0x7b920).
    #[must_use]
    pub const fn new(seam: TryEnterGameWorldSeam) -> Self {
        Self {
            seam,
            lgate: None,
            gamed: None,
            slotid: Id128::ZERO,
            pcid: 0,
            belonging_world: 0,
            charge_apply_type: ChargeApplyType::CHARGEAPPLYTYPE_INVALID,
            pending: None,
        }
    }

    /// PDB: `TryEnterGameWorldJob::Initialize` (LobbyDaemon 0x7ba40).
    ///
    /// LIFT: the job has no owner before the start, so the log has no job and session fields.
    pub fn initialize(&mut self, lgate: Option<LobbyGateChannel>, slotid: Id128) -> bool {
        if lgate.is_some() && !slotid.is_zero() {
            self.lgate = lgate;
            self.slotid = slotid;
            return true;
        }
        tracing::error!(job_type = Self::DEF.r#type, "[job], invalid parameter");
        false
    }

    /// PDB: `TryEnterGameWorldJob::work` (LobbyDaemon 0x7bb70).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type takes the null-parameter path of the handler.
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
            result = self.init(job, owner, env);
            task = 0;
        }
        if job.state == Self::RESTORE_PC {
            match task {
                0 => result = self.restore_pc_req(job, owner, env),
                Self::TASK_RESTORE_CHARACTER_OK => {
                    result = self.restore_pc_ok(job, owner, env);
                    task = 0;
                }
                Self::TASK_RESTORE_CHARACTER_FAIL => {
                    let reason = if let TaskParam::Short(r) = &param {
                        Some(*r)
                    } else {
                        None
                    };
                    result = self.restore_pc_fail(job, owner, env, reason);
                    task = 0;
                }
                Self::TASK_RESTORE_CHARACTER_EXPIRE => {
                    result = self.restore_pc_expired(job, owner, env);
                    task = 0;
                }
                Self::TASK_FINISH_RESTORE_DONE => {
                    if let (Some(Pending::FinishRestore { already }), TaskParam::Db(outcome)) =
                        (self.pending, &param)
                    {
                        result = self.finish_restore_done(job, owner, env, *outcome, already);
                        task = 0;
                    }
                }
                _ => {}
            }
        }
        if job.state == Self::CHECK_SECOND_PASSWORD_STATUS {
            match task {
                0 => result = self.check_second_password_status(job, owner, env),
                Self::TASK_SECOND_PASSWORD_STATUS_RESPONSE => {
                    result = self.check_second_password_status_response(job, owner, env, &param);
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
                    result = self.check_second_password_verified_response(job, owner, env, &param);
                    task = 0;
                }
                Self::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE => {
                    result = self.check_second_password_verified_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::GET_SLOT {
            match task {
                0 => result = self.request_get_slot(job, owner, env),
                Self::TASK_GET_SLOT_RESPONSE => {
                    result = self.response_get_slot(job, owner, env, &param);
                    task = 0;
                }
                Self::TASK_GET_SLOT_EXPIRE => {
                    result = self.expire_get_slot(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::GET_CHARGE_INFO {
            match task {
                0 => result = self.request_charge_get_info(job, owner, env),
                // ❓ `responseChargeGetInfo` (0x7efd0) is a LIFT_STUB in the lift. It sets the charge apply type
                // from the charge info. Only IDA can give the body.
                Self::TASK_CHARGE_INFO_RESPONSE => {
                    result = self.not_ported(job, owner, env, "[job], charge get info response; not ported");
                    task = 0;
                }
                // ❓ `expireChargeGetInfo` (0x7fa60) is a LIFT_STUB in the lift. Only IDA can give the body.
                Self::TASK_CHARGE_INFO_EXPIRE => {
                    result = self.not_ported(job, owner, env, "[job], charge get info expired; not ported");
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::TRY_ENTER_GAME_WORLD && task == 0 {
            // ❓ `tryEnterGameWorld` (0x7fbf0) is a LIFT_STUB in the lift. Only IDA can give the body.
            result = self.not_ported(job, owner, env, "[job], try enter game world; not ported");
        }
        if job.state == Self::ISSUE_GAME_WORLD_TOKEN && task == 0 {
            // ❓ `issueGameWorldToken` (0x7ffe0) is a LIFT_STUB in the lift. It calls `LobbyTokenDesk::Issue`.
            return self.not_ported(job, owner, env, "[job], issue game world token; not ported");
        }
        result
    }

    /// LIFT: no PDB name. `_lgate->SendGetEnterWorldTokenFail(_owner->_clikey, reason)`. `Initialize` sets
    /// `_lgate`, so it is not null.
    fn send_fail(&self, env: &mut Env<'_, '_>, owner: &CliSession, reason: Reason) {
        if let Some(lgate) = self.lgate {
            let _ = lgate.send_get_enter_world_token_fail(env.cx, owner.clikey, reason);
        }
    }

    /// LIFT: no PDB name. The common fail path: `_owner->_state = kCssLobby`, then the fail send.
    fn lobby_fail(&self, owner: &mut CliSession, env: &mut Env<'_, '_>, reason: Reason) -> bool {
        owner.state = CliState::S2_0;
        self.send_fail(env, owner, reason);
        false
    }

    /// LIFT: the stand-in for the four LIFT_STUB functions (`responseChargeGetInfo`, `expireChargeGetInfo`,
    /// `tryEnterGameWorld`, `issueGameWorldToken`).
    ///
    /// ❓ Only IDA can give the bodies. The stand-in logs, puts the session back in the lobby, sends
    /// `GetEnterWorldTokenFail` with `LOBBYLOBBYGATE_SYSTEM_ERROR` and returns false, so the job ends. Thus no
    /// session stays in `kCssTryEnterWorld`.
    fn not_ported(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>, text: &str) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], not ported",
            step = text,
            pcid = self.pcid
        );
        self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// LIFT: no PDB name. The transit after a restore: `_isMobile` gives `TRY_ENTER_GAME_WORLD`, else
    /// `_enableSecondPassword` gives `CHECK_SECOND_PASSWORD_STATUS`, else `GET_SLOT`.
    const fn after_restore(&self, owner: &CliSession) -> i32 {
        if owner.is_mobile {
            Self::TRY_ENTER_GAME_WORLD
        } else {
            self.after_mobile_check()
        }
    }

    /// LIFT: no PDB name. `_enableSecondPassword ? CHECK_SECOND_PASSWORD_STATUS : GET_SLOT`.
    const fn after_mobile_check(&self) -> i32 {
        if self.seam.enable_second_password {
            Self::CHECK_SECOND_PASSWORD_STATUS
        } else {
            Self::GET_SLOT
        }
    }

    /// PDB: `TryEnterGameWorldJob::init` (LobbyDaemon 0x7bcf0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session is not in lobby");
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            return false;
        }
        let slot_id = tracing::field::display(self.slotid);
        let Some(pc) = get_character_in_slot(owner, &self.slotid) else {
            job_log!(error, job, owner, "[job], no such character", slot_id = slot_id);
            self.send_fail(
                env,
                owner,
                Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER,
            );
            return false;
        };
        if pc.db.job == 11 && !self.seam.enable_play_warrior {
            job_log!(
                error,
                job,
                owner,
                "[job], can not play warrior, check ContentsRuleConfig ",
                slot_id = slot_id
            );
            self.send_fail(
                env,
                owner,
                Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NOT_PLAYABLE_JOB,
            );
            return false;
        }
        let restore = pc.db.state == CharacterState::IN_TRY_RESTORE;
        if !restore {
            let error = pc.is_playable();
            if error != ErrCode::ERR_OK {
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], not playable character",
                    error = error.0,
                    pcid = pc.db.pcid
                );
                let reason = match error {
                    ErrCode::ERR_BLOCKED => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_BLOCKED,
                    ErrCode::ERR_STUCK => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_STUCK,
                    _ => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NOT_PLAYABLE_CHARACTER,
                };
                self.send_fail(env, owner, reason);
                return false;
            }
        }
        // ❓ `CliSession::queryLobbyService` gives `None` until IDA gives the `IsServiceTarget` bodies, so this
        // branch does not occur in the port.
        if owner.query_lobby_service(pc).is_some_and(|s| {
            s.get_db().service_type != 2 || !self.seam.permit_enter_world_in_change_character_appearance
        }) {
            job_log!(error, job, owner, "[job], in service entry", pcid = pc.db.pcid);
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY);
            return false;
        }
        let (wid, pcid) = (pc.db.belonging_world, pc.db.pcid);
        self.gamed = env.world.gamedchmgr.acquire(wid);
        if self.gamed.is_none() {
            // PARITY: the C++ logs `_pcid`, which is still 0 here. The Rust log keeps it.
            job_log!(
                error,
                job,
                owner,
                "[job], gamed channel not available",
                wid = wid,
                pcid = self.pcid
            );
            self.send_fail(
                env,
                owner,
                Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_WORLD_NOT_AVAILABLE,
            );
            return false;
        }
        self.belonging_world = wid;
        self.charge_apply_type = ChargeApplyType::CHARGEAPPLYTYPE_FREETOPLAY;
        self.pcid = pcid;
        owner.state = CliState::S3_1;
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            request_gate_wid = self.lgate.map_or(0, |g| g.wid),
            slot_id = slot_id,
            pcid = self.pcid,
            pc_belonging_wid = self.belonging_world
        );
        if owner.is_mobile {
            let _ = owner.set_role(&[2, 3]);
            job.transit(if restore {
                Self::RESTORE_PC
            } else {
                Self::TRY_ENTER_GAME_WORLD
            });
            return true;
        }
        if restore {
            job.transit(Self::RESTORE_PC);
            return true;
        }
        job.transit(self.after_mobile_check());
        true
    }

    /// PDB: `TryEnterGameWorldJob::restorePcReq` (LobbyDaemon 0x7c660).
    fn restore_pc_req(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !self
            .gamed
            .is_some_and(|g| g.send_restore_character_req(env.cx, job.id, self.pcid))
        {
            job_log!(
                error,
                job,
                owner,
                "[job], req restore pc fail; send req fail",
                wid = self.belonging_world,
                pcid = self.pcid
            );
            return self.lobby_fail(
                owner,
                env,
                Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_WORLD_NOT_AVAILABLE,
            );
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], restore req sent",
            wid = self.belonging_world,
            pcid = self.pcid
        );
        true
    }

    /// PDB: `TryEnterGameWorldJob::restorePcOk` (LobbyDaemon 0x7c820). The part up to
    /// `LobbyDB::FinishCharacterRestoration`.
    ///
    /// BUG: 0x7c820, 0x7cba0, 0x7cfe0: the fail paths of the restore step do not set the session back to
    /// `kCssLobby`. The session stays in `kCssTryEnterWorld`, so each next `GetEnterWorldTokenReq` fails with
    /// `INVALID_SESSION_STATE`. The port keeps it (phase 1).
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The port has no timer.
    fn restore_pc_ok(&mut self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(debug, job, owner, "[job], restore ok recv");
        self.finish_restore(job, owner, env, false)
    }

    /// PDB: `TryEnterGameWorldJob::restorePcFail` (LobbyDaemon 0x7cba0). The part up to
    /// `LobbyDB::FinishCharacterRestoration`.
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The port has no timer.
    fn restore_pc_fail(
        &mut self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        reason: Option<i16>,
    ) -> bool {
        let Some(reason) = reason else {
            job_log!(error, job, owner, "[job], invalid parameter");
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
            return false;
        };
        job_log!(debug, job, owner, "[job], restore fail recv", reason = reason);
        if reason != 35 {
            // Reasons 33 and 34 give 110 (STUCK). All other reasons give 1.
            let code = if matches!(reason, 33 | 34) {
                Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_STUCK
            } else {
                Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR
            };
            self.send_fail(env, owner, code);
            return false;
        }
        self.finish_restore(job, owner, env, true)
    }

    /// The first half of `Character::FinishRestore` in `restorePcOk` (0x7c820) and `restorePcFail` (0x7cba0).
    fn finish_restore(
        &mut self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        already: bool,
    ) -> bool {
        let Some(call) = find_character(owner, self.pcid).map(|pc| pc.finish_restore()) else {
            return self.pc_disappeared(job, owner, env);
        };
        match call {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_FINISH_RESTORE_DONE, call);
                self.pending = Some(Pending::FinishRestore { already });
                true
            }
            Err(error) => self.finish_restore_fail(job, owner, env, error),
        }
    }

    /// The second half of `restorePcOk` (0x7c820) and `restorePcFail` (0x7cba0), after
    /// `LobbyDB::FinishCharacterRestoration`.
    fn finish_restore_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
        already: bool,
    ) -> bool {
        self.pending = None;
        // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it. The
        // job then takes the "pc disappeared" path.
        let Some(error) = find_character(owner, self.pcid).map(|pc| pc.finish_restore_done(outcome)) else {
            return self.pc_disappeared(job, owner, env);
        };
        if error != ErrCode::ERR_OK {
            return self.finish_restore_fail(job, owner, env, error);
        }
        if already {
            job_log!(
                debug,
                job,
                owner,
                "[job], already restored; continue try enter world"
            );
        } else {
            job_log!(debug, job, owner, "[job], finish restore ok", pcid = self.pcid);
        }
        job.transit(self.after_restore(owner));
        true
    }

    /// The "pc disappeared" path of `restorePcOk` (0x7c820) and `restorePcFail` (0x7cba0).
    fn pc_disappeared(&self, job: &LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], pc disappeared", pcid = self.pcid);
        self.send_fail(
            env,
            owner,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_NO_SUCH_CHARACTER,
        );
        false
    }

    /// The "finish restore fail" path of `restorePcOk` (0x7c820) and `restorePcFail` (0x7cba0).
    fn finish_restore_fail(
        &self,
        job: &LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        error: ErrCode,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], finish restore fail",
            error = error.0,
            pcid = self.pcid
        );
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        false
    }

    /// PDB: `TryEnterGameWorldJob::restorePcExpired` (LobbyDaemon 0x7cfe0).
    fn restore_pc_expired(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], restore pc req expired");
        self.send_fail(
            env,
            owner,
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_WORLD_NOT_AVAILABLE,
        );
        job.transit(Self::FIN);
        true
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordStatus` (LobbyDaemon 0x7d0e0).
    fn check_second_password_status(
        &self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            job_log!(error, job, owner, "[job], channel not available");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        }
        let tran = Some(NpLobbyJobTransaction::set(
            job,
            Self::TASK_SECOND_PASSWORD_STATUS_EXPIRE,
        ));
        if !env.np.send_request_second_password_get_status(
            env.cx,
            tran,
            owner.acb.userid,
            self.seam.second_password_type,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        }
        job_log!(debug, job, owner, "[job], get status sent");
        true
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordStatusResponse` (LobbyDaemon 0x7d400).
    ///
    /// BUG(fixed): 0x7d400: the C++ does not check the param for null and reads a null pointer. Fix: the job takes
    /// the null path of `checkSecondPasswordVerifiedResponse` (lobby state, `SYSTEM_ERROR`). Client sees: diff
    /// (a fail; the C++ daemon stops).
    fn check_second_password_status_response(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: &TaskParam<'_>,
    ) -> bool {
        if owner.state != CliState::S3_1 {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            return false;
        }
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], invalid parameter");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], get status response recv",
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            msg_type = tracing::field::debug(msg.message_type),
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        let reason = if msg.is_success() {
            // LIFT: a message with no `_StsMsgResponseSecondPasswordGetStatus` body reads as the zero struct.
            let res = if let NpMessageBody::SecondPasswordGetStatus(res) = &msg.body {
                *res
            } else {
                ResponseSecondPasswordGetStatus::default()
            };
            if res.action_mask & 1 == 0 {
                job_log!(debug, job, owner, "[job], character lock disabled");
                job.transit(Self::GET_SLOT);
                return true;
            }
            if res.block_status != EBLOCKSTATUS_BLOCKED {
                job.transit(Self::CHECK_SECOND_PASSWORD_VERIFIED);
                return true;
            }
            job_log!(error, job, owner, "[job], in block", until = res.blocked_until);
            Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_BLOCKED
        } else {
            if msg.error_code == NP_ERROR_SECOND_PASSWORD_NOT_USED {
                job_log!(debug, job, owner, "[job], not use second-password");
                job.transit(Self::GET_SLOT);
                return true;
            }
            job_log!(
                error,
                job,
                owner,
                "[job], unknown error-code",
                np_tid = msg.txn_id,
                cmd = msg.command.0,
                msg_type = tracing::field::debug(msg.message_type),
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.lobby_fail(owner, env, reason)
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordStatusExpire` (LobbyDaemon 0x7d900).
    fn check_second_password_status_expire(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], get status expired");
        self.expire(job, owner, env, "[job], invalid cli-session state")
    }

    /// The common part of `checkSecondPasswordStatusExpire` (0x7d900) and `checkSecondPasswordVerifiedExpire`
    /// (0x7e0f0). Only the log text of the state check differs.
    fn expire(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        state_text: &str,
    ) -> bool {
        if owner.state != CliState::S3_1 {
            job_log!(error, job, owner, "[job], state check fail", text = state_text);
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            return false;
        }
        owner.state = CliState::S2_0;
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordVerified` (LobbyDaemon 0x7daa0).
    fn check_second_password_verified(
        &self,
        job: &LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if !env.np.is_available() {
            job_log!(error, job, owner, "[job], channel not available");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        }
        let tran = Some(NpLobbyJobTransaction::set(
            job,
            Self::TASK_SECOND_PASSWORD_VERIFIED_EXPIRE,
        ));
        if !env.np.send_request_second_password_is_verified(
            env.cx,
            tran,
            owner.acb.userid,
            self.seam.second_password_type,
            0,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        }
        job_log!(debug, job, owner, "[job], req sent");
        true
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordVerifiedResponse` (LobbyDaemon 0x7ddc0).
    fn check_second_password_verified_response(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: &TaskParam<'_>,
    ) -> bool {
        if owner.state != CliState::S3_1 {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            return false;
        }
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], invalid parameter");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], recv response",
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            msg_type = tracing::field::debug(msg.message_type),
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        if !msg.is_success() {
            let reason = match msg.error_code {
                0xD05 => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_NOT_FOUND,
                0xD06 => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_BLOCKED,
                0xD11 => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_ACTION_DISABLED,
                0xD12 => Reason::LOBBYLOBBYGATE_GETENTERWORLDTOKENFAILREASON_SECOND_PASSWORD_NOT_VERIFIED,
                _ => Reason::LOBBYLOBBYGATE_UNKNOWN_ERROR,
            };
            // The C++ sends first and then resets the session state.
            self.send_fail(env, owner, reason);
            owner.state = CliState::S2_0;
            return false;
        }
        job.transit(Self::GET_SLOT);
        true
    }

    /// PDB: `TryEnterGameWorldJob::checkSecondPasswordVerifiedExpire` (LobbyDaemon 0x7e0f0).
    fn check_second_password_verified_expire(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], expired");
        self.expire(job, owner, env, "[job], invalid session state")
    }

    /// PDB: `TryEnterGameWorldJob::requestGetSlot` (LobbyDaemon 0x7e290).
    fn request_get_slot(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            job_log!(
                error,
                job,
                owner,
                "[job], req get slot fail; np game-service channel not available"
            );
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_GET_SLOT_EXPIRE));
        if !env
            .np
            .send_request_slot_get_slot(env.cx, tran, owner.acb.userid, self.slotid)
        {
            job_log!(error, job, owner, "[job], req get slot fail; send fail");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        job_log!(debug, job, owner, "[job], request get slot sent");
        true
    }

    /// PDB: `TryEnterGameWorldJob::responseGetSlot` (LobbyDaemon 0x7e570).
    ///
    /// BUG(fixed): 0x7e570: the C++ does not check the param for null and reads a null pointer. Fix: the job takes
    /// the "get slot fail" send (lobby state, `SYSTEM_ERROR`). Client sees: diff (a fail; the C++ daemon stops).
    fn response_get_slot(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: &TaskParam<'_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], get slot recv");
        if owner.state != CliState::S3_1 {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            return false;
        }
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], invalid parameter");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        if !msg.is_success() {
            job_log!(
                error,
                job,
                owner,
                "[job], get slot fail",
                np_tid = msg.txn_id,
                cmd = msg.command.0,
                msg_type = tracing::field::debug(msg.message_type),
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        // LIFT: a message with no `_StsMsgResponseSlotGetSlot` body reads as the zero struct (zero slot id, null
        // slot type).
        let zero;
        let res = if let NpMessageBody::SlotGetSlot(res) = &msg.body {
            res
        } else {
            zero = ResponseSlotGetSlot::default();
            &zero
        };
        if res.slot_id != self.slotid {
            job_log!(
                error,
                job,
                owner,
                "[job], slot-id mismatch",
                recv_slot_id = tracing::field::display(res.slot_id)
            );
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        // LIFT: the null check is new (not in the original).
        if res.slot_type.as_deref() != Some("char") {
            job_log!(
                error,
                job,
                owner,
                "[job], not character slot",
                slot_type = tracing::field::debug(&res.slot_type)
            );
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], get slot ok",
            slot_id = tracing::field::display(res.slot_id)
        );
        job.transit(if self.seam.apply_charge {
            Self::GET_CHARGE_INFO
        } else {
            Self::TRY_ENTER_GAME_WORLD
        });
        true
    }

    /// PDB: `TryEnterGameWorldJob::expireGetSlot` (LobbyDaemon 0x7eb60).
    fn expire_get_slot(&self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], get slot expired");
        let reason = if owner.state == CliState::S3_1 {
            owner.state = CliState::S2_0;
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        } else {
            job_log!(error, job, owner, "[job], invalid cli-session state");
            Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        };
        self.send_fail(env, owner, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `TryEnterGameWorldJob::requestChargeGetInfo` (LobbyDaemon 0x7ecf0).
    fn request_charge_get_info(&self, job: &LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if !env.np.is_available() {
            job_log!(
                error,
                job,
                owner,
                "[job], req charge get info fail; np game-service channel not available"
            );
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_CHARGE_INFO_EXPIRE));
        if !env
            .np
            .send_request_charge_get_info(env.cx, tran, owner.acb.userid, owner.ipv4)
        {
            job_log!(error, job, owner, "[job], req charge get info fail; send fail");
            return self.lobby_fail(owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        job_log!(debug, job, owner, "[job], request charge get info sent");
        true
    }
}
