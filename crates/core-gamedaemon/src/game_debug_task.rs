//! `GameDebugCommand.cpp` (lift files `gamedebugcommand_cpp_1.cpp` and `gamedebugcommand_cpp_2.cpp`): the GM debug
//! tasks of card gd-8. A GM chat command makes a debug task. `start` runs the task on its caster.
//!
//! LIFT: the lift reads the task through a view (`GameDebugTask::caster` at +0x80, the first derived member at
//! +0x98). The port gives the caster through the seam [`DebugTaskCaster`].

use crate::effect_content::{get_object_type, object_type};

/// The seam of the caster of a debug task (`GameDebugTask::caster`, a `Creature *`).
pub trait DebugTaskCaster {
    /// PDB: `GameObject::Id` (+0x28). The high 16 bits are the object type.
    fn id(&self) -> u64;

    /// Sets the duel team of a Pc caster.
    // ❓ The lift writes the `unsigned int` at `Pc` +0x9050 (`11 * 0xC50 + 0x8C8 + 0x18`). The PDB name of the
    // field is not in the lift. The name `duel team` comes from the class name `SetDuelTeamDebugTask`.
    fn set_duel_team(&mut self, team_id: u32);
}

/// LIFT: the `CasterIsPc` check of the lift (`gamedebugcommand_cpp_2.cpp`, inline).
// ❓ The lift reads the `unsigned int` at `GameObject::Id` and tests `(id >> 16) & 0xFFFF == 1`. That is bits 16 to
// 31 of the id. Every other lift check (`GetObjectType`, `effectcontent_cpp_2.cpp`) uses the bits 48 to 63.
// The port uses the bits 48 to 63 for all checks. IDA can settle the question.
fn caster_is_pc(caster: &impl DebugTaskCaster) -> bool {
    get_object_type(caster.id()) == object_type::PC
}

/// PDB: `GameDebugTask`. The statics of the base class.
pub struct GameDebugTask;

impl GameDebugTask {
    /// PDB: `GameDebugTask::isHex` (GameDaemon 0x2849c0).
    ///
    /// True when the text starts with a hex prefix. The C++ compares the first 2 characters (`wcsncmp`).
    // ❓ `HEX_PREFIXES` (data at 0xE79028) is not read in the lift. The lift guesses `0x` and `0X`.
    pub fn is_hex(num: &[u16]) -> bool {
        matches!(num, [0x30, 0x78 | 0x58, ..])
    }
}

/// PDB: `IgnoreRecycleTimeTask`.
pub struct IgnoreRecycleTimeTask;

impl IgnoreRecycleTimeTask {
    /// PDB: `IgnoreRecycleTimeTask::start` (GameDaemon 0x28a090).
    ///
    /// Gives false and logs an error when the caster is not a Pc.
    // ❓ The lift has no body for a Pc caster. The original sets the ignore recycle time debug flag of the Pc.
    pub fn start(caster: &impl DebugTaskCaster) -> bool {
        if caster_is_pc(caster) {
            return true;
        }
        tracing::error!("IgnoreRecycleTimeTask::start() caster is not pc");
        false
    }
}

/// PDB: `IgnoreSkillConsumePointTask`.
pub struct IgnoreSkillConsumePointTask;

impl IgnoreSkillConsumePointTask {
    /// PDB: `IgnoreSkillConsumePointTask::start` (GameDaemon 0x28a0d0).
    ///
    /// Gives false and logs an error when the caster is not a Pc.
    // ❓ The lift has no body for a Pc caster. The original sets the ignore skill consume point flag of the Pc.
    pub fn start(caster: &impl DebugTaskCaster) -> bool {
        if caster_is_pc(caster) {
            return true;
        }
        tracing::error!("IgnoreSkillConsumePointTask::start() caster is not pc");
        false
    }
}

/// PDB: `IgnoreMoveChannelCooltimeTask`.
pub struct IgnoreMoveChannelCooltimeTask;

impl IgnoreMoveChannelCooltimeTask {
    /// PDB: `IgnoreMoveChannelCooltimeTask::start` (GameDaemon 0x28a110).
    ///
    /// Gives false and logs an error when the caster is not a Pc.
    // ❓ The lift has no body for a Pc caster. The original sets the ignore move channel cooltime flag of the Pc.
    pub fn start(caster: &impl DebugTaskCaster) -> bool {
        if caster_is_pc(caster) {
            return true;
        }
        tracing::error!("IgnoreMoveChannelCooltimeTask::start() caster is not pc");
        false
    }
}

/// PDB: `SetDuelTeamDebugTask`.
pub struct SetDuelTeamDebugTask {
    /// LIFT: the first derived member (+0x98), the team id.
    pub team_id: u32,
}

impl SetDuelTeamDebugTask {
    /// PDB: `SetDuelTeamDebugTask::start` (GameDaemon 0x28b080).
    ///
    /// A Pc caster gets the team id. Another caster is not changed, and there is no log line.
    pub fn start(&self, caster: &mut impl DebugTaskCaster) {
        if caster_is_pc(caster) {
            caster.set_duel_team(self.team_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Caster {
        id: u64,
        team: Option<u32>,
    }

    impl DebugTaskCaster for Caster {
        fn id(&self) -> u64 {
            self.id
        }

        fn set_duel_team(&mut self, team_id: u32) {
            self.team = Some(team_id);
        }
    }

    const PC_ID: u64 = 0x0001_0000_0000_0042;
    const NPC_ID: u64 = 0x0004_0000_0000_0042;

    fn caster(id: u64) -> Caster {
        Caster { id, team: None }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn is_hex_accepts_0x_and_0x_upper() {
        assert!(GameDebugTask::is_hex(&wide("0x1F")));
        assert!(GameDebugTask::is_hex(&wide("0X1F")));
        assert!(GameDebugTask::is_hex(&wide("0x")));
    }

    #[test]
    fn is_hex_refuses_other_text() {
        assert!(!GameDebugTask::is_hex(&wide("123")));
        assert!(!GameDebugTask::is_hex(&wide("0")));
        assert!(!GameDebugTask::is_hex(&wide("")));
        assert!(!GameDebugTask::is_hex(&wide("x0")));
        assert!(!GameDebugTask::is_hex(&[0x30, 0, 0x78]));
    }

    #[test]
    fn ignore_recycle_time_start_needs_a_pc() {
        assert!(IgnoreRecycleTimeTask::start(&caster(PC_ID)));
        assert!(!IgnoreRecycleTimeTask::start(&caster(NPC_ID)));
    }

    #[test]
    fn ignore_skill_consume_point_start_needs_a_pc() {
        assert!(IgnoreSkillConsumePointTask::start(&caster(PC_ID)));
        assert!(!IgnoreSkillConsumePointTask::start(&caster(NPC_ID)));
    }

    #[test]
    fn ignore_move_channel_cooltime_start_needs_a_pc() {
        assert!(IgnoreMoveChannelCooltimeTask::start(&caster(PC_ID)));
        assert!(!IgnoreMoveChannelCooltimeTask::start(&caster(NPC_ID)));
    }

    #[test]
    fn set_duel_team_start_sets_the_team_of_a_pc_only() {
        let task = SetDuelTeamDebugTask { team_id: 2 };
        let mut pc = caster(PC_ID);
        task.start(&mut pc);
        assert_eq!(pc.team, Some(2));
        let mut npc = caster(NPC_ID);
        task.start(&mut npc);
        assert_eq!(npc.team, None);
    }
}
