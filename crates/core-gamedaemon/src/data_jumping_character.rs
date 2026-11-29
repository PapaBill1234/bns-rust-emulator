//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_1.cpp`): the data of the jumping character.

/// The slots of each jumping character array (the job index 0 is not used, 1 to 14 are the jobs).
pub const JUMPING_JOB_SLOTS: usize = 15;
/// The `short` entries of the quest list of one job (64002 bytes of the original).
const JUMPING_QUEST_LIST_LEN: usize = 32001;
/// The `short` entries of the teleport list of one job (20000 bytes of the original).
const JUMPING_TELEPORT_LIST_LEN: usize = 10000;
/// The tutorial zones of one job.
pub const JUMPING_TUTORIAL_ZONES_PER_JOB: usize = 12;

/// PDB: `Data::JumpingCharacterData`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JumpingCharacterData {
    /// PDB: `Data::JumpingCharacterData::_jumpingQuests` (+0). One quest id list for each job. A job that has
    /// no list (the slot 0) has an empty `Vec`.
    pub jumping_quests: [Vec<i16>; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingQuestCount` (+0x78).
    pub jumping_quest_count: [i32; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingTeleports` (+0xB8).
    pub jumping_teleports: [Vec<i16>; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingTeleportCount` (+0x130).
    pub jumping_teleport_count: [i32; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingCharacter` (+0x170). The key of the record of each job.
    // LIFT: the C++ holds a pointer to `Data::JumpingCharacterRecord`. The port holds the table key.
    pub jumping_character: [Option<u64>; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingTutorialZones` (+0x1E8).
    pub jumping_tutorial_zones: [[u32; JUMPING_TUTORIAL_ZONES_PER_JOB]; JUMPING_JOB_SLOTS],
    /// PDB: `Data::JumpingCharacterData::_jumpingTutorialZoneCount` (+0x4B8).
    pub jumping_tutorial_zone_count: [i32; JUMPING_JOB_SLOTS],
}

impl JumpingCharacterData {
    /// PDB: `Data::JumpingCharacterData::JumpingCharacterData` (GameDaemon 0x617320).
    ///
    /// Zeroes all members. Then it allocates a zero filled quest list (32001 entries) and a teleport list
    /// (10000 entries) for each job 1 to 14.
    pub fn new() -> Self {
        let mut data = Self::default();
        for job in 1..JUMPING_JOB_SLOTS {
            if let Some(quests) = data.jumping_quests.get_mut(job) {
                *quests = vec![0; JUMPING_QUEST_LIST_LEN];
            }
            if let Some(teleports) = data.jumping_teleports.get_mut(job) {
                *teleports = vec![0; JUMPING_TELEPORT_LIST_LEN];
            }
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constructor_allocates_the_lists_of_the_jobs_1_to_14() {
        let data = JumpingCharacterData::new();
        assert!(data.jumping_quests[0].is_empty());
        assert!(data.jumping_teleports[0].is_empty());
        for job in 1..JUMPING_JOB_SLOTS {
            assert_eq!(data.jumping_quests[job].len(), 32001);
            assert_eq!(data.jumping_teleports[job].len(), 10000);
        }
        assert_eq!(data.jumping_quest_count, [0; JUMPING_JOB_SLOTS]);
        assert_eq!(data.jumping_character, [None; JUMPING_JOB_SLOTS]);
    }
}
