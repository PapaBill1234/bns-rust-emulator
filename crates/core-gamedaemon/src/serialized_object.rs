//! `SerializedObject.h` (lift file `serializedobject_h.cpp`): the timer slot of `LtExpireSO`.

/// PDB: `LtExpireSO`.
///
/// LIFT: only the field that the ported function writes. The base `SerializedObject` comes with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LtExpireSo {
    /// PDB: `LtExpireSO::_enable` (+0x70).
    pub enable: bool,
}

impl LtExpireSo {
    /// PDB: `LtExpireSO::TimerExpired` (GameDaemon 0x4307b0). It clears the enable flag. The elapsed time is not
    /// used.
    pub fn timer_expired(&mut self, _elapsed: i32) {
        self.enable = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_expired_clears_enable() {
        let mut so = LtExpireSo { enable: true };
        so.timer_expired(100);
        assert!(!so.enable);
        so.timer_expired(0);
        assert!(!so.enable);
    }
}
