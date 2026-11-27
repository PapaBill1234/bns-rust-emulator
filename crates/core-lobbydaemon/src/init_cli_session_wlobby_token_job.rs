//! The job that moves a session from a game world back to a gate. C++ file: `InitCliSessionWlobbyTokenJob.cpp`.

use crate::Env;
use crate::cli_session::{CliSession, Presence};
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use proto::lobby_lobby_gate::LobbyLobbyGateFailReason;

/// PDB: `InitCliSessionWlobbyTokenJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct InitCliSessionWlobbyTokenJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_gatekey`.
    gatekey: u64,
}

impl InitCliSessionWlobbyTokenJob {
    /// PDB: `InitCliSessionWlobbyTokenJob::_def` (LobbyDaemon 0x201c50).
    /// PDB: `InitCliSessionWlobbyTokenJob::GetDefinition` (LobbyDaemon 0x54830) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 14,
        fin: Self::FIN,
        desc: "InitCliSessionWlobbyTokenJob",
    };

    /// PDB: `InitCliSessionWlobbyTokenJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `InitCliSessionWlobbyTokenJob::INIT_CLISESSION_OK`.
    pub const INIT_CLISESSION_OK: i32 = 1;
    /// PDB: `InitCliSessionWlobbyTokenJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 14 is in `InitCliSessionWlobbyTokenJob::work` (0x54aa0).
    pub const TASK_INIT: i32 = 14;

    /// PDB: `InitCliSessionWlobbyTokenJob::Initialize` (LobbyDaemon 0x54960).
    ///
    /// LIFT: the gate is not a pointer, so only the gate key can be bad.
    #[must_use]
    pub fn initialize(lgate: LobbyGateChannel, gatekey: u64) -> Option<Self> {
        if gatekey == 0 {
            tracing::error!(
                gate_wid = lgate.wid,
                gate_key = gatekey,
                "[job], invalid parameter"
            );
            return None;
        }
        Some(Self { lgate, gatekey })
    }

    /// PDB: `InitCliSessionWlobbyTokenJob::work` (LobbyDaemon 0x54aa0).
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
        if job.state == Self::INIT_CLISESSION_OK && task == 0 {
            return self.init_ok(job, owner, env);
        }
        result
    }

    /// PDB: `InitCliSessionWlobbyTokenJob::init` (LobbyDaemon 0x54ae0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        if owner.state != CliState::S5_1 {
            job_log!(error, job, owner, "[job], invalid state");
            self.lgate.send_init_session_with_lobby_token_fail(
                env.cx,
                self.gatekey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
            );
            return false;
        }
        job_log!(debug, job, owner, "[job], init ok", gate_key = self.gatekey);
        job.transit(Self::INIT_CLISESSION_OK);
        true
    }

    /// PDB: `InitCliSessionWlobbyTokenJob::initOk` (LobbyDaemon 0x54c40).
    fn init_ok(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        owner.close_presence(env);
        let presence = Presence::AnonymousLobbyGate {
            lgate: self.lgate,
            gatekey: self.gatekey,
        };
        if !owner.set_presence(env.index, Some(presence)) {
            job_log!(
                error,
                job,
                owner,
                "[job], set anonymous lobby-gate presence fail",
                gate_wid = self.lgate.wid,
                gate_key = self.gatekey
            );
            owner.state = CliState::S6_0;
            owner.finalize(env);
            self.lgate.send_init_session_with_lobby_token_fail(
                env.cx,
                self.gatekey,
                LobbyLobbyGateFailReason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            );
            return false;
        }
        owner.leave();
        owner.state = CliState::S5_2;
        job_log!(debug, job, owner, "[job], cli-session respawned");
        self.lgate
            .send_init_session_with_lobby_token_ok(env.cx, self.gatekey, owner.clikey);
        job.transit(Self::FIN);
        true
    }
}
