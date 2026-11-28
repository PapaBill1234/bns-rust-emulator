//! `LogArchive.cpp` (lift files `source_logarchive.cpp`, `include_logarchive.cpp`): the name and the ping timer of
//! the log archive client.
//!
//! The socket parts of `LogArchive` are host work. They are not ported here.

/// PDB: `LogArchive`. Only the ping timer state is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogArchive {
    /// PDB: `LogArchive::_pingInterval` (+0x340, `unsigned long`). The value is in milliseconds.
    pub ping_interval: u32,
    /// LIFT: the function static `tick` of `LogArchive::isPingTimeExpired` (0x695870). `None` is "not set yet".
    /// The exe has one static for the process. The daemon has one `LogArchive`, thus a field gives the same result.
    ping_tick: Option<i64>,
}

impl LogArchive {
    /// PDB: `LogArchive::Name` (GameDaemon 0x694060).
    pub const NAME: &'static str = "LogArchive";

    /// PDB: `LogArchive::Name` (GameDaemon 0x694060).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `LogArchive::isPingTimeExpired` (GameDaemon 0x695870).
    ///
    /// `now` is `GetTickCount64() - Daemon::Instance->StartSystemTick64` (R5: the caller gives `cx.now`).
    /// The first call sets the static to `now`. Thus the first call gives `true` only when the interval is 0.
    pub fn is_ping_time_expired(&mut self, now: i64) -> bool {
        let tick = *self.ping_tick.get_or_insert(now);
        let elapsed = now.wrapping_sub(tick);
        if elapsed < i64::from(self.ping_interval) {
            return false;
        }
        self.ping_tick = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_value() {
        assert_eq!(LogArchive::default().name(), "LogArchive");
    }

    #[test]
    fn is_ping_time_expired_first_call_sets_tick() {
        let mut a = LogArchive {
            ping_interval: 1000,
            ..LogArchive::default()
        };
        assert!(!a.is_ping_time_expired(5000));
        assert!(!a.is_ping_time_expired(5999));
        assert!(a.is_ping_time_expired(6000));
        assert!(!a.is_ping_time_expired(6500));
        assert!(a.is_ping_time_expired(7000));
    }

    #[test]
    fn is_ping_time_expired_zero_interval() {
        let mut a = LogArchive::default();
        assert!(a.is_ping_time_expired(10));
        assert!(a.is_ping_time_expired(10));
    }
}
