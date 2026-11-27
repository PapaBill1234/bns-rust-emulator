//! The job that puts a respawned session into the lobby. C++ file: `StartCliSessionWlobbyTokenJob.cpp`.

use crate::Env;
use crate::cli_session::{CliSession, Presence};
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use proto::lobby_lobby_gate::{LobbyLobbyGateAccountExpInfo, LobbyLobbyGateFailReason};

/// PDB: `StartCliSessionWlobbyTokenJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct StartCliSessionWlobbyTokenJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
}

impl StartCliSessionWlobbyTokenJob {
    /// PDB: `StartCliSessionWlobbyTokenJob::_def` (LobbyDaemon 0x2019b0).
    /// PDB: `StartCliSessionWlobbyTokenJob::GetDefinition` (LobbyDaemon 0x76250) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 15,
        fin: Self::FIN,
        desc: "StartCliSessionWlobbyTokenJob",
    };

    /// PDB: `StartCliSessionWlobbyTokenJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `StartCliSessionWlobbyTokenJob::GET_GRADE_LEVEL`.
    pub const GET_GRADE_LEVEL: i32 = 1;
    /// PDB: `StartCliSessionWlobbyTokenJob::LIST_ALL_GRADES`.
    pub const LIST_ALL_GRADES: i32 = 2;
    /// PDB: `StartCliSessionWlobbyTokenJob::START`.
    pub const START: i32 = 3;
    /// PDB: `StartCliSessionWlobbyTokenJob::FIN`.
    pub const FIN: i32 = 4;

    /// LIFT: the first task of the job. The literal 15 is in `StartCliSessionWlobbyTokenJob::work` (0x76490).
    pub const TASK_INIT: i32 = 15;
    /// LIFT: the task of the NP response to "list all grades". The literal `'L'` is in `work`.
    pub const TASK_LIST_ALL_GRADES_RESPONSE: i32 = 76;
    /// LIFT: the task of the expiry of "list all grades". The literal `'M'` is in `work`.
    pub const TASK_LIST_ALL_GRADES_EXPIRE: i32 = 77;
    /// LIFT: the task of the NP response to "get grade level". The literal `'N'` is in `work`.
    pub const TASK_GET_GRADE_LEVEL_RESPONSE: i32 = 78;
    /// LIFT: the task of the expiry of "get grade level". The literal `'O'` is in `work`.
    pub const TASK_GET_GRADE_LEVEL_EXPIRE: i32 = 79;

    /// PDB: `StartCliSessionWlobbyTokenJob::Initialize` (LobbyDaemon 0x76380).
    ///
    /// LIFT: the gate is not a pointer, so the function cannot fail.
    #[must_use]
    pub const fn initialize(lgate: LobbyGateChannel) -> Self {
        Self { lgate }
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::work` (LobbyDaemon 0x76490).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner, env);
            task = 0;
        }
        if job.state == Self::GET_GRADE_LEVEL {
            match task {
                0 => result = self.np_req(job, owner, env),
                Self::TASK_GET_GRADE_LEVEL_RESPONSE => {
                    result = self.np_response(job, owner, env);
                    task = 0;
                }
                Self::TASK_GET_GRADE_LEVEL_EXPIRE => {
                    result = self.np_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::LIST_ALL_GRADES {
            match task {
                0 => result = self.np_req(job, owner, env),
                Self::TASK_LIST_ALL_GRADES_RESPONSE => {
                    result = self.np_response(job, owner, env);
                    task = 0;
                }
                Self::TASK_LIST_ALL_GRADES_EXPIRE => {
                    result = self.np_expire(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::START && task == 0 {
            return self.start(job, owner, env);
        }
        result
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::init` (LobbyDaemon 0x76550).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state != CliState::S5_2 {
            job_log!(error, job, owner, "[job], invalid state");
            self.lgate.send_start_session_with_lobby_token_fail(
                env.cx,
                owner.clikey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        job_log!(debug, job, owner, "[job], init ok", gate_wid = self.lgate.wid);
        let next = if env.config.use_grade_level {
            Self::GET_GRADE_LEVEL
        } else if env.config.use_grade && env.config.enable_reload_grade_while_return_to_lobby {
            Self::LIST_ALL_GRADES
        } else {
            Self::START
        };
        job.transit(next);
        true
    }

    // LIFT: the tail that the request and expiry functions share. No PDB name.
    fn fail_system_error(&self, owner: &mut CliSession, env: &mut Env<'_, '_>) {
        self.lgate.send_start_session_with_lobby_token_fail(
            env.cx,
            owner.clikey,
            LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        );
        owner.state = CliState::S6_0;
        owner.finalize(env);
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::getGradeLevelReq` (LobbyDaemon 0x76720) and `listAllGradesReq`
    /// (0x77050).
    ///
    /// LIFT: the NP game-service link is not ported. The two functions take their "channel not available" path,
    /// which is the same code.
    fn np_req(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], np game-service channel not available");
        self.fail_system_error(owner, env);
        false
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::getGradeLevelResponse` (LobbyDaemon 0x76a50) and
    /// `listAllGradesResponse` (0x77340).
    ///
    /// LIFT: not ported (`StsMsgLib` and `GradeService` are not ported). No request goes out, so no response can
    /// come. The function takes the path of the C++ null parameter: a log and `false`.
    fn np_response(&mut self, job: &mut LobbyJob, owner: &mut CliSession, _env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "== CRASH == [job], invalid parameter");
        false
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::getGradeLevelExpire` (LobbyDaemon 0x76f30) and `listAllGradesExpire`
    /// (0x777f0). The two bodies are the same.
    fn np_expire(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], expired");
        self.fail_system_error(owner, env);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `StartCliSessionWlobbyTokenJob::start` (LobbyDaemon 0x77910).
    ///
    /// LIFT: the NP "set app data" call (`_enableFriendMessageNotification`) is not ported (no NP link).
    fn start(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let presence = Presence::LobbyGate {
            gatewid: self.lgate.wid,
            node: false,
        };
        if !owner.set_presence(env.index, Some(presence)) {
            job_log!(
                error,
                job,
                owner,
                "[job], set lobby-gate presence fail",
                gate_wid = self.lgate.wid
            );
            owner.state = CliState::S6_0;
            owner.finalize(env);
            self.lgate.send_start_session_with_lobby_token_fail(
                env.cx,
                owner.clikey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
            return false;
        }
        owner.state = CliState::S2_0;
        job_log!(debug, job, owner, "[job], start cli-session ok");
        let quota = owner.jumping_character_creation_quota;
        self.lgate.send_start_session_with_lobby_token_ok(
            env.cx,
            owner.clikey,
            quota.creation_quota.wrapping_sub(quota.creation_count),
            &LobbyLobbyGateAccountExpInfo {
                exp: owner.acb.account_exp.exp,
                exp_quota_per_day: owner.acb.account_exp.exp_quota_per_day,
                last_update_time: owner.acb.account_exp.last_update_time,
            },
        );
        job.transit(Self::FIN);
        true
    }
}
