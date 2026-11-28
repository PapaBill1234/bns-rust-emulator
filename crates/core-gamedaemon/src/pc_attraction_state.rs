//! `PcAttractionState.cpp` and `PcAttractionState.h` (lift files `pcattractionstate_cpp.cpp` and
//! `pcattractionstate_h.cpp`): the public raid state of a pc.
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold one class, thus they share this
//! module.

use contract::Millis;

use crate::pc::Pc;

/// LIFT: the low 32 bits of an `__int64`, as a `static_cast<long>` gives them.
// PARITY: the C++ cuts the value to 32 bits.
fn low_i32(v: i64) -> i32 {
    let b = v.to_le_bytes();
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// PDB: `PcPublicRaidState`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcPublicRaidState {
    /// PDB: `PcPublicRaidState::_lastAddScoreTime` (+16).
    pub last_add_score_time: i64,
    /// PDB: `PcPublicRaidState::_isEventAttendee` (+24).
    pub is_event_attendee: bool,
    /// PDB: `PcPublicRaidState::_addScoreCount` (+26).
    pub add_score_count: i16,
}

impl PcPublicRaidState {
    /// PDB: `PcPublicRaidState::SetAddScoreCoolTime` (GameDaemon 0x180bb0).
    pub fn set_add_score_cool_time(&mut self, now: Millis) {
        self.last_add_score_time = now.as_i64();
    }

    /// PDB: `PcPublicRaidState::CheckAddScoreCoolTime` (GameDaemon 0x18c880).
    ///
    /// A null pc gives false. Else it gives true when the time since the last add is at least
    /// `add_score_recycle_duration`. The C++ cuts the time difference to 32 bits.
    pub fn check_add_score_cool_time(
        &self,
        pc: Option<&Pc>,
        now: Millis,
        add_score_recycle_duration: i32,
    ) -> bool {
        if pc.is_none() {
            return false;
        }
        add_score_recycle_duration <= low_i32(now.as_i64().wrapping_sub(self.last_add_score_time))
    }

    /// PDB: `PcPublicRaidState::IsEventAttendee` (GameDaemon 0x180bc0).
    pub fn is_event_attendee(&self) -> bool {
        self.is_event_attendee
    }

    /// PDB: `PcPublicRaidState::SetEventAttendee` (GameDaemon 0x180bd0).
    pub fn set_event_attendee(&mut self) {
        self.is_event_attendee = true;
    }

    /// PDB: `PcPublicRaidState::ResetEventAttendee` (GameDaemon 0x180be0).
    pub fn reset_event_attendee(&mut self) {
        self.is_event_attendee = false;
    }

    /// PDB: `PcPublicRaidState::GetAddScoreCount` (GameDaemon 0x180bf0).
    pub fn get_add_score_count(&self) -> i16 {
        self.add_score_count
    }

    /// PDB: `PcPublicRaidState::IncrementAddScoreCount` (GameDaemon 0x180c00).
    // PARITY: the C++ `++` on a `short` wraps at 32767 (no check).
    pub fn increment_add_score_count(&mut self) {
        self.add_score_count = self.add_score_count.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_add_score_cool_time_stores_now() {
        let mut s = PcPublicRaidState::default();
        s.set_add_score_cool_time(Millis(1234));
        assert_eq!(s.last_add_score_time, 1234);
    }

    #[test]
    fn check_add_score_cool_time_null_pc() {
        let s = PcPublicRaidState::default();
        assert!(!s.check_add_score_cool_time(None, Millis(1_000_000), 0));
    }

    #[test]
    fn check_add_score_cool_time_elapsed_and_not() {
        let pc = Pc::default();
        let s = PcPublicRaidState {
            last_add_score_time: 1000,
            ..PcPublicRaidState::default()
        };
        assert!(s.check_add_score_cool_time(Some(&pc), Millis(1500), 500));
        assert!(s.check_add_score_cool_time(Some(&pc), Millis(1600), 500));
        assert!(!s.check_add_score_cool_time(Some(&pc), Millis(1499), 500));
    }

    #[test]
    fn check_add_score_cool_time_cuts_to_32_bits() {
        let pc = Pc::default();
        let s = PcPublicRaidState::default();
        // 0x1_0000_0000 ms cut to 32 bits is 0.
        assert!(!s.check_add_score_cool_time(Some(&pc), Millis(0x1_0000_0000), 1));
        // 0x8000_0000 ms cut to 32 bits is negative.
        assert!(!s.check_add_score_cool_time(Some(&pc), Millis(0x8000_0000), 0));
    }

    #[test]
    fn event_attendee_set_and_reset() {
        let mut s = PcPublicRaidState::default();
        assert!(!s.is_event_attendee());
        s.set_event_attendee();
        assert!(s.is_event_attendee());
        s.reset_event_attendee();
        assert!(!s.is_event_attendee());
    }

    #[test]
    fn increment_add_score_count_wraps() {
        let mut s = PcPublicRaidState::default();
        s.increment_add_score_count();
        assert_eq!(s.get_add_score_count(), 1);
        s.add_score_count = i16::MAX;
        s.increment_add_score_count();
        assert_eq!(s.get_add_score_count(), i16::MIN);
    }
}
