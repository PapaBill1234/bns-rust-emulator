//! The list of the lobby service items of an account. C++ file: `ListLobbyServiceItemJob.cpp`.

use proto::lobby_lobby_gate::LobbyLobbyGateFailReason as R;

use crate::Env;
use crate::cli_session::CliSession;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::transaction_channel::LobbyJobTransaction;

/// PDB: `ListLobbyServiceItemJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct ListLobbyServiceItemJob {
    /// PDB: `_lgate`.
    lgate: LobbyGateChannel,
    /// PDB: `_tran`.
    tran: LobbyJobTransaction,
    /// PDB: `_searchType`.
    search_type: u8,
    /// PDB: `_searchKey`.
    search_key: i64,
}

impl ListLobbyServiceItemJob {
    /// PDB: `ListLobbyServiceItemJob::_def` (LobbyDaemon 0x201c10).
    /// PDB: `ListLobbyServiceItemJob::GetDefinition` (LobbyDaemon 0x55b20) returns it.
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 24,
        fin: Self::FIN,
        desc: "ListLobbyServiceItemJob",
    };

    /// PDB: `ListLobbyServiceItemJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `ListLobbyServiceItemJob::LIST_LOBBY_SERVICE_ITEM`.
    pub const LIST_LOBBY_SERVICE_ITEM: i32 = 1;
    /// PDB: `ListLobbyServiceItemJob::FIN`.
    pub const FIN: i32 = 2;

    /// LIFT: the first task. The literal 22 is in `ListLobbyServiceItemJob::work` (0x55d20).
    pub const TASK_INIT: i32 = 22;
    /// LIFT: the task "ok ack". The literal 153 is in `work`.
    pub const TASK_OK: i32 = 153;
    /// LIFT: the task "fail ack". The literal 154 is in `work`.
    pub const TASK_FAIL: i32 = 154;
    /// LIFT: the task "no ack". The literal 155 is in `work`.
    pub const TASK_TIMEOUT: i32 = 155;

    /// PDB: `ListLobbyServiceItemJob::ListLobbyServiceItemJob`.
    #[must_use]
    pub fn new(lgate: LobbyGateChannel, search_type: u8, search_key: i64) -> Self {
        Self {
            lgate,
            tran: LobbyJobTransaction::default(),
            search_type,
            search_key,
        }
    }

    /// PDB: `ListLobbyServiceItemJob::work` (LobbyDaemon 0x55d20).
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
        if job.state == Self::LIST_LOBBY_SERVICE_ITEM {
            result = match task {
                0 => self.list_lobby_service_item_req(job, owner, env),
                Self::TASK_OK => self.list_lobby_service_item_ok(job, owner, env, param),
                Self::TASK_FAIL => self.list_lobby_service_item_fail(job, owner, env, param),
                Self::TASK_TIMEOUT => self.list_lobby_service_item_timeout(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// LIFT: the gate fail send with the search type of the job.
    fn send_fail(&self, env: &mut Env<'_, '_>, clikey: u64, reason: R) {
        self.lgate
            .send_list_lobby_service_item_info_fail(env.cx, clikey, self.search_type, reason);
    }

    /// PDB: `ListLobbyServiceItemJob::init` (LobbyDaemon 0x55dc0).
    fn init(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>) -> bool {
        // PARITY: the C++ logs the address of the channel. The port logs the wid.
        job_log!(
            debug,
            job,
            owner,
            "[job], init param",
            gate_wid = self.lgate.wid,
            search_type = self.search_type,
            search_key = self.search_key
        );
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
                self.send_fail(env, owner.clikey, reason);
                Self::FIN
            }
            None => Self::LIST_LOBBY_SERVICE_ITEM,
        };
        job.transit(next);
        true
    }

    /// PDB: `ListLobbyServiceItemJob::listLobbyServiceItemReq` (LobbyDaemon 0x560f0).
    fn list_lobby_service_item_req(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self.tran.set(job, Self::TASK_TIMEOUT);
        if !env.acciv.send_retrieve_lobby_service_item_list_req(
            env.cx,
            Some(t),
            &owner.acb.id,
            self.search_type,
            self.search_key,
        ) {
            job_log!(error, job, owner, "[job], unsent");
            self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
            job.transit(Self::FIN);
            return true;
        }
        job_log!(debug, job, owner, "[job], list item req sent");
        true
    }

    /// PDB: `ListLobbyServiceItemJob::listLobbyServiceItemOk` (LobbyDaemon 0x56280).
    fn list_lobby_service_item_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let TaskParam::ServiceItemList { search_count, items } = param else {
            job_log!(error, job, owner, "[job], invalid param on ok ack");
            self.send_fail(env, owner.clikey, R::LOBBYLOBBYGATE_SYSTEM_ERROR);
            job.transit(Self::FIN);
            return true;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], ok recv",
            search_count = search_count,
            item_count = items.len()
        );
        self.lgate.send_list_lobby_service_item_info_ok(
            env.cx,
            owner.clikey,
            self.search_type,
            search_count,
            items,
        );
        job.transit(Self::FIN);
        true
    }

    /// PDB: `ListLobbyServiceItemJob::listLobbyServiceItemFail` (LobbyDaemon 0x56490).
    fn list_lobby_service_item_fail(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let reason = if let TaskParam::Short(reason) = param {
            job_log!(debug, job, owner, "[job], fail recv", reason = reason);
            if reason == 3 {
                R::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE
            } else {
                R::LOBBYLOBBYGATE_SYSTEM_ERROR
            }
        } else {
            job_log!(error, job, owner, "[job], invalid param on fail ack");
            R::LOBBYLOBBYGATE_SYSTEM_ERROR
        };
        self.send_fail(env, owner.clikey, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `ListLobbyServiceItemJob::listLobbyServiceItemTimeout` (LobbyDaemon 0x56670).
    fn list_lobby_service_item_timeout(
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
