//! `DuelBotTrainingRoom.h` (lift file `duelbottrainingroom_h.cpp`): the type name of the duel bot training room.

/// PDB: `DuelBotTrainingRoom`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotTrainingRoom;

impl DuelBotTrainingRoom {
    /// PDB: `DuelBotTrainingRoom::GetTypeName` (GameDaemon 0x97770).
    pub fn get_type_name(&self) -> &'static str {
        "DuelBotTrainingRoom"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(DuelBotTrainingRoom.get_type_name(), "DuelBotTrainingRoom");
    }
}
