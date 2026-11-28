//! `CaptureTheFlag.h` (lift file `capturetheflag_h.cpp`): the two context slots of the capture the flag manager.

/// PDB: `CaptureTheFlag`.
///
/// LIFT: only the fields that the ported functions read. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptureTheFlag {
    /// PDB: `CaptureTheFlag::_flagCount` (+0xD628).
    pub flag_count: i32,
    /// PDB: `CaptureTheFlag::_lastFlagSpawnedTime` (+0xD630).
    pub last_flag_spawned_time: i64,
}

impl CaptureTheFlag {
    /// PDB: `CaptureTheFlag::Context1` (GameDaemon 0x180ed0). It gives the flag count (sign extended).
    pub fn context1(&self) -> i64 {
        i64::from(self.flag_count)
    }

    /// PDB: `CaptureTheFlag::Context2` (GameDaemon 0x180ee0). It gives the spawn time of the last flag.
    pub fn context2(&self) -> i64 {
        self.last_flag_spawned_time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context1_flag_count() {
        let mut ctf = CaptureTheFlag {
            flag_count: 3,
            ..Default::default()
        };
        assert_eq!(ctf.context1(), 3);
        ctf.flag_count = -2;
        assert_eq!(ctf.context1(), -2);
    }

    #[test]
    fn context2_last_flag_spawned_time() {
        let ctf = CaptureTheFlag {
            last_flag_spawned_time: 0x1_0000_0001,
            ..Default::default()
        };
        assert_eq!(ctf.context2(), 0x1_0000_0001);
    }
}
