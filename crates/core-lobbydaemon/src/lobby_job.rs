//! The job frame. C++ files: `LobbyJob.cpp` and `CliSessionJob.cpp`.
//!
//! A C++ job is a class with a state number and a `work(task, param)` function. The Rust form keeps the state
//! number, the task number and the `work` function. See `STYLE.md` (R6) for the pattern.

use std::collections::BTreeMap;

use contract::{Cx, ShardId};

use crate::abandon_charge_job::AbandonChargeJob;
use crate::cancel_wait_character_deletion_job::CancelWaitCharacterDeletionJob;
use crate::cli_session::CliSession;
use crate::cli_session_table::CliSessionTable;
use crate::create_character_job::CreateCharacterJob;
use crate::delete_character_job::DeleteCharacterJob;
use crate::end_wait_game_world_job::EndWaitGameWorldJob;
use crate::enter_game_world_job::EnterGameWorldJob;
use crate::extend_jumping_character_creation_quota_job::ExtendJumpingCharacterCreationQuotaJob;
use crate::get_charge_info_job::GetChargeInfoJob;
use crate::giveup_wait_game_world_job::GiveupWaitGameWorldJob;
use crate::init_cli_session_wlobby_token_job::InitCliSessionWlobbyTokenJob;
use crate::init_cli_session_wnp_token_job::InitCliSessionWnpTokenJob;
use crate::kick_job::KickJob;
use crate::leave_game_world_job::LeaveGameWorldJob;
use crate::lobby_gate_channel::LobbyGateChannelManager;
use crate::lobby_predefine::CliState;
use crate::logout_in_game_world_job::LogoutInGameWorldJob;
use crate::logout_job::LogoutJob;
use crate::np_service_channel::{NpLink, NpMessage};
use crate::recover_pc_job::RecoverPcJob;
use crate::second_password_get_status_job::SecondPasswordGetStatusJob;
use crate::second_password_is_verified_job::SecondPasswordIsVerifiedJob;
use crate::start_charge_job::StartChargeJob;
use crate::start_cli_session_wlobby_token_job::StartCliSessionWlobbyTokenJob;
use crate::start_cli_session_wnp_token_job::StartCliSessionWnpTokenJob;
use crate::stop_charge_job::StopChargeJob;
use crate::try_enter_game_world_job::TryEnterGameWorldJob;
use crate::{Config, Env, Job, Msg};

use proto::lobby_lobby_gate::LobbyLobbyGateLobbyServiceItem;

use crate::account_inventory::Goods;
use crate::account_inventory_channel::AccountInventoryLink;
use crate::get_goods_count_job::GetGoodsCountJob;
use crate::get_lobby_service_item_job::GetLobbyServiceItemJob;
use crate::list_goods_job::ListGoodsJob;
use crate::list_lobby_service_item_job::ListLobbyServiceItemJob;
use crate::take_goods_job::TakeGoodsJob;

/// PDB: `LobbyJobDef`.
#[derive(Debug, PartialEq, Eq)]
pub struct LobbyJobDef {
    /// PDB: `type`.
    pub r#type: i32,
    /// PDB: `fin`. The last state.
    pub fin: i32,
    /// PDB: `desc`.
    pub desc: &'static str,
}

/// PDB: `LobbyJob::Result`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Result {
    /// PDB: `JOB_DONE`. The job did one step and waits.
    JobDone,
    /// PDB: `JOB_FIN`. The job is in its last state.
    JobFin,
}

/// LIFT: the `void* param` of `LobbyJob::work`. Each task knows the type of its parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskParam<'a> {
    /// PDB: `nullptr`.
    None,
    /// PDB: a `short*`. `KickJob::worldKickFail` reads it.
    Short(i16),
    /// LIFT: the result of a `LobbyDB` call. The C++ calls the database in the task and has no parameter.
    Db(crate::lobby_db_call::DbOutcome),
    /// PDB: `CreateCharacterReqParam`.
    CreateCharacterReq(Box<crate::create_character_job::CreateCharacterReqParam>),
    /// PDB: `CreateCharacterOkParam`.
    CreateCharacterOk(Box<crate::create_character_job::CreateCharacterOkParam>),
    /// PDB: `CancelWaitCharacterDeletionReqParam`.
    CancelWaitCharacterDeletionReq(
        Box<crate::cancel_wait_character_deletion_job::CancelWaitCharacterDeletionReqParam>,
    ),
    /// PDB: `DeleteCharacterReqParam`.
    DeleteCharacterReq(Box<crate::delete_character_job::DeleteCharacterReqParam>),
    /// PDB: `DeleteCharacterOkParam`.
    DeleteCharacterOk(crate::delete_character_job::DeleteCharacterOkParam),
    /// PDB: a `_StsMsg*`. The NP message handlers give it (`NPLobbyMessageHandler.cpp`).
    Np(&'a NpMessage),
    /// PDB: `ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam`.
    ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq(
        Box<
            crate::extend_jumping_character_creation_quota_job::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReqParam,
        >,
    ),
    /// PDB: an `int*`. `HandleAccountInventoryLobby_GetGoodsCountOk` gives it.
    Int(i32),
    /// PDB: a `char*`. The language code of `ListGoodsJob::init`.
    Char(u8),
    /// PDB: `ListGoodsOkParam*`.
    Goods(&'a [Goods]),
    /// PDB: `RetrieveLobbyServiceItemListOkParam*`.
    ServiceItemList {
        /// PDB: `searchCount`.
        search_count: i32,
        /// PDB: `items`.
        items: &'a [LobbyLobbyGateLobbyServiceItem],
    },
    /// PDB: `TakeGoodsOkParam*`.
    TakeGoods(&'a [LobbyLobbyGateLobbyServiceItem]),
    /// PDB: `RetrieveSingleWarehouseItemOkParam*`. The item pointer can be null.
    Item(Option<&'a LobbyLobbyGateLobbyServiceItem>),
    /// PDB: `GetCharacterGoodsCountOkParam*` (`LobbyJobParams.h`).
    CharacterGoodsCount {
        /// PDB: `goodsCount`.
        goods_count: i32,
        /// PDB: `takedGoodsCount`.
        taked_goods_count: i32,
    },
    /// PDB: the `unsigned long long*` receipt id of `HandlePostOfficeRegisterPostOk` (task 171).
    RegisterPostOk(u64),
    /// PDB: `PostOfficeRegisterPostFailParam*` of `HandlePostOfficeRegisterPostFail` (task 172).
    RegisterPostFail {
        /// PDB: `receiptId`.
        receipt_id: u64,
        /// PDB: `reason`.
        reason: i16,
    },
    /// PDB: `ChangeCharacterAppearanceOkParam*`, `ChangeCharacterSexOkParam*` or `ChangeCharacterRaceOkParam*`
    /// (`showcaseData`, `showcaseDataSize`) of `HandleLobbyGame_Change*Ok`.
    Showcase(&'a [u8]),
    /// PDB: `RenameCharacterOkParam*` of `HandleLobbyGame_RenameCharacterOk` (task 126).
    RenameCharacterOk {
        /// PDB: `pcid`.
        pcid: u64,
    },
}

/// PDB: `LobbyJob`. The part that all jobs have.
#[derive(Debug, PartialEq, Eq)]
pub struct LobbyJob {
    /// PDB: `_id`.
    pub id: u64,
    /// PDB: `_state`.
    pub state: i32,
    /// PDB: `_lastState`.
    pub last_state: i32,
    /// PDB: `GetDefinition`.
    pub def: &'static LobbyJobDef,
}

impl LobbyJob {
    /// PDB: `LobbyJob::transit` (LobbyDaemon 0xc1710).
    pub fn transit(&mut self, state: i32) -> bool {
        if state <= 0 || state > self.def.fin {
            tracing::error!(
                to = state,
                tid = self.id,
                job_type = self.def.r#type,
                state = self.state,
                "== CRASH == [job], transit fail; state out of range"
            );
            return false;
        }
        if state < self.state {
            tracing::error!(
                to = state,
                tid = self.id,
                job_type = self.def.r#type,
                state = self.state,
                "== CRASH == [job], transit fail; roll back not allowed"
            );
            return false;
        }
        self.last_state = self.state;
        self.state = state;
        tracing::debug!(
            from = self.last_state,
            tid = self.id,
            job_type = self.def.r#type,
            state,
            "[job], transit ok"
        );
        true
    }
}

/// LIFT: writes a job log. PDB: the `JOB_LOG` macro of each job file. It adds the job fields and the session
/// fields to each log.
macro_rules! job_log {
    ($level:ident, $job:expr, $owner:expr, $msg:literal $(, $key:ident = $value:expr)* $(,)?) => {
        tracing::$level!(
            tid = $job.id,
            job_type = $job.def.r#type,
            state = $job.state,
            cli_key = $owner.clikey,
            cli_state = %$owner.state,
            $($key = $value,)*
            $msg
        )
    };
}
pub(crate) use job_log;

/// LIFT: the job classes that have a `CliSession` owner. PDB: the classes that derive from `CliSessionJob`.
#[derive(Debug, PartialEq, Eq)]
pub enum CliSessionJobKind {
    /// PDB: `InitCliSessionWlobbyTokenJob`.
    InitCliSessionWlobbyToken(InitCliSessionWlobbyTokenJob),
    /// PDB: `StartCliSessionWlobbyTokenJob`.
    StartCliSessionWlobbyToken(StartCliSessionWlobbyTokenJob),
    /// PDB: `LogoutJob`.
    Logout(LogoutJob),
    /// PDB: `KickJob`.
    Kick(KickJob),
    /// PDB: `CreateCharacterJob`.
    CreateCharacter(Box<CreateCharacterJob>),
    /// PDB: `CancelWaitCharacterDeletionJob`.
    CancelWaitCharacterDeletion(Box<CancelWaitCharacterDeletionJob>),
    /// PDB: `RecoverPcJob`.
    RecoverPc(Box<RecoverPcJob>),
    /// PDB: `DeleteCharacterJob`.
    DeleteCharacter(Box<DeleteCharacterJob>),
    /// PDB: `InitCliSessionWnpTokenJob`.
    InitCliSessionWnpToken(InitCliSessionWnpTokenJob),
    /// PDB: `StartCliSessionWnpTokenJob`.
    StartCliSessionWnpToken(Box<StartCliSessionWnpTokenJob>),
    /// PDB: `StartChargeJob`.
    StartCharge(StartChargeJob),
    /// PDB: `StopChargeJob`.
    StopCharge(StopChargeJob),
    /// PDB: `AbandonChargeJob`.
    AbandonCharge(AbandonChargeJob),
    /// PDB: `GetChargeInfoJob`.
    GetChargeInfo(GetChargeInfoJob),
    /// PDB: `SecondPasswordGetStatusJob`.
    SecondPasswordGetStatus(SecondPasswordGetStatusJob),
    /// PDB: `SecondPasswordIsVerifiedJob`.
    SecondPasswordIsVerified(SecondPasswordIsVerifiedJob),
    /// PDB: `ExtendJumpingCharacterCreationQuotaJob`.
    ExtendJumpingCharacterCreationQuota(Box<ExtendJumpingCharacterCreationQuotaJob>),
    /// PDB: `GetGoodsCountJob`.
    GetGoodsCount(GetGoodsCountJob),
    /// PDB: `ListGoodsJob`.
    ListGoods(ListGoodsJob),
    /// PDB: `TakeGoodsJob`.
    TakeGoods(TakeGoodsJob),
    /// PDB: `ListLobbyServiceItemJob`.
    ListLobbyServiceItem(ListLobbyServiceItemJob),
    /// PDB: `GetLobbyServiceItemJob`.
    GetLobbyServiceItem(GetLobbyServiceItemJob),
    /// PDB: `LogoutInGameWorldJob`.
    LogoutInGameWorld(LogoutInGameWorldJob),
    /// PDB: `GiveupWaitGameWorldJob`.
    GiveupWaitGameWorld(GiveupWaitGameWorldJob),
    /// PDB: `EndWaitGameWorldJob`.
    EndWaitGameWorld(EndWaitGameWorldJob),
    /// PDB: `LeaveGameWorldJob`.
    LeaveGameWorld(LeaveGameWorldJob),
    /// PDB: `EnterGameWorldJob`.
    EnterGameWorld(EnterGameWorldJob),
    /// PDB: `TryEnterGameWorldJob`.
    TryEnterGameWorld(Box<TryEnterGameWorldJob>),
}

impl CliSessionJobKind {
    const fn definition(&self) -> &'static LobbyJobDef {
        match self {
            Self::InitCliSessionWlobbyToken(_) => &InitCliSessionWlobbyTokenJob::DEF,
            Self::StartCliSessionWlobbyToken(_) => &StartCliSessionWlobbyTokenJob::DEF,
            Self::Logout(_) => &LogoutJob::DEF,
            Self::Kick(_) => &KickJob::DEF,
            Self::CreateCharacter(_) => &CreateCharacterJob::DEF,
            Self::CancelWaitCharacterDeletion(_) => &CancelWaitCharacterDeletionJob::DEF,
            Self::RecoverPc(_) => &RecoverPcJob::DEF,
            Self::DeleteCharacter(_) => &DeleteCharacterJob::DEF,
            Self::InitCliSessionWnpToken(_) => &InitCliSessionWnpTokenJob::DEF,
            Self::StartCliSessionWnpToken(_) => &StartCliSessionWnpTokenJob::DEF,
            Self::StartCharge(_) => &StartChargeJob::DEF,
            Self::StopCharge(_) => &StopChargeJob::DEF,
            Self::AbandonCharge(_) => &AbandonChargeJob::DEF,
            Self::GetChargeInfo(_) => &GetChargeInfoJob::DEF,
            Self::SecondPasswordGetStatus(_) => &SecondPasswordGetStatusJob::DEF,
            Self::SecondPasswordIsVerified(_) => &SecondPasswordIsVerifiedJob::DEF,
            Self::ExtendJumpingCharacterCreationQuota(_) => &ExtendJumpingCharacterCreationQuotaJob::DEF,
            Self::GetGoodsCount(_) => &GetGoodsCountJob::DEF,
            Self::ListGoods(_) => &ListGoodsJob::DEF,
            Self::TakeGoods(_) => &TakeGoodsJob::DEF,
            Self::ListLobbyServiceItem(_) => &ListLobbyServiceItemJob::DEF,
            Self::GetLobbyServiceItem(_) => &GetLobbyServiceItemJob::DEF,
            Self::LogoutInGameWorld(_) => &LogoutInGameWorldJob::DEF,
            Self::GiveupWaitGameWorld(_) => &GiveupWaitGameWorldJob::DEF,
            Self::EndWaitGameWorld(_) => &EndWaitGameWorldJob::DEF,
            Self::LeaveGameWorld(_) => &LeaveGameWorldJob::DEF,
            Self::EnterGameWorld(_) => &EnterGameWorldJob::DEF,
            Self::TryEnterGameWorld(_) => &TryEnterGameWorldJob::DEF,
        }
    }
}

/// PDB: `CliSessionJob`. A job with an owner session.
#[derive(Debug, PartialEq, Eq)]
pub struct CliSessionJob {
    /// The `LobbyJob` base.
    pub base: LobbyJob,
    /// PDB: `CliSessionJob::_owner`. LIFT: the cli-key. The job does not hold a pointer.
    pub owner: u64,
    /// The job class and its data.
    pub kind: CliSessionJobKind,
}

impl CliSessionJob {
    /// PDB: `CliSessionJob::CliSessionJob` (LobbyDaemon 0x3bef0).
    #[must_use]
    pub const fn new(owner: u64, kind: CliSessionJobKind) -> Self {
        Self {
            base: LobbyJob {
                id: 0,
                state: 0,
                last_state: 0,
                def: kind.definition(),
            },
            owner,
            kind,
        }
    }

    /// PDB: `CliSessionJob::dispatch_work` (LobbyDaemon 0x3c010) and `LobbyJob::dispatch_work` (0x122b0): they
    /// call `LobbyJob::work`, the virtual function.
    ///
    /// LIFT: the owner lock of `CliSessionJob::dispatch_work` is not necessary. The shard owns the session.
    fn dispatch_work(
        &mut self,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        let base = &mut self.base;
        match &mut self.kind {
            CliSessionJobKind::InitCliSessionWlobbyToken(j) => j.work(base, owner, env, task),
            CliSessionJobKind::StartCliSessionWlobbyToken(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::Logout(j) => j.work(base, owner, env, task),
            CliSessionJobKind::Kick(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::CreateCharacter(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::CancelWaitCharacterDeletion(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::RecoverPc(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::DeleteCharacter(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::InitCliSessionWnpToken(j) => j.work(base, owner, task),
            CliSessionJobKind::StartCliSessionWnpToken(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::StartCharge(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::StopCharge(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::AbandonCharge(j) => j.work(base, owner, env, task),
            CliSessionJobKind::GetChargeInfo(j) => j.work(base, owner, env, task),
            CliSessionJobKind::SecondPasswordGetStatus(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::SecondPasswordIsVerified(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::ExtendJumpingCharacterCreationQuota(j) => {
                j.work(base, owner, env, task, param)
            }
            CliSessionJobKind::GetGoodsCount(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::ListGoods(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::TakeGoods(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::ListLobbyServiceItem(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::GetLobbyServiceItem(j) => j.work(base, owner, env, task, param),
            CliSessionJobKind::LogoutInGameWorld(j) => j.work(base, owner, env, task),
            CliSessionJobKind::GiveupWaitGameWorld(j) => j.work(base, owner, env, task),
            CliSessionJobKind::EndWaitGameWorld(j) => j.work(base, owner, env, task),
            CliSessionJobKind::LeaveGameWorld(j) => j.work(base, owner, env, task),
            CliSessionJobKind::EnterGameWorld(j) => j.work(base, owner, env, task),
            CliSessionJobKind::TryEnterGameWorld(j) => j.work(base, owner, env, task, param),
        }
    }

    /// PDB: `LobbyJob::execute` (LobbyDaemon 0xc18d0).
    pub fn execute(
        &mut self,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> Result {
        let fin = self.base.def.fin;
        if self.base.state == fin {
            return Result::JobDone;
        }
        if !self.dispatch_work(owner, env, task, param) && self.base.state != fin {
            self.base.transit(fin);
        }
        if self.base.state == fin {
            Result::JobFin
        } else {
            Result::JobDone
        }
    }

    /// PDB: `LobbyJob::resume` (LobbyDaemon 0xc1990). It runs the task only if the job is in `state`.
    ///
    /// PARITY: the C++ gives `nullptr` to `work`, not the parameter.
    pub fn resume(&mut self, owner: &mut CliSession, env: &mut Env<'_, '_>, state: i32, task: i32) -> Result {
        let fin = self.base.def.fin;
        if self.base.state == fin || self.base.state != state {
            return Result::JobDone;
        }
        if !self.dispatch_work(owner, env, task, TaskParam::None) && self.base.state != fin {
            self.base.transit(fin);
        }
        if self.base.state == fin {
            Result::JobFin
        } else {
            Result::JobDone
        }
    }
}

/// LIFT: the parts of the daemon that a job run needs. It keeps the argument lists short.
pub struct JobCx<'a, 'c> {
    /// The context of the event.
    pub cx: &'a mut Cx<'c, Msg, Job>,
    /// The config.
    pub config: &'a Config,
    /// The session table of the shard.
    pub table: &'a mut CliSessionTable,
    /// The gate directory.
    pub gates: &'a LobbyGateChannelManager,
    /// The way to the NP channel.
    pub np: NpLink<'a>,
    /// The way to the account inventory channel.
    pub acciv: AccountInventoryLink<'a>,
    /// The token desk and the gamed directory of the shard.
    pub world: crate::WorldLink<'a>,
}

/// PDB: `LobbyJobManager`. It holds the jobs that wait for an event.
#[derive(Debug)]
pub struct LobbyJobManager {
    /// PDB: the static counter of `GenerateJobid` (LobbyDaemon 0x99410).
    seed: u64,
    /// LIFT: the high bits of each job id.
    shard: ShardId,
    /// PDB: `LobbyJobManager::_jobs`.
    jobs: BTreeMap<u64, CliSessionJob>,
}

/// LIFT: the low bits of a cli-key or a job id hold the counter. The 16 high bits hold the shard.
pub const KEY_COUNTER_BITS: u32 = 48;

/// LIFT: makes a key from a shard and a counter. See [`KEY_COUNTER_BITS`].
#[must_use]
pub const fn shard_key(shard: ShardId, counter: u64) -> u64 {
    ((shard.0 as u64) << KEY_COUNTER_BITS) | (counter & ((1 << KEY_COUNTER_BITS) - 1))
}

/// LIFT: the shard in a cli-key or a job id. See [`KEY_COUNTER_BITS`].
#[must_use]
pub const fn shard_of_key(key: u64) -> ShardId {
    // The shift leaves 16 bits.
    #[allow(clippy::cast_possible_truncation)]
    ShardId((key >> KEY_COUNTER_BITS) as u16)
}

impl LobbyJobManager {
    /// PDB: `LobbyJobManager::Initialize` (LobbyDaemon 0xc1b40).
    ///
    /// BUG(fixed): 0xc1b40: the C++ does not check the results of the two `Alloc` calls. Fix: no raw allocation
    /// exists. Client sees: same.
    #[must_use]
    pub const fn initialize(shard: ShardId) -> Self {
        Self {
            seed: 0,
            shard,
            jobs: BTreeMap::new(),
        }
    }

    /// PDB: `GenerateJobid` (LobbyDaemon 0x99410).
    ///
    /// PARITY: the C++ has one counter for the process. Each shard has its own counter, and the shard id is in
    /// the high bits. A job id never goes to a peer as a number with a meaning.
    fn idgen(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(1);
        if shard_key(ShardId(0), self.seed) == 0 {
            tracing::error!("[lobby], job-id overflow");
            self.seed = 1;
        }
        shard_key(self.shard, self.seed)
    }

    /// The number of jobs that wait.
    #[must_use]
    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    /// True if no job waits.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    /// LIFT: runs one step and removes a finished session. `resume` holds the state for `LobbyJob::resume`.
    fn run(
        job: &mut CliSessionJob,
        jc: &mut JobCx<'_, '_>,
        resume: Option<i32>,
        task: i32,
        param: TaskParam<'_>,
    ) -> Result {
        let CliSessionTable { sessions, index } = &mut *jc.table;
        let mut env = Env {
            cx: &mut *jc.cx,
            config: jc.config,
            index,
            gates: jc.gates,
            world: jc.world.reborrow(),
            np: jc.np.reborrow(),
            acciv: jc.acciv.reborrow(),
        };
        let clikey = job.owner;
        let step = |owner: &mut CliSession, env: &mut Env<'_, '_>| match resume {
            Some(state) => job.resume(owner, env, state, task),
            None => job.execute(owner, env, task, param),
        };
        let Some(owner) = sessions.get_mut(&clikey) else {
            // LIFT: the C++ job holds a reference, so it can see a session that is not in the table. That
            // session is finished (state 6.0) and has no presence. The Rust job gets a session of that form.
            let mut gone = CliSession::new(clikey);
            gone.state = CliState::S6_0;
            return step(&mut gone, &mut env);
        };
        let result = step(owner, &mut env);
        if owner.deleted {
            sessions.remove(&clikey);
        }
        result
    }

    /// PDB: `LobbyJobManager::Start` (LobbyDaemon 0xc1ed0): `LobbyJobManager::Register` (0xc1c90), then
    /// PDB: `LobbyJobManager::Execute` (0xc2020).
    /// Returns the job id.
    ///
    /// LIFT: the job goes into the map only if it must wait. A job that ends in its first step makes no map
    /// node, so the usual request does not allocate.
    pub fn start(
        &mut self,
        mut job: CliSessionJob,
        jc: &mut JobCx<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> u64 {
        job.base.id = self.idgen();
        let id = job.base.id;
        if Self::run(&mut job, jc, None, task, param) == Result::JobDone {
            self.jobs.insert(id, job);
        }
        id
    }

    /// PDB: `LobbyJobManager::ExecuteW` (LobbyDaemon 0xc20a0).
    pub fn execute_w(&mut self, jobid: u64, jc: &mut JobCx<'_, '_>, task: i32, param: TaskParam<'_>) -> bool {
        let Some(job) = self.jobs.get_mut(&jobid) else {
            tracing::error!(tid = jobid, "[job-mgr], execute fail; no such job");
            return false;
        };
        if Self::run(job, jc, None, task, param) == Result::JobFin {
            self.jobs.remove(&jobid);
        }
        true
    }

    /// PDB: `LobbyJobManager::ResumeW` (LobbyDaemon 0xc2140).
    pub fn resume_w(&mut self, jobid: u64, jc: &mut JobCx<'_, '_>, state: i32, task: i32) -> bool {
        let Some(job) = self.jobs.get_mut(&jobid) else {
            tracing::error!(tid = jobid, "[job-mgr], resume fail; no such job");
            return false;
        };
        if Self::run(job, jc, Some(state), task, TaskParam::None) == Result::JobFin {
            self.jobs.remove(&jobid);
        }
        true
    }

    /// LIFT: true if the job waits. PDB: `LobbyJobManager::find` (LobbyDaemon 0xc23d0).
    #[must_use]
    pub fn find(&self, jobid: u64) -> Option<&CliSessionJob> {
        self.jobs.get(&jobid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static DEF: LobbyJobDef = LobbyJobDef {
        r#type: 99,
        fin: 3,
        desc: "TestJob",
    };

    #[test]
    fn transit_rejects_out_of_range_and_roll_back() {
        let mut job = LobbyJob {
            id: 1,
            state: 0,
            last_state: 0,
            def: &DEF,
        };
        assert!(!job.transit(0));
        assert!(!job.transit(4));
        assert!(job.transit(2));
        assert_eq!((job.state, job.last_state), (2, 0));
        assert!(!job.transit(1));
        assert!(job.transit(2));
        assert!(job.transit(3));
        assert_eq!((job.state, job.last_state), (3, 2));
    }

    #[test]
    fn shard_key_round_trip() {
        let key = shard_key(ShardId(3), 7);
        assert_eq!(key, 0x0003_0000_0000_0007);
        assert_eq!(shard_of_key(key), ShardId(3));
    }

    #[test]
    fn idgen_puts_shard_in_high_bits() {
        let mut m = LobbyJobManager::initialize(ShardId(2));
        assert_eq!(m.idgen(), shard_key(ShardId(2), 1));
        assert_eq!(m.idgen(), shard_key(ShardId(2), 2));
        assert!(m.is_empty());
    }
}
