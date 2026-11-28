//! `Summoned.h` and `Summoned.cpp` (lift files `summoned_h.cpp`, `summoned_cpp.cpp`): the level record getters and
//! the combat start time of `Summoned`.

use contract::Millis;

/// PDB: `Data::SummonedLevelRecord`. Only the fields that the ported getters read.
// LIFT: the C++ reads the fields through `Summoned::_levelData` (`Data::SummonedLevelRecordPtr`, +0x19F0).
// The port keeps a copy of the read fields until the data tables are ported. The PDB offsets are in the field docs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonedLevelRecord {
    /// PDB: `Data::SummonedLevelRecord::attack_hit_value_modify` (+0x9A).
    pub attack_hit_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_critical_value_modify` (+0x9C).
    pub attack_critical_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_critical_value_modify` (+0x9E).
    pub defend_critical_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_dodge_value_modify` (+0xA0).
    pub defend_dodge_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_parry_value_modify` (+0xA2).
    pub defend_parry_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_physical_value_modify` (+0xA4).
    pub defend_physical_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_force_value_modify` (+0xA6).
    pub defend_force_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_stiff_duration_value_modify` (+0xA8).
    pub attack_stiff_duration_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_stiff_duration_value_modify` (+0xAA).
    pub defend_stiff_duration_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::cast_duration_value_modify` (+0xAC).
    pub cast_duration_value_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_critical_damage_modify` (+0xAE).
    pub attack_critical_damage_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_critical_damage_modify` (+0xB0).
    pub defend_critical_damage_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_pierce_modify` (+0xB2).
    pub attack_pierce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_parry_pierce_modify` (+0xB4).
    pub attack_parry_pierce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_parry_reduce_modify` (+0xB6).
    pub defend_parry_reduce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_perfect_parry_damage_modify` (+0xB8).
    pub attack_perfect_parry_damage_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_perfect_parry_reduce_modify` (+0xBA).
    pub defend_perfect_parry_reduce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_counter_damage_modify` (+0xBC).
    pub attack_counter_damage_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::defend_counter_reduce_modify` (+0xBE).
    pub defend_counter_reduce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::heal_power_modify` (+0xD0).
    pub heal_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::aoe_defend_power_modify` (+0xD2).
    pub aoe_defend_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::abnormal_attack_power_modify` (+0xCA).
    pub abnormal_attack_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::abnormal_defend_power_modify` (+0xCC).
    pub abnormal_defend_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::hate_power_modify` (+0xCE).
    pub hate_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::attack_attribute_modify` (+0xD8).
    pub attack_attribute_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::r_attack_aoe_pierce_modify` (+0x154).
    pub r_attack_aoe_pierce_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::r_attack_abnormal_hit_modify` (+0x156).
    pub r_attack_abnormal_hit_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::r_defend_abnormal_dodge_modify` (+0x158).
    pub r_defend_abnormal_dodge_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::r_support_power_modify` (+0x15A).
    pub r_support_power_modify: i16,
    /// PDB: `Data::SummonedLevelRecord::r_hypermove_power_modify` (+0x15C).
    pub r_hypermove_power_modify: i16,
}

/// PDB: `Summoned`. Only the fields that the ported functions use.
// LIFT: the other `Summoned` fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summoned {
    /// PDB: `Summoned::_levelData` (`Data::SummonedLevelRecordPtr`, +0x19F0). The record that the pointer gives.
    pub level_data: SummonedLevelRecord,
    /// PDB: `Summoned::_summonedState` (+0x1A10, `Summoned::SummonedState`).
    pub summoned_state: i32,
    /// PDB: `Summoned::_combatStartTime` (+0x1A20). 0 means "not in combat".
    pub combat_start_time: i64,
}

impl Summoned {
    /// PDB: `Summoned::GetAttackHitValueModify` (GameDaemon 0x455210).
    pub fn get_attack_hit_value_modify(&self) -> i16 {
        self.level_data.attack_hit_value_modify
    }

    /// PDB: `Summoned::GetAttackCriticalValueModify` (GameDaemon 0x455220).
    pub fn get_attack_critical_value_modify(&self) -> i16 {
        self.level_data.attack_critical_value_modify
    }

    /// PDB: `Summoned::GetDefendCriticalValueModify` (GameDaemon 0x455230).
    pub fn get_defend_critical_value_modify(&self) -> i16 {
        self.level_data.defend_critical_value_modify
    }

    /// PDB: `Summoned::GetDefendDodgeValueModify` (GameDaemon 0x455240).
    pub fn get_defend_dodge_value_modify(&self) -> i16 {
        self.level_data.defend_dodge_value_modify
    }

    /// PDB: `Summoned::GetDefendParryValueModify` (GameDaemon 0x455250).
    pub fn get_defend_parry_value_modify(&self) -> i16 {
        self.level_data.defend_parry_value_modify
    }

    /// PDB: `Summoned::GetDefendPhysicalValueModify` (GameDaemon 0x455260).
    pub fn get_defend_physical_value_modify(&self) -> i16 {
        self.level_data.defend_physical_value_modify
    }

    /// PDB: `Summoned::GetDefendForceValueModify` (GameDaemon 0x455270).
    pub fn get_defend_force_value_modify(&self) -> i16 {
        self.level_data.defend_force_value_modify
    }

    /// PDB: `Summoned::GetAttackStiffDurationValueModify` (GameDaemon 0x455280).
    pub fn get_attack_stiff_duration_value_modify(&self) -> i16 {
        self.level_data.attack_stiff_duration_value_modify
    }

    /// PDB: `Summoned::GetDefendStiffDurationValueModify` (GameDaemon 0x455290).
    pub fn get_defend_stiff_duration_value_modify(&self) -> i16 {
        self.level_data.defend_stiff_duration_value_modify
    }

    /// PDB: `Summoned::GetCastDurationValueModify` (GameDaemon 0x4552a0).
    pub fn get_cast_duration_value_modify(&self) -> i16 {
        self.level_data.cast_duration_value_modify
    }

    /// PDB: `Summoned::GetAttackCriticalDamageModify` (GameDaemon 0x4552b0).
    pub fn get_attack_critical_damage_modify(&self) -> i16 {
        self.level_data.attack_critical_damage_modify
    }

    /// PDB: `Summoned::GetDefendCriticalDamageModify` (GameDaemon 0x4552c0).
    pub fn get_defend_critical_damage_modify(&self) -> i16 {
        self.level_data.defend_critical_damage_modify
    }

    /// PDB: `Summoned::GetAttackPierceModify` (GameDaemon 0x4552d0).
    pub fn get_attack_pierce_modify(&self) -> i16 {
        self.level_data.attack_pierce_modify
    }

    /// PDB: `Summoned::GetAttackParryPierceModify` (GameDaemon 0x4552e0).
    pub fn get_attack_parry_pierce_modify(&self) -> i16 {
        self.level_data.attack_parry_pierce_modify
    }

    /// PDB: `Summoned::GetDefendParryReduceModify` (GameDaemon 0x4552f0).
    pub fn get_defend_parry_reduce_modify(&self) -> i16 {
        self.level_data.defend_parry_reduce_modify
    }

    /// PDB: `Summoned::GetAttackPerfectParryDamageModify` (GameDaemon 0x455300).
    pub fn get_attack_perfect_parry_damage_modify(&self) -> i16 {
        self.level_data.attack_perfect_parry_damage_modify
    }

    /// PDB: `Summoned::GetDefendPerfectParryReduceModify` (GameDaemon 0x455310).
    pub fn get_defend_perfect_parry_reduce_modify(&self) -> i16 {
        self.level_data.defend_perfect_parry_reduce_modify
    }

    /// PDB: `Summoned::GetAttackCounterDamageModify` (GameDaemon 0x455320).
    pub fn get_attack_counter_damage_modify(&self) -> i16 {
        self.level_data.attack_counter_damage_modify
    }

    /// PDB: `Summoned::GetDefendCounterReduceModify` (GameDaemon 0x455330).
    pub fn get_defend_counter_reduce_modify(&self) -> i16 {
        self.level_data.defend_counter_reduce_modify
    }

    /// PDB: `Summoned::GetHealPowerModify` (GameDaemon 0x455340).
    pub fn get_heal_power_modify(&self) -> i16 {
        self.level_data.heal_power_modify
    }

    /// PDB: `Summoned::GetAOEDefendPowerModify` (GameDaemon 0x455350).
    pub fn get_aoe_defend_power_modify(&self) -> i16 {
        self.level_data.aoe_defend_power_modify
    }

    /// PDB: `Summoned::GetAbnormalAttackPowerModify` (GameDaemon 0x455360).
    pub fn get_abnormal_attack_power_modify(&self) -> i16 {
        self.level_data.abnormal_attack_power_modify
    }

    /// PDB: `Summoned::GetAbnormalDefendPowerModify` (GameDaemon 0x455370).
    pub fn get_abnormal_defend_power_modify(&self) -> i16 {
        self.level_data.abnormal_defend_power_modify
    }

    /// PDB: `Summoned::GetHatePowerModify` (GameDaemon 0x455380).
    pub fn get_hate_power_modify(&self) -> i16 {
        self.level_data.hate_power_modify
    }

    /// PDB: `Summoned::GetAttackAttributeModify` (GameDaemon 0x455390).
    pub fn get_attack_attribute_modify(&self) -> i16 {
        self.level_data.attack_attribute_modify
    }

    /// PDB: `Summoned::GetRAttackAoePierceModify` (GameDaemon 0x4553a0).
    pub fn get_r_attack_aoe_pierce_modify(&self) -> i16 {
        self.level_data.r_attack_aoe_pierce_modify
    }

    /// PDB: `Summoned::GetRAttackAbnormalHitModify` (GameDaemon 0x4553b0).
    pub fn get_r_attack_abnormal_hit_modify(&self) -> i16 {
        self.level_data.r_attack_abnormal_hit_modify
    }

    /// PDB: `Summoned::GetRDefendAbnormalDodgeModify` (GameDaemon 0x4553c0).
    pub fn get_r_defend_abnormal_dodge_modify(&self) -> i16 {
        self.level_data.r_defend_abnormal_dodge_modify
    }

    /// PDB: `Summoned::GetRSupportPowerModify` (GameDaemon 0x4553d0).
    pub fn get_r_support_power_modify(&self) -> i16 {
        self.level_data.r_support_power_modify
    }

    /// PDB: `Summoned::GetRHypermovePowerModify` (GameDaemon 0x4553e0).
    pub fn get_r_hypermove_power_modify(&self) -> i16 {
        self.level_data.r_hypermove_power_modify
    }

    /// PDB: `Summoned::StartCombat` (GameDaemon 0x616f10).
    ///
    /// `now` is `GetTickCount64() - Daemon::Instance->StartSystemTick64` (R5: the caller gives `cx.now`).
    /// A second call in the same combat keeps the first start time.
    pub fn start_combat(&mut self, now: Millis) {
        if self.combat_start_time == 0 {
            self.combat_start_time = now.as_i64();
        }
    }

    /// PDB: `Summoned::FinishCombat` (GameDaemon 0x616f50).
    pub fn finish_combat(&mut self) {
        self.combat_start_time = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_getters_read_own_field() {
        let rec = SummonedLevelRecord {
            attack_hit_value_modify: 101,
            attack_critical_value_modify: 102,
            defend_critical_value_modify: 103,
            defend_dodge_value_modify: 104,
            defend_parry_value_modify: 105,
            defend_physical_value_modify: 106,
            defend_force_value_modify: 107,
            attack_stiff_duration_value_modify: 108,
            defend_stiff_duration_value_modify: 109,
            cast_duration_value_modify: 110,
            attack_critical_damage_modify: 111,
            defend_critical_damage_modify: 112,
            attack_pierce_modify: 113,
            attack_parry_pierce_modify: 114,
            defend_parry_reduce_modify: 115,
            attack_perfect_parry_damage_modify: 116,
            defend_perfect_parry_reduce_modify: 117,
            attack_counter_damage_modify: 118,
            defend_counter_reduce_modify: 119,
            heal_power_modify: 120,
            aoe_defend_power_modify: 121,
            abnormal_attack_power_modify: 122,
            abnormal_defend_power_modify: 123,
            hate_power_modify: 124,
            attack_attribute_modify: 125,
            r_attack_aoe_pierce_modify: 126,
            r_attack_abnormal_hit_modify: 127,
            r_defend_abnormal_dodge_modify: 128,
            r_support_power_modify: 129,
            r_hypermove_power_modify: 130,
        };
        let x = Summoned {
            level_data: rec,
            ..Default::default()
        };
        let got = [
            x.get_attack_hit_value_modify(),
            x.get_attack_critical_value_modify(),
            x.get_defend_critical_value_modify(),
            x.get_defend_dodge_value_modify(),
            x.get_defend_parry_value_modify(),
            x.get_defend_physical_value_modify(),
            x.get_defend_force_value_modify(),
            x.get_attack_stiff_duration_value_modify(),
            x.get_defend_stiff_duration_value_modify(),
            x.get_cast_duration_value_modify(),
            x.get_attack_critical_damage_modify(),
            x.get_defend_critical_damage_modify(),
            x.get_attack_pierce_modify(),
            x.get_attack_parry_pierce_modify(),
            x.get_defend_parry_reduce_modify(),
            x.get_attack_perfect_parry_damage_modify(),
            x.get_defend_perfect_parry_reduce_modify(),
            x.get_attack_counter_damage_modify(),
            x.get_defend_counter_reduce_modify(),
            x.get_heal_power_modify(),
            x.get_aoe_defend_power_modify(),
            x.get_abnormal_attack_power_modify(),
            x.get_abnormal_defend_power_modify(),
            x.get_hate_power_modify(),
            x.get_attack_attribute_modify(),
            x.get_r_attack_aoe_pierce_modify(),
            x.get_r_attack_abnormal_hit_modify(),
            x.get_r_defend_abnormal_dodge_modify(),
            x.get_r_support_power_modify(),
            x.get_r_hypermove_power_modify(),
        ];
        let want: [i16; 30] = core::array::from_fn(|i| 101 + i16::try_from(i).unwrap_or(0));
        assert_eq!(got, want);
    }

    #[test]
    fn start_combat_sets_time_when_zero() {
        let mut s = Summoned::default();
        s.start_combat(Millis(500));
        assert_eq!(s.combat_start_time, 500);
    }

    #[test]
    fn start_combat_keeps_time_when_set() {
        let mut s = Summoned {
            combat_start_time: 100,
            ..Summoned::default()
        };
        s.start_combat(Millis(500));
        assert_eq!(s.combat_start_time, 100);
    }

    #[test]
    fn finish_combat_clears_time() {
        let mut s = Summoned {
            combat_start_time: 100,
            ..Summoned::default()
        };
        s.finish_combat();
        assert_eq!(s.combat_start_time, 0);
        s.start_combat(Millis(700));
        assert_eq!(s.combat_start_time, 700);
    }
}
