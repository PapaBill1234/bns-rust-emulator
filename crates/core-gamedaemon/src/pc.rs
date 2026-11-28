//! `Pc.h` (lift file `pc_h.cpp`): the hate flag and the combo skill accessors of `Pc`.

use crate::skill_result_context::{SkillResult, SkillResultContext};

/// PDB: `Pc`. Only the fields that the ported functions use.
// LIFT: the other `Pc` fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pc {
    /// PDB: `Pc::_exceptHate` (+0x4E30).
    pub except_hate: bool,
    /// PDB: `Pc::_skillResultContext` (+0x8CC8).
    pub skill_result_context: SkillResultContext,
}

impl Pc {
    /// PDB: `Pc::IsExceptHate` (GameDaemon 0x4563d0).
    pub fn is_except_hate(&self) -> bool {
        self.except_hate
    }

    /// PDB: `Pc::SetExceptHate` (GameDaemon 0x4563e0).
    pub fn set_except_hate(&mut self, except: bool) {
        self.except_hate = except;
    }

    /// PDB: `Pc::ClearLastComboSkillValue` (GameDaemon 0x4563f0).
    ///
    /// The C++ inlines `SkillResultContext::ClearLastComboSkillValue`.
    pub fn clear_last_combo_skill_value(&mut self) {
        self.skill_result_context.clear_last_combo_skill_value();
    }

    /// PDB: `Pc::GetLastComboSkill` (GameDaemon 0x456420).
    pub fn get_last_combo_skill(&self) -> u32 {
        self.skill_result_context.last_combo_skill
    }

    /// PDB: `Pc::SetLastComboSkill` (GameDaemon 0x456430).
    pub fn set_last_combo_skill(&mut self, skill: u32) {
        self.skill_result_context.last_combo_skill = skill;
    }

    /// PDB: `Pc::GetLastComboFireLimitTime` (GameDaemon 0x456440).
    pub fn get_last_combo_fire_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_fire_limit_time
    }

    /// PDB: `Pc::SetLastComboFireLimitTime` (GameDaemon 0x456450).
    pub fn set_last_combo_fire_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_fire_limit_time = time;
    }

    /// PDB: `Pc::GetLastComboExecFirstLimitTime` (GameDaemon 0x456460).
    pub fn get_last_combo_exec_first_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_exec_first_limit_time
    }

    /// PDB: `Pc::SetLastComboExecFirstLimitTime` (GameDaemon 0x456470).
    pub fn set_last_combo_exec_first_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_exec_first_limit_time = time;
    }

    /// PDB: `Pc::GetLastComboExecLastLimitTime` (GameDaemon 0x456480).
    pub fn get_last_combo_exec_last_limit_time(&self) -> i64 {
        self.skill_result_context.last_combo_skill_exec_last_limit_time
    }

    /// PDB: `Pc::SetLastComboExecLastLimitTime` (GameDaemon 0x456490).
    pub fn set_last_combo_exec_last_limit_time(&mut self, time: i64) {
        self.skill_result_context.last_combo_skill_exec_last_limit_time = time;
    }

    /// PDB: `Pc::GetLastComboExecFirstResult` (GameDaemon 0x4564a0).
    pub fn get_last_combo_exec_first_result(&self) -> SkillResult {
        self.skill_result_context.last_combo_skill_exec_first_result
    }

    /// PDB: `Pc::SetLastComboExecFirstResult` (GameDaemon 0x4564b0).
    pub fn set_last_combo_exec_first_result(&mut self, result: SkillResult) {
        self.skill_result_context.last_combo_skill_exec_first_result = result;
    }

    /// PDB: `Pc::GetLastComboExecLastResult` (GameDaemon 0x4564c0).
    pub fn get_last_combo_exec_last_result(&self) -> SkillResult {
        self.skill_result_context.last_combo_skill_exec_last_result
    }

    /// PDB: `Pc::SetLastComboExecLastResult` (GameDaemon 0x4564d0).
    pub fn set_last_combo_exec_last_result(&mut self, result: SkillResult) {
        self.skill_result_context.last_combo_skill_exec_last_result = result;
    }

    /// PDB: `Pc::GetLastAttackLimitTime` (GameDaemon 0x4564e0).
    pub fn get_last_attack_limit_time(&self, result: SkillResult) -> i64 {
        self.skill_result_context.get_last_attack_limit_time(result)
    }

    /// PDB: `Pc::SetLastAttackLimitTime` (GameDaemon 0x4564f0).
    pub fn set_last_attack_limit_time(&mut self, result: SkillResult, time: i64) {
        self.skill_result_context.set_last_attack_limit_time(result, time);
    }

    /// PDB: `Pc::GetLastAttackedLimitTime` (GameDaemon 0x456500).
    pub fn get_last_attacked_limit_time(&self, result: SkillResult) -> i64 {
        self.skill_result_context.get_last_attacked_limit_time(result)
    }

    /// PDB: `Pc::SetLastAttackedLimitTime` (GameDaemon 0x456510).
    pub fn set_last_attacked_limit_time(&mut self, result: SkillResult, time: i64) {
        self.skill_result_context
            .set_last_attacked_limit_time(result, time);
    }

    /// PDB: `Pc::GetSkillResultContext` (GameDaemon 0x456520).
    pub fn get_skill_result_context(&mut self) -> &mut SkillResultContext {
        &mut self.skill_result_context
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_except_hate_round_trip() {
        let mut pc = Pc::default();
        assert!(!pc.is_except_hate());
        pc.set_except_hate(true);
        assert!(pc.is_except_hate());
        pc.set_except_hate(false);
        assert!(!pc.is_except_hate());
    }

    #[test]
    fn clear_last_combo_skill_value_keeps_attack_times() {
        let mut pc = Pc::default();
        pc.set_last_combo_skill(5);
        pc.set_last_combo_exec_last_result(SkillResult(2));
        pc.set_last_attack_limit_time(SkillResult(2), 40);
        pc.clear_last_combo_skill_value();
        assert_eq!(pc.get_last_combo_skill(), 0);
        assert_eq!(pc.get_last_combo_exec_last_result(), SkillResult(0));
        assert_eq!(pc.get_last_attack_limit_time(SkillResult(2)), 40);
    }

    #[test]
    fn get_skill_result_context_gives_the_member() {
        let mut pc = Pc::default();
        pc.get_skill_result_context().last_combo_skill = 9;
        assert_eq!(pc.get_last_combo_skill(), 9);
    }

    #[test]
    fn combo_skill_accessors() {
        let mut x = Pc::default();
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
        let mut x = Pc::default();
        x.set_last_attack_limit_time(SkillResult(1), 21);
        x.set_last_attacked_limit_time(SkillResult(8), 22);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(1)), 21);
        assert_eq!(x.get_last_attacked_limit_time(SkillResult(8)), 22);
        assert_eq!(x.skill_result_context.last_attack_limit_time[0], 21);
        assert_eq!(x.skill_result_context.last_attacked_limit_time[7], 22);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(8)), 0);
        assert_eq!(x.get_last_attack_limit_time(SkillResult(0)), 0);
    }
}
