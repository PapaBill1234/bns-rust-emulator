//! The logout of a session. C++ file: `LogoutJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;

/// PDB: `LogoutJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct LogoutJob {
    /// PDB: `_lgate`. The gate to tell, if one exists.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_close`. True if the gate must close the client.
    close: bool,
    /// PDB: `_last`. The session state at the start of the job.
    last: CliState,
}

impl LogoutJob {
    /// PDB: `LogoutJob::_def` (LobbyDaemon 0x2017d0).
    /// PDB: `LogoutJob::GetDefinition` (LobbyDaemon 0x97a10) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 3,
        fin: Self::FIN,
        desc: "LogoutJob",
    };

    /// PDB: `LogoutJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `LogoutJob::LOGOUT`.
    pub const LOGOUT: i32 = 1;
    /// PDB: `LogoutJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 9 is in `LogoutJob::work` (0x97bb0).
    pub const TASK_INIT: i32 = 9;

    /// PDB: `LogoutJob::LogoutJob`.
    #[must_use]
    pub const fn new(lgate: Option<LobbyGateChannel>, close: bool) -> Self {
        Self {
            lgate,
            close,
            last: CliState(0),
        }
    }

    /// PDB: `LogoutJob::work` (LobbyDaemon 0x97bb0).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        if job.state == Self::LOGOUT && task == 0 {
            return self.logout(job, owner, env);
        }
        result
    }

    /// PDB: `LogoutJob::init` (LobbyDaemon 0x97bf0).
    fn init(&mut self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        self.last = owner.state;
        let next = if self.last == CliState::S6_0 {
            job_log!(error, job, owner, "[job], already fin");
            Self::FIN
        } else {
            job_log!(debug, job, owner, "[job], init ok");
            Self::LOGOUT
        };
        job.transit(next);
        true
    }

    // LIFT: no PDB name. The send is 3 times in LogoutJob::logout (0x97d30).
    fn notify_close(&self, owner: &CliSession, env: &mut Env<'_, '_>) {
        if let (Some(lgate), true) = (self.lgate, self.close) {
            lgate.send_close_session_notify(env.cx, owner.clikey);
        }
    }

    /// PDB: `LogoutJob::logout` (LobbyDaemon 0x97d30).
    fn logout(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(debug, job, owner, "[job], process logout");
        match self.last {
            CliState::S1_1 | CliState::S5_2 => {
                if self.close {
                    owner.close_presence(env);
                }
                owner.state = CliState::S6_0;
                owner.finalize(env);
            }
            CliState::S1_2 | CliState::S1_3 | CliState::S2_0 | CliState::S3_1 | CliState::S5_3 => {
                owner.state = CliState::S6_0;
                owner.finalize(env);
                self.notify_close(owner, env);
            }
            CliState::S3_2 => {
                owner.state = CliState::S6_0;
                owner.leave();
                owner.finalize(env);
                self.notify_close(owner, env);
            }
            CliState::S4_0 | CliState::S5_1 => job_log!(error, job, owner, "[job], invalid state"),
            CliState::S3_3 => {
                job_log!(debug, job, owner, "[job], absorb logout by L2W_ok state");
                self.notify_close(owner, env);
            }
            _ => job_log!(error, job, owner, "== CRASH == [job], unknown state"),
        }
        job.transit(Self::FIN);
        true
    }
}
