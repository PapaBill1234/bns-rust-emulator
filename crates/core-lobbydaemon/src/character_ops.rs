//! The create, delete and restore rules of one character. C++ file: `Character.cpp`.
//!
//! LIFT: this file is the rest of `Character.cpp`. `character.rs` has the types and the first functions. The
//! functions are in a separate file so that parallel work does not touch the same lines.
//!
//! The C++ functions call the database and wait. Each Rust function has two halves (R6):
//!
//! | Half | Does |
//! | --- | --- |
//! | `x` | The checks of the C++ function before the call. It gives the [`LobbyDbCall`] to run. |
//! | `x_done` | The C++ code after the call. It gets the [`DbOutcome`] and gives the [`ErrCode`]. |

use crate::character::{Character, CharacterDb, CharacterState};
use crate::cli_session::GameAccount;
use crate::lobby_db_call::{DbOut, DbOutcome, LobbyDbCall};
use bloodlib::string_util::Id128;

/// PDB: `Character::ErrCode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrCode(pub i32);

impl ErrCode {
    /// PDB: `ERR_OK`.
    pub const ERR_OK: Self = Self(0);
    /// PDB: `ERR_UNKNOWN`.
    pub const ERR_UNKNOWN: Self = Self(1);
    /// PDB: `ERR_SYSTEM`.
    pub const ERR_SYSTEM: Self = Self(2);
    /// PDB: `ERR_INVALID_PARAMETER`.
    pub const ERR_INVALID_PARAMETER: Self = Self(3);
    /// PDB: `ERR_INVALID_STATE`.
    pub const ERR_INVALID_STATE: Self = Self(4);
    /// PDB: `ERR_INVALID_STATUS`.
    pub const ERR_INVALID_STATUS: Self = Self(5);
    /// PDB: `ERR_DB_ERROR`.
    pub const ERR_DB_ERROR: Self = Self(6);
    /// PDB: `ERR_NAME_IN_USE`.
    pub const ERR_NAME_IN_USE: Self = Self(7);
    /// PDB: `ERR_LIMITED_NAME`.
    pub const ERR_LIMITED_NAME: Self = Self(8);
    /// PDB: `ERR_BLOCKED`.
    pub const ERR_BLOCKED: Self = Self(9);
    /// PDB: `ERR_STUCK`.
    pub const ERR_STUCK: Self = Self(10);
}

/// PDB: the showcase size limit of `Character::SetShowcase`: `(unsigned short)(showcaseSize - 1) <= 0x1FF`.
pub const MAX_SHOWCASE_SIZE: usize = 0x200;

/// LIFT: the size check of `Character::SetShowcase` and `Character::FinishCreation`: 1 to 512 bytes.
const fn is_valid_showcase(showcase: &[u8]) -> bool {
    !showcase.is_empty() && showcase.len() <= MAX_SHOWCASE_SIZE
}

impl Character {
    /// PDB: `Character::IsPlayable` (LobbyDaemon 0x31040).
    #[must_use]
    pub fn is_playable(&self) -> ErrCode {
        if self.db.block {
            return ErrCode::ERR_BLOCKED;
        }
        if self.is_stuck() {
            return ErrCode::ERR_STUCK;
        }
        if self.db.state != CharacterState::IN_NORMAL {
            return ErrCode::ERR_INVALID_STATE;
        }
        if self.status.in_playing || self.status.in_service {
            return ErrCode::ERR_INVALID_STATUS;
        }
        ErrCode::ERR_OK
    }

    /// LIFT: the test `state == IN_TRY_DELETE || state == IN_TRY_RESTORE` of the C++ functions.
    fn is_stuck(&self) -> bool {
        matches!(
            self.db.state,
            CharacterState::IN_TRY_DELETE | CharacterState::IN_TRY_RESTORE
        )
    }

    /// PDB: `Character::TryCreation` (LobbyDaemon 0x31550). The first half: the checks.
    ///
    /// LIFT: the C++ also checks for a null name. A slice cannot be null.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_STATE` or `ERR_INVALID_PARAMETER`.
    pub fn try_creation(
        &self,
        acb: &GameAccount,
        slotid: &Id128,
        wid: i16,
        character_name: &[u16],
    ) -> Result<LobbyDbCall, ErrCode> {
        if self.db.state != CharacterState::IN_INVALID {
            tracing::error!(state = self.db.state.0, "[pc], try create fail; invalid state");
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        if slotid.is_zero() || wid == 0 {
            tracing::error!("[pc], try create fail; invalid parameter");
            return Err(ErrCode::ERR_INVALID_PARAMETER);
        }
        // The C++ passes the constant right 1 to `LobbyDB::TryCharacterCreation`.
        Ok(LobbyDbCall::TryCharacterCreation {
            game_account_id: acb.id,
            slotid: *slotid,
            wid,
            name: character_name.to_vec(),
            right: 1,
        })
    }

    /// PDB: `Character::TryCreation` (LobbyDaemon 0x31550). The second half: the code after
    /// `LobbyDB::TryCharacterCreation`.
    ///
    /// ❓ The C++ copies the name with `wcscpy_s(_db.name, 33, ..)`. A name of more than 32 units stops the C++
    /// process. The Rust code copies the full name.
    pub fn try_creation_done(
        &mut self,
        acb: &GameAccount,
        slotid: &Id128,
        wid: i16,
        character_name: &[u16],
        outcome: DbOutcome,
    ) -> ErrCode {
        let pcid = match outcome {
            Ok(DbOut::Id(pcid)) => pcid,
            Ok(_) => 0,
            Err(dbrtn) => {
                tracing::error!(
                    dbrtn,
                    game_account_id = %acb.id,
                    slot_id = %slotid,
                    wid,
                    character_name = %String::from_utf16_lossy(character_name),
                    "[pc], try create fail; db error"
                );
                return match dbrtn {
                    0 => ErrCode::ERR_SYSTEM,
                    1 => ErrCode::ERR_DB_ERROR,
                    2 => ErrCode::ERR_NAME_IN_USE,
                    3 => ErrCode::ERR_LIMITED_NAME,
                    _ => ErrCode::ERR_UNKNOWN,
                };
            }
        };
        self.db.pcid = pcid;
        self.db.slotid = *slotid;
        self.db.belonging_world = wid;
        self.db.name = CharacterDb::name_units(character_name.iter().copied());
        tracing::debug!(
            pcid,
            game_account_id = %acb.id,
            slot_id = %slotid,
            wid,
            character_name = %String::from_utf16_lossy(character_name),
            "[pc], try create ok"
        );
        self.db.state = CharacterState::IN_TRY_CREATE;
        ErrCode::ERR_OK
    }

    /// PDB: `Character::FinishCreation` (LobbyDaemon 0x319b0). The first half: the checks. It sets the job, the
    /// jumping state, the level and the showcase before the call, as the C++ does.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_PARAMETER`, `ERR_INVALID_STATE` or `ERR_SYSTEM`.
    pub fn finish_creation(
        &mut self,
        job: i16,
        level: i16,
        jumping_character_state: i8,
        use_jumping_character_creation_quota: bool,
        showcase: &[u8],
    ) -> Result<LobbyDbCall, ErrCode> {
        if job < 0 || level <= 0 || !is_valid_showcase(showcase) {
            tracing::error!(
                pcid = self.db.pcid,
                job,
                level,
                size = showcase.len(),
                "[pc], finish create fail; invalid parameter"
            );
            return Err(ErrCode::ERR_INVALID_PARAMETER);
        }
        if self.db.state != CharacterState::IN_TRY_CREATE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], finish create fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        self.db.job = job;
        self.db.jumping_character_state = jumping_character_state;
        if !self.set_level(level) {
            tracing::error!(pcid = self.db.pcid, "[pc], finish create fail; set level fail");
            return Err(ErrCode::ERR_SYSTEM);
        }
        if !self.set_showcase(showcase) {
            tracing::error!(pcid = self.db.pcid, "[pc], finish create fail; set showcase fail");
            return Err(ErrCode::ERR_SYSTEM);
        }
        Ok(LobbyDbCall::FinishCharacterCreation {
            pcid: self.db.pcid,
            job,
            level,
            jumping_character_state,
            consumption_jumping_character_creation_quota: use_jumping_character_creation_quota,
            showcase: showcase.to_vec(),
        })
    }

    /// PDB: `Character::FinishCreation` (LobbyDaemon 0x319b0). The second half: the code after
    /// `LobbyDB::FinishCharacterCreation`.
    pub fn finish_creation_done(
        &mut self,
        use_jumping_character_creation_quota: bool,
        outcome: DbOutcome,
    ) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], finish create fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        self.db.state = CharacterState::IN_NORMAL;
        tracing::debug!(
            jumping_character_state = self.db.jumping_character_state,
            use_jumping_character_creation_quota,
            pcid = self.db.pcid,
            "[pc], finish create ok"
        );
        ErrCode::ERR_OK
    }

    /// PDB: `Character::CancelCreation` (LobbyDaemon 0x31c00). The first half: the checks.
    ///
    /// BUG: 0x31c00: the log format has no separator between `%d` and `pcid`. The Rust log has fields. Client
    /// sees: same.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_STATE`.
    pub fn cancel_creation(&self) -> Result<LobbyDbCall, ErrCode> {
        if self.db.state != CharacterState::IN_TRY_CREATE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], cancel creation fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::CancelCharacterCreation { pcid: self.db.pcid })
    }

    /// PDB: `Character::CancelCreation` (LobbyDaemon 0x31c00). The second half. The C++ does not change the
    /// state.
    #[must_use]
    pub fn cancel_creation_done(&self, outcome: DbOutcome) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], cancel creation fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        tracing::debug!(pcid = self.db.pcid, "[pc], cancel creation ok");
        ErrCode::ERR_OK
    }

    /// PDB: `Character::TryDeletion` (LobbyDaemon 0x31cf0). The first half: the checks.
    ///
    /// # Errors
    ///
    /// `ERR_BLOCKED`, `ERR_STUCK` or `ERR_INVALID_STATE`.
    pub fn try_deletion(&self) -> Result<LobbyDbCall, ErrCode> {
        if self.db.block {
            tracing::debug!(pcid = self.db.pcid, "[pc], try deletion fail; blocked");
            return Err(ErrCode::ERR_BLOCKED);
        }
        if self.is_stuck() {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], try deletion fail; stuck"
            );
            return Err(ErrCode::ERR_STUCK);
        }
        if self.db.state != CharacterState::IN_NORMAL {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], try deletion fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::TryCharacterDeletion { pcid: self.db.pcid })
    }

    /// PDB: `Character::TryDeletion` (LobbyDaemon 0x31cf0). The second half.
    pub fn try_deletion_done(&mut self, outcome: DbOutcome) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], try deletion fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        self.db.state = CharacterState::IN_TRY_DELETE;
        tracing::debug!(pcid = self.db.pcid, "[pc], try deletion ok");
        ErrCode::ERR_OK
    }

    /// PDB: `Character::FinishDeletion` (LobbyDaemon 0x31e60). The first half: the checks. `remain` is the wait
    /// before the deletion, in seconds.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_STATE`.
    pub fn finish_deletion(&self, remain: i32) -> Result<LobbyDbCall, ErrCode> {
        if self.db.state != CharacterState::IN_TRY_DELETE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], finish deletion fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::FinishCharacterDeletion {
            pcid: self.db.pcid,
            remain,
        })
    }

    /// PDB: `Character::FinishDeletion` (LobbyDaemon 0x31e60). The second half.
    pub fn finish_deletion_done(&mut self, remain: i32, outcome: DbOutcome) -> ErrCode {
        let until = match outcome {
            Ok(DbOut::Until(until)) => until,
            Ok(_) => 0,
            Err(dbrtn) => {
                tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], finish deletion fail; db fail");
                return ErrCode::ERR_DB_ERROR;
            }
        };
        if remain <= 0 {
            self.db.state = CharacterState::IN_DELETED;
        } else {
            self.db.state = CharacterState::IN_WAIT_DELETE;
            self.db.deletion_delay_time = until;
        }
        tracing::debug!(
            wait = if remain > 0 { "yes" } else { "no" },
            pcid = self.db.pcid,
            "[pc], finish deletion ok"
        );
        ErrCode::ERR_OK
    }

    /// PDB: `Character::CancelDeletion` (LobbyDaemon 0x31fb0). The first half: the checks.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_STATE`.
    pub fn cancel_deletion(&self) -> Result<LobbyDbCall, ErrCode> {
        if self.db.state != CharacterState::IN_TRY_DELETE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], cancel deletion fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::CancelCharacterDeletion { pcid: self.db.pcid })
    }

    /// PDB: `Character::CancelDeletion` (LobbyDaemon 0x31fb0). The second half.
    pub fn cancel_deletion_done(&mut self, outcome: DbOutcome) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], cancel deletion fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        self.db.state = CharacterState::IN_NORMAL;
        tracing::debug!(pcid = self.db.pcid, "[pc], cancel deletion ok");
        ErrCode::ERR_OK
    }

    /// PDB: `Character::TryRestore` (LobbyDaemon 0x320a0). The first half: the checks.
    ///
    /// # Errors
    ///
    /// `ERR_STUCK` or `ERR_INVALID_STATE`.
    pub fn try_restore(&self) -> Result<LobbyDbCall, ErrCode> {
        if self.is_stuck() {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], try restore fail; stuck"
            );
            return Err(ErrCode::ERR_STUCK);
        }
        if self.db.state != CharacterState::IN_WAIT_DELETE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], try restore fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::TryCharacterRestoration { pcid: self.db.pcid })
    }

    /// PDB: `Character::TryRestore` (LobbyDaemon 0x320a0). The second half.
    pub fn try_restore_done(&mut self, outcome: DbOutcome) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], try restore fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        self.db.deletion_delay_time = 0;
        self.db.state = CharacterState::IN_TRY_RESTORE;
        tracing::debug!(pcid = self.db.pcid, "[pc], try restore ok");
        ErrCode::ERR_OK
    }

    /// PDB: `Character::FinishRestore` (LobbyDaemon 0x321e0). The first half: the checks.
    ///
    /// # Errors
    ///
    /// `ERR_INVALID_STATE`.
    pub fn finish_restore(&self) -> Result<LobbyDbCall, ErrCode> {
        if self.db.state != CharacterState::IN_TRY_RESTORE {
            tracing::error!(
                state = self.db.state.0,
                pcid = self.db.pcid,
                "[pc], finish restore fail; invalid state"
            );
            return Err(ErrCode::ERR_INVALID_STATE);
        }
        Ok(LobbyDbCall::FinishCharacterRestoration { pcid: self.db.pcid })
    }

    /// PDB: `Character::FinishRestore` (LobbyDaemon 0x321e0). The second half.
    pub fn finish_restore_done(&mut self, outcome: DbOutcome) -> ErrCode {
        if let Err(dbrtn) = outcome {
            tracing::error!(dbrtn, pcid = self.db.pcid, "[pc], finish restore fail; db fail");
            return ErrCode::ERR_DB_ERROR;
        }
        self.db.state = CharacterState::IN_NORMAL;
        tracing::debug!(pcid = self.db.pcid, "[pc], finish restore ok");
        ErrCode::ERR_OK
    }

    /// PDB: `Character::SetLevel` (LobbyDaemon 0x32490).
    ///
    /// BUG: 0x32490: the log text has the typo "paramter". The Rust log keeps it. Client sees: same.
    pub fn set_level(&mut self, level: i16) -> bool {
        if level > 0 {
            self.db.level = level;
            tracing::debug!(level, pcid = self.db.pcid, "[pc], set level ok");
            return true;
        }
        tracing::error!(
            level,
            pcid = self.db.pcid,
            "[pc], set level fail; invalid paramter"
        );
        false
    }

    /// PDB: `Character::SetShowcase` (LobbyDaemon 0x32510).
    ///
    /// LIFT: the C++ grows the buffer and keeps it. The `Vec` holds the new bytes.
    pub fn set_showcase(&mut self, showcase: &[u8]) -> bool {
        if is_valid_showcase(showcase) {
            self.db.showcase.clear();
            self.db.showcase.extend_from_slice(showcase);
            tracing::debug!(
                size = showcase.len(),
                pcid = self.db.pcid,
                "[pc], set showcase ok"
            );
            return true;
        }
        tracing::error!(
            size = showcase.len(),
            pcid = self.db.pcid,
            "[pc], set showcase fail; invalid parameter"
        );
        false
    }

    /// PDB: `Character::SetSlotId` (LobbyDaemon 0x328f0).
    pub fn set_slot_id(&mut self, slotid: &Id128) {
        self.db.slotid = *slotid;
        tracing::debug!(pcid = self.db.pcid, slot_id = %slotid, "[pc], set slot id ok");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::tests::character;

    const NORMAL: CharacterState = CharacterState::IN_NORMAL;

    fn acb() -> GameAccount {
        GameAccount {
            id: Id128::from_halves(1, 2),
            ..Default::default()
        }
    }

    fn name() -> Vec<u16> {
        "Hong".encode_utf16().collect()
    }

    #[test]
    fn is_playable_gives_each_code() {
        let mut c = character(1, NORMAL);
        assert_eq!(c.is_playable(), ErrCode::ERR_OK);
        c.status.in_service = true;
        assert_eq!(c.is_playable(), ErrCode::ERR_INVALID_STATUS);
        c.status.in_service = false;
        c.status.in_playing = true;
        assert_eq!(c.is_playable(), ErrCode::ERR_INVALID_STATUS);
        c.db.state = CharacterState::IN_WAIT_DELETE;
        assert_eq!(c.is_playable(), ErrCode::ERR_INVALID_STATE);
        c.db.state = CharacterState::IN_TRY_DELETE;
        assert_eq!(c.is_playable(), ErrCode::ERR_STUCK);
        c.db.state = CharacterState::IN_TRY_RESTORE;
        assert_eq!(c.is_playable(), ErrCode::ERR_STUCK);
        c.db.block = true;
        assert_eq!(c.is_playable(), ErrCode::ERR_BLOCKED);
    }

    #[test]
    fn try_creation_checks_state_and_parameters() {
        let slot = Id128::from_halves(5, 6);
        let c = character(0, CharacterState::IN_NORMAL);
        assert_eq!(
            c.try_creation(&acb(), &slot, 1, &name()),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let c = character(0, CharacterState::IN_INVALID);
        assert_eq!(
            c.try_creation(&acb(), &Id128::ZERO, 1, &name()),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert_eq!(
            c.try_creation(&acb(), &slot, 0, &name()),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert!(matches!(
            c.try_creation(&acb(), &slot, 1, &name()),
            Ok(LobbyDbCall::TryCharacterCreation { right: 1, wid: 1, .. })
        ));
    }

    #[test]
    fn try_creation_done_maps_each_dbrtn() {
        let slot = Id128::from_halves(5, 6);
        for (dbrtn, code) in [
            (0, ErrCode::ERR_SYSTEM),
            (1, ErrCode::ERR_DB_ERROR),
            (2, ErrCode::ERR_NAME_IN_USE),
            (3, ErrCode::ERR_LIMITED_NAME),
            (4, ErrCode::ERR_UNKNOWN),
            (-1, ErrCode::ERR_UNKNOWN),
        ] {
            let mut c = character(0, CharacterState::IN_INVALID);
            assert_eq!(c.try_creation_done(&acb(), &slot, 1, &name(), Err(dbrtn)), code);
            assert_eq!(c.db.state, CharacterState::IN_INVALID);
        }
        let mut c = character(0, CharacterState::IN_INVALID);
        assert_eq!(
            c.try_creation_done(&acb(), &slot, 7, &name(), Ok(DbOut::Id(0x99))),
            ErrCode::ERR_OK
        );
        assert_eq!(c.db.pcid, 0x99);
        assert_eq!(c.db.slotid, slot);
        assert_eq!(c.db.belonging_world, 7);
        assert_eq!(c.db.name, CharacterDb::name_units(name()));
        assert_eq!(c.db.state, CharacterState::IN_TRY_CREATE);
    }

    #[test]
    fn finish_creation_checks_parameters_then_state() {
        let mut c = character(1, CharacterState::IN_NORMAL);
        assert_eq!(
            c.finish_creation(-1, 1, 0, false, &[1]),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert_eq!(
            c.finish_creation(0, 0, 0, false, &[1]),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert_eq!(
            c.finish_creation(0, 1, 0, false, &[]),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert_eq!(
            c.finish_creation(0, 1, 0, false, &[0; 513]),
            Err(ErrCode::ERR_INVALID_PARAMETER)
        );
        assert_eq!(
            c.finish_creation(0, 1, 0, false, &[1]),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, CharacterState::IN_TRY_CREATE);
        assert!(c.finish_creation(3, 9, 2, true, &[0; 512]).is_ok());
        assert_eq!((c.db.job, c.db.level, c.db.jumping_character_state), (3, 9, 2));
        assert_eq!(c.db.showcase.len(), 512);
        assert_eq!(c.finish_creation_done(true, Err(5)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.db.state, CharacterState::IN_TRY_CREATE);
        assert_eq!(c.finish_creation_done(true, Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.state, CharacterState::IN_NORMAL);
    }

    #[test]
    fn cancel_creation_keeps_the_state() {
        assert_eq!(
            character(1, NORMAL).cancel_creation(),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let c = character(1, CharacterState::IN_TRY_CREATE);
        assert_eq!(
            c.cancel_creation(),
            Ok(LobbyDbCall::CancelCharacterCreation { pcid: 1 })
        );
        assert_eq!(c.cancel_creation_done(Err(0)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.cancel_creation_done(Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.state, CharacterState::IN_TRY_CREATE);
    }

    #[test]
    fn try_deletion_gives_each_code() {
        let mut c = character(1, NORMAL);
        c.db.block = true;
        assert_eq!(c.try_deletion(), Err(ErrCode::ERR_BLOCKED));
        assert_eq!(
            character(1, CharacterState::IN_TRY_DELETE).try_deletion(),
            Err(ErrCode::ERR_STUCK)
        );
        assert_eq!(
            character(1, CharacterState::IN_TRY_RESTORE).try_deletion(),
            Err(ErrCode::ERR_STUCK)
        );
        assert_eq!(
            character(1, CharacterState::IN_WAIT_DELETE).try_deletion(),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, NORMAL);
        assert!(c.try_deletion().is_ok());
        assert_eq!(c.try_deletion_done(Err(1)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.db.state, NORMAL);
        assert_eq!(c.try_deletion_done(Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.state, CharacterState::IN_TRY_DELETE);
    }

    #[test]
    fn finish_deletion_waits_or_deletes() {
        assert_eq!(
            character(1, NORMAL).finish_deletion(5),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, CharacterState::IN_TRY_DELETE);
        assert_eq!(
            c.finish_deletion(5),
            Ok(LobbyDbCall::FinishCharacterDeletion { pcid: 1, remain: 5 })
        );
        assert_eq!(c.finish_deletion_done(5, Err(2)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.finish_deletion_done(5, Ok(DbOut::Until(777))), ErrCode::ERR_OK);
        assert_eq!(c.db.state, CharacterState::IN_WAIT_DELETE);
        assert_eq!(c.db.deletion_delay_time, 777);
        let mut c = character(1, CharacterState::IN_TRY_DELETE);
        assert_eq!(c.finish_deletion_done(0, Ok(DbOut::Until(777))), ErrCode::ERR_OK);
        assert_eq!(c.db.state, CharacterState::IN_DELETED);
        assert_eq!(c.db.deletion_delay_time, 1_000);
    }

    #[test]
    fn cancel_deletion_goes_back_to_normal() {
        assert_eq!(
            character(1, NORMAL).cancel_deletion(),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, CharacterState::IN_TRY_DELETE);
        assert!(c.cancel_deletion().is_ok());
        assert_eq!(c.cancel_deletion_done(Err(0)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.cancel_deletion_done(Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.state, NORMAL);
    }

    #[test]
    fn try_restore_gives_each_code() {
        assert_eq!(
            character(1, CharacterState::IN_TRY_DELETE).try_restore(),
            Err(ErrCode::ERR_STUCK)
        );
        assert_eq!(
            character(1, CharacterState::IN_TRY_RESTORE).try_restore(),
            Err(ErrCode::ERR_STUCK)
        );
        assert_eq!(
            character(1, NORMAL).try_restore(),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, CharacterState::IN_WAIT_DELETE);
        assert!(c.try_restore().is_ok());
        assert_eq!(c.try_restore_done(Err(3)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.db.deletion_delay_time, 1_000);
        assert_eq!(c.try_restore_done(Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.deletion_delay_time, 0);
        assert_eq!(c.db.state, CharacterState::IN_TRY_RESTORE);
    }

    #[test]
    fn finish_restore_goes_back_to_normal() {
        assert_eq!(
            character(1, NORMAL).finish_restore(),
            Err(ErrCode::ERR_INVALID_STATE)
        );
        let mut c = character(1, CharacterState::IN_TRY_RESTORE);
        assert!(c.finish_restore().is_ok());
        assert_eq!(c.finish_restore_done(Err(3)), ErrCode::ERR_DB_ERROR);
        assert_eq!(c.finish_restore_done(Ok(DbOut::None)), ErrCode::ERR_OK);
        assert_eq!(c.db.state, NORMAL);
    }

    #[test]
    fn setters_check_their_values() {
        let mut c = character(1, NORMAL);
        assert!(!c.set_level(0));
        assert_eq!(c.db.level, 45);
        assert!(c.set_level(2));
        assert_eq!(c.db.level, 2);
        assert!(!c.set_showcase(&[]));
        assert!(!c.set_showcase(&[0; 513]));
        assert_eq!(c.db.showcase, vec![1, 2, 3]);
        assert!(c.set_showcase(&[9]));
        assert_eq!(c.db.showcase, vec![9]);
        let slot = Id128::from_halves(8, 8);
        c.set_slot_id(&slot);
        assert_eq!(c.db.slotid, slot);
    }
}
