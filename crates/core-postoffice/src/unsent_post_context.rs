//! The posts that wait for their world. C++ source: `UnsentPostContext.cpp`.
//!
//! | C++ | Port |
//! | --- | --- |
//! | `_containerList[bucket][index]` (33 buckets of 1000) | one `BTreeMap` by wid |
//! | `UnsentPostContextList` (a linked list with a header node) | one `VecDeque` |

use std::collections::{BTreeMap, VecDeque};

use tracing::{debug, error};

use crate::cached_watchdog::{ARRAY_SIZE, WID_BUCKETS};

/// PDB: `UnsentPostContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnsentPostContext {
    /// PDB: `_postId`.
    pub(crate) post_id: i64,
    /// PDB: `_hasPostContext`. False: load the post from the database first.
    pub(crate) has_post_context: bool,
}

/// PDB: `UnsentPostContextList`. The list of one world.
#[derive(Debug, Default)]
pub(crate) struct UnsentPostContextList {
    contexts: VecDeque<UnsentPostContext>,
}

impl UnsentPostContextList {
    /// PDB: `UnsentPostContextList::pushUnsentPostContext` (PostOfficeDaemon 0xc3b0). Adds at the end.
    fn push_unsent_post_context(&mut self, wid: u16, post_id: i64, has_post_context: bool) -> bool {
        if post_id == 0 {
            error!("== CRASH == [unsent-post], invalid parameter, wid:{wid}, postId:0x{post_id:X}");
            return false;
        }
        self.contexts.push_back(UnsentPostContext {
            post_id,
            has_post_context,
        });
        true
    }

    /// PDB: `UnsentPostContextList::popUnsentPostContext` (PostOfficeDaemon 0xc5a0). Takes the first.
    fn pop_unsent_post_context(&mut self) -> Option<UnsentPostContext> {
        self.contexts.pop_front()
    }
}

/// PDB: `UnsentPostContextManager`. One list for each world that this shard owns.
#[derive(Debug, Default)]
pub(crate) struct UnsentPostContextManager {
    lists: BTreeMap<u16, UnsentPostContextList>,
}

impl UnsentPostContextManager {
    /// PDB: `UnsentPostContextManager::initContextManager` (PostOfficeDaemon 0xc6d0).
    pub(crate) fn init_context_manager(&mut self, wids: &[u16]) -> bool {
        for &wid in wids {
            let bucket = wid / ARRAY_SIZE;
            let index = wid % ARRAY_SIZE;
            if bucket >= WID_BUCKETS {
                error!(
                    "[unsent-post], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
                );
                return false;
            }
            if self.lists.contains_key(&wid) {
                error!(
                    "[unsent-post], unsent post context list already exists, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
            if !self.add_unsent_post_context_list(wid) {
                error!(
                    "== CRASH == [unsent-post], failed to add unsent post context list, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
        }
        true
    }

    /// PDB: `UnsentPostContextManager::updateWorldList` (PostOfficeDaemon 0xcae0). Adds the new
    /// wids only. A wid that is no more in the list keeps its list (as in the C++).
    pub(crate) fn update_world_list(&mut self, wids: &[u16]) -> bool {
        for &wid in wids {
            let bucket = wid / ARRAY_SIZE;
            let index = wid % ARRAY_SIZE;
            if bucket >= WID_BUCKETS {
                error!(
                    "[unsent-post], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
                );
                return false;
            }
            if !self.lists.contains_key(&wid) && !self.add_unsent_post_context_list(wid) {
                error!(
                    "== CRASH == [unsent-post], failed to add unsent post context list, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
                );
                return false;
            }
        }
        debug!("[unsent-post], succeeded to update world list of unsent post context manager");
        true
    }

    /// PDB: `UnsentPostContextManager::addUnsentPostContextList` (PostOfficeDaemon 0xce80).
    fn add_unsent_post_context_list(&mut self, wid: u16) -> bool {
        let bucket = wid / ARRAY_SIZE;
        let index = wid % ARRAY_SIZE;
        if wid == 0 || bucket >= WID_BUCKETS {
            error!(
                "== CRASH == [unsent-post], invalid parameter, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
            );
            return false;
        }
        self.lists.insert(wid, UnsentPostContextList::default());
        debug!(
            "[unsent-post], succeeded to add unsent post context list, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}"
        );
        true
    }

    /// PDB: `UnsentPostContextManager::getUnsentPostContextList` (PostOfficeDaemon 0xd070).
    fn get_unsent_post_context_list(&mut self, wid: u16) -> Option<&mut UnsentPostContextList> {
        if wid == 0 {
            error!("[unsent-post], invalid parameter, wid:{wid}");
            return None;
        }
        let bucket = wid / ARRAY_SIZE;
        if bucket >= WID_BUCKETS {
            error!(
                "[unsent-post], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
            );
            return None;
        }
        // The C++ makes the bucket array at the first wid of the bucket.
        let first = bucket * ARRAY_SIZE;
        if self.lists.range(first..first + ARRAY_SIZE).next().is_none() {
            error!("[unsent-post], no such container list, wid:{wid}, bucketIndex:{bucket}");
            return None;
        }
        self.lists.get_mut(&wid)
    }

    /// PDB: `UnsentPostContextManager::RegisterUnsentPost` (PostOfficeDaemon 0xd190).
    pub(crate) fn register_unsent_post(&mut self, wid: u16, post_id: i64, has_post_context: bool) -> bool {
        if post_id == 0 {
            error!("== CRASH == [unsent-post], invalid parameter, postId:0x{post_id:X}");
            return false;
        }
        let Some(list) = self.get_unsent_post_context_list(wid) else {
            error!("[unsent-post], no such unsent post context list, wid:{wid}, unsentPostContextList:0x0");
            return false;
        };
        if !list.push_unsent_post_context(wid, post_id, has_post_context) {
            error!(
                "== CRASH == [unsent-post], failed to push unsent post context, wid:{wid}, postId:0x{post_id:X}"
            );
            return false;
        }
        debug!("[unsent-post], succeeded to register unsent post, wid:{wid}, postId:0x{post_id:X}");
        true
    }

    /// Takes the oldest entry of a world. `CheckUnsentPost` reads the list with no checks.
    pub(crate) fn pop(&mut self, wid: u16) -> Option<UnsentPostContext> {
        self.lists.get_mut(&wid)?.pop_unsent_post_context()
    }

    pub(crate) fn count(&self, wid: u16) -> usize {
        self.lists.get(&wid).map_or(0, |list| list.contexts.len())
    }
}
