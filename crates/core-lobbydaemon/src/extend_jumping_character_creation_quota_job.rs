//! The extension of the jumping character creation quota with an account inventory item. C++ file:
//! `ExtendJumpingCharacterCreationQuotaJob.cpp`.
//!
//! The job has these steps:
//!
//! ```text
//! INIT -> CHECK_ACCOUNT_INVENTORY_ITEM -> REGISTER_SERVICE_ENTRY -> TRY_CONSUME_ACCOUNT_INVENTORY_ITEM
//!      -> EXTEND_JUMPING_CHARACTER_CREATION_QUOTA -> FIN_CONSUME_ACCOUNT_INVENTORY_ITEM -> FIN_SERVICE_ENTRY -> FIN
//! ```
//!
//! LIFT: the C++ service steps (`Start`, `ConsumeItemTried`, `TaskDone`, `ConsumeItemFinished`, `Finish`) call
//! `LobbyDB` and wait. The Rust job sends the call as a job and waits for the result in a LIFT task (1000 and up).
//! The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves. The second half looks for the service entry again.
//!
//! LIFT: the gate send functions (`SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` and
//! `...Fail`) are in the scope of the card ld-session. This module makes the `proto::lobby_lobby_gate` packets and
//! calls [`LobbyGateChannel::send`].
//!
//! The account inventory steps use the real link (`Env::acciv`) with the job transaction `_tran`. The answers
//! come from the handlers of `account_inventory_lobby_packet_handler.rs`. The timeouts come from the transaction
//! manager of the channel.
//!
//! LIFT: the C++ handler `HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq`
//! (0x8fb00) is in this module, because the card ld-session edits `lobby_lobby_gate_packet_handler.rs`.

use contract::Cx;
use proto::lobby_game::LobbyGameFailReason;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail,
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk,
    LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq,
    LobbyLobbyGateFailReason as Reason, LobbyLobbyGateLobbyServiceItem,
};

use crate::character_seam::{
    CharacterSeam, GamedChannel, add_lobby_service, call_lobby_db, get_lobby_service_by_type,
    get_lobby_service_by_type_mut, remove_lobby_service,
};
use crate::cli_session::CliSession;
use crate::lobby_db_call::DbOutcome;
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{CliSessionJob, CliSessionJobKind, JobCx, LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::lobby_service::{ExtendJumpingCharacterCreationQuotaService, LobbyServiceDb, LobbyServiceEntry};
use crate::service_items::{ServiceItemType, check_service_item_data_id};
use crate::transaction_channel::LobbyJobTransaction;
use crate::{Env, Job, LobbyDaemon, Msg};

/// PDB: `ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam`. The parameter of task 30.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
    /// PDB: `lgate`.
    pub lgate: Option<LobbyGateChannel>,
    /// PDB: `gamed`.
    pub gamed: Option<GamedChannel>,
    /// PDB: `gamedTid`.
    pub gamed_tid: u64,
    /// PDB: `labelId`.
    pub label_id: u64,
    /// PDB: `itemInstanceId`.
    pub item_instance_id: u64,
    /// PDB: `itemDataId`.
    pub item_data_id: u32,
}

/// LIFT: `LobbyService::DB::serviceType` of `ExtendJumpingCharacterCreationQuotaService`. The literal 6 is in
/// `registerServiceEntry` (0x2b990).
const SERVICE_TYPE: i8 = 6;

/// LIFT: the account inventory fail reason for "no such item". The literal 20 is in
/// `checkAccountInventoryItemFail` (0x2b640).
const ACCOUNT_INVENTORY_NO_SUCH_ITEM: i16 = 20;

/// LIFT: the `LobbyServiceItem::state` of a usable item. The literal 1 is in `checkAccountInventoryItemOk`
/// (0x2b220).
const ITEM_STATE_USABLE: u8 = 1;

/// LIFT: the `LobbyDB` call that the job waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// `ExtendJumpingCharacterCreationQuotaService::Start` in `registerServiceEntry`, with the new service.
    Start(ExtendJumpingCharacterCreationQuotaService),
    /// `ExtendJumpingCharacterCreationQuotaService::ConsumeItemTried` in `tryConsumeAccountInventoryItemOk`.
    ConsumeItemTried,
    /// `ExtendJumpingCharacterCreationQuotaService::TaskDone` in `extendJumpingCharacterCreationQuota`.
    TaskDone,
    /// `ExtendJumpingCharacterCreationQuotaService::ConsumeItemFinished` in `finConsumeAccountInventoryItemOk`.
    ConsumeItemFinished,
    /// `ExtendJumpingCharacterCreationQuotaService::Finish` in `finServiceEntry`.
    Finish,
}

/// PDB: `ExtendJumpingCharacterCreationQuotaJob`.
#[derive(Debug, PartialEq, Eq)]
pub struct ExtendJumpingCharacterCreationQuotaJob {
    /// LIFT: the parts of the daemon that are not ported. See [`CharacterSeam`].
    seam: CharacterSeam,
    /// PDB: `_tran`.
    ///
    /// LIFT: the C++ makes `_tran` in `init`. The Rust job holds it from the start.
    tran: LobbyJobTransaction,
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_gamedTid`.
    gamed_tid: u64,
    // LIFT: no `_acciv` field. `init` checks `Env::acciv` where the C++ sets `_acciv`, and each later step uses
    // `Env::acciv` where the C++ uses `_acciv` (0x2a6a0).
    /// PDB: `_labelId`.
    label_id: u64,
    /// PDB: `_itemInstanceId`.
    item_instance_id: u64,
    /// PDB: `_itemDataId`.
    item_data_id: u32,
    /// PDB: `_serviceId`.
    service_id: u64,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

/// LIFT: the request fields that the C++ `init` logs add (`INIT_FMT`).
macro_rules! init_log {
    ($level:ident, $job:expr, $owner:expr, $p:expr, $msg:literal $(, $key:ident = $value:expr)* $(,)?) => {
        job_log!(
            $level,
            $job,
            $owner,
            $msg,
            gate_wid = $p.lgate.map_or(0, |g| g.wid),
            wid = $p.gamed.map_or(0, |g| g.wid),
            label_id = $p.label_id,
            item_instance_id = $p.item_instance_id,
            item_data_id = $p.item_data_id
            $(, $key = $value)*
        )
    };
}

impl ExtendJumpingCharacterCreationQuotaJob {
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::_def` (LobbyDaemon 0x201ed8).
    ///
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::GetDefinition` (LobbyDaemon 0x2a300).
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 39,
        fin: Self::FIN,
        desc: "ExtendJumpingCharacterCreationQuotaJob",
    };

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::CHECK_ACCOUNT_INVENTORY_ITEM`.
    pub const CHECK_ACCOUNT_INVENTORY_ITEM: i32 = 1;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::REGISTER_SERVICE_ENTRY`.
    pub const REGISTER_SERVICE_ENTRY: i32 = 2;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM`.
    pub const TRY_CONSUME_ACCOUNT_INVENTORY_ITEM: i32 = 3;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA`.
    pub const EXTEND_JUMPING_CHARACTER_CREATION_QUOTA: i32 = 4;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM`.
    pub const FIN_CONSUME_ACCOUNT_INVENTORY_ITEM: i32 = 5;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::FIN_SERVICE_ENTRY`.
    pub const FIN_SERVICE_ENTRY: i32 = 6;
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::FIN`.
    pub const FIN: i32 = 7;

    /// LIFT: the request task. The literal 30 is in `work` (0x2a540) and in the handler (0x8fb00).
    pub const TASK_INIT: i32 = 30;
    /// LIFT: the "retrieve single warehouse item" ok. The literal 156 is in `work`.
    pub const TASK_CHECK_ACCOUNT_INVENTORY_ITEM_OK: i32 = 156;
    /// LIFT: the "retrieve single warehouse item" fail. The literal 157 is in `work`.
    pub const TASK_CHECK_ACCOUNT_INVENTORY_ITEM_FAIL: i32 = 157;
    /// LIFT: the "retrieve single warehouse item" timeout. The literal 158 is in `work` and
    /// `checkAccountInventoryItem`.
    pub const TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT: i32 = 158;
    /// LIFT: the "try warehouse item consumption" ok. The literal 159 is in `work`.
    pub const TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_OK: i32 = 159;
    /// LIFT: the "try warehouse item consumption" fail. The literal 160 is in `work`.
    pub const TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL: i32 = 160;
    /// LIFT: the "try warehouse item consumption" timeout. The literal 161 is in `work` and
    /// `tryConsumeAccountInventoryItem`.
    pub const TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT: i32 = 161;
    /// LIFT: the "finish warehouse item consumption" ok. The literal 162 is in `work`.
    pub const TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_OK: i32 = 162;
    /// LIFT: the "finish warehouse item consumption" fail. The literal 163 is in `work`.
    pub const TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL: i32 = 163;
    /// LIFT: the "finish warehouse item consumption" timeout. The literal 164 is in `work` and
    /// `finConsumeAccountInventoryItem`.
    pub const TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT: i32 = 164;
    /// LIFT: the result of `ExtendJumpingCharacterCreationQuotaService::Start`. No C++ task.
    pub const TASK_START_DONE: i32 = 1000;
    /// LIFT: the result of `ExtendJumpingCharacterCreationQuotaService::ConsumeItemTried`. No C++ task.
    pub const TASK_CONSUME_ITEM_TRIED_DONE: i32 = 1001;
    /// LIFT: the result of `ExtendJumpingCharacterCreationQuotaService::TaskDone`. No C++ task.
    pub const TASK_TASK_DONE_DONE: i32 = 1002;
    /// LIFT: the result of `ExtendJumpingCharacterCreationQuotaService::ConsumeItemFinished`. No C++ task.
    pub const TASK_CONSUME_ITEM_FINISHED_DONE: i32 = 1003;
    /// LIFT: the result of `ExtendJumpingCharacterCreationQuotaService::Finish`. No C++ task.
    pub const TASK_FINISH_DONE: i32 = 1004;

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::ExtendJumpingCharacterCreationQuotaJob` (LobbyDaemon
    /// 0x2a440).
    pub(crate) const fn new(seam: CharacterSeam) -> Self {
        Self {
            seam,
            tran: LobbyJobTransaction::EMPTY,
            lgate: None,
            gamed: None,
            gamed_tid: 0,
            label_id: 0,
            item_instance_id: 0,
            item_data_id: 0,
            service_id: 0,
            pending: None,
        }
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::work` (LobbyDaemon 0x2a540).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type gets the "invalid param" branch, as for a null parameter.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        mut param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            let req = match std::mem::replace(&mut param, TaskParam::None) {
                TaskParam::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq(req) => Some(*req),
                _ => None,
            };
            result = self.init(job, owner, env, req);
            task = 0;
        }
        if job.state == Self::CHECK_ACCOUNT_INVENTORY_ITEM {
            match task {
                0 => result = self.check_account_inventory_item(job, owner, env),
                Self::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_OK => {
                    let ok = match std::mem::replace(&mut param, TaskParam::None) {
                        TaskParam::Item(item) => Some(item.copied()),
                        _ => None,
                    };
                    result = self.check_account_inventory_item_ok(job, owner, env, ok);
                    task = 0;
                }
                Self::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_FAIL => {
                    result = self.check_account_inventory_item_fail(job, owner, env, short(&param));
                    task = 0;
                }
                Self::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT => {
                    result = self.check_account_inventory_item_timeout(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::REGISTER_SERVICE_ENTRY {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.register_service_entry(job, owner, env),
                (Self::TASK_START_DONE, TaskParam::Db(outcome)) => {
                    if let Some(Pending::Start(service)) = self.pending {
                        self.pending = None;
                        result = self.register_service_entry_done(job, owner, env, service, outcome);
                        task = 0;
                    }
                }
                _ => {}
            }
        }
        if job.state == Self::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.try_consume_account_inventory_item(job, owner, env),
                (Self::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_OK, _) => {
                    result = self.try_consume_account_inventory_item_ok(job, owner, env);
                    task = 0;
                }
                (Self::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL, param) => {
                    result = self.try_consume_account_inventory_item_fail(job, owner, env, short(&param));
                    task = 0;
                }
                (Self::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT, _) => {
                    result = self.try_consume_account_inventory_item_timeout(job, owner, env);
                    task = 0;
                }
                (Self::TASK_CONSUME_ITEM_TRIED_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::ConsumeItemTried) =>
                {
                    self.pending = None;
                    result = self.try_consume_account_inventory_item_ok_done(job, owner, env, outcome);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.extend_jumping_character_creation_quota(job, owner, env),
                (Self::TASK_TASK_DONE_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::TaskDone) =>
                {
                    self.pending = None;
                    result = self.extend_jumping_character_creation_quota_done(job, owner, env, outcome);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM {
            match (task, std::mem::replace(&mut param, TaskParam::None)) {
                (0, _) => result = self.fin_consume_account_inventory_item(job, owner, env),
                (Self::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_OK, _) => {
                    result = self.fin_consume_account_inventory_item_ok(job, owner, env);
                    task = 0;
                }
                (Self::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL, param) => {
                    result = self.fin_consume_account_inventory_item_fail(job, owner, env, short(&param));
                    task = 0;
                }
                (Self::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT, _) => {
                    result = self.fin_consume_account_inventory_item_timeout(job, owner, env);
                    task = 0;
                }
                (Self::TASK_CONSUME_ITEM_FINISHED_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::ConsumeItemFinished) =>
                {
                    self.pending = None;
                    result = self.fin_consume_account_inventory_item_ok_done(job, owner, env, outcome);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::FIN_SERVICE_ENTRY {
            return match (task, param) {
                (0, _) => self.fin_service_entry(job, owner, env),
                (Self::TASK_FINISH_DONE, TaskParam::Db(outcome)) if self.pending == Some(Pending::Finish) => {
                    self.pending = None;
                    self.fin_service_entry_done(job, owner, env, outcome)
                }
                _ => result,
            };
        }
        result
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::init` (LobbyDaemon 0x2a6a0).
    fn init(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: Option<ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam>,
    ) -> bool {
        let Some(p) = param.filter(|p| {
            (p.lgate.is_some() || p.gamed.is_some()) && p.label_id != 0 && p.item_instance_id != 0
        }) else {
            job_log!(error, job, owner, "[job], invalid param");
            job.transit(Self::FIN);
            return true;
        };
        self.lgate = p.lgate;
        self.gamed = p.gamed;
        self.gamed_tid = p.gamed_tid;
        self.label_id = p.label_id;
        self.item_instance_id = p.item_instance_id;
        self.item_data_id = p.item_data_id;
        let reason = 'check: {
            if !self.seam.config.enable_jumping_character_creation {
                init_log!(
                    error,
                    job,
                    owner,
                    p,
                    "[job], jumping character creation is disabled; cannot extend quota"
                );
                break 'check Reason::LOBBYLOBBYGATE_SYSTEM_ERROR;
            }
            if !(env.acciv.is_available() && env.acciv.is_connected()) {
                init_log!(error, job, owner, p, "[job], init fail; account-inventory N/A");
                break 'check Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE;
            }
            if !(env.np.is_available() && env.np.is_connected()) {
                init_log!(error, job, owner, p, "[job], init fail; np N/A");
                break 'check Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE;
            }
            if !check_service_item_data_id(
                self.seam.service_items.as_ref(),
                ServiceItemType::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA,
                self.item_data_id,
            ) {
                init_log!(error, job, owner, p, "[job], not proper item");
                break 'check Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_PROPER_ITEM;
            }
            if !in_lobby_or_world(owner) {
                init_log!(
                    error,
                    job,
                    owner,
                    p,
                    "[job], cli-session not in lobby or world",
                    state = owner.state.0
                );
                break 'check Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE;
            }
            if query_lobby_service(owner).is_some() {
                init_log!(error, job, owner, p, "[job], init fail; already in service");
                break 'check Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY;
            }
            init_log!(debug, job, owner, p, "[job], init ok");
            job.transit(Self::CHECK_ACCOUNT_INVENTORY_ITEM);
            return true;
        };
        self.fail_fin(job, owner, env, reason)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::checkAccountInventoryItem` (LobbyDaemon 0x2b0a0).
    fn check_account_inventory_item(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self
            .tran
            .set(job, Self::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT);
        if !env.acciv.send_retrieve_single_warehouse_item_req(
            env.cx,
            Some(t),
            self.item_instance_id,
            &owner.acb.id,
            0,
        ) {
            job_log!(error, job, owner, "[job], not sent");
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        }
        job_log!(debug, job, owner, "[job], sent");
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::checkAccountInventoryItemOk` (LobbyDaemon 0x2b220).
    ///
    /// `param`: `None` = a task parameter of another type (the C++ null `RetrieveSingleWarehouseItemOkParam*`).
    /// `Some(None)` = a null item.
    fn check_account_inventory_item_ok(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: Option<Option<LobbyLobbyGateLobbyServiceItem>>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let Some(ok) = param else {
            job_log!(error, job, owner, "== CRASH == [job], invalid param");
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        let Some(item) = ok else {
            job_log!(error, job, owner, "[job], null item");
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        log_item(job, owner, &item);
        // LIFT: the packet field `dataId` is signed. The C++ `LobbyServiceItem::dataId` is unsigned.
        let item_data_id = item.data_id.cast_unsigned();
        if self.item_data_id != item_data_id {
            job_log!(
                error,
                job,
                owner,
                "[job], item-data-id mismatch",
                request_item_data_id = self.item_data_id,
                required_item_data_id = item_data_id
            );
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_PROPER_ITEM,
            );
        }
        if item.state != ITEM_STATE_USABLE {
            job_log!(error, job, owner, "[job], unusable item");
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_USABLE_ITEM,
            );
        }
        job.transit(Self::REGISTER_SERVICE_ENTRY);
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::checkAccountInventoryItemFail` (LobbyDaemon 0x2b640).
    fn check_account_inventory_item_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        fail: Option<i16>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        let reason = match fail {
            None => {
                job_log!(error, job, owner, "== CRASH == [job], invalid param");
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
            }
            Some(fail) => {
                job_log!(debug, job, owner, "[job], fail recv", reason = fail);
                if fail == ACCOUNT_INVENTORY_NO_SUCH_ITEM {
                    Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NO_SUCH_ITEM
                } else {
                    Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
                }
            }
        };
        self.fail_fin(job, owner, env, reason)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::checkAccountInventoryItemTimeout` (LobbyDaemon 0x2b890).
    fn check_account_inventory_item_timeout(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::registerServiceEntry` (LobbyDaemon 0x2b990). The first half:
    /// the checks and `Start`.
    ///
    /// PARITY: the C++ adds the entry in the same step as the checks. The Rust adds it in the second half. If
    /// two jobs of one session pass the checks before the first `Start` result comes, both add an entry.
    fn register_service_entry(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let reason = if !in_lobby_or_world(owner) {
            job_log!(
                error,
                job,
                owner,
                "[job], register fail; not in lobby or world state"
            );
            Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE
        } else if query_lobby_service(owner).is_some() {
            job_log!(error, job, owner, "[job], register fail; already in service");
            Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY
        } else {
            let mut service = ExtendJumpingCharacterCreationQuotaService::default();
            service.setup(&LobbyServiceDb {
                service_type: SERVICE_TYPE,
                item_instance_id: self.item_instance_id,
                ..LobbyServiceDb::default()
            });
            // LIFT: `Start` gives `None` only for a service state other than 0. The new service has state 0.
            let Some(call) = service.start(owner, self.item_data_id) else {
                return self.start_fail(job, owner, env);
            };
            self.pending = Some(Pending::Start(service));
            call_lobby_db(job, owner, env, Self::TASK_START_DONE, call);
            return true;
        };
        self.fail_fin(job, owner, env, reason)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::registerServiceEntry` (LobbyDaemon 0x2b990). The second
    /// half: the `Start` result and `CliSession::addLobbyService`.
    ///
    /// LIFT: the C++ branch "add new lobby service fail" (reason 223) runs when `addLobbyService` gets a null
    /// entry. A Rust entry is never null, so the branch has no Rust form.
    fn register_service_entry_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut service: ExtendJumpingCharacterCreationQuotaService,
        outcome: DbOutcome,
    ) -> bool {
        if !service.start_done(outcome) {
            return self.start_fail(job, owner, env);
        }
        let service_id = service.base.get_db().service_id;
        add_lobby_service(
            owner,
            LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(service),
        );
        self.service_id = service_id;
        job_log!(
            debug,
            job,
            owner,
            "[job], register ok",
            lobby_service_id = service_id
        );
        job.transit(Self::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM);
        true
    }

    /// LIFT: the "start new lobby service fail" branch of `registerServiceEntry` (0x2b990). The C++ deletes the
    /// new service. The Rust drops it.
    fn start_fail(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], start new lobby service fail");
        self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::tryConsumeAccountInventoryItem` (LobbyDaemon 0x2bdf0).
    fn try_consume_account_inventory_item(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self
            .tran
            .set(job, Self::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT);
        if !env.acciv.send_try_warehouse_item_consumption_req(
            env.cx,
            Some(t),
            self.label_id,
            self.item_instance_id,
            &owner.acb.id,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            return self.fail_fin(job, owner, env, transaction_fail());
        }
        job_log!(debug, job, owner, "[job], send ok");
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::tryConsumeAccountInventoryItemOk` (LobbyDaemon 0x2bf80). The
    /// first half: the search and `ConsumeItemTried`.
    fn try_consume_account_inventory_item_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        job_log!(debug, job, owner, "[job], ok recv");
        let Some(service) = self.find_service(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        let Some(call) = service.consume_item_tried(owner) else {
            return self.consume_item_tried_fail(job, owner, env);
        };
        self.pending = Some(Pending::ConsumeItemTried);
        call_lobby_db(job, owner, env, Self::TASK_CONSUME_ITEM_TRIED_DONE, call);
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::tryConsumeAccountInventoryItemOk` (LobbyDaemon 0x2bf80). The
    /// second half: the `ConsumeItemTried` result.
    ///
    /// PARITY: the entry can go away between the two halves. The job then takes the "no such service-entry"
    /// branch.
    fn try_consume_account_inventory_item_ok_done(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(service) = self.find_service_mut(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        if !service.consume_item_tried_done(outcome) {
            return self.consume_item_tried_fail(job, owner, env);
        }
        job_log!(debug, job, owner, "[job], try consume item ok");
        job.transit(Self::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA);
        true
    }

    /// LIFT: the `ConsumeItemTried` fail branch of `tryConsumeAccountInventoryItemOk` (0x2bf80).
    fn consume_item_tried_fail(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], update lobby service as 'consume item tried' fail"
        );
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::tryConsumeAccountInventoryItemFail` (LobbyDaemon 0x2c220).
    fn try_consume_account_inventory_item_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        fail: Option<i16>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        log_fail_recv(job, owner, fail);
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::tryConsumeAccountInventoryItemTimeout` (LobbyDaemon
    /// 0x2c450).
    fn try_consume_account_inventory_item_timeout(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::extendJumpingCharacterCreationQuota` (LobbyDaemon 0x2c550).
    /// The first half: the search and `TaskDone`.
    fn extend_jumping_character_creation_quota(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let Some(service) = self.find_service(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        let Some(call) = service.task_done(owner) else {
            return self.task_done_fail(job, owner, env);
        };
        self.pending = Some(Pending::TaskDone);
        call_lobby_db(job, owner, env, Self::TASK_TASK_DONE_DONE, call);
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::extendJumpingCharacterCreationQuota` (LobbyDaemon 0x2c550).
    /// The second half: the `TaskDone` result.
    ///
    /// PARITY: the entry can go away between the two halves. The job then takes the "no such service-entry"
    /// branch.
    fn extend_jumping_character_creation_quota_done(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(service) = self.find_service_mut(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        if !service.task_done_done(outcome) {
            return self.task_done_fail(job, owner, env);
        }
        job_log!(debug, job, owner, "[job], set service-entry as 'served' ok");
        job.transit(Self::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM);
        true
    }

    /// LIFT: the `TaskDone` fail branch of `extendJumpingCharacterCreationQuota` (0x2c550).
    fn task_done_fail(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], set service-entry as 'served' fail");
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finConsumeAccountInventoryItem` (LobbyDaemon 0x2c730).
    fn fin_consume_account_inventory_item(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        let t = *self
            .tran
            .set(job, Self::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT);
        if !env.acciv.send_finish_warehouse_item_consumption_req(
            env.cx,
            Some(t),
            self.label_id,
            self.item_instance_id,
            &owner.acb.id,
            0,
        ) {
            job_log!(error, job, owner, "[job], send fail");
            return self.fail_fin(job, owner, env, transaction_fail());
        }
        job_log!(debug, job, owner, "[job], sent");
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finConsumeAccountInventoryItemOk` (LobbyDaemon 0x2c8c0). The
    /// first half: the search and `ConsumeItemFinished`.
    fn fin_consume_account_inventory_item_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        job_log!(debug, job, owner, "[job], ok recv");
        let Some(service) = self.find_service(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        let Some(call) = service.consume_item_finished(owner) else {
            return self.consume_item_finished_fail(job, owner, env);
        };
        self.pending = Some(Pending::ConsumeItemFinished);
        call_lobby_db(job, owner, env, Self::TASK_CONSUME_ITEM_FINISHED_DONE, call);
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finConsumeAccountInventoryItemOk` (LobbyDaemon 0x2c8c0). The
    /// second half: the `ConsumeItemFinished` result.
    ///
    /// PARITY: the entry can go away between the two halves. The job then takes the "no such service-entry"
    /// branch.
    fn fin_consume_account_inventory_item_ok_done(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(service) = self.find_service_mut(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        if !service.consume_item_finished_done(outcome) {
            return self.consume_item_finished_fail(job, owner, env);
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], set service-entry as 'consume item fin' ok"
        );
        job.transit(Self::FIN_SERVICE_ENTRY);
        true
    }

    /// LIFT: the `ConsumeItemFinished` fail branch of `finConsumeAccountInventoryItemOk` (0x2c8c0).
    fn consume_item_finished_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], set service-entry as 'consume item fin' fail"
        );
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finConsumeAccountInventoryItemFail` (LobbyDaemon 0x2cb60).
    fn fin_consume_account_inventory_item_fail(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        fail: Option<i16>,
    ) -> bool {
        env.acciv.t_recv(&self.tran);
        log_fail_recv(job, owner, fail);
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finConsumeAccountInventoryItemTimeout` (LobbyDaemon
    /// 0x2cd90).
    fn fin_consume_account_inventory_item_timeout(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], timeout");
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finServiceEntry` (LobbyDaemon 0x2ce90). The first half: the
    /// search and `Finish`.
    fn fin_service_entry(&mut self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let Some(service) = self.find_service(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        let Some(call) = service.finish(owner) else {
            return self.finish_fail(job, owner, env);
        };
        self.pending = Some(Pending::Finish);
        call_lobby_db(job, owner, env, Self::TASK_FINISH_DONE, call);
        true
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::finServiceEntry` (LobbyDaemon 0x2ce90). The second half:
    /// the `Finish` result, the new quota and the reply.
    ///
    /// PARITY: the entry can go away between the two halves. The job then takes the "no such service-entry"
    /// branch.
    fn fin_service_entry_done(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(service) = self.find_service_mut(owner) else {
            return self.no_such_service_entry(job, owner, env);
        };
        if !service.finish_done(outcome) {
            return self.finish_fail(job, owner, env);
        }
        let service_id = service.base.get_db().service_id;
        remove_lobby_service(owner, service_id);
        let q = &mut owner.jumping_character_creation_quota;
        q.creation_quota = q.creation_quota.wrapping_add(1);
        let (quota, count) = (q.creation_quota, q.creation_count);
        let remain = quota.wrapping_sub(count);
        if let Some(lgate) = self.lgate {
            lgate.send(
                env.cx,
                &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                    cli_key: owner.clikey,
                    label_id: self.label_id,
                    item_instance_id: self.item_instance_id,
                    remain_quota: remain,
                },
            );
        } else if let Some(gamed) = self.gamed {
            gamed.send_extend_jumping_character_creation_quota_with_account_inventory_item_ok(
                env.cx,
                self.gamed_tid,
                remain,
            );
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], finish service-entry ok",
            total_new = quota,
            used = count,
            remain_new = remain
        );
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the `Finish` fail branch of `finServiceEntry` (0x2ce90).
    fn finish_fail(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], finish service-entry fail");
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaJob::sendFailReason` (LobbyDaemon 0x2d140).
    ///
    /// LIFT: the body of `LobbyGateChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail`
    /// (card ld-session) is here.
    fn send_fail_reason(&self, job: &LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>, reason: Reason) {
        if let Some(lgate) = self.lgate {
            lgate.send(
                env.cx,
                &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                    cli_key: owner.clikey,
                    label_id: self.label_id,
                    item_instance_id: self.item_instance_id,
                    reason,
                },
            );
        } else if let Some(gamed) = self.gamed {
            let failreason = gamed_fail_reason(reason);
            gamed.send_extend_jumping_character_creation_quota_with_account_inventory_item_fail(
                env.cx,
                self.gamed_tid,
                LobbyGameFailReason(failreason.cast_unsigned()),
            );
            job_log!(
                debug,
                job,
                owner,
                "[job], send fail reason",
                failreason = failreason,
                game_tid = self.gamed_tid,
                wid = gamed.wid
            );
        }
    }

    /// LIFT: no PDB name. Each C++ fail branch calls `sendFailReason`, transits to `FIN` and gives true.
    fn fail_fin(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        reason: Reason,
    ) -> bool {
        self.send_fail_reason(job, owner, env, reason);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the "no such service-entry" branch of the steps after `registerServiceEntry` (0x2bf80, 0x2c550,
    /// 0x2c8c0, 0x2ce90).
    fn no_such_service_entry(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], no such service-entry");
        self.fail_fin(job, owner, env, transaction_fail())
    }

    /// LIFT: `CliSession::getLobbyServiceByType(_serviceId, 6)` and the C++ `static_cast` to
    /// `ExtendJumpingCharacterCreationQuotaService`. A Rust entry of another class gives `None`.
    fn find_service<'a>(
        &self,
        owner: &'a CliSession,
    ) -> Option<&'a ExtendJumpingCharacterCreationQuotaService> {
        match get_lobby_service_by_type(owner, self.service_id, i32::from(SERVICE_TYPE)) {
            Some(LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(s)) => Some(s),
            _ => None,
        }
    }

    /// LIFT: [`Self::find_service`] for a change of the entry.
    fn find_service_mut<'a>(
        &self,
        owner: &'a mut CliSession,
    ) -> Option<&'a mut ExtendJumpingCharacterCreationQuotaService> {
        match get_lobby_service_by_type_mut(owner, self.service_id, i32::from(SERVICE_TYPE)) {
            Some(LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(s)) => Some(s),
            _ => None,
        }
    }
}

/// LIFT: the `short*` parameter of a fail task. Another parameter is the C++ null.
const fn short(param: &TaskParam<'_>) -> Option<i16> {
    match param {
        TaskParam::Short(reason) => Some(*reason),
        _ => None,
    }
}

/// LIFT: the test `_owner->_state != CSS_LOBBY && _owner->_state != CSS_WORLD` of `init` (0x2a6a0) and
/// `registerServiceEntry` (0x2b990), negated.
fn in_lobby_or_world(owner: &CliSession) -> bool {
    owner.state == CliState::S2_0 || owner.state == CliState::S4_0
}

/// LIFT: the body of the PDB inline `CliSession::queryLobbyService(QueryExtendJumpingCharacterCreationQuotaService
/// const&)`. From the inlined code in `init` (0x2a6a0) and `registerServiceEntry` (0x2b990). It gives the first
/// entry of type 6.
fn query_lobby_service(owner: &CliSession) -> Option<&LobbyServiceEntry> {
    owner
        .service_entries
        .iter()
        .find(|e| e.get_db().service_type == SERVICE_TYPE)
}

/// LIFT: the "ok recv" log of `checkAccountInventoryItemOk` (0x2b220).
fn log_item(job: &LobbyJob, owner: &CliSession, item: &LobbyLobbyGateLobbyServiceItem) {
    job_log!(
        debug,
        job,
        owner,
        "[job], ok recv",
        item_instance_id = item.instance_id,
        label_id = item.label_id,
        item_data_id = item.data_id.cast_unsigned(),
        state = item.state
    );
}

/// LIFT: the logs of the `...Fail` tasks (0x2c220, 0x2cb60). A null parameter writes the crash log.
fn log_fail_recv(job: &LobbyJob, owner: &CliSession, fail: Option<i16>) {
    match fail {
        None => job_log!(error, job, owner, "== CRASH == [job], invalid param"),
        Some(fail) => job_log!(debug, job, owner, "[job], fail recv", reason = fail),
    }
}

/// LIFT: the reason 223 (`TRANSACTION_FAIL`) of the steps after `checkAccountInventoryItem`.
const fn transaction_fail() -> Reason {
    Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_TRANSACTION_FAIL
}

/// LIFT: the gamed fail reason of `sendFailReason` (0x2d140). The gamed protocol has its own values. The C++
/// has the literals only.
const fn gamed_fail_reason(reason: Reason) -> i16 {
    match reason.0 {
        2 => 2,
        5 => 6,
        7 => 7,
        9 => 59,
        220 => 60,
        221 => 61,
        222 => 62,
        223 => 63,
        _ => 1,
    }
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq` (LobbyDaemon
    /// 0x8fb00). Step 2 of the handler.
    ///
    /// LIFT: the handler is in this module. `LobbyDaemon::packet_handler` decodes the packet (step 1, with the
    /// "decompose fail" branch) and `LobbyDaemon::handle_gate_request` calls this function on the owner shard.
    ///
    /// LIFT: the C++ branch "start job fail" (reason 2) runs when `LobbyJobManager::Register` gets a null job
    /// (the job pool is empty). Rust has no job pool, so the branch has no Rust form.
    ///
    /// LIFT: the C++ job reads the live daemon. The Rust job gets [`CharacterSeam::from_config`] (the daemon
    /// config keys and the banned word filter) and the service item lists of the config key
    /// ([`crate::character_seam::CharacterConfig::service_items`]). The account inventory and NP steps use the
    /// real links.
    pub(crate) fn handle_lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        lgate: LobbyGateChannel,
        p: LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq,
    ) {
        let (gate_wid, cli_key, label_id, item_instance_id) =
            (lgate.wid, p.cli_key, p.label_id, p.item_instance_id);
        let item_data_id = p.item_data_id.cast_unsigned();
        if self.clisessions.select(p.cli_key).is_none() {
            tracing::error!(
                gate_wid,
                cli_key,
                label_id,
                item_instance_id,
                item_data_id,
                "[lobby-gate], handle extend-jumping-character-creation-quota-with-account-inventory-item req fail; no such cli-session"
            );
            lgate.send(
                cx,
                &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                    cli_key,
                    label_id,
                    item_instance_id,
                    reason: Reason::LOBBYLOBBYGATE_NO_SUCH_SESSION,
                },
            );
            return;
        }
        let param = ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
            lgate: Some(lgate),
            gamed: None,
            gamed_tid: 0,
            label_id,
            item_instance_id,
            item_data_id,
        };
        let mut seam = CharacterSeam::from_config(&self.config);
        seam.service_items = seam.config.service_items();
        let kind = CliSessionJobKind::ExtendJumpingCharacterCreationQuota(Box::new(
            ExtendJumpingCharacterCreationQuotaJob::new(seam),
        ));
        let mut jc = JobCx {
            cx,
            config: &self.config,
            table: &mut self.clisessions,
            gates: &self.lgatechmgr,
            world: crate::WorldLink::new(
                &mut self.token_desk,
                &self.gamedchmgr,
                &mut self.game_time_scheduler,
            ),
            np: crate::np_service_channel::NpLink::new(
                &mut self.npservchmgr,
                self.config.np.is_some(),
                self.shard.id,
            ),
            acciv: crate::account_inventory_channel::AccountInventoryLink::new(
                &mut self.acciv,
                self.config.character.use_account_inventory,
                self.shard.id,
            ),
        };
        self.job_mgr.start(
            CliSessionJob::new(cli_key, kind),
            &mut jc,
            ExtendJumpingCharacterCreationQuotaJob::TASK_INIT,
            TaskParam::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq(Box::new(param)),
        );
        tracing::debug!(
            gate_wid,
            cli_key,
            label_id,
            item_instance_id,
            item_data_id,
            "[lobby-gate], handle extend-jumping-character-creation-quota-with-account-inventory-item req ok"
        );
    }
}

#[cfg(test)]
mod tests {
    use bloodlib::string_util::Id128;
    use contract::testing::Recorded;
    use contract::{Command, Event};
    use proto::account_inventory_lobby::{
        AccountInventoryLobbyFailReason, AccountInventoryLobbyFinishWarehouseItemConsumptionOk,
        AccountInventoryLobbyFinishWarehouseItemConsumptionReq,
        AccountInventoryLobbyRetrieveSingleWarehouseItemOk,
        AccountInventoryLobbyRetrieveSingleWarehouseItemReq,
        AccountInventoryLobbyTryWarehouseItemConsumptionOk,
        AccountInventoryLobbyTryWarehouseItemConsumptionReq,
    };

    use super::*;
    use crate::account_inventory_channel::{ACCOUNT_INVENTORY_TICK_TIMER, AccountInventoryLink};
    use crate::character_seam::testing::{
        acciv_session, acciv_tran_count, assert_gamed_sent, db, exec, link_daemon, owner, seam, start,
    };
    use crate::cli_session_table::CliSessionTable;
    use crate::lobby_db_call::{DbOut, LobbyDbCall};
    use crate::np_service_channel::NpLink;
    use crate::tests::{H, Rec, at_gate, drive, feed_packet, gate, lgate, seed, send};
    use proto::lobby_game::{
        LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail,
        LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk,
    };

    type J = ExtendJumpingCharacterCreationQuotaJob;

    const LABEL: u64 = 0x1AB;
    const ITEM: u64 = 0x17E;
    const DATA: u32 = 111;
    const SID: u64 = 0x5E;
    const GAMED_TID: u64 = 77;
    /// The job id of [`run`].
    const RUN_ID: u64 = 7;

    fn req() -> ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
        ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
            lgate: Some(lgate()),
            gamed: None,
            gamed_tid: 0,
            label_id: LABEL,
            item_instance_id: ITEM,
            item_data_id: DATA,
        }
    }

    fn req_param(
        p: ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam,
    ) -> TaskParam<'static> {
        TaskParam::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq(Box::new(p))
    }

    fn gamed() -> GamedChannel {
        crate::character_seam::testing::gamed_channel()
    }

    fn fail(clikey: u64, reason: Reason) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail {
                cli_key: clikey,
                label_id: LABEL,
                item_instance_id: ITEM,
                reason,
            },
        )
    }

    fn not_proper() -> Reason {
        Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_PROPER_ITEM
    }

    fn account(h: &mut H, clikey: u64) -> Id128 {
        owner(h, clikey).acb.id
    }

    fn try_extend(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let game_account_id = account(h, clikey);
        db(
            clikey,
            jobid,
            J::TASK_START_DONE,
            LobbyDbCall::TryExtendJumpingCharacterCreationQuota {
                game_account_id,
                item_instance_id: ITEM,
                item_data_id: DATA,
            },
        )
    }

    fn consume_item_tried(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let game_account_id = account(h, clikey);
        db(
            clikey,
            jobid,
            J::TASK_CONSUME_ITEM_TRIED_DONE,
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota {
                service_id: SID,
                game_account_id,
            },
        )
    }

    fn task_done(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let game_account_id = account(h, clikey);
        db(
            clikey,
            jobid,
            J::TASK_TASK_DONE_DONE,
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota {
                service_id: SID,
                game_account_id,
            },
        )
    }

    fn consume_item_finished(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let game_account_id = account(h, clikey);
        db(
            clikey,
            jobid,
            J::TASK_CONSUME_ITEM_FINISHED_DONE,
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota {
                service_id: SID,
                game_account_id,
            },
        )
    }

    fn finish(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        let game_account_id = account(h, clikey);
        db(
            clikey,
            jobid,
            J::TASK_FINISH_DONE,
            LobbyDbCall::FinishExtendJumpingCharacterCreationQuota {
                service_id: SID,
                game_account_id,
            },
        )
    }

    fn ok(clikey: u64, remain_quota: i32) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk {
                cli_key: clikey,
                label_id: LABEL,
                item_instance_id: ITEM,
                remain_quota,
            },
        )
    }

    /// The request of `checkAccountInventoryItem` (0x2b0a0) for the job `jobid`.
    fn retrieve_req(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        send(
            acciv_session(),
            &AccountInventoryLobbyRetrieveSingleWarehouseItemReq {
                tid: jobid,
                item_instance_id: ITEM,
                account: account(h, clikey).0,
                owner_pc_id: 0,
            },
        )
    }

    /// The request of `tryConsumeAccountInventoryItem` (0x2bdf0) for the job `jobid`.
    fn try_req(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        send(
            acciv_session(),
            &AccountInventoryLobbyTryWarehouseItemConsumptionReq {
                tid: jobid,
                label_id: LABEL,
                item_instance_id: ITEM,
                account: account(h, clikey).0,
            },
        )
    }

    /// The request of `finConsumeAccountInventoryItem` (0x2c730) for the job `jobid`. The exe sends the result 0.
    fn finish_req(h: &mut H, clikey: u64, jobid: u64) -> Rec {
        send(
            acciv_session(),
            &AccountInventoryLobbyFinishWarehouseItemConsumptionReq {
                tid: jobid,
                label_id: LABEL,
                item_instance_id: ITEM,
                account: account(h, clikey).0,
                result: AccountInventoryLobbyFailReason(0),
            },
        )
    }

    /// The item of task 156, as `HandleAccountInventoryLobby_RetrieveSingleWarehouseItemOk` gives it.
    fn item(data_id: u32, state: u8) -> LobbyLobbyGateLobbyServiceItem {
        LobbyLobbyGateLobbyServiceItem {
            owner_pc_id: 0,
            instance_id: ITEM,
            label_id: LABEL,
            data_id: data_id.cast_signed(),
            state,
        }
    }

    /// A session in `state` on `h`.
    fn session_on(mut h: H, state: CliState) -> (H, u64) {
        let clikey = seed(&mut h, state, at_gate());
        (h, clikey)
    }

    /// A daemon with connected NP and account inventory links, and a session in `state`.
    fn session(state: CliState) -> (H, u64) {
        session_on(link_daemon(Some(true), Some(true)), state)
    }

    /// A daemon with an account inventory channel that has no session, and a session in `state`. Each account
    /// inventory send fails.
    fn unsent_session(state: CliState) -> (H, u64) {
        session_on(link_daemon(Some(true), Some(false)), state)
    }

    /// Adds a service entry of type `service_type` with the id [`SID`] and the service state `service_state`.
    fn add_entry(h: &mut H, clikey: u64, service_type: i8, service_state: i8) {
        let mut s = ExtendJumpingCharacterCreationQuotaService::default();
        s.setup(&LobbyServiceDb {
            service_id: SID,
            service_type,
            item_instance_id: ITEM,
            service_state,
        });
        owner(h, clikey)
            .service_entries
            .push(LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(s));
    }

    fn service_state(h: &mut H, clikey: u64) -> Option<i8> {
        let o = owner(h, clikey);
        get_lobby_service_by_type(o, SID, i32::from(SERVICE_TYPE)).map(|e| e.get_db().service_state)
    }

    /// A job with the fields that `init` sets, the gate peer and the service id [`SID`].
    fn ready(s: CharacterSeam) -> J {
        let mut j = J::new(s);
        j.lgate = Some(lgate());
        j.label_id = LABEL;
        j.item_instance_id = ITEM;
        j.item_data_id = DATA;
        j.service_id = SID;
        j
    }

    /// Runs `f` on `job` in `state`, out of the job manager. Returns the result, the new state and the actions.
    fn run(
        h: &mut H,
        clikey: u64,
        job: &mut J,
        state: i32,
        f: impl FnOnce(&mut J, &mut LobbyJob, &mut CliSession, &mut Env<'_, '_>) -> bool,
    ) -> (bool, i32, Vec<Rec>) {
        let ((result, state), rec) = drive(h, |d, cx| {
            let CliSessionTable { sessions, index } = &mut d.clisessions;
            let mut env = Env {
                acciv: AccountInventoryLink::new(
                    &mut d.acciv,
                    d.config.character.use_account_inventory,
                    d.shard.id,
                ),
                cx,
                config: &d.config,
                index,
                gates: &d.lgatechmgr,
                world: crate::WorldLink::new(&mut d.token_desk, &d.gamedchmgr, &mut d.game_time_scheduler),
                np: NpLink::new(&mut d.npservchmgr, d.config.np.is_some(), d.shard.id),
            };
            let owner = sessions
                .get_mut(&clikey)
                .unwrap_or_else(|| unreachable!("the session exists"));
            let mut base = LobbyJob {
                id: RUN_ID,
                state,
                last_state: 0,
                def: &J::DEF,
            };
            let result = f(job, &mut base, owner, &mut env);
            (result, base.state)
        });
        (result, state, rec)
    }

    /// Runs `work` with `task` on `job` in `state`.
    fn run_work(
        h: &mut H,
        clikey: u64,
        job: &mut J,
        state: i32,
        task: i32,
        param: TaskParam<'_>,
    ) -> (bool, i32, Vec<Rec>) {
        run(h, clikey, job, state, |j, base, owner, env| {
            j.work(base, owner, env, task, param)
        })
    }

    /// Runs task 30 with `p` on a new job with seam `s`, in a session in `state` on `h`.
    fn init_on(
        h: H,
        s: CharacterSeam,
        state: CliState,
        p: Option<ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam>,
    ) -> (H, u64, J, (bool, i32, Vec<Rec>)) {
        let (mut h, clikey) = session_on(h, state);
        let mut j = J::new(s);
        let param = p.map_or(TaskParam::None, req_param);
        let out = run_work(&mut h, clikey, &mut j, J::INIT, J::TASK_INIT, param);
        (h, clikey, j, out)
    }

    /// [`init_on`] with connected links.
    fn init_with(
        s: CharacterSeam,
        state: CliState,
        p: Option<ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam>,
    ) -> (H, u64, J, (bool, i32, Vec<Rec>)) {
        init_on(link_daemon(Some(true), Some(true)), s, state, p)
    }

    /// Asserts that `init` on `h` with seam `s` sends `reason` and ends the job.
    fn init_fails_on(h: H, s: CharacterSeam, state: CliState, reason: Reason) {
        let (_, clikey, _, out) = init_on(h, s, state, Some(req()));
        assert_eq!(out, (true, J::FIN, vec![fail(clikey, reason)]));
    }

    /// Asserts that `init` with seam `s` and connected links sends `reason` and ends the job.
    fn init_fails(s: CharacterSeam, state: CliState, reason: Reason) {
        init_fails_on(link_daemon(Some(true), Some(true)), s, state, reason);
    }

    #[test]
    fn def_and_tasks_match_the_cpp() {
        assert_eq!((J::DEF.r#type, J::DEF.fin), (39, 7));
        assert_eq!(
            [
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_OK,
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_FAIL,
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
                J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_OK,
                J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL,
                J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
                J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_OK,
                J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL,
                J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
            ],
            [156, 157, 158, 159, 160, 161, 162, 163, 164]
        );
    }

    #[test]
    fn init_invalid_param_ends_without_reply() {
        let (_, _, _, out) = init_with(seam(), CliState::S2_0, None);
        assert_eq!(out, (true, J::FIN, vec![]));
        let bad = [
            ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam { lgate: None, ..req() },
            ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam { label_id: 0, ..req() },
            ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
                item_instance_id: 0,
                ..req()
            },
        ];
        for p in bad {
            let (_, _, _, out) = init_with(seam(), CliState::S2_0, Some(p));
            assert_eq!(out, (true, J::FIN, vec![]));
        }
    }

    #[test]
    fn init_disabled_sends_system_error() {
        let mut s = seam();
        s.config.enable_jumping_character_creation = false;
        init_fails(s, CliState::S2_0, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
    }

    #[test]
    fn init_without_account_inventory_sends_not_available() {
        // No channel, and a channel with no session.
        for acciv in [None, Some(false)] {
            init_fails_on(
                link_daemon(Some(true), acciv),
                seam(),
                CliState::S2_0,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
        }
    }

    #[test]
    fn init_without_np_sends_not_available() {
        // No channel, and a channel with no session.
        for np in [None, Some(false)] {
            init_fails_on(
                link_daemon(np, Some(true)),
                seam(),
                CliState::S2_0,
                Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            );
        }
    }

    #[test]
    fn init_without_service_items_sends_not_proper_item() {
        let mut s = seam();
        s.service_items = None;
        init_fails(s, CliState::S2_0, not_proper());
    }

    #[test]
    fn init_with_other_item_sends_not_proper_item() {
        let (_, clikey, _, out) = init_with(
            seam(),
            CliState::S2_0,
            Some(
                ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam {
                    item_data_id: DATA + 1,
                    ..req()
                },
            ),
        );
        assert_eq!(out, (true, J::FIN, vec![fail(clikey, not_proper())]));
    }

    #[test]
    fn init_out_of_lobby_or_world_sends_invalid_session_state() {
        init_fails(
            seam(),
            CliState::S6_0,
            Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE,
        );
    }

    #[test]
    fn init_in_service_sends_in_service_entry() {
        let (mut h, clikey) = session(CliState::S2_0);
        add_entry(&mut h, clikey, SERVICE_TYPE, 0);
        let mut j = J::new(seam());
        let out = run_work(&mut h, clikey, &mut j, J::INIT, J::TASK_INIT, req_param(req()));
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY)]
            )
        );
    }

    #[test]
    fn init_ok_in_lobby_or_world_sends_the_item_check() {
        for state in [CliState::S2_0, CliState::S4_0] {
            let (mut h, clikey) = session(state);
            // An entry of another type does not stop the job.
            add_entry(&mut h, clikey, 1, 0);
            let mut j = J::new(seam());
            let out = run_work(&mut h, clikey, &mut j, J::INIT, J::TASK_INIT, req_param(req()));
            let req = retrieve_req(&mut h, clikey, RUN_ID);
            assert_eq!(out, (true, J::CHECK_ACCOUNT_INVENTORY_ITEM, vec![req]));
            assert_eq!(j.lgate, Some(lgate()));
            assert_eq!(
                (j.label_id, j.item_instance_id, j.item_data_id),
                (LABEL, ITEM, DATA)
            );
            assert_eq!(acciv_tran_count(&h), 1);
        }
    }

    #[test]
    fn check_account_inventory_item_send_fail_sends_not_available() {
        let (mut h, clikey) = unsent_session(CliState::S2_0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::CHECK_ACCOUNT_INVENTORY_ITEM,
            0,
            TaskParam::None,
        );
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
            )
        );
        // The failed send removes its transaction.
        assert_eq!(acciv_tran_count(&h), 0);
    }

    #[test]
    fn check_account_inventory_item_ok_keeps_each_fail_branch() {
        let other = item(DATA + 1, ITEM_STATE_USABLE);
        let unusable = item(DATA, 2);
        let cases = [
            (TaskParam::None, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (TaskParam::Item(None), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (TaskParam::Item(Some(&other)), not_proper()),
            (
                TaskParam::Item(Some(&unusable)),
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_USABLE_ITEM,
            ),
        ];
        for (param, reason) in cases {
            let (mut h, clikey) = session(CliState::S2_0);
            let mut j = ready(seam());
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                J::CHECK_ACCOUNT_INVENTORY_ITEM,
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_OK,
                param,
            );
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, reason)]));
        }
    }

    #[test]
    fn check_account_inventory_item_ok_starts_the_service() {
        let (mut h, clikey) = session(CliState::S2_0);
        let mut j = ready(seam());
        let usable = item(DATA, ITEM_STATE_USABLE);
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::CHECK_ACCOUNT_INVENTORY_ITEM,
            J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_OK,
            TaskParam::Item(Some(&usable)),
        );
        let call = try_extend(&mut h, clikey, RUN_ID);
        assert_eq!(out, (true, J::REGISTER_SERVICE_ENTRY, vec![call]));
        assert!(matches!(j.pending, Some(Pending::Start(_))));
    }

    #[test]
    fn check_account_inventory_item_fail_maps_the_reason() {
        let cases = [
            (TaskParam::None, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (
                TaskParam::Short(ACCOUNT_INVENTORY_NO_SUCH_ITEM),
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NO_SUCH_ITEM,
            ),
            (TaskParam::Short(21), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ];
        for (param, reason) in cases {
            let (mut h, clikey) = session(CliState::S2_0);
            let mut j = ready(seam());
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                J::CHECK_ACCOUNT_INVENTORY_ITEM,
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_FAIL,
                param,
            );
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, reason)]));
        }
    }

    #[test]
    fn check_account_inventory_item_timeout_sends_not_available() {
        let (mut h, clikey) = session(CliState::S2_0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::CHECK_ACCOUNT_INVENTORY_ITEM,
            J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
            TaskParam::None,
        );
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
            )
        );
    }

    #[test]
    fn register_service_entry_out_of_lobby_or_world_sends_invalid_session_state() {
        let (mut h, clikey) = session(CliState::S6_0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::REGISTER_SERVICE_ENTRY,
            0,
            TaskParam::None,
        );
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
            )
        );
    }

    #[test]
    fn register_service_entry_in_service_sends_in_service_entry() {
        let (mut h, clikey) = session(CliState::S4_0);
        add_entry(&mut h, clikey, SERVICE_TYPE, 0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::REGISTER_SERVICE_ENTRY,
            0,
            TaskParam::None,
        );
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY)]
            )
        );
    }

    /// A job in `REGISTER_SERVICE_ENTRY` that waits for the `Start` result.
    fn at_start() -> (H, u64, J) {
        let (mut h, clikey) = session(CliState::S2_0);
        let mut j = ready(seam());
        j.service_id = 0;
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::REGISTER_SERVICE_ENTRY,
            0,
            TaskParam::None,
        );
        let call = try_extend(&mut h, clikey, RUN_ID);
        assert_eq!(out, (true, J::REGISTER_SERVICE_ENTRY, vec![call]));
        (h, clikey, j)
    }

    #[test]
    fn register_service_entry_start_fail_sends_system_error() {
        let (mut h, clikey, mut j) = at_start();
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::REGISTER_SERVICE_ENTRY,
            J::TASK_START_DONE,
            TaskParam::Db(Err(-1)),
        );
        assert_eq!(
            out,
            (
                true,
                J::FIN,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]
            )
        );
        assert!(owner(&mut h, clikey).service_entries.is_empty());
    }

    #[test]
    fn register_service_entry_start_ok_adds_the_entry() {
        let (mut h, clikey, mut j) = at_start();
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::REGISTER_SERVICE_ENTRY,
            J::TASK_START_DONE,
            TaskParam::Db(Ok(DbOut::Id(SID))),
        );
        let req = try_req(&mut h, clikey, RUN_ID);
        assert_eq!(out, (true, J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM, vec![req]));
        assert_eq!(j.service_id, SID);
        assert_eq!(j.pending, None);
        assert_eq!(service_state(&mut h, clikey), Some(1));
    }

    #[test]
    fn stale_db_result_does_nothing() {
        let (mut h, clikey) = session(CliState::S2_0);
        let cases = [
            (J::REGISTER_SERVICE_ENTRY, J::TASK_START_DONE),
            (
                J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM,
                J::TASK_CONSUME_ITEM_TRIED_DONE,
            ),
            (J::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA, J::TASK_TASK_DONE_DONE),
            (
                J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM,
                J::TASK_CONSUME_ITEM_FINISHED_DONE,
            ),
            (J::FIN_SERVICE_ENTRY, J::TASK_FINISH_DONE),
        ];
        for (state, task) in cases {
            let mut j = ready(seam());
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                state,
                task,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(out, (false, state, vec![]));
        }
    }

    /// Asserts that the first half of the step in `state` with `task` sends 223 when the entry is not there,
    /// and when the entry has a wrong service state.
    fn first_half_fails(state: i32, task: i32) {
        for entry in [None, Some(0)] {
            let (mut h, clikey) = session(CliState::S2_0);
            if let Some(service_state) = entry {
                add_entry(&mut h, clikey, SERVICE_TYPE, service_state);
            }
            let mut j = ready(seam());
            let out = run_work(&mut h, clikey, &mut j, state, task, TaskParam::None);
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
            assert_eq!(j.pending, None);
        }
    }

    /// Asserts that the second half of the step in `state` sends 223 when the entry goes away, and when the
    /// database call fails.
    fn second_half_fails(state: i32, pending: Pending, task: i32) {
        for gone in [true, false] {
            let (mut h, clikey) = session(CliState::S2_0);
            if !gone {
                add_entry(&mut h, clikey, SERVICE_TYPE, 1);
            }
            let mut j = ready(seam());
            j.pending = Some(pending);
            let out = run_work(&mut h, clikey, &mut j, state, task, TaskParam::Db(Err(-1)));
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
            assert_eq!(j.pending, None);
        }
    }

    #[test]
    fn try_consume_account_inventory_item_send_fail_sends_transaction_fail() {
        let (mut h, clikey) = unsent_session(CliState::S2_0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM,
            0,
            TaskParam::None,
        );
        assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
    }

    #[test]
    fn try_consume_account_inventory_item_ok_keeps_each_fail_branch() {
        first_half_fails(
            J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM,
            J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_OK,
        );
        second_half_fails(
            J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM,
            Pending::ConsumeItemTried,
            J::TASK_CONSUME_ITEM_TRIED_DONE,
        );
    }

    #[test]
    fn try_consume_account_inventory_item_fail_and_timeout_send_transaction_fail() {
        let cases = [
            (J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL, TaskParam::None),
            (
                J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL,
                TaskParam::Short(3),
            ),
            (
                J::TASK_TRY_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
                TaskParam::None,
            ),
        ];
        for (task, param) in cases {
            let (mut h, clikey) = session(CliState::S2_0);
            let mut j = ready(seam());
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM,
                task,
                param,
            );
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
        }
    }

    #[test]
    fn extend_jumping_character_creation_quota_keeps_each_fail_branch() {
        first_half_fails(J::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA, 0);
        second_half_fails(
            J::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA,
            Pending::TaskDone,
            J::TASK_TASK_DONE_DONE,
        );
    }

    #[test]
    fn fin_consume_account_inventory_item_send_fail_sends_transaction_fail() {
        let (mut h, clikey) = unsent_session(CliState::S2_0);
        let mut j = ready(seam());
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM,
            0,
            TaskParam::None,
        );
        assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
    }

    #[test]
    fn fin_consume_account_inventory_item_ok_keeps_each_fail_branch() {
        first_half_fails(
            J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM,
            J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_OK,
        );
        second_half_fails(
            J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM,
            Pending::ConsumeItemFinished,
            J::TASK_CONSUME_ITEM_FINISHED_DONE,
        );
    }

    #[test]
    fn fin_consume_account_inventory_item_fail_and_timeout_send_transaction_fail() {
        let cases = [
            (J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL, TaskParam::None),
            (
                J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_FAIL,
                TaskParam::Short(3),
            ),
            (
                J::TASK_FIN_CONSUME_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
                TaskParam::None,
            ),
        ];
        for (task, param) in cases {
            let (mut h, clikey) = session(CliState::S2_0);
            let mut j = ready(seam());
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM,
                task,
                param,
            );
            assert_eq!(out, (true, J::FIN, vec![fail(clikey, transaction_fail())]));
        }
    }

    #[test]
    fn fin_service_entry_keeps_each_fail_branch() {
        first_half_fails(J::FIN_SERVICE_ENTRY, 0);
        second_half_fails(J::FIN_SERVICE_ENTRY, Pending::Finish, J::TASK_FINISH_DONE);
    }

    /// Runs the `Finish` result on a job with `lgate` and `gamed`. Returns the result and the session.
    fn finish_ok(
        lgate: Option<LobbyGateChannel>,
        gamed: Option<GamedChannel>,
    ) -> (H, u64, (bool, i32, Vec<Rec>)) {
        let (mut h, clikey) = session(CliState::S2_0);
        add_entry(&mut h, clikey, SERVICE_TYPE, 4);
        let mut j = ready(seam());
        j.lgate = lgate;
        j.gamed = gamed;
        j.gamed_tid = GAMED_TID;
        j.pending = Some(Pending::Finish);
        let out = run_work(
            &mut h,
            clikey,
            &mut j,
            J::FIN_SERVICE_ENTRY,
            J::TASK_FINISH_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        (h, clikey, out)
    }

    #[test]
    fn fin_service_entry_ok_extends_the_quota_and_replies_to_the_peer() {
        for (peer, gate_reply) in [(Some(lgate()), true), (None, false)] {
            for gamed in [Some(gamed()), None] {
                let (mut h, clikey, (done, next, rec)) = finish_ok(peer, gamed);
                assert_eq!((done, next), (true, J::FIN));
                if gate_reply {
                    assert_eq!(rec, vec![ok(clikey, 4)]);
                } else if gamed.is_some() {
                    assert_gamed_sent(
                        &rec,
                        LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk::CMD,
                    );
                } else {
                    assert_eq!(rec, vec![]);
                }
                let o = owner(&mut h, clikey);
                assert!(o.service_entries.is_empty());
                assert_eq!(o.jumping_character_creation_quota.creation_quota, 6);
            }
        }
    }

    #[test]
    fn send_fail_reason_to_gamed_or_nobody_sends_no_gate_packet() {
        for gamed in [Some(gamed()), None] {
            let (mut h, clikey) = session(CliState::S2_0);
            let mut j = ready(seam());
            j.lgate = None;
            j.gamed = gamed;
            let out = run_work(
                &mut h,
                clikey,
                &mut j,
                J::CHECK_ACCOUNT_INVENTORY_ITEM,
                J::TASK_CHECK_ACCOUNT_INVENTORY_ITEM_TIMEOUT,
                TaskParam::None,
            );
            let (done, next, rec) = out;
            assert_eq!((done, next), (true, J::FIN));
            if gamed.is_some() {
                assert_gamed_sent(
                    &rec,
                    LobbyGameExtendJumpingCharacterCreationQuotaWithAccountInventoryItemFail::CMD,
                );
            } else {
                assert_eq!(rec, vec![]);
            }
        }
    }

    #[test]
    fn gamed_fail_reason_maps_each_reason() {
        let cases = [
            (Reason::LOBBYLOBBYGATE_SYSTEM_ERROR, 2),
            (Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE, 6),
            (Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE, 7),
            (Reason::LOBBYLOBBYGATE_IN_SERVICE_ENTRY, 59),
            (
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NO_SUCH_ITEM,
                60,
            ),
            (
                Reason::LOBBYLOBBYGATE_EXTENDJUMPINGCHARACTERCREATIONQUOTAWITHACCOUNTINVENTORYITEMFAILREASON_NOT_USABLE_ITEM,
                61,
            ),
            (not_proper(), 62),
            (transaction_fail(), 63),
            (Reason::LOBBYLOBBYGATE_NO_SUCH_SESSION, 1),
        ];
        for (reason, gamed) in cases {
            assert_eq!(gamed_fail_reason(reason), gamed);
        }
    }

    /// Starts the job with the connected links. Returns the daemon, the session and the job id. The job waits
    /// for the answer to `RetrieveSingleWarehouseItemReq`.
    fn started() -> (H, u64, u64) {
        let (mut h, clikey) = session(CliState::S2_0);
        let (jobid, rec) = start(
            &mut h,
            clikey,
            CliSessionJobKind::ExtendJumpingCharacterCreationQuota(Box::new(J::new(seam()))),
            J::TASK_INIT,
            req_param(req()),
        );
        assert_eq!(rec, vec![retrieve_req(&mut h, clikey, jobid)]);
        assert_eq!(acciv_tran_count(&h), 1);
        (h, clikey, jobid)
    }

    #[test]
    fn job_runs_each_step_through_the_account_inventory_handlers() {
        let (mut h, clikey, jobid) = started();
        let waits = |h: &H| h.service.job_mgr.find(jobid).map(|j| j.base.state);
        assert_eq!(waits(&h), Some(J::CHECK_ACCOUNT_INVENTORY_ITEM));
        // HandleAccountInventoryLobby_RetrieveSingleWarehouseItemOk gives task 156.
        let rec = feed_packet(
            &mut h,
            acciv_session(),
            &AccountInventoryLobbyRetrieveSingleWarehouseItemOk {
                tid: jobid,
                owner_pc_id: 0,
                instance_id: ITEM,
                label_id: LABEL,
                data_id: DATA,
                state: ITEM_STATE_USABLE,
            },
        );
        assert_eq!(rec, vec![try_extend(&mut h, clikey, jobid)]);
        assert_eq!(acciv_tran_count(&h), 0);
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_START_DONE,
            TaskParam::Db(Ok(DbOut::Id(SID))),
        );
        assert_eq!(rec, vec![try_req(&mut h, clikey, jobid)]);
        assert_eq!(waits(&h), Some(J::TRY_CONSUME_ACCOUNT_INVENTORY_ITEM));
        assert_eq!(acciv_tran_count(&h), 1);
        // HandleAccountInventoryLobby_TryWarehouseItemConsumptionOk gives task 159.
        let rec = feed_packet(
            &mut h,
            acciv_session(),
            &AccountInventoryLobbyTryWarehouseItemConsumptionOk { tid: jobid },
        );
        assert_eq!(rec, vec![consume_item_tried(&mut h, clikey, jobid)]);
        assert_eq!(acciv_tran_count(&h), 0);
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_CONSUME_ITEM_TRIED_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![task_done(&mut h, clikey, jobid)]);
        assert_eq!(waits(&h), Some(J::EXTEND_JUMPING_CHARACTER_CREATION_QUOTA));
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_TASK_DONE_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![finish_req(&mut h, clikey, jobid)]);
        assert_eq!(waits(&h), Some(J::FIN_CONSUME_ACCOUNT_INVENTORY_ITEM));
        assert_eq!(acciv_tran_count(&h), 1);
        // HandleAccountInventoryLobby_FinishWarehouseItemConsumptionOk gives task 162.
        let rec = feed_packet(
            &mut h,
            acciv_session(),
            &AccountInventoryLobbyFinishWarehouseItemConsumptionOk { tid: jobid },
        );
        assert_eq!(rec, vec![consume_item_finished(&mut h, clikey, jobid)]);
        assert_eq!(acciv_tran_count(&h), 0);
        let rec = exec(
            &mut h,
            jobid,
            J::TASK_CONSUME_ITEM_FINISHED_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![finish(&mut h, clikey, jobid)]);
        assert_eq!(waits(&h), Some(J::FIN_SERVICE_ENTRY));
        assert_eq!(service_state(&mut h, clikey), Some(4));
        let rec = exec(&mut h, jobid, J::TASK_FINISH_DONE, TaskParam::Db(Ok(DbOut::None)));
        assert_eq!(rec, vec![ok(clikey, 4)]);
        assert_eq!(waits(&h), None);
        assert!(owner(&mut h, clikey).service_entries.is_empty());
    }

    #[test]
    fn job_times_out_through_the_tick_timer() {
        let (mut h, clikey, jobid) = started();
        let not_available = fail(clikey, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE);
        h.advance(29_999);
        let rec = h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_TICK_TIMER,
        });
        assert!(!rec.contains(&not_available));
        h.advance(1);
        // The expired transaction gives task 158.
        let rec = h.feed(Event::Timer {
            token: ACCOUNT_INVENTORY_TICK_TIMER,
        });
        assert!(rec.contains(&not_available));
        assert!(h.service.job_mgr.find(jobid).is_none());
        assert_eq!(acciv_tran_count(&h), 0);
    }

    fn handler_req(
        cli_key: u64,
    ) -> LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq {
        LobbyLobbyGateExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq {
            cli_key,
            label_id: LABEL,
            item_instance_id: ITEM,
            item_data_id: 111,
        }
    }

    #[test]
    fn handler_without_session_sends_no_such_session() {
        let mut h = link_daemon(Some(true), Some(true));
        let ((), rec) = drive(&mut h, |d, cx| {
            d.handle_lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_req(
                cx,
                lgate(),
                handler_req(0x999),
            );
        });
        assert_eq!(rec, vec![fail(0x999, Reason::LOBBYLOBBYGATE_NO_SUCH_SESSION)]);
    }

    /// Runs the gate handler for the session `clikey` on `h`.
    fn handle(h: &mut H, clikey: u64) -> Vec<Rec> {
        let ((), rec) = drive(h, |d, cx| {
            d.handle_lobby_lobby_gate_extend_jumping_character_creation_quota_with_account_inventory_item_req(
                cx,
                lgate(),
                handler_req(clikey),
            );
        });
        rec
    }

    #[test]
    fn handler_starts_the_job_with_the_default_seam() {
        let (mut h, clikey) = session(CliState::S2_0);
        let rec = handle(&mut h, clikey);
        // The service item lists of the config key accept the item, so the job sends the item check.
        assert!(
            matches!(
                rec.as_slice(),
                [Recorded::Send { session, cmd, .. }]
                    if *session == acciv_session() && *cmd == AccountInventoryLobbyRetrieveSingleWarehouseItemReq::CMD
            ),
            "{rec:?}"
        );
        assert_eq!(acciv_tran_count(&h), 1);
    }

    #[test]
    fn handler_without_account_inventory_sends_not_available() {
        let (mut h, clikey) = session_on(link_daemon(Some(true), None), CliState::S2_0);
        assert_eq!(
            handle(&mut h, clikey),
            vec![fail(clikey, Reason::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE)]
        );
    }
}
