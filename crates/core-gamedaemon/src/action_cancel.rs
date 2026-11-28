//! `Action.cpp`, `RestorationAction.cpp` and `DuelBotActionQueue.cpp`: the cancel tests and the duel bot queue calls.

use crate::action::DuelBotActionQueue;

/// PDB: `CancelActionReason`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CancelActionReason {
    /// PDB: `CANCELACTIONREASON_USER_REQUEST`.
    #[default]
    UserRequest = 0,
    /// PDB: `CANCELACTIONREASON_MOVE`.
    Move = 1,
    /// PDB: `CANCELACTIONREASON_OVERRIDE_SKILL`.
    OverrideSkill = 2,
    /// PDB: `CANCELACTIONREASON_ATTACKED`.
    Attacked = 3,
}

/// PDB: `Action::availableCancel` (GameDaemon 0x468190).
///
/// The base action allows all 4 reasons.
pub fn action_available_cancel(reason: CancelActionReason) -> bool {
    matches!(
        reason,
        CancelActionReason::UserRequest
            | CancelActionReason::Move
            | CancelActionReason::OverrideSkill
            | CancelActionReason::Attacked
    )
}

/// PDB: `RestorationAction::availableCancel` (GameDaemon 0x4bde10).
///
/// Only an attack cancels a restoration.
pub fn restoration_action_available_cancel(reason: CancelActionReason) -> bool {
    reason == CancelActionReason::Attacked
}

/// The action calls of the duel bot queue. `A` is the action handle.
pub trait DuelBotActionOps<A> {
    /// PDB: `Action::intervalAction` (virtual).
    fn interval_action(&mut self, action: A, elapsed: i32);
    /// PDB: `Action::RequestCancel`.
    fn request_cancel(&mut self, action: A, reason: CancelActionReason, canceller_id: u64);
}

impl<A: Copy> DuelBotActionQueue<A> {
    /// PDB: `DuelBotActionQueue::IntervalAction` (GameDaemon 0x46d330). It calls the action.
    pub fn interval_action<O: DuelBotActionOps<A>>(&self, ops: &mut O, action: A, elapsed: i32) {
        ops.interval_action(action, elapsed);
    }

    /// PDB: `DuelBotActionQueue::RequestActionCancel` (GameDaemon 0x469f00). It cancels the operation.
    // BUG: the C++ does not test `_operation` for null. The port does nothing for `None`.
    pub fn request_action_cancel<O: DuelBotActionOps<A>>(
        &self,
        ops: &mut O,
        reason: CancelActionReason,
        canceller_id: u64,
    ) {
        if let Some(op) = self.operation {
            ops.request_cancel(op, reason, canceller_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_action_allows_all_reasons() {
        for r in [
            CancelActionReason::UserRequest,
            CancelActionReason::Move,
            CancelActionReason::OverrideSkill,
            CancelActionReason::Attacked,
        ] {
            assert!(action_available_cancel(r));
        }
    }

    #[test]
    fn restoration_allows_only_attacked() {
        assert!(restoration_action_available_cancel(CancelActionReason::Attacked));
        assert!(!restoration_action_available_cancel(CancelActionReason::Move));
        assert!(!restoration_action_available_cancel(
            CancelActionReason::UserRequest
        ));
    }

    #[derive(Default)]
    struct Ops(Vec<(u32, i32, u64)>);

    impl DuelBotActionOps<u32> for Ops {
        fn interval_action(&mut self, action: u32, elapsed: i32) {
            self.0.push((action, elapsed, 0));
        }
        fn request_cancel(&mut self, action: u32, reason: CancelActionReason, canceller_id: u64) {
            self.0.push((action, reason as i32, canceller_id));
        }
    }

    #[test]
    fn duel_bot_queue_forwards_calls() {
        let q = DuelBotActionQueue {
            movement: Some(1u32),
            operation: Some(2u32),
        };
        let mut ops = Ops::default();
        q.interval_action(&mut ops, 5, 100);
        q.request_action_cancel(&mut ops, CancelActionReason::Attacked, 9);
        assert_eq!(ops.0, vec![(5, 100, 0), (2, 3, 9)]);
        let empty = DuelBotActionQueue::<u32>::default();
        empty.request_action_cancel(&mut ops, CancelActionReason::Move, 1);
        assert_eq!(ops.0.len(), 2);
    }
}
