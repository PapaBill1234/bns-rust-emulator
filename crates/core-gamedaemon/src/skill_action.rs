//! `SkillAction.h` (lift file `skillaction_h.cpp`): the dash angle of a skill action.

/// PDB: `SkillAction`.
///
/// LIFT: only the field that the ported function uses. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillAction {
    /// PDB: `SkillAction::_dashAngle` (+0xE6).
    pub dash_angle: i16,
}

impl SkillAction {
    /// PDB: `SkillAction::getDashAngle` (GameDaemon 0x27600). The C++ ignores the `unsigned __int64` argument.
    pub fn get_dash_angle(&self, _arg: u64) -> i16 {
        self.dash_angle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_dash_angle_field() {
        assert_eq!(SkillAction { dash_angle: -90 }.get_dash_angle(5), -90);
    }
}
