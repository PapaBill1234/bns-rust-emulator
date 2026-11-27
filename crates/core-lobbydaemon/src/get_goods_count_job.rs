//! The goods count of an account. C++ file: `GetGoodsCountJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `GetGoodsCountJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct GetGoodsCountJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_tran`.
    tran: LobbyJobTransaction,
}

impl GetGoodsCountJob {
    /// PDB: `GetGoodsCountJob::_def` (LobbyDaemon 0x201cb0).
    /// PDB: `GetGoodsCountJob::GetDefinition` (LobbyDaemon 0x51460) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 21,
        fin: Self::FIN,
        desc: "GetGoodsCountJob",
    };

    /// PDB: `GetGoodsCountJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `GetGoodsCountJob::GET_GOODS_COUNT`.
    pub const GET_GOODS_COUNT: i32 = 1;
    /// PDB: `GetGoodsCountJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task. The literal 19 is in `GetGoodsCountJob::work` (0x51640).
    pub const TASK_INIT: i32 = 19;
    /// LIFT: the task "ok ack". The literal 144 is in `work`.
    pub const TASK_OK: i32 = 144;
    /// LIFT: the task "fail ack". The literal 145 is in `work`.
    pub const TASK_FAIL: i32 = 145;
    /// LIFT: the task "no ack". The literal 146 is in `work`.
    pub const TASK_TIMEOUT: i32 = 146;

    /// PDB: `GetGoodsCountJob::GetGoodsCountJob`.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel) -> Self {
        Self {
            lgate,
            tran: LobbyJobTransaction::default(),
        }
    }

    /// PDB: `GetGoodsCountJob::work` (LobbyDaemon 0x51640).
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner, env);
            task = 0;
        }
        if job.state == Self::GET_GOODS_COUNT {
            result = match task {
                0 => self.get_goods_count_req(job, owner, env),
                Self::TASK_OK => self.get_goods_count_ok(job, owner, env, param),
                Self::TASK_FAIL => self.get_goods_count_fail(job, owner, env, param),
                Self::TASK_TIMEOUT => self.get_goods_count_timeout(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// PDB: `GetGoodsCountJob::init` (LobbyDaemon 0x516e0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        // PARITY: the C++ logs the address of the channel. The port logs the wid.
        job_log!(debug, job, owner, "[job], init param", gate_wid = self.lgate.wid);
        let reason = if owner.state != CliState::S2_0 && owner.state != CliState::S1_3 {
            job_log!(error, job, owner, "[job], cli-session not in lobby");
            Some(R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)
        } else if !env.acciv.is_available() {
            job_log!(error, job, owner, "[job], init fail; account-inventory N/A");
            Some(R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)
        } else {
            job_log!(debug, job, owner, "[job], init ok");
            None
        };
        let next = match reason {
            Some(reason) => {
                self.lgate.send_get_goods_count_fail(env.cx, owner.clikey, reason);
                Self::FIN
            }
            None => Self::GET_GOODS_COUNT,
        };
        job.transit(next);
        true
    }

    /// PDB: `GetGoodsCountJob::getGoodsCountReq` (LobbyDaemon 0x51a00).
    fn get_goods_count_req(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self.tran.set(job, Self::TASK_TIMEOUT);
        if !env.acciv.send_get_goods_count_req(env.cx, Some(t), &owner.acb.id) {
            job_log!(error, job, owner, "[job], get goods count req fail; unsent");
            self.lgate.send_get_goods_count_fail(
                env.cx,
                owner.clikey,
                R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
            job.transit(Self::FIN);
            return true;
        }
        job_log!(debug, job, owner, "[job], get goods count req ok");
        true
    }

    /// PDB: `GetGoodsCountJob::getGoodsCountOk` (LobbyDaemon 0x51b80).
    fn get_goods_count_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::Int(count) = param else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            self.lgate
                .send_get_goods_count_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        job_log!(debug, job, owner, "[job], ok recv", count = count);
        self.lgate.send_get_goods_count_ok(env.cx, owner.clikey, count);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `GetGoodsCountJob::getGoodsCountFail` (LobbyDaemon 0x51d60).
    fn get_goods_count_fail(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let reason = if let TaskParam::Short(reason) = param {
            job_log!(debug, job, owner, "[job], fail recv", reason = reason);
            match reason {
                3 | 5 => R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
                _ => R::LOBBYLOBBYGATE_SYSTEM_ERROR,
            }
        } else {
            job_log!(error, job, owner, "[job], invalid param on fail ack");
            R::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.lgate.send_get_goods_count_fail(env.cx, owner.clikey, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `GetGoodsCountJob::getGoodsCountTimeout` (LobbyDaemon 0x51f60).
    fn get_goods_count_timeout(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.lgate
            .send_get_goods_count_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }
}
