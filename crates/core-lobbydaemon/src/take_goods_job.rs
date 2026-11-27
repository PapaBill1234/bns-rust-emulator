//! The take of goods into the lobby service item store. C++ file: `TakeGoodsJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `TakeGoodsJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct TakeGoodsJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_tran`.
    tran: LobbyJobTransaction,
    /// PDB: `_goodsId`.
    goods_id: u64,
}

impl TakeGoodsJob {
    /// PDB: `TakeGoodsJob::_def` (LobbyDaemon 0x201950).
    /// PDB: `TakeGoodsJob::GetDefinition` (LobbyDaemon 0x79f00) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 23,
        fin: Self::FIN,
        desc: "TakeGoodsJob",
    };

    /// PDB: `TakeGoodsJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `TakeGoodsJob::TAKE_GOODS`.
    pub const TAKE_GOODS: i32 = 1;
    /// PDB: `TakeGoodsJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task. The literal 21 is in `TakeGoodsJob::work` (0x7a0f0).
    pub const TASK_INIT: i32 = 21;
    /// LIFT: the task "ok ack". The literal 150 is in `work`.
    pub const TASK_OK: i32 = 150;
    /// LIFT: the task "fail ack". The literal 151 is in `work`.
    pub const TASK_FAIL: i32 = 151;
    /// LIFT: the task "no ack". The literal 152 is in `work`.
    pub const TASK_TIMEOUT: i32 = 152;

    /// PDB: `TakeGoodsJob::TakeGoodsJob`.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel, goods_id: u64) -> Self {
        Self {
            lgate,
            tran: LobbyJobTransaction::default(),
            goods_id,
        }
    }

    /// PDB: `TakeGoodsJob::work` (LobbyDaemon 0x7a0f0).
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
        if job.state == Self::TAKE_GOODS {
            result = match task {
                0 => self.take_goods_req(job, owner, env),
                Self::TASK_OK => self.take_goods_ok(job, owner, env, param),
                Self::TASK_FAIL => self.take_goods_fail(job, owner, env, param),
                Self::TASK_TIMEOUT => self.take_goods_timeout(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// PDB: `TakeGoodsJob::init` (LobbyDaemon 0x7a190).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        // PARITY: the C++ logs the address of the channel. The port logs the wid.
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            gate_wid = self.lgate.wid,
            goods_id = self.goods_id
        );
        let reason = if self.goods_id == 0 {
            job_log!(error, job, owner, "[job], invalid parameter");
            Some(R::LOBBYLOBBYGATE_INVALID_PARAMETER)
        } else if owner.state != CliState::S2_0 {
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
                self.lgate.send_take_goods_fail(env.cx, owner.clikey, reason);
                Self::FIN
            }
            None => Self::TAKE_GOODS,
        };
        job.transit(next);
        true
    }

    /// PDB: `TakeGoodsJob::takeGoodsReq` (LobbyDaemon 0x7a540).
    fn take_goods_req(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        let t = *self.tran.set(job, Self::TASK_TIMEOUT);
        if !env
            .acciv
            .send_take_goods_req(env.cx, Some(t), &owner.acb.id, self.goods_id)
        {
            job_log!(error, job, owner, "[job], unsent");
            self.lgate
                .send_take_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
            job.transit(Self::FIN);
            return true;
        }
        job_log!(debug, job, owner, "[job], take goods req sent");
        true
    }

    /// PDB: `TakeGoodsJob::takeGoodsOk` (LobbyDaemon 0x7a6d0).
    fn take_goods_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::TakeGoods(items) = param else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            self.lgate
                .send_take_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        job_log!(debug, job, owner, "[job], ok recv", item_count = items.len());
        self.lgate
            .send_take_goods_ok(env.cx, owner.clikey, self.goods_id, items);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `TakeGoodsJob::takeGoodsFail` (LobbyDaemon 0x7a8d0).
    fn take_goods_fail(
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
                // The account inventory reasons 15..=19 map to the gate reasons 166..=170.
                15..=19 => R(reason.cast_unsigned() + 151),
                _ => R::LOBBYLOBBYGATE_SYSTEM_ERROR,
            }
        } else {
            job_log!(error, job, owner, "[job], invalid param on fail ack");
            R::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.lgate.send_take_goods_fail(env.cx, owner.clikey, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `TakeGoodsJob::takeGoodsTimeout` (LobbyDaemon 0x7ab30).
    fn take_goods_timeout(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.lgate
            .send_take_goods_fail(env.cx, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }
}
