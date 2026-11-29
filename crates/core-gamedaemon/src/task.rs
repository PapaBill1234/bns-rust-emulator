//! `Task.cpp` (lift file `task_cpp_1.cpp`): the timer of the enter zone task.

/// PDB: `EnterZoneTask`. The seam for the virtual `start` slot.
// LIFT: the task classes are not ported yet. The trait gives the slot that `TimerExpired` calls.
pub trait EnterZoneTask {
    /// PDB: `EnterZoneTask::start`.
    fn start(&mut self);

    /// PDB: `EnterZoneTask::TimerExpired` (GameDaemon 0x294050).
    ///
    /// The C++ ignores the timer id and the elapsed time. It calls `start()`.
    fn timer_expired(&mut self, _timer_id: u32, _elapsed: i32) {
        self.start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe(u32);

    impl EnterZoneTask for Probe {
        fn start(&mut self) {
            self.0 += 1;
        }
    }

    #[test]
    fn timer_expired_calls_start() {
        let mut t = Probe::default();
        t.timer_expired(3, 100);
        assert_eq!(t.0, 1);
    }
}
