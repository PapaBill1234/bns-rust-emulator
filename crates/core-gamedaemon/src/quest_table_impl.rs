//! `QuestTableImpl.cpp` and `QuestTableImpl.h` (lift files `questtableimpl_cpp.cpp` and `questtableimpl_h.cpp`):
//! the quest table getters.
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold one class, thus they share this
//! module. The loader functions are in `quest_table_load` (a new module keeps this file small).

use crate::el_reader_impl::DrEl;

/// PDB: `QuestTableImpl`.
///
/// LIFT: the type is generic over the quest type `Q`, because `Quest` is not ported yet. The C++ keeps two
/// arrays of `Quest *`. A `None` array is a null pointer. A `None` entry is a null `Quest *`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestTableImpl<Q> {
    /// PDB: `QuestTableImpl::_maxQuestId` (+8).
    pub max_quest_id: u16,
    /// PDB: `QuestTableImpl::_questListSize` (+10).
    pub quest_list_size: u16,
    /// PDB: `QuestTableImpl::_questArray` (+16). Index `questId - 1`.
    pub quest_array: Option<Vec<Option<Q>>>,
    /// PDB: `QuestTableImpl::_questListArray` (+24).
    pub quest_list_array: Option<Vec<Q>>,
    /// PDB: `QuestTableImpl::_el` (+32). The header that the loaders read last.
    pub el: DrEl,
}

impl<Q> Default for QuestTableImpl<Q> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Q> QuestTableImpl<Q> {
    /// PDB: `QuestTableImpl::QuestTableImpl` (GameDaemon 0x6fa2f0). The counts are 0 and the arrays are null.
    pub fn new() -> Self {
        Self {
            max_quest_id: 0,
            quest_list_size: 0,
            quest_array: None,
            quest_list_array: None,
            el: DrEl::default(),
        }
    }

    /// PDB: `QuestTableImpl::GetMaxQuestId` (GameDaemon 0x6f86e0).
    pub fn get_max_quest_id(&self) -> u16 {
        self.max_quest_id
    }

    /// PDB: `QuestTableImpl::GetMaxQuestNum` (GameDaemon 0x6f8700).
    pub fn get_max_quest_num(&self) -> u16 {
        self.quest_list_size
    }

    /// PDB: `QuestTableImpl::GetQuest` (GameDaemon 0x6f86a0).
    ///
    /// A null array or an id out of 1 to `max_quest_id` gives `None`. Else it gives the entry `quest_id - 1`.
    /// LIFT: an entry after the end of the `Vec` also gives `None` (R3).
    pub fn get_quest(&self, quest_id: u16) -> Option<&Q> {
        let array = self.quest_array.as_ref()?;
        if !(1..=self.max_quest_id).contains(&quest_id) {
            return None;
        }
        array.get(usize::from(quest_id - 1))?.as_ref()
    }

    /// PDB: `QuestTableImpl::GetQuestByIndex` (GameDaemon 0x6f86f0).
    ///
    /// LIFT: the C++ has no null check and no bound check. The port gives `None` for a null array, a negative
    /// index or an index after the end (R3).
    pub fn get_quest_by_index(&self, i: i32) -> Option<&Q> {
        let index = usize::try_from(i).ok()?;
        self.quest_list_array.as_ref()?.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> QuestTableImpl<u32> {
        QuestTableImpl {
            max_quest_id: 3,
            quest_list_size: 2,
            quest_array: Some(vec![Some(10), None, Some(30)]),
            quest_list_array: Some(vec![10, 30]),
            el: DrEl::default(),
        }
    }

    #[test]
    fn quest_table_impl_new_is_empty() {
        let t = QuestTableImpl::<u32>::new();
        assert_eq!(t.get_max_quest_id(), 0);
        assert_eq!(t.get_max_quest_num(), 0);
        assert_eq!(t.quest_array, None);
        assert_eq!(t.quest_list_array, None);
        assert_eq!(t, QuestTableImpl::default());
    }

    #[test]
    fn get_max_quest_id_and_num() {
        let t = table();
        assert_eq!(t.get_max_quest_id(), 3);
        assert_eq!(t.get_max_quest_num(), 2);
    }

    #[test]
    fn get_quest_null_array() {
        let t = QuestTableImpl::<u32> {
            max_quest_id: 3,
            ..QuestTableImpl::new()
        };
        assert_eq!(t.get_quest(1), None);
    }

    #[test]
    fn get_quest_out_of_range() {
        let t = table();
        assert_eq!(t.get_quest(0), None);
        assert_eq!(t.get_quest(4), None);
    }

    #[test]
    fn get_quest_in_range() {
        let t = table();
        assert_eq!(t.get_quest(1), Some(&10));
        assert_eq!(t.get_quest(2), None);
        assert_eq!(t.get_quest(3), Some(&30));
    }

    #[test]
    fn get_quest_short_array() {
        let t = QuestTableImpl {
            max_quest_id: 5,
            quest_array: Some(vec![Some(1u32)]),
            ..QuestTableImpl::new()
        };
        assert_eq!(t.get_quest(5), None);
    }

    #[test]
    fn get_quest_by_index_values() {
        let t = table();
        assert_eq!(t.get_quest_by_index(0), Some(&10));
        assert_eq!(t.get_quest_by_index(1), Some(&30));
        assert_eq!(t.get_quest_by_index(2), None);
        assert_eq!(t.get_quest_by_index(-1), None);
        assert_eq!(QuestTableImpl::<u32>::new().get_quest_by_index(0), None);
    }
}
