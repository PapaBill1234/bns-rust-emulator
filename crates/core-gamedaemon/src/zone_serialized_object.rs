//! `ZoneSerializedObject.cpp` (lift file `zoneserializedobject.cpp`): the default timer of a zone object.

/// LIFT: `DEFAULT_TIMER_ID` (zoneserializedobject.cpp 0x25fbf0, the constant 1).
pub const DEFAULT_TIMER_ID: u32 = 1;

/// PDB: `ZoneSerializedObject`. The trait has the two `TimerExpired` slots.
pub trait ZoneSerializedObject {
    /// PDB: `ZoneSerializedObject::TimerExpired`. The pure slot 7 with the timer id (no body in the base).
    fn timer_expired_id(&mut self, timer_id: u32, elapsed: i32);

    /// PDB: `ZoneSerializedObject::TimerExpired` (GameDaemon 0x25fbf0). Slot 6: it calls slot 7 with
    /// [`DEFAULT_TIMER_ID`].
    fn timer_expired(&mut self, elapsed: i32) {
        self.timer_expired_id(DEFAULT_TIMER_ID, elapsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe(Vec<(u32, i32)>);

    impl ZoneSerializedObject for Probe {
        fn timer_expired_id(&mut self, timer_id: u32, elapsed: i32) {
            self.0.push((timer_id, elapsed));
        }
    }

    #[test]
    fn timer_expired_default_id() {
        let mut p = Probe::default();
        p.timer_expired(250);
        assert_eq!(p.0, vec![(1, 250)]);
    }
}
