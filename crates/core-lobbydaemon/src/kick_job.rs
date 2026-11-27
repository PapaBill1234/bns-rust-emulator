//! The kick of a session. C++ file: `KickJob.cpp`.

use crate::Env;
use crate::cli_session::{CliSession, Presence, PresenceKind};
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;

/// PDB: `KickJob::KickResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KickResult(pub i32);

impl KickResult {
    /// PDB: `KR_INVALID`.
    pub const KR_INVALID: Self = Self(0);
    /// PDB: `KR_OK`.
    pub const KR_OK: Self = Self(1);
    /// PDB: `KR_SYSTEM_ERROR`.
    pub const KR_SYSTEM_ERROR: Self = Self(2);
    /// PDB: `KR_ALREADY_FIN`.
    pub const KR_ALREADY_FIN: Self = Self(3);
}

/// PDB: `KickJob::Demander` and its classes `NPDemander` and `ManageDemander`. It tells who asked for the kick.
///
/// LIFT: the NP link and the manage link are not ported, so `Response` cannot send. It writes a log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demander {
    /// PDB: `NPDemander`. NP asked ("gate logout user").
    Np {
        /// PDB: `NPDemander::_txnId`.
        txn_id: u32,
    },
    /// PDB: `ManageDemander`. An operator asked through the manage port.
    Manage,
}

impl Demander {
    /// PDB: `NPDemander::Response` and `ManageDemander::Response`.
    fn response(self, result: KickResult, clikey: u64) {
        // ❓ The senders (`SendResponseGateLogoutUser`, `SendKickOk`, `SendKickFail`) are stubs in the lift.
        tracing::debug!(demander = ?self, result = result.0, cli_key = clikey, "[job], kick response; link not ported");
    }
}

/// PDB: `KickJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct KickJob {
    /// PDB: `_kickReason`.
    kick_reason: i32,
    /// PDB: `_demander`.
    demander: Option<Demander>,
    /// PDB: `_last`. The session state at the start of the job.
    last: CliState,
    /// PDB: `_result`.
    result: KickResult,
}

impl KickJob {
    /// PDB: `KickJob::_def` (LobbyDaemon 0x2018f0).
    /// PDB: `KickJob::GetDefinition` (LobbyDaemon 0x861a0) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 4,
        fin: Self::FIN,
        desc: "KickJob",
    };

    /// PDB: `KickJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `KickJob::KICK`.
    pub const KICK: i32 = 1;
    /// PDB: `KickJob::WORLD_KICK`.
    pub const WORLD_KICK: i32 = 2;
    /// PDB: `KickJob::FIN_CLISESSION`.
    pub const FIN_CLISESSION: i32 = 3;
    /// PDB: `KickJob::KICK_ACK`.
    pub const KICK_ACK: i32 = 4;
    /// PDB: `KickJob::FIN`.
    pub const FIN: i32 = 5;

    /// LIFT: the first task of the job. The literal 1 is in `KickJob::work` (0x86380).
    pub const TASK_INIT: i32 = 1;
    /// LIFT: the task "the game world did the kick". The literal `'r'` is in `work`.
    pub const TASK_WORLD_KICK_OK: i32 = 114;
    /// LIFT: the task "the game world refused the kick". The literal `'s'` is in `work`.
    pub const TASK_WORLD_KICK_FAIL: i32 = 115;
    /// LIFT: the task "the game world did not answer". The literal `'t'` is in `work`.
    pub const TASK_WORLD_KICK_EXPIRE: i32 = 116;

    /// PDB: `KickJob::KickJob`.
    #[must_use]
    pub const fn new(kick_reason: i32, demander: Option<Demander>) -> Self {
        Self {
            kick_reason,
            demander,
            last: CliState(0),
            result: KickResult::KR_INVALID,
        }
    }

    /// PDB: `KickJob::_result`.
    #[must_use]
    pub const fn result(&self) -> KickResult {
        self.result
    }

    /// PDB: `KickJob::work` (LobbyDaemon 0x86380).
    ///
    /// PARITY: `init` does not change the task to 0. The job waits in `KICK` (or ends) after task 1.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
        }
        if job.state == Self::KICK && task == 0 {
            result = self.kick(job, owner, env);
        }
        if job.state == Self::WORLD_KICK {
            match (task, param) {
                (0, _) => result = self.world_kick_req(job, owner),
                (Self::TASK_WORLD_KICK_OK, _) => result = self.world_kick_ok(job, owner),
                (Self::TASK_WORLD_KICK_FAIL, TaskParam::Short(reason)) => {
                    result = self.world_kick_fail(job, owner, reason);
                }
                (Self::TASK_WORLD_KICK_EXPIRE, _) => result = self.world_kick_expire(job, owner),
                _ => {}
            }
        }
        if job.state == Self::FIN_CLISESSION && task == 0 {
            owner.finalize(env);
            job.transit(Self::KICK_ACK);
            result = true;
        }
        if job.state == Self::KICK_ACK && task == 0 {
            if let Some(demander) = self.demander {
                demander.response(self.result, owner.clikey);
            }
            job.transit(Self::FIN);
            return true;
        }
        result
    }

    /// PDB: `KickJob::init` (LobbyDaemon 0x86460).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession) -> bool {
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], already fin");
            self.result = KickResult::KR_ALREADY_FIN;
            job.transit(Self::KICK_ACK);
            return false;
        }
        self.last = owner.state;
        owner.state = CliState::S6_0;
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            last_cli_state = tracing::field::display(self.last),
            kick_reason = self.kick_reason
        );
        job.transit(Self::KICK);
        true
    }

    // LIFT: no PDB name. The test is 8 times in KickJob::kick (0x865e0).
    // PARITY: a wrong presence only makes a log. The job then does the action all the same.
    fn check_presence(job: &LobbyJob, owner: &CliSession, kind: PresenceKind) {
        if owner.presence.map(|p| p.get_kind()) != Some(kind) {
            job_log!(error, job, owner, "== CRASH == [job], invalid presence");
        }
    }

    /// PDB: `KickJob::kick` (LobbyDaemon 0x865e0).
    fn kick(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        match self.last {
            CliState::S1_1 => {
                job_log!(error, job, owner, "[job], invalid state");
                Self::check_presence(job, owner, PresenceKind::ANONYMOUS_LOBBY_GATE);
                owner.close_presence(env);
            }
            CliState::S1_2 | CliState::S1_3 | CliState::S2_0 | CliState::S3_1 | CliState::S5_3 => {
                Self::check_presence(job, owner, PresenceKind::LOBBY_GATE);
                owner.kick_presence(env, self.kick_reason);
            }
            CliState::S3_2 => {
                Self::check_presence(job, owner, PresenceKind::LOBBY_GATE);
                owner.leave();
                owner.kick_presence(env, self.kick_reason);
            }
            CliState::S3_3 => {
                Self::check_presence(job, owner, PresenceKind::LOBBY_GATE);
                owner.close_presence(env);
            }
            CliState::S4_0 => {
                if let Some(Presence::GameWorld { pcid, .. }) = owner.presence
                    && let Some(pc) = owner
                        .characters
                        .iter_mut()
                        .find(|c| pcid != 0 && c.db.pcid == pcid)
                {
                    pc.end_game_world_play(env);
                }
                job.transit(Self::WORLD_KICK);
                return true;
            }
            CliState::S5_1 => {
                Self::check_presence(job, owner, PresenceKind::GAME_WORLD);
                owner.close_presence(env);
            }
            CliState::S5_2 => {
                Self::check_presence(job, owner, PresenceKind::ANONYMOUS_LOBBY_GATE);
                owner.close_presence(env);
            }
            _ => {
                job_log!(
                    error,
                    job,
                    owner,
                    "== CRASH == [job], unknown state",
                    last_cli_state = tracing::field::display(self.last)
                );
                self.result = KickResult::KR_SYSTEM_ERROR;
                job.transit(Self::FIN_CLISESSION);
                return true;
            }
        }
        self.result = KickResult::KR_OK;
        job.transit(Self::FIN_CLISESSION);
        true
    }

    /// PDB: `KickJob::worldKickReq` (LobbyDaemon 0x87010).
    ///
    /// LIFT: the gamed link is not ported. `GamedChannelManager::Acquire` finds no world, so the function takes
    /// the "world not available" path. `ServiceLocation::OnLeave` changes only `GameWorld` counts (not ported).
    fn world_kick_req(&mut self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        if owner.presence.map(|p| p.get_kind()) == Some(PresenceKind::GAME_WORLD) {
            job_log!(error, job, owner, "[job], world not available");
        } else {
            job_log!(error, job, owner, "== CRASH == [job], invalid presence");
        }
        self.result = KickResult::KR_OK;
        job.transit(Self::FIN_CLISESSION);
        true
    }

    /// PDB: `KickJob::worldKickOk` (LobbyDaemon 0x872e0).
    fn world_kick_ok(&mut self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(debug, job, owner, "[job], world kick ok recv");
        self.result = KickResult::KR_OK;
        job.transit(Self::FIN_CLISESSION);
        true
    }

    /// PDB: `KickJob::worldKickFail` (LobbyDaemon 0x87420).
    fn world_kick_fail(&mut self, job: &mut LobbyJob, owner: &CliSession, reason: i16) -> bool {
        job_log!(debug, job, owner, "[job], world kick fail recv", reason = reason);
        // PARITY: reason 24 gives KR_OK. Each other reason gives KR_SYSTEM_ERROR.
        self.result = if reason == 24 {
            KickResult::KR_OK
        } else {
            KickResult::KR_SYSTEM_ERROR
        };
        job.transit(Self::FIN_CLISESSION);
        true
    }

    /// PDB: `KickJob::worldKickExpire` (LobbyDaemon 0x87580).
    fn world_kick_expire(&mut self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(debug, job, owner, "[job], world kick expired");
        self.result = KickResult::KR_SYSTEM_ERROR;
        job.transit(Self::FIN_CLISESSION);
        true
    }
}
