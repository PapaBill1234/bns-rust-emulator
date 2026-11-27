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

use bloodlib::string_util::ID128_GUID_ZERO;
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

/// PDB: the `LobbyService*` items of `CliSession::_serviceEntries`.
///
/// LIFT: the enum replaces the C++ vtable of `LobbyService`. Each variant is one derived class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyServiceEntry {
    /// PDB: `ExtendJumpingCharacterCreationQuotaService`.
    ExtendJumpingCharacterCreationQuota(ExtendJumpingCharacterCreationQuotaService),
}

impl LobbyServiceEntry {
    /// LIFT: no PDB name. The `LobbyService` base of the entry (the C++ upcast).
    #[must_use]
    pub const fn base(&self) -> &LobbyService {
        match self {
            Self::ExtendJumpingCharacterCreationQuota(s) => &s.base,
        }
    }

    /// LIFT: no PDB name. The `LobbyService::DB` record of the entry (`LobbyService::GetDB`).
    #[must_use]
    pub const fn get_db(&self) -> &LobbyServiceDb {
        self.base().get_db()
    }

    /// PDB: the virtual call `LobbyService::Fetch` (vtable slot). It calls the override of the entry.
    #[must_use]
    pub fn fetch(&self, _owner: &CliSession, fp: &mut FragmentPacket) -> bool {
        match self {
            Self::ExtendJumpingCharacterCreationQuota(s) => s.fetch(fp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bloodlib::string_util::Id128;

    const ITEM: u64 = 0x1234;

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
}
