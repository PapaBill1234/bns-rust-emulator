//! The give-up of a session that waits for a game world. C++ file: `GiveupWaitGameWorldJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::logout_in_game_world_job::hex;

/// PDB: `GiveupWaitGameWorldJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct GiveupWaitGameWorldJob {
    /// PDB: `_lgate`. The gate of the client.
    lgate: LobbyGateChannel,
}

impl GiveupWaitGameWorldJob {
    /// PDB: `GiveupWaitGameWorldJob::_def` (LobbyDaemon 0x201c70).
    /// PDB: `GiveupWaitGameWorldJob::GetDefinition` (LobbyDaemon 0x52cf0) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 10,
        fin: Self::FIN,
        desc: "GiveupWaitGameWorldJob",
    };

    /// PDB: `GiveupWaitGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `GiveupWaitGameWorldJob::GIVEUP_WAIT`.
    pub const GIVEUP_WAIT: i32 = 1;
    /// PDB: `GiveupWaitGameWorldJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 16 is in `GiveupWaitGameWorldJob::work` (0x52f30).
    pub const TASK_INIT: i32 = 16;

    /// PDB: `GiveupWaitGameWorldJob::Initialize` (LobbyDaemon 0x52e20). `None` = the C++ result false.
    #[must_use]
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller HandleLobbyLobbyGate_GiveupWaitReq not ported")
    )]
    pub(crate) fn initialize(lgate: Option<LobbyGateChannel>) -> Option<Self> {
        let Some(lgate) = lgate else {
            tracing::error!("[job], init fail; invalid parameter");
            return None;
        };
        Some(Self { lgate })
    }

    /// PDB: `GiveupWaitGameWorldJob::work` (LobbyDaemon 0x52f30).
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
        if job.state == Self::GIVEUP_WAIT && task == 0 {
            return self.giveup_wait(job, owner, env);
        }
        result
    }

    /// PDB: `GiveupWaitGameWorldJob::init` (LobbyDaemon 0x52f70).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let next = if owner.state == CliState::S3_2 {
            job_log!(debug, job, owner, "[job], init ok");
            Self::GIVEUP_WAIT
        } else {
            job_log!(error, job, owner, "[job], cli-session not in L2W.wait");
            self.lgate
                .send_giveup_wait_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
            Self::FIN
        };
        job.transit(next);
        true
    }

    /// PDB: `GiveupWaitGameWorldJob::giveupWait` (LobbyDaemon 0x530d0).
    fn giveup_wait(&self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(srvloc) = owner.srvloc else {
            job_log!(error, job, owner, "[job], null residence");
            self.lgate
                .send_giveup_wait_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        if srvloc.kind != 0 {
            job_log!(
                error,
                job,
                owner,
                "[job], invalid residence",
                kind = srvloc.kind,
                wid = srvloc.wid
            );
            self.lgate
                .send_giveup_wait_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        }
        owner.leave();
        owner.state = CliState::S2_0;
        self.lgate.send_giveup_wait_ok(env.cx, owner.clikey);
        job_log!(
            debug,
            job,
            owner,
            "[job], giveup wait ok",
            wid = srvloc.wid,
            pcid = hex(srvloc.pcid)
        );
        job.transit(Self::FIN);
        true
    }
}
