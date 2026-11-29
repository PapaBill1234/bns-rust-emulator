//! `QuestJournal.cpp` and `QuestJournal.h` (lift file `questjournal_h.cpp`): the case type test, the removal of
//! the leave zone rollback and attraction quests and the open quest search.

/// PDB: `QuestJournal` (the two index lists).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestJournalIndexes {
    /// PDB: `QuestJournal::_attractionQuestCount`.
    pub attraction_quest_count: i16,
    /// PDB: `QuestJournal::_leaveZoneRollbackCount`.
    pub leave_zone_rollback_count: i16,
    /// PDB: `QuestJournal::_leaveZoneRollbackQuestIdxs`.
    pub leave_zone_rollback_quest_idxs: [i32; 3],
    /// PDB: `QuestJournal::_attractionQuestIdxs`.
    pub attraction_quest_idxs: [i32; 5],
}

/// LIFT: the number of entries of `QuestJournal::_openQuests` (PDB `OpenQuest * [67]`).
pub const OPEN_QUEST_COUNT: usize = 0x43;

/// PDB: `QuestJournal` (the open quests).
// LIFT: each entry is the quest id of the open quest (`_questData->_questRecord[1].subtype`). `None` is a null
// entry. A short `Vec` stands for null entries at the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestJournalOpenQuests {
    /// PDB: `QuestJournal::_openQuests` (+0x20).
    pub open_quests: Vec<Option<u16>>,
}

impl QuestJournalOpenQuests {
    /// PDB: `QuestJournal::findQuestIndex` (GameDaemon 0x454d70).
    ///
    /// The index of the first of the 67 open quests with the quest id, or -1.
    pub fn find_quest_index(&self, quest_id: u16) -> i32 {
        self.open_quests
            .iter()
            .take(OPEN_QUEST_COUNT)
            .position(|q| *q == Some(quest_id))
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1)
    }
}

/// LIFT: the count as a slice length (no negative and not past the array).
fn used(count: i16, len: usize) -> usize {
    usize::try_from(count).unwrap_or(0).min(len)
}

impl QuestJournalIndexes {
    /// PDB: `QuestJournal::RemoveLeaveZoneRollbackQuestIndex` (GameDaemon 0x581080).
    ///
    /// The first match takes the last entry and the count goes down. The result is always true.
    pub fn remove_leave_zone_rollback_quest_index(&mut self, quest_index: i32) -> bool {
        let n = used(
            self.leave_zone_rollback_count,
            self.leave_zone_rollback_quest_idxs.len(),
        );
        if let Some(i) = self.leave_zone_rollback_quest_idxs[..n]
            .iter()
            .position(|&q| q == quest_index)
        {
            if i + 1 < n {
                self.leave_zone_rollback_quest_idxs[i] = self.leave_zone_rollback_quest_idxs[n - 1];
            }
            self.leave_zone_rollback_count -= 1;
        }
        true
    }

    /// PDB: `QuestJournal::removeAttrationQuest` (GameDaemon 0x583ce0).
    ///
    /// The last match (the search goes back) takes the last entry and the count goes down. The result is always
    /// true.
    pub fn remove_attration_quest(&mut self, quest_index: i32) -> bool {
        let n = used(self.attraction_quest_count, self.attraction_quest_idxs.len());
        if let Some(i) = self.attraction_quest_idxs[..n]
            .iter()
            .rposition(|&q| q == quest_index)
        {
            if i + 1 < n {
                self.attraction_quest_idxs[i] = self.attraction_quest_idxs[n - 1];
            }
            self.attraction_quest_count -= 1;
        }
        true
    }
}

/// PDB: `QuestJournal::isScriptableCase` (GameDaemon 0x5730a0).
// ❓ PDB enumerator names of the case types are not looked up.
pub fn quest_journal_is_scriptable_case(case_type: i16) -> bool {
    matches!(case_type, 0 | 3 | 4 | 5 | 6 | 8 | 10 | 11 | 17 | 18)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_quest_index_branches() {
        let mut j = QuestJournalOpenQuests {
            open_quests: vec![None, Some(5), Some(9)],
        };
        assert_eq!(j.find_quest_index(9), 2);
        assert_eq!(j.find_quest_index(4), -1);
        j.open_quests = vec![None; 70];
        j.open_quests[66] = Some(4);
        j.open_quests[67] = Some(8);
        assert_eq!(j.find_quest_index(4), 66, "the last slot");
        assert_eq!(j.find_quest_index(8), -1, "past the array");
    }

    #[test]
    fn remove_leave_zone_rollback_branches() {
        let mut q = QuestJournalIndexes {
            leave_zone_rollback_count: 3,
            leave_zone_rollback_quest_idxs: [7, 8, 9],
            ..QuestJournalIndexes::default()
        };
        assert!(q.remove_leave_zone_rollback_quest_index(5));
        assert_eq!(q.leave_zone_rollback_count, 3);
        assert!(q.remove_leave_zone_rollback_quest_index(7));
        assert_eq!(
            (q.leave_zone_rollback_count, q.leave_zone_rollback_quest_idxs),
            (2, [9, 8, 9])
        );
        assert!(q.remove_leave_zone_rollback_quest_index(8));
        assert_eq!(
            (q.leave_zone_rollback_count, q.leave_zone_rollback_quest_idxs),
            (1, [9, 8, 9])
        );
    }

    #[test]
    fn remove_attraction_quest_branches() {
        let mut q = QuestJournalIndexes {
            attraction_quest_count: 4,
            attraction_quest_idxs: [1, 2, 1, 3, 0],
            ..QuestJournalIndexes::default()
        };
        assert!(q.remove_attration_quest(6));
        assert_eq!(q.attraction_quest_count, 4);
        assert!(q.remove_attration_quest(1));
        assert_eq!(
            (q.attraction_quest_count, q.attraction_quest_idxs),
            (3, [1, 2, 3, 3, 0])
        );
        assert!(q.remove_attration_quest(3));
        assert_eq!(q.attraction_quest_count, 2);
    }

    #[test]
    fn scriptable_case_types() {
        let got: Vec<i16> = (-1..20)
            .filter(|&c| quest_journal_is_scriptable_case(c))
            .collect();
        assert_eq!(got, [0, 3, 4, 5, 6, 8, 10, 11, 17, 18]);
    }
}
