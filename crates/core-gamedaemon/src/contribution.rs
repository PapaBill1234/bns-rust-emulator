//! `Contribution.h` (lift file `contribution_h.cpp`): the damage contribution of npcs and pcs.

/// PDB: `NpcContribution`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcContribution {
    /// PDB: `NpcContribution::_totalDamage` (+8).
    pub total_damage: i64,
}

impl NpcContribution {
    /// PDB: `NpcContribution::Reset` (GameDaemon 0x8c2a0).
    pub fn reset(&mut self) {
        self.total_damage = 0;
    }

    /// PDB: `NpcContribution::TotalDamage` (GameDaemon 0x180ba0).
    ///
    /// LIFT: the exe shares the body with `PcPublicRaidState::GetResetCombatModeCoolTime` (a read at +8).
    pub fn total_damage(&self) -> i64 {
        self.total_damage
    }
}

/// LIFT: the number of entries of `PcContribution::_damage` (PDB `__int64 [2]`).
pub const DAMAGE_COUNT: usize = 2;

/// PDB: `PcContribution`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcContribution {
    /// PDB: `PcContribution::_npcId` (+0).
    pub npc_id: u64,
    /// PDB: `PcContribution::_combatStartTime` (+8).
    pub combat_start_time: i64,
    /// PDB: `PcContribution::_contributionType` (+0x10).
    pub contribution_type: i8,
    /// PDB: `PcContribution::_damage` (+0x18).
    pub damage: [i64; DAMAGE_COUNT],
}

impl PcContribution {
    /// PDB: `PcContribution::PcContribution` (GameDaemon 0x455480).
    ///
    /// The constructor inlines `PcContribution::reset`: all fields are 0.
    pub fn new() -> Self {
        Self {
            npc_id: 0,
            combat_start_time: 0,
            contribution_type: 0,
            damage: [0; DAMAGE_COUNT],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_clears_total_damage() {
        let mut c = NpcContribution { total_damage: 900 };
        assert_eq!(c.total_damage(), 900);
        c.reset();
        assert_eq!(c.total_damage(), 0);
    }

    #[test]
    fn pc_contribution_new_is_zero() {
        let c = PcContribution::new();
        assert_eq!(c, PcContribution::default());
        assert_eq!(c.damage, [0, 0]);
    }
}
