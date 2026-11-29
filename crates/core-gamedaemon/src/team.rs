//! `Team` party getters (C++ `team_cpp_2.cpp`, `team_cpp_3.cpp`).
//!
//! A team holds a fixed number of party slots. A slot can be empty.

/// LIFT: the part of `TeamParty` that the ported getters read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamParty {
    /// PDB `_memberCount`.
    pub member_count: i32,
    /// PDB `_type` (difficulty type).
    pub party_type: i8,
    /// PDB `_challengePartyAttractionKey`.
    pub challenge_party_attraction_key: u64,
    /// PDB `_isPublishedRecruitArenaDungeonMember`.
    pub is_published_recruit_arena_dungeon_member: bool,
}

/// LIFT: the part of `Team` that the ported getters read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Team {
    /// PDB `Id`.
    pub id: u64,
    /// PDB `_partyCapacity`.
    pub party_capacity: i32,
    /// PDB `_parties`. `None` is an empty slot.
    pub parties: Vec<Option<TeamParty>>,
}

impl Team {
    /// The party at `party_index`. C++ checks `partyIndex >= 0 && capacity > partyIndex` and a
    /// non-null slot.
    fn party(&self, party_index: i32) -> Option<&TeamParty> {
        if party_index < 0 || self.party_capacity <= party_index {
            return None;
        }
        let index = usize::try_from(party_index).ok()?;
        self.parties.get(index)?.as_ref()
    }

    /// PDB: `Team::GetPartyChallengePartyAttractionId` (GameDaemon 0x2079e0).
    pub fn get_party_challenge_party_attraction_id(&self, party_index: i32) -> u64 {
        match self.party(party_index) {
            Some(party) => party.challenge_party_attraction_key,
            None => {
                tracing::error!(
                    "[team], get party challenge-party-attraction id failed. cannot find party, id:{:#x}",
                    self.id
                );
                0
            }
        }
    }

    /// PDB: `Team::PartyIsInChallengePartyAttraction` (GameDaemon 0x207a40).
    ///
    /// True when the party has a challenge party attraction key. A bad index or an empty slot logs an error and
    /// gives false.
    pub fn party_is_in_challenge_party_attraction(&self, party_index: i32) -> bool {
        match self.party(party_index) {
            Some(party) => party.challenge_party_attraction_key > 0,
            None => {
                tracing::error!(
                    "[team], is in challenge-party-attraction failed. cannot find party, id:{:#x}",
                    self.id
                );
                false
            }
        }
    }

    /// PDB: `Team::GetPartyDifficultyType` (GameDaemon 0x2062f0).
    pub fn get_party_difficulty_type(&self, party_index: i32) -> i8 {
        self.party(party_index).map_or(0, |party| party.party_type)
    }

    /// PDB: `Team::GetPartyMemberCount` (GameDaemon 0x206320).
    pub fn get_party_member_count(&self, party_index: i32) -> i32 {
        match self.party(party_index) {
            Some(party) => party.member_count,
            None => {
                tracing::error!(
                    "[team], fail to get party member count. cannot find party, id:{:#x}",
                    self.id
                );
                0
            }
        }
    }

    /// PDB: `Team::IsPublishedRecruitArenaDungeonPartyMember` (GameDaemon 0x207cb0).
    pub fn is_published_recruit_arena_dungeon_party_member(&self, party_index: i32) -> bool {
        match self.party(party_index) {
            Some(party) => party.is_published_recruit_arena_dungeon_member,
            None => {
                tracing::error!(
                    "[team], is published recruit arena dungeon party member failed. cannot find party, id:{:#x}",
                    self.id
                );
                false
            }
        }
    }

    /// PDB: `Team::findEmptyPartyIndex` (GameDaemon 0x20e710).
    ///
    /// Returns the first empty slot below the capacity, else -1.
    pub fn find_empty_party_index(&self) -> i32 {
        for index in 0..self.party_capacity.max(0) {
            let slot = usize::try_from(index).ok().and_then(|i| self.parties.get(i));
            if matches!(slot, Some(None) | None) {
                return index;
            }
        }
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Team {
        Team {
            id: 7,
            party_capacity: 2,
            parties: vec![
                Some(TeamParty {
                    member_count: 4,
                    party_type: 3,
                    challenge_party_attraction_key: 99,
                    is_published_recruit_arena_dungeon_member: true,
                }),
                None,
            ],
        }
    }

    #[test]
    fn getters_read_the_party() {
        let t = team();
        assert_eq!(t.get_party_challenge_party_attraction_id(0), 99);
        assert_eq!(t.get_party_difficulty_type(0), 3);
        assert_eq!(t.get_party_member_count(0), 4);
        assert!(t.is_published_recruit_arena_dungeon_party_member(0));
        assert!(t.party_is_in_challenge_party_attraction(0));
        let mut z = team();
        if let Some(Some(p)) = z.parties.get_mut(0) {
            p.challenge_party_attraction_key = 0;
        }
        assert!(!z.party_is_in_challenge_party_attraction(0), "key 0");
    }

    #[test]
    fn getters_fail_on_bad_index_or_empty_slot() {
        let t = team();
        for index in [-1, 1, 2] {
            assert_eq!(t.get_party_challenge_party_attraction_id(index), 0);
            assert_eq!(t.get_party_difficulty_type(index), 0);
            assert_eq!(t.get_party_member_count(index), 0);
            assert!(!t.is_published_recruit_arena_dungeon_party_member(index));
            assert!(!t.party_is_in_challenge_party_attraction(index));
        }
    }

    #[test]
    fn find_empty_party_index_finds_first_empty_slot() {
        assert_eq!(team().find_empty_party_index(), 1);
    }

    #[test]
    fn find_empty_party_index_is_minus_one_when_full() {
        let mut t = team();
        t.parties[1] = Some(TeamParty::default());
        assert_eq!(t.find_empty_party_index(), -1);
    }
}
