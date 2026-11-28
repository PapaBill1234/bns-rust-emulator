//! `MoveAction.cpp` (lift file `moveaction_cpp.cpp`): the priority class of the air dash action.

/// PDB: `ActionPriorityClass`. The lift enum has no enumerators yet.
// ❓ The PDB enumerator names are not looked up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ActionPriorityClass(pub i32);

/// PDB: `AirDashAction`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AirDashAction;

impl AirDashAction {
    /// PDB: `AirDashAction::getPriority` (GameDaemon 0x35f20). Virtual slot 10.
    ///
    /// LIFT: the exe shares the body with `ChallengePartyAttractionState::GetType` (return 9).
    pub fn get_priority(&self) -> ActionPriorityClass {
        ActionPriorityClass(9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_priority_value() {
        assert_eq!(AirDashAction.get_priority(), ActionPriorityClass(9));
    }
}
