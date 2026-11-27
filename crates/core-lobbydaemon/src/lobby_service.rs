//! The lobby services (paid character services). C++ file: `LobbyService.cpp`.
//!
//! The C++ step functions (`Start`, `ConsumeItemTried`, `TaskDone`, `ConsumeItemFinished`, `Finish`) call
//! `LobbyDB` and wait. Each Rust step has two halves (R6):
//!
//! | Half | Does |
//! | --- | --- |
//! | `x` | The checks of the C++ function before the call. It gives the [`LobbyDbCall`] to run, or `None` (the C++ `false`). |
//! | `x_done` | The C++ code after the call. It gets the [`DbOutcome`] and gives the C++ result. |
//!
//! The service state goes from 0 to 5. Each step needs one state and sets the next one:
//!
//! ```text
//! 0 --Start--> 1 --ConsumeItemTried--> 2 --TaskDone--> 3 --ConsumeItemFinished--> 4 --Finish--> 5
//! ```
//!
//! LIFT: the C++ functions test `owner == nullptr` and `fp == nullptr`. They log `== CRASH == [lobby-service],
//! <step> fail; invalid param`, write the `AlertSender` line and give `false`. A Rust reference is never null, so
//! these branches have no Rust form. The same applies to the `sedb == nullptr` test of `LobbyService::setup`.
//!
//! LIFT: the C++ logs of the steps also write `owner->_clikey`. The C++ lift drops it (0x6f1b0 to 0x71350). The
//! Rust logs do not write it.
//!
//! PARITY: the C++ step waits for the database, so no other event comes between the call and its result. In
//! Rust, other events can come between the two halves. The job that owns the service sends one step at a time.

use bloodlib::string_util::{ID128_GUID_ZERO, Id128};
use proto::fragment::FragmentPacket;
use proto::lobby_lobby_gate::{LobbyLobbyGateServiceEntry, LobbyLobbyGateServiceEntryTarget};

use crate::cli_session::CliSession;
use crate::lobby_db_call::{DbOut, DbOutcome, LobbyDbCall};

/// PDB: `LobbyService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LobbyServiceDb {
    /// PDB: `serviceId`.
    pub service_id: u64,
    /// PDB: `serviceType`.
    pub service_type: i8,
    /// PDB: `itemInstanceId`.
    pub item_instance_id: u64,
    /// PDB: `serviceState`.
    pub service_state: i8,
}

/// LIFT: no PDB name. The five database steps of a service. The C++ repeats the same code in each service
/// (for example 0x6f1b0 to 0x6f960). Only the `LobbyDB` call is different.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `Start`.
    Start,
    /// `ConsumeItemTried`.
    ConsumeItemTried,
    /// `TaskDone`.
    TaskDone,
    /// `ConsumeItemFinished`.
    ConsumeItemFinished,
    /// `Finish`.
    Finish,
}

impl Step {
    /// The state that the step needs. The step sets this value + 1.
    const fn state(self) -> i8 {
        match self {
            Self::Start => 0,
            Self::ConsumeItemTried => 1,
            Self::TaskDone => 2,
            Self::ConsumeItemFinished => 3,
            Self::Finish => 4,
        }
    }

    /// The C++ log text of a wrong state.
    const fn invalid_state(self) -> &'static str {
        match self {
            Self::Start => "[lobby-service], start fail; invalid state",
            Self::ConsumeItemTried => "[lobby-service], consume-item-tried fail; invalid state",
            Self::TaskDone => "[lobby-service], task done fail; invalid state",
            Self::ConsumeItemFinished => "[lobby-service], consume-item-finished fail; invalid state",
            Self::Finish => "[lobby-service], finish fail; invalid state",
        }
    }

    /// The C++ log text of a database failure.
    const fn db_error(self) -> &'static str {
        match self {
            Self::Start => "[lobby-service], start fail; db error",
            Self::ConsumeItemTried => "[lobby-service], consume-item-tried fail; db error",
            Self::TaskDone => "[lobby-service], task done fail; db error",
            Self::ConsumeItemFinished => "[lobby-service], consume-item-finished fail; db error",
            Self::Finish => "[lobby-service], finish fail; db error",
        }
    }

    /// The C++ log text of a success.
    const fn ok(self) -> &'static str {
        match self {
            Self::Start => "[lobby-service], register ok",
            Self::ConsumeItemTried => "[lobby-service], consume-item-tried ok",
            Self::TaskDone => "[lobby-service], task done ok",
            Self::ConsumeItemFinished => "[lobby-service], consume-item-finished ok",
            Self::Finish => "[lobby-service], finish ok",
        }
    }
}

/// PDB: `LobbyService`. The base of each service.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LobbyService {
    /// PDB: `_db`.
    db: LobbyServiceDb,
}

impl LobbyService {
    /// PDB: `LobbyService::GetDB` (LobbyDaemon, inline in `CliSession::addLobbyService` 0x373a0).
    #[must_use]
    pub const fn get_db(&self) -> &LobbyServiceDb {
        &self.db
    }

    /// PDB: `LobbyService::setup` (LobbyDaemon, inline). It copies the record.
    ///
    /// LIFT: the C++ tests `sedb == nullptr` and logs `== CRASH == [lobby-service], setup fail; invalid param`. A
    /// Rust reference is never null, so the function always succeeds.
    pub const fn setup(&mut self, sedb: &LobbyServiceDb) {
        self.db = *sedb;
    }

    /// PDB: `LobbyService::Fetch` (LobbyDaemon 0x6c330). It writes the service id, type and item instance id.
    ///
    /// LIFT: the C++ tests `owner` and `fp` for null. A Rust reference is never null, so the function has no owner.
    #[must_use]
    pub fn fetch(&self, fp: &mut FragmentPacket) -> bool {
        let entry = LobbyLobbyGateServiceEntry {
            service_id: self.db.service_id,
            // PARITY: the C++ composes `(int)serviceType` as one byte (format `Q`).
            service_type: self.db.service_type.cast_unsigned(),
            item_instance_id: self.db.item_instance_id,
        };
        if fp.compose(&entry).is_err() {
            self.log_error("[lobby-service], fetch fail; compose fail");
            return false;
        }
        true
    }

    /// PDB: `LobbyService::IsServiceTarget(id128 const&)` (LobbyDaemon 0xefb20). The base gives false.
    ///
    /// LIFT: the linker folds the body with other `return false` functions (0xefb20). The `Character*` overload
    /// of the base (also 0xefb20) gives false too.
    #[must_use]
    pub const fn is_service_target(&self) -> bool {
        false
    }

    /// LIFT: no PDB name. The `lobby-service-id, type, state, item-instance-id` fields of each C++ error log.
    fn log_error(&self, text: &str) {
        tracing::error!(
            service_id = self.db.service_id,
            service_type = self.db.service_type,
            service_state = self.db.service_state,
            item_instance_id = self.db.item_instance_id,
            "{text}"
        );
    }

    /// LIFT: no PDB name. The state test of a step, before the `LobbyDB` call. It gives `call` if the state is
    /// right.
    fn step(&self, step: Step, call: impl FnOnce() -> LobbyDbCall) -> Option<LobbyDbCall> {
        if self.db.service_state != step.state() {
            self.log_error(step.invalid_state());
            return None;
        }
        Some(call())
    }

    /// LIFT: no PDB name. The code of a step after the `LobbyDB` call. `Start` takes the service id of the
    /// result.
    fn step_done(&mut self, step: Step, outcome: DbOutcome) -> bool {
        let out = match outcome {
            Ok(out) => out,
            Err(dbrtn) => {
                tracing::error!(
                    dbrtn,
                    service_id = self.db.service_id,
                    service_type = self.db.service_type,
                    service_state = self.db.service_state,
                    item_instance_id = self.db.item_instance_id,
                    "{}",
                    step.db_error()
                );
                return false;
            }
        };
        if step == Step::Start
            && let DbOut::Id(service_id) = out
        {
            self.db.service_id = service_id;
        }
        self.db.service_state = step.state() + 1;
        tracing::debug!(
            service_id = self.db.service_id,
            service_type = self.db.service_type,
            service_state = self.db.service_state,
            item_instance_id = self.db.item_instance_id,
            "{}",
            step.ok()
        );
        true
    }
}

/// LIFT: no PDB name. The second part of each `Fetch` override: the target slot id and two zeros. The C++
/// reserves 0x1A bytes first (in the record).
fn compose_target(base: &LobbyService, fp: &mut FragmentPacket, slotid: [u8; 16], text: &str) -> bool {
    let target = LobbyLobbyGateServiceEntryTarget {
        target_slot_id: slotid,
        target_world_id: 0,
        hint1: 0,
    };
    if fp.compose(&target).is_err() {
        base.log_error(text);
        return false;
    }
    true
}

/// PDB: `ExtendJumpingCharacterCreationQuotaService`. The `serviceType` is 6.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtendJumpingCharacterCreationQuotaService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
}

impl ExtendJumpingCharacterCreationQuotaService {
    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Setup` (LobbyDaemon 0x6ef90).
    ///
    /// LIFT: the C++ gives the result of `LobbyService::setup`. With a Rust reference it is always true.
    pub const fn setup(&mut self, sedb: &LobbyServiceDb) {
        self.base.setup(sedb);
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Fetch` (LobbyDaemon 0x6f000).
    ///
    /// LIFT: 0x6f000. The entry has no slot. The C++ composes `ID128_GUID_ZERO` and two zeros.
    #[must_use]
    pub fn fetch(&self, fp: &mut FragmentPacket) -> bool {
        if !self.base.fetch(fp) {
            return false;
        }
        compose_target(
            &self.base,
            fp,
            ID128_GUID_ZERO.0,
            "[lobby-service], fetch extend jumping character creation quota service entry fail; compose fail",
        )
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Start` (LobbyDaemon 0x6f1b0). The first half.
    #[must_use]
    pub fn start(&self, owner: &CliSession, item_data_id: u32) -> Option<LobbyDbCall> {
        self.base.step(Step::Start, || {
            LobbyDbCall::TryExtendJumpingCharacterCreationQuota {
                game_account_id: owner.acb.id,
                item_instance_id: self.base.db.item_instance_id,
                item_data_id,
            }
        })
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Start` (LobbyDaemon 0x6f1b0). The second half.
    pub fn start_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Start, outcome)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::ConsumeItemTried` (LobbyDaemon 0x6f360). The first half.
    #[must_use]
    pub fn consume_item_tried(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemTried, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::ConsumeItemTried` (LobbyDaemon 0x6f360). The second half.
    pub fn consume_item_tried_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemTried, outcome)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::TaskDone` (LobbyDaemon 0x6f560). The first half.
    #[must_use]
    pub fn task_done(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::TaskDone, || {
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::TaskDone` (LobbyDaemon 0x6f560). The second half.
    pub fn task_done_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::TaskDone, outcome)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::ConsumeItemFinished` (LobbyDaemon 0x6f760). The first
    /// half.
    #[must_use]
    pub fn consume_item_finished(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemFinished, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::ConsumeItemFinished` (LobbyDaemon 0x6f760). The second
    /// half.
    pub fn consume_item_finished_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemFinished, outcome)
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Finish` (LobbyDaemon 0x6f960). The first half.
    #[must_use]
    pub fn finish(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::Finish, || {
            LobbyDbCall::FinishExtendJumpingCharacterCreationQuota {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ExtendJumpingCharacterCreationQuotaService::Finish` (LobbyDaemon 0x6f960). The second half.
    pub fn finish_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Finish, outcome)
    }
}

/// PDB: `AddSlotService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AddSlotServiceDb {
    /// PDB: `slotid`.
    pub slotid: Id128,
}

/// PDB: `AddSlotService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AddSlotService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_dbAddSlotService`.
    db_add_slot_service: AddSlotServiceDb,
}

impl AddSlotService {
    /// PDB: `AddSlotService::Setup` (LobbyDaemon 0x6d180). It copies both records.
    ///
    /// LIFT: the C++ tests both pointers for null and logs `== CRASH == [lobby-service], setup add slot service
    /// entry fail; invalid param`. A Rust reference is never null, so the function always succeeds.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller AddSlotJob::registerServiceEntry not ported")
    )]
    pub(crate) const fn setup(&mut self, sedb: &LobbyServiceDb, db: &AddSlotServiceDb) {
        self.base.setup(sedb);
        self.db_add_slot_service = *db;
    }

    /// PDB: `AddSlotService::IsServiceTarget(id128 const&)` (LobbyDaemon 0x6d3e0). True if `slotid` is not zero
    /// and is the slot of the service.
    #[must_use]
    pub fn is_service_target(&self, slotid: &Id128) -> bool {
        if slotid.is_zero() {
            return false;
        }
        self.db_add_slot_service.slotid == *slotid
    }
}

/// PDB: `CharacterCosmesisService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterCosmesisServiceDb {
    /// PDB: `pcid`.
    pub pcid: u64,
}

/// PDB: `CharacterCosmesisService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterCosmesisService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_characterCosmesisServiceDB`.
    character_cosmesis_service_db: CharacterCosmesisServiceDb,
}

impl CharacterCosmesisService {
    /// PDB: `CharacterCosmesisService::Setup` (LobbyDaemon 0x6c4a0). It copies both records.
    ///
    /// LIFT: the C++ tests both pointers for null and logs `== CRASH == [lobby-service], setup character
    /// cosmesis service entry fail; invalid param`. A Rust reference is never null, so the function always
    /// succeeds.
    // ❓ The C++ lift has no caller of 0x6c4a0. Only IDA can show the caller.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller of CharacterCosmesisService::Setup not ported")
    )]
    pub(crate) const fn setup(&mut self, sedb: &LobbyServiceDb, db: &CharacterCosmesisServiceDb) {
        self.base.setup(sedb);
        self.character_cosmesis_service_db = *db;
    }
}

/// PDB: `RenameCharacterService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenameCharacterServiceDb {
    /// PDB: `pcid`.
    pub pcid: u64,
}

/// PDB: `RenameCharacterService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenameCharacterService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_dbRenameCharacterService`.
    db_rename_character_service: RenameCharacterServiceDb,
}

impl RenameCharacterService {
    /// PDB: `RenameCharacterService::Setup` (LobbyDaemon 0x6deb0). It copies both records.
    ///
    /// LIFT: the C++ tests both pointers for null and logs `== CRASH == [lobby-service], setup rename character
    /// service entry fail; invalid param`. A Rust reference is never null, so the function always succeeds.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller RenameCharacterJob::registerServiceEntry not ported"
        )
    )]
    pub(crate) const fn setup(&mut self, sedb: &LobbyServiceDb, db: &RenameCharacterServiceDb) {
        self.base.setup(sedb);
        self.db_rename_character_service = *db;
    }
}

/// PDB: `RenameUserService`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenameUserService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_oldUserName`. LIFT: the C++ array has 65 characters. `RenameUserService::Start` (0x6ece0) fills it.
    pub old_user_name: Vec<u16>,
    /// PDB: `_newUserName`. LIFT: the C++ array has 65 characters. `RenameUserService::Start` (0x6ece0) fills it.
    pub new_user_name: Vec<u16>,
}

impl RenameUserService {
    /// PDB: `RenameUserService::Fetch` (LobbyDaemon 0x6ec40). The service must not be in the list, so the
    /// function always fails.
    ///
    /// LIFT: the C++ reads `owner->_state` only if `owner` is not null. A Rust reference is never null.
    #[must_use]
    pub fn fetch(&self, owner: &CliSession) -> bool {
        tracing::error!(
            cli_state = %owner.state,
            "== CRASH == [lobby-service], rename user service must not be fetched"
        );
        false
    }

    /// PDB: `RenameUserService::Finish` (LobbyDaemon 0x6edf0). The first half: the state test. The call writes
    /// the rename log.
    #[cfg_attr(not(test), expect(dead_code, reason = "caller ChangeUserNameJob not ported"))]
    pub(crate) fn finish(
        &self,
        owner: &CliSession,
        item_instance_id: u64,
        item_data_id: u32,
    ) -> Option<LobbyDbCall> {
        if self.base.db.service_state != 1 {
            self.base
                .log_error("[lobby-service], finish rename user service fail; invalid state");
            return None;
        }
        Some(LobbyDbCall::WriteUserRenameServiceLog {
            game_account_id: owner.acb.id,
            item_instance_id,
            item_data_id,
            old_user_name: self.old_user_name.clone(),
            new_user_name: self.new_user_name.clone(),
        })
    }

    /// PDB: `RenameUserService::Finish` (LobbyDaemon 0x6edf0). The second half.
    #[cfg_attr(not(test), expect(dead_code, reason = "caller ChangeUserNameJob not ported"))]
    pub(crate) fn finish_done(&mut self, outcome: DbOutcome) -> bool {
        if let Err(dbrtn) = outcome {
            tracing::error!(
                dbrtn,
                service_id = self.base.db.service_id,
                service_type = self.base.db.service_type,
                service_state = self.base.db.service_state,
                item_instance_id = self.base.db.item_instance_id,
                "[lobby-service], finish rename user service fail; db fail"
            );
            return false;
        }
        self.base.db.service_state = 5;
        tracing::debug!(
            service_id = self.base.db.service_id,
            service_type = self.base.db.service_type,
            service_state = self.base.db.service_state,
            item_instance_id = self.base.db.item_instance_id,
            "[lobby-service], finish rename user service ok"
        );
        true
    }
}

/// LIFT: no PDB name. The character search of the `Fetch` overrides. The C++ inlines `CliSession::getCharacter`
/// (0x35cf0): a zero pcid finds nothing.
fn character_slot(owner: &CliSession, pcid: u64) -> Option<Id128> {
    if pcid == 0 {
        return None;
    }
    owner
        .characters
        .iter()
        .find(|c| c.db.pcid == pcid)
        .map(|c| c.db.slotid)
}

/// PDB: `ChangeCharacterSexService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterSexServiceDb {
    /// PDB: `pcid`.
    pub pcid: u64,
}

/// PDB: `ChangeCharacterSexService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterSexService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_changeCharacterSexServiceDB`.
    change_character_sex_service_db: ChangeCharacterSexServiceDb,
}

impl ChangeCharacterSexService {
    /// PDB: `ChangeCharacterSexService::Setup` (LobbyDaemon 0x6fb60). It copies both records.
    ///
    /// LIFT: the C++ tests both pointers for null and logs `== CRASH == [lobby-service], setup change character
    /// sex service entry fail; invalid param`. A Rust reference is never null, so the function always succeeds.
    /// The C++ `// BUG:` (0x6fb60 copies the base record when the derived record is absent) has no Rust form.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller ChangeCharacterSexJob::registerServiceEntry not ported"
        )
    )]
    pub(crate) const fn setup(&mut self, sedb: &LobbyServiceDb, db: &ChangeCharacterSexServiceDb) {
        self.base.setup(sedb);
        self.change_character_sex_service_db = *db;
    }

    /// PDB: `ChangeCharacterSexService::Fetch` (LobbyDaemon 0x6fc10). It writes the base fields and the slot of
    /// the character.
    #[must_use]
    pub fn fetch(&self, owner: &CliSession, fp: &mut FragmentPacket) -> bool {
        if !self.base.fetch(fp) {
            return false;
        }
        let pcid = self.change_character_sex_service_db.pcid;
        let Some(slotid) = character_slot(owner, pcid) else {
            tracing::error!(
                pcid,
                service_id = self.base.db.service_id,
                service_type = self.base.db.service_type,
                service_state = self.base.db.service_state,
                item_instance_id = self.base.db.item_instance_id,
                "[lobby-service], fetch change character sex service entry fail; no such pc"
            );
            return false;
        };
        compose_target(
            &self.base,
            fp,
            slotid.0,
            "[lobby-service], fetch change character sex service entry fail; compose fail",
        )
    }

    /// PDB: `ChangeCharacterSexService::Start` (LobbyDaemon 0x6fe20). The first half: the checks.
    ///
    /// BUG(fixed): 0x6fe20 tests only `newAppearanceDataSize != 0`. The C++ lift rejects a size `<= 0`. A Rust
    /// slice has no negative size, so the test is `is_empty`. Client sees: same.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn start(
        &self,
        owner: &CliSession,
        item_data_id: u32,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> Option<LobbyDbCall> {
        if new_sex <= 0 || new_appearance_data.is_empty() {
            tracing::error!(
                new_sex,
                new_appearance_data_size = new_appearance_data.len(),
                service_id = self.base.db.service_id,
                service_type = self.base.db.service_type,
                service_state = self.base.db.service_state,
                item_instance_id = self.base.db.item_instance_id,
                "[lobby-service], start fail; invalid param"
            );
            return None;
        }
        self.base
            .step(Step::Start, || LobbyDbCall::TryChangeCharacterSexService {
                game_account_id: owner.acb.id,
                pcid: self.change_character_sex_service_db.pcid,
                item_instance_id: self.base.db.item_instance_id,
                item_data_id,
                new_sex,
                new_appearance_data: new_appearance_data.to_vec(),
            })
    }

    /// PDB: `ChangeCharacterSexService::Start` (LobbyDaemon 0x6fe20). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn start_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Start, outcome)
    }

    /// PDB: `ChangeCharacterSexService::ConsumeItemTried` (LobbyDaemon 0x70040). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn consume_item_tried(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemTried, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterSexService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterSexService::ConsumeItemTried` (LobbyDaemon 0x70040). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn consume_item_tried_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemTried, outcome)
    }

    /// PDB: `ChangeCharacterSexService::TaskDone` (LobbyDaemon 0x70240). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn task_done(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::TaskDone, || {
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterSexService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterSexService::TaskDone` (LobbyDaemon 0x70240). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn task_done_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::TaskDone, outcome)
    }

    /// PDB: `ChangeCharacterSexService::ConsumeItemFinished` (LobbyDaemon 0x70440). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn consume_item_finished(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemFinished, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterSexService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterSexService::ConsumeItemFinished` (LobbyDaemon 0x70440). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn consume_item_finished_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemFinished, outcome)
    }

    /// PDB: `ChangeCharacterSexService::Finish` (LobbyDaemon 0x70640). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn finish(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base
            .step(Step::Finish, || LobbyDbCall::FinishChangeCharacterSexService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            })
    }

    /// PDB: `ChangeCharacterSexService::Finish` (LobbyDaemon 0x70640). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterSexJob not ported")
    )]
    pub(crate) fn finish_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Finish, outcome)
    }
}

/// PDB: `ChangeCharacterRaceService::DB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterRaceServiceDb {
    /// PDB: `pcid`.
    pub pcid: u64,
}

/// PDB: `ChangeCharacterRaceService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCharacterRaceService {
    /// PDB: the base `LobbyService`.
    pub base: LobbyService,
    /// PDB: `_changeCharacterSexServiceDB`.
    change_character_race_service_db: ChangeCharacterRaceServiceDb,
}

impl ChangeCharacterRaceService {
    /// PDB: `ChangeCharacterRaceService::Setup` (LobbyDaemon 0x70850). It copies both records.
    ///
    /// LIFT: the C++ tests both pointers for null and logs `== CRASH == [lobby-service], setup change character
    /// sex service entry fail; invalid param`. A Rust reference is never null, so the function always succeeds.
    /// The C++ `// BUG:` (0x70850 copies the base record when the derived record is absent) has no Rust form.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller ChangeCharacterRaceJob::registerServiceEntry not ported"
        )
    )]
    pub(crate) const fn setup(&mut self, sedb: &LobbyServiceDb, db: &ChangeCharacterRaceServiceDb) {
        self.base.setup(sedb);
        self.change_character_race_service_db = *db;
    }

    /// PDB: `ChangeCharacterRaceService::Fetch` (LobbyDaemon 0x70900). It writes the base fields and the slot of
    /// the character.
    #[must_use]
    pub fn fetch(&self, owner: &CliSession, fp: &mut FragmentPacket) -> bool {
        if !self.base.fetch(fp) {
            return false;
        }
        let pcid = self.change_character_race_service_db.pcid;
        let Some(slotid) = character_slot(owner, pcid) else {
            tracing::error!(
                pcid,
                service_id = self.base.db.service_id,
                service_type = self.base.db.service_type,
                service_state = self.base.db.service_state,
                item_instance_id = self.base.db.item_instance_id,
                "[lobby-service], fetch change character race service entry fail; no such pc"
            );
            return false;
        };
        compose_target(
            &self.base,
            fp,
            slotid.0,
            "[lobby-service], fetch change character race service entry fail; compose fail",
        )
    }

    /// PDB: `ChangeCharacterRaceService::Start` (LobbyDaemon 0x70b10). The first half: the checks.
    ///
    /// BUG(fixed): 0x70b10 tests only `newAppearanceDataSize != 0`. The C++ lift rejects a size `<= 0`. A Rust
    /// slice has no negative size, so the test is `is_empty`. Client sees: same.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn start(
        &self,
        owner: &CliSession,
        item_data_id: u32,
        new_race: i8,
        new_sex: i8,
        new_appearance_data: &[u8],
    ) -> Option<LobbyDbCall> {
        if new_race <= 0 || new_sex <= 0 || new_appearance_data.is_empty() {
            tracing::error!(
                new_race,
                new_sex,
                new_appearance_data_size = new_appearance_data.len(),
                service_id = self.base.db.service_id,
                service_type = self.base.db.service_type,
                service_state = self.base.db.service_state,
                item_instance_id = self.base.db.item_instance_id,
                "[lobby-service], start fail; invalid param"
            );
            return None;
        }
        self.base
            .step(Step::Start, || LobbyDbCall::TryChangeCharacterRaceService {
                game_account_id: owner.acb.id,
                pcid: self.change_character_race_service_db.pcid,
                item_instance_id: self.base.db.item_instance_id,
                item_data_id,
                new_race,
                new_sex,
                new_appearance_data: new_appearance_data.to_vec(),
            })
    }

    /// PDB: `ChangeCharacterRaceService::Start` (LobbyDaemon 0x70b10). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn start_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Start, outcome)
    }

    /// PDB: `ChangeCharacterRaceService::ConsumeItemTried` (LobbyDaemon 0x70d50). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn consume_item_tried(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemTried, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterRaceService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterRaceService::ConsumeItemTried` (LobbyDaemon 0x70d50). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn consume_item_tried_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemTried, outcome)
    }

    /// PDB: `ChangeCharacterRaceService::TaskDone` (LobbyDaemon 0x70f50). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn task_done(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::TaskDone, || {
            LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterRaceService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterRaceService::TaskDone` (LobbyDaemon 0x70f50). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn task_done_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::TaskDone, outcome)
    }

    /// PDB: `ChangeCharacterRaceService::ConsumeItemFinished` (LobbyDaemon 0x71150). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn consume_item_finished(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base.step(Step::ConsumeItemFinished, || {
            LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterRaceService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            }
        })
    }

    /// PDB: `ChangeCharacterRaceService::ConsumeItemFinished` (LobbyDaemon 0x71150). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn consume_item_finished_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::ConsumeItemFinished, outcome)
    }

    /// PDB: `ChangeCharacterRaceService::Finish` (LobbyDaemon 0x71350). The first half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn finish(&self, owner: &CliSession) -> Option<LobbyDbCall> {
        self.base
            .step(Step::Finish, || LobbyDbCall::FinishChangeCharacterRaceService {
                service_id: self.base.db.service_id,
                game_account_id: owner.acb.id,
            })
    }

    /// PDB: `ChangeCharacterRaceService::Finish` (LobbyDaemon 0x71350). The second half.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller ChangeCharacterRaceJob not ported")
    )]
    pub(crate) fn finish_done(&mut self, outcome: DbOutcome) -> bool {
        self.base.step_done(Step::Finish, outcome)
    }
}

/// PDB: the `LobbyService*` items of `CliSession::_serviceEntries`.
///
/// LIFT: the enum replaces the C++ vtable of `LobbyService`. Each variant is one derived class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyServiceEntry {
    /// PDB: `AddSlotService`.
    AddSlot(AddSlotService),
    /// PDB: `ChangeCharacterRaceService`.
    ChangeCharacterRace(ChangeCharacterRaceService),
    /// PDB: `ChangeCharacterSexService`.
    ChangeCharacterSex(ChangeCharacterSexService),
    /// PDB: `CharacterCosmesisService`.
    CharacterCosmesis(CharacterCosmesisService),
    /// PDB: `ExtendJumpingCharacterCreationQuotaService`.
    ExtendJumpingCharacterCreationQuota(ExtendJumpingCharacterCreationQuotaService),
    /// PDB: `RenameCharacterService`.
    RenameCharacter(RenameCharacterService),
    /// PDB: `RenameUserService`.
    RenameUser(RenameUserService),
}

impl LobbyServiceEntry {
    /// LIFT: no PDB name. The `LobbyService` base of the entry (the C++ upcast).
    #[must_use]
    pub const fn base(&self) -> &LobbyService {
        match self {
            Self::AddSlot(s) => &s.base,
            Self::ChangeCharacterRace(s) => &s.base,
            Self::ChangeCharacterSex(s) => &s.base,
            Self::CharacterCosmesis(s) => &s.base,
            Self::ExtendJumpingCharacterCreationQuota(s) => &s.base,
            Self::RenameCharacter(s) => &s.base,
            Self::RenameUser(s) => &s.base,
        }
    }

    /// LIFT: no PDB name. The `LobbyService::DB` record of the entry (`LobbyService::GetDB`).
    #[must_use]
    pub const fn get_db(&self) -> &LobbyServiceDb {
        self.base().get_db()
    }

    /// PDB: the virtual call `LobbyService::Fetch`. It calls the override of the entry.
    ///
    /// ❓ The C++ lift has only stubs for `AddSlotService::Fetch` (0x6d240), `CharacterCosmesisService::Fetch`
    /// (0x6c550) and `RenameCharacterService::Fetch` (0x6df60). Only IDA can give their bodies. For these
    /// entries the Rust gives false and writes nothing.
    #[must_use]
    pub fn fetch(&self, owner: &CliSession, fp: &mut FragmentPacket) -> bool {
        match self {
            Self::ChangeCharacterRace(s) => s.fetch(owner, fp),
            Self::ChangeCharacterSex(s) => s.fetch(owner, fp),
            Self::ExtendJumpingCharacterCreationQuota(s) => s.fetch(fp),
            Self::RenameUser(s) => s.fetch(owner),
            Self::AddSlot(_) | Self::CharacterCosmesis(_) | Self::RenameCharacter(_) => {
                tracing::error!(
                    service_type = self.get_db().service_type,
                    "[lobby-service], fetch fail; not ported"
                );
                false
            }
        }
    }

    /// PDB: the virtual call `LobbyService::IsServiceTarget(id128 const&)`. Only `AddSlotService` (0x6d3e0)
    /// overrides the base (0xefb20).
    #[must_use]
    pub fn is_service_target(&self, slotid: &Id128) -> bool {
        match self {
            Self::AddSlot(s) => s.is_service_target(slotid),
            _ => self.base().is_service_target(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const ITEM: u64 = 0x1234;

    /// A service entry with the service id and the type. Other modules use it in tests.
    pub(crate) fn entry(service_id: u64, service_type: i8) -> LobbyServiceEntry {
        let mut s = ExtendJumpingCharacterCreationQuotaService::default();
        s.setup(&LobbyServiceDb {
            service_id,
            service_type,
            ..LobbyServiceDb::default()
        });
        LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(s)
    }

    fn owner() -> CliSession {
        let mut s = CliSession::new(1);
        s.acb.id = Id128::from_halves(1, 2);
        s
    }

    fn sedb(state: i8) -> LobbyServiceDb {
        LobbyServiceDb {
            service_id: 9,
            service_type: 6,
            item_instance_id: ITEM,
            service_state: state,
        }
    }

    fn ext(state: i8) -> ExtendJumpingCharacterCreationQuotaService {
        let mut s = ExtendJumpingCharacterCreationQuotaService::default();
        s.setup(&sedb(state));
        s
    }

    fn payload(fp: &mut FragmentPacket) -> Vec<u8> {
        // Skip the frame header: the command (2 bytes) and the marker (4 bytes).
        fp.frames()
            .map(|mut f| f.next().map(|b| b[6..].to_vec()).unwrap_or_default())
            .unwrap_or_default()
    }

    #[test]
    fn setup_copies_the_record() {
        let mut s = LobbyService::default();
        s.setup(&sedb(3));
        assert_eq!(*s.get_db(), sedb(3));
        assert!(!s.is_service_target());
    }

    #[test]
    fn fetch_composes_id_type_and_item() {
        let mut s = LobbyService::default();
        s.setup(&LobbyServiceDb {
            service_type: -1,
            ..sedb(0)
        });
        let mut fp = FragmentPacket::new(0x50);
        assert!(s.fetch(&mut fp));
        assert_eq!(
            payload(&mut fp),
            [9, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0x34, 0x12, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn fetch_compose_fail() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(fp.finalize().is_ok());
        assert!(!LobbyService::default().fetch(&mut fp));
    }

    #[test]
    fn extend_fetch_composes_the_zero_slot() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(ext(1).fetch(&mut fp));
        let mut want = vec![9, 0, 0, 0, 0, 0, 0, 0, 6, 0x34, 0x12, 0, 0, 0, 0, 0, 0];
        want.extend_from_slice(&[0; 26]);
        assert_eq!(payload(&mut fp), want);
        let entry = LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(ext(1));
        let mut fp2 = FragmentPacket::new(0x50);
        assert!(entry.fetch(&owner(), &mut fp2));
        assert_eq!(payload(&mut fp2), want);
        assert_eq!(entry.get_db().service_type, 6);
    }

    #[test]
    fn extend_fetch_base_fail() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(fp.finalize().is_ok());
        assert!(!ext(1).fetch(&mut fp));
    }

    #[test]
    fn extend_fetch_target_compose_fail() {
        let mut fp = FragmentPacket::new(0x50);
        let s = ext(1);
        assert!(s.base.fetch(&mut fp));
        assert!(fp.finalize().is_ok());
        assert!(!compose_target(&s.base, &mut fp, [0; 16], "x"));
    }

    #[test]
    fn extend_start_ok_takes_the_service_id() {
        let o = owner();
        let mut s = ext(0);
        assert_eq!(
            s.start(&o, 77),
            Some(LobbyDbCall::TryExtendJumpingCharacterCreationQuota {
                game_account_id: o.acb.id,
                item_instance_id: ITEM,
                item_data_id: 77,
            })
        );
        assert!(s.start_done(Ok(DbOut::Id(0x55))));
        assert_eq!(s.base.db.service_id, 0x55);
        assert_eq!(s.base.db.service_state, 1);
    }

    #[test]
    fn extend_start_invalid_state() {
        assert_eq!(ext(1).start(&owner(), 77), None);
    }

    #[test]
    fn extend_start_db_error() {
        let mut s = ext(0);
        assert!(!s.start_done(Err(3)));
        assert_eq!(s.base.db, sedb(0));
    }

    #[test]
    fn extend_steps_go_from_state_1_to_5() {
        let o = owner();
        let mut s = ext(1);
        let acc = o.acb.id;
        assert_eq!(
            s.consume_item_tried(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateExtendJumpingCharacterCreationQuota {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_tried_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 2);
        assert_eq!(
            s.task_done(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateExtendJumpingCharacterCreationQuota {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.task_done_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 3);
        assert_eq!(
            s.consume_item_finished(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateExtendJumpingCharacterCreationQuota {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_finished_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 4);
        assert_eq!(
            s.finish(&o),
            Some(LobbyDbCall::FinishExtendJumpingCharacterCreationQuota {
                service_id: 9,
                game_account_id: acc,
            })
        );
        assert!(s.finish_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 5);
        assert_eq!(s.base.db.service_id, 9);
    }

    #[test]
    fn extend_steps_invalid_state() {
        let o = owner();
        assert_eq!(ext(0).consume_item_tried(&o), None);
        assert_eq!(ext(1).task_done(&o), None);
        assert_eq!(ext(2).consume_item_finished(&o), None);
        assert_eq!(ext(3).finish(&o), None);
    }

    #[test]
    fn extend_steps_db_error_keep_the_state() {
        let mut s = ext(1);
        assert!(!s.consume_item_tried_done(Err(1)));
        assert_eq!(s.base.db.service_state, 1);
        let mut s = ext(2);
        assert!(!s.task_done_done(Err(1)));
        assert_eq!(s.base.db.service_state, 2);
        let mut s = ext(3);
        assert!(!s.consume_item_finished_done(Err(1)));
        assert_eq!(s.base.db.service_state, 3);
        let mut s = ext(4);
        assert!(!s.finish_done(Err(1)));
        assert_eq!(s.base.db.service_state, 4);
    }

    #[test]
    fn add_slot_setup_copies_both_records() {
        let mut s = AddSlotService::default();
        let slot = Id128::from_halves(5, 6);
        s.setup(&sedb(0), &AddSlotServiceDb { slotid: slot });
        assert_eq!(*s.base.get_db(), sedb(0));
        assert_eq!(s.db_add_slot_service.slotid, slot);
    }

    #[test]
    fn add_slot_is_service_target_zero_slot() {
        let s = AddSlotService::default();
        assert!(!s.is_service_target(&Id128::ZERO));
    }

    #[test]
    fn add_slot_is_service_target_compares_the_slot() {
        let mut s = AddSlotService::default();
        let slot = Id128::from_halves(5, 6);
        s.setup(&sedb(0), &AddSlotServiceDb { slotid: slot });
        assert!(s.is_service_target(&slot));
        assert!(!s.is_service_target(&Id128::from_halves(5, 7)));
        let entry = LobbyServiceEntry::AddSlot(s);
        assert!(entry.is_service_target(&slot));
        assert!(!LobbyServiceEntry::ExtendJumpingCharacterCreationQuota(ext(0)).is_service_target(&slot));
    }

    #[test]
    fn character_cosmesis_setup_copies_both_records() {
        let mut s = CharacterCosmesisService::default();
        s.setup(&sedb(2), &CharacterCosmesisServiceDb { pcid: 7 });
        assert_eq!(*s.base.get_db(), sedb(2));
        assert_eq!(s.character_cosmesis_service_db.pcid, 7);
    }

    #[test]
    fn rename_character_setup_copies_both_records() {
        let mut s = RenameCharacterService::default();
        s.setup(&sedb(2), &RenameCharacterServiceDb { pcid: 7 });
        assert_eq!(*s.base.get_db(), sedb(2));
        assert_eq!(s.db_rename_character_service.pcid, 7);
    }

    #[test]
    fn fetch_of_a_stub_entry_fails() {
        let o = owner();
        let mut fp = FragmentPacket::new(0x50);
        assert!(!LobbyServiceEntry::AddSlot(AddSlotService::default()).fetch(&o, &mut fp));
        assert!(
            !LobbyServiceEntry::CharacterCosmesis(CharacterCosmesisService::default()).fetch(&o, &mut fp)
        );
        assert!(!LobbyServiceEntry::RenameCharacter(RenameCharacterService::default()).fetch(&o, &mut fp));
        assert_eq!(fp.frame_count(), 0);
    }

    fn rename_user(state: i8) -> RenameUserService {
        let mut s = RenameUserService::default();
        s.base.setup(&sedb(state));
        s.old_user_name = "old".encode_utf16().collect();
        s.new_user_name = "new".encode_utf16().collect();
        s
    }

    #[test]
    fn rename_user_fetch_always_fails() {
        let o = owner();
        assert!(!rename_user(1).fetch(&o));
        let mut fp = FragmentPacket::new(0x50);
        assert!(!LobbyServiceEntry::RenameUser(rename_user(1)).fetch(&o, &mut fp));
        assert_eq!(fp.frame_count(), 0);
    }

    #[test]
    fn rename_user_finish_ok() {
        let o = owner();
        let mut s = rename_user(1);
        assert_eq!(
            s.finish(&o, 0x22, 33),
            Some(LobbyDbCall::WriteUserRenameServiceLog {
                game_account_id: o.acb.id,
                item_instance_id: 0x22,
                item_data_id: 33,
                old_user_name: "old".encode_utf16().collect(),
                new_user_name: "new".encode_utf16().collect(),
            })
        );
        assert!(s.finish_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 5);
    }

    #[test]
    fn rename_user_finish_invalid_state() {
        assert_eq!(rename_user(0).finish(&owner(), 0x22, 33), None);
    }

    #[test]
    fn rename_user_finish_db_fail() {
        let mut s = rename_user(1);
        assert!(!s.finish_done(Err(2)));
        assert_eq!(s.base.db.service_state, 1);
    }

    fn sex(state: i8, pcid: u64) -> ChangeCharacterSexService {
        let mut s = ChangeCharacterSexService::default();
        s.setup(&sedb(state), &ChangeCharacterSexServiceDb { pcid });
        s
    }

    fn owner_with_pc(pcid: u64) -> CliSession {
        let mut o = owner();
        o.characters.push(crate::character::tests::character(
            pcid,
            crate::character::CharacterState::IN_NORMAL,
        ));
        o
    }

    #[test]
    fn sex_setup_copies_both_records() {
        let s = sex(2, 7);
        assert_eq!(*s.base.get_db(), sedb(2));
        assert_eq!(s.change_character_sex_service_db.pcid, 7);
    }

    #[test]
    fn sex_fetch_composes_the_slot() {
        let o = owner_with_pc(7);
        let mut fp = FragmentPacket::new(0x50);
        assert!(LobbyServiceEntry::ChangeCharacterSex(sex(1, 7)).fetch(&o, &mut fp));
        let mut want = vec![9, 0, 0, 0, 0, 0, 0, 0, 6, 0x34, 0x12, 0, 0, 0, 0, 0, 0];
        want.extend_from_slice(&Id128::from_halves(7, 0x51).0);
        want.extend_from_slice(&[0; 10]);
        assert_eq!(payload(&mut fp), want);
    }

    #[test]
    fn sex_fetch_base_fail() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(fp.finalize().is_ok());
        assert!(!sex(1, 7).fetch(&owner_with_pc(7), &mut fp));
    }

    #[test]
    fn sex_fetch_no_such_pc() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(!sex(1, 8).fetch(&owner_with_pc(7), &mut fp));
        // A zero pcid finds nothing, also when a character has the pcid 0.
        assert!(!sex(1, 0).fetch(&owner_with_pc(0), &mut fp));
    }

    #[test]
    fn sex_start_invalid_param() {
        let o = owner();
        assert_eq!(sex(0, 7).start(&o, 1, 0, &[1]), None);
        assert_eq!(sex(0, 7).start(&o, 1, 1, &[]), None);
    }

    #[test]
    fn sex_start_ok_takes_the_service_id() {
        let o = owner();
        let mut s = sex(0, 7);
        assert_eq!(
            s.start(&o, 1, 2, &[3, 4]),
            Some(LobbyDbCall::TryChangeCharacterSexService {
                game_account_id: o.acb.id,
                pcid: 7,
                item_instance_id: ITEM,
                item_data_id: 1,
                new_sex: 2,
                new_appearance_data: vec![3, 4],
            })
        );
        assert!(s.start_done(Ok(DbOut::Id(0x66))));
        assert_eq!(s.base.db.service_id, 0x66);
        assert_eq!(s.base.db.service_state, 1);
    }

    #[test]
    fn sex_start_invalid_state() {
        assert_eq!(sex(1, 7).start(&owner(), 1, 2, &[3]), None);
    }

    #[test]
    fn sex_start_db_error() {
        let mut s = sex(0, 7);
        assert!(!s.start_done(Err(3)));
        assert_eq!(s.base.db.service_state, 0);
    }

    #[test]
    fn sex_steps_go_from_state_1_to_5() {
        let o = owner();
        let acc = o.acb.id;
        let mut s = sex(1, 7);
        assert_eq!(
            s.consume_item_tried(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterSexService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_tried_done(Ok(DbOut::None)));
        assert_eq!(
            s.task_done(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterSexService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.task_done_done(Ok(DbOut::None)));
        assert_eq!(
            s.consume_item_finished(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterSexService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_finished_done(Ok(DbOut::None)));
        assert_eq!(
            s.finish(&o),
            Some(LobbyDbCall::FinishChangeCharacterSexService {
                service_id: 9,
                game_account_id: acc,
            })
        );
        assert!(s.finish_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 5);
    }

    #[test]
    fn sex_steps_invalid_state() {
        let o = owner();
        assert_eq!(sex(0, 7).consume_item_tried(&o), None);
        assert_eq!(sex(1, 7).task_done(&o), None);
        assert_eq!(sex(2, 7).consume_item_finished(&o), None);
        assert_eq!(sex(3, 7).finish(&o), None);
    }

    #[test]
    fn sex_steps_db_error_keep_the_state() {
        let mut s = sex(1, 7);
        assert!(!s.consume_item_tried_done(Err(1)));
        let mut t = sex(2, 7);
        assert!(!t.task_done_done(Err(1)));
        let mut u = sex(3, 7);
        assert!(!u.consume_item_finished_done(Err(1)));
        let mut v = sex(4, 7);
        assert!(!v.finish_done(Err(1)));
        assert_eq!([s, t, u, v].map(|x| x.base.db.service_state), [1, 2, 3, 4]);
    }
    fn race(state: i8, pcid: u64) -> ChangeCharacterRaceService {
        let mut s = ChangeCharacterRaceService::default();
        s.setup(&sedb(state), &ChangeCharacterRaceServiceDb { pcid });
        s
    }

    #[test]
    fn race_setup_copies_both_records() {
        let s = race(2, 7);
        assert_eq!(*s.base.get_db(), sedb(2));
        assert_eq!(s.change_character_race_service_db.pcid, 7);
    }

    #[test]
    fn race_fetch_composes_the_slot() {
        let o = owner_with_pc(7);
        let mut fp = FragmentPacket::new(0x50);
        assert!(LobbyServiceEntry::ChangeCharacterRace(race(1, 7)).fetch(&o, &mut fp));
        let mut want = vec![9, 0, 0, 0, 0, 0, 0, 0, 6, 0x34, 0x12, 0, 0, 0, 0, 0, 0];
        want.extend_from_slice(&Id128::from_halves(7, 0x51).0);
        want.extend_from_slice(&[0; 10]);
        assert_eq!(payload(&mut fp), want);
    }

    #[test]
    fn race_fetch_base_fail() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(fp.finalize().is_ok());
        assert!(!race(1, 7).fetch(&owner_with_pc(7), &mut fp));
    }

    #[test]
    fn race_fetch_no_such_pc() {
        let mut fp = FragmentPacket::new(0x50);
        assert!(!race(1, 8).fetch(&owner_with_pc(7), &mut fp));
        // A zero pcid finds nothing, also when a character has the pcid 0.
        assert!(!race(1, 0).fetch(&owner_with_pc(0), &mut fp));
    }

    #[test]
    fn race_start_invalid_param() {
        let o = owner();
        assert_eq!(race(0, 7).start(&o, 1, 0, 1, &[1]), None);
        assert_eq!(race(0, 7).start(&o, 1, 1, 0, &[1]), None);
        assert_eq!(race(0, 7).start(&o, 1, 1, 1, &[]), None);
    }

    #[test]
    fn race_start_ok_takes_the_service_id() {
        let o = owner();
        let mut s = race(0, 7);
        assert_eq!(
            s.start(&o, 1, 5, 2, &[3, 4]),
            Some(LobbyDbCall::TryChangeCharacterRaceService {
                game_account_id: o.acb.id,
                pcid: 7,
                item_instance_id: ITEM,
                item_data_id: 1,
                new_race: 5,
                new_sex: 2,
                new_appearance_data: vec![3, 4],
            })
        );
        assert!(s.start_done(Ok(DbOut::Id(0x66))));
        assert_eq!(s.base.db.service_id, 0x66);
        assert_eq!(s.base.db.service_state, 1);
    }

    #[test]
    fn race_start_invalid_state() {
        assert_eq!(race(1, 7).start(&owner(), 1, 5, 2, &[3]), None);
    }

    #[test]
    fn race_start_db_error() {
        let mut s = race(0, 7);
        assert!(!s.start_done(Err(3)));
        assert_eq!(s.base.db.service_state, 0);
    }

    #[test]
    fn race_steps_go_from_state_1_to_5() {
        let o = owner();
        let acc = o.acb.id;
        let mut s = race(1, 7);
        assert_eq!(
            s.consume_item_tried(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionTryStateChangeCharacterRaceService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_tried_done(Ok(DbOut::None)));
        assert_eq!(
            s.task_done(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToTaskDoneStateChangeCharacterRaceService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.task_done_done(Ok(DbOut::None)));
        assert_eq!(
            s.consume_item_finished(&o),
            Some(
                LobbyDbCall::UpdateLobbyServiceStateToItemConsumptionFinishStateChangeCharacterRaceService {
                    service_id: 9,
                    game_account_id: acc,
                }
            )
        );
        assert!(s.consume_item_finished_done(Ok(DbOut::None)));
        assert_eq!(
            s.finish(&o),
            Some(LobbyDbCall::FinishChangeCharacterRaceService {
                service_id: 9,
                game_account_id: acc,
            })
        );
        assert!(s.finish_done(Ok(DbOut::None)));
        assert_eq!(s.base.db.service_state, 5);
    }

    #[test]
    fn race_steps_invalid_state() {
        let o = owner();
        assert_eq!(race(0, 7).consume_item_tried(&o), None);
        assert_eq!(race(1, 7).task_done(&o), None);
        assert_eq!(race(2, 7).consume_item_finished(&o), None);
        assert_eq!(race(3, 7).finish(&o), None);
    }

    #[test]
    fn race_steps_db_error_keep_the_state() {
        let mut s = race(1, 7);
        assert!(!s.consume_item_tried_done(Err(1)));
        let mut t = race(2, 7);
        assert!(!t.task_done_done(Err(1)));
        let mut u = race(3, 7);
        assert!(!u.consume_item_finished_done(Err(1)));
        let mut v = race(4, 7);
        assert!(!v.finish_done(Err(1)));
        assert_eq!([s, t, u, v].map(|x| x.base.db.service_state), [1, 2, 3, 4]);
    }
}
