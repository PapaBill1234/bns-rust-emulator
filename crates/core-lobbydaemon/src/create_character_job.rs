//! The creation of a character. C++ file: `CreateCharacterJob.cpp`.
//!
//! LIFT: the C++ calls `LobbyDB` in a step and waits. The Rust job sends the call as a job and waits for the
//! result in a LIFT task (1000 and up). The result comes as `TaskParam::Db`.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves.
//!
//! LIFT: the gate send functions (`SendCreateCharacterOk`, `SendCreateCharacterFail`) are in the scope of the card
//! ld-session. This module makes the `proto::lobby_lobby_gate` packets and calls [`LobbyGateChannel::send`].

use bloodlib::string_util::Id128;
use contract::WStr;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateCreateCharacterFail, LobbyLobbyGateCreateCharacterOk, LobbyLobbyGateFailReason as Reason,
};

use crate::Env;
use crate::character::{Character, CharacterDb, CharacterState, Status};
use crate::character_ops::ErrCode;
use crate::character_seam::{
    CharacterSeam, GamedChannel, call_lobby_db, find_character, get_character_in_slot,
    get_lobby_service_by_type, remove_character,
};
use crate::cli_session::{CliSession, LobbyError};
use crate::lobby_db_call::{DbOutcome, LobbyDbCall};
use crate::lobby_gate_channel::LobbyGateChannel;
use crate::lobby_job::{LobbyJob, LobbyJobDef, TaskParam, job_log};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{NpLobbyJobTransaction, NpMessageBody, ResponseSlotGetSlot};
use crate::rule_set::{CheckNameResult, RuleSet};

/// PDB: the size of `CreateCharacterReqParam::characterName` (`wchar_t[33]`), with the end zero.
const CHARACTER_NAME_SIZE: usize = 33;
/// PDB: the size of `CreateCharacterReqParam::characterMakeData`.
const CHARACTER_MAKE_DATA_SIZE: usize = 256;
/// The `LobbyService` type that `responseGetSlot` looks for.
// ❓ The PDB has no name for the value 1. `LobbyService::DB::serviceType` is a plain `char`.
const SLOT_LOBBY_SERVICE_TYPE: i32 = 1;

/// PDB: `CreateCharacterReqParam`. The parameter of task 10.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateCharacterReqParam {
    /// PDB: `lgate`.
    pub lgate: Option<LobbyGateChannel>,
    /// PDB: `slotid`.
    pub slotid: Id128,
    /// PDB: `wid`.
    pub wid: i16,
    /// PDB: `characterName` (`wchar_t[33]`). The name ends at the first zero unit, as with `wcslen`.
    pub character_name: Vec<u16>,
    /// PDB: `characterMakeData` and `characterMakeDataSize`.
    pub character_make_data: Vec<u8>,
    /// PDB: `jumpingCharacter`.
    pub jumping_character: bool,
}

impl CreateCharacterReqParam {
    /// LIFT: `wcslen(characterName)`. The name up to the first zero unit.
    fn name(&self) -> &[u16] {
        self.character_name.split(|&c| c == 0).next().unwrap_or_default()
    }
}

/// PDB: `CreateCharacterOkParam`. The parameter of task 105.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateCharacterOkParam {
    /// PDB: `job`.
    pub job: i16,
    /// PDB: `level`.
    pub level: i16,
    /// PDB: `showcaseData` and `showcaseDataSize`.
    pub showcase_data: Vec<u8>,
}

/// LIFT: the `LobbyDB` call that the job waits for, and the data of the C++ step after the call.
#[derive(Debug, PartialEq, Eq)]
enum Pending {
    /// `LobbyDB::CheckValidityOfCharacterName` in `init`.
    CheckValidityOfCharacterName(Box<CreateCharacterReqParam>),
    /// `Character::TryCreation` in `tryCreateCharacter`. The new character is not in the list yet.
    TryCreation(Box<Character>),
    /// `Character::FinishCreation` in `createCharacterOk`.
    FinishCreation {
        /// The parameter of task 105.
        ok: Box<CreateCharacterOkParam>,
        /// The `useQuota` flag of the C++.
        use_quota: bool,
    },
    /// `Character::CancelCreation` in `createCharacterFail`.
    CancelCreation,
}

/// PDB: `CreateCharacterJob`.
///
/// LIFT: the job has no `_tran`. The gamed stand-in has no transaction timer (card ld-world).
#[derive(Debug, PartialEq, Eq)]
pub struct CreateCharacterJob {
    /// LIFT: the parts of the daemon that are not ported. See [`CharacterSeam`].
    seam: CharacterSeam,
    /// PDB: `_lgate`.
    lgate: Option<LobbyGateChannel>,
    /// PDB: `_gamed`.
    gamed: Option<GamedChannel>,
    /// PDB: `_pcid`.
    pcid: u64,
    /// PDB: `_slotid`.
    slotid: Id128,
    /// PDB: `_wid`.
    wid: i16,
    /// PDB: `_characterName` and `_characterNameLen`.
    character_name: Vec<u16>,
    /// PDB: `_characterMakeData` and `_characterMakeDataSize`.
    character_make_data: Vec<u8>,
    /// PDB: `_jumpingCharacter`.
    jumping_character: bool,
    /// LIFT: the `LobbyDB` call that the job waits for.
    pending: Option<Pending>,
}

/// Writes a job log with the request fields (`REQ_FMT` of the C++).
macro_rules! req_log {
    ($level:ident, $job:expr, $owner:expr, $req:expr, $msg:literal $(, $key:ident = $value:expr)* $(,)?) => {
        job_log!(
            $level,
            $job,
            $owner,
            $msg,
            slot_id = tracing::field::display($req.slotid),
            wid = $req.wid,
            name = tracing::field::display(String::from_utf16_lossy($req.name())),
            make_data_size = $req.character_make_data.len(),
            jumping_character = $req.jumping_character,
            $($key = $value,)*
        )
    };
}

impl CreateCharacterJob {
    /// PDB: `CreateCharacterJob::_def` (LobbyDaemon 0x201d50). PDB: `CreateCharacterJob::GetDefinition`
    /// (LobbyDaemon 0x41840).
    pub const DEF: LobbyJobDef = LobbyJobDef {
        r#type: 5,
        fin: Self::FIN,
        desc: "CreateCharacterJob",
    };

    /// PDB: `CreateCharacterJob::INIT`.
    pub const INIT: i32 = 0;
    /// PDB: `CreateCharacterJob::GET_SLOT`.
    pub const GET_SLOT: i32 = 1;
    /// PDB: `CreateCharacterJob::CREATE_CHARACTER`.
    pub const CREATE_CHARACTER: i32 = 2;
    /// PDB: `CreateCharacterJob::FIN`.
    pub const FIN: i32 = 3;

    /// LIFT: the first task. The literal 10 is in `CreateCharacterJob::init` (0x41b10).
    pub const TASK_INIT: i32 = 10;
    /// LIFT: the task "NP sent the slot". The literal 37 is in `work` (0x41a30).
    pub const TASK_RESPONSE_GET_SLOT: i32 = 37;
    /// LIFT: the task "NP did not answer". The literal 38 is in `work` and `reqGetSlot`.
    pub const TASK_EXPIRE_GET_SLOT: i32 = 38;
    /// LIFT: the task "the game world made the character". The literal 105 is in `work`.
    pub const TASK_CREATE_CHARACTER_OK: i32 = 105;
    /// LIFT: the task "the game world refused". The literal 106 is in `work`.
    pub const TASK_CREATE_CHARACTER_FAIL: i32 = 106;
    /// LIFT: the task "the game world did not answer". The literal 107 is in `work` and `tryCreateCharacter`.
    pub const TASK_CREATE_CHARACTER_EXPIRE: i32 = 107;
    /// LIFT: the result of `LobbyDB::CheckValidityOfCharacterName`. No C++ task.
    pub const TASK_CHECK_NAME_DONE: i32 = 1000;
    /// LIFT: the result of `LobbyDB::TryCharacterCreation`. No C++ task.
    pub const TASK_TRY_CREATION_DONE: i32 = 1001;
    /// LIFT: the result of `LobbyDB::FinishCharacterCreation`. No C++ task.
    pub const TASK_FINISH_CREATION_DONE: i32 = 1002;
    /// LIFT: the result of `LobbyDB::CancelCharacterCreation`. No C++ task.
    pub const TASK_CANCEL_CREATION_DONE: i32 = 1003;

    /// PDB: `CreateCharacterJob::CreateCharacterJob` (LobbyDaemon 0x418a0).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller HandleLobbyLobbyGate_CreateCharacterReq not ported"
        )
    )]
    pub(crate) const fn new(seam: CharacterSeam) -> Self {
        Self {
            seam,
            lgate: None,
            gamed: None,
            pcid: 0,
            slotid: Id128::ZERO,
            wid: 0,
            character_name: Vec::new(),
            character_make_data: Vec::new(),
            jumping_character: false,
            pending: None,
        }
    }

    /// PDB: `CreateCharacterJob::work` (LobbyDaemon 0x41a30).
    ///
    /// LIFT: a C++ task with a wrong parameter type reads the wrong memory. A Rust task with a wrong parameter
    /// type does nothing, and `LobbyJob::execute` ends the job.
    pub fn work(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        mut task: i32,
        mut param: TaskParam<'_>,
    ) -> bool {
        let mut result = false;
        if job.state == Self::INIT {
            let param = std::mem::replace(&mut param, TaskParam::None);
            result = match (task, param) {
                (Self::TASK_CHECK_NAME_DONE, TaskParam::Db(outcome))
                    if matches!(self.pending, Some(Pending::CheckValidityOfCharacterName(_))) =>
                {
                    self.init_done(job, owner, env, outcome)
                }
                (task, param) => self.init(job, owner, env, task, param),
            };
            task = 0;
        }
        if job.state == Self::GET_SLOT {
            match task {
                0 => result = self.req_get_slot(job, owner, env),
                Self::TASK_RESPONSE_GET_SLOT => {
                    let param = std::mem::replace(&mut param, TaskParam::None);
                    result = self.response_get_slot(job, owner, env, param);
                    task = 0;
                }
                Self::TASK_EXPIRE_GET_SLOT => {
                    result = self.expire_get_slot(job, owner, env);
                    task = 0;
                }
                _ => {}
            }
        }
        if job.state == Self::CREATE_CHARACTER {
            return match (task, param) {
                (0, _) => self.try_create_character(job, owner, env),
                (Self::TASK_TRY_CREATION_DONE, TaskParam::Db(outcome))
                    if matches!(self.pending, Some(Pending::TryCreation(_))) =>
                {
                    self.try_create_character_done(job, owner, env, outcome)
                }
                (Self::TASK_CREATE_CHARACTER_OK, param) => self.create_character_ok(job, owner, env, param),
                (Self::TASK_FINISH_CREATION_DONE, TaskParam::Db(outcome))
                    if matches!(self.pending, Some(Pending::FinishCreation { .. })) =>
                {
                    self.create_character_ok_done(job, owner, env, outcome)
                }
                (Self::TASK_CREATE_CHARACTER_FAIL, TaskParam::Short(reason)) => {
                    self.create_character_fail(job, owner, env, reason)
                }
                (Self::TASK_CANCEL_CREATION_DONE, TaskParam::Db(outcome))
                    if self.pending == Some(Pending::CancelCreation) =>
                {
                    self.create_character_fail_done(job, owner, env, outcome)
                }
                (Self::TASK_CREATE_CHARACTER_EXPIRE, _) => self.create_character_expire(job, owner, env),
                _ => result,
            };
        }
        result
    }

    /// PDB: `CreateCharacterJob::init` (LobbyDaemon 0x41b10). The part up to `LobbyDB::CheckValidityOfCharacterName`.
    fn init(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        task: i32,
        param: TaskParam<'_>,
    ) -> bool {
        if owner.state != CliState::S2_0 {
            job_log!(error, job, owner, "[job], cli-session not in lobby");
            job.transit(Self::FIN);
            return true;
        }
        let (Self::TASK_INIT, TaskParam::CreateCharacterReq(req)) = (task, param) else {
            job_log!(
                error,
                job,
                owner,
                "== CRASH == [job], invalid task parameter",
                task = task
            );
            job.transit(Self::FIN);
            return true;
        };
        // LIFT: the safety check of the lift (not in the original). The handler (0xc5b10) caps the size at 256 and
        // ends the name with a zero.
        if req.character_make_data.len() > CHARACTER_MAKE_DATA_SIZE || req.name().len() >= CHARACTER_NAME_SIZE
        {
            job_log!(error, job, owner, "[job], invalid parameter");
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER);
        }
        if req.lgate.is_none()
            || req.slotid.is_zero()
            || req.wid == 0
            || req.name().is_empty()
            || req.character_make_data.is_empty()
        {
            req_log!(error, job, owner, req, "[job], invalid parameter");
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER);
        }
        let config = &self.seam.config;
        if !config.enable_jumping_character_creation && req.jumping_character {
            req_log!(
                error,
                job,
                owner,
                req,
                "[job], jumping character creation is disabled"
            );
            return Self::init_fail(job, owner, env, &req, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        if req.jumping_character {
            let ban_id = config.content_ban_id_for_jumping_character;
            if ban_id != 0 && config.enable_content_ban {
                let now = env.unix_now();
                // PARITY: the C++ stops at the first ban with this id.
                if owner
                    .bans
                    .iter()
                    .find(|b| b.id == ban_id)
                    .is_some_and(|b| b.from <= now && now <= b.to)
                {
                    req_log!(error, job, owner, req, "[job], restricted by content ban");
                    return Self::init_fail(
                        job,
                        owner,
                        env,
                        &req,
                        Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CONTENT_BAN,
                    );
                }
            }
            let quota = owner.jumping_character_creation_quota;
            if config.uses_lobby_quota()
                && owner.reserved_creation_count + quota.creation_count >= quota.creation_quota
            {
                req_log!(
                    error,
                    job,
                    owner,
                    req,
                    "[job], restricted by quota",
                    creation_quota = quota.creation_quota,
                    creation_count = quota.creation_count,
                    reserved_creation_count = owner.reserved_creation_count
                );
                return Self::init_fail(
                    job,
                    owner,
                    env,
                    &req,
                    Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CREATION_QUOTA,
                );
            }
        }
        let Some(gw) = self.seam.game_world_registry.get(req.wid) else {
            req_log!(error, job, owner, req, "[job], unkown game-world");
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NO_SUCH_WORLD,
            );
        };
        if let Err(error) = gw.permit_character_management(owner, true) {
            req_log!(error, job, owner, req, "[job], world denied", error = error.0);
            return Self::init_fail(job, owner, env, &req, permit_fail_reason(error));
        }
        let Some(gamed) = self.seam.gamedchmgr.acquire(req.wid) else {
            req_log!(error, job, owner, req, "[job], game-world not available");
            return Self::init_fail(
                job,
                owner,
                env,
                &req,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_WORLD_NOT_AVAILABLE,
            );
        };
        if config.tencent_uic_enable {
            if owner.external_account_key.is_empty() {
                return Self::init_fail(
                    job,
                    owner,
                    env,
                    &req,
                    Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_NOT_AVAILABLE,
                );
            }
            // LIFT: a key of less than 4 bytes gives 0 in the high bytes. The C++ reads past the key.
            let mut qqid = [0_u8; 4];
            for (d, s) in qqid.iter_mut().zip(&owner.external_account_key) {
                *d = *s;
            }
            if !self
                .seam
                .tencent_uic
                .check_name_filter(u32::from_le_bytes(qqid), req.name())
            {
                return Self::init_fail(
                    job,
                    owner,
                    env,
                    &req,
                    Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_FORBIDDEN_NAME,
                );
            }
        }
        let forbidden = &config.forbidden_characters_for_character_name;
        let check_name = RuleSet::check_name(
            &self.seam.localeset,
            req.name(),
            config.allowed_character_name_len_min,
            config.allowed_character_name_len_max,
            config.allowed_character_name_space_amount,
            config.enable_numeric_for_character_name,
            config.force_sentence_case_for_character_name,
            config.enable_multilingual_character_name,
            (!forbidden.is_empty()).then_some(forbidden.as_slice()),
            |word| {
                crate::banned_word::filter_banned_word(self.seam.banned_word_filter.as_deref(), word).code()
            },
        );
        if check_name != CheckNameResult::CHECKNAME_OK {
            req_log!(
                error,
                job,
                owner,
                req,
                "[job], check name fail",
                error = check_name.0
            );
            return Self::init_fail(job, owner, env, &req, check_name_fail_reason(check_name));
        }
        self.gamed = Some(gamed);
        let call = LobbyDbCall::CheckValidityOfCharacterName {
            name: req.name().to_vec(),
        };
        call_lobby_db(job, owner, env, Self::TASK_CHECK_NAME_DONE, call);
        self.pending = Some(Pending::CheckValidityOfCharacterName(req));
        true
    }

    /// PDB: `CreateCharacterJob::init` (LobbyDaemon 0x41b10). The part after
    /// `LobbyDB::CheckValidityOfCharacterName`.
    fn init_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(Pending::CheckValidityOfCharacterName(req)) = self.pending.take() else {
            // `work` checks the pending call, so this is not reachable.
            return false;
        };
        if let Err(dbrtn) = outcome {
            req_log!(
                error,
                job,
                owner,
                req,
                "[job], check db name validity fail",
                dbrtn = dbrtn
            );
            self.gamed = None;
            return Self::init_fail(job, owner, env, &req, db_name_fail_reason(dbrtn));
        }
        self.lgate = req.lgate;
        self.slotid = req.slotid;
        self.wid = req.wid;
        self.character_name = req.name().to_vec();
        self.jumping_character = req.jumping_character;
        req_log!(debug, job, owner, req, "[job], init ok");
        self.character_make_data = req.character_make_data;
        job.transit(Self::GET_SLOT);
        true
    }

    /// The `initfail` label of `CreateCharacterJob::init` (LobbyDaemon 0x41b10).
    fn init_fail(
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        req: &CreateCharacterReqParam,
        reason: Reason,
    ) -> bool {
        send_create_character_fail(req.lgate, env, owner.clikey, &req.slotid, reason);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CreateCharacterJob::reqGetSlot` (LobbyDaemon 0x43260).
    ///
    /// BUG(fixed): 0x43260: the C++ does not test `_gameServChannel` for null, so a daemon with no NP link
    /// crashes. Fix: with no NP link the send fails and the job takes the "unsent" path. Client sees: diff (a
    /// `SYSTEM_ERROR` fail; the C++ daemon stops).
    fn req_get_slot(&self, job: &LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        let tran = Some(NpLobbyJobTransaction::set(job, Self::TASK_EXPIRE_GET_SLOT));
        // ❓ 0x43260: the lift gives `_acb._id`, but `TryEnterGameWorldJob` gives `_acb._userid` to the NP slot
        // service. Only IDA can tell which member the call reads.
        if env
            .np
            .send_request_slot_get_slot(env.cx, tran, owner.acb.id, self.slotid)
        {
            return true;
        }
        job_log!(error, job, owner, "[job], req get slot fail; unsent");
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        // PARITY: the C++ returns false and does not transit. `LobbyJob::execute` then transits to FIN.
        false
    }

    /// PDB: `CreateCharacterJob::responseGetSlot` (LobbyDaemon 0x433f0).
    fn response_get_slot(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], cli-session finished");
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
        }
        let TaskParam::Np(msg) = param else {
            job_log!(error, job, owner, "[job], null param");
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        if !msg.is_success() {
            job_log!(
                error,
                job,
                owner,
                "[job], get slot fail",
                status_code = msg.status_code,
                reason = msg.reason_text(),
                error_code = msg.error_code
            );
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_INVALID_SLOT,
            );
        }
        // LIFT: a message with no `_StsMsgResponseSlotGetSlot` body reads as the zero struct (zero slot id, null
        // slot type).
        let zero;
        let res = if let NpMessageBody::SlotGetSlot(res) = &msg.body {
            res
        } else {
            zero = ResponseSlotGetSlot::default();
            &zero
        };
        if res.slot_id != self.slotid {
            job_log!(
                error,
                job,
                owner,
                "[job], slot-id mismatch",
                recv_slot_id = tracing::field::display(res.slot_id)
            );
            return self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        }
        // LIFT: the null check is new (not in the original).
        if res.slot_type.as_deref() != Some("char") {
            job_log!(
                error,
                job,
                owner,
                "[job], not character slot",
                slot_type = tracing::field::debug(&res.slot_type)
            );
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_INVALID_SLOT,
            );
        }
        job_log!(
            debug,
            job,
            owner,
            "[job], get slot ok",
            slot_id = tracing::field::display(res.slot_id)
        );
        if !res.system_slot
            && get_lobby_service_by_type(owner, res.service_id.cast_unsigned(), SLOT_LOBBY_SERVICE_TYPE)
                .is_some()
        {
            job_log!(
                error,
                job,
                owner,
                "[job], slot stuck by lobby-service",
                lobby_service_id = res.service_id
            );
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_INVALID_SLOT,
            );
        }
        job.transit(Self::CREATE_CHARACTER);
        true
    }

    /// PDB: `CreateCharacterJob::expireGetSlot` (LobbyDaemon 0x43a80).
    fn expire_get_slot(&self, job: &mut LobbyJob, owner: &CliSession, env: &mut Env<'_, '_>) -> bool {
        job_log!(error, job, owner, "[job], get slot expired");
        self.fail_fin(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
    }

    /// PDB: `CreateCharacterJob::tryCreateCharacter` (LobbyDaemon 0x43b90). The part up to
    /// `LobbyDB::TryCharacterCreation`.
    fn try_create_character(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        if get_character_in_slot(owner, &self.slotid).is_some() {
            job_log!(error, job, owner, "[job], slot already occupied");
            return self.fail_fin(
                job,
                owner,
                env,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_SLOT_ALREADY_OCCUPIED,
            );
        }
        if self.jumping_character && self.seam.config.uses_lobby_quota() {
            let quota = owner.jumping_character_creation_quota;
            if owner.reserved_creation_count + quota.creation_count >= quota.creation_quota {
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], restricted by quota",
                    creation_quota = quota.creation_quota,
                    creation_count = quota.creation_count,
                    reserved_creation_count = owner.reserved_creation_count
                );
                return self.fail_fin(
                    job,
                    owner,
                    env,
                    Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CREATION_QUOTA,
                );
            }
            owner.reserved_creation_count += 1;
            job_log!(
                debug,
                job,
                owner,
                "[job], reserved quota",
                creation_quota = quota.creation_quota,
                creation_count = quota.creation_count,
                new_reserved_creation_count = owner.reserved_creation_count
            );
        }
        let pc = construct_character();
        match pc.try_creation(&owner.acb, &self.slotid, self.wid, &self.character_name) {
            Ok(call) => {
                call_lobby_db(job, owner, env, Self::TASK_TRY_CREATION_DONE, call);
                self.pending = Some(Pending::TryCreation(Box::new(pc)));
                true
            }
            Err(err) => self.try_create_character_fail(job, owner, env, err),
        }
    }

    /// PDB: `CreateCharacterJob::tryCreateCharacter` (LobbyDaemon 0x43b90). The part after
    /// `LobbyDB::TryCharacterCreation`.
    ///
    /// LIFT: the C++ branch "add character fail" needs a null character. A Rust character cannot be null.
    fn try_create_character_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(Pending::TryCreation(mut pc)) = self.pending.take() else {
            // `work` checks the pending call, so this is not reachable.
            return false;
        };
        let err = pc.try_creation_done(&owner.acb, &self.slotid, self.wid, &self.character_name, outcome);
        if err != ErrCode::ERR_OK {
            return self.try_create_character_fail(job, owner, env, err);
        }
        self.pcid = pc.db.pcid;
        owner.characters.push(*pc);
        job_log!(
            debug,
            job,
            owner,
            "[job], try create character ok",
            pcid = self.pcid
        );
        let top_character_level = owner.characters.iter().map(|c| c.db.level).fold(0, i16::max);
        let name: Vec<u8> = self.character_name.iter().flat_map(|u| u.to_le_bytes()).collect();
        if let Some(gamed) = self.gamed
            && let Some(character_name) = WStr::from_bytes(&name)
        {
            // PARITY: the C++ does not read the result of the send.
            let _ = gamed.send_create_character_req(
                env.cx,
                job.id,
                self.pcid,
                owner.acb.id,
                &owner.external_account_key,
                owner.ipv4.cast_signed(),
                character_name,
                &self.character_make_data,
                self.jumping_character,
                top_character_level,
            );
        }
        true
    }

    /// The error path of `CreateCharacterJob::tryCreateCharacter` (LobbyDaemon 0x43b90).
    fn try_create_character_fail(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], new pc cannot be created",
            error = err.0
        );
        let reason = match err {
            ErrCode::ERR_NAME_IN_USE => Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NAME_IN_USE,
            ErrCode::ERR_LIMITED_NAME => Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_LIMITED_NAME,
            _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
        };
        self.send_fail(env, owner, reason);
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CreateCharacterJob::createCharacterOk` (LobbyDaemon 0x44270). The part up to
    /// `LobbyDB::FinishCharacterCreation`.
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn create_character_ok(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        param: TaskParam<'_>,
    ) -> bool {
        job_log!(debug, job, owner, "[job], create character ok recv");
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], cli-session finished");
            return self.fail_rollback(job, owner, env, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE);
        }
        let TaskParam::CreateCharacterOk(ok) = param else {
            job_log!(error, job, owner, "[job], invalid parameter");
            return self.fail_rollback(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        let config = &self.seam.config;
        let (jumping_character_state, use_quota) = if !self.jumping_character {
            (0, false)
        } else if !config.use_jumping_character_creation_quota {
            (2, false)
        } else if !config.use_jumping_character_creation_quota_in_world {
            (2, true)
        } else {
            (1, false)
        };
        let finish = find_character(owner, self.pcid).map(|pc| {
            pc.finish_creation(
                ok.job,
                ok.level,
                jumping_character_state,
                use_quota,
                &ok.showcase_data,
            )
        });
        match finish {
            None => {
                job_log!(error, job, owner, "[job], no such character", pcid = self.pcid);
                self.fail_rollback(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)
            }
            Some(Ok(call)) => {
                call_lobby_db(job, owner, env, Self::TASK_FINISH_CREATION_DONE, call);
                self.pending = Some(Pending::FinishCreation { ok, use_quota });
                true
            }
            Some(Err(err)) => self.finish_creation_fail(job, owner, env, err, &ok),
        }
    }

    /// PDB: `CreateCharacterJob::createCharacterOk` (LobbyDaemon 0x44270). The part after
    /// `LobbyDB::FinishCharacterCreation`.
    fn create_character_ok_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        let Some(Pending::FinishCreation { ok, use_quota }) = self.pending.take() else {
            // `work` checks the pending call, so this is not reachable.
            return false;
        };
        let Some(err) =
            find_character(owner, self.pcid).map(|pc| pc.finish_creation_done(use_quota, outcome))
        else {
            // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove it.
            // The job then takes the "no such character" path.
            job_log!(error, job, owner, "[job], no such character", pcid = self.pcid);
            return self.fail_rollback(job, owner, env, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        };
        if err != ErrCode::ERR_OK {
            return self.finish_creation_fail(job, owner, env, err, &ok);
        }
        if self.jumping_character && self.seam.config.uses_lobby_quota() {
            owner.reserved_creation_count -= 1;
            owner.jumping_character_creation_quota.creation_count += 1;
        }
        let quota = owner.jumping_character_creation_quota;
        let remain = quota.creation_quota - quota.creation_count;
        let Some(pc) = owner.characters.iter().find(|c| c.db.pcid == self.pcid) else {
            // `find_character` found the character above, so this is not reachable.
            return false;
        };
        job_log!(
            debug,
            job,
            owner,
            "[job], finish character creation ok",
            job_id = ok.job,
            level = ok.level,
            jumping_character = self.jumping_character,
            jumping_character_state = pc.db.jumping_character_state,
            remain_jumping_character_creation_quota = remain,
            showcase_size = ok.showcase_data.len()
        );
        if let (Some(lgate), Some(packet)) =
            (self.lgate, create_character_ok_packet(owner.clikey, pc, remain))
        {
            lgate.send(env.cx, &packet);
        }
        job.transit(Self::FIN);
        true
    }

    /// The error path of `Character::FinishCreation` in `CreateCharacterJob::createCharacterOk` (LobbyDaemon
    /// 0x44270).
    fn finish_creation_fail(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        err: ErrCode,
        ok: &CreateCharacterOkParam,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], finish character creation fail",
            error = err.0,
            level = ok.level,
            jumping_character = self.jumping_character,
            size = ok.showcase_data.len()
        );
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        remove_character(owner, self.pcid);
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CreateCharacterJob::createCharacterFail` (LobbyDaemon 0x44900). The part up to
    /// `LobbyDB::CancelCharacterCreation`.
    ///
    /// LIFT: the C++ calls `_gamed->TRecv(_tran)` to stop the transaction timer. The stand-in has no timer.
    fn create_character_fail(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        reason: i16,
    ) -> bool {
        job_log!(
            error,
            job,
            owner,
            "[job], create character fail recv",
            reason = reason
        );
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], cli-session finished");
        } else {
            match find_character(owner, self.pcid).map(|pc| pc.cancel_creation()) {
                None => {
                    job_log!(error, job, owner, "[job], no such character", pcid = self.pcid);
                    self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
                }
                Some(Ok(call)) => {
                    call_lobby_db(job, owner, env, Self::TASK_CANCEL_CREATION_DONE, call);
                    self.pending = Some(Pending::CancelCreation);
                    return true;
                }
                Some(Err(err)) => {
                    job_log!(
                        error,
                        job,
                        owner,
                        "[job], cancel creation fail",
                        error = err.0,
                        pcid = self.pcid
                    );
                    remove_character(owner, self.pcid);
                    self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
                }
            }
        }
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CreateCharacterJob::createCharacterFail` (LobbyDaemon 0x44900). The part after
    /// `LobbyDB::CancelCharacterCreation`.
    fn create_character_fail_done(
        &mut self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        outcome: DbOutcome,
    ) -> bool {
        self.pending = None;
        match find_character(owner, self.pcid).map(|pc| pc.cancel_creation_done(outcome)) {
            Some(ErrCode::ERR_OK) => {
                job_log!(debug, job, owner, "[job], cancel creation ok", pcid = self.pcid);
            }
            Some(err) => {
                job_log!(
                    error,
                    job,
                    owner,
                    "[job], cancel creation fail",
                    error = err.0,
                    pcid = self.pcid
                );
            }
            None => {
                // PARITY: the C++ step waits, so the character cannot go away. In Rust another event can remove
                // it. The client sees the same fail packet.
                job_log!(error, job, owner, "[job], no such character", pcid = self.pcid);
            }
        }
        remove_character(owner, self.pcid);
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }

    /// PDB: `CreateCharacterJob::createCharacterExpire` (LobbyDaemon 0x44d40).
    fn create_character_expire(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
    ) -> bool {
        job_log!(error, job, owner, "[job], create character expired");
        if owner.state == CliState::S6_0 {
            job_log!(error, job, owner, "[job], cli-session finished");
        } else if find_character(owner, self.pcid).is_none() {
            job_log!(error, job, owner, "[job], no such character", pcid = self.pcid);
        } else {
            remove_character(owner, self.pcid);
        }
        self.send_fail(env, owner, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR);
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: `RollbackReservedQuota` of the lift. The original repeats it inline in each fail path.
    fn rollback_reserved_quota(&self, owner: &mut CliSession) {
        if self.jumping_character && self.seam.config.uses_lobby_quota() {
            owner.reserved_creation_count -= 1;
        }
    }

    /// LIFT: `_lgate->SendCreateCharacterFail(_owner->_clikey, _slotid, reason)`. The C++ repeats it.
    fn send_fail(&self, env: &mut Env<'_, '_>, owner: &CliSession, reason: Reason) {
        send_create_character_fail(self.lgate, env, owner.clikey, &self.slotid, reason);
    }

    /// LIFT: a fail send and `transit(FIN)`. The C++ repeats it.
    fn fail_fin(
        &self,
        job: &mut LobbyJob,
        owner: &CliSession,
        env: &mut Env<'_, '_>,
        reason: Reason,
    ) -> bool {
        self.send_fail(env, owner, reason);
        job.transit(Self::FIN);
        true
    }

    /// LIFT: the `fail` label of `createCharacterOk`: a fail send, the quota rollback and `transit(FIN)`.
    fn fail_rollback(
        &self,
        job: &mut LobbyJob,
        owner: &mut CliSession,
        env: &mut Env<'_, '_>,
        reason: Reason,
    ) -> bool {
        self.send_fail(env, owner, reason);
        self.rollback_reserved_quota(owner);
        job.transit(Self::FIN);
        true
    }
}

/// LIFT: `ConstructCharacter` of the lift (0x43b90). The PDB constructor of `Character` is inline. All fields are
/// zero.
fn construct_character() -> Character {
    Character {
        db: CharacterDb {
            pcid: 0,
            slotid: Id128::ZERO,
            belonging_world: 0,
            job: 0,
            level: 0,
            name: Vec::new(),
            deletion_delay_time: 0,
            last_play_end_time: 0,
            jumping_character_state: 0,
            showcase: Vec::new(),
            state: CharacterState::IN_INVALID,
            block: false,
        },
        status: Status::default(),
    }
}

/// LIFT: the reason of the "world denied" branch of `CreateCharacterJob::init` (0x41b10).
const fn permit_fail_reason(error: LobbyError) -> Reason {
    match error {
        LobbyError::LOBERR_GAMEWORLD_NOT_USABLE => {
            Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NO_SUCH_WORLD
        }
        LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED => {
            Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_NOT_AVAILABLE
        }
        LobbyError::LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED => {
            Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_LIMITED_ON_NEW_ACCOUNT
        }
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the reason of the "check name fail" branch of `CreateCharacterJob::init` (0x41b10).
const fn check_name_fail_reason(result: CheckNameResult) -> Reason {
    if result.0 == CheckNameResult::CHECKNAME_INVALID_PARAMTER.0 {
        Reason::LOBBYLOBBYGATE_INVALID_PARAMETER
    } else if result.0 > CheckNameResult::CHECKNAME_INVALID_PARAMTER.0
        && result.0 <= CheckNameResult::CHECKNAME_MULTILINGUAL.0
    {
        Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NOT_ALLOWED_NAME
    } else if result.0 == CheckNameResult::CHECKNAME_FORBIDDEN.0 {
        Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_FORBIDDEN_NAME
    } else {
        Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
    }
}

/// LIFT: the reason of the "check db name validity fail" branch of `CreateCharacterJob::init` (0x41b10).
const fn db_name_fail_reason(dbrtn: i32) -> Reason {
    match dbrtn {
        1 => Reason::LOBBYLOBBYGATE_INVALID_PARAMETER,
        2 => Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NAME_IN_USE,
        3 => Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_LIMITED_NAME,
        _ => Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
    }
}

/// LIFT: the body of `LobbyGateChannel::SendCreateCharacterFail` (card ld-session).
fn send_create_character_fail(
    lgate: Option<LobbyGateChannel>,
    env: &mut Env<'_, '_>,
    clikey: u64,
    slotid: &Id128,
    reason: Reason,
) {
    if let Some(lgate) = lgate {
        lgate.send(
            env.cx,
            &LobbyLobbyGateCreateCharacterFail {
                cli_key: clikey,
                slot: slotid.0,
                reason,
            },
        );
    }
}

/// LIFT: the packet of `LobbyGateChannel::SendCreateCharacterOk` (card ld-session). The C++ passes the remaining
/// quota as `deleteRemainTime`. `None` if the name has an odd byte count: the C++ compose fails and sends nothing.
fn create_character_ok_packet(
    clikey: u64,
    pc: &Character,
    remain: i32,
) -> Option<LobbyLobbyGateCreateCharacterOk<'_>> {
    Some(LobbyLobbyGateCreateCharacterOk {
        cli_key: clikey,
        pc_id: pc.db.pcid,
        slot: pc.db.slotid.0,
        wid: pc.db.belonging_world,
        character_name: WStr::from_bytes(&pc.db.name)?,
        showcase_data: &pc.db.showcase,
        last_play_end_date: pc.db.last_play_end_time,
        state: 1,
        jumping_character_state: pc.db.jumping_character_state.cast_unsigned(),
        unknown_0: 0,
        delete_remain_time: remain,
    })
}

#[cfg(test)]
mod tests {
    use bloodlib::string_util::Id128;
    use contract::WStr;
    use proto::lobby_lobby_gate::{
        LobbyLobbyGateCreateCharacterFail, LobbyLobbyGateCreateCharacterOk,
        LobbyLobbyGateFailReason as Reason,
    };

    use super::*;
    use crate::character::tests::character;
    use crate::character_seam::testing::{
        assert_gamed_sent, db, deny_world, exec, np_daemon, np_request, owner, seam, start,
    };
    use crate::character_seam::{GameWorldRegistry, GamedChannelManager};
    use crate::cli_session::ContentBan;
    use crate::lobby_db_call::DbOut;
    use crate::lobby_job::CliSessionJobKind;
    use crate::np_service_channel::{self as np, NpMessage, NpRequestBody};
    use crate::tests::{H, Rec, at_gate, config, daemon, gate, lgate, seed, send};
    use crate::tests_np::{receive, response};
    use contract::Command as _;

    const WID: i16 = 1101;
    const PCID: u64 = 0x300;
    fn slot() -> Id128 {
        Id128::from_halves(0x900, 0x51)
    }

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn req() -> CreateCharacterReqParam {
        CreateCharacterReqParam {
            lgate: Some(lgate()),
            slotid: slot(),
            wid: WID,
            character_name: w("Hong\0\0"),
            character_make_data: vec![1; 16],
            jumping_character: false,
        }
    }

    fn kind(seam: CharacterSeam) -> CliSessionJobKind {
        CliSessionJobKind::CreateCharacter(Box::new(CreateCharacterJob::new(seam)))
    }

    fn fail(clikey: u64, reason: Reason) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateCreateCharacterFail {
                cli_key: clikey,
                slot: slot().0,
                reason,
            },
        )
    }

    /// The NP answer to the slot request.
    fn slot_res() -> NpMessage {
        NpMessage {
            reason: Some("Success".to_owned()),
            body: NpMessageBody::SlotGetSlot(ResponseSlotGetSlot {
                slot_id: slot(),
                slot_type: Some("char".to_owned()),
                system_slot: false,
                service_id: 77,
            }),
            ..response(np::COMMON_SLOT_GET_SLOT)
        }
    }

    /// The slot body of `m`.
    fn body(m: &mut NpMessage) -> &mut ResponseSlotGetSlot {
        match &mut m.body {
            NpMessageBody::SlotGetSlot(res) => res,
            _ => unreachable!("a slot answer"),
        }
    }

    fn ok_param() -> CreateCharacterOkParam {
        CreateCharacterOkParam {
            job: 3,
            level: 1,
            showcase_data: vec![7; 8],
        }
    }

    fn waits(h: &H, jobid: u64) -> Option<i32> {
        h.service.job_mgr.find(jobid).map(|j| j.base.state)
    }

    fn quota_seam() -> CharacterSeam {
        let mut s = seam();
        s.config.use_jumping_character_creation_quota = true;
        s
    }

    /// A daemon with a connected NP link, a lobby session and a job that `init` started. Gives the actions of the
    /// start.
    fn begin(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64, Vec<Rec>) {
        begin_on(np_daemon(true), s, r)
    }

    /// A lobby session on `h` and a job that `init` started. Gives the actions of the start.
    fn begin_on(mut h: H, s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64, Vec<Rec>) {
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(s),
            CreateCharacterJob::TASK_INIT,
            TaskParam::CreateCharacterReq(Box::new(r)),
        );
        (h, clikey, jobid, rec)
    }

    /// A job that waits for the result of `CheckValidityOfCharacterName`.
    fn at_check_name(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        at_check_name_on(np_daemon(true), s, r)
    }

    /// A job on `h` that waits for the result of `CheckValidityOfCharacterName`.
    fn at_check_name_on(h: H, s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        let (h, clikey, jobid, rec) = begin_on(h, s, r);
        let call = LobbyDbCall::CheckValidityOfCharacterName { name: w("Hong") };
        assert_eq!(
            rec,
            vec![db(clikey, jobid, CreateCharacterJob::TASK_CHECK_NAME_DONE, call)]
        );
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::INIT));
        (h, clikey, jobid)
    }

    /// A job that waits for the NP slot (state `GET_SLOT`). Gives the transaction id of the request.
    fn at_get_slot_txn(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64, u32) {
        let (mut h, clikey, jobid) = at_check_name(s, r);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CHECK_NAME_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        let (request, tran) = np_request(&h, &rec, np::COMMON_SLOT_GET_SLOT);
        assert_eq!(
            request.3,
            Some(NpRequestBody::SlotGetSlot {
                user_id: owner(&mut h, clikey).acb.id,
                slot_id: slot(),
            })
        );
        assert_eq!(
            tran,
            Some(NpLobbyJobTransaction {
                jobid,
                state: CreateCharacterJob::GET_SLOT,
                task: CreateCharacterJob::TASK_EXPIRE_GET_SLOT,
            })
        );
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::GET_SLOT));
        (h, clikey, jobid, request.1)
    }

    /// A job that waits for the NP slot (state `GET_SLOT`).
    fn at_get_slot(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        let (h, clikey, jobid, _) = at_get_slot_txn(s, r);
        (h, clikey, jobid)
    }

    /// A job that waits for the result of `TryCharacterCreation`.
    fn at_try_creation(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_get_slot(s, r);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
            TaskParam::Np(&slot_res()),
        );
        let call = LobbyDbCall::TryCharacterCreation {
            game_account_id: owner(&mut h, clikey).acb.id,
            slotid: slot(),
            wid: WID,
            name: w("Hong"),
            right: 1,
        };
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CreateCharacterJob::TASK_TRY_CREATION_DONE,
                call
            )]
        );
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::CREATE_CHARACTER));
        (h, clikey, jobid)
    }

    /// A job that waits for the game world (the character is in `IN_TRY_CREATE`).
    fn at_gamed(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_try_creation(s, r);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_TRY_CREATION_DONE,
            TaskParam::Db(Ok(DbOut::Id(PCID))),
        );
        assert_gamed_sent(&rec, proto::lobby_game::LobbyGameCreateCharacterReq::CMD);
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::CREATE_CHARACTER));
        let pc = find_character(owner(&mut h, clikey), PCID)
            .map(|c| (c.db.state, c.db.slotid, c.db.belonging_world));
        assert_eq!(pc, Some((CharacterState::IN_TRY_CREATE, slot(), WID)));
        (h, clikey, jobid)
    }

    fn finish_call(jumping_character_state: i8, use_quota: bool) -> LobbyDbCall {
        LobbyDbCall::FinishCharacterCreation {
            pcid: PCID,
            job: 3,
            level: 1,
            jumping_character_state,
            consumption_jumping_character_creation_quota: use_quota,
            showcase: vec![7; 8],
        }
    }

    /// A job that waits for the result of `FinishCharacterCreation`.
    fn at_finish(s: CharacterSeam, r: CreateCharacterReqParam) -> (H, u64, u64) {
        let (mut h, clikey, jobid) = at_gamed(s, r);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_OK,
            TaskParam::CreateCharacterOk(Box::new(ok_param())),
        );
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CreateCharacterJob::TASK_FINISH_CREATION_DONE,
                finish_call(0, false)
            )]
        );
        (h, clikey, jobid)
    }

    fn reserved(h: &mut H, clikey: u64) -> (i32, i32) {
        let o = owner(h, clikey);
        (
            o.reserved_creation_count,
            o.jumping_character_creation_quota.creation_count,
        )
    }

    // init

    #[test]
    fn init_session_not_in_lobby_ends_with_no_send() {
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S3_1, at_gate());
        let (jobid, rec) = start(
            &mut h,
            clikey,
            kind(seam()),
            CreateCharacterJob::TASK_INIT,
            TaskParam::CreateCharacterReq(Box::new(req())),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn init_invalid_task_parameter_ends_with_no_send() {
        for (task, param) in [
            (CreateCharacterJob::TASK_INIT, TaskParam::None),
            (
                CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
                TaskParam::CreateCharacterReq(Box::new(req())),
            ),
        ] {
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            let (jobid, rec) = start(&mut h, clikey, kind(seam()), task, param);
            assert_eq!(rec, vec![]);
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_invalid_parameter_sends_invalid_parameter() {
        let cases: [fn(&mut CreateCharacterReqParam); 7] = [
            |r| r.character_make_data = vec![1; CHARACTER_MAKE_DATA_SIZE + 1],
            |r| r.character_name = vec![u16::from(b'A'); CHARACTER_NAME_SIZE],
            |r| r.slotid = Id128::ZERO,
            |r| r.wid = 0,
            |r| r.character_name = vec![0; 4],
            |r| r.character_make_data = Vec::new(),
            |r| r.lgate = None,
        ];
        for (i, edit) in cases.into_iter().enumerate() {
            let mut r = req();
            edit(&mut r);
            let slotid = r.slotid;
            let (h, clikey, jobid, rec) = begin(seam(), r);
            let want = match i {
                // A zero slot goes into the packet.
                2 => vec![send(
                    gate(),
                    &LobbyLobbyGateCreateCharacterFail {
                        cli_key: clikey,
                        slot: slotid.0,
                        reason: Reason::LOBBYLOBBYGATE_INVALID_PARAMETER,
                    },
                )],
                // No gate, so no send.
                6 => vec![],
                _ => vec![fail(clikey, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER)],
            };
            assert_eq!(rec, want, "case {i}");
            assert_eq!(waits(&h, jobid), None, "case {i}");
        }
    }

    #[test]
    fn init_jumping_character_disabled_sends_system_error() {
        let mut s = seam();
        s.config.enable_jumping_character_creation = false;
        let mut r = req();
        r.jumping_character = true;
        let (_, clikey, _, rec) = begin(s, r);
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
    }

    #[test]
    fn init_content_ban_sends_restricted_by_content_ban() {
        let mut s = seam();
        s.config.enable_content_ban = true;
        let mut h = daemon(&config());
        let clikey = seed(&mut h, CliState::S2_0, at_gate());
        let now = h.start_wall.0;
        // (bans, jumping, ban id, want ban)
        let cases = [
            (vec![(5, 0, i64::MAX)], true, 5, true),
            (vec![(5, 0, i64::MAX)], false, 5, false),
            (vec![(5, 0, i64::MAX)], true, 0, false),
            (vec![(6, 0, i64::MAX)], true, 5, false),
            (vec![(5, now + 10, i64::MAX)], true, 5, false),
            (vec![(5, 0, now - 10)], true, 5, false),
            // PARITY: the first ban with the id decides.
            (vec![(5, 0, now - 10), (5, 0, i64::MAX)], true, 5, false),
        ];
        for (i, (bans, jumping, ban_id, want_ban)) in cases.into_iter().enumerate() {
            owner(&mut h, clikey).bans = bans
                .iter()
                .map(|&(id, from, to)| ContentBan { id, from, to })
                .collect();
            let mut s = s.clone();
            s.config.content_ban_id_for_jumping_character = ban_id;
            let mut r = req();
            r.jumping_character = jumping;
            let (jobid, rec) = start(
                &mut h,
                clikey,
                kind(s),
                CreateCharacterJob::TASK_INIT,
                TaskParam::CreateCharacterReq(Box::new(r)),
            );
            if want_ban {
                let reason =
                    Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CONTENT_BAN;
                assert_eq!(rec, vec![fail(clikey, reason)], "case {i}");
                assert_eq!(waits(&h, jobid), None, "case {i}");
            } else {
                assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::INIT), "case {i}");
            }
        }
    }

    #[test]
    fn init_quota_sends_restricted_by_quota() {
        let reason =
            Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CREATION_QUOTA;
        // (use quota, in world, reserved, want fail). The seed has quota 5 and count 2.
        for (i, (use_quota, in_world, reserved_count, want_fail)) in [
            (true, false, 3, true),
            (true, false, 2, false),
            (true, true, 3, false),
            (false, false, 3, false),
        ]
        .into_iter()
        .enumerate()
        {
            let mut s = seam();
            s.config.use_jumping_character_creation_quota = use_quota;
            s.config.use_jumping_character_creation_quota_in_world = in_world;
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            owner(&mut h, clikey).reserved_creation_count = reserved_count;
            let mut r = req();
            r.jumping_character = true;
            let (jobid, rec) = start(
                &mut h,
                clikey,
                kind(s),
                CreateCharacterJob::TASK_INIT,
                TaskParam::CreateCharacterReq(Box::new(r)),
            );
            if want_fail {
                assert_eq!(rec, vec![fail(clikey, reason)], "case {i}");
            } else {
                assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::INIT), "case {i}");
            }
        }
    }

    #[test]
    fn init_unknown_world_sends_no_such_world() {
        let mut s = seam();
        s.game_world_registry = GameWorldRegistry::new();
        let (_, clikey, _, rec) = begin(s, req());
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NO_SUCH_WORLD
            )]
        );
    }

    #[test]
    fn init_world_denied_maps_each_error() {
        for (error, reason) in [
            (
                LobbyError::LOBERR_GAMEWORLD_NOT_USABLE,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NO_SUCH_WORLD,
            ),
            (
                LobbyError::LOBERR_GAMEWORLD_CHARACTER_MANAGEMENT_NOT_ALLOWED,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_NOT_AVAILABLE,
            ),
            (
                LobbyError::LOBERR_GAMEWORLD_NEW_ACCOUNT_CHARACTER_CREATION_NOT_ALLOWED,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_LIMITED_ON_NEW_ACCOUNT,
            ),
        ] {
            assert_eq!(permit_fail_reason(error), reason);
            let mut s = seam();
            deny_world(&mut s, error);
            let mut h = np_daemon(true);
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            // The new-account limit applies only to an owner with no character in the world.
            owner(&mut h, clikey).characters.clear();
            let (_, rec) = start(
                &mut h,
                clikey,
                kind(s),
                CreateCharacterJob::TASK_INIT,
                TaskParam::CreateCharacterReq(Box::new(req())),
            );
            assert_eq!(rec, vec![fail(clikey, reason)], "error {}", error.0);
        }
        // `GameWorld::PermitCharacterManagement` gives no other error.
        assert_eq!(
            permit_fail_reason(LobbyError(1)),
            Reason::LOBBYLOBBYGATE_SYSTEM_ERROR
        );
    }

    #[test]
    fn init_no_gamed_sends_world_not_available() {
        let mut s = seam();
        s.gamedchmgr = GamedChannelManager::new();
        let (_, clikey, _, rec) = begin(s, req());
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_WORLD_NOT_AVAILABLE
            )]
        );
    }

    #[test]
    fn init_tencent_uic_checks_key_and_name() {
        // (key, name ok, want reason)
        let cases = [
            (
                vec![],
                true,
                Some(Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_CREATION_NOT_AVAILABLE),
            ),
            (
                vec![1, 2],
                false,
                Some(Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_FORBIDDEN_NAME),
            ),
            (vec![1, 2, 3, 4, 5], true, None),
        ];
        for (i, (key, name_ok, want)) in cases.into_iter().enumerate() {
            let mut s = seam();
            s.config.tencent_uic_enable = true;
            s.tencent_uic.name_ok = name_ok;
            let mut h = daemon(&config());
            let clikey = seed(&mut h, CliState::S2_0, at_gate());
            owner(&mut h, clikey).external_account_key = key;
            let (jobid, rec) = start(
                &mut h,
                clikey,
                kind(s),
                CreateCharacterJob::TASK_INIT,
                TaskParam::CreateCharacterReq(Box::new(req())),
            );
            match want {
                Some(reason) => assert_eq!(rec, vec![fail(clikey, reason)], "case {i}"),
                None => assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::INIT), "case {i}"),
            }
        }
    }

    #[test]
    fn init_check_name_fail_sends_mapped_reason() {
        let mut too_long = req();
        too_long.character_name = w("ABCDEFGHIJKLM");
        let mut bad_word = seam();
        bad_word.banned_word_filter = Some(crate::banned_word::test_filter(Some("Hong")));
        let mut no_filter = seam();
        no_filter.banned_word_filter = None;
        let mut forbidden_char = seam();
        forbidden_char.config.forbidden_characters_for_character_name = w("\u{AC00}");
        let mut hangul = req();
        hangul.character_name = w("Ho\u{AC00}");
        for (i, (s, r, reason)) in [
            (
                seam(),
                too_long,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NOT_ALLOWED_NAME,
            ),
            (
                bad_word,
                req(),
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_FORBIDDEN_NAME,
            ),
            (no_filter, req(), Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (
                forbidden_char,
                hangul,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NOT_ALLOWED_NAME,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (_, clikey, _, rec) = begin(s, r);
            assert_eq!(rec, vec![fail(clikey, reason)], "case {i}");
        }
    }

    #[test]
    fn check_name_fail_reason_maps_each_result() {
        for (result, reason) in [
            (
                CheckNameResult::CHECKNAME_UNKNOWN,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            ),
            (
                CheckNameResult::CHECKNAME_SYSTEM_ERROR,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            ),
            (
                CheckNameResult::CHECKNAME_INVALID_PARAMTER,
                Reason::LOBBYLOBBYGATE_INVALID_PARAMETER,
            ),
            (
                CheckNameResult::CHECKNAME_FORBIDDEN,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_FORBIDDEN_NAME,
            ),
            (
                CheckNameResult::CHECKNAME_SIDE_SPECIAL_CHAR,
                Reason::LOBBYLOBBYGATE_SYSTEM_ERROR,
            ),
        ] {
            assert_eq!(check_name_fail_reason(result), reason, "result {}", result.0);
        }
        for v in CheckNameResult::CHECKNAME_TOO_SHORT.0..=CheckNameResult::CHECKNAME_MULTILINGUAL.0 {
            assert_eq!(
                check_name_fail_reason(CheckNameResult(v)),
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NOT_ALLOWED_NAME,
                "result {v}"
            );
        }
    }

    #[test]
    fn init_db_name_validity_fail_maps_each_dbrtn() {
        for (dbrtn, reason) in [
            (0, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (1, Reason::LOBBYLOBBYGATE_INVALID_PARAMETER),
            (2, Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NAME_IN_USE),
            (3, Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_LIMITED_NAME),
            (4, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ] {
            assert_eq!(db_name_fail_reason(dbrtn), reason);
            let (mut h, clikey, jobid) = at_check_name(seam(), req());
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_CHECK_NAME_DONE,
                TaskParam::Db(Err(dbrtn)),
            );
            assert_eq!(rec, vec![fail(clikey, reason)], "dbrtn {dbrtn}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn init_ok_requests_the_slot() {
        let (h, _, jobid) = at_get_slot(seam(), req());
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::GET_SLOT));
    }

    // reqGetSlot and the NP answer

    #[test]
    fn req_get_slot_unsent_sends_system_error() {
        // No NP link, then an NP link with no session (the send fails).
        for h in [daemon(&config()), np_daemon(false)] {
            let (mut h, clikey, jobid) = at_check_name_on(h, seam(), req());
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_CHECK_NAME_DONE,
                TaskParam::Db(Ok(DbOut::None)),
            );
            assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn response_get_slot_session_finished_sends_invalid_session_state() {
        let (mut h, clikey, jobid) = at_get_slot(seam(), req());
        owner(&mut h, clikey).state = CliState::S6_0;
        let msg = slot_res();
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
            TaskParam::Np(&msg),
        );
        assert_eq!(
            rec,
            vec![fail(clikey, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn response_get_slot_null_param_sends_system_error() {
        let (mut h, clikey, jobid) = at_get_slot(seam(), req());
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
            TaskParam::None,
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    /// An edit of the NP answer.
    type SlotEdit = fn(&mut NpMessage);

    #[test]
    fn response_get_slot_checks_each_field() {
        let invalid_slot = Some(Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_INVALID_SLOT);
        let cases: [(SlotEdit, Option<Reason>); 11] = [
            (|r| r.status_code = 500, invalid_slot),
            (|r| r.status_code = 400, None),
            (
                |r| {
                    r.status_code = 400;
                    r.reason = Some("SUCCESS".to_owned());
                },
                None,
            ),
            (
                |r| {
                    r.status_code = 400;
                    r.reason = Some("Fail".to_owned());
                },
                invalid_slot,
            ),
            (
                |r| {
                    r.status_code = 400;
                    r.reason = None;
                },
                invalid_slot,
            ),
            (
                |r| body(r).slot_id = Id128::from_halves(1, 2),
                Some(Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            ),
            // A message with no slot body reads as the zero struct: the slot id does not agree.
            (
                |r| r.body = NpMessageBody::None,
                Some(Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            ),
            (|r| body(r).slot_type = Some("acct".to_owned()), invalid_slot),
            (|r| body(r).slot_type = None, invalid_slot),
            (|r| body(r).service_id = 9, invalid_slot),
            (
                |r| {
                    body(r).service_id = 9;
                    body(r).system_slot = true;
                },
                None,
            ),
        ];
        for (i, (edit, want)) in cases.into_iter().enumerate() {
            let (mut h, clikey, jobid) = at_get_slot(seam(), req());
            // The service entry 9 has the type 1: it holds the slot.
            owner(&mut h, clikey).service_entries = vec![crate::lobby_service::tests::entry(9, 1)];
            let mut res = slot_res();
            edit(&mut res);
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
                TaskParam::Np(&res),
            );
            match want {
                Some(reason) => {
                    assert_eq!(rec, vec![fail(clikey, reason)], "case {i}");
                    assert_eq!(waits(&h, jobid), None, "case {i}");
                }
                None => assert_eq!(
                    waits(&h, jobid),
                    Some(CreateCharacterJob::CREATE_CHARACTER),
                    "case {i}"
                ),
            }
        }
    }

    #[test]
    fn expire_get_slot_sends_system_error() {
        let (mut h, clikey, jobid) = at_get_slot(seam(), req());
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_EXPIRE_GET_SLOT,
            TaskParam::None,
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn np_answer_through_handler_goes_on_to_try_creation() {
        let (mut h, clikey, jobid, txn) = at_get_slot_txn(seam(), req());
        // Task 37: `handle_common_slot_get_slot`.
        let rec = receive(
            &mut h,
            NpMessage {
                txn_id: txn,
                ..slot_res()
            },
        );
        let call = LobbyDbCall::TryCharacterCreation {
            game_account_id: owner(&mut h, clikey).acb.id,
            slotid: slot(),
            wid: WID,
            name: w("Hong"),
            right: 1,
        };
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CreateCharacterJob::TASK_TRY_CREATION_DONE,
                call
            )]
        );
        assert_eq!(waits(&h, jobid), Some(CreateCharacterJob::CREATE_CHARACTER));
    }

    // tryCreateCharacter

    fn slot_res_rec(h: &mut H, jobid: u64) -> Vec<Rec> {
        exec(
            h,
            jobid,
            CreateCharacterJob::TASK_RESPONSE_GET_SLOT,
            TaskParam::Np(&slot_res()),
        )
    }

    #[test]
    fn try_create_slot_occupied_sends_slot_already_occupied() {
        let (mut h, clikey, jobid) = at_get_slot(seam(), req());
        let mut pc = character(0x400, CharacterState::IN_NORMAL);
        pc.db.slotid = slot();
        owner(&mut h, clikey).characters.push(pc);
        let rec = slot_res_rec(&mut h, jobid);
        assert_eq!(
            rec,
            vec![fail(
                clikey,
                Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_SLOT_ALREADY_OCCUPIED
            )]
        );
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn try_create_quota_sends_restricted_by_quota() {
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, jobid) = at_get_slot(quota_seam(), r);
        owner(&mut h, clikey).reserved_creation_count = 3;
        let rec = slot_res_rec(&mut h, jobid);
        let reason =
            Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_RESTRICTED_JUMPING_CHARACTER_BY_CREATION_QUOTA;
        assert_eq!(rec, vec![fail(clikey, reason)]);
        // No reservation, so no rollback.
        assert_eq!(reserved(&mut h, clikey), (3, 2));
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn try_create_reserves_quota() {
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, _) = at_try_creation(quota_seam(), r);
        assert_eq!(reserved(&mut h, clikey), (1, 2));
    }

    #[test]
    fn try_create_db_fail_maps_each_error_and_rolls_back() {
        for (dbrtn, reason) in [
            (0, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (1, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
            (2, Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_NAME_IN_USE),
            (3, Reason::LOBBYLOBBYGATE_CREATECHARACTERFAILREASON_LIMITED_NAME),
            (9, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR),
        ] {
            let mut r = req();
            r.jumping_character = true;
            let (mut h, clikey, jobid) = at_try_creation(quota_seam(), r);
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_TRY_CREATION_DONE,
                TaskParam::Db(Err(dbrtn)),
            );
            assert_eq!(rec, vec![fail(clikey, reason)], "dbrtn {dbrtn}");
            assert_eq!(reserved(&mut h, clikey), (0, 2), "dbrtn {dbrtn}");
            assert_eq!(owner(&mut h, clikey).characters.len(), 2, "dbrtn {dbrtn}");
            assert_eq!(waits(&h, jobid), None);
        }
    }

    #[test]
    fn try_create_ok_adds_the_character_and_waits() {
        let (mut h, clikey, _) = at_gamed(seam(), req());
        assert_eq!(owner(&mut h, clikey).characters.len(), 3);
    }

    #[test]
    fn try_create_db_task_before_the_call_does_nothing() {
        // A result with no pending call ends the job (LobbyJob::execute).
        let (mut h, _, jobid) = at_gamed(seam(), req());
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_TRY_CREATION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(waits(&h, jobid), None);
    }

    // createCharacterOk

    #[test]
    fn create_character_ok_session_finished_sends_invalid_session_state() {
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
        owner(&mut h, clikey).state = CliState::S6_0;
        let param = TaskParam::CreateCharacterOk(Box::new(ok_param()));
        let rec = exec(&mut h, jobid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, param);
        assert_eq!(
            rec,
            vec![fail(clikey, Reason::LOBBYLOBBYGATE_INVALID_SESSION_STATE)]
        );
        assert_eq!(reserved(&mut h, clikey), (0, 2));
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_invalid_parameter_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(seam(), req());
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_OK,
            TaskParam::None,
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_no_such_character_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(seam(), req());
        remove_character(owner(&mut h, clikey), PCID);
        let param = TaskParam::CreateCharacterOk(Box::new(ok_param()));
        let rec = exec(&mut h, jobid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, param);
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_finish_fail_removes_the_character() {
        let (mut h, clikey, jobid) = at_gamed(seam(), req());
        let mut ok = ok_param();
        ok.level = 0;
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_OK,
            TaskParam::CreateCharacterOk(Box::new(ok)),
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert!(find_character(owner(&mut h, clikey), PCID).is_none());
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_sets_jumping_state_and_quota_use() {
        // (jumping, use quota, in world, state, use quota of the call)
        for (jumping, use_quota, in_world, state, consume) in [
            (false, true, false, 0, false),
            (true, false, false, 2, false),
            (true, true, true, 1, false),
            (true, true, false, 2, true),
        ] {
            let mut s = seam();
            s.config.use_jumping_character_creation_quota = use_quota;
            s.config.use_jumping_character_creation_quota_in_world = in_world;
            let mut r = req();
            r.jumping_character = jumping;
            let (mut h, clikey, jobid) = at_gamed(s, r);
            let param = TaskParam::CreateCharacterOk(Box::new(ok_param()));
            let rec = exec(&mut h, jobid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, param);
            let want = db(
                clikey,
                jobid,
                CreateCharacterJob::TASK_FINISH_CREATION_DONE,
                finish_call(state, consume),
            );
            assert_eq!(
                rec,
                vec![want],
                "jumping {jumping} quota {use_quota} in world {in_world}"
            );
        }
    }

    #[test]
    fn create_character_ok_db_fail_removes_the_character_and_rolls_back() {
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
        let param = TaskParam::CreateCharacterOk(Box::new(ok_param()));
        let rec = exec(&mut h, jobid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, param);
        assert_eq!(
            rec,
            vec![db(
                clikey,
                jobid,
                CreateCharacterJob::TASK_FINISH_CREATION_DONE,
                finish_call(2, true)
            )]
        );
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_FINISH_CREATION_DONE,
            TaskParam::Db(Err(1)),
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert!(find_character(owner(&mut h, clikey), PCID).is_none());
        assert_eq!(reserved(&mut h, clikey), (0, 2));
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_db_done_with_no_character_sends_system_error() {
        let (mut h, clikey, jobid) = at_finish(seam(), req());
        remove_character(owner(&mut h, clikey), PCID);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_FINISH_CREATION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    fn ok_packet(clikey: u64, name: &[u8], jumping_character_state: u8, remain: i32) -> Rec {
        send(
            gate(),
            &LobbyLobbyGateCreateCharacterOk {
                cli_key: clikey,
                pc_id: PCID,
                slot: slot().0,
                wid: WID,
                character_name: WStr::from_bytes(name).unwrap_or_else(|| unreachable!("even bytes")),
                showcase_data: &[7; 8],
                last_play_end_date: 0,
                state: 1,
                jumping_character_state,
                unknown_0: 0,
                delete_remain_time: remain,
            },
        )
    }

    #[test]
    fn create_character_ok_sends_ok() {
        let name = CharacterDb::name_units(w("Hong"));
        let (mut h, clikey, jobid) = at_finish(seam(), req());
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_FINISH_CREATION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![ok_packet(clikey, &name, 0, 3)]);
        let pc = find_character(owner(&mut h, clikey), PCID).map(|c| (c.db.state, c.db.job, c.db.level));
        assert_eq!(pc, Some((CharacterState::IN_NORMAL, 3, 1)));
        assert_eq!(reserved(&mut h, clikey), (0, 2));
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_ok_uses_the_lobby_quota() {
        let name = CharacterDb::name_units(w("Hong"));
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
        let param = TaskParam::CreateCharacterOk(Box::new(ok_param()));
        exec(&mut h, jobid, CreateCharacterJob::TASK_CREATE_CHARACTER_OK, param);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_FINISH_CREATION_DONE,
            TaskParam::Db(Ok(DbOut::None)),
        );
        assert_eq!(rec, vec![ok_packet(clikey, &name, 2, 2)]);
        assert_eq!(reserved(&mut h, clikey), (0, 3));
    }

    #[test]
    fn create_character_ok_packet_needs_even_name_bytes() {
        let mut pc = character(PCID, CharacterState::IN_NORMAL);
        assert!(create_character_ok_packet(1, &pc, 0).is_some());
        pc.db.name = vec![b'J', 0, b'i'];
        assert!(create_character_ok_packet(1, &pc, 0).is_none());
    }

    // createCharacterFail

    #[test]
    fn create_character_fail_session_finished_sends_nothing() {
        let mut r = req();
        r.jumping_character = true;
        let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
        owner(&mut h, clikey).state = CliState::S6_0;
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_FAIL,
            TaskParam::Short(4),
        );
        assert_eq!(rec, vec![]);
        assert_eq!(reserved(&mut h, clikey), (0, 2));
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_fail_no_such_character_sends_system_error() {
        let (mut h, clikey, jobid) = at_gamed(seam(), req());
        remove_character(owner(&mut h, clikey), PCID);
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_FAIL,
            TaskParam::Short(4),
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_fail_cancel_fail_removes_the_character() {
        let (mut h, clikey, jobid) = at_gamed(seam(), req());
        if let Some(pc) = find_character(owner(&mut h, clikey), PCID) {
            pc.db.state = CharacterState::IN_NORMAL;
        }
        let rec = exec(
            &mut h,
            jobid,
            CreateCharacterJob::TASK_CREATE_CHARACTER_FAIL,
            TaskParam::Short(4),
        );
        assert_eq!(rec, vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)]);
        assert!(find_character(owner(&mut h, clikey), PCID).is_none());
        assert_eq!(waits(&h, jobid), None);
    }

    #[test]
    fn create_character_fail_cancels_the_creation() {
        // (db outcome, remove the character before the result)
        for (i, (outcome, gone)) in [(Ok(DbOut::None), false), (Err(1), false), (Ok(DbOut::None), true)]
            .into_iter()
            .enumerate()
        {
            let mut r = req();
            r.jumping_character = true;
            let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_CREATE_CHARACTER_FAIL,
                TaskParam::Short(4),
            );
            let call = LobbyDbCall::CancelCharacterCreation { pcid: PCID };
            assert_eq!(
                rec,
                vec![db(
                    clikey,
                    jobid,
                    CreateCharacterJob::TASK_CANCEL_CREATION_DONE,
                    call
                )],
                "case {i}"
            );
            if gone {
                remove_character(owner(&mut h, clikey), PCID);
            }
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_CANCEL_CREATION_DONE,
                TaskParam::Db(outcome),
            );
            assert_eq!(
                rec,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                "case {i}"
            );
            assert!(find_character(owner(&mut h, clikey), PCID).is_none(), "case {i}");
            assert_eq!(reserved(&mut h, clikey), (0, 2), "case {i}");
            assert_eq!(waits(&h, jobid), None, "case {i}");
        }
    }

    // createCharacterExpire

    #[test]
    fn create_character_expire_sends_system_error() {
        // 0: the session finished, 1: no character, 2: the job removes the character.
        for i in 0..3 {
            let mut r = req();
            r.jumping_character = true;
            let (mut h, clikey, jobid) = at_gamed(quota_seam(), r);
            match i {
                0 => owner(&mut h, clikey).state = CliState::S6_0,
                1 => remove_character(owner(&mut h, clikey), PCID),
                _ => {}
            }
            let rec = exec(
                &mut h,
                jobid,
                CreateCharacterJob::TASK_CREATE_CHARACTER_EXPIRE,
                TaskParam::None,
            );
            assert_eq!(
                rec,
                vec![fail(clikey, Reason::LOBBYLOBBYGATE_SYSTEM_ERROR)],
                "case {i}"
            );
            assert_eq!(reserved(&mut h, clikey), (0, 2), "case {i}");
            // The job does not remove the character of a finished session.
            let left = if i == 0 { 3 } else { 2 };
            assert_eq!(owner(&mut h, clikey).characters.len(), left, "case {i}");
            assert_eq!(waits(&h, jobid), None, "case {i}");
        }
    }
}
