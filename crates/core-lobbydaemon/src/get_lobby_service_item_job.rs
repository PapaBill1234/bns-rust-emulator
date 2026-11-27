//! One lobby service item of an account. C++ file: `GetLobbyServiceItemJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `GetLobbyServiceItemJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct GetLobbyServiceItemJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_tran`.
    tran: LobbyJobTransaction,
    /// PDB: `_itemInstanceId`.
    item_instance_id: u64,
}

impl GetLobbyServiceItemJob {
    /// PDB: `GetLobbyServiceItemJob::_def` (LobbyDaemon 0x201c90).
    /// PDB: `GetLobbyServiceItemJob::GetDefinition` (LobbyDaemon 0x52060) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 25,
        fin: Self::FIN,
        desc: "GetLobbyServiceItemJob",
    };

    /// PDB: `GetLobbyServiceItemJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `GetLobbyServiceItemJob::GET_LOBBY_SERVICE_ITEM`.
    pub const GET_LOBBY_SERVICE_ITEM: i32 = 1;
    /// PDB: `GetLobbyServiceItemJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task. The literal 23 is in `GetLobbyServiceItemJob::work` (0x52250).
    pub const TASK_INIT: i32 = 23;
    /// LIFT: the task "ok ack". The literal 156 is in `work`.
    pub const TASK_OK: i32 = 156;
    /// LIFT: the task "fail ack". The literal 157 is in `work`.
    pub const TASK_FAIL: i32 = 157;
    /// LIFT: the task "no ack". The literal 158 is in `work`.
    pub const TASK_TIMEOUT: i32 = 158;

    /// PDB: `GetLobbyServiceItemJob::GetLobbyServiceItemJob`.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel, item_instance_id: u64) -> Self {
        Self {
            lgate,
            tran: LobbyJobTransaction::default(),
            item_instance_id,
        }
    }

    /// PDB: `GetLobbyServiceItemJob::work` (LobbyDaemon 0x52250).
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
        if job.state == Self::GET_LOBBY_SERVICE_ITEM {
            result = match task {
                0 => self.get_lobby_service_item_req(job, owner, env),
                Self::TASK_OK => self.get_lobby_service_item_ok(job, owner, env, param),
                Self::TASK_FAIL => self.get_lobby_service_item_fail(job, owner, env, param),
                Self::TASK_TIMEOUT => self.get_lobby_service_item_timeout(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// LIFT: the gate fail send with the item instance id of the job.
    fn send_fail(&self, env: &mut Env<'_, '_>, clikey: u64, reason: R) {
        self.lgate
            .send_get_lobby_service_item_info_fail(env.cx, clikey, self.item_instance_id, reason);
    }

    /// PDB: `GetLobbyServiceItemJob::init` (LobbyDaemon 0x522f0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        // PARITY: the C++ logs the address of the channel. The port logs the wid.
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            gate_wid = self.lgate.wid,
            item_instance_id = self.item_instance_id
        );
        let reason = if owner.state != CliState::S2_0 {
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
                self.send_fail(env, owner.clikey, reason);
                Self::FIN
            }
            None => Self::GET_LOBBY_SERVICE_ITEM,
        };
        job.transit(next);
        true
    }

    /// PDB: `GetLobbyServiceItemJob::getLobbyServiceItemReq` (LobbyDaemon 0x52620).
    fn get_lobby_service_item_req(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self.tran.set(job, Self::TASK_TIMEOUT);
        if !env.acciv.send_retrieve_single_warehouse_item_req(
            env.cx,
            Some(t),
            self.item_instance_id,
            &owner.acb.id,
            0,
        ) {
            job_log!(error, job, owner, "[job], unsent");
            self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
            job.transit(Self::FIN);
            return true;
        }
        job_log!(debug, job, owner, "[job], list item req sent");
        true
    }

    /// PDB: `GetLobbyServiceItemJob::getLobbyServiceItemOk` (LobbyDaemon 0x527b0).
    fn get_lobby_service_item_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::Item(item) = param else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        let Some(item) = item else {
            job_log!(error, job, owner, "[job], null item");
            self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        job_log!(debug, job, owner, "[job], ok recv");
        self.lgate
            .send_get_lobby_service_item_info_ok(env.cx, owner.clikey, item);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `GetLobbyServiceItemJob::getLobbyServiceItemFail` (LobbyDaemon 0x529d0).
    fn get_lobby_service_item_fail(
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
                3 => R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
                20 => R(171),
                _ => R::LOBBYLOBBYGATE_SYSTEM_ERROR,
            }
        } else {
            job_log!(error, job, owner, "[job], invalid param on fail ack");
            R::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.send_fail(env, owner.clikey, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `GetLobbyServiceItemJob::getLobbyServiceItemTimeout` (LobbyDaemon 0x52be0).
    fn get_lobby_service_item_timeout(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
        job.transit(Self::FIN);
        true
    }
}
