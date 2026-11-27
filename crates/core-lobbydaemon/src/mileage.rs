//! `Mileage.cpp`: the session, the slot and the interim deposit timer of the mileage system.
//!
//! LIFT: the lift has only these parts. `Mileage::Start`, `MileageManager::Initialize`, `MileageManager::CreateSlot`
//! (0x5fc30), `MileageSession::ReserveInterimDeposit` (0x60800), `MileageInterimDepositTimer::Register` (0x60be0)
//! and `MileageInterimDepositTimer::Node::Expire` (0x60f20) are `LIFT_STUB`. ❓ Only IDA can give those bodies.
//! The callers will use this module when the mileage system is ported.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

/// PDB: no name. The counter of the mileage session ids (LobbyDaemon .data 0x209b40). The constructor
/// `MileageSession::MileageSession` (0x606b0) owns it.
pub static MILEAGE_SESSION_ID: AtomicU64 = AtomicU64::new(0);

/// LIFT: the id step of `MileageSession::MileageSession` (LobbyDaemon 0x606b0), with the counter as a parameter
/// for the tests. `_InterlockedIncrement64` gives the new value. The id 0 is not used: the step takes the next
/// value and logs the overflow.
pub fn next_mileage_session_id(counter: &AtomicU64) -> u64 {
    let id = counter.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    if id != 0 {
        return id;
    }
    let id = counter.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    tracing::error!("[mileage], session id overflow");
    id
}

/// PDB: `MileageSession`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MileageSession {
    /// PDB: `MileageSession::_id`.
    pub id: u64,
    /// PDB: `MileageSession::_owner`.
    ///
    /// LIFT: the `Mileage::_slotId` of the owner, not a pointer. The `Mileage` class is not ported.
    pub owner: i32,
    /// PDB: `MileageSession::_startTime`, in Unix seconds.
    pub start_time: i64,
    /// PDB: `MileageSession::_timerNode`. `None` is the C++ null pointer.
    ///
    /// LIFT: the session id of the node in [`MileageInterimDepositTimer`], not a pointer.
    pub timer_node: Option<u64>,
}

impl MileageSession {
    /// PDB: `MileageSession::MileageSession` (LobbyDaemon 0x606b0). Takes the next id of
    /// [`MILEAGE_SESSION_ID`].
    #[must_use]
    pub fn new(owner: i32, start_time: i64) -> Self {
        Self::with_counter(&MILEAGE_SESSION_ID, owner, start_time)
    }

    /// LIFT: [`MileageSession::new`] with the counter as a parameter, for the tests.
    #[must_use]
    pub fn with_counter(counter: &AtomicU64, owner: i32, start_time: i64) -> Self {
        Self {
            id: next_mileage_session_id(counter),
            owner,
            start_time,
            timer_node: None,
        }
    }
}

/// PDB: `MileageLimit`. The data members only.
///
/// LIFT: `MileageLimit::Fillin` (0x5f2c0) and the `getBoundary` of the subclasses are not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MileageLimit {
    /// PDB: `MileageLimit::_limit`.
    pub limit: i64,
    /// PDB: `MileageLimit::_amount`.
    pub amount: i64,
    /// PDB: `MileageLimit::_boundary`.
    pub boundary: i64,
}

/// PDB: `MileageSlot`. One limit and one session for each mileage of the manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MileageSlot {
    /// PDB: `MileageSlot::_limits`. `None` is a null entry.
    pub limits: Vec<Option<MileageLimit>>,
    /// PDB: `MileageSlot::_sessions`. `None` is a null entry.
    pub sessions: Vec<Option<MileageSession>>,
    /// PDB: `MileageSlot::_size`.
    pub size: i32,
}

impl MileageSlot {
    /// PDB: `MileageSlot::MileageSlot` (LobbyDaemon 0x608d0). Two arrays of `size` null entries.
    ///
    /// PARITY: for a negative `size` the C++ asks `AllocZero` for a very large block. The arrays are then null,
    /// but `_size` keeps the value. Here the arrays are empty and `size` keeps the value.
    #[must_use]
    pub fn new(size: i32) -> Self {
        let len = usize::try_from(size).unwrap_or(0);
        Self {
            limits: vec![None; len],
            sessions: vec![None; len],
            size,
        }
    }
}

/// PDB: `MileageInterimDepositTimer::Node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MileageInterimDepositNode {
    /// PDB: `Node::_clikey`.
    pub clikey: u64,
    /// PDB: `Node::_sessionId`.
    pub session_id: u64,
    /// PDB: `Node::_expire`, in the elapsed time of the tick.
    pub expire: i64,
}

impl MileageInterimDepositNode {
    /// PDB: `MileageInterimDepositTimer::Node::IsExpired`. Inline (no RVA); `MileageInterimDepositTimer::Tick`
    /// (LobbyDaemon 0x60d00) holds the body. The test is `(i64)((u64)elapsed - expire) >= 0`, thus a wrap of the
    /// time is safe.
    #[must_use]
    pub const fn is_expired(&self, elapsed: i64) -> bool {
        elapsed
            .cast_unsigned()
            .wrapping_sub(self.expire.cast_unsigned())
            .cast_signed()
            >= 0
    }
}

/// PDB: `MileageInterimDepositTimer`. A `LobbyTick::Listener` with the nodes in expire order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MileageInterimDepositTimer {
    /// PDB: `LobbyTick::Listener::_listen`.
    pub listen: bool,
    /// PDB: `MileageInterimDepositTimer::_period`.
    pub period: i64,
    /// PDB: `MileageInterimDepositTimer::_sessions`.
    pub sessions: VecDeque<MileageInterimDepositNode>,
}

impl MileageInterimDepositTimer {
    /// PDB: `MileageInterimDepositTimer::MileageInterimDepositTimer` (LobbyDaemon 0x60a80). The listener is off
    /// and the list is empty.
    #[must_use]
    pub const fn new(period: i64) -> Self {
        Self {
            listen: false,
            period,
            sessions: VecDeque::new(),
        }
    }

    /// PDB: `MileageInterimDepositTimer::Tick` (LobbyDaemon 0x60d00).
    ///
    /// Takes the nodes from the front of the list while they are expired. The first node that is not expired
    /// stops the walk. Then `expire` gets each node with `now` (the C++ `_time64(nullptr)`). `expire` is
    /// `Node::Expire` (`LIFT_STUB` 0x60f20). The result is always true.
    pub fn tick(
        &mut self,
        elapsed: i64,
        now: i64,
        mut expire: impl FnMut(&MileageInterimDepositNode, i64),
    ) -> bool {
        let mut expired = Vec::new();
        while let Some(node) = self.sessions.front() {
            if !node.is_expired(elapsed) {
                break;
            }
            expired.extend(self.sessions.pop_front());
        }
        for node in &expired {
            expire(node, now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_ids_count_up_and_skip_zero() {
        let counter = AtomicU64::new(0);
        assert_eq!(next_mileage_session_id(&counter), 1);
        assert_eq!(next_mileage_session_id(&counter), 2);
        let counter = AtomicU64::new(u64::MAX);
        assert_eq!(next_mileage_session_id(&counter), 1);
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn session_new_sets_members() {
        let counter = AtomicU64::new(41);
        let s = MileageSession::with_counter(&counter, 3, 1_700_000_000);
        assert_eq!(
            s,
            MileageSession {
                id: 42,
                owner: 3,
                start_time: 1_700_000_000,
                timer_node: None,
            }
        );
        let a = MileageSession::new(1, 0);
        let b = MileageSession::new(1, 0);
        assert_ne!(a.id, 0);
        assert_ne!(a.id, b.id);
    }

    #[test]
    fn slot_new_sizes() {
        let s = MileageSlot::new(3);
        assert_eq!(s.size, 3);
        assert_eq!(s.limits, [None; 3]);
        assert_eq!(s.sessions, [None, None, None]);
        let s = MileageSlot::new(0);
        assert!(s.limits.is_empty() && s.sessions.is_empty());
        let s = MileageSlot::new(-2);
        assert_eq!(s.size, -2);
        assert!(s.limits.is_empty() && s.sessions.is_empty());
    }

    fn node(session_id: u64, expire: i64) -> MileageInterimDepositNode {
        MileageInterimDepositNode {
            clikey: 0x100 + session_id,
            session_id,
            expire,
        }
    }

    #[test]
    fn timer_new_is_empty() {
        let t = MileageInterimDepositTimer::new(60_000);
        assert_eq!(t.period, 60_000);
        assert!(!t.listen);
        assert!(t.sessions.is_empty());
    }

    #[test]
    fn timer_tick_empty_list() {
        let mut t = MileageInterimDepositTimer::new(1);
        let mut calls = 0;
        assert!(t.tick(10, 99, |_, _| calls += 1));
        assert_eq!(calls, 0);
    }

    #[test]
    fn timer_tick_stops_at_first_live_node() {
        let mut t = MileageInterimDepositTimer::new(1);
        t.sessions
            .extend([node(1, 5), node(2, 10), node(3, 20), node(4, 7)]);
        let mut got = Vec::new();
        assert!(t.tick(10, 1234, |n, now| got.push((n.session_id, now))));
        // Node 4 is expired too, but node 3 stops the walk.
        assert_eq!(got, [(1, 1234), (2, 1234)]);
        assert_eq!(
            t.sessions.iter().map(|n| n.session_id).collect::<Vec<_>>(),
            [3, 4]
        );
    }

    #[test]
    fn node_is_expired_wraps() {
        assert!(node(1, 10).is_expired(10));
        assert!(!node(1, 10).is_expired(9));
        // The difference wraps: an expire just below i64::MAX and an elapsed time past the wrap.
        assert!(node(1, i64::MAX - 1).is_expired(i64::MIN + 1));
    }
}
