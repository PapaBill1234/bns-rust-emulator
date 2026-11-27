//! The wait queues of a world cluster. C++ files: `WaitQueue.cpp` and `BoundedList.cpp`.
//!
//! A full world cluster puts each player that wants to enter in a wait queue. Each cluster has one
//! [`WaitQueueList`] with three [`WaitQueue`]s (VIP, normal, bot). Each queue is a [`BoundedList`] of cli-keys.
//!
//! LIFT: the C++ locks (`SpinLock`, `CriticalSection`) are not ported. One shard owns each value.

use contract::Millis;

/// PDB: `WaitQueue::Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaitQueueType(pub i32);

impl WaitQueueType {
    /// PDB: `WAIT_QUEUE_TYPE_NONE`.
    pub const WAIT_QUEUE_TYPE_NONE: Self = Self(-1);
    /// PDB: `WAIT_QUEUE_TYPE_VIP`.
    pub const WAIT_QUEUE_TYPE_VIP: Self = Self(0);
    /// PDB: `WAIT_QUEUE_TYPE_NORMAL`.
    pub const WAIT_QUEUE_TYPE_NORMAL: Self = Self(1);
    /// PDB: `WAIT_QUEUE_TYPE_BOT`.
    pub const WAIT_QUEUE_TYPE_BOT: Self = Self(2);
    /// PDB: `MAX_WAIT_QUEUE_TYPE`.
    pub const MAX_WAIT_QUEUE_TYPE: Self = Self(3);
}

/// PDB: `WaitQueue::INVALID_POS`.
pub const INVALID_POS: i16 = -1;

/// PDB: `BoundedList::_NIL`.
const NIL: i16 = -1;

/// PDB: `BoundedList::Node`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Node {
    /// PDB: `data`. The C++ keeps the cli-key in a `void*`.
    data: u64,
    /// PDB: `prev`.
    prev: i16,
    /// PDB: `next`.
    next: i16,
    /// PDB: `pool`. True = the node is free.
    pool: bool,
}

/// PDB: `BoundedList`. A list of a fixed capacity. The nodes are in one array, linked by index. The free nodes are
/// in a pool list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundedList {
    /// PDB: `_capacity`.
    capacity: i32,
    /// PDB: `_size`.
    size: i32,
    /// PDB: `_head`.
    head: i16,
    /// PDB: `_tail`.
    tail: i16,
    /// PDB: `_pool`.
    pool: i16,
    /// PDB: `_list`. Empty = null.
    list: Vec<Node>,
}

impl Default for BoundedList {
    fn default() -> Self {
        Self::new()
    }
}

impl BoundedList {
    /// PDB: `BoundedList::BoundedList` (inline in `WaitQueue::WaitQueue`, 0xdc540).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            capacity: 0,
            size: 0,
            head: NIL,
            tail: NIL,
            pool: NIL,
            list: Vec::new(),
        }
    }

    fn node(&self, at: i16) -> Option<&Node> {
        usize::try_from(at).ok().and_then(|i| self.list.get(i))
    }

    fn node_mut(&mut self, at: i16) -> Option<&mut Node> {
        usize::try_from(at).ok().and_then(|i| self.list.get_mut(i))
    }

    /// PDB: `BoundedList::push_pool` (inline, no body). Gives the node back to the pool.
    fn push_pool(&mut self, at: i16) {
        let pool = self.pool;
        if let Some(n) = self.node_mut(at) {
            n.data = 0;
            n.prev = NIL;
            n.next = pool;
            n.pool = true;
        }
        self.size -= 1;
        self.pool = at;
    }

    /// PDB: `BoundedList::pop_pool` (inline, no body). Takes a node from the pool.
    fn pop_pool(&mut self) -> i16 {
        let at = self.pool;
        if at == NIL {
            return NIL;
        }
        let Some(n) = self.node_mut(at) else {
            return NIL;
        };
        let next = n.next;
        n.next = NIL;
        self.pool = next;
        at
    }

    /// PDB: `BoundedList::Init` (LobbyDaemon 0x18540). Makes `capacity` free nodes.
    ///
    /// BUG: 0x18540: the loop index is a `short`. A capacity above 32767 does not end the loop, and the C++ writes
    /// out of the array. The Rust gives false for such a capacity. Client sees: the cluster setup fails.
    pub fn init(&mut self, capacity: i32) -> bool {
        self.list = Vec::new();
        self.capacity = capacity;
        self.size = 0;
        self.head = NIL;
        self.tail = NIL;
        self.pool = NIL;
        if capacity > 0 {
            if capacity > i32::from(i16::MAX) {
                return false;
            }
            let count = usize::try_from(capacity).unwrap_or(0);
            self.list = (1..=count)
                .map(|next| Node {
                    data: 0,
                    prev: NIL,
                    next: i16::try_from(next).unwrap_or(NIL),
                    pool: true,
                })
                .collect();
            if let Some(last) = self.list.last_mut() {
                last.next = NIL;
            }
            self.pool = 0;
        }
        true
    }

    /// PDB: `BoundedList::Pushback` (LobbyDaemon 0x18650). Returns the node, or `_NIL` when the list is full.
    pub fn pushback(&mut self, data: u64) -> i16 {
        let at = self.pop_pool();
        if at == NIL {
            return NIL;
        }
        let (head, tail) = (self.head, self.tail);
        if let Some(n) = self.node_mut(at) {
            n.pool = false;
            n.data = data;
            if head != NIL {
                n.prev = tail;
            }
        }
        if head == NIL {
            self.head = at;
        } else if let Some(t) = self.node_mut(tail) {
            t.next = at;
        }
        self.size += 1;
        self.tail = at;
        at
    }

    /// PDB: `BoundedList::Popfront` (LobbyDaemon 0x186f0). Returns the data of the head, or 0 (null) when empty.
    pub fn popfront(&mut self) -> u64 {
        let at = self.head;
        let Some(&node) = self.node(at) else {
            return 0;
        };
        if at == self.tail {
            self.tail = NIL;
            self.head = NIL;
        } else {
            if let Some(n) = self.node_mut(node.next) {
                n.prev = NIL;
            }
            self.head = node.next;
        }
        self.push_pool(at);
        node.data
    }

    /// PDB: `BoundedList::Remove` (LobbyDaemon 0x18790). Fails on a node out of range or a free node.
    pub fn remove(&mut self, at: i16) -> bool {
        let Some(&node) = self.node(at) else {
            return false;
        };
        if at < 0 || i32::from(at) >= self.capacity || node.pool {
            return false;
        }
        if let Some(p) = self.node_mut(node.prev) {
            p.next = node.next;
        }
        if let Some(n) = self.node_mut(node.next) {
            n.prev = node.prev;
        }
        if self.head == at {
            self.head = node.next;
        }
        if self.tail == at {
            self.tail = node.prev;
        }
        self.push_pool(at);
        true
    }

    /// LIFT: `BoundedList::Head` (inline in `WaitQueue::QueryTurn`, 0xdc870).
    #[must_use]
    pub const fn head(&self) -> i16 {
        self.head
    }

    /// LIFT: `BoundedList::Next` (inline in `WaitQueue::QueryTurn`, 0xdc870).
    #[must_use]
    pub fn next(&self, at: i16) -> i16 {
        if at >= 0 && i32::from(at) < self.capacity {
            return self.node(at).map_or(NIL, |n| n.next);
        }
        NIL
    }

    /// LIFT: `BoundedList::GetNode` (inline in `WaitQueue::Remove`, 0xdc720). The data of a used node.
    #[must_use]
    pub fn get_node(&self, at: i16) -> Option<u64> {
        if at < 0 || i32::from(at) >= self.capacity {
            return None;
        }
        self.node(at).filter(|n| !n.pool).map(|n| n.data)
    }

    /// LIFT: `BoundedList::Empty` (inline).
    #[must_use]
    pub const fn empty(&self) -> bool {
        self.size == 0
    }

    /// LIFT: `BoundedList::Size` (inline).
    #[must_use]
    pub const fn size(&self) -> i32 {
        self.size
    }

    /// LIFT: `BoundedList::Capacity` (inline).
    #[must_use]
    pub const fn capacity(&self) -> i32 {
        self.capacity
    }
}

/// The average wait time in milliseconds. PDB: `WaitQueue::_waitAvg` (`double`).
///
/// LIFT: no PDB name. Two values are equal when their bits are equal, so that the queue types can derive `Eq`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WaitAvg(pub f64);

impl PartialEq for WaitAvg {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for WaitAvg {}

/// PDB: `WaitQueue`. One queue of cli-keys.
///
/// LIFT: the C++ time is `GetTickCount64() - Daemon::StartSystemTick64` (milliseconds since the daemon start). The
/// Rust uses the `now` of the event (`Cx::now`). ❓ The origin of the host clock is not the daemon start; only
/// differences of the value are used.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitQueue {
    /// PDB: `_waits`.
    waits: BoundedList,
    /// PDB: `_waitOrg`.
    wait_org: i64,
    /// PDB: `_waitAcm`.
    wait_acm: u64,
    /// PDB: `_waitAvg`.
    pub wait_avg: WaitAvg,
}

impl WaitQueue {
    /// PDB: `WaitQueue::WaitQueue` (LobbyDaemon 0xdc540).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            waits: BoundedList::new(),
            wait_org: 0,
            wait_acm: 0,
            wait_avg: WaitAvg(0.0),
        }
    }

    /// PDB: `WaitQueue::startWaitAvg` (inline, no body; in `WaitQueue::Add`, 0xdc5e0).
    const fn start_wait_avg(&mut self, now: Millis) {
        self.wait_org = now.as_i64();
    }

    /// PDB: `WaitQueue::resetWaitAvg` (inline, no body).
    const fn reset_wait_avg(&mut self) {
        self.wait_org = 0;
        self.wait_acm = 0;
        self.wait_avg = WaitAvg(0.0);
    }

    /// PDB: `WaitQueue::updateWaitAvg` (inline, no body; two copies in `WaitQueueList::Pop`, 0xdca20).
    ///
    /// ❓ The name of the bool argument is not from the PDB (see the C++ lift).
    fn update_wait_avg(&mut self, now: Millis, pop: bool) {
        self.wait_acm = self.wait_acm.wrapping_add(1);
        if self.wait_acm == 0 {
            self.wait_acm = 1;
        }
        let now = now.as_i64();
        let count = if pop { self.wait_acm - 1 } else { self.wait_acm };
        self.wait_avg = WaitAvg(
            ((count as f64) * self.wait_avg.0 + now.wrapping_sub(self.wait_org) as f64)
                / self.wait_acm as f64,
        );
        self.wait_org = now;
    }

    /// PDB: `WaitQueue::Init` (inline in `WaitQueueList::Init`, 0xdc940).
    pub fn init(&mut self, capacity: i32) -> bool {
        if !self.waits.init(capacity) {
            tracing::error!(capacity, "[wait-queue], init fail; init list fail");
            return false;
        }
        self.reset_wait_avg();
        tracing::debug!(capacity, "[wait-queue], init ok");
        true
    }

    /// PDB: `WaitQueue::Add` (LobbyDaemon 0xdc5e0). Returns the wait position and the turn.
    pub fn add(&mut self, now: Millis, clikey: u64) -> Option<(i16, i32)> {
        if clikey == 0 {
            tracing::error!("[wait-queue], add wait queue fail; invalid cli-key");
            return None;
        }
        let first = self.waits.empty();
        let pos = self.waits.pushback(clikey);
        if pos == INVALID_POS {
            tracing::error!(cli_key = clikey, "[wait-queue], add wait queue fail; push fail");
            return None;
        }
        let turn = self.waits.size();
        if first {
            self.start_wait_avg(now);
        }
        tracing::debug!(cli_key = clikey, pos, turn, "[wait-queue], add wait queue ok");
        Some((pos, turn))
    }

    /// PDB: `WaitQueue::Remove` (LobbyDaemon 0xdc720). Removes the cli-key at the wait position.
    pub fn remove(&mut self, waitpos: i16, clikey: u64) -> bool {
        if clikey == 0 {
            tracing::error!(
                wait_position = waitpos,
                "[wait-queue], remove wait queue fail; invalid cli-key"
            );
            return false;
        }
        let node = self.waits.get_node(waitpos);
        let mut result = false;
        if node == Some(clikey) {
            result = self.waits.remove(waitpos);
            if result && self.waits.empty() {
                self.reset_wait_avg();
            }
        }
        if result {
            tracing::debug!(
                cli_key = clikey,
                wait_position = waitpos,
                "[wait-queue], remove wait queue ok"
            );
        } else if node.is_some() {
            tracing::error!(
                cli_key = clikey,
                wait_position = waitpos,
                "[wait-queue], remove wait queue fail; mismatch"
            );
        } else {
            tracing::error!(
                cli_key = clikey,
                wait_position = waitpos,
                "[wait-queue], remove wait queue fail; not found"
            );
        }
        result
    }

    /// PDB: `WaitQueue::Pop` (inline in `WaitQueueList::Pop`, 0xdca20). Returns the first cli-key, or 0.
    pub fn pop(&mut self, now: Millis) -> u64 {
        let clikey = self.waits.popfront();
        if clikey != 0 {
            if self.waits.size() != 0 {
                self.update_wait_avg(now, true);
            } else {
                self.reset_wait_avg();
            }
        }
        clikey
    }

    /// PDB: `WaitQueue::QueryTurn` (LobbyDaemon 0xdc870). The turn (1 = first) of a wait position.
    #[must_use]
    pub fn query_turn(&self, waitpos: i16) -> Option<i32> {
        let mut count = 0;
        let mut pos = self.waits.head();
        while pos != NIL {
            count += 1;
            if pos == waitpos {
                return Some(count);
            }
            pos = self.waits.next(pos);
        }
        None
    }

    /// LIFT: `WaitQueue::Size` (inline).
    #[must_use]
    pub const fn size(&self) -> i32 {
        self.waits.size()
    }
}

/// PDB: `WaitQueueList`. The three wait queues of a cluster.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitQueueList {
    /// PDB: `_waitQueue`.
    pub wait_queue: [WaitQueue; 3],
    /// PDB: `_maxWaitingPlayer`.
    pub max_waiting_player: i32,
    /// PDB: `_currentWaitingPlayer`.
    pub current_waiting_player: i32,
}

impl WaitQueueList {
    /// LIFT: `WaitQueueList::WaitQueueList` has no body in the binary. The implicit constructor is used.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            wait_queue: [WaitQueue::new(), WaitQueue::new(), WaitQueue::new()],
            max_waiting_player: 0,
            current_waiting_player: 0,
        }
    }

    /// PDB: `WaitQueueList::Init` (LobbyDaemon 0xdc940). Each queue gets the full capacity.
    pub fn init(&mut self, capacity: i32) -> bool {
        for (queue_type, queue) in self.wait_queue.iter_mut().enumerate() {
            if !queue.init(capacity) {
                tracing::error!(
                    capacity,
                    queue_type,
                    "[wait-queue-list], init fail; init list fail"
                );
                return false;
            }
        }
        self.max_waiting_player = capacity;
        self.current_waiting_player = 0;
        true
    }

    /// PDB: `WaitQueueList::Remove` (inline in `GameWorldCluster::giveupWait`, 0x4e310).
    ///
    /// BUG: 0x4e310: the C++ indexes `_waitQueue` with the type and does not check the range. The Rust gives false
    /// for a type out of the range, as the C++ lift. Client sees: same for the valid types.
    pub fn remove(&mut self, queue_type: WaitQueueType, waitpos: i16, clikey: u64) -> bool {
        let Ok(index) = usize::try_from(queue_type.0) else {
            return false;
        };
        let Some(queue) = self.wait_queue.get_mut(index) else {
            return false;
        };
        if !queue.remove(waitpos, clikey) {
            return false;
        }
        self.current_waiting_player -= 1;
        true
    }

    /// PDB: `WaitQueueList::Pop` (LobbyDaemon 0xdca20). Pops the first cli-key of the first queue that is not
    /// empty (VIP first). Returns 0 when all queues are empty.
    pub fn pop(&mut self, now: Millis) -> u64 {
        let mut found = None;
        for (index, queue) in self.wait_queue.iter_mut().enumerate() {
            let clikey = queue.pop(now);
            if clikey != 0 {
                self.current_waiting_player -= 1;
                found = Some((index, clikey));
                break;
            }
        }
        let Some((first, clikey)) = found else {
            return 0;
        };
        for queue in self.wait_queue.iter_mut().skip(first) {
            if queue.size() > 0 {
                queue.update_wait_avg(now, false);
            }
        }
        clikey
    }

    /// LIFT: `WaitQueueList::GetAllWaitingPlayer` (inline in `GameWorldCluster::UpdateCounters`, 0x4dc70).
    #[must_use]
    pub const fn get_all_waiting_player(&self) -> i32 {
        self.current_waiting_player
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_list_push_pop_remove() {
        let mut l = BoundedList::new();
        assert!(l.init(3));
        assert_eq!(l.capacity(), 3);
        assert_eq!(l.pushback(10), 0);
        assert_eq!(l.pushback(11), 1);
        assert_eq!(l.pushback(12), 2);
        assert_eq!(l.pushback(13), NIL);
        assert_eq!(l.size(), 3);
        assert!(l.remove(1));
        assert!(!l.remove(1));
        assert!(!l.remove(3));
        assert!(!l.remove(-1));
        assert_eq!(l.next(0), 2);
        // The freed node is the next one in use.
        assert_eq!(l.pushback(14), 1);
        assert_eq!(l.popfront(), 10);
        assert_eq!(l.popfront(), 12);
        assert_eq!(l.popfront(), 14);
        assert_eq!(l.popfront(), 0);
        assert!(l.empty());
        assert_eq!(l.head(), NIL);
    }

    #[test]
    fn bounded_list_init_limits() {
        let mut l = BoundedList::new();
        assert!(l.init(0));
        assert_eq!(l.pushback(1), NIL);
        assert!(l.init(-5));
        assert_eq!(l.pushback(1), NIL);
        assert!(!l.init(40_000));
        assert!(l.init(32_767));
    }

    #[test]
    fn wait_queue_add_remove_turn() {
        let mut q = WaitQueue::new();
        assert!(q.init(4));
        assert_eq!(q.add(Millis(100), 0), None);
        assert_eq!(q.add(Millis(100), 0xA), Some((0, 1)));
        assert_eq!(q.add(Millis(110), 0xB), Some((1, 2)));
        assert_eq!(q.add(Millis(120), 0xC), Some((2, 3)));
        assert_eq!(q.query_turn(2), Some(3));
        assert_eq!(q.query_turn(3), None);
        // Mismatch, not found and the null cli-key fail.
        assert!(!q.remove(1, 0xC));
        assert!(!q.remove(3, 0xC));
        assert!(!q.remove(1, 0));
        assert!(q.remove(1, 0xB));
        assert_eq!(q.query_turn(2), Some(2));
        assert_eq!(q.size(), 2);
    }

    #[test]
    fn wait_queue_average() {
        let mut q = WaitQueue::new();
        assert!(q.init(4));
        let _ = q.add(Millis(1000), 0xA);
        let _ = q.add(Millis(1100), 0xB);
        // Pop with one left: avg = (0 * 0 + (1500 - 1000)) / 1.
        assert_eq!(q.pop(Millis(1500)), 0xA);
        assert_eq!(q.wait_avg, WaitAvg(500.0));
        // Pop of the last one resets the average.
        assert_eq!(q.pop(Millis(1700)), 0xB);
        assert_eq!(q.wait_avg, WaitAvg(0.0));
        assert_eq!(q.pop(Millis(1800)), 0);
    }

    #[test]
    fn wait_queue_list_init_remove_pop() {
        let mut l = WaitQueueList::new();
        assert!(l.init(2));
        assert_eq!(l.max_waiting_player, 2);
        let pos = l.wait_queue[1].add(Millis(10), 0xA).map(|(p, _)| p);
        let _ = l.wait_queue[2].add(Millis(10), 0xB);
        l.current_waiting_player = 2;
        assert!(!l.remove(WaitQueueType::MAX_WAIT_QUEUE_TYPE, 0, 0xA));
        assert!(!l.remove(WaitQueueType::WAIT_QUEUE_TYPE_NONE, 0, 0xA));
        assert!(l.remove(
            WaitQueueType::WAIT_QUEUE_TYPE_NORMAL,
            pos.unwrap_or(INVALID_POS),
            0xA
        ));
        assert_eq!(l.get_all_waiting_player(), 1);
        assert_eq!(l.pop(Millis(20)), 0xB);
        assert_eq!(l.get_all_waiting_player(), 0);
        assert_eq!(l.pop(Millis(30)), 0);
    }

    #[test]
    fn wait_queue_list_init_fail() {
        let mut l = WaitQueueList::new();
        assert!(!l.init(40_000));
    }
}
