//! `Campfire.cpp` and `FieldItem.cpp`: the remain time getters. The time unit is 100 ms steps.
//!
//! `now` is `GetTickCount64() - Daemon::StartSystemTick64`. The core has no clock: the caller gives it.

/// PDB: `Campfire`. Only the fields that the ported function uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Campfire {
    /// PDB: `Campfire::_remainDuration`.
    pub remain_duration: i32,
    /// PDB: `Campfire::_updateTime`.
    pub update_time: i64,
}

impl Campfire {
    /// PDB: `Campfire::GetRemainDuration` (GameDaemon 0x64350). It is never below 0.
    pub fn get_remain_duration(&self, now: i64) -> i32 {
        // PARITY: the C++ casts the step count to `long` (32 bits). The value wraps.
        #[allow(clippy::cast_possible_truncation)]
        let steps = (now.wrapping_sub(self.update_time) / 100) as i32;
        let remain = self.remain_duration.wrapping_sub(steps.wrapping_mul(100));
        remain.max(0)
    }
}

/// PDB: `FieldItem`. Only the fields that the ported functions use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldItem {
    /// PDB: `FieldItem::remainedDecomposition`.
    pub remained_decomposition: i64,
    /// PDB: `FieldItem::droppedTime`.
    pub dropped_time: i64,
    /// PDB: `FieldItem::remainedExplosion`.
    pub remained_explosion: i64,
    /// PDB: `FieldItem::activatedTime`.
    pub activated_time: i64,
}

impl FieldItem {
    /// PDB: `FieldItem::GetRemainedDecomposition` (GameDaemon 0x5a0a90). It is never below 0.
    pub fn get_remained_decomposition(&self, now: i64) -> i64 {
        let used = now.wrapping_sub(self.dropped_time) / 100 * 100;
        self.remained_decomposition.wrapping_sub(used).max(0)
    }

    /// PDB: `FieldItem::GetRemainedExplosion` (GameDaemon 0x5a0af0). It is never below 0.
    pub fn get_remained_explosion(&self, now: i64) -> i64 {
        let used = now.wrapping_sub(self.activated_time) / 100 * 100;
        self.remained_explosion.wrapping_sub(used).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campfire_remain_steps_and_floor() {
        let c = Campfire {
            remain_duration: 1000,
            update_time: 50,
        };
        assert_eq!(c.get_remain_duration(50), 1000);
        assert_eq!(c.get_remain_duration(249), 900);
        assert_eq!(c.get_remain_duration(1050), 0);
        assert_eq!(c.get_remain_duration(5050), 0);
    }

    #[test]
    fn field_item_remain_steps_and_floor() {
        let f = FieldItem {
            remained_decomposition: 500,
            dropped_time: 10,
            remained_explosion: 300,
            activated_time: 20,
        };
        assert_eq!(f.get_remained_decomposition(209), 400);
        assert_eq!(f.get_remained_decomposition(9999), 0);
        assert_eq!(f.get_remained_explosion(119), 300);
        assert_eq!(f.get_remained_explosion(120), 200);
        assert_eq!(f.get_remained_explosion(9999), 0);
    }
}
