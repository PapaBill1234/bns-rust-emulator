//! `EffectContent.cpp` and `EffectContent.h` (lift files `effectcontent_cpp_2.cpp` and `effectcontent_h.cpp`):
//! the `checkApply` slots and the `GetDataSubType` slots of some effect kinds.
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold the same classes, thus they share
//! this module.
//!
//! The lift reads the target through views. The port gives the same fields in [`GameObjectView`].

/// PDB: `Data::EffectRecordSubType`. The lift enum has no enumerators yet.
// LIFT: the values come from the 2019 bodies (effectcontent_h.cpp). ❓ The PDB enumerator names are not looked up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EffectRecordSubType(pub i32);

/// LIFT: `GetObjectType` (effectcontent_cpp_2.cpp, inline). The object type is the high 16 bits of the id.
// ❓ The PDB names of the inline helpers are not looked up.
pub fn get_object_type(id: u64) -> u16 {
    let b = id.to_be_bytes();
    u16::from_be_bytes([b[0], b[1]])
}

/// LIFT: `IsCreatureType` (effectcontent_cpp_2.cpp, inline). The types 1, 2, 4, 240 and 241 are creatures.
pub fn is_creature_type(id: u64) -> bool {
    matches!(get_object_type(id), 1 | 2 | 4 | 240 | 241)
}

/// LIFT: the object type values of the pseudocode.
// ❓ The PDB enumerator names are not looked up.
pub mod object_type {
    /// LIFT: `OBJECT_TYPE_PC` (value 1).
    pub const PC: u16 = 1;
    /// LIFT: `OBJECT_TYPE_NPC` (value 4).
    pub const NPC: u16 = 4;
}

/// LIFT: `NPC_FLAG_SECOND_GAUGE`, bit 7 of `Npc::_flags`.
// ❓ The PDB name is not looked up.
pub const NPC_FLAG_SECOND_GAUGE: u16 = 0x80;

/// PDB: `GameObject`. The fields of the target that the checks read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameObjectView {
    /// PDB: `GameObject::Id` (+0x28).
    pub id: u64,
    /// PDB: `CreatureProperty::__state__::dead` (a creature only).
    pub dead: i8,
    /// PDB: `Npc::_flags` (+0xD3A, an npc only).
    pub npc_flags: u16,
}

/// PDB: `Effect`. The fields of the effect that the checks read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectView {
    /// PDB: `Effect::target` (+0x20).
    pub target: GameObjectView,
    /// PDB: `Effect::casterId` (+0x28).
    pub caster_id: u64,
}

/// PDB: `EmbersExplosionTimerEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmbersExplosionTimerEffect(pub EffectView);

impl EmbersExplosionTimerEffect {
    /// PDB: `EmbersExplosionTimerEffect::checkApply` (GameDaemon 0x5c8620).
    pub fn check_apply(&self) -> bool {
        is_creature_type(self.0.target.id) && is_creature_type(self.0.caster_id)
    }
}

/// PDB: `DebuffGuildBattleFieldEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebuffGuildBattleFieldEffect(pub EffectView);

impl DebuffGuildBattleFieldEffect {
    /// PDB: `DebuffGuildBattleFieldEffect::checkApply` (GameDaemon 0x5cbea0).
    pub fn check_apply(&self) -> bool {
        get_object_type(self.0.target.id) == object_type::PC
    }
}

/// PDB: `TransitEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransitEffect(pub EffectView);

impl TransitEffect {
    /// PDB: `TransitEffect::GetDataSubType` (GameDaemon 0x479ee0).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(44)
    }
}

/// PDB: `DashEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DashEffect(pub EffectView);

impl DashEffect {
    /// PDB: `DashEffect::GetDataSubType` (GameDaemon 0x47a4a0).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(612)
    }
}

/// PDB: `FallDamageEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FallDamageEffect(pub EffectView);

impl FallDamageEffect {
    /// PDB: `FallDamageEffect::GetDataSubType` (GameDaemon 0x47a520).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(613)
    }
}

/// PDB: `AirDashEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AirDashEffect(pub EffectView);

impl AirDashEffect {
    /// PDB: `AirDashEffect::GetDataSubType` (GameDaemon 0x47a530).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(614)
    }
}

/// PDB: `OceanicEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OceanicEffect(pub EffectView);

impl OceanicEffect {
    /// PDB: `OceanicEffect::GetDataSubType` (GameDaemon 0x47a770).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(622)
    }
}

impl OceanicEffect {
    /// PDB: `OceanicEffect::checkApply` (GameDaemon 0x5cc380).
    // ❓ The type values 1, 2 and 3 come from the pseudocode. The enumerator names are not looked up.
    pub fn check_apply(&self) -> bool {
        matches!(get_object_type(self.0.target.id), 1..=3)
    }
}

/// PDB: `FallDeathEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FallDeathEffect(pub EffectView);

impl FallDeathEffect {
    /// PDB: `FallDeathEffect::GetDataSubType` (GameDaemon 0x47a7f0).
    pub fn get_data_sub_type(&self) -> EffectRecordSubType {
        EffectRecordSubType(623)
    }
}

impl FallDeathEffect {
    /// PDB: `FallDeathEffect::checkApply` (GameDaemon 0x5cc5f0).
    pub fn check_apply(&self) -> bool {
        if !is_creature_type(self.0.target.id) {
            return false;
        }
        self.0.target.dead != 1
    }
}

/// PDB: `IntervalSecondGaugePointEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntervalSecondGaugePointEffect(pub EffectView);

impl IntervalSecondGaugePointEffect {
    /// PDB: `IntervalSecondGaugePointEffect::checkApply` (GameDaemon 0x5d13a0).
    pub fn check_apply(&self) -> bool {
        get_object_type(self.0.target.id) == object_type::NPC
            && (self.0.target.npc_flags & NPC_FLAG_SECOND_GAUGE) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(t: u16) -> u64 {
        (u64::from(t) << 48) | 0x1234
    }

    fn view(target_type: u16, caster_type: u16) -> EffectView {
        EffectView {
            target: GameObjectView {
                id: id(target_type),
                ..Default::default()
            },
            caster_id: id(caster_type),
        }
    }

    #[test]
    fn is_creature_type_values() {
        let yes: Vec<u16> = (0..=255).filter(|t| is_creature_type(id(*t))).collect();
        assert_eq!(yes, vec![1, 2, 4, 240, 241]);
        assert_eq!(get_object_type(0xABCD_0000_0000_0001), 0xABCD);
    }

    #[test]
    fn check_apply_embers_explosion_timer() {
        assert!(EmbersExplosionTimerEffect(view(1, 4)).check_apply());
        assert!(!EmbersExplosionTimerEffect(view(3, 4)).check_apply());
        assert!(!EmbersExplosionTimerEffect(view(1, 3)).check_apply());
    }

    #[test]
    fn check_apply_debuff_guild_battle_field() {
        assert!(DebuffGuildBattleFieldEffect(view(1, 0)).check_apply());
        assert!(!DebuffGuildBattleFieldEffect(view(4, 0)).check_apply());
    }

    #[test]
    fn check_apply_oceanic() {
        let yes: Vec<u16> = (0..10)
            .filter(|t| OceanicEffect(view(*t, 0)).check_apply())
            .collect();
        assert_eq!(yes, vec![1, 2, 3]);
    }

    #[test]
    fn check_apply_fall_death() {
        assert!(!FallDeathEffect(view(3, 0)).check_apply());
        let mut v = view(1, 0);
        assert!(FallDeathEffect(v).check_apply());
        v.target.dead = 1;
        assert!(!FallDeathEffect(v).check_apply());
        v.target.dead = 2;
        assert!(FallDeathEffect(v).check_apply());
    }

    #[test]
    fn get_data_sub_type_values() {
        let v = EffectView::default();
        assert_eq!(TransitEffect(v).get_data_sub_type(), EffectRecordSubType(44));
        assert_eq!(DashEffect(v).get_data_sub_type(), EffectRecordSubType(612));
        assert_eq!(FallDamageEffect(v).get_data_sub_type(), EffectRecordSubType(613));
        assert_eq!(AirDashEffect(v).get_data_sub_type(), EffectRecordSubType(614));
        assert_eq!(OceanicEffect(v).get_data_sub_type(), EffectRecordSubType(622));
        assert_eq!(FallDeathEffect(v).get_data_sub_type(), EffectRecordSubType(623));
    }

    #[test]
    fn check_apply_interval_second_gauge_point() {
        let mut v = view(4, 0);
        assert!(!IntervalSecondGaugePointEffect(v).check_apply());
        v.target.npc_flags = 0x80;
        assert!(IntervalSecondGaugePointEffect(v).check_apply());
        v.target.id = id(1);
        assert!(!IntervalSecondGaugePointEffect(v).check_apply());
    }
}
