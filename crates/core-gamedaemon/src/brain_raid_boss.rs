//! `BrainRaidBoss.h` and `BrainRaidBoss.cpp` (lift files `brainraidboss_h.cpp` and `brainraidboss_cpp.cpp`): the
//! state getters and the special state reset of the raid boss brain.
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold the same class, thus they share this
//! module.

/// PDB: `BrainConst::State`.
pub mod brain_const_state {
    /// PDB: `BrainConst::STATE_INVALID`.
    pub const STATE_INVALID: i32 = 0;
    /// PDB: `BrainConst::STATE_SPAWN`.
    pub const STATE_SPAWN: i32 = 1;
    /// PDB: `BrainConst::STATE_ACT_SEQ`.
    pub const STATE_ACT_SEQ: i32 = 2;
    /// PDB: `BrainConst::STATE_FOLLOW`.
    pub const STATE_FOLLOW: i32 = 3;
    /// PDB: `BrainConst::STATE_TALK`.
    pub const STATE_TALK: i32 = 4;
    /// PDB: `BrainConst::STATE_COMBAT_SEQ`.
    pub const STATE_COMBAT_SEQ: i32 = 5;
    /// PDB: `BrainConst::STATE_RETURN`.
    pub const STATE_RETURN: i32 = 6;
    /// PDB: `BrainConst::STATE_COUNT`.
    pub const STATE_COUNT: i32 = 7;
}

/// LIFT: the `BrainState` member that `BrainRaidBoss::GetState` gives. The C++ gives a `BrainState *` to one
/// of the four state members. The state classes are not ported yet, thus the port names the member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainRaidBossState {
    /// PDB: `BrainRaidBoss::_spawn` (+0xC08, `SpawnState`).
    Spawn,
    /// PDB: `BrainRaidBoss::_act` (+0xC10, `ActSeqState`).
    Act,
    /// PDB: `BrainRaidBoss::_combat` (+0xC20, `CombatSeqState`).
    Combat,
    /// PDB: `BrainRaidBoss::_return` (+0xC38, `ReturnState`).
    Return,
}

/// PDB: `CombatSeqState`.
///
/// LIFT: only the field that the ported code uses. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CombatSeqState {
    /// PDB: `CombatSeqState::_lastTargetId` (+0x10).
    pub last_target_id: u64,
}

/// LIFT: the length of `BrainRaidBoss::_specialTargets` (brainraidboss.h, `unsigned __int64 [12]`).
pub const SPECIAL_TARGET_COUNT: usize = 12;

/// PDB: `BrainRaidBoss`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrainRaidBoss {
    /// PDB: `BrainRaidBoss::_combat` (+0xC20).
    pub combat: CombatSeqState,
    /// PDB: `BrainRaidBoss::_specialTargets` (+0xC50). The `GameObject::Id` values of the special targets.
    pub special_targets: [u64; SPECIAL_TARGET_COUNT],
    /// PDB: `BrainRaidBoss::_specialRotateCount` (+0xCB0).
    pub special_rotate_count: i8,
}

impl BrainRaidBoss {
    /// PDB: `BrainRaidBoss::GetLastTargetId` (GameDaemon 0x634a0). It inlines `CombatSeqState::GetLastTargetId`.
    pub fn get_last_target_id(&self) -> u64 {
        self.combat.last_target_id
    }

    /// PDB: `BrainRaidBoss::InitSpecialState` (GameDaemon 0x63700). It clears the special targets and the rotate
    /// count.
    pub fn init_special_state(&mut self) {
        self.special_targets = [0; SPECIAL_TARGET_COUNT];
        self.special_rotate_count = 0;
    }

    /// PDB: `BrainRaidBoss::GetState` (GameDaemon 0x634b0).
    ///
    /// Spawn, act sequence, combat sequence and return give their member. Any other state gives `None` (null).
    pub fn get_state(&self, state: i32) -> Option<BrainRaidBossState> {
        match state {
            brain_const_state::STATE_SPAWN => Some(BrainRaidBossState::Spawn),
            brain_const_state::STATE_ACT_SEQ => Some(BrainRaidBossState::Act),
            brain_const_state::STATE_COMBAT_SEQ => Some(BrainRaidBossState::Combat),
            brain_const_state::STATE_RETURN => Some(BrainRaidBossState::Return),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_last_target_id_reads_combat() {
        let boss = BrainRaidBoss {
            combat: CombatSeqState { last_target_id: 77 },
            ..Default::default()
        };
        assert_eq!(boss.get_last_target_id(), 77);
    }

    #[test]
    fn init_special_state_clears() {
        let mut boss = BrainRaidBoss {
            combat: CombatSeqState { last_target_id: 5 },
            special_targets: [0xABCD; SPECIAL_TARGET_COUNT],
            special_rotate_count: 3,
        };
        boss.init_special_state();
        assert_eq!(boss.special_targets, [0; SPECIAL_TARGET_COUNT]);
        assert_eq!(boss.special_rotate_count, 0);
        assert_eq!(boss.combat.last_target_id, 5);
    }

    #[test]
    fn get_state_members() {
        let boss = BrainRaidBoss::default();
        assert_eq!(
            boss.get_state(brain_const_state::STATE_SPAWN),
            Some(BrainRaidBossState::Spawn)
        );
        assert_eq!(
            boss.get_state(brain_const_state::STATE_ACT_SEQ),
            Some(BrainRaidBossState::Act)
        );
        assert_eq!(
            boss.get_state(brain_const_state::STATE_COMBAT_SEQ),
            Some(BrainRaidBossState::Combat)
        );
        assert_eq!(
            boss.get_state(brain_const_state::STATE_RETURN),
            Some(BrainRaidBossState::Return)
        );
    }

    #[test]
    fn get_state_other_is_none() {
        let boss = BrainRaidBoss::default();
        for s in [
            brain_const_state::STATE_INVALID,
            brain_const_state::STATE_FOLLOW,
            brain_const_state::STATE_TALK,
            brain_const_state::STATE_COUNT,
            -1,
        ] {
            assert_eq!(boss.get_state(s), None);
        }
    }
}
