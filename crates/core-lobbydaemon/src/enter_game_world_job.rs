//! The entry of a session into a game world after the world checked the token. C++ file: `EnterGameWorldJob.cpp`.

use proto::lobby_game::LobbyGameFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel::GamedChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::logout_in_game_world_job::hex;

/// PDB: `EnterGameWorldJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct EnterGameWorldJob {
    /// PDB: `_gamed`.
    gamed: GamedChannel,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
}

impl EnterGameWorldJob {
    /// PDB: `EnterGameWorldJob::_def` (LobbyDaemon 0x201910).
    /// PDB: `EnterGameWorldJob::GetDefinition` (LobbyDaemon 0x84e00) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 11,
        fin: Self::FIN,
        desc: "EnterGameWorldJob",
    };

    /// PDB: `EnterGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `EnterGameWorldJob::ENTER_GAME_WORLD`.
    pub const ENTER_GAME_WORLD: i32 = 1;
    /// PDB: `EnterGameWorldJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 117 is in `EnterGameWorldJob::work` (0x85080).
    pub const TASK_INIT: i32 = 117;

    /// PDB: `EnterGameWorldJob::Initialize` (LobbyDaemon 0x84f30). `None` = the C++ result false.
    #[must_use]
    pub fn initialize(gamed: GamedChannel, gametid: u64, pcid: u64) -> Option<Self> {
        if gametid == 0 || pcid == 0 {
            tracing::error!(
                wid = gamed.wid,
                game_tid = hex(gametid),
                pcid = hex(pcid),
                "[job], invalid parameter"
            );
            return None;
        }
        Some(Self { gamed, gametid, pcid })
    }

    /// PDB: `EnterGameWorldJob::work` (LobbyDaemon 0x85080).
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
        if job.state == Self::ENTER_GAME_WORLD && task == 0 {
            return self.enter_game_world(job, owner, env);
        }
        result
    }

    /// PDB: `EnterGameWorldJob::init` (LobbyDaemon 0x850c0).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let (tid, pcid) = (hex(self.gametid), hex(self.pcid));
        if owner.state != CliState::S3_3 {
            job_log!(error, job, owner, "[job], invalid state", tid = tid, pcid = pcid);
            self.gamed
                .send_enter_world_fail(env.cx, self.gametid, R::LOBBYGAME_INVALID_SESSION_STATE);
            return false;
        }
        job_log!(debug, job, owner, "[job], init ok", tid = tid, pcid = pcid);
        job.transit(Self::ENTER_GAME_WORLD);
        true
    }

    /// PDB: `EnterGameWorldJob::enterGameWorld` (LobbyDaemon 0x85240).
    ///
    /// ❓ The C++ body is a `LIFT_STUB`: it builds the enter-world packet with about 40 fragment calls. Only IDA can
    /// settle it. This stand-in sends `EnterWorldFail` with `LOBBYGAME_SYSTEM_ERROR` and ends the job. The session
    /// stays in `CSS_L2W_ok`.
    fn enter_game_world(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], enter game world fail; not lifted",
            tid = hex(self.gametid),
            pcid = hex(self.pcid)
        );
        self.gamed
            .send_enter_world_fail(env.cx, self.gametid, R::LOBBYGAME_SYSTEM_ERROR);
        false
    }
}
