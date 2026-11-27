//! PDB: `TimeBasedPlaySeasonSchedule` (LobbyDaemon.h). The time based play seasons that the hello ok to a gamed
//! sends.
//!
//! LIFT: `SetupNpScheduleInfoJob`, which fills the data from the NP policy, is not lifted. The daemon keeps the
//! constructor values. // ❓ The data stays at the constructor values until that job is ported.

use crate::lobby_daemon_np::locale_hour_to_utc_time;

/// PDB: `TimeBasedPlaySeasonSchedule::Period`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Period {
    /// PDB: `startTimeUTC`.
    pub start_time_utc: i64,
    /// PDB: `endTimeUTC`.
    pub end_time_utc: i64,
}

/// PDB: `TimeBasedPlaySeasonSchedule::Reward`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    /// PDB: `id`.
    pub id: i32,
    /// PDB: `goodsId`.
    pub goods_id: i32,
    /// PDB: `quantity`.
    pub quantity: i32,
}

/// PDB: `TimeBasedPlaySeasonSchedule::Rule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// PDB: `minutes`.
    pub minutes: i16,
    /// PDB: `rewardList`. The index is `RewardType`.
    pub reward_list: [Reward; REWARDTYPE_COUNT],
}

/// PDB: `TimeBasedPlaySeasonSchedule::REWARDTYPE_COUNT`.
pub const REWARDTYPE_COUNT: usize = 4;
/// The rules of one `Data`. PDB: the size of `Data::rule`.
pub const RULE_COUNT: usize = 6;

impl Rule {
    /// PDB: `TimeBasedPlaySeasonSchedule::Rule::Rule` (LobbyDaemon 0x72d50). Minutes -1 and zero rewards: the end
    /// mark of the rule list.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            minutes: -1,
            reward_list: [Reward {
                id: 0,
                goods_id: 0,
                quantity: 0,
            }; REWARDTYPE_COUNT],
        }
    }

    /// LIFT: no PDB name. The end-of-list test of `Compose` (0x99ef0): all reward ids are 0 and minutes is -1.
    #[must_use]
    pub fn is_end(&self) -> bool {
        self.reward_list.iter().all(|r| r.id == 0) && self.minutes == -1
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `TimeBasedPlaySeasonSchedule::Data`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Data {
    /// PDB: `scheduleNumber`.
    pub schedule_number: i32,
    /// PDB: `resetHour`.
    pub reset_hour: i32,
    /// PDB: `resetHourTimeZoneBiasSecond`.
    pub reset_hour_time_zone_bias_second: i32,
    /// PDB: `targetType`. 0 = a daily reset, 1 = one reset at the end of the season.
    pub target_type: i8,
    /// PDB: `scheduleTime`.
    pub schedule_time: Period,
    /// PDB: `rule`.
    pub rule: [Rule; RULE_COUNT],
}

/// The seconds of one day.
const DAY: i64 = 86_400;

impl Data {
    /// LIFT: no symbol in the PDB. The `TimeBasedPlaySeasonSchedule` constructor (0x99df0) inlines this body.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            schedule_number: 0,
            reset_hour: 0,
            reset_hour_time_zone_bias_second: 0,
            target_type: -1,
            schedule_time: Period {
                start_time_utc: 0,
                end_time_utc: 0,
            },
            rule: [Rule::new(); RULE_COUNT],
        }
    }

    /// PDB: `TimeBasedPlaySeasonSchedule::Data::GetNextResetTimeUTC` (LobbyDaemon 0x99d20). Returns
    /// `(prevResetTimeUTC, nextResetTimeUTC)`.
    ///
    /// LIFT: `now` is the value of `_time64(nullptr)` in the C++ body. The core has no clock, so the caller gives
    /// it.
    #[must_use]
    pub const fn get_next_reset_time_utc(&self, condition_time_utc: i64, now: i64) -> (i64, i64) {
        let start = self.schedule_time.start_time_utc;
        let reset = if start > condition_time_utc {
            if self.target_type != 0 {
                if self.target_type == 1 {
                    return (start, self.schedule_time.end_time_utc);
                }
                return (0, 0);
            }
            let reset =
                locale_hour_to_utc_time(self.reset_hour, start, self.reset_hour_time_zone_bias_second);
            if reset <= start { reset + DAY } else { reset }
        } else {
            if self.schedule_time.end_time_utc < condition_time_utc {
                return (0, 0);
            }
            if self.target_type != 0 {
                return (start, self.schedule_time.end_time_utc);
            }
            let reset = locale_hour_to_utc_time(self.reset_hour, now, self.reset_hour_time_zone_bias_second);
            if reset <= now { reset + DAY } else { reset }
        };
        (reset - DAY, reset)
    }
}

impl Default for Data {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `TimeBasedPlaySeasonSchedule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeBasedPlaySeasonSchedule {
    /// PDB: `_scheduleData`. Index 0 has target type 0, index 1 has target type 1.
    pub schedule_data: [Data; 2],
    /// PDB: `_invalidScheduleData`.
    pub invalid_schedule_data: Data,
}

impl TimeBasedPlaySeasonSchedule {
    /// PDB: `TimeBasedPlaySeasonSchedule::TimeBasedPlaySeasonSchedule` (LobbyDaemon 0x99df0).
    #[must_use]
    pub const fn new() -> Self {
        let mut schedule_data = [Data::new(); 2];
        schedule_data[0].target_type = 0;
        schedule_data[1].target_type = 1;
        Self {
            schedule_data,
            invalid_schedule_data: Data::new(),
        }
    }

    /// PDB: `TimeBasedPlaySeasonSchedule::Compose` (LobbyDaemon 0x99ef0). Writes the `"CQiiiqqChiiii;;"` part of
    /// the gamed hello ok: a `u16` count, then for each data the head fields, a `u16` count and the rules up to the
    /// end mark.
    ///
    /// PARITY: the C++ calls `Packet::Allocate` when the buffer has less than 0x17 or 0x12 free bytes. The two data
    /// need at most 278 bytes, so the call has no effect after the 5-field hello head. The port writes into one
    /// frame and has no fail path.
    pub fn compose(&self, out: &mut Vec<u8>) {
        // C++: the loop runs over the 2 entries of `_scheduleData`.
        out.extend_from_slice(&2u16.to_le_bytes());
        for data in &self.schedule_data {
            // C++: `Q` writes the low byte of `(int)targetType`.
            out.extend_from_slice(&data.target_type.to_le_bytes());
            out.extend_from_slice(&data.reset_hour.to_le_bytes());
            out.extend_from_slice(&data.reset_hour_time_zone_bias_second.to_le_bytes());
            out.extend_from_slice(&data.schedule_number.to_le_bytes());
            out.extend_from_slice(&data.schedule_time.start_time_utc.to_le_bytes());
            out.extend_from_slice(&data.schedule_time.end_time_utc.to_le_bytes());
            let count_at = out.len();
            out.extend_from_slice(&0u16.to_le_bytes());
            let mut count: u16 = 0;
            for rule in data.rule.iter().take_while(|r| !r.is_end()) {
                out.extend_from_slice(&rule.minutes.to_le_bytes());
                for reward in &rule.reward_list {
                    out.extend_from_slice(&reward.id.to_le_bytes());
                }
                count += 1;
            }
            out[count_at..count_at + 2].copy_from_slice(&count.to_le_bytes());
        }
    }
}

impl Default for TimeBasedPlaySeasonSchedule {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_values() {
        let s = TimeBasedPlaySeasonSchedule::new();
        assert_eq!(s.schedule_data[0].target_type, 0);
        assert_eq!(s.schedule_data[1].target_type, 1);
        assert_eq!(s.invalid_schedule_data.target_type, -1);
        assert!(s.schedule_data[0].rule.iter().all(Rule::is_end));
        assert_eq!(Rule::default().minutes, -1);
    }

    #[test]
    fn compose_default_has_no_rules() {
        let mut out = Vec::new();
        TimeBasedPlaySeasonSchedule::new().compose(&mut out);
        let mut want = vec![2, 0];
        for target in [0u8, 1] {
            want.push(target);
            want.extend_from_slice(&[0; 12 + 16]);
            want.extend_from_slice(&[0, 0]);
        }
        assert_eq!(out, want);
    }

    #[test]
    fn compose_stops_at_the_end_mark() {
        let mut s = TimeBasedPlaySeasonSchedule::new();
        let d = &mut s.schedule_data[0];
        d.reset_hour = 6;
        d.schedule_number = 7;
        d.rule[0].minutes = 30;
        d.rule[0].reward_list[1].id = 5;
        // Minutes -1 with a reward id is not the end mark.
        d.rule[1].reward_list[3].id = 9;
        // Rule 3 comes after the end mark at rule 2: the C++ does not send it.
        d.rule[3].minutes = 60;
        let mut out = Vec::new();
        s.compose(&mut out);
        let mut want = vec![2, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0];
        want.extend_from_slice(&[0; 16]);
        want.extend_from_slice(&[2, 0]);
        want.extend_from_slice(&[30, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        want.extend_from_slice(&[0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0]);
        want.push(1);
        want.extend_from_slice(&[0; 12 + 16 + 2]);
        assert_eq!(out, want);
    }

    #[test]
    fn next_reset_time() {
        let mut d = Data::new();
        d.target_type = 1;
        d.schedule_time = Period {
            start_time_utc: 1000,
            end_time_utc: 5000,
        };
        // Before the start, and in the season: the season period.
        assert_eq!(d.get_next_reset_time_utc(500, 0), (1000, 5000));
        assert_eq!(d.get_next_reset_time_utc(2000, 0), (1000, 5000));
        // After the end: no reset.
        assert_eq!(d.get_next_reset_time_utc(6000, 0), (0, 0));
        // An other target type before the start: no reset.
        d.target_type = 2;
        assert_eq!(d.get_next_reset_time_utc(500, 0), (0, 0));

        // Daily reset at 06:00 UTC.
        let day = 1_546_300_800; // 2019-01-01 00:00 UTC
        d.target_type = 0;
        d.reset_hour = 6;
        d.schedule_time = Period {
            start_time_utc: day + 3 * 3600,
            end_time_utc: day + 10 * DAY,
        };
        // Before the start: the first reset after the start.
        assert_eq!(
            d.get_next_reset_time_utc(day, 0),
            (day + 6 * 3600 - DAY, day + 6 * 3600)
        );
        // In the season: the reset after `now`. A reset at `now` goes to the next day.
        let now = day + 2 * DAY + 6 * 3600;
        assert_eq!(d.get_next_reset_time_utc(day + DAY, now), (now, now + DAY));
        assert_eq!(d.get_next_reset_time_utc(day + DAY, now - 1), (now - DAY, now));
    }
}
