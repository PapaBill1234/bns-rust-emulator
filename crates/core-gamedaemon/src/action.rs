//! `Action.h` (lift file `action_h.cpp`): the slot id of an action and the action queues.

/// PDB: `Action::CancelReason`. The lift enum has no enumerators yet.
// ❓ The PDB enumerator names are not looked up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CancelReason(pub i32);

/// PDB: `Action`.
///
/// LIFT: only the field that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    /// PDB: `Action::_slotId` (+0x90).
    pub slot_id: i8,
}

impl Action {
    /// PDB: `Action::SetSlotId` (GameDaemon 0x1d190). Virtual slot 18.
    pub fn set_slot_id(&mut self, slot_id: i8) {
        self.slot_id = slot_id;
    }

    /// PDB: `Action::GetSlotId` (GameDaemon 0x1d1a0). Virtual slot 19.
    pub fn get_slot_id(&self) -> i8 {
        self.slot_id
    }
}

/// LIFT: the seam for the two `Action::cancelAction` slots. Rust has no overload: the 3-argument form (slot 23)
/// has the name `cancel_action_reason`.
pub trait ActionCancel {
    /// PDB: `Action::cancelAction` with 3 arguments (slot 23). Each action class has its own body.
    // ❓ The base slot is a pure placeholder in the lift (no body). The derived bodies come with later cards.
    fn cancel_action_reason(&mut self, reason: CancelReason, file: &str, line: i32);

    /// PDB: `Action::cancelAction` (GameDaemon 0x1d1b0). Slot 22.
    ///
    /// It calls the 3-argument slot. The C++ ignores the canceller id.
    fn cancel_action(&mut self, reason: CancelReason, file: &str, line: i32, _canceller_id: u64) {
        self.cancel_action_reason(reason, file, line);
    }
}

/// PDB: `ActionQueue::MAX_INSTANCE_ID`.
pub const MAX_INSTANCE_ID: i32 = 100;

/// PDB: `ActionQueue::SIMULTANEOUS_MASK` (0x80).
///
/// LIFT: the C++ value is the `int` 0x80. The code ORs it into a `char`, thus the port keeps it as the `i8` bit
/// pattern 0x80 (`i8::MIN`).
pub const SIMULTANEOUS_MASK: i8 = i8::MIN;

/// PDB: `ActionQueue`.
///
/// LIFT: only the field that the ported function uses. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionQueue {
    /// PDB: `ActionQueue::instanceId` (+8).
    pub instance_id: i8,
}

impl ActionQueue {
    /// PDB: `ActionQueue::generateInstanceId` (GameDaemon 0x453530).
    ///
    /// A slot id of 0 or more gives `slot_id | SIMULTANEOUS_MASK`. Else it gives the current instance id, and
    /// the instance id goes to `(instance_id + 1) % MAX_INSTANCE_ID`.
    pub fn generate_instance_id(&mut self, slot_id: i8) -> i8 {
        if slot_id >= 0 {
            return slot_id | SIMULTANEOUS_MASK;
        }
        let id = self.instance_id;
        // The value is in -99 to 99 (an `int` `%` 100), thus it always fits in an `i8`.
        self.instance_id = i8::try_from((i32::from(self.instance_id) + 1) % MAX_INSTANCE_ID).unwrap_or(0);
        id
    }
}

/// PDB: `PcActionQueue`.
///
/// LIFT: only the fields that the ported function uses. `A` is the action handle of the shard (the C++
/// `Action *`). `None` is a null pointer. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcActionQueue<A> {
    /// PDB: `PcActionQueue::operation` (+0x18).
    pub operation: Option<A>,
    /// PDB: `PcActionQueue::egoOperation` (+0x20).
    pub ego_operation: Option<A>,
}

impl<A: Copy> PcActionQueue<A> {
    /// PDB: `PcActionQueue::GetOperation` (GameDaemon 0x453580). The ego flag selects the ego operation.
    pub fn get_operation(&self, is_ego_operation: bool) -> Option<A> {
        if is_ego_operation {
            return self.ego_operation;
        }
        self.operation
    }
}

/// PDB: `DuelBotActionQueue`.
///
/// LIFT: only the fields that the ported functions use. `A` is the action handle of the shard (the C++
/// `Action *`). `None` is a null pointer. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuelBotActionQueue<A> {
    /// PDB: `DuelBotActionQueue::_movement` (+0x10).
    pub movement: Option<A>,
    /// PDB: `DuelBotActionQueue::_operation` (+0x18).
    pub operation: Option<A>,
}

impl<A: Copy> DuelBotActionQueue<A> {
    /// PDB: `DuelBotActionQueue::GetOperation` (GameDaemon 0x453590). A duel bot has no ego operation: the ego
    /// flag gives `None`.
    pub fn get_operation(&self, is_ego_operation: bool) -> Option<A> {
        if is_ego_operation {
            return None;
        }
        self.operation
    }

    /// PDB: `DuelBotActionQueue::GetMovement` (GameDaemon 0x4535a0).
    ///
    /// LIFT: the exe shares the body with `PcPublicRaidState::GetAddScroeCoolTime` (a read at +0x10).
    pub fn get_movement(&self) -> Option<A> {
        self.movement
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_id_set_and_get() {
        let mut a = Action::default();
        a.set_slot_id(-3);
        assert_eq!(a.get_slot_id(), -3);
        a.set_slot_id(5);
        assert_eq!(a.get_slot_id(), 5);
    }

    #[derive(Default)]
    struct Probe(Vec<(CancelReason, String, i32)>);

    impl ActionCancel for Probe {
        fn cancel_action_reason(&mut self, reason: CancelReason, file: &str, line: i32) {
            self.0.push((reason, file.to_owned(), line));
        }
    }

    #[test]
    fn cancel_action_calls_three_argument_slot() {
        let mut p = Probe::default();
        p.cancel_action(CancelReason(2), "x.cpp", 40, 0xABCD);
        assert_eq!(p.0, vec![(CancelReason(2), "x.cpp".to_owned(), 40)]);
    }

    #[test]
    fn generate_instance_id_slot_sets_mask() {
        let mut q = ActionQueue { instance_id: 7 };
        assert_eq!(q.generate_instance_id(0), i8::MIN);
        assert_eq!(q.generate_instance_id(3).to_le_bytes(), [0x83]);
        assert_eq!(q.generate_instance_id(i8::MAX).to_le_bytes(), [0xFF]);
        assert_eq!(q.instance_id, 7);
    }

    #[test]
    fn generate_instance_id_counter_wraps_at_100() {
        let mut q = ActionQueue { instance_id: 98 };
        assert_eq!(q.generate_instance_id(-1), 98);
        assert_eq!(q.generate_instance_id(-1), 99);
        assert_eq!(q.instance_id, 0);
        assert_eq!(q.generate_instance_id(-1), 0);
        assert_eq!(q.instance_id, 1);
    }

    #[test]
    fn generate_instance_id_counter_from_any_value() {
        let mut q = ActionQueue { instance_id: i8::MAX };
        assert_eq!(q.generate_instance_id(-1), i8::MAX);
        assert_eq!(q.instance_id, 28);
    }

    #[test]
    fn pc_get_operation_ego_and_normal() {
        let q = PcActionQueue {
            operation: Some(1u32),
            ego_operation: Some(2),
        };
        assert_eq!(q.get_operation(false), Some(1));
        assert_eq!(q.get_operation(true), Some(2));
    }

    #[test]
    fn duel_bot_get_operation_ego_and_normal() {
        let q = DuelBotActionQueue {
            movement: Some(3u32),
            operation: Some(4),
        };
        assert_eq!(q.get_operation(false), Some(4));
        assert_eq!(q.get_operation(true), None);
    }

    #[test]
    fn duel_bot_get_movement_field() {
        let q = DuelBotActionQueue {
            movement: Some(3u32),
            operation: None,
        };
        assert_eq!(q.get_movement(), Some(3));
    }
}
