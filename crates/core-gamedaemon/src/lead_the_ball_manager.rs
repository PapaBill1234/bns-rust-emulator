//! `LeadTheBallManager.h` (lift file `leadtheballmanager_h.cpp`): the event id of `DeleteEvent` and the two
//! context slots of the lead the ball manager.

/// LIFT: the event id that `DeleteEvent::EventId` gives (leadtheballmanager_h.cpp 0x137a30, the constant 7).
pub const DELETE_EVENT_ID: u32 = 7;

/// PDB: `DeleteEvent`.
///
/// LIFT: the ported function uses no field. The fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeleteEvent;

impl DeleteEvent {
    /// PDB: `DeleteEvent::EventId` (GameDaemon 0x137a30).
    pub fn event_id(&self) -> u32 {
        DELETE_EVENT_ID
    }
}

/// PDB: `LeadTheBallManager`.
///
/// LIFT: only the fields of the base `PartyBattleManager` that the ported functions read. The other fields come
/// with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeadTheBallManager {
    /// PDB: `PartyBattleManager::_inGameSubStep` (+0x30).
    pub in_game_sub_step: i8,
    /// PDB: `PartyBattleManager::_inGameSubStepStartTime` (+0x38).
    pub in_game_sub_step_start_time: i64,
}

impl LeadTheBallManager {
    /// PDB: `LeadTheBallManager::Context1` (GameDaemon 0x137a40). It gives the sub step (sign extended).
    pub fn context1(&self) -> i64 {
        i64::from(self.in_game_sub_step)
    }

    /// PDB: `LeadTheBallManager::Context2` (GameDaemon 0x1ee470). It gives the start time of the sub step.
    // LIFT: the exe folds this body with `GameTranExpireToken::GetTid` (a load of +0x38).
    pub fn context2(&self) -> i64 {
        self.in_game_sub_step_start_time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_id_value() {
        assert_eq!(DeleteEvent.event_id(), 7);
    }

    #[test]
    fn context1_sub_step() {
        let mut m = LeadTheBallManager {
            in_game_sub_step: 4,
            ..Default::default()
        };
        assert_eq!(m.context1(), 4);
        m.in_game_sub_step = -1;
        assert_eq!(m.context1(), -1);
    }

    #[test]
    fn context2_start_time() {
        let m = LeadTheBallManager {
            in_game_sub_step_start_time: 123_456_789_012,
            ..Default::default()
        };
        assert_eq!(m.context2(), 123_456_789_012);
    }
}
