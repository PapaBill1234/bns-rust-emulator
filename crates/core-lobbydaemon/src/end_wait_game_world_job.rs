//! The end of the wait for a game world: the session gets its enter token. C++ file: `EndWaitGameWorldJob.cpp`.

use crate::Env;
use crate::cli_session::{CliSession, Presence};
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::logout_in_game_world_job::hex;

/// PDB: `EndWaitGameWorldJob`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EndWaitGameWorldJob {
    /// PDB: `_lgate`. `init` finds it from the presence.
    lgate: Option<LobbyGateChannel>,
}

impl EndWaitGameWorldJob {
    /// PDB: `EndWaitGameWorldJob::_def` (LobbyDaemon 0x201cf0).
    /// PDB: `EndWaitGameWorldJob::GetDefinition` (LobbyDaemon 0x4afe0) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 9,
        fin: Self::FIN,
        desc: "EndWaitGameWorldJob",
    };

    /// PDB: `EndWaitGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `EndWaitGameWorldJob::END_WAIT`.
    pub const END_WAIT: i32 = 1;
    /// PDB: `EndWaitGameWorldJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 3 is in `EndWaitGameWorldJob::work` (0x4b110).
    pub const TASK_INIT: i32 = 3;

    /// PDB: `EndWaitGameWorldJob::EndWaitGameWorldJob`.
    #[must_use]
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller GameWorld wait queue not ported")
    )]
    pub(crate) const fn new() -> Self {
        Self { lgate: None }
    }

    /// PDB: `EndWaitGameWorldJob::work` (LobbyDaemon 0x4b110).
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
        if job.state == Self::END_WAIT && task == 0 {
            return self.end_wait(job, owner, env);
        }
        result
    }

    // LIFT: the fail tail of `init` and `endWait`. No PDB name.
    fn fin(job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        owner.state = CliState::S6_0;
        owner.finalize(env);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `EndWaitGameWorldJob::init` (LobbyDaemon 0x4b150).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state != CliState::S3_2 {
            job_log!(error, job, owner, "[job], cli-session not in L2W.wait");
            job.transit(Self::FIN);
            return true;
        }
        let gatewid = match owner.presence {
            None => {
                job_log!(error, job, owner, "[job], null presence");
                return Self::fin(job, owner, env);
            }
            Some(Presence::LobbyGate { gatewid, .. }) => gatewid,
            Some(p) => {
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], unexpected presence",
                    kind = p.get_kind().0
                );
                return Self::fin(job, owner, env);
            }
        };
        self.lgate = env.gates.acquire(gatewid);
        if self.lgate.is_none() {
            job_log!(
                error,
                job,
                owner,
                "[job], lobby gate not exists",
                gate_wid = gatewid
            );
            return Self::fin(job, owner, env);
        }
        job.transit(Self::END_WAIT);
        true
    }

    /// PDB: `EndWaitGameWorldJob::endWait` (LobbyDaemon 0x4b460).
    ///
    /// LIFT: the Rust location has no `_waitPos` (no wait queue is ported), so the reset to -1 is not ported.
    fn end_wait(&self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(srvloc) = owner.srvloc else {
            job_log!(error, job, owner, "[job], not in service location");
            return Self::fin(job, owner, env);
        };
        if srvloc.kind != 0 {
            job_log!(
                error,
                job,
                owner,
                "[job], not in game service location",
                kind = srvloc.kind,
                wid = srvloc.wid
            );
            return Self::fin(job, owner, env);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], end wait ok",
            wid = srvloc.wid,
            pcid = hex(srvloc.pcid)
        );
        let issued =
            env.world
                .tokens
                .issue_enter_game_world(owner.clikey, srvloc.wid, srvloc.pcid, env.cx.now);
        match (issued, self.lgate) {
            (Some(tokenkey), Some(lgate)) => {
                owner.state = CliState::S3_3;
                job_log!(debug, job, owner, "[job], issue token ok");
                lgate.send_end_wait_notify(env.cx, owner.clikey, tokenkey);
            }
            _ => {
                job_log!(error, job, owner, "== CRASH == [job], issue token fail");
                owner.state = CliState::S6_0;
                owner.finalize(env);
            }
        }
        job.transit(Self::FIN);
        true
    }
}
