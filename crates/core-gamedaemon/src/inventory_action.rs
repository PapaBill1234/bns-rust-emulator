//! `InventoryAction.cpp` (lift file `inventoryaction_cpp_2.cpp`): the cancel checks of the inventory actions.

/// PDB: `CancelActionReason`.
pub mod cancel_action_reason {
    /// PDB: `CANCELACTIONREASON_USER_REQUEST`.
    pub const USER_REQUEST: i32 = 0;
    /// PDB: `CANCELACTIONREASON_MOVE`.
    pub const MOVE: i32 = 1;
    /// PDB: `CANCELACTIONREASON_OVERRIDE_SKILL`.
    pub const OVERRIDE_SKILL: i32 = 2;
    /// PDB: `CANCELACTIONREASON_ATTACKED`.
    pub const ATTACKED: i32 = 3;
}

use cancel_action_reason::{ATTACKED, MOVE, USER_REQUEST};

/// PDB: `RepairWithCampfireAction`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RepairWithCampfireAction;

impl RepairWithCampfireAction {
    /// PDB: `RepairWithCampfireAction::availableCancel` (GameDaemon 0x51fa50). User request, move and attacked
    /// give true.
    pub fn available_cancel(&self, reason: i32) -> bool {
        matches!(reason, USER_REQUEST | MOVE | ATTACKED)
    }
}

/// PDB: `PickupAction`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickupAction;

impl PickupAction {
    /// PDB: `PickupAction::availableCancel` (GameDaemon 0x52c230). Move and attacked give true.
    pub fn available_cancel(&self, reason: i32) -> bool {
        reason == MOVE || reason == ATTACKED
    }
}

/// PDB: `PickupDeadBodyAction`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickupDeadBodyAction;

impl PickupDeadBodyAction {
    /// PDB: `PickupDeadBodyAction::availableCancel` (GameDaemon 0x52e720). Only user request gives true.
    pub fn available_cancel(&self, reason: i32) -> bool {
        reason == USER_REQUEST
    }
}

/// PDB: `PutdownFieldItemAction`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PutdownFieldItemAction;

impl PutdownFieldItemAction {
    /// PDB: `PutdownFieldItemAction::availableCancel` (GameDaemon 0x52ed00). User request and move give true.
    pub fn available_cancel(&self, reason: i32) -> bool {
        matches!(reason, USER_REQUEST | MOVE)
    }
}

#[cfg(test)]
mod tests {
    use super::cancel_action_reason::OVERRIDE_SKILL;
    use super::*;

    const ALL: [i32; 6] = [-1, USER_REQUEST, MOVE, OVERRIDE_SKILL, ATTACKED, 4];

    fn accepted(f: impl Fn(i32) -> bool) -> Vec<i32> {
        ALL.into_iter().filter(|r| f(*r)).collect()
    }

    #[test]
    fn repair_with_campfire_available_cancel_values() {
        assert_eq!(
            accepted(|r| RepairWithCampfireAction.available_cancel(r)),
            vec![0, 1, 3]
        );
    }

    #[test]
    fn pickup_available_cancel_values() {
        assert_eq!(accepted(|r| PickupAction.available_cancel(r)), vec![1, 3]);
    }

    #[test]
    fn pickup_dead_body_available_cancel_values() {
        assert_eq!(accepted(|r| PickupDeadBodyAction.available_cancel(r)), vec![0]);
    }

    #[test]
    fn putdown_field_item_available_cancel_values() {
        assert_eq!(
            accepted(|r| PutdownFieldItemAction.available_cancel(r)),
            vec![0, 1]
        );
    }
}
