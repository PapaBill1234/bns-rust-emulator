//! The goods list of an account. C++ file: `ListGoodsJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `ListGoodsJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct ListGoodsJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_tran`.
    tran: LobbyJobTransaction,
    /// PDB: `_languageCode`.
    language_code: u8,
}

impl ListGoodsJob {
    /// PDB: `ListGoodsJob::_def` (LobbyDaemon 0x201c30).
    /// PDB: `ListGoodsJob::GetDefinition` (LobbyDaemon 0x54ee0) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 22,
        fin: Self::FIN,
        desc: "ListGoodsJob",
    };

    /// PDB: `ListGoodsJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `ListGoodsJob::LIST_GOODS`.
    pub const LIST_GOODS: i32 = 1;
    /// PDB: `ListGoodsJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task. The literal 20 is in `ListGoodsJob::work` (0x550c0).
    pub const TASK_INIT: i32 = 20;
    /// LIFT: the task "ok ack". The literal 147 is in `work`.
    pub const TASK_OK: i32 = 147;
    /// LIFT: the task "fail ack". The literal 148 is in `work`.
    pub const TASK_FAIL: i32 = 148;
    /// LIFT: the task "no ack". The literal 149 is in `work`.
    pub const TASK_TIMEOUT: i32 = 149;

    /// PDB: `ListGoodsJob::ListGoodsJob`.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel) -> Self {
        Self {
            lgate,
            tran: LobbyJobTransaction::default(),
            language_code: 0,
        }
    }

    /// PDB: `ListGoodsJob::work` (LobbyDaemon 0x550c0).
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
            result = self.init(job, owner, env, param.clone());
            task = 0;
        }
        if job.state == Self::LIST_GOODS {
            result = match task {
                0 => self.list_goods_req(job, owner, env),
                Self::TASK_OK => self.list_goods_ok(job, owner, env, param),
                Self::TASK_FAIL => self.list_goods_fail(job, owner, env, param),
                Self::TASK_TIMEOUT => self.list_goods_timeout(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// PDB: `ListGoodsJob::init` (LobbyDaemon 0x55160).
    fn init(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        // PARITY: the C++ logs the address of the channel. The port logs the wid.
        job_log!(debug, job, owner, "[job], init param", gate_wid = self.lgate.wid);
        let reason = if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session not in lobby");
            Some(R::LOBBYLOBBYGATE_INVALID_SESSION_STATE)
        } else {
            if let TaskParam::Char(language_code) = param {
                self.language_code = language_code;
            }
            if env.acciv.is_available() {
                job_log!(debug, job, owner, "[job], init ok");
                None
            } else {
                job_log!(error, job, owner, "[job], init fail; account-inventory N/A");
                Some(R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)
            }
        };
        let next = match reason {
            Some(reason) => {
                self.lgate.send_list_goods_fail(env.cx, owner.clikey, reason);
                Self::FIN
            }
            None => Self::LIST_GOODS,
        };
        job.transit(next);
        true
    }

    /// PDB: `ListGoodsJob::listGoodsReq` (LobbyDaemon 0x55490).
    fn list_goods_req(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let t = *self.tran.set(job, Self::TASK_TIMEOUT);
        if !env
            .acciv
            .send_list_goods_req(env.cx, Some(t), &owner.acb.id, self.language_code)
        {
            job_log!(error, job, owner, "[job], unsent");
            self.lgate
                .send_list_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
            job.transit(Self::FIN);
            return true;
        }
        job_log!(debug, job, owner, "[job], list goods req sent");
        true
    }

    /// PDB: `ListGoodsJob::listGoodsOk` (LobbyDaemon 0x55620).
    fn list_goods_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::Goods(goods_list) = param else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            self.lgate
                .send_list_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], ok recv",
            goods_count = goods_list.len()
        );
        self.lgate.send_list_goods_ok(env.cx, owner.clikey, goods_list);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `ListGoodsJob::listGoodsFail` (LobbyDaemon 0x55820).
    fn list_goods_fail(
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
        self.lgate.send_list_goods_fail(env.cx, owner.clikey, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `ListGoodsJob::listGoodsTimeout` (LobbyDaemon 0x55a20).
    fn list_goods_timeout(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.lgate
            .send_list_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }
}
