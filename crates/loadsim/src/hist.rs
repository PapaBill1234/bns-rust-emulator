//! A log-bucket histogram for latency values.
//!
//! Each power of two has [`SUB`] buckets of equal width. So the error of a
//! quantile is at most 1 / [`SUB`] (12.5 %) of the value. A record is two shifts
//! and one add. The memory is fixed: [`BUCKETS`] counters.
//!
//! ```
//! use loadsim::hist::Hist;
//! let mut h = Hist::new();
//! for v in 1..=1000 { h.record(v); }
//! assert!((500..=563).contains(&h.quantile(0.5)));
//! assert_eq!(h.max(), 1000);
//! ```

/// Buckets in each power of two.
pub const SUB: u64 = 8;
const SUB_USIZE: usize = 8;
const SUB_BITS: u32 = 3;
/// The number of buckets: values below [`SUB`] have one bucket each; each of the
/// other 61 powers of two has [`SUB`].
pub const BUCKETS: usize = SUB_USIZE * 62;

/// A histogram of `u64` values (for example nanoseconds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hist {
    counts: Vec<u64>,
    count: u64,
    sum: u64,
    max: u64,
}

impl Default for Hist {
    fn default() -> Self {
        Self::new()
    }
}

/// The bucket of a value.
#[allow(clippy::cast_possible_truncation)] // The result is below `BUCKETS`.
const fn bucket_of(v: u64) -> usize {
    if v < SUB {
        return v as usize;
    }
    let msb = 63 - v.leading_zeros();
    let sub = (v >> (msb - SUB_BITS)) & (SUB - 1);
    ((msb - SUB_BITS + 1) as u64 * SUB + sub) as usize
}

/// The largest value of a bucket.
const fn bucket_high(index: usize) -> u64 {
    let index = index as u64;
    if index < SUB {
        return index;
    }
    let shift = index / SUB - 1;
    let low = (SUB + index % SUB) << shift;
    low + ((1u64 << shift) - 1)
}

impl Hist {
    /// Makes an empty histogram.
    #[must_use]
    pub fn new() -> Self {
        Self {
            counts: vec![0; BUCKETS],
            count: 0,
            sum: 0,
            max: 0,
        }
    }

    /// Adds one value.
    pub fn record(&mut self, v: u64) {
        if let Some(c) = self.counts.get_mut(bucket_of(v)) {
            *c += 1;
        }
        self.count += 1;
        self.sum = self.sum.saturating_add(v);
        self.max = self.max.max(v);
    }

    /// Adds all values of `other`.
    pub fn merge(&mut self, other: &Self) {
        for (a, b) in self.counts.iter_mut().zip(&other.counts) {
            *a += b;
        }
        self.count += other.count;
        self.sum = self.sum.saturating_add(other.sum);
        self.max = self.max.max(other.max);
    }

    /// The number of values.
    #[must_use]
    pub const fn count(&self) -> u64 {
        self.count
    }

    /// The sum of all values.
    #[must_use]
    pub const fn sum(&self) -> u64 {
        self.sum
    }

    /// The largest value (exact).
    #[must_use]
    pub const fn max(&self) -> u64 {
        self.max
    }

    /// The mean, or 0 for an empty histogram.
    #[must_use]
    pub fn mean(&self) -> u64 {
        self.sum.checked_div(self.count).unwrap_or(0)
    }

    /// The value at quantile `q` (0.0 to 1.0): the top of the bucket that holds
    /// it, but not more than the largest value. 0 for an empty histogram.
    #[must_use]
    pub fn quantile(&self, q: f64) -> u64 {
        if self.count == 0 {
            return 0;
        }
        // The rank of the value, from 1. The float math is exact enough: the result is clamped.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let rank = ((q.clamp(0.0, 1.0) * self.count as f64).ceil() as u64).clamp(1, self.count);
        let mut seen = 0u64;
        for (i, c) in self.counts.iter().enumerate() {
            seen += c;
            if seen >= rank {
                return bucket_high(i).min(self.max);
            }
        }
        self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_of_is_monotonic_and_in_range() {
        let mut last = 0;
        for shift in 0..64 {
            for v in [
                1u64 << shift,
                (1u64 << shift) + 1,
                (1u64 << shift) | ((1u64 << shift) >> 1),
                u64::MAX >> (63 - shift),
            ] {
                let b = bucket_of(v);
                assert!(b < BUCKETS, "{v}");
                assert!(bucket_high(b) >= v, "{v}");
                if b > 0 {
                    assert!(bucket_high(b - 1) < v, "{v}");
                }
                last = last.max(b);
            }
        }
        assert_eq!(last, BUCKETS - 1);
        assert_eq!(bucket_of(u64::MAX), BUCKETS - 1);
        assert_eq!(bucket_high(BUCKETS - 1), u64::MAX);
    }

    #[test]
    fn small_values_are_exact() {
        let mut h = Hist::new();
        for v in 0..16 {
            h.record(v);
        }
        assert_eq!(h.quantile(0.0), 0);
        assert_eq!(h.quantile(0.5), 7);
        assert_eq!(h.quantile(1.0), 15);
        assert_eq!(h.mean(), 7);
    }

    #[test]
    fn quantile_error_is_below_one_eighth() {
        let mut h = Hist::new();
        for v in 1..=100_000u64 {
            h.record(v);
        }
        for (q, exact) in [(0.5, 50_000u64), (0.99, 99_000), (0.999, 99_900)] {
            let got = h.quantile(q);
            assert!(got >= exact && got <= exact + exact / 8, "{q}: {got}");
        }
        assert_eq!(h.quantile(1.0), 100_000);
    }

    #[test]
    fn merge_adds_counts() {
        let (mut a, mut b) = (Hist::new(), Hist::new());
        a.record(10);
        b.record(1_000);
        b.record(5);
        a.merge(&b);
        assert_eq!(a.count(), 3);
        assert_eq!(a.max(), 1_000);
        assert_eq!(a.sum(), 1_015);
        assert_eq!(a.quantile(0.5), 10);
    }

    #[test]
    fn empty_histogram_gives_zero() {
        let h = Hist::new();
        assert_eq!((h.quantile(0.99), h.mean(), h.max(), h.count()), (0, 0, 0, 0));
    }
}
