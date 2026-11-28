//! `BrainRaidBoss.h` (lift file `brainraidboss_h.cpp`): the state getters of the raid boss brain.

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

/// PDB: `BrainRaidBoss`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrainRaidBoss {
    /// PDB: `BrainRaidBoss::_combat` (+0xC20).
    pub combat: CombatSeqState,
}

impl BrainRaidBoss {
    /// PDB: `BrainRaidBoss::GetLastTargetId` (GameDaemon 0x634a0). It inlines `CombatSeqState::GetLastTargetId`.
    pub fn get_last_target_id(&self) -> u64 {
        self.combat.last_target_id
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
        };
        assert_eq!(boss.get_last_target_id(), 77);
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
