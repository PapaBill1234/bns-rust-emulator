//! The second password status for a game world. C++ file: `SecondPasswordGetStatusJob.cpp`.

use crate::Env;
use crate::cli_session::CliSession;
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend};
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{NpLobbyJobTransaction, NpMessageBody, ResponseSecondPasswordGetStatus};

/// PDB: `GameSecondPasswordGetStatusReqParam`. The gamed packet handler (0x91ab0) fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSecondPasswordGetStatusReqParam {
    /// PDB: `gamed`.
    pub gamed: Option<GamedChannelStub>,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `type`.
    pub r#type: i8,
}

/// PDB: `SecondPasswordGetStatusJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct SecondPasswordGetStatusJob {
    /// LIFT: the parameter of the init task. The C++ gives it to `work` with task 129. [`TaskParam`] has no
    /// form for it, so the job holds it from the start.
    param: Option<GameSecondPasswordGetStatusReqParam>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannelStub>,
    /// PDB: `_gametid`.
    gametid: u64,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_type`.
    r#type: i8,
}

impl SecondPasswordGetStatusJob {
    /// PDB: `SecondPasswordGetStatusJob::_def` (LobbyDaemon 0x201a30).
    /// PDB: `SecondPasswordGetStatusJob::GetDefinition` (LobbyDaemon 0x71550) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 29,
        fin: Self::FIN,
        desc: "SecondPasswordGetStatusJob",
    };

    /// PDB: `SecondPasswordGetStatusJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `SecondPasswordGetStatusJob::GET_STATUS`.
    pub const GET_STATUS: i32 = 1;
    /// PDB: `SecondPasswordGetStatusJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task of the job. The literal 129 is in `SecondPasswordGetStatusJob::work` (0x71680).
    pub const TASK_INIT: i32 = 129;
    /// LIFT: the task "the NP side answered". The literal 62 is in `work` and in
    /// `Handle_CommonSecondPassword_GetStatus`.
    pub const TASK_RESPONSE: i32 = 62;
    /// LIFT: the task "the NP side did not answer". The literal 63 is in `work` and in `requestGetStatus`.
    pub const TASK_EXPIRE: i32 = 63;

    /// LIFT: the C++ constructor. The callers inline it. `param` is the parameter of the init task.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyGamePacketHandler (0x91ab0) not ported")
    )]
    pub(crate) const fn new(param: Option<GameSecondPasswordGetStatusReqParam>) -> Self {
        Self {
            param,
            gamed: None,
            gametid: 0,
            pcid: 0,
            r#type: 0,
        }
    }

    /// PDB: `SecondPasswordGetStatusJob::work` (LobbyDaemon 0x71680).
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
        if job.state == Self::GET_STATUS {
            match task {
                0 => return self.request_get_status(job, owner, env),
                Self::TASK_RESPONSE => return self.response_get_status(job, owner, param),
                Self::TASK_EXPIRE => return self.expire_get_status(job, owner),
                _ => {}
            }
        }
        result
    }

    // LIFT: the wid in the logs: `_gamed->_rawChannel->GetId()`, or 0.
    fn wid(&self) -> i16 {
        self.gamed.map_or(0, |g| g.wid)
    }

    // LIFT: no PDB name. `_gamed->SendSecondPasswordGetStatusFail(_gametid, _pcid, error)`.
    fn send_fail(&self, error: i16) {
        if let Some(gamed) = self.gamed {
            gamed.send(GamedSend::SecondPasswordGetStatusFail {
                tid: self.gametid,
                pcid: self.pcid,
                error,
            });
        }
    }

    /// PDB: `SecondPasswordGetStatusJob::init` (LobbyDaemon 0x71700).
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
        if owner.state != CliState::S4_0 {
            job_log!(
                error,
                job,
                owner,
                "[job], cli-session not in game-world",
                wid = self.wid(),
                game_tid = self.gametid,
                pcid = self.pcid,
                second_password_type = self.r#type
            );
            self.send_fail(6);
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
            second_password_type = self.r#type
        );
        job.transit(Self::GET_STATUS);
        true
    }

    /// PDB: `SecondPasswordGetStatusJob::requestGetStatus` (LobbyDaemon 0x71a60).
    fn request_get_status(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        if env.np.is_available() {
            let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE));
            if env.np.send_request_second_password_get_status(
                env.cx,
                tran,
                owner.acb.user_id,
                i32::from(self.r#type),
            ) {
                job_log!(debug, job, owner, "[job], req sent");
                return true;
            }
        }
        job_log!(error, job, owner, "[job], np not available");
        self.send_fail(7);
        false
    }

    /// PDB: `SecondPasswordGetStatusJob::responseGetStatus` (LobbyDaemon 0x71ce0).
    ///
    /// LIFT: a response with no `SecondPasswordGetStatus` body (the NP codec gave none) reads as the zero
    /// struct.
    fn response_get_status(&self, job: &mut LobbyJob, owner: &CliSession, param: TaskParam<'_>) -> bool {
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], null param");
            self.send_fail(2);
            return false;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], recv resposne get-status",
            np_tid = msg.txn_id,
            cmd = msg.command.0,
            msg_type = tracing::field::debug(msg.message_type),
            status_code = msg.status_code,
            reason = msg.reason_text(),
            error_code = msg.error_code
        );
        if msg.is_success() {
            let res = if let NpMessageBody::SecondPasswordGetStatus(res) = msg.body {
                res
            } else {
                ResponseSecondPasswordGetStatus::default()
            };
            if let Some(gamed) = self.gamed {
                gamed.send(GamedSend::SecondPasswordGetStatusOk {
                    tid: self.gametid,
                    pcid: self.pcid,
                    blocked: i8::from(res.block_status == 1),
                    // PARITY: the C++ gives the `unsigned int` counts as `int` and the mask as `__int64`.
                    auth_fail_limit_count: res.auth_fail_limit_count.cast_signed(),
                    auth_fail_count: res.auth_fail_count.cast_signed(),
                    blocked_until: res.blocked_until,
                    delete_at: res.delete_at,
                    action_mask: res.action_mask.cast_signed(),
                });
            }
            job.transit(Self::FIN);
            return true;
        }
        let reason = if msg.error_code == 3333 { 67 } else { 1 };
        self.send_fail(reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `SecondPasswordGetStatusJob::expireGetStatus` (LobbyDaemon 0x72010).
    fn expire_get_status(&self, job: &mut LobbyJob, owner: &CliSession) -> bool {
        job_log!(error, job, owner, "[job], expired");
        self.send_fail(7);
        job.transit(Self::FIN);
        true
    }
}
