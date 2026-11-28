//! `SkillResultContext` (lift: `GameDaemonFwd.h`, PDB class of size 0xB0): the combo skill and attack limit
//! times that `Pc` and `DuelBot` keep.
//!
//! LIFT: the PDB has no out-of-line function of this class. `Pc` and `DuelBot` read the members inline. R15 has
//! no C++ file for it, thus the class has its own module, and the two owners call it.

/// PDB: `SkillResult`. The lift enum has no enumerators yet.
// ❓ The PDB enumerator names are not looked up. The attack limit arrays use the values 1 to 8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SkillResult(pub i32);

/// LIFT: the number of entries of `_lastAttackLimitTime` and `_lastAttackedLimitTime` (PDB `__int64 [8]`).
pub const ATTACK_LIMIT_TIME_COUNT: usize = 8;

/// PDB: `SkillResultContext`. The vfptr at +0 has no Rust field (the class has no ported virtual function).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillResultContext {
    /// PDB: `SkillResultContext::_lastComboSkill` (+0x8).
    pub last_combo_skill: u32,
    /// PDB: `SkillResultContext::_lastComboSkillFireLimitTime` (+0x10).
    pub last_combo_skill_fire_limit_time: i64,
    /// PDB: `SkillResultContext::_lastComboSkillExecFirstLimitTime` (+0x18).
    pub last_combo_skill_exec_first_limit_time: i64,
    /// PDB: `SkillResultContext::_lastComboSkillExecLastLimitTime` (+0x20).
    pub last_combo_skill_exec_last_limit_time: i64,
    /// PDB: `SkillResultContext::_lastComboSkillExecFirstResult` (+0x28).
    pub last_combo_skill_exec_first_result: SkillResult,
    /// PDB: `SkillResultContext::_lastComboSkillExecLastResult` (+0x2C).
    pub last_combo_skill_exec_last_result: SkillResult,
    /// PDB: `SkillResultContext::_lastAttackLimitTime` (+0x30). Index `result - 1`.
    pub last_attack_limit_time: [i64; ATTACK_LIMIT_TIME_COUNT],
    /// PDB: `SkillResultContext::_lastAttackedLimitTime` (+0x70). Index `result - 1`.
    pub last_attacked_limit_time: [i64; ATTACK_LIMIT_TIME_COUNT],
}

impl SkillResultContext {
    /// LIFT: inline `SkillResultContext::ClearLastComboSkillValue`. The PDB has no out-of-line body. The code is
    /// in `Pc::ClearLastComboSkillValue` (GameDaemon 0x4563f0). The attack limit arrays stay.
    pub fn clear_last_combo_skill_value(&mut self) {
        self.last_combo_skill = 0;
        self.last_combo_skill_fire_limit_time = 0;
        self.last_combo_skill_exec_first_limit_time = 0;
        self.last_combo_skill_exec_last_limit_time = 0;
        self.last_combo_skill_exec_first_result = SkillResult(0);
        self.last_combo_skill_exec_last_result = SkillResult(0);
    }

    /// LIFT: the array index `result - 1` of the inline accessors (Pc 0x4564e0, DuelBot 0x97330).
    ///
    /// The C++ has no bound check. A value out of 1 to 8 reads or writes next to the array (undefined). The
    /// port gives `None` for such a value.
    // ❓ Only IDA or a full caller list can tell if a caller gives a value out of 1 to 8.
    fn attack_index(result: SkillResult) -> Option<usize> {
        let index = usize::try_from(result.0.checked_sub(1)?).ok()?;
        (index < ATTACK_LIMIT_TIME_COUNT).then_some(index)
    }

    /// LIFT: inline read of `_lastAttackLimitTime[result - 1]`. Out of range gives 0 (see `attack_index`).
    pub fn get_last_attack_limit_time(&self, result: SkillResult) -> i64 {
        Self::attack_index(result)
            .and_then(|i| self.last_attack_limit_time.get(i).copied())
            .unwrap_or(0)
    }

    /// LIFT: inline write of `_lastAttackLimitTime[result - 1]`. Out of range writes nothing.
    pub fn set_last_attack_limit_time(&mut self, result: SkillResult, time: i64) {
        if let Some(slot) = Self::attack_index(result).and_then(|i| self.last_attack_limit_time.get_mut(i)) {
            *slot = time;
        }
    }

    /// LIFT: inline read of `_lastAttackedLimitTime[result - 1]`. Out of range gives 0 (see `attack_index`).
    pub fn get_last_attacked_limit_time(&self, result: SkillResult) -> i64 {
        Self::attack_index(result)
            .and_then(|i| self.last_attacked_limit_time.get(i).copied())
            .unwrap_or(0)
    }

    /// LIFT: inline write of `_lastAttackedLimitTime[result - 1]`. Out of range writes nothing.
    pub fn set_last_attacked_limit_time(&mut self, result: SkillResult, time: i64) {
        if let Some(slot) = Self::attack_index(result).and_then(|i| self.last_attacked_limit_time.get_mut(i))
        {
            *slot = time;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> SkillResultContext {
        SkillResultContext {
            last_combo_skill: 7,
            last_combo_skill_fire_limit_time: 1,
            last_combo_skill_exec_first_limit_time: 2,
            last_combo_skill_exec_last_limit_time: 3,
            last_combo_skill_exec_first_result: SkillResult(4),
            last_combo_skill_exec_last_result: SkillResult(5),
            last_attack_limit_time: [9; 8],
            last_attacked_limit_time: [10; 8],
        }
    }

    #[test]
    fn clear_last_combo_skill_value_keeps_arrays() {
        let mut c = filled();
        c.clear_last_combo_skill_value();
        let want = SkillResultContext {
            last_attack_limit_time: [9; 8],
            last_attacked_limit_time: [10; 8],
            ..SkillResultContext::default()
        };
        assert_eq!(c, want);
    }

    #[test]
    fn get_last_attack_limit_time_index_is_result_minus_one() {
        let mut c = SkillResultContext::default();
        c.set_last_attack_limit_time(SkillResult(1), 100);
        c.set_last_attack_limit_time(SkillResult(8), 800);
        assert_eq!(c.last_attack_limit_time[0], 100);
        assert_eq!(c.last_attack_limit_time[7], 800);
        assert_eq!(c.get_last_attack_limit_time(SkillResult(1)), 100);
        assert_eq!(c.get_last_attack_limit_time(SkillResult(8)), 800);
        assert_eq!(c.last_attacked_limit_time, [0; 8]);
    }

    #[test]
    fn get_last_attacked_limit_time_index_is_result_minus_one() {
        let mut c = SkillResultContext::default();
        c.set_last_attacked_limit_time(SkillResult(3), 30);
        assert_eq!(c.last_attacked_limit_time[2], 30);
        assert_eq!(c.get_last_attacked_limit_time(SkillResult(3)), 30);
        assert_eq!(c.last_attack_limit_time, [0; 8]);
    }

    #[test]
    fn attack_limit_time_out_of_range() {
        let mut c = filled();
        for r in [0, 9, -1, i32::MIN, i32::MAX] {
            c.set_last_attack_limit_time(SkillResult(r), 55);
            c.set_last_attacked_limit_time(SkillResult(r), 55);
            assert_eq!(c.get_last_attack_limit_time(SkillResult(r)), 0);
            assert_eq!(c.get_last_attacked_limit_time(SkillResult(r)), 0);
        }
        assert_eq!(c, filled());
    }
}
