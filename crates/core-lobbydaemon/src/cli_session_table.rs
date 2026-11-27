//! The table of the client sessions and its indexes. C++ file: `CliSessionTable.cpp`.
//!
//! One table lives on each shard. It holds the sessions that the shard owns. The C++ table has one lock for
//! each hash slot; the shard table needs no lock and no hash modulus.

use std::collections::{BTreeMap, BTreeSet};

use crate::cli_session::CliSession;
use bloodlib::string_util::Id128;

/// LIFT: the index part of `CliSessionTable`. It is a separate struct, so a job can hold `&mut CliSession`
/// and `&mut CliSessionIndex` at the same time.
///
/// LIFT: an index holds the cli-key, not a `CliSession*`. The C++ reference count is not necessary.
#[derive(Debug)]
pub struct CliSessionIndex {
    /// PDB: `CliSessionTable::_minGatewid`.
    min_gatewid: i16,
    /// PDB: `CliSessionTable::_sizeGatewid`.
    size_gatewid: i32,
    /// PDB: `CliSessionTable::_minGamewid`.
    min_gamewid: i16,
    /// PDB: `CliSessionTable::_sizeGamewid`.
    size_gamewid: i32,
    /// PDB: `CliSessionTable::_index_gate`. LIFT: the `GateNode` list is a set of (gate wid, cli-key).
    index_gate: BTreeSet<(i16, u64)>,
    /// PDB: `CliSessionTable::_index_gatekey`. Key: (gate wid, gate key).
    index_gatekey: BTreeMap<(i16, u64), u64>,
    /// PDB: `CliSessionTable::_index_account`.
    index_account: BTreeMap<Id128, u64>,
    /// PDB: `CliSessionTable::_index_pcid`. Key: (game world wid, pcid).
    index_pcid: BTreeMap<(i16, u64), u64>,
}

impl CliSessionIndex {
    fn in_gate_range(&self, gatewid: i16) -> bool {
        let hash = i32::from(gatewid) - i32::from(self.min_gatewid);
        hash >= 0 && hash < self.size_gatewid
    }

    fn in_game_range(&self, wid: i16) -> bool {
        let hash = i32::from(wid) - i32::from(self.min_gamewid);
        hash >= 0 && hash < self.size_gamewid
    }

    /// PDB: `CliSessionTable::Insert_index_gate` (LobbyDaemon 0x3df60).
    pub fn insert_index_gate(&mut self, gatewid: i16, clikey: u64) -> bool {
        self.in_gate_range(gatewid) && self.index_gate.insert((gatewid, clikey))
    }

    /// PDB: `CliSessionTable::Delete_index_gate` (LobbyDaemon 0x3e100).
    pub fn delete_index_gate(&mut self, gatewid: i16, clikey: u64) {
        self.index_gate.remove(&(gatewid, clikey));
    }

    /// PDB: `CliSessionTable::SelectAll_index_gate`. Gives the cli-keys of all sessions of one gate.
    pub fn select_all_index_gate(&self, gatewid: i16) -> impl Iterator<Item = u64> + '_ {
        self.index_gate
            .range((gatewid, 0)..=(gatewid, u64::MAX))
            .map(|&(_, clikey)| clikey)
    }

    /// PDB: `CliSessionTable::Select_index_gate` (LobbyDaemon 0x3eef0). Gives the cli-keys of all sessions of one
    /// gate, or `None` when the gate wid is out of range.
    #[must_use]
    pub fn select_index_gate(&self, gatewid: i16) -> Option<Vec<u64>> {
        if !self.in_gate_range(gatewid) {
            tracing::error!(
                gate_wid = gatewid,
                "[cs-table], select * from gate-index fail; gate-wid out of range"
            );
            return None;
        }
        Some(self.select_all_index_gate(gatewid).collect())
    }

    /// PDB: `CliSessionTable::Insert_index_gatekey` (LobbyDaemon 0x3e270).
    pub fn insert_index_gatekey(&mut self, gatewid: i16, gatekey: u64, clikey: u64) -> bool {
        if gatewid == 0 || gatekey == 0 || !self.in_gate_range(gatewid) {
            return false;
        }
        match self.index_gatekey.entry((gatewid, gatekey)) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(clikey);
                true
            }
            std::collections::btree_map::Entry::Occupied(_) => false,
        }
    }

    /// PDB: `CliSessionTable::Delete_index_gatekey` (LobbyDaemon 0x3e350).
    pub fn delete_index_gatekey(&mut self, gatewid: i16, gatekey: u64) {
        self.index_gatekey.remove(&(gatewid, gatekey));
    }

    /// PDB: `CliSessionTable::Select_index_gatekey` (LobbyDaemon 0x3e450).
    #[must_use]
    pub fn select_index_gatekey(&self, gatewid: i16, gatekey: u64) -> Option<u64> {
        self.index_gatekey.get(&(gatewid, gatekey)).copied()
    }

    /// PDB: `CliSessionTable::Insert_index_account` (LobbyDaemon 0x3e670).
    pub fn insert_index_account(&mut self, account: Id128, clikey: u64) -> bool {
        match self.index_account.entry(account) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(clikey);
                true
            }
            std::collections::btree_map::Entry::Occupied(_) => false,
        }
    }

    /// PDB: `CliSessionTable::Delete_index_account` (LobbyDaemon 0x3e750).
    pub fn delete_index_account(&mut self, account: &Id128) {
        self.index_account.remove(account);
    }

    /// PDB: `CliSessionTable::Select_index_account` (LobbyDaemon 0x3e870).
    #[must_use]
    pub fn select_index_account(&self, account: &Id128) -> Option<u64> {
        self.index_account.get(account).copied()
    }

    /// PDB: `CliSessionTable::Insert_index_pcid` (LobbyDaemon 0x3e980).
    pub fn insert_index_pcid(&mut self, wid: i16, pcid: u64, clikey: u64) -> bool {
        if !self.in_game_range(wid) {
            return false;
        }
        match self.index_pcid.entry((wid, pcid)) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(clikey);
                true
            }
            std::collections::btree_map::Entry::Occupied(_) => false,
        }
    }

    /// PDB: `CliSessionTable::Delete_index_pcid` (LobbyDaemon 0x3ea50).
    pub fn delete_index_pcid(&mut self, wid: i16, pcid: u64) {
        self.index_pcid.remove(&(wid, pcid));
    }

    /// PDB: `CliSessionTable::Select_index_pcid`.
    #[must_use]
    pub fn select_index_pcid(&self, wid: i16, pcid: u64) -> Option<u64> {
        self.index_pcid.get(&(wid, pcid)).copied()
    }
}

/// PDB: `CliSessionTable`.
#[derive(Debug)]
pub struct CliSessionTable {
    /// PDB: `CliSessionTable::_table`. Key: the cli-key.
    pub sessions: BTreeMap<u64, CliSession>,
    /// The indexes.
    pub index: CliSessionIndex,
}

impl CliSessionTable {
    /// PDB: `CliSessionTable::Initialize` (LobbyDaemon 0x3d9b0).
    ///
    /// LIFT: the two hash moduli are not necessary. A bad wid range gives a table with empty ranges: each
    /// index insert on a wid fails, as it does in C++ after a failed `Initialize`.
    ///
    /// BUG(fixed): 0x3d9b0: the C++ does not check the results of the `Alloc` calls. Fix: no raw
    /// allocation exists. Client sees: same.
    #[must_use]
    pub fn initialize(min_gatewid: i16, max_gatewid: i16, min_gamewid: i16, max_gamewid: i16) -> Self {
        let ok =
            min_gatewid > 0 && min_gamewid > 0 && min_gatewid <= max_gatewid && min_gamewid <= max_gamewid;
        if !ok {
            tracing::error!(
                min_gatewid,
                max_gatewid,
                min_gamewid,
                max_gamewid,
                "[cs-table], initialize fail; invalid parameter"
            );
        }
        let size = |min: i16, max: i16| {
            if ok {
                i32::from(max) - i32::from(min) + 1
            } else {
                0
            }
        };
        Self {
            sessions: BTreeMap::new(),
            index: CliSessionIndex {
                min_gatewid,
                size_gatewid: size(min_gatewid, max_gatewid),
                min_gamewid,
                size_gamewid: size(min_gamewid, max_gamewid),
                index_gate: BTreeSet::new(),
                index_gatekey: BTreeMap::new(),
                index_account: BTreeMap::new(),
                index_pcid: BTreeMap::new(),
            },
        }
    }

    /// PDB: `CliSessionTable::Insert` (LobbyDaemon 0x3de80). Fails on cli-key 0 and on a duplicate.
    pub fn insert(&mut self, session: CliSession) -> bool {
        if session.clikey == 0 {
            return false;
        }
        match self.sessions.entry(session.clikey) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(session);
                true
            }
            std::collections::btree_map::Entry::Occupied(_) => false,
        }
    }

    /// PDB: `CliSessionTable::Delete` (LobbyDaemon 0x3dff0).
    pub fn delete(&mut self, clikey: u64) {
        self.sessions.remove(&clikey);
    }

    /// PDB: `CliSessionTable::SelectAll` (LobbyDaemon 0x3ed50). Gives the cli-keys of all sessions.
    pub fn select_all(&self) -> impl Iterator<Item = u64> + '_ {
        self.sessions.keys().copied()
    }

    /// PDB: `CliSessionTable::Select` (LobbyDaemon 0x3e180).
    #[must_use]
    pub fn select(&self, clikey: u64) -> Option<&CliSession> {
        self.sessions.get(&clikey)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> CliSessionTable {
        CliSessionTable::initialize(10, 12, 1000, 1999)
    }

    #[test]
    fn initialize_bad_range_makes_empty_ranges() {
        let mut t = CliSessionTable::initialize(0, 12, 1000, 1999);
        assert!(!t.index.insert_index_gate(10, 1));
        let mut t = CliSessionTable::initialize(13, 12, 1000, 1999);
        assert!(!t.index.insert_index_pcid(1000, 1, 1));
    }

    #[test]
    fn insert_rejects_zero_key_and_duplicate() {
        let mut t = table();
        assert!(!t.insert(CliSession::new(0)));
        assert!(t.insert(CliSession::new(5)));
        assert!(!t.insert(CliSession::new(5)));
        assert!(t.select(5).is_some());
        t.delete(5);
        assert!(t.select(5).is_none());
    }

    #[test]
    fn insert_index_gate_checks_range() {
        let mut t = table();
        assert!(!t.index.insert_index_gate(9, 1));
        assert!(!t.index.insert_index_gate(13, 1));
        assert!(t.index.insert_index_gate(12, 1));
        assert!(t.index.insert_index_gate(12, 2));
        assert!(t.index.insert_index_gate(11, 3));
        assert_eq!(t.index.select_all_index_gate(12).collect::<Vec<_>>(), [1, 2]);
        t.index.delete_index_gate(12, 1);
        assert_eq!(t.index.select_all_index_gate(12).collect::<Vec<_>>(), [2]);
        assert_eq!(t.index.select_index_gate(12), Some(vec![2]));
        assert_eq!(t.index.select_index_gate(11), Some(vec![3]));
        assert_eq!(t.index.select_index_gate(13), None);
        assert_eq!(t.index.select_index_gate(9), None);
    }

    #[test]
    fn select_all_gives_all_keys() {
        let mut t = table();
        assert_eq!(t.select_all().count(), 0);
        assert!(t.insert(CliSession::new(7)));
        assert!(t.insert(CliSession::new(3)));
        assert_eq!(t.select_all().collect::<Vec<_>>(), [3, 7]);
    }

    #[test]
    fn insert_index_gatekey_checks_parameters() {
        let mut t = table();
        assert!(!t.index.insert_index_gatekey(0, 7, 1));
        assert!(!t.index.insert_index_gatekey(10, 0, 1));
        assert!(!t.index.insert_index_gatekey(13, 7, 1));
        assert!(t.index.insert_index_gatekey(10, 7, 1));
        assert!(!t.index.insert_index_gatekey(10, 7, 2));
        assert_eq!(t.index.select_index_gatekey(10, 7), Some(1));
        t.index.delete_index_gatekey(10, 7);
        assert_eq!(t.index.select_index_gatekey(10, 7), None);
    }

    #[test]
    fn insert_index_account_rejects_duplicate() {
        let mut t = table();
        let id = Id128::from_halves(1, 2);
        assert!(t.index.insert_index_account(id, 1));
        assert!(!t.index.insert_index_account(id, 2));
        assert_eq!(t.index.select_index_account(&id), Some(1));
        t.index.delete_index_account(&id);
        assert_eq!(t.index.select_index_account(&id), None);
    }

    #[test]
    fn insert_index_pcid_checks_range() {
        let mut t = table();
        assert!(!t.index.insert_index_pcid(999, 1, 1));
        assert!(t.index.insert_index_pcid(1000, 1, 1));
        assert!(!t.index.insert_index_pcid(1000, 1, 2));
        assert_eq!(t.index.select_index_pcid(1000, 1), Some(1));
        t.index.delete_index_pcid(1000, 1);
        assert_eq!(t.index.select_index_pcid(1000, 1), None);
    }
}
