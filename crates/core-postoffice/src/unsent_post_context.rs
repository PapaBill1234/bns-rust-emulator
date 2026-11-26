//! The posts that wait for their world. C++ source: `UnsentPostContext.cpp`.

use std::collections::{BTreeMap, VecDeque};

use tracing::error;

/// PDB: `UnsentPostContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnsentPostContext {
    /// PDB: `_postId`.
    pub(crate) post_id: i64,
    /// PDB: `_hasPostContext`. False: load the post from the database first.
    pub(crate) has_post_context: bool,
}

/// PDB: `UnsentPostContextManager`. One list for each world that this shard owns.
#[derive(Debug, Default)]
pub(crate) struct UnsentPostContextManager {
    lists: BTreeMap<u16, VecDeque<UnsentPostContext>>,
}

impl UnsentPostContextManager {
    /// Makes the list of a world of the world config.
    pub(crate) fn add_list(&mut self, wid: u16) {
        self.lists.entry(wid).or_default();
    }

    /// PDB: `UnsentPostContextManager::RegisterUnsentPost`.
    pub(crate) fn register_unsent_post(&mut self, wid: u16, post_id: i64, has_post_context: bool) -> bool {
        if post_id == 0 {
            return false;
        }
        let Some(list) = self.lists.get_mut(&wid) else {
            error!("[unsent-post], no such unsent post context list, wid:{wid}, postId:0x{post_id:X}");
            return false;
        };
        list.push_back(UnsentPostContext {
            post_id,
            has_post_context,
        });
        true
    }

    /// Takes the oldest entry of a world.
    pub(crate) fn pop(&mut self, wid: u16) -> Option<UnsentPostContext> {
        self.lists.get_mut(&wid)?.pop_front()
    }

    pub(crate) fn count(&self, wid: u16) -> usize {
        self.lists.get(&wid).map_or(0, VecDeque::len)
    }
}
