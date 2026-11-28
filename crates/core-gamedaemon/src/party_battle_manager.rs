//! `PartyBattleSide` member counters and `PartyBattleManager::isSaveGameResult`
//! (C++ `partybattlemanager_cpp.cpp`).

/// LIFT: the part of `PartyBattleSideMember` (size 0x1F0) that the ported fns use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleSideMember {
    /// PDB `pcInfo._pcId`.
    pub pc_id: u64,
    /// PDB `state`. 0 is an empty member.
    pub state: i8,
    /// PDB `straightKillCount`.
    pub straight_kill_count: i16,
    /// PDB `deathCount`.
    pub death_count: i16,
    /// PDB `occupationCount`.
    pub occupation_count: i16,
    /// PDB `manipulationCount`.
    pub manipulation_count: i16,
}

/// PDB `PartyBattleSide` (size 0x30).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleSide {
    /// PDB `_combatSide`.
    pub combat_side: i8,
    /// PDB `_worldId`.
    pub world_id: i16,
    /// PDB `_memberCapacity`.
    pub member_capacity: i16,
    /// PDB `_member`. LIFT: a Vec in place of the raw array. `member_count` stays the bound.
    pub member: Vec<PartyBattleSideMember>,
    /// PDB `_memberCount`.
    pub member_count: i16,
    /// PDB `_ratingScore`.
    pub rating_score: i32,
    /// PDB `_totalRatingScore`.
    pub total_rating_score: i32,
    /// PDB `_maxRatingScore`.
    pub max_rating_score: i32,
    /// PDB `_guildId`.
    pub guild_id: u64,
    /// PDB `_goalInCount`.
    pub goal_in_count: i16,
    /// PDB `_consecutiveGoalInCount`.
    pub consecutive_goal_in_count: i16,
}

impl PartyBattleSide {
    /// PDB: `PartyBattleSide::PartyBattleSide` (GameDaemon 0x181370).
    ///
    /// All fields are 0 and the member list is empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// The members below `_memberCount`.
    fn members_mut(&mut self) -> impl Iterator<Item = &mut PartyBattleSideMember> {
        let count = usize::try_from(self.member_count).unwrap_or(0);
        self.member.iter_mut().take(count)
    }

    /// The member with `pc_id`. A zero id finds nothing.
    fn find_mut(&mut self, pc_id: u64) -> Option<&mut PartyBattleSideMember> {
        if pc_id == 0 {
            return None;
        }
        self.members_mut().find(|m| m.pc_id == pc_id)
    }

    /// PDB: `PartyBattleSide::GetFirstMemberId` (GameDaemon 0x182200).
    pub fn get_first_member_id(&self) -> u64 {
        let count = usize::try_from(self.member_count).unwrap_or(0);
        self.member
            .iter()
            .take(count)
            .find(|m| m.state != 0)
            .map_or(0, |m| m.pc_id)
    }

    /// PDB: `PartyBattleSide::IncreaseDeathCount` (GameDaemon 0x181aa0).
    pub fn increase_death_count(&mut self, victim_id: u64) {
        if let Some(m) = self.find_mut(victim_id) {
            m.death_count = m.death_count.wrapping_add(1);
            m.straight_kill_count = 0;
        }
    }

    /// PDB: `PartyBattleSide::IncreaseOccupationCount` (GameDaemon 0x181b20).
    pub fn increase_occupation_count(&mut self, pc_id: u64) {
        if let Some(m) = self.find_mut(pc_id) {
            m.occupation_count = m.occupation_count.wrapping_add(1);
        }
    }

    /// PDB: `PartyBattleSide::IncreaseManipulationCount` (GameDaemon 0x181b80).
    pub fn increase_manipulation_count(&mut self, pc_id: u64) {
        if let Some(m) = self.find_mut(pc_id) {
            m.manipulation_count = m.manipulation_count.wrapping_add(1);
        }
    }
}

/// LIFT: the part of `PartyBattleManager` that `is_save_game_result` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyBattleManager {
    /// PDB `_isGiveReward`.
    pub is_give_reward: bool,
    /// PDB `_roomInfo._detailRule` (`Data::ArenaMatchingRuleDetailType`).
    pub detail_rule: i32,
}

impl PartyBattleManager {
    /// PDB: `PartyBattleManager::isSaveGameResult` (GameDaemon 0x185b70).
    ///
    /// Detail rules 3, 4 and 5 do not save. // ❓ the rule names of 3..=5 are not known.
    pub fn is_save_game_result(&self) -> bool {
        // PARITY: C++ `(unsigned)(_detailRule - 3) > 2`.
        self.detail_rule.wrapping_sub(3).cast_unsigned() > 2 && self.is_give_reward
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side() -> PartyBattleSide {
        let member = |pc_id, state| PartyBattleSideMember {
            pc_id,
            state,
            straight_kill_count: 5,
            ..Default::default()
        };
        PartyBattleSide {
            member: vec![member(10, 0), member(11, 1), member(12, 1)],
            member_count: 2,
            ..PartyBattleSide::new()
        }
    }

    #[test]
    fn new_is_all_zero() {
        let s = PartyBattleSide::new();
        assert_eq!(s.member_count, 0);
        assert!(s.member.is_empty());
        assert_eq!(s.guild_id, 0);
    }

    #[test]
    fn first_member_id_skips_empty_state() {
        assert_eq!(side().get_first_member_id(), 11);
    }

    #[test]
    fn first_member_id_is_zero_with_no_live_member() {
        let mut s = side();
        s.member_count = 1;
        assert_eq!(s.get_first_member_id(), 0);
    }

    #[test]
    fn death_count_resets_straight_kills() {
        let mut s = side();
        s.increase_death_count(11);
        assert_eq!(s.member[1].death_count, 1);
        assert_eq!(s.member[1].straight_kill_count, 0);
    }

    #[test]
    fn counters_ignore_zero_and_unknown_and_out_of_count_ids() {
        let mut s = side();
        let before = s.clone();
        for id in [0, 99, 12] {
            s.increase_death_count(id);
            s.increase_occupation_count(id);
            s.increase_manipulation_count(id);
        }
        assert_eq!(s, before);
    }

    #[test]
    fn occupation_and_manipulation_count_up() {
        let mut s = side();
        s.increase_occupation_count(10);
        s.increase_manipulation_count(10);
        assert_eq!(s.member[0].occupation_count, 1);
        assert_eq!(s.member[0].manipulation_count, 1);
    }

    #[test]
    fn save_game_result_needs_reward_and_rule_outside_3_to_5() {
        let pbm = |detail_rule, is_give_reward| PartyBattleManager {
            is_give_reward,
            detail_rule,
        };
        assert!(pbm(2, true).is_save_game_result());
        assert!(pbm(6, true).is_save_game_result());
        assert!(!pbm(3, true).is_save_game_result());
        assert!(!pbm(5, true).is_save_game_result());
        assert!(!pbm(6, false).is_save_game_result());
    }
}
