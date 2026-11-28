//! `User.cpp`: the time based play info list and the pc cafe debug code of the user.

use crate::wide::wcsncpy;

/// PDB: `TimeBasedPlayInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeBasedPlayInfo {
    /// PDB: `TimeBasedPlayInfo::scheduleNumber`.
    pub schedule_number: i32,
    /// PDB: `TimeBasedPlayInfo::duration`.
    pub duration: i32,
    /// PDB: `TimeBasedPlayInfo::startTimeUTC`.
    pub start_time_utc: i64,
    /// PDB: `TimeBasedPlayInfo::expireTimeUTC`.
    pub expire_time_utc: i64,
    /// PDB: `TimeBasedPlayInfo::acknowledgedPlayTime`.
    pub acknowledged_play_time: i16,
    /// PDB: `TimeBasedPlayInfo::rewardList`.
    pub reward_list: [u8; 4],
    /// PDB: `TimeBasedPlayInfo::activated`.
    pub activated: bool,
}

/// PDB: `TimeBasedPlayInfoList`.
///
/// LIFT: the two SRW locks (`_infoLock`, `_timeLock`) are no-ops. The caller holds `&mut`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeBasedPlayInfoList {
    /// PDB: `TimeBasedPlayInfoList::_isPcCafe`.
    pub is_pc_cafe: bool,
    /// PDB: `TimeBasedPlayInfoList::_useLock`.
    pub use_lock: bool,
    /// PDB: `TimeBasedPlayInfoList::_lastCheckTimeUTC`.
    pub last_check_time_utc: i64,
    /// PDB: `TimeBasedPlayInfoList::_lastResetTimeUTC`.
    pub last_reset_time_utc: [i64; 2],
    /// PDB: `TimeBasedPlayInfoList::_nextResetTimeUTC`.
    pub next_reset_time_utc: [i64; 2],
    /// PDB: `TimeBasedPlayInfoList::_timeBasedPlayInfo`.
    pub time_based_play_info: [TimeBasedPlayInfo; 2],
}

/// LIFT: the C++ indexes the arrays with `targetType` and no range check. The port gives `None` outside 0..2.
fn target_index(target_type: i8) -> Option<usize> {
    usize::try_from(target_type).ok().filter(|&i| i < 2)
}

impl TimeBasedPlayInfoList {
    /// PDB: `TimeBasedPlayInfoList::GetValidCheckTimeUTC` (GameDaemon 0x3e22b0).
    ///
    /// No schedule or no expire time gives 0. Else `now`, at most the next reset time minus 1.
    // LIFT: the C++ reads `_time64` two times. The port takes one `now`.
    pub fn get_valid_check_time_utc(&self, target_type: i8, now: i64) -> i64 {
        let Some(t) = target_index(target_type) else {
            return 0;
        };
        let info = &self.time_based_play_info[t];
        if info.schedule_number == 0 || info.expire_time_utc == 0 {
            return 0;
        }
        let valid_time_utc = self.next_reset_time_utc[t] - 1;
        if now < valid_time_utc {
            return now;
        }
        valid_time_utc
    }

    /// PDB: `TimeBasedPlayInfoList::SetData` (GameDaemon 0x3e2370).
    ///
    /// A source with no lock copies the schedule, the duration, the times and the play time of both entries.
    pub fn set_data(&mut self, info_list: &Self) {
        if info_list.use_lock {
            return;
        }
        for (dst, src) in self
            .time_based_play_info
            .iter_mut()
            .zip(info_list.time_based_play_info.iter())
        {
            dst.schedule_number = src.schedule_number;
            dst.duration = src.duration;
            dst.start_time_utc = src.start_time_utc;
            dst.expire_time_utc = src.expire_time_utc;
            dst.acknowledged_play_time = src.acknowledged_play_time;
        }
    }

    /// PDB: `TimeBasedPlayInfoList::SetDurationForDebug` (GameDaemon 0x3e24a0).
    ///
    /// Only a list with the lock: set the duration and the last reset time (`now`).
    pub fn set_duration_for_debug(&mut self, target_type: i8, duration: i32, now: i64) -> bool {
        if !self.use_lock {
            return false;
        }
        if let Some(t) = target_index(target_type) {
            self.time_based_play_info[t].duration = duration;
            self.last_reset_time_utc[t] = now;
        }
        true
    }

    /// PDB: `TimeBasedPlayInfoList::SetLastCheckTimeUTC` (GameDaemon 0x3e2260). Only a list with the lock.
    pub fn set_last_check_time_utc(&mut self, check_time_utc: i64) {
        if self.use_lock {
            self.last_check_time_utc = check_time_utc;
        }
    }
}

/// PDB: `User` (the pc cafe fields).
// LIFT: `User` (user.rs) is small and `Copy`. The pc cafe fields have their own struct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserPcCafe {
    /// PDB: `User::PcCafeCode`.
    pub pc_cafe_code: [u16; 17],
    /// PDB: `User::ChargeBaseType`.
    pub charge_base_type: i8,
    /// PDB: `User::tencentPcCafeType`.
    pub tencent_pc_cafe_type: u32,
    /// PDB: `User::tencentPcCafeLevel`.
    pub tencent_pc_cafe_level: u32,
    /// PDB: `User::timeBasedPlayInfoList`.
    pub time_based_play_info_list: TimeBasedPlayInfoList,
}

impl UserPcCafe {
    /// PDB: `User::SetPcCafeDebugCode` (GameDaemon 0x3e4650).
    ///
    /// Publishers 1, 4 and 8 copy the code and set the charge base type 2. Publisher 2 sets the tencent type and
    /// level. The time based play schedule marks the pc cafe.
    /// `publisher_code` is `User::PublisherCode()`. `use_time_based_play_schedule` is
    /// `ContentsRuleConfig::_useTimeBasedPlaySchedule`.
    pub fn set_pc_cafe_debug_code(
        &mut self,
        publisher_code: i8,
        code: &[u16],
        level: i8,
        use_time_based_play_schedule: bool,
    ) {
        match publisher_code {
            1 | 4 | 8 => {
                wcsncpy(&mut self.pc_cafe_code, code);
                self.charge_base_type = 2;
            }
            2 => {
                self.tencent_pc_cafe_type = 1;
                self.tencent_pc_cafe_level = i32::from(level).cast_unsigned();
            }
            _ => {}
        }
        if use_time_based_play_schedule {
            self.time_based_play_info_list.is_pc_cafe = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    fn list() -> TimeBasedPlayInfoList {
        let mut l = TimeBasedPlayInfoList::default();
        l.time_based_play_info[1] = TimeBasedPlayInfo {
            schedule_number: 3,
            duration: 60,
            start_time_utc: 10,
            expire_time_utc: 20,
            acknowledged_play_time: 5,
            reward_list: [1, 2, 3, 4],
            activated: true,
        };
        l.next_reset_time_utc[1] = 1000;
        l
    }

    #[test]
    fn valid_check_time_branches() {
        let mut l = list();
        assert_eq!(l.get_valid_check_time_utc(0, 5), 0);
        assert_eq!(l.get_valid_check_time_utc(1, 500), 500);
        assert_eq!(l.get_valid_check_time_utc(1, 999), 999);
        assert_eq!(l.get_valid_check_time_utc(1, 2000), 999);
        l.time_based_play_info[1].expire_time_utc = 0;
        assert_eq!(l.get_valid_check_time_utc(1, 500), 0);
        assert_eq!(l.get_valid_check_time_utc(2, 500), 0);
    }

    #[test]
    fn set_data_branches() {
        let src = list();
        let mut dst = TimeBasedPlayInfoList::default();
        dst.set_data(&src);
        let got = dst.time_based_play_info[1];
        assert_eq!(
            (got.schedule_number, got.duration, got.start_time_utc),
            (3, 60, 10)
        );
        assert_eq!((got.expire_time_utc, got.acknowledged_play_time), (20, 5));
        assert_eq!(got.reward_list, [0; 4]);
        assert!(!got.activated);
        let mut locked = src;
        locked.use_lock = true;
        locked.time_based_play_info[1].duration = 99;
        dst.set_data(&locked);
        assert_eq!(dst.time_based_play_info[1].duration, 60);
    }

    #[test]
    fn debug_duration_and_check_time_need_lock() {
        let mut l = list();
        assert!(!l.set_duration_for_debug(1, 7, 50));
        l.set_last_check_time_utc(40);
        assert_eq!(l.last_check_time_utc, 0);
        l.use_lock = true;
        assert!(l.set_duration_for_debug(1, 7, 50));
        assert_eq!(
            (l.time_based_play_info[1].duration, l.last_reset_time_utc[1]),
            (7, 50)
        );
        l.set_last_check_time_utc(40);
        assert_eq!(l.last_check_time_utc, 40);
    }

    #[test]
    fn pc_cafe_debug_code_branches() {
        for publisher in [1, 4, 8] {
            let mut u = UserPcCafe::default();
            u.set_pc_cafe_debug_code(publisher, &utf16("CAFE"), 3, false);
            assert_eq!(&u.pc_cafe_code[..5], &[67, 65, 70, 69, 0]);
            assert_eq!(u.charge_base_type, 2);
            assert!(!u.time_based_play_info_list.is_pc_cafe);
        }
        let mut u = UserPcCafe::default();
        u.set_pc_cafe_debug_code(2, &utf16("X"), -1, true);
        assert_eq!((u.tencent_pc_cafe_type, u.tencent_pc_cafe_level), (1, u32::MAX));
        assert_eq!(u.pc_cafe_code[0], 0);
        assert!(u.time_based_play_info_list.is_pc_cafe);
        let mut u = UserPcCafe::default();
        u.set_pc_cafe_debug_code(3, &utf16("X"), 1, false);
        assert_eq!(u, UserPcCafe::default());
    }
}
