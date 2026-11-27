//! The grade service. C++ file: `GradeService.cpp`.
//!
//! LIFT: the C++ `CliSession` owns one `GradeService` (`CliSession::_gradeService`). The Rust `CliSession` does
//! not have the field yet. The callers (`StartCliSessionWlobbyTokenJob`, `Handle_SrvGrade_NotifyScoreChanged`,
//! `LobbyGateChannel::SendStartSessionWithNPTokenOk`) are not ported with grades. Thus each item here is
//! `pub(crate)` with an `expect(dead_code)` (R16).

use std::collections::BTreeMap;

use proto::fragment::FragmentPacket;
use proto::lobby_lobby_gate::{LobbyLobbyGateGradeInfo, LobbyLobbyGateGradeLevelInfo};
use shared::string_util::wtoi;

use crate::cli_session::LobbyError;
use crate::lobby_predefine::CliState;

// LIFT: no PDB name. The free size test in `Grade::FetchGame` (0x53370) is `FreeSize() < 0x1D`.
const GRADE_FETCH_GAME_SIZE: usize = 0x1D;
// LIFT: no PDB name. The free size test in `GradeService::FetchGradeLevel` (0x54400) is `FreeSize() < 0x14`.
const GRADE_LEVEL_FETCH_SIZE: usize = 0x14;

/// PDB: `StsMsgLib::_StsMsgResponseGradeGetLevel`.
///
/// LIFT: only the fields that `GradeService::SetGradeLevel` (0x53750) reads. The NP codec is not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "caller StartCliSessionWlobbyTokenJob::getGradeLevelResponse not ported"
    )
)]
pub(crate) struct StsMsgResponseGradeGetLevel {
    /// PDB: `nLevelId`.
    pub(crate) level_id: i32,
    /// PDB: `nAccumulateGradeScore`.
    pub(crate) accumulate_grade_score: i32,
    /// PDB: `nMinimumLevelScore`.
    pub(crate) minimum_level_score: i32,
    /// PDB: `nMaximumLevelScore`.
    pub(crate) maximum_level_score: i32,
    /// PDB: `nMaximumGradeScore`.
    pub(crate) maximum_grade_score: i32,
}

/// PDB: `StsMsgLib::_StsMsgResponseGradeListAllGrades::_GradeListItem`.
///
/// LIFT: only the fields that `GradeService::SetGradeList` (0x53800) reads. The NP codec is not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "caller StartCliSessionWlobbyTokenJob::listAllGradesResponse not ported"
    )
)]
pub(crate) struct GradeListItem<'a> {
    /// PDB: `nGradeId`.
    pub(crate) grade_id: i32,
    /// PDB: `GameGradeKey` (`wchar_t[51]`), as text.
    pub(crate) game_grade_key: &'a str,
    /// PDB: `bActivation`.
    pub(crate) activation: bool,
    /// PDB: `nGradeCount`.
    pub(crate) grade_count: i32,
    /// PDB: `tTotalEffectiveFrom`.
    pub(crate) total_effective_from: i64,
    /// PDB: `tTotalEffectiveTo`.
    pub(crate) total_effective_to: i64,
}

/// PDB: `StsMsgLib::_StsMsgNotifyGradeNotifyScoreChanged`.
///
/// LIFT: only the fields that `GradeService::ApplyChangedGradeLevel` (0x541f0) reads. The NP codec is not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller Handle_SrvGrade_NotifyScoreChanged not ported")
)]
pub(crate) struct StsMsgNotifyGradeNotifyScoreChanged {
    /// PDB: `nLevelId`.
    pub(crate) level_id: i32,
    /// PDB: `nAccumulateGradeScore`.
    pub(crate) accumulate_grade_score: i32,
    /// PDB: `nMinimumLevelScore`.
    pub(crate) minimum_level_score: i32,
    /// PDB: `nMaximumLevelScore`.
    pub(crate) maximum_level_score: i32,
    /// PDB: `nMaximumGradeScore`.
    pub(crate) maximum_grade_score: i32,
}

/// PDB: `Grade` (sizeof 0x20).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Grade {
    /// PDB: `Grade::_gameGradeKey`.
    pub(crate) game_grade_key: i32,
    /// PDB: `Grade::_gradeId`.
    pub(crate) grade_id: i32,
    /// PDB: `Grade::_activation`.
    pub(crate) activation: bool,
    /// PDB: `Grade::_gradeCount`.
    pub(crate) grade_count: i32,
    /// PDB: `Grade::_effectiveFrom`.
    pub(crate) effective_from: i64,
    /// PDB: `Grade::_effectiveTo`.
    pub(crate) effective_to: i64,
}

impl Grade {
    /// PDB: `Grade::FetchGame` (LobbyDaemon 0x53370).
    ///
    /// Writes the grade into `fp`. It starts a new frame first when the frame has less than 0x1D free bytes.
    ///
    /// LIFT: the C++ tests `fp == nullptr` (`LOBERR_INVALID_PARAMETER`). A Rust reference is never null.
    ///
    /// # Errors
    /// `LOBERR_SYSTEM` if the compose fails.
    pub(crate) fn fetch_game(&self, fp: &mut FragmentPacket) -> Result<(), LobbyError> {
        fp.reserve(GRADE_FETCH_GAME_SIZE);
        fp.compose(&LobbyLobbyGateGradeInfo {
            game_grade_key: self.game_grade_key,
            grade_id: self.grade_id,
            activation: u8::from(self.activation),
            grade_count: self.grade_count,
            effective_from: self.effective_from,
            effective_to: self.effective_to,
        })
        .map_err(|_| LobbyError::LOBERR_SYSTEM)
    }
}

/// PDB: `GradeLevel` (sizeof 0x14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GradeLevel {
    /// PDB: `GradeLevel::level`.
    pub(crate) level: i32,
    /// PDB: `GradeLevel::score`.
    pub(crate) score: i32,
    /// PDB: `GradeLevel::minLevelScore`.
    pub(crate) min_level_score: i32,
    /// PDB: `GradeLevel::maxLevelScore`.
    pub(crate) max_level_score: i32,
    /// PDB: `GradeLevel::maxScore`.
    pub(crate) max_score: i32,
}

/// PDB: `GradeService` (sizeof 0x40).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "owner CliSession::_gradeService not ported")
)]
pub(crate) struct GradeService {
    /// PDB: `GradeService::_revision`.
    pub(crate) revision: u32,
    /// PDB: `GradeService::_gradeLevel`.
    pub(crate) grade_level: GradeLevel,
    /// PDB: `GradeService::_gradeList`. The key is the game grade key.
    ///
    /// LIFT: the C++ map holds `Grade*` values. A failed `Alloc` puts a null value in the map (0x53800). A Rust
    /// allocation does not fail, so the map holds the values.
    pub(crate) grade_list: BTreeMap<i32, Grade>,
    /// PDB: `GradeService::_initGradeLevel`.
    pub(crate) init_grade_level: bool,
    /// PDB: `GradeService::_initGradeList`.
    pub(crate) init_grade_list: bool,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "owner CliSession::_gradeService not ported")
)]
impl GradeService {
    /// PDB: `GradeService::GradeService` (LobbyDaemon 0x53450).
    ///
    /// All values are 0 and false. The grade list is empty.
    pub(crate) fn new() -> Self {
        Self {
            revision: 0,
            grade_level: GradeLevel::default(),
            grade_list: BTreeMap::new(),
            init_grade_level: false,
            init_grade_list: false,
        }
    }

    /// PDB: `GradeService::clearGradeList` (LobbyDaemon 0x535c0).
    ///
    /// LIFT: the C++ frees each `Grade` before it clears the map. Rust drops the values with the map.
    fn clear_grade_list(&mut self) {
        self.grade_list.clear();
    }

    /// PDB: `GradeService::SetGradeLevel` (LobbyDaemon 0x53750).
    ///
    /// Sets the grade level from the NP response, adds 1 to the revision and marks the level as set.
    ///
    /// LIFT: the C++ gets the owner `CliSession*` only for the log (0 for a null session). The Rust function gets
    /// the two log values, so that the session can own the service.
    pub(crate) fn set_grade_level(
        &mut self,
        cli_key: u64,
        cli_state: CliState,
        level: &StsMsgResponseGradeGetLevel,
    ) -> bool {
        self.grade_level = GradeLevel {
            level: level.level_id,
            score: level.accumulate_grade_score,
            min_level_score: level.minimum_level_score,
            max_level_score: level.maximum_level_score,
            max_score: level.maximum_grade_score,
        };
        // PARITY: the C++ revision is an `unsigned int` and wraps.
        self.revision = self.revision.wrapping_add(1);
        self.init_grade_level = true;
        tracing::debug!(
            cli_key,
            cli_state = %cli_state,
            level = level.level_id,
            score = level.accumulate_grade_score,
            "[grade], set grade level"
        );
        true
    }

    /// PDB: `GradeService::SetGradeList` (LobbyDaemon 0x53800).
    ///
    /// Clears the grade list and fills it from the NP response. An item with a game grade key of 0 or less is
    /// not added. Adds 1 to the revision and marks the list as set.
    ///
    /// LIFT: the log values are parameters, as in [`Self::set_grade_level`].
    pub(crate) fn set_grade_list(
        &mut self,
        cli_key: u64,
        cli_state: CliState,
        grade_list: &[GradeListItem<'_>],
    ) -> bool {
        self.clear_grade_list();
        for item in grade_list {
            let game_grade_key = wtoi(item.game_grade_key);
            if game_grade_key > 0 {
                let grade = Grade {
                    game_grade_key,
                    grade_id: item.grade_id,
                    activation: item.activation,
                    grade_count: item.grade_count,
                    effective_from: item.total_effective_from,
                    effective_to: item.total_effective_to,
                };
                // BUG(fixed): 0x53800: a second item with the same game grade key leaks the new `Grade`. Fix: no
                // leak. The map keeps the first grade, as in the C++ (`std::map::insert`). Client sees: same.
                self.grade_list.entry(game_grade_key).or_insert(grade);
            } else {
                tracing::error!(
                    cli_key,
                    cli_state = %cli_state,
                    grade_id = item.grade_id,
                    "[grade], set grade exception; invalid game-grade-key"
                );
            }
        }
        // PARITY: the C++ revision is an `unsigned int` and wraps.
        self.revision = self.revision.wrapping_add(1);
        self.init_grade_list = true;
        tracing::debug!(
            cli_key,
            cli_state = %cli_state,
            grade_list_count = grade_list.len(),
            "[grade], set grade list ok"
        );
        true
    }

    /// PDB: `GradeService::ApplyChangedGradeLevel` (LobbyDaemon 0x541f0).
    ///
    /// Sets the grade level from the NP notice and adds 1 to the revision.
    ///
    /// LIFT: the log values are parameters, as in [`Self::set_grade_level`].
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` if the level or the score is less than 0, or if the level and the score do not
    /// change.
    pub(crate) fn apply_changed_grade_level(
        &mut self,
        cli_key: u64,
        cli_state: CliState,
        changed: &StsMsgNotifyGradeNotifyScoreChanged,
    ) -> Result<(), LobbyError> {
        if changed.level_id < 0
            || changed.accumulate_grade_score < 0
            || (self.grade_level.level == changed.level_id
                && self.grade_level.score == changed.accumulate_grade_score)
        {
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        self.grade_level = GradeLevel {
            level: changed.level_id,
            score: changed.accumulate_grade_score,
            min_level_score: changed.minimum_level_score,
            max_level_score: changed.maximum_level_score,
            max_score: changed.maximum_grade_score,
        };
        // PARITY: the C++ revision is an `unsigned int` and wraps.
        self.revision = self.revision.wrapping_add(1);
        tracing::debug!(
            revision = self.revision,
            cli_key,
            cli_state = %cli_state,
            level_id = changed.level_id,
            accumulate_grade_score = changed.accumulate_grade_score,
            minimum_level_score = changed.minimum_level_score,
            maximum_level_score = changed.maximum_level_score,
            maximum_grade_score = changed.maximum_grade_score,
            "[grade], grade level info updated"
        );
        Ok(())
    }

    /// PDB: `GradeService::FetchGradeLevel` (LobbyDaemon 0x54400).
    ///
    /// Writes the grade level into `fp`. It starts a new frame first when the frame has less than 0x14 free
    /// bytes.
    ///
    /// LIFT: the C++ tests `fp == nullptr` (`LOBERR_INVALID_PARAMETER`). A Rust reference is never null.
    ///
    /// # Errors
    /// `LOBERR_SYSTEM` if the compose fails.
    pub(crate) fn fetch_grade_level(&self, fp: &mut FragmentPacket) -> Result<(), LobbyError> {
        fp.reserve(GRADE_LEVEL_FETCH_SIZE);
        fp.compose(&LobbyLobbyGateGradeLevelInfo {
            level: self.grade_level.level,
            score: self.grade_level.score,
            min_level_score: self.grade_level.min_level_score,
            max_level_score: self.grade_level.max_level_score,
            max_grade_score: self.grade_level.max_score,
        })
        .map_err(|_| LobbyError::LOBERR_SYSTEM)
    }

    /// PDB: `GradeService::FetchGameGradeList` (LobbyDaemon 0x544d0).
    ///
    /// Writes one repeat block into `fp`: each valid grade, in the order of the game grade key. A grade is valid
    /// when its key, its id and its count are more than 0, and it is not activated or it ends at `now` or later.
    /// `now` is `_time64(nullptr)` (`cx.wall`).
    ///
    /// LIFT: the C++ tests `fp == nullptr` (`LOBERR_INVALID_PARAMETER`). A Rust reference is never null.
    ///
    /// # Errors
    /// `LOBERR_SYSTEM` if the Rust `FragmentPacket` cannot open, count or close the repeat block. The C++ has
    /// no such fail path.
    pub(crate) fn fetch_game_grade_list(&self, fp: &mut FragmentPacket, now: i64) -> Result<(), LobbyError> {
        fp.start_repeat().map_err(|_| LobbyError::LOBERR_SYSTEM)?;
        for grade in self.grade_list.values() {
            if grade.game_grade_key > 0
                && grade.grade_id > 0
                && grade.grade_count > 0
                && (!grade.activation || grade.effective_to >= now)
            {
                // PARITY: the C++ ignores the result of `Grade::FetchGame` and counts the grade.
                let _ = grade.fetch_game(fp);
                fp.inc_repeat_count().map_err(|_| LobbyError::LOBERR_SYSTEM)?;
            }
        }
        fp.pop_repeat_count().map_err(|_| LobbyError::LOBERR_SYSTEM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::lobby_lobby_gate::LobbyLobbyGateStartSessionWithLobbyTokenOkQuota;

    const CMD: u16 = 0x10;

    fn grade(game_grade_key: i32, activation: bool, effective_to: i64) -> Grade {
        Grade {
            game_grade_key,
            grade_id: 7,
            activation,
            grade_count: 1,
            effective_from: 0x10,
            effective_to,
        }
    }

    /// The bytes of one grade, from the format `"iiQiqq"`.
    fn grade_bytes(g: &Grade) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&g.game_grade_key.to_le_bytes());
        out.extend_from_slice(&g.grade_id.to_le_bytes());
        out.push(u8::from(g.activation));
        out.extend_from_slice(&g.grade_count.to_le_bytes());
        out.extend_from_slice(&g.effective_from.to_le_bytes());
        out.extend_from_slice(&g.effective_to.to_le_bytes());
        out
    }

    /// One frame: command, size marker, payload.
    fn single_frame(payload: &[u8]) -> Vec<u8> {
        let mut out = CMD.to_le_bytes().to_vec();
        out.extend_from_slice(&i32::try_from(payload.len()).unwrap().to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn frames(fp: &mut FragmentPacket) -> Vec<Vec<u8>> {
        fp.frames().unwrap().map(<[u8]>::to_vec).collect()
    }

    fn item(game_grade_key: &str, grade_id: i32) -> GradeListItem<'_> {
        GradeListItem {
            grade_id,
            game_grade_key,
            activation: true,
            grade_count: 2,
            total_effective_from: 100,
            total_effective_to: 200,
        }
    }

    fn score_changed(level_id: i32, accumulate_grade_score: i32) -> StsMsgNotifyGradeNotifyScoreChanged {
        StsMsgNotifyGradeNotifyScoreChanged {
            level_id,
            accumulate_grade_score,
            minimum_level_score: 10,
            maximum_level_score: 20,
            maximum_grade_score: 30,
        }
    }

    #[test]
    fn new_is_empty() {
        let gs = GradeService::new();
        assert_eq!(gs, GradeService::default());
        assert_eq!(gs.revision, 0);
        assert!(gs.grade_list.is_empty());
        assert!(!gs.init_grade_level && !gs.init_grade_list);
    }

    #[test]
    fn fetch_game_writes_the_grade() {
        let g = Grade {
            game_grade_key: 0x0403_0201,
            grade_id: 0x0807_0605,
            activation: true,
            grade_count: 0x0C0B_0A09,
            effective_from: 0x1413_1211_100F_0E0D,
            effective_to: 0x1C1B_1A19_1817_1615,
        };
        let mut fp = FragmentPacket::new(CMD);
        assert_eq!(g.fetch_game(&mut fp), Ok(()));
        let payload = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x01, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
            0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C,
        ];
        assert_eq!(frames(&mut fp), [single_frame(&payload)]);
    }

    #[test]
    fn fetch_game_starts_a_new_frame_below_0x1d_free_bytes() {
        let g = grade(1, false, 0);
        let mut fp = FragmentPacket::new(CMD);
        fp.allocate();
        // Fill the frame up to 0x1C free bytes with 4-byte records.
        while fp.free_size() >= 0x1C + 4 {
            fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
                remain_jumping_character_creation_quota: 0,
            })
            .unwrap();
        }
        assert_eq!(fp.free_size(), 0x1C);
        assert_eq!(g.fetch_game(&mut fp), Ok(()));
        assert_eq!(fp.frame_count(), 2);
        assert_eq!(fp.free_size(), proto::fragment::MAX_FRAGMENT_PAYLOAD - 0x1D);
    }

    #[test]
    fn set_grade_level_sets_level_and_revision() {
        let mut gs = GradeService::new();
        let level = StsMsgResponseGradeGetLevel {
            level_id: 3,
            accumulate_grade_score: 40,
            minimum_level_score: 30,
            maximum_level_score: 50,
            maximum_grade_score: 90,
        };
        assert!(gs.set_grade_level(0x77, CliState::S2_0, &level));
        assert_eq!(
            gs.grade_level,
            GradeLevel {
                level: 3,
                score: 40,
                min_level_score: 30,
                max_level_score: 50,
                max_score: 90,
            }
        );
        assert_eq!(gs.revision, 1);
        assert!(gs.init_grade_level);
        assert!(!gs.init_grade_list);
    }

    #[test]
    fn set_grade_level_revision_wraps() {
        let mut gs = GradeService::new();
        gs.revision = u32::MAX;
        assert!(gs.set_grade_level(0, CliState(0), &StsMsgResponseGradeGetLevel::default()));
        assert_eq!(gs.revision, 0);
    }

    #[test]
    fn set_grade_list_adds_valid_items() {
        let mut gs = GradeService::new();
        gs.grade_list.insert(99, grade(99, false, 0));
        assert!(gs.set_grade_list(0x77, CliState::S2_0, &[item("12", 5), item(" 3x", 6)]));
        let expected = BTreeMap::from([
            (
                3,
                Grade {
                    game_grade_key: 3,
                    grade_id: 6,
                    activation: true,
                    grade_count: 2,
                    effective_from: 100,
                    effective_to: 200,
                },
            ),
            (
                12,
                Grade {
                    game_grade_key: 12,
                    grade_id: 5,
                    activation: true,
                    grade_count: 2,
                    effective_from: 100,
                    effective_to: 200,
                },
            ),
        ]);
        // The old grade 99 is gone.
        assert_eq!(gs.grade_list, expected);
        assert_eq!(gs.revision, 1);
        assert!(gs.init_grade_list);
        assert!(!gs.init_grade_level);
    }

    #[test]
    fn set_grade_list_skips_invalid_game_grade_key() {
        let mut gs = GradeService::new();
        assert!(gs.set_grade_list(
            0x77,
            CliState::S2_0,
            &[item("0", 1), item("-4", 2), item("abc", 3)]
        ));
        assert!(gs.grade_list.is_empty());
        assert_eq!(gs.revision, 1);
        assert!(gs.init_grade_list);
    }

    #[test]
    fn set_grade_list_duplicate_key_keeps_first() {
        let mut gs = GradeService::new();
        assert!(gs.set_grade_list(0, CliState(0), &[item("8", 1), item("8", 2)]));
        assert_eq!(gs.grade_list.len(), 1);
        assert_eq!(gs.grade_list.get(&8).map(|g| g.grade_id), Some(1));
    }

    #[test]
    fn set_grade_list_empty_clears() {
        let mut gs = GradeService::new();
        gs.grade_list.insert(1, grade(1, false, 0));
        assert!(gs.set_grade_list(0, CliState(0), &[]));
        assert!(gs.grade_list.is_empty());
        assert_eq!(gs.revision, 1);
    }

    #[test]
    fn apply_changed_grade_level_ok() {
        let mut gs = GradeService::new();
        gs.grade_level.level = 1;
        gs.grade_level.score = 5;
        assert_eq!(
            gs.apply_changed_grade_level(0x77, CliState::S2_0, &score_changed(1, 6)),
            Ok(())
        );
        assert_eq!(
            gs.grade_level,
            GradeLevel {
                level: 1,
                score: 6,
                min_level_score: 10,
                max_level_score: 20,
                max_score: 30,
            }
        );
        assert_eq!(gs.revision, 1);
        // The C++ function does not set `_initGradeLevel`.
        assert!(!gs.init_grade_level);
    }

    #[test]
    fn apply_changed_grade_level_level_change_only_is_ok() {
        let mut gs = GradeService::new();
        gs.grade_level.level = 1;
        gs.grade_level.score = 5;
        assert_eq!(
            gs.apply_changed_grade_level(0, CliState(0), &score_changed(2, 5)),
            Ok(())
        );
        assert_eq!(gs.grade_level.level, 2);
    }

    #[test]
    fn apply_changed_grade_level_invalid_parameter() {
        for changed in [score_changed(-1, 6), score_changed(1, -1), score_changed(1, 5)] {
            let mut gs = GradeService::new();
            gs.grade_level.level = 1;
            gs.grade_level.score = 5;
            let before = gs.clone();
            assert_eq!(
                gs.apply_changed_grade_level(0, CliState(0), &changed),
                Err(LobbyError::LOBERR_INVALID_PARAMETER),
                "{changed:?}"
            );
            assert_eq!(gs, before);
        }
    }

    #[test]
    fn fetch_grade_level_writes_the_level() {
        let mut gs = GradeService::new();
        gs.grade_level = GradeLevel {
            level: 0x0403_0201,
            score: 0x0807_0605,
            min_level_score: 0x0C0B_0A09,
            max_level_score: 0x100F_0E0D,
            max_score: 0x1413_1211,
        };
        let mut fp = FragmentPacket::new(CMD);
        assert_eq!(gs.fetch_grade_level(&mut fp), Ok(()));
        let payload: Vec<u8> = (1..=0x14).collect();
        assert_eq!(frames(&mut fp), [single_frame(&payload)]);
    }

    #[test]
    fn fetch_game_grade_list_empty() {
        let gs = GradeService::new();
        let mut fp = FragmentPacket::new(CMD);
        assert_eq!(gs.fetch_game_grade_list(&mut fp, 1000), Ok(()));
        assert_eq!(frames(&mut fp), [single_frame(&[0, 0])]);
    }

    #[test]
    fn fetch_game_grade_list_writes_valid_grades_in_key_order() {
        let now = 1000;
        let mut gs = GradeService::new();
        let not_activated_old = grade(9, false, 1);
        let activated_ends_now = grade(2, true, now);
        let activated_ended = grade(3, true, now - 1);
        let zero_key = grade(0, false, now);
        let zero_id = Grade {
            grade_id: 0,
            ..grade(4, false, now)
        };
        let zero_count = Grade {
            grade_count: 0,
            ..grade(5, false, now)
        };
        for g in [
            not_activated_old,
            activated_ends_now,
            activated_ended,
            zero_id,
            zero_count,
        ] {
            gs.grade_list.insert(g.game_grade_key, g);
        }
        // A map key that is valid with a grade key that is not valid.
        gs.grade_list.insert(6, zero_key);
        let mut fp = FragmentPacket::new(CMD);
        assert_eq!(gs.fetch_game_grade_list(&mut fp, now), Ok(()));
        let mut payload = vec![2, 0];
        payload.extend(grade_bytes(&activated_ends_now));
        payload.extend(grade_bytes(&not_activated_old));
        assert_eq!(frames(&mut fp), [single_frame(&payload)]);
    }
}
