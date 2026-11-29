//! `ContentQuota.cpp` (lift file `contentquota.cpp`): the content quota manager and its priority queue.

use std::collections::BinaryHeap;

/// PDB: `ContentQuotaPriorityQueue`. `Q` is the quota entry (the C++ `ContentQuota *`).
// ❓ The order of the C++ queue is `ContentQuotaPriorityQueue::MinPQ`. Its body is not lifted. The `Ord` of `Q`
// must give that order (the greatest entry is the top).
#[derive(Clone, Debug)]
pub struct ContentQuotaPriorityQueue<Q: Ord> {
    /// PDB: `ContentQuotaPriorityQueue::_quotaPQ` (+0).
    pub quota_pq: BinaryHeap<Q>,
}

impl<Q: Ord> Default for ContentQuotaPriorityQueue<Q> {
    fn default() -> Self {
        Self {
            quota_pq: BinaryHeap::new(),
        }
    }
}

impl<Q: Ord> ContentQuotaPriorityQueue<Q> {
    /// PDB: `ContentQuotaPriorityQueue::Top` (GameDaemon 0x3fb920). `None` (the C++ null) when the queue is empty.
    pub fn top(&self) -> Option<&Q> {
        self.quota_pq.peek()
    }
}

/// PDB: `ContentQuotaManager`. `Q` is the quota entry and `O` is the owner handle.
#[derive(Clone, Debug)]
pub struct ContentQuotaManager<Q: Ord, O> {
    /// PDB: `ContentQuotaManager::_contentQuotaList`.
    pub content_quota_list: Vec<Q>,
    /// PDB: `ContentQuotaManager::_contentQuotaPQ`.
    pub content_quota_pq: ContentQuotaPriorityQueue<Q>,
    /// PDB: `ContentQuotaManager::_owner`. `None` is the null pointer.
    pub owner: Option<O>,
}

impl<Q: Ord, O> ContentQuotaManager<Q, O> {
    /// PDB: `ContentQuotaManager::ContentQuotaManager` (GameDaemon 0x86390). An empty list, an empty queue and
    /// no owner.
    pub fn new() -> Self {
        Self {
            content_quota_list: Vec::new(),
            content_quota_pq: ContentQuotaPriorityQueue::default(),
            owner: None,
        }
    }
}

impl<Q: Ord, O> Default for ContentQuotaManager<Q, O> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_empty() {
        let m: ContentQuotaManager<i32, u64> = ContentQuotaManager::new();
        assert!(m.content_quota_list.is_empty());
        assert!(m.content_quota_pq.quota_pq.is_empty());
        assert!(m.owner.is_none());
    }

    #[test]
    fn top_branches() {
        let mut q = ContentQuotaPriorityQueue::default();
        assert_eq!(q.top(), None, "empty");
        q.quota_pq.push(3);
        q.quota_pq.push(7);
        assert_eq!(q.top(), Some(&7));
    }
}
