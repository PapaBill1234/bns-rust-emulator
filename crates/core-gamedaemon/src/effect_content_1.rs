//! `EffectContent.cpp` (lift file `effectcontent_cpp_1.cpp`): more `checkApply` slots. They test the object type
//! of the target.

use crate::effect_content::{EffectView, get_object_type, is_creature_type};

/// PDB: `AdditionalHpEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdditionalHpEffect(pub EffectView);

impl AdditionalHpEffect {
    /// PDB: `AdditionalHpEffect::checkApply` (GameDaemon 0x5bf3e0). The target is a creature.
    pub fn check_apply(&self) -> bool {
        is_creature_type(self.0.target.id)
    }
}

/// PDB: `DesireIncreaseEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesireIncreaseEffect(pub EffectView);

impl DesireIncreaseEffect {
    /// PDB: `DesireIncreaseEffect::checkApply` (GameDaemon 0x5bf4d0). The target is an npc (type 4).
    pub fn check_apply(&self) -> bool {
        is_creature_type(self.0.target.id) && get_object_type(self.0.target.id) == 4
    }
}

/// PDB: `HpDamageEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HpDamageEffect(pub EffectView);

impl HpDamageEffect {
    /// PDB: `HpDamageEffect::checkApply` (GameDaemon 0x5b8250). The target is a creature or type 32.
    // ❓ The PDB enumerator name of the object type 32 is not looked up.
    pub fn check_apply(&self) -> bool {
        is_creature_type(self.0.target.id) || get_object_type(self.0.target.id) == 32
    }
}

/// PDB: `InitializeRecycleGroupEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InitializeRecycleGroupEffect(pub EffectView);

impl InitializeRecycleGroupEffect {
    /// PDB: `InitializeRecycleGroupEffect::checkApply` (GameDaemon 0x5bca00). Types 1, 2, 3, 240 and 241.
    pub fn check_apply(&self) -> bool {
        matches!(get_object_type(self.0.target.id), 1 | 2 | 3 | 240 | 241)
    }
}

/// PDB: `ReturnSimSkillEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReturnSimSkillEffect(pub EffectView);

impl ReturnSimSkillEffect {
    /// PDB: `ReturnSimSkillEffect::checkApply` (GameDaemon 0x5c5de0). Types 1 and 240.
    pub fn check_apply(&self) -> bool {
        matches!(get_object_type(self.0.target.id), 1 | 240)
    }
}

/// PDB: `SetImmuneBreakerEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetImmuneBreakerEffect(pub EffectView);

impl SetImmuneBreakerEffect {
    /// PDB: `SetImmuneBreakerEffect::checkApply` (GameDaemon 0x5c65d0). The target is an npc (type 4).
    pub fn check_apply(&self) -> bool {
        get_object_type(self.0.target.id) == 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect_content::GameObjectView;

    fn view(t: u16) -> EffectView {
        EffectView {
            target: GameObjectView {
                id: (u64::from(t) << 48) | 7,
                ..GameObjectView::default()
            },
            caster_id: 0,
        }
    }

    fn accepted(check: impl Fn(EffectView) -> bool) -> Vec<u16> {
        [0, 1, 2, 3, 4, 5, 32, 240, 241, 242]
            .into_iter()
            .filter(|&t| check(view(t)))
            .collect()
    }

    #[test]
    fn check_apply_types() {
        assert_eq!(
            accepted(|v| AdditionalHpEffect(v).check_apply()),
            [1, 2, 4, 240, 241]
        );
        assert_eq!(accepted(|v| DesireIncreaseEffect(v).check_apply()), [4]);
        assert_eq!(
            accepted(|v| HpDamageEffect(v).check_apply()),
            [1, 2, 4, 32, 240, 241]
        );
        assert_eq!(
            accepted(|v| InitializeRecycleGroupEffect(v).check_apply()),
            [1, 2, 3, 240, 241]
        );
        assert_eq!(accepted(|v| ReturnSimSkillEffect(v).check_apply()), [1, 240]);
        assert_eq!(accepted(|v| SetImmuneBreakerEffect(v).check_apply()), [4]);
    }
}
