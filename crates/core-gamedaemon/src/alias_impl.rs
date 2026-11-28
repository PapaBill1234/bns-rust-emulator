//! `AliasImpl.cpp` (lift file `aliasimpl_cpp.cpp`): the alias map (alias text to the 64-bit key) of the data
//! reader.

use std::collections::BTreeMap;

/// PDB: `DrAliasStringTable`. The packed alias table that a binary data file gives.
// LIFT: only `_elCount` is confirmed in the lift. The other members are not ported yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrAliasStringTable {
    /// PDB: `DrAliasStringTable::_elCount` (+0).
    pub el_count: i32,
}

impl DrAliasStringTable {
    /// PDB: `DrAliasStringTable::Count` (inline in aliasimpl.h).
    pub fn count(&self) -> i32 {
        self.el_count
    }
}

/// PDB: `DrAliasMapImpl::AliasArrayElement`. One entry of the rebuilt array.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AliasArrayElement {
    /// LIFT: the alias text (the PDB member names are not in the lift yet).
    pub alias: String,
    /// LIFT: the key of the alias.
    pub key: u64,
}

/// PDB: `DrAliasMapImpl`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrAliasMapImpl {
    /// PDB: `DrAliasMapImpl::_aliasmap` (+8). The C++ key compares with `ci_wchar_traits` (no case). The port keeps
    /// the key in upper case.
    aliasmap: BTreeMap<String, u64>,
    /// PDB: `DrAliasMapImpl::_reconstructed`.
    reconstructed: bool,
    /// PDB: `DrAliasMapImpl::_useStringTable`.
    use_string_table: bool,
    /// PDB: `DrAliasMapImpl::_stringTable`. `None` is the null pointer.
    string_table: Option<DrAliasStringTable>,
    /// PDB: `DrAliasMapImpl::_elArray`. An empty vector is the null pointer.
    el_array: Vec<AliasArrayElement>,
    /// PDB: `DrAliasMapImpl::_elCount`.
    el_count: i32,
}

impl DrAliasMapImpl {
    /// PDB: `DrAliasMapImpl::DrAliasMapImpl` (GameDaemon 0x6f6450). An empty map, no array, no string table.
    pub fn new() -> Self {
        Self::default()
    }

    /// PDB: `DrAliasMapImpl::WriteToBuffer` (GameDaemon 0x6f33a0). It writes nothing. It gives `true` when the
    /// buffer is not null.
    pub fn write_to_buffer(&self, buffer: Option<&mut [u8]>) -> bool {
        buffer.is_some()
    }

    /// PDB: `DrAliasMapImpl::Count` (GameDaemon 0x6f3610).
    pub fn count(&self) -> i32 {
        if self.use_string_table
            && let Some(table) = &self.string_table
        {
            return table.count();
        }
        if self.reconstructed {
            return self.el_count;
        }
        // PARITY: the C++ casts the map size to `int`.
        i32::try_from(self.aliasmap.len()).unwrap_or(i32::MAX)
    }

    /// PDB: `DrAliasMapImpl::Clear` (GameDaemon 0x6f5f40).
    // ❓ The lift has a stub for this body. The port empties the map and the array and clears `_reconstructed`.
    // It keeps the string table: `ClearTable` and `DrAliasStringTable::Clear` are not lifted either.
    pub fn clear(&mut self) {
        self.aliasmap.clear();
        self.el_array.clear();
        self.el_count = 0;
        self.reconstructed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map_with(n: u64) -> DrAliasMapImpl {
        let mut m = DrAliasMapImpl::new();
        for i in 0..n {
            m.aliasmap.insert(format!("ALIAS{i}"), i);
        }
        m
    }

    #[test]
    fn new_state() {
        let m = DrAliasMapImpl::new();
        assert!(m.aliasmap.is_empty() && m.el_array.is_empty() && m.string_table.is_none());
        assert_eq!(m.el_count, 0);
        assert!(!m.reconstructed && !m.use_string_table);
    }

    #[test]
    fn write_to_buffer_null() {
        let m = DrAliasMapImpl::new();
        assert!(!m.write_to_buffer(None));
        let mut buf = [0u8; 4];
        assert!(m.write_to_buffer(Some(&mut buf)));
    }

    #[test]
    fn count_map() {
        assert_eq!(map_with(3).count(), 3);
    }

    #[test]
    fn count_reconstructed() {
        let mut m = map_with(3);
        m.reconstructed = true;
        m.el_count = 9;
        assert_eq!(m.count(), 9);
    }

    #[test]
    fn count_string_table() {
        let mut m = map_with(3);
        m.reconstructed = true;
        m.el_count = 9;
        m.string_table = Some(DrAliasStringTable { el_count: 5 });
        assert_eq!(m.count(), 9, "no use flag");
        m.use_string_table = true;
        assert_eq!(m.count(), 5);
        m.string_table = None;
        assert_eq!(m.count(), 9, "null table");
    }

    #[test]
    fn clear_resets() {
        let mut m = map_with(2);
        m.el_array.push(AliasArrayElement {
            alias: "A".into(),
            key: 1,
        });
        m.el_count = 1;
        m.reconstructed = true;
        m.clear();
        assert_eq!(m.count(), 0);
        assert!(m.el_array.is_empty());
    }
}
