//! `RankingReward.cpp` (lift file `rankingreward.cpp`): the start state of the guild ranking result.

use std::collections::BTreeMap;

/// PDB: `RankingResult::ResultState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResultState {
    /// PDB: `RankingResult::RESULT_STATE_NONE` (0).
    #[default]
    None,
    /// PDB: `RankingResult::RESULT_STATE_RECV_TO_RANKING` (1).
    RecvToRanking,
    /// PDB: `RankingResult::RESULT_STATE_RECV_TO_CACHE` (2).
    RecvToCache,
    /// PDB: `RankingResult::RESULT_STATE_TAKEN_REWARD` (3).
    TakenReward,
}

/// PDB: `RankingResult`.
///
/// LIFT: the `SRWLOCK lock` (+0) has no Rust form: one shard owns the state (R4). The map `list` (+8,
/// `RankingResultList`) comes with `DecomposeRankingResult`: its key order (`RankingResultID::operator<`) is not
/// lifted yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RankingResult {
    /// PDB: `RankingResult::resultInfoList` (+40, `RankingResult::ResultInfoList`).
    pub result_info_list: BTreeMap<i64, i64>,
    /// PDB: `RankingResult::state` (+72).
    pub state: ResultState,
    /// PDB: `RankingResult::resultSeasonCount` (+76).
    pub result_season_count: i8,
}

impl RankingResult {
    /// PDB: `RankingResult::RankingResult` (GameDaemon 0x1b2230).
    ///
    /// The state is `RESULT_STATE_NONE`, the season count is 0 and the maps are empty.
    // LIFT: the C++ calls `InitializeSRWLock(&lock)`. The port has no lock (R4).
    pub fn new() -> Self {
        Self {
            result_info_list: BTreeMap::new(),
            state: ResultState::None,
            result_season_count: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking_result_new_values() {
        let r = RankingResult::new();
        assert_eq!(r.state, ResultState::None);
        assert_eq!(r.result_season_count, 0);
        assert!(r.result_info_list.is_empty());
        assert_eq!(RankingResult::default(), r);
    }
}
