//! `NpcParty.cpp`, `NpcSquad.cpp` and `NpcAction.cpp`: the npc slot removal, the squad event broadcast and the
//! move type name.

/// PDB: `NpcParty` (the npc slots). A slot keeps the npc id.
// LIFT: the C++ keeps `Npc *` and compares the pointers. The port keeps the `GameObject::Id`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NpcPartySlots {
    /// PDB: `NpcParty::_npc`. `None` is a null slot.
    pub npc: Vec<Option<u64>>,
    /// PDB: `NpcParty::_maxNpc`.
    pub max_npc: i32,
}

impl NpcPartySlots {
    /// PDB: `NpcParty::Remove` (GameDaemon 0x428cd0).
    ///
    /// Clears the first slot of the npc. A null npc or no slot gives false.
    pub fn remove(&mut self, npc: Option<u64>) -> bool {
        let Some(npc) = npc else {
            return false;
        };
        let max = usize::try_from(self.max_npc).unwrap_or(0);
        match self.npc.iter_mut().take(max).find(|slot| **slot == Some(npc)) {
            Some(slot) => {
                *slot = None;
                true
            }
            None => false,
        }
    }
}

/// PDB: `ScriptEvent` (the fields that the broadcast reads and writes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptEvent {
    /// PDB: `ScriptEvent::objectType`.
    pub object_type: i8,
    /// PDB: `ScriptEvent::type`.
    pub event_type: i8,
    /// PDB: `ScriptEvent::broadcasted`.
    pub broadcasted: bool,
}

/// PDB: `NpcSquad` (the slots and the leader).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NpcSquad {
    /// PDB base `NpcParty`.
    pub party: NpcPartySlots,
    /// PDB: `NpcSquad::_leaderIdx`.
    pub leader_idx: i32,
}

impl NpcSquad {
    /// PDB: `NpcSquad::EventOccured` (GameDaemon 0x42d0a0).
    ///
    /// The leader thinks a copy of the event with the broadcast mark. `think` is `Npc::Think` of the leader
    /// (the npc id, the event).
    pub fn event_occured(&self, e: Option<&ScriptEvent>, think: &mut dyn FnMut(u64, &ScriptEvent)) {
        let Some(e) = e else {
            return;
        };
        if self.leader_idx < 0 || self.leader_idx >= self.party.max_npc {
            return;
        }
        let leader = usize::try_from(self.leader_idx)
            .ok()
            .and_then(|i| self.party.npc.get(i).copied().flatten());
        let Some(leader) = leader else {
            return;
        };
        let mut broadcasted_event = *e;
        broadcasted_event.broadcasted = true;
        think(leader, &broadcasted_event);
    }
}

/// PDB: `NpcPredefinedMoveAction::NpcMoveType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum NpcMoveType {
    /// PDB: `NPC_MOVE_TYPE_MOVEAROUND`.
    #[default]
    MoveAround = 0,
    /// PDB: `NPC_MOVE_TYPE_PATHWAY_WALK`.
    PathwayWalk = 1,
    /// PDB: `NPC_MOVE_TYPE_PATHWAY_RUN`.
    PathwayRun = 2,
    /// PDB: `NPC_MOVE_TYPE_PATHWAY_SPRINT`.
    PathwaySprint = 3,
    /// PDB: `NPC_MOVE_TYPE_MAX`.
    Max = 4,
}

/// PDB: `NpcPredefinedMoveAction::NpcMoveTypeName` (GameDaemon 0x41ca80).
pub fn npc_predefined_move_action_npc_move_type_name(npc_move_type: NpcMoveType) -> &'static str {
    match npc_move_type {
        NpcMoveType::MoveAround => "movearound",
        NpcMoveType::PathwayWalk => "pathway walk",
        NpcMoveType::PathwayRun => "pathway run",
        NpcMoveType::PathwaySprint => "pathway sprint",
        NpcMoveType::Max => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_branches() {
        let mut p = NpcPartySlots {
            npc: vec![Some(1), Some(2), Some(3)],
            max_npc: 2,
        };
        assert!(!p.remove(None));
        assert!(!p.remove(Some(3)));
        assert!(p.remove(Some(2)));
        assert_eq!(p.npc, [Some(1), None, Some(3)]);
        assert!(!p.remove(Some(2)));
    }

    #[test]
    fn event_occured_branches() {
        let mut squad = NpcSquad {
            party: NpcPartySlots {
                npc: vec![None, Some(8)],
                max_npc: 2,
            },
            leader_idx: 1,
        };
        let e = ScriptEvent {
            object_type: 0,
            event_type: 5,
            broadcasted: false,
        };
        let mut got = Vec::new();
        squad.event_occured(None, &mut |id, ev| got.push((id, *ev)));
        assert!(got.is_empty());
        squad.event_occured(Some(&e), &mut |id, ev| got.push((id, *ev)));
        assert_eq!(
            got,
            [(
                8,
                ScriptEvent {
                    broadcasted: true,
                    ..e
                }
            )]
        );
        for idx in [-1, 2, 0] {
            squad.leader_idx = idx;
            squad.event_occured(Some(&e), &mut |id, ev| got.push((id, *ev)));
        }
        assert_eq!(got.len(), 1);
    }

    #[test]
    fn move_type_names() {
        let got: Vec<&str> = [
            NpcMoveType::MoveAround,
            NpcMoveType::PathwayWalk,
            NpcMoveType::PathwayRun,
            NpcMoveType::PathwaySprint,
            NpcMoveType::Max,
        ]
        .into_iter()
        .map(npc_predefined_move_action_npc_move_type_name)
        .collect();
        assert_eq!(
            got,
            [
                "movearound",
                "pathway walk",
                "pathway run",
                "pathway sprint",
                "unknown"
            ]
        );
    }
}
