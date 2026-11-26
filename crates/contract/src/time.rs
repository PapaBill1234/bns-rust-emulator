//! The logical clock.
//!
//! A core never reads the system clock. The host gives the time in each call
//! ([`crate::Cx::now`]). A test or a replay gives any time it wants.

use core::ops::{Add, Sub};
use core::time::Duration;

/// Milliseconds since the start of the host process. Monotonic.
///
/// PDB: the C++ code uses `GetTickCount64() - Daemon::Instance->StartSystemTick64`.
/// `Millis` is that value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Millis(pub u64);

impl Millis {
    /// Time zero: the host start.
    pub const ZERO: Self = Self(0);

    /// The time from `earlier` to `self`. Gives 0 when `earlier` is later.
    #[must_use]
    pub const fn since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    /// The value as signed milliseconds, as in the C++ `long long` fields.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        if self.0 > i64::MAX as u64 {
            i64::MAX
        } else {
            self.0 as i64
        }
    }
}

impl Add<u64> for Millis {
    type Output = Self;
    fn add(self, ms: u64) -> Self {
        Self(self.0.saturating_add(ms))
    }
}

impl Add<Duration> for Millis {
    type Output = Self;
    fn add(self, d: Duration) -> Self {
        let ms = u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        Self(self.0.saturating_add(ms))
    }
}

impl Sub for Millis {
    type Output = u64;
    fn sub(self, rhs: Self) -> u64 {
        self.since(rhs)
    }
}

/// Seconds since 1970-01-01 00:00:00 UTC. The calendar time of the host.
///
/// PDB: the C++ code uses `_time64(NULL)` (`__time64_t`). Use it only for
/// values that the client or the database sees as a date (expiry, log
/// time). Use [`Millis`] for all waits and time-outs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnixTime(pub i64);

impl UnixTime {
    /// 2019-01-01 00:00:00 UTC. The start time of [`crate::testing::Harness`].
    pub const TEST_START: Self = Self(1_546_300_800);

    /// `start` plus the whole seconds of `since_start`. A host or a test that
    /// keeps one start time uses this.
    #[must_use]
    pub const fn after(start: Self, since_start: Millis) -> Self {
        let secs = since_start.0 / 1000;
        let secs = if secs > i64::MAX as u64 {
            i64::MAX
        } else {
            secs as i64
        };
        Self(start.0.saturating_add(secs))
    }
}
