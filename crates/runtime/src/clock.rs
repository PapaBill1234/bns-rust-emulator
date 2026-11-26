//! The host clock: `Millis` since the start of the runtime.

use contract::Millis;
use std::time::Instant;

/// Converts the monotonic system clock to [`Millis`]. All shards share one
/// start time, so their clocks agree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    start: Instant,
}

impl Clock {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    /// The time of `at`.
    pub(crate) fn at(&self, at: Instant) -> Millis {
        let ms = at.saturating_duration_since(self.start).as_millis();
        Millis(u64::try_from(ms).unwrap_or(u64::MAX))
    }

    /// The time now.
    pub(crate) fn now(&self) -> Millis {
        self.at(Instant::now())
    }
}
