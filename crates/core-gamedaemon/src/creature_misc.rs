//! `Creature.cpp` (lift file `creature_cpp_1.cpp`): the faction join test, the combat side test, the abnormal
//! state and the move context reset.

/// PDB: `CreatureMoveCtx` (with no `cell`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureMoveCtx {
    /// PDB: `CreatureMoveCtx::fallStartZ`.
    pub fall_start_z: i32,
    /// PDB: `CreatureMoveCtx::jumpStartZ`.
    pub jump_start_z: i32,
    /// PDB: `CreatureMoveCtx::jumpTopZ`.
    pub jump_top_z: i32,
    /// PDB: `CreatureMoveCtx::lastHyperMoveTime`.
    pub last_hyper_move_time: i64,
    /// PDB: `CreatureMoveCtx::hyperEnergyPoint`.
    pub hyper_energy_point: i32,
    /// PDB: `CreatureMoveCtx::lastGlideTime`.
    pub last_glide_time: i64,
    /// PDB: `CreatureMoveCtx::glideStartZ`.
    pub glide_start_z: i32,
    /// PDB: `CreatureMoveCtx::boostStartZ`.
    pub boost_start_z: i32,
    /// PDB: `CreatureMoveCtx::diveStartZ`.
    pub dive_start_z: i32,
    /// PDB: `CreatureMoveCtx::state` (`CreatureMoveState`, 0 is `RUN_STATE`).
    pub state: i32,
}

/// LIFT: the "no height" value of the move context (-32000).
pub const MOVE_CTX_NO_Z: i32 = -32_000;

/// The `Creature` fields that the functions of this module use.
// LIFT: `Creature` (creature.rs) is not `Copy` and is small. These fields have their own struct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureState {
    /// PDB: `GameObject::Id`. The high 16 bits are the object type.
    pub id: u64,
    /// PDB: `CreatureProperty::__state__::combat_side`.
    pub combat_side: i8,
    /// PDB: `CreatureProperty::__state__::link_state`.
    pub link_state: i8,
    /// PDB: `CreatureProperty::__state__::link_type`.
    pub link_type: i8,
    /// PDB: `CreatureProperty::__state__::effect_flag`.
    pub effect_flag: i64,
    /// PDB: `Creature::moveCtx`.
    pub move_ctx: CreatureMoveCtx,
}

/// PDB: `AbnormalState`.
// ❓ The enumerator names of AbnormalState are not declared. The body gives only 0 or 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum AbnormalState {
    /// The value 0 (normal).
    #[default]
    Normal = 0,
    /// The value 1 (abnormal).
    Abnormal = 1,
}

/// PDB: `Creature::CanJoinFaction` (GameDaemon 0x263a40).
///
/// A small total joins. Else the faction count must be at most the limit percent of the total.
/// `limit_pc_count` is `RuleConfig::FactionTransferLimitPcCount()`. `limit_percent` is
/// `RuleConfig::FactionTransferLimitPercent()`.
pub fn creature_can_join_faction(
    faction_id: i8,
    faction1_count: i64,
    faction2_count: i64,
    limit_pc_count: i64,
    limit_percent: i64,
) -> bool {
    if faction_id <= 0 {
        return false;
    }
    let total_count = faction1_count + faction2_count;
    if total_count <= limit_pc_count {
        return true;
    }
    let faction_count = match faction_id {
        1 => faction1_count,
        2 => faction2_count,
        _ => 0,
    };
    faction_count <= total_count * limit_percent / 100
}

/// PDB: `Creature::CheckCombatSideEnabled` (GameDaemon 0x264050).
///
/// Both sides 6 give true. Else both sides must not be 0 or 5.
// ❓ The PDB enumerator names of the combat sides 0, 5 and 6 are not looked up.
pub fn creature_check_combat_side_enabled(
    myself: Option<&CreatureState>,
    target: Option<&CreatureState>,
) -> bool {
    let (Some(myself), Some(target)) = (myself, target) else {
        return false;
    };
    let my_side = myself.combat_side;
    let target_side = target.combat_side;
    if my_side == 6 && target_side == 6 {
        return true;
    }
    !matches!(my_side, 0 | 5) && !matches!(target_side, 0 | 5)
}

impl CreatureState {
    /// PDB: `Creature::GetAbnormalState` (GameDaemon 0x265160).
    ///
    /// Link 2 with type 4, 7 or 1, or one of the effect flags 0x1, 0x400, 0x2000, 0x8000, 0x10000 and 0x20000
    /// gives abnormal.
    pub fn get_abnormal_state(&self) -> AbnormalState {
        let linked = self.link_state == 2;
        if linked && matches!(self.link_type, 4 | 7) {
            return AbnormalState::Abnormal;
        }
        if self.effect_flag & 0x400 != 0 || (linked && self.link_type == 1) {
            return AbnormalState::Abnormal;
        }
        if self.effect_flag & (0x1 | 0x2000 | 0x8000 | 0x1_0000 | 0x2_0000) != 0 {
            return AbnormalState::Abnormal;
        }
        AbnormalState::Normal
    }

    /// PDB: `Creature::initMoveCtx` (GameDaemon 0x261e60).
    ///
    /// The run state and no heights. A non-pc loses its hyper energy. `now` is the tick from the daemon start.
    pub fn init_move_ctx(&mut self, now: i64) {
        let m = &mut self.move_ctx;
        m.state = 0;
        m.fall_start_z = MOVE_CTX_NO_Z;
        m.jump_start_z = MOVE_CTX_NO_Z;
        m.jump_top_z = MOVE_CTX_NO_Z;
        m.glide_start_z = MOVE_CTX_NO_Z;
        m.boost_start_z = MOVE_CTX_NO_Z;
        m.dive_start_z = MOVE_CTX_NO_Z;
        // LIFT: Id >> 48 is the object type. Type 1 is a Pc.
        if self.id >> 48 != 1 {
            m.hyper_energy_point = 0;
        }
        m.last_hyper_move_time = now;
        m.last_glide_time = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_join_faction_branches() {
        assert!(!creature_can_join_faction(0, 1, 1, 100, 50));
        assert!(creature_can_join_faction(1, 40, 60, 100, 50));
        assert!(creature_can_join_faction(1, 50, 60, 100, 50));
        assert!(!creature_can_join_faction(1, 60, 50, 100, 50));
        assert!(creature_can_join_faction(2, 60, 50, 100, 50));
        assert!(!creature_can_join_faction(2, 50, 60, 100, 50));
        assert!(creature_can_join_faction(3, 60, 50, 100, 50));
    }

    #[test]
    fn combat_side_branches() {
        let side = |s| CreatureState {
            combat_side: s,
            ..CreatureState::default()
        };
        assert!(!creature_check_combat_side_enabled(None, Some(&side(1))));
        assert!(!creature_check_combat_side_enabled(Some(&side(1)), None));
        assert!(creature_check_combat_side_enabled(Some(&side(6)), Some(&side(6))));
        assert!(creature_check_combat_side_enabled(Some(&side(1)), Some(&side(2))));
        assert!(!creature_check_combat_side_enabled(
            Some(&side(0)),
            Some(&side(2))
        ));
        assert!(!creature_check_combat_side_enabled(
            Some(&side(1)),
            Some(&side(5))
        ));
    }

    #[test]
    fn abnormal_state_branches() {
        let st = |link_state, link_type, effect_flag| CreatureState {
            link_state,
            link_type,
            effect_flag,
            ..CreatureState::default()
        };
        assert_eq!(st(2, 4, 0).get_abnormal_state(), AbnormalState::Abnormal);
        assert_eq!(st(2, 7, 0).get_abnormal_state(), AbnormalState::Abnormal);
        assert_eq!(st(2, 1, 0).get_abnormal_state(), AbnormalState::Abnormal);
        assert_eq!(st(1, 4, 0).get_abnormal_state(), AbnormalState::Normal);
        assert_eq!(st(2, 3, 0).get_abnormal_state(), AbnormalState::Normal);
        for flag in [0x1, 0x400, 0x2000, 0x8000, 0x1_0000, 0x2_0000] {
            assert_eq!(st(0, 0, flag).get_abnormal_state(), AbnormalState::Abnormal);
        }
        assert_eq!(st(0, 0, 0x2).get_abnormal_state(), AbnormalState::Normal);
    }

    #[test]
    fn init_move_ctx_branches() {
        let mut pc = CreatureState {
            id: 1 << 48,
            ..CreatureState::default()
        };
        pc.move_ctx.hyper_energy_point = 9;
        pc.move_ctx.state = 3;
        pc.init_move_ctx(77);
        assert_eq!(pc.move_ctx.hyper_energy_point, 9);
        assert_eq!(
            (
                pc.move_ctx.state,
                pc.move_ctx.fall_start_z,
                pc.move_ctx.dive_start_z
            ),
            (0, -32_000, -32_000)
        );
        assert_eq!(
            (pc.move_ctx.last_hyper_move_time, pc.move_ctx.last_glide_time),
            (77, 77)
        );
        let mut npc = CreatureState {
            id: 4 << 48,
            ..CreatureState::default()
        };
        npc.move_ctx.hyper_energy_point = 9;
        npc.init_move_ctx(1);
        assert_eq!(npc.move_ctx.hyper_energy_point, 0);
    }
}
