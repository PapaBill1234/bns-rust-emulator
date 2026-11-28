//! `SkillTrainingRoom.h` (lift file `skilltrainingroom_h.cpp`): the type name of the skill training room.

/// PDB: `SkillTrainingRoom`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillTrainingRoom;

impl SkillTrainingRoom {
    /// PDB: `SkillTrainingRoom::GetTypeName` (GameDaemon 0x180e40).
    ///
    /// The original string has the spelling "Traning". The port keeps it.
    pub fn get_type_name(&self) -> &'static str {
        "SkillTraningRoom"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_type_name_value() {
        assert_eq!(SkillTrainingRoom.get_type_name(), "SkillTraningRoom");
    }
}
