//! `SkillAction.cpp` (lift file `skillaction_cpp_2.cpp`): the `SucceedTargetInfo` slots. A follow skill takes the
//! target and the gathered targets of the skill before it.

use crate::game_math::Vector16;

/// The out arguments of `SucceedTargetInfo`.
// LIFT: the C++ writes through `objectId`, `targets` and `targetCount`. The port groups them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SucceedTarget {
    /// The `objectId` out argument.
    pub object_id: u64,
    /// The `targets` out buffer.
    pub targets: [u64; 30],
    /// The `targetCount` out argument.
    pub target_count: i8,
}

/// PDB: `SkillAction::_targetId` plus the gathered target list of `ChainSkillAction` and `TargetSkillAction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GatheredTargets {
    /// PDB: `SkillAction::_targetId`.
    pub target_id: u64,
    /// PDB: `TargetSkillAction::_gatheredTargets` (`ChainSkillAction::_gatheredTargets`).
    pub gathered_targets: [u64; 30],
    /// PDB: `TargetSkillAction::_gatheredTargetCount` (`ChainSkillAction::_gatheredTargetCount`).
    pub gathered_target_count: i8,
}

impl GatheredTargets {
    /// LIFT: the shared body of the two gathered target slots. The memcpy copies `count` ids (at most 30).
    fn succeed(&self, out: &mut SucceedTarget) -> bool {
        out.object_id = self.target_id;
        let n = usize::try_from(self.gathered_target_count).unwrap_or(0).min(30);
        out.targets[..n].copy_from_slice(&self.gathered_targets[..n]);
        out.target_count = self.gathered_target_count;
        true
    }
}

/// PDB: `ChainSkillAction` (the target fields).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChainSkillAction(pub GatheredTargets);

impl ChainSkillAction {
    /// PDB: `ChainSkillAction::SucceedTargetInfo` (GameDaemon 0x4af2f0). The C++ does not read the key, the id
    /// and the position.
    pub fn succeed_target_info(
        &self,
        skill_key: i64,
        skill_id: i32,
        position: &mut Vector16,
        out: &mut SucceedTarget,
    ) -> bool {
        let _ = (skill_key, skill_id, position);
        self.0.succeed(out)
    }
}

/// PDB: `TargetSkillAction` (the target fields).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetSkillAction(pub GatheredTargets);

impl TargetSkillAction {
    /// PDB: `TargetSkillAction::SucceedTargetInfo` (GameDaemon 0x4acc40). The C++ does not read the key, the id
    /// and the position.
    pub fn succeed_target_info(
        &self,
        skill_key: i64,
        skill_id: i32,
        position: &mut Vector16,
        out: &mut SucceedTarget,
    ) -> bool {
        let _ = (skill_key, skill_id, position);
        self.0.succeed(out)
    }
}

/// PDB: `NoneTargetSkillAction` (the target id).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoneTargetSkillAction {
    /// PDB: `SkillAction::_targetId`.
    pub target_id: u64,
}

impl NoneTargetSkillAction {
    /// PDB: `NoneTargetSkillAction::SucceedTargetInfo` (GameDaemon 0x4b09e0). No gathered targets.
    pub fn succeed_target_info(
        &self,
        skill_key: i64,
        skill_id: i32,
        position: &mut Vector16,
        out: &mut SucceedTarget,
    ) -> bool {
        let _ = (skill_key, skill_id, position);
        out.object_id = self.target_id;
        out.target_count = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gathered() -> GatheredTargets {
        let mut g = GatheredTargets {
            target_id: 5,
            gathered_target_count: 2,
            ..GatheredTargets::default()
        };
        g.gathered_targets[..3].copy_from_slice(&[11, 12, 13]);
        g
    }

    #[test]
    fn gathered_slots_copy_count() {
        let mut pos = Vector16::default();
        for f in [
            |g, p: &mut Vector16, o: &mut SucceedTarget| ChainSkillAction(g).succeed_target_info(1, 2, p, o),
            |g, p: &mut Vector16, o: &mut SucceedTarget| TargetSkillAction(g).succeed_target_info(1, 2, p, o),
        ] {
            let mut out = SucceedTarget::default();
            assert!(f(gathered(), &mut pos, &mut out));
            assert_eq!((out.object_id, out.target_count), (5, 2));
            assert_eq!(&out.targets[..3], &[11, 12, 0]);
        }
    }

    #[test]
    fn none_target_slot_clears_count() {
        let mut out = SucceedTarget {
            target_count: 4,
            ..SucceedTarget::default()
        };
        let mut pos = Vector16::default();
        assert!(NoneTargetSkillAction { target_id: 9 }.succeed_target_info(0, 0, &mut pos, &mut out));
        assert_eq!((out.object_id, out.target_count), (9, 0));
    }
}
