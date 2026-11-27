//! The second password check for a game world. C++ file: `SecondPasswordIsVerifiedJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend};
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::NpLobbyJobTransaction;

/// PDB: `GameSecondPasswordIsVerifiedReqParam`. The gamed packet handler (0x91e80) fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSecondPasswordIsVerifiedReqParam {
    /// PDB: `gamed`.
    pub gamed: Option<GamedChannelStub>,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `type`.
    pub r#type: i8,
    /// PDB: `actionIndex`.
    pub action_index: i8,
}

/// PDB: `SecondPasswordIsVerifiedJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct SecondPasswordIsVerifiedJob {
    /// LIFT: the parameter of the init task. The C++ gives it to `work` with task 129. [`TaskParam`] has no
    /// form for it, so the job holds it from the start.
    param: Option<GameSecondPasswordIsVerifiedReqParam>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannelStub>,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_type`.
    r#type: i8,
    /// PDB: `_actionIndex`.
    action_index: i8,
}

impl SecondPasswordIsVerifiedJob {
    /// PDB: `SecondPasswordIsVerifiedJob::_def` (LobbyDaemon 0x201a10).
    /// PDB: `SecondPasswordIsVerifiedJob::GetDefinition` (LobbyDaemon 0x72110) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 30,
        fin: Self::FIN,
        desc: "SecondPasswordIsVerifiedJob",
    };

    /// PDB: `SecondPasswordIsVerifiedJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `SecondPasswordIsVerifiedJob::IS_VERIFIED`.
    pub const IS_VERIFIED: i32 = 1;
    /// PDB: `SecondPasswordIsVerifiedJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 130 is in `SecondPasswordIsVerifiedJob::work` (0x72240).
    pub const TASK_INIT: i32 = 130;
    /// LIFT: the task "the NP side answered". The literal 64 is in `work` and in
    /// `Handle_SrvSecondPassword_IsVerified`.
    pub const TASK_RESPONSE: i32 = 64;
    /// LIFT: the task "the NP side did not answer". The literal 65 is in `work` and in `requestIsVerified`.
    pub const TASK_EXPIRE: i32 = 65;

    /// LIFT: the C++ constructor. The callers inline it. `param` is the parameter of the init task.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyGamePacketHandler (0x91e80) not ported")
    )]
    pub(crate) const fn new(param: Option<GameSecondPasswordIsVerifiedReqParam>) -> Self {
        Self {
            param,
            gamed: None,
            gametid: 0,
            pcid: 0,
            r#type: 0,
            action_index: 0,
        }
    }

    /// PDB: `SecondPasswordIsVerifiedJob::work` (LobbyDaemon 0x72240).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        let mut task = task;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        if job.state == Self::IS_VERIFIED {
            match task {
                0 => return self.request_is_verified(job, owner, env),
                Self::TASK_RESPONSE => return self.response_is_verified(job, owner, param),
                Self::TASK_EXPIRE => return self.expire_is_verified(job, owner),
                _ => {}
            }
        }
        result
    }

    // LIFT: the wid in the logs: `_gamed->_rawChannel->GetId()`, or 0.
    fn wid(&self) -> i16 {
        self.gamed.map_or(0, |g| g.wid)
    }

    // LIFT: no PDB name. `_gamed->SendSecondPasswordIsVerifiedFail(_gametid, _pcid, error)`.
    fn send_fail(&self, error: i16) {
        if let Some(gamed) = self.gamed {
            gamed.send(GamedSend::SecondPasswordIsVerifiedFail {
                tid: self.gametid,
                pcid: self.pcid,
                error,
            });
        }
    }

    // LIFT: no PDB name. `_gamed->SendSecondPasswordGetStatusFail(_gametid, _pcid, error)`.
    fn send_get_status_fail(&self, error: i16) {
        if let Some(gamed) = self.gamed {
            gamed.send(GamedSend::SecondPasswordGetStatusFail {
                tid: self.gametid,
                pcid: self.pcid,
                error,
            });
        }
    }

    /// PDB: `SecondPasswordIsVerifiedJob::init` (LobbyDaemon 0x722c0).
    fn init(&mut self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        let Some(p) = self.param.take() else {
            job_log!(error, job, owner, "[job], null parameter");
            return false;
        };
        if p.gamed.is_none() {
            job_log!(error, job, owner, "[job], invalid gamed channel parameter");
            return false;
        }
        self.gamed = p.gamed;
        self.gametid = p.gametid;
        self.pcid = p.pcid;
        self.r#type = p.r#type;
        self.action_index = p.action_index;
        if owner.state != CliState::S4_0 {
            job_log!(
                error,
                job,
                owner,
                "[job], cli-session not in game-world",
                wid = self.wid(),
                game_tid = self.gametid,
                pcid = self.pcid,
                second_password_type = self.r#type,
                second_password_action_index = self.action_index
            );
            // PARITY: the C++ sends the get-status fail packet here, not the is-verified fail packet.
            self.send_get_status_fail(6);
            return false;
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], init ok",
            wid = self.wid(),
            game_tid = self.gametid,
            pcid = self.pcid,
            second_password_type = self.r#type,
            second_password_action_index = self.action_index
        );
        job.transit(Self::IS_VERIFIED);
        true
    }

    /// PDB: `SecondPasswordIsVerifiedJob::requestIsVerified` (LobbyDaemon 0x72640).
    fn request_is_verified(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        if env.np.is_available() {
            let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE));
            // PARITY: the C++ gives the `char` action index as an `unsigned int` (sign extension).
            if env.np.send_request_second_password_is_verified(
                env.cx,
                tran,
                owner.acb.user_id,
                i32::from(self.r#type),
                i32::from(self.action_index).cast_unsigned(),
            ) {
                job_log!(debug, job, owner, "[job], req sent");
                return true;
            }
        }
        job_log!(error, job, owner, "[job], np not available");
        self.send_fail(7);
        false
    }

    /// PDB: `SecondPasswordIsVerifiedJob::responseIsVerified` (LobbyDaemon 0x728d0).
    fn response_is_verified(&self, job: &mut LobbyJob, owner: &CliSession, param: TaskParam<'_>) -> bool {
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], null param");
            self.send_fail(2);
            return false;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], recv resposne is-verified",
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            msg_type = tracing::field::debug(msg.message_type),
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        if msg.is_success() {
            if let Some(gamed) = self.gamed {
                gamed.send(GamedSend::SecondPasswordIsVerifiedOk {
                    tid: self.gametid,
                    pcid: self.pcid,
                });
            }
            job.transit(Self::FIN);
            return true;
        }
        let reason = match msg.error_code {
            0xD05 => 68,
            0xD06 => 69,
            0xD11 => 70,
            0xD12 => 71,
            _ => 1,
        };
        self.send_fail(reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `SecondPasswordIsVerifiedJob::expireIsVerified` (LobbyDaemon 0x72bf0).
    fn expire_is_verified(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(error, job, owner, "[job], expired");
        self.send_fail(7);
        job.transit(Self::FIN);
        true
    }
}
