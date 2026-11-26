//! A hierarchical timer wheel with millisecond resolution.
//!
//! | Item | Value |
//! | --- | --- |
//! | Levels | 6 |
//! | Slots per level | 64 |
//! | Slot width of level `n` | `64^n` ms |
//! | Range | `2^36` ms (about 2 years). A later timer waits on the top level. |
//! | Set, move, cancel | O(1) |
//! | Next deadline | O(levels), with one bit mask per level |
//!
//! Each token has at most one timer. `set` with a token that is set moves the
//! timer. Timers of the same millisecond fire in the order of their `set`.

use crate::hash::U64Map;
use contract::{Millis, TimerToken};
use slab::Slab;

const LEVELS_U32: u32 = 6;
const LEVELS: usize = LEVELS_U32 as usize;
const SLOT_BITS: u32 = 6;
const SLOTS: usize = 1 << SLOT_BITS;
const SLOT_MASK: u64 = SLOTS as u64 - 1;
const SLOT_MASK_U32: u32 = (1 << SLOT_BITS) - 1;
const MAX_SPAN: u64 = 1 << (SLOT_BITS * LEVELS_U32);
/// The list of the timers that are due now.
const DUE: usize = LEVELS * SLOTS;
const LISTS: usize = DUE + 1;
const NIL: u32 = u32::MAX;

struct Entry {
    token: TimerToken,
    when: u64,
    prev: u32,
    next: u32,
    list: u16,
}

#[derive(Clone, Copy)]
struct List {
    head: u32,
    tail: u32,
}

/// The timer wheel of one shard.
pub(crate) struct TimerWheel {
    /// The wheel position. All timers before it are in the `DUE` list.
    elapsed: u64,
    occupied: [u64; LEVELS],
    lists: Box<[List; LISTS]>,
    entries: Slab<Entry>,
    by_token: U64Map<TimerToken, u32>,
}

impl TimerWheel {
    pub(crate) fn new() -> Self {
        Self {
            elapsed: 0,
            occupied: [0; LEVELS],
            lists: Box::new([List { head: NIL, tail: NIL }; LISTS]),
            entries: Slab::new(),
            by_token: U64Map::default(),
        }
    }

    /// The number of timers.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Starts the timer of `token`, or moves it when it is set.
    pub(crate) fn set(&mut self, token: TimerToken, at: Millis) {
        if let Some(&idx) = self.by_token.get(&token) {
            self.unlink(idx);
            if let Some(e) = self.entries.get_mut(idx as usize) {
                e.when = at.0;
            }
            self.link(idx);
            return;
        }
        let key = self.entries.insert(Entry {
            token,
            when: at.0,
            prev: NIL,
            next: NIL,
            list: 0,
        });
        let Ok(idx) = u32::try_from(key) else {
            // More than 2^32 timers: memory is gone long before this point.
            self.entries.remove(key);
            return;
        };
        self.by_token.insert(token, idx);
        self.link(idx);
    }

    /// Stops the timer of `token`. Returns `false` when it was not set.
    pub(crate) fn cancel(&mut self, token: TimerToken) -> bool {
        let Some(idx) = self.by_token.remove(&token) else {
            return false;
        };
        self.unlink(idx);
        self.entries.try_remove(idx as usize);
        true
    }

    /// Gives the next timer that is due at `now` and removes it. Call it
    /// again until it gives `None`.
    pub(crate) fn pop_due(&mut self, now: Millis) -> Option<TimerToken> {
        let now = now.0.max(self.elapsed);
        loop {
            let head = self.lists.get(DUE).map_or(NIL, |l| l.head);
            if head != NIL {
                self.unlink(head);
                let entry = self.entries.try_remove(head as usize)?;
                self.by_token.remove(&entry.token);
                return Some(entry.token);
            }
            match self.next_expiration() {
                Some((list, deadline)) if deadline <= now => {
                    self.elapsed = deadline;
                    self.cascade(list);
                }
                _ => {
                    self.elapsed = now;
                    return None;
                }
            }
        }
    }

    /// The time of the next wheel work. It is not later than the next timer.
    /// It can be earlier: a timer on a high level first moves down.
    pub(crate) fn next_deadline(&self) -> Option<Millis> {
        if self.lists.get(DUE).is_some_and(|l| l.head != NIL) {
            return Some(Millis(self.elapsed));
        }
        self.next_expiration().map(|(_, deadline)| Millis(deadline))
    }

    /// Finds the first slot with timers after the wheel position: the list
    /// index and the start time of the slot.
    fn next_expiration(&self) -> Option<(usize, u64)> {
        for (level, (level_u32, &occupied)) in (0u32..).zip(self.occupied.iter()).enumerate() {
            if occupied == 0 {
                continue;
            }
            let shift = SLOT_BITS * level_u32;
            let slot_range = 1u64 << shift;
            let level_range = slot_range << SLOT_BITS;
            let now_slot = ((self.elapsed >> shift) & SLOT_MASK) as u32;
            let slot = (occupied.rotate_right(now_slot).trailing_zeros() + now_slot) & SLOT_MASK_U32;
            let level_start = self.elapsed & !(level_range - 1);
            let mut deadline = level_start + u64::from(slot) * slot_range;
            if deadline <= self.elapsed {
                // Only the top level wraps: it holds the timers past the range.
                deadline += level_range;
            }
            // A lower level always expires before a higher level, so the
            // first level with timers gives the answer.
            return Some((level * SLOTS + slot as usize, deadline));
        }
        None
    }

    /// Moves all timers of one slot: to the `DUE` list or to a lower level.
    fn cascade(&mut self, list: usize) {
        loop {
            let head = self.lists.get(list).map_or(NIL, |l| l.head);
            if head == NIL {
                break;
            }
            self.unlink(head);
            self.link(head);
        }
    }

    /// Puts an entry into the list for its time.
    fn link(&mut self, idx: u32) {
        let Some(when) = self.entries.get(idx as usize).map(|e| e.when) else {
            return;
        };
        let list = if when <= self.elapsed {
            DUE
        } else {
            let capped = when.min(self.elapsed.saturating_add(MAX_SPAN - 1));
            let masked = (self.elapsed ^ capped) | SLOT_MASK;
            let level_u32 = ((u64::BITS - 1 - masked.leading_zeros()) / SLOT_BITS).min(LEVELS_U32 - 1);
            let level = level_u32 as usize;
            let slot = ((capped >> (SLOT_BITS * level_u32)) & SLOT_MASK) as usize;
            if let Some(o) = self.occupied.get_mut(level) {
                *o |= 1 << slot;
            }
            level * SLOTS + slot
        };
        let Some(l) = self.lists.get_mut(list) else {
            return;
        };
        let tail = l.tail;
        l.tail = idx;
        if tail == NIL {
            l.head = idx;
        }
        if let Some(t) = self.entries.get_mut(tail as usize) {
            t.next = idx;
        }
        if let Some(e) = self.entries.get_mut(idx as usize) {
            e.prev = tail;
            e.next = NIL;
            // `list` is below `LISTS` (385).
            e.list = u16::try_from(list).unwrap_or(0);
        }
    }

    /// Takes an entry out of its list. The entry stays in the slab.
    fn unlink(&mut self, idx: u32) {
        let Some(e) = self.entries.get(idx as usize) else {
            return;
        };
        let (prev, next, list) = (e.prev, e.next, usize::from(e.list));
        if let Some(p) = self.entries.get_mut(prev as usize) {
            p.next = next;
        }
        if let Some(n) = self.entries.get_mut(next as usize) {
            n.prev = prev;
        }
        let Some(l) = self.lists.get_mut(list) else {
            return;
        };
        if l.head == idx {
            l.head = next;
        }
        if l.tail == idx {
            l.tail = prev;
        }
        if l.head == NIL
            && list < DUE
            && let Some(o) = self.occupied.get_mut(list / SLOTS)
        {
            *o &= !(1 << (list % SLOTS));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::Entropy;
    use contract::entropy::SeqEntropy;
    use std::collections::BTreeMap;

    fn drain(w: &mut TimerWheel, now: u64) -> Vec<u64> {
        let mut out = Vec::new();
        while let Some(t) = w.pop_due(Millis(now)) {
            out.push(t.0);
        }
        out
    }

    #[test]
    fn set_fires_at_its_time_and_not_before() {
        let mut w = TimerWheel::new();
        w.set(TimerToken(1), Millis(100));
        assert_eq!(w.next_deadline(), Some(Millis(64)));
        assert_eq!(drain(&mut w, 99), Vec::<u64>::new());
        assert_eq!(w.next_deadline(), Some(Millis(100)));
        assert_eq!(drain(&mut w, 100), vec![1]);
        assert_eq!(w.len(), 0);
        assert_eq!(w.next_deadline(), None);
    }

    #[test]
    fn set_same_token_moves_the_timer() {
        let mut w = TimerWheel::new();
        w.set(TimerToken(1), Millis(10));
        w.set(TimerToken(1), Millis(5_000));
        assert_eq!(w.len(), 1);
        assert_eq!(drain(&mut w, 4_999), Vec::<u64>::new());
        assert_eq!(drain(&mut w, 5_000), vec![1]);
        w.set(TimerToken(1), Millis(9_000));
        w.set(TimerToken(1), Millis(5_001));
        assert_eq!(drain(&mut w, 5_001), vec![1]);
        assert_eq!(drain(&mut w, 20_000), Vec::<u64>::new());
    }

    #[test]
    fn cancel_stops_the_timer() {
        let mut w = TimerWheel::new();
        w.set(TimerToken(1), Millis(10));
        w.set(TimerToken(2), Millis(10));
        assert!(w.cancel(TimerToken(1)));
        assert!(!w.cancel(TimerToken(1)));
        assert_eq!(drain(&mut w, 1_000), vec![2]);
        assert!(!w.cancel(TimerToken(2)));
    }

    #[test]
    fn past_and_now_timers_fire_at_once_in_set_order() {
        let mut w = TimerWheel::new();
        assert_eq!(drain(&mut w, 500), Vec::<u64>::new());
        w.set(TimerToken(3), Millis(500));
        w.set(TimerToken(1), Millis(0));
        w.set(TimerToken(2), Millis(499));
        assert_eq!(w.next_deadline(), Some(Millis(500)));
        assert_eq!(drain(&mut w, 500), vec![3, 1, 2]);
    }

    #[test]
    fn cancel_and_set_during_drain() {
        let mut w = TimerWheel::new();
        for t in 1..=3 {
            w.set(TimerToken(t), Millis(7));
        }
        assert_eq!(w.pop_due(Millis(7)), Some(TimerToken(1)));
        assert!(w.cancel(TimerToken(2)));
        w.set(TimerToken(1), Millis(7));
        assert_eq!(drain(&mut w, 7), vec![3, 1]);
    }

    #[test]
    fn far_timer_passes_the_range() {
        let mut w = TimerWheel::new();
        let far = MAX_SPAN * 3 + 12_345;
        w.set(TimerToken(9), Millis(far));
        // A "never" timer stays on the top level and does no harm.
        w.set(TimerToken(8), Millis(u64::MAX));
        assert_eq!(drain(&mut w, far - 1), Vec::<u64>::new());
        assert_eq!(drain(&mut w, far), vec![9]);
        assert_eq!(drain(&mut w, far * 2), Vec::<u64>::new());
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn next_deadline_is_never_late() {
        let mut w = TimerWheel::new();
        w.set(TimerToken(1), Millis(70_000));
        let mut now = 0;
        // Follow only the deadlines of the wheel: the timer must fire on time.
        while let Some(d) = w.next_deadline() {
            assert!(d.0 > now && d.0 <= 70_000, "deadline {d:?} at {now}");
            now = d.0;
            if w.pop_due(Millis(now)).is_some() {
                break;
            }
        }
        assert_eq!(now, 70_000);
        assert_eq!(w.len(), 0);
    }

    /// Compares the wheel with a simple model on random operations.
    #[test]
    fn random_operations_match_model() {
        let mut rng = SeqEntropy(42);
        let mut w = TimerWheel::new();
        let mut model: BTreeMap<u64, u64> = BTreeMap::new(); // token -> when
        let mut now = 0u64;
        for step in 0..20_000u32 {
            let r = rng.next_u64();
            let token = (r >> 8) % 200;
            match r % 4 {
                0 | 1 => {
                    let span = [50, 5_000, 300_000, 20_000_000][((r >> 20) % 4) as usize];
                    let when = now + (r >> 24) % span;
                    w.set(TimerToken(token), Millis(when));
                    model.insert(token, when);
                }
                2 => {
                    assert_eq!(
                        w.cancel(TimerToken(token)),
                        model.remove(&token).is_some(),
                        "step {step}"
                    );
                }
                _ => {
                    now += (r >> 20) % [3, 100, 70_000][((r >> 40) % 3) as usize];
                    let mut got = drain(&mut w, now);
                    let mut want: Vec<u64> = model.iter().filter(|e| *e.1 <= now).map(|e| *e.0).collect();
                    model.retain(|_, when| *when > now);
                    got.sort_unstable();
                    want.sort_unstable();
                    assert_eq!(got, want, "step {step} now {now}");
                }
            }
            assert_eq!(w.len(), model.len());
            if let Some(d) = w.next_deadline() {
                let first = model.values().min().copied().unwrap();
                assert!(d.0 <= first.max(now), "deadline {d:?} is after timer {first}");
            }
        }
    }

    #[test]
    fn fire_order_follows_time() {
        let mut w = TimerWheel::new();
        let times = [900u64, 3, 70, 64, 4_096, 65, 300_000, 63];
        for (i, &t) in times.iter().enumerate() {
            w.set(TimerToken(i as u64), Millis(t));
        }
        let mut fired = Vec::new();
        let mut now = 0;
        while let Some(d) = w.next_deadline() {
            now = now.max(d.0);
            while let Some(t) = w.pop_due(Millis(now)) {
                fired.push(times[usize::try_from(t.0).unwrap()]);
            }
        }
        let mut sorted = times.to_vec();
        sorted.sort_unstable();
        assert_eq!(fired, sorted);
    }
}
