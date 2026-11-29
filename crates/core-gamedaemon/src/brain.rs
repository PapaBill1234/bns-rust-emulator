//! `BrainBase.cpp`, `BrainBoss.h`/`.cpp`, `BrainCitizen.h`, `BrainFollower.h`, `BrainMonster.h` and
//! `BrainMonsterTalkable.h` (lift files `brainbase_cpp.cpp`, `brainboss_h.cpp`, `brainboss_cpp.cpp`,
//! `braincitizen_h.cpp`, `brainfollower_h.cpp`, `brainmonster_h.cpp`, `brainmonstertalkable_h.cpp`): the brain
//! state stack and the state getters of the NPC brains.
//!
//! LIFT: R15 asks for one module for each C++ file. Each file has one to four small functions on the same
//! brain family, thus they share this module.

use crate::brain_raid_boss::{CombatSeqState, brain_const_state};

/// LIFT: the `BrainState` member that a `GetState` gives. The C++ gives a `BrainState *` to one state member.
/// The state classes are not ported yet, thus the port names the member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainStateMember {
    /// `_spawn` (`SpawnState`).
    Spawn,
    /// `_act` (`ActSeqState`).
    Act,
    /// `_follow` (`FollowState`).
    Follow,
    /// `_talk` (`TalkState`).
    Talk,
    /// `_combat` (`CombatSeqState`).
    Combat,
    /// `_return` (`ReturnState`).
    Return,
}

/// PDB: `ActSeqState`. Only the state id getter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActSeqState;

impl ActSeqState {
    /// PDB: `ActSeqState::GetState` (GameDaemon 0x4c380). The state id of the act sequence state.
    // ❓ The lift has no body for this address (the linker folds it with a getter). The value follows the PDB
    // enumerator `BrainConst::STATE_ACT_SEQ`, the state that `BrainRaidBoss::GetState` maps to `_act`.
    pub fn get_state(&self) -> i32 {
        brain_const_state::STATE_ACT_SEQ
    }
}

/// LIFT: the length of `BrainBase::_stack` (brainbase.h, `BrainConst::State [16]`).
pub const BRAIN_STACK_SIZE: usize = 16;

/// PDB: `BrainBase`. Only the fields that the ported functions use.
// LIFT: the other `BrainBase` fields come with later cards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrainBase {
    /// PDB: `BrainBase::_hates` (+0x8). The creature id of each hate target.
    // LIFT: the C++ has an array of `HateTarget` and a count `_hateMax` (+0x10). The port keeps the ids only.
    pub hates: Vec<u64>,
    /// PDB: `Npc::Id` of `BrainBase::_npc` (+0x20). For the logs only.
    pub npc_id: u64,
    /// PDB: `Npc::_data->alias` of `BrainBase::_npc`. For the logs only.
    pub npc_alias: String,
    /// PDB: `BrainBase::_stack` (+0x34).
    pub stack: [i32; BRAIN_STACK_SIZE],
    /// PDB: `BrainBase::_top` (+0x74).
    pub top: i32,
    /// PDB: `BrainBase::_curTargetIndex` (+0x12).
    pub cur_target_index: i8,
    /// PDB: `BrainBase::_hateTourValue` (+0x13).
    pub hate_tour_value: u8,
}

impl BrainBase {
    /// LIFT: the inline `BrainBase::GetState` of lift file `brainbase_h.cpp`. The state at the top of the stack,
    /// or `STATE_INVALID` when `_top` is not in 0..16.
    fn top_state(&self) -> i32 {
        usize::try_from(self.top)
            .ok()
            .and_then(|i| self.stack.get(i))
            .copied()
            .unwrap_or(brain_const_state::STATE_INVALID)
    }

    /// PDB: `BrainBase::IsPeace` (GameDaemon 0x34f040).
    ///
    /// True when the top state is not a combat state (`STATE_COMBAT_SEQ` or `STATE_RETURN`).
    pub fn is_peace(&self) -> bool {
        !matches!(
            self.top_state(),
            brain_const_state::STATE_COMBAT_SEQ | brain_const_state::STATE_RETURN
        )
    }

    /// PDB: `BrainBase::ResetAllHates` (GameDaemon 0x400d10).
    ///
    /// Calls the virtual `ResetHateByIndex(i, reason)` for each hate slot. Then the current target index is -1
    /// and the hate tour value is 0.
    // LIFT: `_hateMax` is the length of `hates`. The virtual slot is the closure.
    pub fn reset_all_hates(
        &mut self,
        reason: &str,
        mut reset_hate_by_index: impl FnMut(&mut Self, i32, &str),
    ) {
        let hate_max = i32::try_from(self.hates.len()).unwrap_or(i32::MAX);
        for i in 0..hate_max {
            reset_hate_by_index(self, i, reason);
        }
        self.cur_target_index = -1;
        self.hate_tour_value = 0;
    }

    /// PDB: `BrainBase::pushState` (GameDaemon 0x402910).
    ///
    /// An overflow writes the C++ log, resets the stack to `STATE_SPAWN` and then writes `state` at 0.
    pub fn push_state(&mut self, state: i32) {
        self.top += 1;
        if self.top >= 16 {
            tracing::error!(
                "[brain], invalid brain stack; brain stack overflow, npc-id:{:#x}, npc-alias:{}",
                self.npc_id,
                self.npc_alias
            );
            self.top = 0;
            self.stack[0] = brain_const_state::STATE_SPAWN;
        }
        // LIFT: `top` is in 0..16 here (the C++ has no lower check; a push after an underflow is not possible).
        if let Some(slot) = usize::try_from(self.top).ok().and_then(|i| self.stack.get_mut(i)) {
            *slot = state;
        }
    }

    /// PDB: `BrainBase::popState` (GameDaemon 0x4029a0).
    ///
    /// An underflow writes the C++ log and gives `def` (the stack keeps `def` at 0).
    pub fn pop_state(&mut self, def: i32) -> i32 {
        self.top -= 1;
        if self.top < 0 {
            tracing::error!(
                "[brain], invalid brain stack; brain stack underflow, npc-id:{:#x}, npc-alias:{}",
                self.npc_id,
                self.npc_alias
            );
            self.top = 0;
            self.stack[0] = def;
        }
        usize::try_from(self.top)
            .ok()
            .and_then(|i| self.stack.get(i))
            .copied()
            .unwrap_or(def)
    }
}

/// PDB: `BrainBoss::BOSS_HATE_LIST_EMPTIED_STATE_READY`.
pub const BOSS_HATE_LIST_EMPTIED_STATE_READY: i32 = 0;

/// PDB: `BrainBoss`. Only the fields that the ported functions use.
// LIFT: the other `BrainBoss` fields come with later cards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrainBoss {
    /// The `BrainBase` part (+0x0).
    pub base: BrainBase,
    /// PDB: `BrainBoss::_boss` (+0xA0). `true` when the `BossNpc` pointer is not null.
    pub has_boss: bool,
    /// PDB: `BrainBoss::_combat` (+0x4A8).
    pub combat: CombatSeqState,
    /// PDB: `BrainBoss::_specialTargets` (+0x4D8).
    pub special_targets: [u64; 6],
    /// PDB: `BrainBoss::_specialRotateCount` (+0x508).
    pub special_rotate_count: i8,
    /// PDB: `BrainBoss::_BossHateListEmptiedState` (+0x50C).
    pub boss_hate_list_emptied_state: i32,
}

impl BrainBoss {
    /// PDB: `BrainBoss::GetLastTargetId` (GameDaemon 0x79c60).
    pub fn get_last_target_id(&self) -> u64 {
        self.combat.last_target_id
    }

    /// PDB: `BrainBoss::GetState` (GameDaemon 0x79c70).
    pub fn get_state(&self, state: i32) -> Option<BrainStateMember> {
        match state {
            brain_const_state::STATE_SPAWN => Some(BrainStateMember::Spawn),
            brain_const_state::STATE_ACT_SEQ => Some(BrainStateMember::Act),
            brain_const_state::STATE_COMBAT_SEQ => Some(BrainStateMember::Combat),
            brain_const_state::STATE_RETURN => Some(BrainStateMember::Return),
            _ => None,
        }
    }

    /// PDB: `BrainBoss::InitSpecialState` (GameDaemon 0x7c9f0).
    pub fn init_special_state(&mut self) {
        self.special_targets = [0; 6];
        self.special_rotate_count = 0;
    }

    /// PDB: `BrainBoss::checkPCHateListEmptied` (GameDaemon 0x7d2e0).
    ///
    /// False with no boss or a state other than ready. Else true when no hate target has the id type 1 or 2.
    pub fn check_pc_hate_list_emptied(&self) -> bool {
        if !self.has_boss || self.boss_hate_list_emptied_state != BOSS_HATE_LIST_EMPTIED_STATE_READY {
            return false;
        }
        // ❓ PDB name of the inline id-type helper (high 16 bits of the id) and of the values 1 and 2.
        !self
            .base
            .hates
            .iter()
            .any(|id| matches!(u16::try_from(id >> 48), Ok(1 | 2)))
    }
}

/// PDB: `BrainCitizen::GetState` (GameDaemon 0x402a80).
pub fn brain_citizen_get_state(state: i32) -> Option<BrainStateMember> {
    match state {
        brain_const_state::STATE_SPAWN => Some(BrainStateMember::Spawn),
        brain_const_state::STATE_ACT_SEQ => Some(BrainStateMember::Act),
        brain_const_state::STATE_TALK => Some(BrainStateMember::Talk),
        _ => None,
    }
}

/// PDB: `BrainFollower`. Only the field that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrainFollower {
    /// PDB: `BrainFollower::_combat` (+0x468).
    pub combat: CombatSeqState,
}

impl BrainFollower {
    /// PDB: `BrainFollower::GetLastTargetId` (GameDaemon 0x402db0).
    pub fn get_last_target_id(&self) -> u64 {
        self.combat.last_target_id
    }

    /// PDB: `BrainFollower::GetState` (GameDaemon 0x402dc0).
    pub fn get_state(&self, state: i32) -> Option<BrainStateMember> {
        match state {
            brain_const_state::STATE_SPAWN => Some(BrainStateMember::Spawn),
            brain_const_state::STATE_ACT_SEQ => Some(BrainStateMember::Act),
            brain_const_state::STATE_FOLLOW => Some(BrainStateMember::Follow),
            brain_const_state::STATE_COMBAT_SEQ => Some(BrainStateMember::Combat),
            _ => None,
        }
    }
}

/// PDB: `BrainMonster`. Only the field that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrainMonster {
    /// PDB: `BrainMonster::_combat` (+0x440).
    pub combat: CombatSeqState,
}

impl BrainMonster {
    /// PDB: `BrainMonster::GetLastTargetId` (GameDaemon 0x402d60).
    pub fn get_last_target_id(&self) -> u64 {
        self.combat.last_target_id
    }

    /// PDB: `BrainMonster::GetState` (GameDaemon 0x402d70).
    pub fn get_state(&self, state: i32) -> Option<BrainStateMember> {
        match state {
            brain_const_state::STATE_SPAWN => Some(BrainStateMember::Spawn),
            brain_const_state::STATE_ACT_SEQ => Some(BrainStateMember::Act),
            brain_const_state::STATE_COMBAT_SEQ => Some(BrainStateMember::Combat),
            brain_const_state::STATE_RETURN => Some(BrainStateMember::Return),
            _ => None,
        }
    }
}

/// PDB: `BrainMonsterTalkable::GetState` (GameDaemon 0x630e0).
pub fn brain_monster_talkable_get_state(state: i32) -> Option<BrainStateMember> {
    match state {
        brain_const_state::STATE_SPAWN => Some(BrainStateMember::Spawn),
        brain_const_state::STATE_ACT_SEQ => Some(BrainStateMember::Act),
        brain_const_state::STATE_TALK => Some(BrainStateMember::Talk),
        brain_const_state::STATE_COMBAT_SEQ => Some(BrainStateMember::Combat),
        brain_const_state::STATE_RETURN => Some(BrainStateMember::Return),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn act_seq_state_get_state_is_act_seq() {
        assert_eq!(ActSeqState.get_state(), 2);
    }

    use crate::brain_raid_boss::brain_const_state::*;

    #[test]
    fn push_state_writes_top() {
        let mut b = BrainBase::default();
        b.push_state(STATE_COMBAT_SEQ);
        assert_eq!((b.top, b.stack[1]), (1, STATE_COMBAT_SEQ));
    }

    #[test]
    fn push_state_overflow_resets() {
        let mut b = BrainBase {
            top: 15,
            ..Default::default()
        };
        b.push_state(STATE_RETURN);
        assert_eq!((b.top, b.stack[0]), (0, STATE_RETURN));
    }

    #[test]
    fn pop_state_reads_below() {
        let mut b = BrainBase {
            top: 2,
            ..Default::default()
        };
        b.stack[1] = STATE_TALK;
        assert_eq!(b.pop_state(STATE_SPAWN), STATE_TALK);
        assert_eq!(b.top, 1);
    }

    #[test]
    fn pop_state_underflow_gives_def() {
        let mut b = BrainBase::default();
        b.stack[0] = STATE_TALK;
        assert_eq!(b.pop_state(STATE_ACT_SEQ), STATE_ACT_SEQ);
        assert_eq!((b.top, b.stack[0]), (0, STATE_ACT_SEQ));
    }

    #[test]
    fn is_peace_branches() {
        let mut b = BrainBase::default();
        b.stack[0] = STATE_TALK;
        assert!(b.is_peace(), "talk");
        b.stack[0] = STATE_COMBAT_SEQ;
        assert!(!b.is_peace(), "combat");
        b.stack[0] = STATE_RETURN;
        assert!(!b.is_peace(), "return");
        b.top = 16;
        assert!(b.is_peace(), "top out of range gives STATE_INVALID");
    }

    #[test]
    fn reset_all_hates_calls_each_slot() {
        let mut b = BrainBase {
            hates: vec![1, 2, 3],
            cur_target_index: 2,
            hate_tour_value: 9,
            ..Default::default()
        };
        let mut seen = Vec::new();
        b.reset_all_hates("why", |_, i, r| seen.push((i, r.to_owned())));
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[2], (2, "why".to_owned()));
        assert_eq!((b.cur_target_index, b.hate_tour_value), (-1, 0));
    }

    #[test]
    fn brain_boss_getters() {
        let mut b = BrainBoss {
            combat: CombatSeqState { last_target_id: 9 },
            special_targets: [1; 6],
            special_rotate_count: 4,
            ..Default::default()
        };
        assert_eq!(b.get_last_target_id(), 9);
        assert_eq!(b.get_state(STATE_RETURN), Some(BrainStateMember::Return));
        assert_eq!(b.get_state(STATE_TALK), None);
        b.init_special_state();
        assert_eq!((b.special_targets, b.special_rotate_count), ([0; 6], 0));
    }

    #[test]
    fn check_pc_hate_list_emptied_branches() {
        let mut b = BrainBoss::default();
        assert!(!b.check_pc_hate_list_emptied(), "no boss");
        b.has_boss = true;
        b.boss_hate_list_emptied_state = 1;
        assert!(!b.check_pc_hate_list_emptied(), "not ready");
        b.boss_hate_list_emptied_state = BOSS_HATE_LIST_EMPTIED_STATE_READY;
        b.base.hates = vec![3 << 48];
        assert!(b.check_pc_hate_list_emptied(), "no pc");
        b.base.hates.push((2 << 48) | 7);
        assert!(!b.check_pc_hate_list_emptied(), "pc found");
    }

    #[test]
    fn other_brain_get_state() {
        assert_eq!(brain_citizen_get_state(STATE_TALK), Some(BrainStateMember::Talk));
        assert_eq!(brain_citizen_get_state(STATE_COMBAT_SEQ), None);
        let f = BrainFollower {
            combat: CombatSeqState { last_target_id: 3 },
        };
        assert_eq!(f.get_last_target_id(), 3);
        assert_eq!(f.get_state(STATE_FOLLOW), Some(BrainStateMember::Follow));
        assert_eq!(f.get_state(STATE_RETURN), None);
        let m = BrainMonster {
            combat: CombatSeqState { last_target_id: 4 },
        };
        assert_eq!(m.get_last_target_id(), 4);
        assert_eq!(m.get_state(STATE_RETURN), Some(BrainStateMember::Return));
        assert_eq!(m.get_state(STATE_FOLLOW), None);
        assert_eq!(
            brain_monster_talkable_get_state(STATE_COMBAT_SEQ),
            Some(BrainStateMember::Combat)
        );
        assert_eq!(brain_monster_talkable_get_state(STATE_FOLLOW), None);
    }
}
