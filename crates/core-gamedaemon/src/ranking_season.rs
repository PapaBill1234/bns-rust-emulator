//! `RankingSeason.cpp` and `RankingSeason.h`: the season info copy, the schedule read and the closed season
//! test.

use crate::wide::wcsncpy;

/// PDB: `RankingSeasonInfo` (with no `resultScheduleList`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankingSeasonInfo {
    /// PDB: `RankingSeasonInfo::seasonContentsType`.
    pub season_contents_type: i8,
    /// PDB: `RankingSeasonInfo::seasonContentsScheduleNumber`.
    pub season_contents_schedule_number: i32,
    /// PDB: `RankingSeasonInfo::seasonContentsSeasonName`.
    pub season_contents_season_name: [u16; 71],
    /// PDB: `RankingSeasonInfo::seasonType`.
    pub season_type: i8,
    /// PDB: `RankingSeasonInfo::playerType`.
    pub player_type: i16,
    /// PDB: `RankingSeasonInfo::startTime`.
    pub start_time: i64,
    /// PDB: `RankingSeasonInfo::endTime`.
    pub end_time: i64,
    /// PDB: `RankingSeasonInfo::resultExpirationTime`.
    pub result_expiration_time: i64,
    /// PDB: `RankingSeasonInfo::rewardGroupId`.
    pub reward_group_id: i16,
    /// PDB: `RankingSeasonInfo::defaultRatingScore`.
    pub default_rating_score: i32,
}

impl Default for RankingSeasonInfo {
    fn default() -> Self {
        Self {
            season_contents_type: 0,
            season_contents_schedule_number: 0,
            season_contents_season_name: [0; 71],
            season_type: 0,
            player_type: 0,
            start_time: 0,
            end_time: 0,
            result_expiration_time: 0,
            reward_group_id: 0,
            default_rating_score: 0,
        }
    }
}

impl RankingSeasonInfo {
    /// PDB: `RankingSeasonInfo::CopySeasonInfo` (GameDaemon 0x180910). The result schedule list is not copied.
    pub fn copy_season_info(&mut self, rsi: &Self) {
        self.season_contents_type = rsi.season_contents_type;
        self.season_contents_schedule_number = rsi.season_contents_schedule_number;
        wcsncpy(
            &mut self.season_contents_season_name,
            &rsi.season_contents_season_name,
        );
        self.season_type = rsi.season_type;
        self.player_type = rsi.player_type;
        self.start_time = rsi.start_time;
        self.end_time = rsi.end_time;
        self.result_expiration_time = rsi.result_expiration_time;
        self.reward_group_id = rsi.reward_group_id;
        self.default_rating_score = rsi.default_rating_score;
    }
}

/// PDB: `SeasonContentsSchedule`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonContentsSchedule {
    /// PDB: `SeasonContentsSchedule::seasonContentsType`.
    pub season_contents_type: i8,
    /// PDB: `SeasonContentsSchedule::seasonContentsScheduleNumber`.
    pub season_contents_schedule_number: i32,
    /// PDB: `SeasonContentsSchedule::defaultRatingScore`.
    pub default_rating_score: i32,
    /// PDB: `SeasonContentsSchedule::isCalculationRanking`.
    pub is_calculation_ranking: bool,
    /// PDB: `SeasonContentsSchedule::weeklyScheduleNumber`.
    pub weekly_schedule_number: i8,
    /// PDB: `SeasonContentsSchedule::weeklyClosingTime`.
    pub weekly_closing_time: i64,
    /// PDB: `SeasonContentsSchedule::weeklyEndingTime`.
    pub weekly_ending_time: i64,
}

/// LIFT: the season contents type range check of both functions: 1..=15 and not 2.
// ❓ PDB enumerator names of the range ends and of the value 2.
fn valid_season_contents_type(season_contents_type: i8) -> Option<usize> {
    if season_contents_type <= 0 || season_contents_type >= 16 || season_contents_type == 2 {
        return None;
    }
    usize::try_from(season_contents_type).ok()
}

/// PDB: `RankingSeasonManager` (the schedule table and the closed season flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RankingSeasonManager {
    /// PDB: `RankingSeasonManager::_schedule`, by season contents type. `None` is a null entry.
    pub schedule: [Option<SeasonContentsSchedule>; 16],
    /// PDB: `RankingSeasonManager::_closedSeasonBitFlag`.
    pub closed_season_bit_flag: i64,
}

impl RankingSeasonManager {
    /// PDB: `RankingSeasonManager::GetSeasonContentsSchedule` (GameDaemon 0x1b5e40).
    ///
    /// A valid type with a schedule copies it and gives true.
    pub fn get_season_contents_schedule(
        &self,
        season_contents_type: i8,
        schedule: &mut SeasonContentsSchedule,
    ) -> bool {
        let Some(t) = valid_season_contents_type(season_contents_type) else {
            return false;
        };
        match self.schedule[t] {
            Some(s) => {
                *schedule = s;
                true
            }
            None => false,
        }
    }

    /// PDB: `RankingSeasonManager::isClosedSeason` (GameDaemon 0x1809b0).
    ///
    /// A valid type gives its bit (`type - 1`) of the closed season flag.
    pub fn is_closed_season(&self, season_contents_type: i8) -> bool {
        let Some(t) = valid_season_contents_type(season_contents_type) else {
            return false;
        };
        self.closed_season_bit_flag & (1_i64 << (t - 1)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_season_info_copies_all() {
        let mut src = RankingSeasonInfo {
            season_contents_type: 3,
            season_contents_schedule_number: 4,
            season_type: 1,
            player_type: 2,
            start_time: 10,
            end_time: 20,
            result_expiration_time: 30,
            reward_group_id: 5,
            default_rating_score: 1500,
            ..RankingSeasonInfo::default()
        };
        src.season_contents_season_name[0] = 83;
        let mut dst = RankingSeasonInfo::default();
        dst.season_contents_season_name[1] = 9;
        dst.copy_season_info(&src);
        assert_eq!(dst, src);
    }

    #[test]
    fn schedule_branches() {
        let mut m = RankingSeasonManager::default();
        let s = SeasonContentsSchedule {
            season_contents_type: 3,
            weekly_schedule_number: 2,
            ..Default::default()
        };
        m.schedule[3] = Some(s);
        m.schedule[2] = Some(s);
        let mut out = SeasonContentsSchedule::default();
        assert!(!m.get_season_contents_schedule(4, &mut out));
        assert!(!m.get_season_contents_schedule(2, &mut out));
        assert!(!m.get_season_contents_schedule(0, &mut out));
        assert!(!m.get_season_contents_schedule(16, &mut out));
        assert_eq!(out, SeasonContentsSchedule::default());
        assert!(m.get_season_contents_schedule(3, &mut out));
        assert_eq!(out, s);
    }

    #[test]
    fn closed_season_branches() {
        let m = RankingSeasonManager {
            closed_season_bit_flag: 0b110 | (1 << 14),
            ..Default::default()
        };
        assert!(m.is_closed_season(3));
        assert!(!m.is_closed_season(2));
        assert!(!m.is_closed_season(1));
        assert!(m.is_closed_season(15));
        assert!(!m.is_closed_season(0));
        assert!(!m.is_closed_season(16));
    }
}
