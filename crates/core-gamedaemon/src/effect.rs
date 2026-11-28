//! `Effect.cpp` (lift file `effect_cpp_1.cpp`): the remain time of a passive effect.

/// PDB: `PassiveEffect`. The fields that `GetRemainDuration` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassiveEffect {
    /// PDB: `PassiveEffect::_updateTime` (+0x78). Milliseconds since the daemon start.
    pub update_time: i64,
    /// PDB: `EffectProperty::__default__::duration` (through `PassiveEffect::_prop`). Milliseconds.
    pub duration: i32,
}

/// LIFT: the low 32 bits of an `__int64`, as a `static_cast<long>` gives them.
// PARITY: the C++ cuts the value to 32 bits.
fn low_i32(v: i64) -> i32 {
    let b = v.to_le_bytes();
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

impl PassiveEffect {
    /// PDB: `PassiveEffect::GetRemainDuration` (GameDaemon 0x5a62a0).
    ///
    /// `now` is `GetTickCount64() - Daemon::Instance->StartSystemTick64` (R5: the caller gives `cx.now`). The
    /// elapsed time is cut down to a 100 ms step. The `wchar_t *` argument is not used.
    pub fn get_remain_duration(&self, now: i64) -> i32 {
        let elapsed = low_i32(now.wrapping_sub(self.update_time) / 100).wrapping_mul(100);
        let remain = self.duration.wrapping_sub(elapsed);
        if remain < 0 {
            return 0;
        }
        remain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_remain_duration_steps() {
        let e = PassiveEffect {
            update_time: 1000,
            duration: 5000,
        };
        assert_eq!(e.get_remain_duration(1000), 5000);
        assert_eq!(e.get_remain_duration(1099), 5000);
        assert_eq!(e.get_remain_duration(1150), 4900);
    }

    #[test]
    fn get_remain_duration_expired() {
        let e = PassiveEffect {
            update_time: 1000,
            duration: 5000,
        };
        assert_eq!(e.get_remain_duration(6000), 0);
        assert_eq!(e.get_remain_duration(9000), 0);
    }
}
