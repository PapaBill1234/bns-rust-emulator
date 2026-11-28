//! `DuelBot.h` (lift file `duelbot_h.cpp`): the combo skill accessors and the ability record getters of `DuelBot`.

use crate::skill_result_context::{SkillResult, SkillResultContext};

/// PDB: `Data::DuelBotAbilityRecord`. Only the fields that the ported getters read.
// LIFT: the C++ reads the fields through `DuelBot::_abilityData` (`DrRecordPtr`, +0x1868). The port
// keeps a copy of the read fields until the data tables are ported. The PDB offsets are in the field docs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotAbilityRecord {
    /// PDB: `Data::DuelBotAbilityRecord::attack_hit_value_modify` (+0xC8).
    pub attack_hit_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_critical_value_modify` (+0xCA).
    pub attack_critical_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_critical_value_modify` (+0xCC).
    pub defend_critical_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_dodge_value_modify` (+0xCE).
    pub defend_dodge_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_parry_value_modify` (+0xD0).
    pub defend_parry_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_physical_value_modify` (+0xD2).
    pub defend_physical_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_force_value_modify` (+0xD4).
    pub defend_force_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_stiff_duration_value_modify` (+0xD6).
    pub attack_stiff_duration_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_stiff_duration_value_modify` (+0xD8).
    pub defend_stiff_duration_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::cast_duration_value_modify` (+0xDA).
    pub cast_duration_value_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_critical_damage_modify` (+0xDC).
    pub attack_critical_damage_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_critical_damage_modify` (+0xDE).
    pub defend_critical_damage_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_pierce_modify` (+0xE0).
    pub attack_pierce_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_parry_pierce_modify` (+0xE2).
    pub attack_parry_pierce_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_parry_reduce_modify` (+0xE4).
    pub defend_parry_reduce_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_perfect_parry_damage_modify` (+0xE6).
    pub attack_perfect_parry_damage_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_perfect_parry_reduce_modify` (+0xE8).
    pub defend_perfect_parry_reduce_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::attack_counter_damage_modify` (+0xEA).
    pub attack_counter_damage_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::defend_counter_reduce_modify` (+0xEC).
    pub defend_counter_reduce_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::heal_power_modify` (+0xC4).
    pub heal_power_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::aoe_defend_power_modify` (+0xC6).
    pub aoe_defend_power_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::abnormal_attack_power_modify` (+0xBE).
    pub abnormal_attack_power_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::abnormal_defend_power_modify` (+0xC0).
    pub abnormal_defend_power_modify: i16,
    /// PDB: `Data::DuelBotAbilityRecord::hate_power_modify` (+0xC2).
    pub hate_power_modify: i16,
}

/// PDB: `DuelBot`. Only the fields that the ported functions use.
// LIFT: the other `DuelBot` fields (and the base `DuelBotCreature`) come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBot {
    /// PDB: `DuelBot::_abilityData` (+0x1868). The record that the pointer gives.
    pub ability_data: DuelBotAbilityRecord,
    /// PDB: `DuelBot::_skillResultContext` (+0x1880).
    pub skill_result_context: SkillResultContext,
}

impl DuelBot {
    /// PDB: `DuelBot::GetLastComboSkill` (GameDaemon 0x97270).
    pub fn get_last_combo_skill(&self) -> u32 {
        self.skill_result_context.last_combo_skill
    }

    /// PDB: `DuelBot::SetLastComboSkill` (GameDaemon 0x97280).
    pub fn set_last_combo_skill(&mut self, skill: u32) {
        self.skill_result_context.last_combo_skill = skill;
    }

    /// PDB: `DuelBot::GetLastComboFireLimitTime` (GameDaemon 0x97290).
    pub fn get_last_combo_fire_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_fire_limit_time
    }

    /// PDB: `DuelBot::SetLastComboFireLimitTime` (GameDaemon 0x972a0).
    pub fn set_last_combo_fire_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_fire_limit_time = time;
    }

    /// PDB: `DuelBot::GetLastComboExecFirstLimitTime` (GameDaemon 0x972b0).
    pub fn get_last_combo_exec_first_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_exec_first_limit_time
    }

    /// PDB: `DuelBot::SetLastComboExecFirstLimitTime` (GameDaemon 0x972c0).
    pub fn set_last_combo_exec_first_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_exec_first_limit_time = time;
    }

    /// PDB: `DuelBot::GetLastComboExecLastLimitTime` (GameDaemon 0x972d0).
    pub fn get_last_combo_exec_last_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_exec_last_limit_time
    }

    /// PDB: `DuelBot::SetLastComboExecLastLimitTime` (GameDaemon 0x972e0).
    pub fn set_last_combo_exec_last_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_exec_last_limit_time = time;
    }

    /// PDB: `DuelBot::GetLastComboExecFirstResult` (GameDaemon 0x972f0).
    pub fn get_last_combo_exec_first_result(&self) -> SkillResult {
        self.skill_result_context.last_combo_skill_exec_first_result
    }

    /// PDB: `DuelBot::SetLastComboExecFirstResult` (GameDaemon 0x97300).
    pub fn set_last_combo_exec_first_result(&mut self, result: SkillResult) {
        self.skill_result_context.last_combo_skill_exec_first_result = result;
    }

    /// PDB: `DuelBot::GetLastComboExecLastResult` (GameDaemon 0x97310).
    pub fn get_last_combo_exec_last_result(&self) -> SkillResult {
        self.skill_result_context.last_combo_skill_exec_last_result
    }

    /// PDB: `DuelBot::SetLastComboExecLastResult` (GameDaemon 0x97320).
    pub fn set_last_combo_exec_last_result(&mut self, result: SkillResult) {
        self.skill_result_context.last_combo_skill_exec_last_result = result;
    }

    /// PDB: `DuelBot::GetLastAttackLimitTime` (GameDaemon 0x97330).
    pub fn get_last_attack_limit_time(&self, result: SkillResult) -> i64 {
        self.skill_result_context.get_last_attack_limit_time(result)
    }

    /// PDB: `DuelBot::SetLastAttackLimitTime` (GameDaemon 0x97340).
    pub fn set_last_attack_limit_time(&mut self, result: SkillResult, time: i64) {
        self.skill_result_context.set_last_attack_limit_time(result, time);
    }

    /// PDB: `DuelBot::GetLastAttackedLimitTime` (GameDaemon 0x97350).
    pub fn get_last_attacked_limit_time(&self, result: SkillResult) -> i64 {
        self.skill_result_context.get_last_attacked_limit_time(result)
    }

    /// PDB: `DuelBot::SetLastAttackedLimitTime` (GameDaemon 0x97360).
    pub fn set_last_attacked_limit_time(&mut self, result: SkillResult, time: i64) {
        self.skill_result_context
            .set_last_attacked_limit_time(result, time);
    }

    /// PDB: `DuelBot::GetAttackHitValueModify` (GameDaemon 0x97370).
    pub fn get_attack_hit_value_modify(&self) -> i16 {
        self.ability_data.attack_hit_value_modify
    }

    /// PDB: `DuelBot::GetAttackCriticalValueModify` (GameDaemon 0x97380).
    pub fn get_attack_critical_value_modify(&self) -> i16 {
        self.ability_data.attack_critical_value_modify
    }

    /// PDB: `DuelBot::GetDefendCriticalValueModify` (GameDaemon 0x97390).
    pub fn get_defend_critical_value_modify(&self) -> i16 {
        self.ability_data.defend_critical_value_modify
    }

    /// PDB: `DuelBot::GetDefendDodgeValueModify` (GameDaemon 0x973a0).
    pub fn get_defend_dodge_value_modify(&self) -> i16 {
        self.ability_data.defend_dodge_value_modify
    }

    /// PDB: `DuelBot::GetDefendParryValueModify` (GameDaemon 0x973b0).
    pub fn get_defend_parry_value_modify(&self) -> i16 {
        self.ability_data.defend_parry_value_modify
    }

    /// PDB: `DuelBot::GetDefendPhysicalValueModify` (GameDaemon 0x973c0).
    pub fn get_defend_physical_value_modify(&self) -> i16 {
        self.ability_data.defend_physical_value_modify
    }

    /// PDB: `DuelBot::GetDefendForceValueModify` (GameDaemon 0x973d0).
    pub fn get_defend_force_value_modify(&self) -> i16 {
        self.ability_data.defend_force_value_modify
    }

    /// PDB: `DuelBot::GetAttackStiffDurationValueModify` (GameDaemon 0x973e0).
    pub fn get_attack_stiff_duration_value_modify(&self) -> i16 {
        self.ability_data.attack_stiff_duration_value_modify
    }

    /// PDB: `DuelBot::GetDefendStiffDurationValueModify` (GameDaemon 0x973f0).
    pub fn get_defend_stiff_duration_value_modify(&self) -> i16 {
        self.ability_data.defend_stiff_duration_value_modify
    }

    /// PDB: `DuelBot::GetCastDurationValueModify` (GameDaemon 0x97400).
    pub fn get_cast_duration_value_modify(&self) -> i16 {
        self.ability_data.cast_duration_value_modify
    }

    /// PDB: `DuelBot::GetAttackCriticalDamageModify` (GameDaemon 0x97410).
    pub fn get_attack_critical_damage_modify(&self) -> i16 {
        self.ability_data.attack_critical_damage_modify
    }

    /// PDB: `DuelBot::GetDefendCriticalDamageModify` (GameDaemon 0x97420).
    pub fn get_defend_critical_damage_modify(&self) -> i16 {
        self.ability_data.defend_critical_damage_modify
    }

    /// PDB: `DuelBot::GetAttackPierceModify` (GameDaemon 0x97430).
    pub fn get_attack_pierce_modify(&self) -> i16 {
        self.ability_data.attack_pierce_modify
    }

    /// PDB: `DuelBot::GetAttackParryPierceModify` (GameDaemon 0x97440).
    pub fn get_attack_parry_pierce_modify(&self) -> i16 {
        self.ability_data.attack_parry_pierce_modify
    }

    /// PDB: `DuelBot::GetDefendParryReduceModify` (GameDaemon 0x97450).
    pub fn get_defend_parry_reduce_modify(&self) -> i16 {
        self.ability_data.defend_parry_reduce_modify
    }

    /// PDB: `DuelBot::GetAttackPerfectParryDamageModify` (GameDaemon 0x97460).
    pub fn get_attack_perfect_parry_damage_modify(&self) -> i16 {
        self.ability_data.attack_perfect_parry_damage_modify
    }

    /// PDB: `DuelBot::GetDefendPerfectParryReduceModify` (GameDaemon 0x97470).
    pub fn get_defend_perfect_parry_reduce_modify(&self) -> i16 {
        self.ability_data.defend_perfect_parry_reduce_modify
    }

    /// PDB: `DuelBot::GetAttackCounterDamageModify` (GameDaemon 0x97480).
    pub fn get_attack_counter_damage_modify(&self) -> i16 {
        self.ability_data.attack_counter_damage_modify
    }

    /// PDB: `DuelBot::GetDefendCounterReduceModify` (GameDaemon 0x97490).
    pub fn get_defend_counter_reduce_modify(&self) -> i16 {
        self.ability_data.defend_counter_reduce_modify
    }

    /// PDB: `DuelBot::GetHealPowerModify` (GameDaemon 0x974a0).
    pub fn get_heal_power_modify(&self) -> i16 {
        self.ability_data.heal_power_modify
    }

    /// PDB: `DuelBot::GetAOEDefendPowerModify` (GameDaemon 0x974b0).
    pub fn get_aoe_defend_power_modify(&self) -> i16 {
        self.ability_data.aoe_defend_power_modify
    }

    /// PDB: `DuelBot::GetAbnormalAttackPowerModify` (GameDaemon 0x974c0).
    pub fn get_abnormal_attack_power_modify(&self) -> i16 {
        self.ability_data.abnormal_attack_power_modify
    }

    /// PDB: `DuelBot::GetAbnormalDefendPowerModify` (GameDaemon 0x974d0).
    pub fn get_abnormal_defend_power_modify(&self) -> i16 {
        self.ability_data.abnormal_defend_power_modify
    }

    /// PDB: `DuelBot::GetHatePowerModify` (GameDaemon 0x974e0).
    pub fn get_hate_power_modify(&self) -> i16 {
        self.ability_data.hate_power_modify
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_skill_accessors() {
        let mut x = DuelBot::default();
        x.set_last_combo_skill(11);
        x.set_last_combo_fire_limit_time(12);
        x.set_last_combo_exec_first_limit_time(13);
        x.set_last_combo_exec_last_limit_time(14);
        x.set_last_combo_exec_first_result(SkillResult(2));
        x.set_last_combo_exec_last_result(SkillResult(3));
        assert_eq!(x.get_last_combo_skill(), 11);
        assert_eq!(x.get_last_combo_fire_limit_time(), 12);
        assert_eq!(x.get_last_combo_exec_first_limit_time(), 13);
        assert_eq!(x.get_last_combo_exec_last_limit_time(), 14);
        assert_eq!(x.get_last_combo_exec_first_result(), SkillResult(2));
        assert_eq!(x.get_last_combo_exec_last_result(), SkillResult(3));
        let c = x.skill_result_context;
        assert_eq!(c.last_combo_skill, 11);
        assert_eq!(c.last_combo_skill_fire_limit_time, 12);
        assert_eq!(c.last_combo_skill_exec_first_limit_time, 13);
        assert_eq!(c.last_combo_skill_exec_last_limit_time, 14);
        assert_eq!(c.last_combo_skill_exec_first_result, SkillResult(2));
        assert_eq!(c.last_combo_skill_exec_last_result, SkillResult(3));
    }

    #[test]
    fn attack_limit_time_accessors() {
        let mut x = DuelBot::default();
        x.set_last_attack_limit_time(SkillResult(1), 21);
        x.set_last_attacked_limit_time(SkillResult(8), 22);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(1)), 21);
        assert_eq!(x.get_last_attacked_limit_time(SkillResult(8)), 22);
        assert_eq!(x.skill_result_context.last_attack_limit_time[0], 21);
        assert_eq!(x.skill_result_context.last_attacked_limit_time[7], 22);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(8)), 0);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(0)), 0);
    }

    #[test]
    fn record_getters_read_own_field() {
        let rec = DuelBotAbilityRecord {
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
        };
        let x = DuelBot {
            ability_data: rec,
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
        ];
        let want: [i16; 24] = core::array::from_fn(|i| 101 + i16::try_from(i).unwrap_or(0));
        assert_eq!(got, want);
    }
}
