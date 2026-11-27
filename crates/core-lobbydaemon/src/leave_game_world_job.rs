//! The move of a session from a game world back to the lobby. C++ file: `LeaveGameWorldJob.cpp`.

use proto::lobby_game::LobbyGameFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel::GamedChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, job_log};
use crate::lobby_predefine::CliState;
use crate::lobby_token::Kind;
use crate::logout_in_game_world_job::hex;

/// PDB: `LeaveGameWorldJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct LeaveGameWorldJob {
    /// PDB: `_gamed`.
    gamed: GamedChannel,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_leaveWorldTokenKey`.
    leave_world_token_key: u64,
}

impl LeaveGameWorldJob {
    /// PDB: `LeaveGameWorldJob::_def` (LobbyDaemon 0x2018d0).
    /// PDB: `LeaveGameWorldJob::GetDefinition` (LobbyDaemon 0x877b0) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 13,
        fin: Self::FIN,
        desc: "LeaveGameWorldJob",
    };

    /// PDB: `LeaveGameWorldJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `LeaveGameWorldJob::LEAVE_GAME_WORLD`.
    pub const LEAVE_GAME_WORLD: i32 = 1;
    /// PDB: `LeaveGameWorldJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 119 is in `LeaveGameWorldJob::work` (0x87a00).
    pub const TASK_INIT: i32 = 119;

    /// PDB: `LeaveGameWorldJob::Initialize` (LobbyDaemon 0x878e0). `None` = the C++ result false.
    #[must_use]
    pub fn initialize(gamed: GamedChannel, gametid: u64, pcid: u64) -> Option<Self> {
        if gametid == 0 || pcid == 0 {
            tracing::error!(
                game_tid = hex(gametid),
                pcid = hex(pcid),
                "[job], invalid parameter"
            );
            return None;
        }
        Some(Self {
            gamed,
            gametid,
            pcid,
            leave_world_token_key: 0,
        })
    }

    /// PDB: `LeaveGameWorldJob::work` (LobbyDaemon 0x87a00).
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
        if job.state == Self::LEAVE_GAME_WORLD && task == 0 {
            return self.leave_game_world(job, owner, env);
        }
        result
    }

    /// PDB: `LeaveGameWorldJob::init` (LobbyDaemon 0x87a40).
    fn init(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let (wid, game_tid, pcid) = (self.gamed.wid, hex(self.gametid), hex(self.pcid));
        if owner.state != CliState::S4_0 {
            job_log!(error, job, owner, "[job], invalid state");
            self.gamed
                .send_leave_world_fail(env.cx, self.gametid, R::LOBBYGAME_INVALID_SESSION_STATE);
            return false;
        }
        let Some(pc) = owner.get_playing_character() else {
            job_log!(
                error,
                job,
                owner,
                "[job], no such pc",
                wid = wid,
                game_tid = game_tid,
                pcid = pcid
            );
            self.gamed.send_leave_world_fail(
                env.cx,
                self.gametid,
                R::LOBBYGAME_LEAVEWORLDFAILREASON_NO_SUCH_CHARACTER,
            );
            return false;
        };
        if pc.db.pcid != self.pcid {
            job_log!(
                error,
                job,
                owner,
                "[job], not playing pc",
                wid = wid,
                game_tid = game_tid,
                pcid = pcid
            );
            self.gamed.send_leave_world_fail(
                env.cx,
                self.gametid,
                R::LOBBYGAME_LEAVEWORLDFAILREASON_NOT_PLAYING_CHARACTER,
            );
            return false;
        }
        if pc.db.belonging_world != wid {
            job_log!(
                error,
                job,
                owner,
                "[job], not belonging world",
                wid = wid,
                game_tid = game_tid,
                pcid = pcid
            );
            self.gamed.send_leave_world_fail(
                env.cx,
                self.gametid,
                R::LOBBYGAME_LEAVEWORLDFAILREASON_NOT_BELONGING_WORLD,
            );
            return false;
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            wid = wid,
            game_tid = game_tid,
            pcid = pcid
        );
        job.transit(Self::LEAVE_GAME_WORLD);
        true
    }

    /// PDB: `LeaveGameWorldJob::leaveGameWorld` (LobbyDaemon 0x87e90).
    ///
    /// LIFT: `ServiceLocation::OnLeave` (0x3b540) is not ported. See `LogoutInGameWorldJob::logout`.
    fn leave_game_world(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let pcid = self.pcid;
        if let Some(pc) = owner
            .characters
            .iter_mut()
            .find(|c| pcid != 0 && c.db.pcid == pcid)
        {
            pc.end_game_world_play(env);
        } else {
            job_log!(
                error,
                job,
                owner,
                "== CRASH == [job], pc disappear",
                pcid = hex(pcid)
            );
        }
        let Some(tokenkey) = env
            .world
            .tokens
            .issue(Kind::TOKEN_LEAVE_GAME_WORLD, owner.clikey, env.cx.now)
        else {
            job_log!(error, job, owner, "[job], issue token fail; kick cli-session");
            self.gamed
                .send_leave_world_fail(env.cx, self.gametid, R::LOBBYGAME_SYSTEM_ERROR);
            owner.state = CliState::S6_0;
            owner.close_presence(env);
            owner.finalize(env);
            return false;
        };
        self.leave_world_token_key = tokenkey;
        owner.state = CliState::S5_1;
        self.gamed.send_leave_world_ok(env.cx, self.gametid, tokenkey);
        job_log!(debug, job, owner, "[job], leave game world ok");
        job.transit(Self::FIN);
        true
    }
}
