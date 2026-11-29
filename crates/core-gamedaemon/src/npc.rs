//! `Npc.h` (lift file `npc_h.cpp`): the record getters of `Npc`.

/// PDB: `Data::NpcRecord`. Only the fields that the ported getters read.
// LIFT: the C++ reads the fields through `Npc::_data` (`Data::NpcRecordPtr`, +0xC50). The port keeps a
// copy of the read fields until the data tables are ported. The PDB offsets are in the field docs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcRecord {
    /// PDB: `Data::NpcRecord::attack_hit_value_modify` (+0x878).
    pub attack_hit_value_modify: i16,
    /// PDB: `Data::NpcRecord::attack_critical_value_modify` (+0x87A).
    pub attack_critical_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_critical_value_modify` (+0x87C).
    pub defend_critical_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_dodge_value_modify` (+0x87E).
    pub defend_dodge_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_parry_value_modify` (+0x880).
    pub defend_parry_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_physical_value_modify` (+0x882).
    pub defend_physical_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_force_value_modify` (+0x884).
    pub defend_force_value_modify: i16,
    /// PDB: `Data::NpcRecord::attack_stiff_duration_value_modify` (+0x886).
    pub attack_stiff_duration_value_modify: i16,
    /// PDB: `Data::NpcRecord::defend_stiff_duration_value_modify` (+0x888).
    pub defend_stiff_duration_value_modify: i16,
    /// PDB: `Data::NpcRecord::cast_duration_value_modify` (+0x88A).
    pub cast_duration_value_modify: i16,
    /// PDB: `Data::NpcRecord::attack_critical_damage_modify` (+0x88C).
    pub attack_critical_damage_modify: i16,
    /// PDB: `Data::NpcRecord::defend_critical_damage_modify` (+0x88E).
    pub defend_critical_damage_modify: i16,
    /// PDB: `Data::NpcRecord::attack_pierce_modify` (+0x890).
    pub attack_pierce_modify: i16,
    /// PDB: `Data::NpcRecord::attack_parry_pierce_modify` (+0x892).
    pub attack_parry_pierce_modify: i16,
    /// PDB: `Data::NpcRecord::defend_parry_reduce_modify` (+0x894).
    pub defend_parry_reduce_modify: i16,
    /// PDB: `Data::NpcRecord::attack_perfect_parry_damage_modify` (+0x896).
    pub attack_perfect_parry_damage_modify: i16,
    /// PDB: `Data::NpcRecord::defend_perfect_parry_reduce_modify` (+0x898).
    pub defend_perfect_parry_reduce_modify: i16,
    /// PDB: `Data::NpcRecord::attack_counter_damage_modify` (+0x89A).
    pub attack_counter_damage_modify: i16,
    /// PDB: `Data::NpcRecord::defend_counter_reduce_modify` (+0x89C).
    pub defend_counter_reduce_modify: i16,
    /// PDB: `Data::NpcRecord::heal_power_modify` (+0x874).
    pub heal_power_modify: i16,
    /// PDB: `Data::NpcRecord::aoe_defend_power_modify` (+0x876).
    pub aoe_defend_power_modify: i16,
    /// PDB: `Data::NpcRecord::abnormal_attack_power_modify` (+0x86E).
    pub abnormal_attack_power_modify: i16,
    /// PDB: `Data::NpcRecord::abnormal_defend_power_modify` (+0x870).
    pub abnormal_defend_power_modify: i16,
    /// PDB: `Data::NpcRecord::hate_power_modify` (+0x872).
    pub hate_power_modify: i16,
    /// PDB: `Data::NpcRecord::attack_attribute_modify` (+0x8D4).
    pub attack_attribute_modify: i16,
    /// PDB: `Data::NpcRecord::r_attack_aoe_pierce_modify` (+0x90C).
    pub r_attack_aoe_pierce_modify: i16,
    /// PDB: `Data::NpcRecord::r_attack_abnormal_hit_modify` (+0x90E).
    pub r_attack_abnormal_hit_modify: i16,
    /// PDB: `Data::NpcRecord::r_defend_abnormal_dodge_modify` (+0x910).
    pub r_defend_abnormal_dodge_modify: i16,
    /// PDB: `Data::NpcRecord::r_support_power_modify` (+0x912).
    pub r_support_power_modify: i16,
    /// PDB: `Data::NpcRecord::r_hypermove_power_modify` (+0x914).
    pub r_hypermove_power_modify: i16,
    /// PDB: `Data::NpcRecord::key` (+0x8). Card gd-6.
    pub key: u64,
    /// PDB: `Data::NpcRecord::brain_parameters` (+0x20). Card gd-6.
    pub brain_parameters: u64,
    /// PDB: `Data::NpcRecord::radius` (+0x34). Card gd-6.
    pub radius: i16,
    /// PDB: `Data::NpcRecord::formal_radius` (+0x36). Card gd-6.
    pub formal_radius: i16,
    /// PDB: `Data::NpcRecord::scale` (+0x38). Card gd-6.
    pub scale: i16,
    /// PDB: `Data::NpcRecord::immune_skill_attribute` (+0x4C). Card gd-6.
    pub immune_skill_attribute: [i8; 8],
    /// PDB: `Data::NpcRecord::check_challenge` (+0x8D6). Card gd-6.
    pub check_challenge: [i8; 17],
    /// PDB: `Data::NpcRecord::challenge_difficulty_type` (+0x8E7). Card gd-6.
    pub challenge_difficulty_type: [i8; 17],
}

/// PDB: `Npc`. Only the field that the ported getters read.
// LIFT: the other `Npc` fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Npc {
    /// PDB: `Npc::_data` (`Data::NpcRecordPtr`, +0xC50). The record that the pointer gives.
    pub data: NpcRecord,
}

impl Npc {
    /// PDB: `Npc::GetAttackHitValueModify` (GameDaemon 0x27380).
    pub fn get_attack_hit_value_modify(&self) -> i16 {
        self.data.attack_hit_value_modify
    }

    /// PDB: `Npc::GetAttackCriticalValueModify` (GameDaemon 0x27390).
    pub fn get_attack_critical_value_modify(&self) -> i16 {
        self.data.attack_critical_value_modify
    }

    /// PDB: `Npc::GetDefendCriticalValueModify` (GameDaemon 0x273a0).
    pub fn get_defend_critical_value_modify(&self) -> i16 {
        self.data.defend_critical_value_modify
    }

    /// PDB: `Npc::GetDefendDodgeValueModify` (GameDaemon 0x273b0).
    pub fn get_defend_dodge_value_modify(&self) -> i16 {
        self.data.defend_dodge_value_modify
    }

    /// PDB: `Npc::GetDefendParryValueModify` (GameDaemon 0x273c0).
    pub fn get_defend_parry_value_modify(&self) -> i16 {
        self.data.defend_parry_value_modify
    }

    /// PDB: `Npc::GetDefendPhysicalValueModify` (GameDaemon 0x273d0).
    pub fn get_defend_physical_value_modify(&self) -> i16 {
        self.data.defend_physical_value_modify
    }

    /// PDB: `Npc::GetDefendForceValueModify` (GameDaemon 0x273e0).
    pub fn get_defend_force_value_modify(&self) -> i16 {
        self.data.defend_force_value_modify
    }

    /// PDB: `Npc::GetAttackStiffDurationValueModify` (GameDaemon 0x273f0).
    pub fn get_attack_stiff_duration_value_modify(&self) -> i16 {
        self.data.attack_stiff_duration_value_modify
    }

    /// PDB: `Npc::GetDefendStiffDurationValueModify` (GameDaemon 0x27400).
    pub fn get_defend_stiff_duration_value_modify(&self) -> i16 {
        self.data.defend_stiff_duration_value_modify
    }

    /// PDB: `Npc::GetCastDurationValueModify` (GameDaemon 0x27410).
    pub fn get_cast_duration_value_modify(&self) -> i16 {
        self.data.cast_duration_value_modify
    }

    /// PDB: `Npc::GetAttackCriticalDamageModify` (GameDaemon 0x27420).
    pub fn get_attack_critical_damage_modify(&self) -> i16 {
        self.data.attack_critical_damage_modify
    }

    /// PDB: `Npc::GetDefendCriticalDamageModify` (GameDaemon 0x27430).
    pub fn get_defend_critical_damage_modify(&self) -> i16 {
        self.data.defend_critical_damage_modify
    }

    /// PDB: `Npc::GetAttackPierceModify` (GameDaemon 0x27440).
    pub fn get_attack_pierce_modify(&self) -> i16 {
        self.data.attack_pierce_modify
    }

    /// PDB: `Npc::GetAttackParryPierceModify` (GameDaemon 0x27450).
    pub fn get_attack_parry_pierce_modify(&self) -> i16 {
        self.data.attack_parry_pierce_modify
    }

    /// PDB: `Npc::GetDefendParryReduceModify` (GameDaemon 0x27460).
    pub fn get_defend_parry_reduce_modify(&self) -> i16 {
        self.data.defend_parry_reduce_modify
    }

    /// PDB: `Npc::GetAttackPerfectParryDamageModify` (GameDaemon 0x27470).
    pub fn get_attack_perfect_parry_damage_modify(&self) -> i16 {
        self.data.attack_perfect_parry_damage_modify
    }

    /// PDB: `Npc::GetDefendPerfectParryReduceModify` (GameDaemon 0x27480).
    pub fn get_defend_perfect_parry_reduce_modify(&self) -> i16 {
        self.data.defend_perfect_parry_reduce_modify
    }

    /// PDB: `Npc::GetAttackCounterDamageModify` (GameDaemon 0x27490).
    pub fn get_attack_counter_damage_modify(&self) -> i16 {
        self.data.attack_counter_damage_modify
    }

    /// PDB: `Npc::GetDefendCounterReduceModify` (GameDaemon 0x274a0).
    pub fn get_defend_counter_reduce_modify(&self) -> i16 {
        self.data.defend_counter_reduce_modify
    }

    /// PDB: `Npc::GetHealPowerModify` (GameDaemon 0x274b0).
    pub fn get_heal_power_modify(&self) -> i16 {
        self.data.heal_power_modify
    }

    /// PDB: `Npc::GetAOEDefendPowerModify` (GameDaemon 0x274c0).
    pub fn get_aoe_defend_power_modify(&self) -> i16 {
        self.data.aoe_defend_power_modify
    }

    /// PDB: `Npc::GetAbnormalAttackPowerModify` (GameDaemon 0x274d0).
    pub fn get_abnormal_attack_power_modify(&self) -> i16 {
        self.data.abnormal_attack_power_modify
    }

    /// PDB: `Npc::GetAbnormalDefendPowerModify` (GameDaemon 0x274e0).
    pub fn get_abnormal_defend_power_modify(&self) -> i16 {
        self.data.abnormal_defend_power_modify
    }

    /// PDB: `Npc::GetHatePowerModify` (GameDaemon 0x274f0).
    pub fn get_hate_power_modify(&self) -> i16 {
        self.data.hate_power_modify
    }

    /// PDB: `Npc::GetAttackAttributeModify` (GameDaemon 0x27500).
    pub fn get_attack_attribute_modify(&self) -> i16 {
        self.data.attack_attribute_modify
    }

    /// PDB: `Npc::GetRAttackAoePierceModify` (GameDaemon 0x27510).
    pub fn get_r_attack_aoe_pierce_modify(&self) -> i16 {
        self.data.r_attack_aoe_pierce_modify
    }

    /// PDB: `Npc::GetRAttackAbnormalHitModify` (GameDaemon 0x27520).
    pub fn get_r_attack_abnormal_hit_modify(&self) -> i16 {
        self.data.r_attack_abnormal_hit_modify
    }

    /// PDB: `Npc::GetRDefendAbnormalDodgeModify` (GameDaemon 0x27530).
    pub fn get_r_defend_abnormal_dodge_modify(&self) -> i16 {
        self.data.r_defend_abnormal_dodge_modify
    }

    /// PDB: `Npc::GetRSupportPowerModify` (GameDaemon 0x27540).
    pub fn get_r_support_power_modify(&self) -> i16 {
        self.data.r_support_power_modify
    }

    /// PDB: `Npc::GetRHypermovePowerModify` (GameDaemon 0x27550).
    pub fn get_r_hypermove_power_modify(&self) -> i16 {
        self.data.r_hypermove_power_modify
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_getters_read_own_field() {
        let rec = NpcRecord {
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
            ..NpcRecord::default()
        };
        let x = Npc { data: rec };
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
}
