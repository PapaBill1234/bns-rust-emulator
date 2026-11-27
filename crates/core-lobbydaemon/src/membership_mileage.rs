//! The membership mileage sections. C++ file: `MembershipMileage.cpp`.

/// PDB: `Section<__int64>` (sizeof 0x10). A time span from `start` to `end`.
///
/// LIFT: the C++ struct is in `Mileage.h`. The Rust crate has no `mileage` module yet, so the struct is here
/// with its only function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller MembershipMileage::Stop not ported")
)]
pub(crate) struct Section<T> {
    /// PDB: `start`.
    pub(crate) start: T,
    /// PDB: `end`.
    pub(crate) end: T,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "caller MembershipMileage::Stop not ported")
)]
impl<T: Copy + PartialOrd> Section<T> {
    /// PDB: `Section<__int64>::Intersect<__int64,std::vector,StlAllocator<Section<__int64>,2> >` (LobbyDaemon 0x5d240).
    ///
    /// Adds to `out` the overlap of each section of `first` with each section of `second`. The two lists
    /// must be in order and must not overlap in themselves. An overlap needs more than one point: two
    /// sections that touch at one edge give no section.
    pub(crate) fn intersect(first: &[Self], second: &[Self], out: &mut Vec<Self>) {
        let mut a = first.iter().peekable();
        let mut b = second.iter().peekable();
        while let (Some(x), Some(y)) = (a.peek(), b.peek()) {
            if x.end > y.start && y.end > x.start {
                out.push(Self {
                    start: if x.start > y.start { x.start } else { y.start },
                    end: if x.end < y.end { x.end } else { y.end },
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

#[cfg(test)]
mod tests {
    use super::*;

    fn s(start: i64, end: i64) -> Section<i64> {
        Section { start, end }
    }

    fn run(first: &[Section<i64>], second: &[Section<i64>]) -> Vec<Section<i64>> {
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
}
