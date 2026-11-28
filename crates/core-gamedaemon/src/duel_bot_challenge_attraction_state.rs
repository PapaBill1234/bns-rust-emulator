//! `DuelBotChallengeAttractionState.h` (lift file `duelbotchallengeattractionstate_h.cpp`): the type name of the
//! duel bot challenge attraction state.

/// PDB: `DuelBotChallengeAttractionState`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotChallengeAttractionState;

impl DuelBotChallengeAttractionState {
    /// PDB: `DuelBotChallengeAttractionState::GetTypeName` (GameDaemon 0x97740).
    pub fn get_type_name(&self) -> &'static str {
        "DuelBotChallenge"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(
            DuelBotChallengeAttractionState.get_type_name(),
            "DuelBotChallenge"
        );
    }
}
