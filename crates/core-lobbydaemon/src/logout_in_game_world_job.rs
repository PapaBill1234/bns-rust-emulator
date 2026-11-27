//! The logout of a session that plays in a game world. C++ file: `LogoutInGameWorldJob.cpp`.

use crate::Env;
use crate::cli_session::{CliSession, Presence};
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;

/// PDB: `LogoutInGameWorldJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct LogoutInGameWorldJob {
    /// PDB: `_wid`. The game world that sent the logout.
    wid: i16,
}

impl LogoutInGameWorldJob {
    /// PDB: `LogoutInGameWorldJob::_def` (LobbyDaemon 0x201b58).
    /// PDB: `LogoutInGameWorldJob::GetDefinition` (LobbyDaemon 0x5aa80) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 12,
        fin: Self::FIN,
        desc: "LogoutInGameWorldJob",
    };

    /// PDB: `LogoutInGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `LogoutInGameWorldJob::LOGOUT`.
    pub const LOGOUT: i32 = 1;
    /// PDB: `LogoutInGameWorldJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 118 is in `LogoutInGameWorldJob::work` (0x5ac80).
    pub const TASK_INIT: i32 = 118;

    /// PDB: `LogoutInGameWorldJob::Initialize` (LobbyDaemon 0x5ab90). `None` = the C++ result false.
    ///
    /// LIFT: the C++ logs with the job fields. The job has no id yet, so this log has the wid only.
    #[must_use]
    pub fn initialize(wid: i16) -> Option<Self> {
        if wid == 0 {
            tracing::error!(wid, "[job], initialize fail; invalid wid");
            return None;
        }
        Some(Self { wid })
    }

    /// PDB: `LogoutInGameWorldJob::work` (LobbyDaemon 0x5ac80).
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
            return Self::logout(job, owner, env);
        }
        result
    }

    /// PDB: `LogoutInGameWorldJob::init` (LobbyDaemon 0x5acc0).
    fn init(&self, job: &mut LobbyJob, owner: &mut CliSession) -> bool {
        let wid = self.wid;
        if owner.state != CliState::S4_0 {
            job_log!(error, job, owner, "[job], invalid state", wid = wid);
            return false;
        }
        let Some(pc) = owner.get_playing_character() else {
            job_log!(error, job, owner, "[job], owner has no playing pc", wid = wid);
            return false;
        };
        let pcid = pc.db.pcid;
        if pc.db.belonging_world != wid {
            job_log!(
                error,
                job,
                owner,
                "[job], not belonging world",
                pcid = hex(pcid),
                wid = wid
            );
            return false;
        }
        owner.state = CliState::S6_0;
        job_log!(debug, job, owner, "[job], init ok", pcid = hex(pcid), wid = wid);
        job.transit(Self::LOGOUT);
        true
    }

    /// PDB: `LogoutInGameWorldJob::logout` (LobbyDaemon 0x5af30).
    ///
    /// LIFT: `ServiceLocation::OnLeave` (0x3b540) changes only the user count of the game world, the stop-play
    /// timer and the mileage. The Rust location keeps none of them, so the call is not ported.
    fn logout(job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(pc) = playing_character_mut(owner) else {
            job_log!(error, job, owner, "== CRASH == [job], pc disappear...");
            owner.finalize(env);
            return false;
        };
        pc.end_game_world_play(env);
        let pcid = pc.db.pcid;
        job_log!(debug, job, owner, "[job], logout ok", pcid = hex(pcid));
        owner.finalize(env);
        job.transit(Self::FIN);
        true
    }
}

/// LIFT: `CliSession::getPlayingCharacter` for a change of the character. No PDB name.
pub(crate) fn playing_character_mut(owner: &mut CliSession) -> Option<&mut crate::character::Character> {
    let Some(Presence::GameWorld { pcid, .. }) = owner.presence else {
        return None;
    };
    if pcid == 0 {
        return None;
    }
    owner.characters.iter_mut().find(|c| c.db.pcid == pcid)
}

/// LIFT: the `0x%I64X` form of the logs. No PDB name.
pub(crate) fn hex(v: u64) -> String {
    format!("0x{v:X}")
}
