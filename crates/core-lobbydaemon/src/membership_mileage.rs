//! `MembershipMileage.cpp`: the time sections of a membership mileage session.
//!
//! The mileage system (`Mileage::Start`, `MembershipMileage::Start`, `MembershipMileage::Stop`,
//! `MembershipMileage::GradeChanged`) is a `LIFT_STUB` in the C++ lift. ❓ Only IDA can give those bodies. This
//! module has the session part that the lift has. The callers will use it when the mileage system is ported.

/// PDB: `MembershipMileageSession::SectionType`.
// LIFT: the PDB enum is the argument type. The constants keep the values. A value out of range is an error.
pub mod section_type {
    /// PDB: `SECTIONTYPE_INVALID`.
    pub const INVALID: i32 = -1;
    /// PDB: `SECTIONTYPE_BASE`.
    pub const BASE: i32 = 0;
    /// PDB: `SECTIONTYPE_MILEAGE`.
    pub const MILEAGE: i32 = 1;
    /// PDB: `SECTIONTYPE_BOOST`.
    pub const BOOST: i32 = 2;
    /// PDB: `SECTIONTYPE_MAX`.
    pub const MAX: i32 = 3;
}

/// PDB: `Section<__int64>`. A time section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// PDB: `Section::start`.
    pub start: i64,
    /// PDB: `Section::end`.
    pub end: i64,
}

impl Section {
    /// PDB: `Section<__int64>::Intersect<__int64,std::vector,StlAllocator<Section<__int64>,2> >` (LobbyDaemon 0x5d240).
    ///
    /// Adds to `out` the overlap of each section of `first` with each section of `second`. The two lists
    /// must be in order and must not overlap in themselves. An overlap needs more than one point: two
    /// sections that touch at one edge give no section.
    pub fn intersect(first: &[Self], second: &[Self], out: &mut Vec<Self>) {
        let mut a = first.iter().peekable();
        let mut b = second.iter().peekable();
        while let (Some(x), Some(y)) = (a.peek(), b.peek()) {
            if x.end > y.start && y.end > x.start {
                out.push(Self {
                    start: x.start.max(y.start),
                    end: x.end.min(y.end),
                });
            }
            if x.end < y.end {
                a.next();
            } else {
                b.next();
            }
        }
    }
}

/// PDB: `MembershipMileageSession`. The part of the session that the lift has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MembershipMileageSession {
    /// PDB: `MileageSession::_owner->_config.mileage.id`. Only the logs read it.
    // LIFT: the session keeps the id, not a pointer to the owner.
    pub mileage_id: i32,
    /// PDB: `MembershipMileageSession::_sections`. One list for each section type.
    pub sections: [Vec<Section>; 3],
}

/// LIFT: the index of a section type. `None` for a value out of range (the C++ `(unsigned)type <= BOOST` test).
fn index(type_: i32) -> Option<usize> {
    usize::try_from(type_).ok().filter(|&i| i < 3)
}

impl MembershipMileageSession {
    /// PDB: `MembershipMileageSession::start` (LobbyDaemon 0x5cca0). Adds a section from `at` to the end of the
    /// grade.
    ///
    /// `grade_effective_to` is `Grade::_effectiveTo` of the grade, or `None` for a null grade.
    // LIFT: the C++ gives a `Grade*`. The function reads only `_effectiveTo`.
    pub fn start(&mut self, type_: i32, grade_effective_to: Option<i64>, at: i64, clikey: u64) {
        let (Some(i), Some(end)) = (index(type_), grade_effective_to) else {
            // PARITY: the C++ also sends the text to `AlertSender`.
            tracing::error!(
                mileage_id = self.mileage_id,
                r#type = type_,
                grade = grade_effective_to.is_some(),
                at,
                cli_key = format_args!("0x{clikey:X}"),
                "== CRASH == [membership-mileage], start session fail; invalid parameter"
            );
            return;
        };
        if let Some(list) = self.sections.get_mut(i) {
            list.push(Section { start: at, end });
        }
        tracing::debug!(
            mileage_id = self.mileage_id,
            r#type = type_,
            at,
            cli_key = format_args!("0x{clikey:X}"),
            "[membership-mileage], session started"
        );
    }

    /// PDB: `MembershipMileageSession::update` (LobbyDaemon 0x5ce40). Sets the end of the last section to the end
    /// of the grade.
    pub fn update(&mut self, type_: i32, grade_effective_to: Option<i64>, at: i64, clikey: u64) {
        let (Some(i), Some(end)) = (index(type_), grade_effective_to) else {
            // PARITY: the C++ also sends the text to `AlertSender`.
            tracing::error!(
                mileage_id = self.mileage_id,
                r#type = type_,
                grade = grade_effective_to.is_some(),
                at,
                cli_key = format_args!("0x{clikey:X}"),
                "== CRASH == [membership-mileage], update session fail; invalid parameter"
            );
            return;
        };
        let Some(section) = self.sections.get_mut(i).and_then(|l| l.last_mut()) else {
            // PARITY: the C++ also sends the text to `AlertSender`.
            tracing::error!(
                mileage_id = self.mileage_id,
                r#type = type_,
                at,
                cli_key = format_args!("0x{clikey:X}"),
                "== CRASH == [membership-mileage], update session fail; section not exists"
            );
            return;
        };
        section.end = end;
        tracing::debug!(
            mileage_id = self.mileage_id,
            r#type = type_,
            at,
            start = section.start,
            end,
            cli_key = format_args!("0x{clikey:X}"),
            "[membership-mileage], update session ok"
        );
    }

    /// PDB: `MembershipMileageSession::stop` (LobbyDaemon 0x5cfd0). Cuts the last section at `at`. No section =
    /// no change and no log.
    pub fn stop(&mut self, type_: i32, at: i64, clikey: u64) {
        let Some(i) = index(type_) else {
            // PARITY: the C++ also sends the text to `AlertSender`.
            tracing::error!(
                mileage_id = self.mileage_id,
                r#type = type_,
                at,
                cli_key = format_args!("0x{clikey:X}"),
                "== CRASH == [membership-mileage], stop session fail; invalid parameter"
            );
            return;
        };
        let Some(section) = self.sections.get_mut(i).and_then(|l| l.last_mut()) else {
            return;
        };
        section.end = section.end.min(at);
        tracing::debug!(
            mileage_id = self.mileage_id,
            r#type = type_,
            at,
            cli_key = format_args!("0x{clikey:X}"),
            "[membership-mileage], stop session ok"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(first: &[Section], second: &[Section]) -> Vec<Section> {
        let mut out = Vec::new();
        Section::intersect(first, second, &mut out);
        out
    }

    #[test]
    fn intersect_overlap() {
        assert_eq!(run(&[s(0, 10)], &[s(5, 20)]), [s(5, 10)]);
        assert_eq!(run(&[s(5, 20)], &[s(0, 10)]), [s(5, 10)]);
        assert_eq!(run(&[s(0, 30)], &[s(5, 10)]), [s(5, 10)]);
    }

    #[test]
    fn intersect_no_overlap() {
        assert!(run(&[s(0, 5)], &[s(10, 20)]).is_empty());
        assert!(run(&[s(10, 20)], &[s(0, 5)]).is_empty());
    }

    #[test]
    fn intersect_touching_edges_give_nothing() {
        assert!(run(&[s(0, 10)], &[s(10, 20)]).is_empty());
        assert!(run(&[s(10, 20)], &[s(0, 10)]).is_empty());
    }

    #[test]
    fn intersect_empty_first() {
        assert!(run(&[], &[s(0, 10)]).is_empty());
    }

    #[test]
    fn intersect_empty_second() {
        assert!(run(&[s(0, 10)], &[]).is_empty());
    }

    #[test]
    fn intersect_a_advances() {
        // `a.end < b.end`: the next section of `first` also meets the same section of `second`.
        assert_eq!(run(&[s(0, 5), s(8, 12)], &[s(2, 10)]), [s(2, 5), s(8, 10)]);
    }

    #[test]
    fn intersect_b_advances_on_equal_end() {
        // `a.end == b.end`: `b` goes on. Then the next section of `second` meets the same section of `first`.
        assert_eq!(
            run(&[s(0, 10), s(20, 30)], &[s(5, 10), s(25, 40)]),
            [s(5, 10), s(25, 30)]
        );
        assert_eq!(run(&[s(0, 20)], &[s(2, 5), s(8, 12)]), [s(2, 5), s(8, 12)]);
    }

    #[test]
    fn intersect_appends_to_out() {
        let mut out = vec![s(-2, -1)];
        Section::intersect(&[s(0, 10)], &[s(5, 20)], &mut out);
        assert_eq!(out, [s(-2, -1), s(5, 10)]);
    }

    fn s(start: i64, end: i64) -> Section {
        Section { start, end }
    }

    #[test]
    fn start_adds_section_to_end_of_grade() {
        let mut m = MembershipMileageSession::default();
        m.start(section_type::BOOST, Some(500), 100, 1);
        m.start(section_type::BOOST, Some(900), 600, 1);
        assert_eq!(m.sections[2], vec![s(100, 500), s(600, 900)]);
        assert!(m.sections[0].is_empty());
    }

    #[test]
    fn start_invalid_parameter_changes_nothing() {
        let mut m = MembershipMileageSession::default();
        m.start(section_type::INVALID, Some(500), 100, 1);
        m.start(section_type::MAX, Some(500), 100, 1);
        m.start(section_type::BASE, None, 100, 1);
        assert_eq!(m, MembershipMileageSession::default());
    }

    #[test]
    fn update_sets_end_of_last_section() {
        let mut m = MembershipMileageSession::default();
        m.start(section_type::MILEAGE, Some(500), 100, 1);
        m.start(section_type::MILEAGE, Some(900), 600, 1);
        m.update(section_type::MILEAGE, Some(1200), 700, 1);
        assert_eq!(m.sections[1], vec![s(100, 500), s(600, 1200)]);
    }

    #[test]
    fn update_with_no_section_or_bad_parameter_changes_nothing() {
        let mut m = MembershipMileageSession::default();
        m.update(section_type::BASE, Some(1200), 700, 1);
        m.start(section_type::BASE, Some(500), 100, 1);
        m.update(section_type::BASE, None, 700, 1);
        m.update(section_type::MAX, Some(1200), 700, 1);
        assert_eq!(m.sections[0], vec![s(100, 500)]);
    }

    #[test]
    fn stop_cuts_last_section_only_when_earlier() {
        let mut m = MembershipMileageSession::default();
        m.start(section_type::BASE, Some(500), 100, 1);
        m.stop(section_type::BASE, 800, 1);
        assert_eq!(m.sections[0], vec![s(100, 500)]);
        m.stop(section_type::BASE, 300, 1);
        assert_eq!(m.sections[0], vec![s(100, 300)]);
    }

    #[test]
    fn stop_with_no_section_or_bad_type_changes_nothing() {
        let mut m = MembershipMileageSession::default();
        m.stop(section_type::BOOST, 300, 1);
        m.stop(section_type::INVALID, 300, 1);
        assert_eq!(m, MembershipMileageSession::default());
    }
}
