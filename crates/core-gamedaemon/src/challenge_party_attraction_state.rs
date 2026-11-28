//! `ChallengePartyAttractionState.h` (lift file `challengepartyattractionstate_h.cpp`): the challenge party
//! attraction state.

/// PDB: `ChallengePartyAttractionState`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengePartyAttractionState {
    /// PDB: `ChallengePartyAttractionState::_attractionOption` (+16).
    pub attraction_option: i8,
}

impl ChallengePartyAttractionState {
    /// PDB: `ChallengePartyAttractionState::GetTypeName` (GameDaemon 0x35f30).
    pub fn get_type_name(&self) -> &'static str {
        "ChallengeParty"
    }

    /// PDB: `ChallengePartyAttractionState::SetAttractionOption` (GameDaemon 0x35f40).
    pub fn set_attraction_option(&mut self, use_: i8) {
        self.attraction_option = use_;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(
            ChallengePartyAttractionState::default().get_type_name(),
            "ChallengeParty"
        );
    }

    #[test]
    fn set_attraction_option_stores_value() {
        let mut s = ChallengePartyAttractionState::default();
        s.set_attraction_option(3);
        assert_eq!(s.attraction_option, 3);
    }
}
