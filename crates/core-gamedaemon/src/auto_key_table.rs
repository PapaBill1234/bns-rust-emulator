//! `AutoKeyTable.cpp` (lift files `autokeytable_cpp.cpp`, `autokeytable_h.cpp`): the data table with an auto key
//! (the key is the index in the element array).
//!
//! The element type is generic: the C++ keeps `DrEl *` pointers. `None` is the null pointer.

use crate::table_impl::DrDataTableImpl;

/// PDB: `DrAutoKeyElMap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrAutoKeyElMap<T> {
    /// PDB: `DrAutoKeyElMap::elArray`.
    pub el_array: Vec<Option<T>>,
    /// PDB: `DrAutoKeyElMap::elCount`.
    pub el_count: u64,
}

impl<T> Default for DrAutoKeyElMap<T> {
    /// LIFT: an empty map (the C++ members start empty).
    fn default() -> Self {
        Self {
            el_array: Vec::new(),
            el_count: 0,
        }
    }
}

impl<T> DrAutoKeyElMap<T> {
    /// PDB: `DrAutoKeyElMap::destroy` (GameDaemon 0x6fda40).
    pub fn destroy(&mut self) {
        self.el_array.clear();
        self.el_count = 0;
    }
}

/// PDB: `DrAutoKeyTable`. Only the members that the ported functions use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrAutoKeyTable<'a, D, T> {
    /// PDB: `DrAutoKeyTable` base `DrDataTableImpl`.
    pub base: DrDataTableImpl<'a, D>,
    /// PDB: `DrAutoKeyTable::_elMap` (+24).
    pub el_map: DrAutoKeyElMap<T>,
    /// PDB: `DrAutoKeyTable::_nextAutoKey`.
    pub next_auto_key: u64,
}

impl<D, T> Default for DrAutoKeyTable<'_, D, T> {
    /// LIFT: an empty table. The PDB constructor is not lifted.
    fn default() -> Self {
        Self {
            base: DrDataTableImpl::default(),
            el_map: DrAutoKeyElMap::default(),
            next_auto_key: 0,
        }
    }
}

impl<D, T> DrAutoKeyTable<'_, D, T> {
    /// PDB: `DrAutoKeyTable::FinishLoadAlias` (GameDaemon 0x6fd410). The next auto key starts at 1.
    pub fn finish_load_alias(&mut self) {
        self.next_auto_key = 1;
    }

    /// PDB: `DrAutoKeyTable::Find` (GameDaemon 0x6fd790).
    pub fn find(&self, key: u64) -> Option<&T> {
        if key < self.el_map.el_count {
            return usize::try_from(key)
                .ok()
                .and_then(|i| self.el_map.el_array.get(i))
                .and_then(Option::as_ref);
        }
        None
    }
}

/// PDB: `DrAutoKeyInnerIter`. Index 0 is never valid: the auto keys start at 1.
#[derive(Clone, Copy, Debug)]
pub struct DrAutoKeyInnerIter<'a, T> {
    /// PDB: `DrAutoKeyInnerIter::elPtrArray` (+8).
    el_ptr_array: &'a [Option<T>],
    /// PDB: `DrAutoKeyInnerIter::index` (+20).
    index: i32,
    /// PDB: `DrAutoKeyInnerIter::elCount` (+24).
    el_count: i32,
}

impl<'a, T> DrAutoKeyInnerIter<'a, T> {
    /// LIFT: the iterator that `DrAutoKeyTable::createInnerIter` makes (not lifted). It starts at `index`.
    pub fn new(el_ptr_array: &'a [Option<T>], index: i32) -> Self {
        let el_count = i32::try_from(el_ptr_array.len()).unwrap_or(i32::MAX);
        Self {
            el_ptr_array,
            index,
            el_count,
        }
    }

    /// PDB: `DrAutoKeyInnerIter::IsValid` (GameDaemon 0x6fd300).
    pub fn is_valid(&self) -> bool {
        if self.el_count <= 0 {
            return false;
        }
        self.index < self.el_count && self.index >= 1
    }

    /// LIFT: `(*elPtrArray)[index]` with a bound check.
    fn at(&self, index: i32) -> Option<&'a T> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.el_ptr_array.get(i))
            .and_then(Option::as_ref)
    }

    /// PDB: `DrAutoKeyInnerIter::Ptr` (GameDaemon 0x6fd450).
    pub fn ptr(&self) -> Option<&'a T> {
        if self.is_valid() {
            return self.at(self.index);
        }
        None
    }

    /// PDB: `DrAutoKeyInnerIter::Next` (GameDaemon 0x6fd480). It skips the null entries.
    #[allow(
        clippy::should_implement_trait,
        reason = "PDB name `Next`: the C++ iterator gives a bool"
    )]
    pub fn next(&mut self) -> bool {
        self.index = self.index.saturating_add(1);
        while self.index < self.el_count {
            if self.at(self.index).is_some() {
                break;
            }
            self.index += 1;
        }
        self.is_valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> DrAutoKeyTable<'static, (), &'static str> {
        DrAutoKeyTable {
            el_map: DrAutoKeyElMap {
                el_array: vec![None, Some("a"), None, Some("c")],
                el_count: 4,
            },
            ..DrAutoKeyTable::default()
        }
    }

    #[test]
    fn destroy_empties() {
        let mut t = table();
        t.el_map.destroy();
        assert!(t.el_map.el_array.is_empty());
        assert_eq!(t.el_map.el_count, 0);
    }

    #[test]
    fn finish_load_alias_sets_one() {
        let mut t = table();
        t.finish_load_alias();
        assert_eq!(t.next_auto_key, 1);
    }

    #[test]
    fn find_cases() {
        let t = table();
        assert_eq!(t.find(1), Some(&"a"));
        assert_eq!(t.find(2), None);
        assert_eq!(t.find(4), None);
        assert_eq!(t.find(u64::MAX), None);
    }

    #[test]
    fn is_valid_cases() {
        let arr = [None, Some(1), Some(2)];
        assert!(!DrAutoKeyInnerIter::new(&arr, 0).is_valid());
        assert!(DrAutoKeyInnerIter::new(&arr, 1).is_valid());
        assert!(!DrAutoKeyInnerIter::new(&arr, 3).is_valid());
        let empty: [Option<i32>; 0] = [];
        assert!(!DrAutoKeyInnerIter::new(&empty, 1).is_valid());
    }

    #[test]
    fn next_skips_null() {
        let t = table();
        let mut it = DrAutoKeyInnerIter::new(&t.el_map.el_array, 0);
        assert_eq!(it.ptr(), None);
        assert!(it.next());
        assert_eq!(it.ptr(), Some(&"a"));
        assert!(it.next());
        assert_eq!(it.ptr(), Some(&"c"));
        assert!(!it.next());
        assert_eq!(it.ptr(), None);
    }
}
