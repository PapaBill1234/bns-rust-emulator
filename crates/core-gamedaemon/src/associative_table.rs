//! `AssociativeTable.cpp` (lift files `associativetable_cpp.cpp`, `associativetable_h.cpp`): the data table with a
//! 64-bit key map.
//!
//! The element type is generic: the C++ keeps `DrEl *` pointers.

use std::collections::BTreeMap;

use crate::table_impl::DrDataTableImpl;

/// PDB: `DrMultiKeyElMap::MultiKeyArrayElement`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiKeyArrayElement<T> {
    /// PDB: `DrMultiKeyElMap::MultiKeyArrayElement::key`.
    pub key: u64,
    /// PDB: `DrMultiKeyElMap::MultiKeyArrayElement::node`. `None` is the null pointer.
    pub node: Option<T>,
}

/// PDB: `DrMultiKeyElMap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrMultiKeyElMap<T> {
    /// PDB: `DrMultiKeyElMap::elMap`.
    pub el_map: BTreeMap<u64, T>,
    /// PDB: `DrMultiKeyElMap::reconstructed`.
    pub reconstructed: bool,
    /// PDB: `DrMultiKeyElMap::elArray`. The sorted array after `reconstruct` (not lifted).
    pub el_array: Vec<MultiKeyArrayElement<T>>,
    /// PDB: `DrMultiKeyElMap::elCount`.
    pub el_count: i32,
}

impl<T> Default for DrMultiKeyElMap<T> {
    /// LIFT: an empty map (the C++ members start empty).
    fn default() -> Self {
        Self {
            el_map: BTreeMap::new(),
            reconstructed: false,
            el_array: Vec::new(),
            el_count: 0,
        }
    }
}

impl<T> DrMultiKeyElMap<T> {
    /// PDB: `DrMultiKeyElMap::count` (GameDaemon 0x6fb440).
    pub fn count(&self) -> i32 {
        if self.reconstructed {
            return self.el_count;
        }
        // PARITY: the C++ casts the map size to `int`.
        i32::try_from(self.el_map.len()).unwrap_or(i32::MAX)
    }

    /// PDB: `DrMultiKeyElMap::get` (GameDaemon 0x6fcd10).
    // ❓ The lift has a stub for this body. The port looks in the sorted array after a reconstruct, else in the map.
    pub fn get(&self, key: u64) -> Option<&T> {
        if self.reconstructed {
            let n = usize::try_from(self.el_count)
                .unwrap_or(0)
                .min(self.el_array.len());
            let arr = self.el_array.get(..n)?;
            return arr
                .binary_search_by_key(&key, |e| e.key)
                .ok()
                .and_then(|i| arr.get(i)?.node.as_ref());
        }
        self.el_map.get(&key)
    }
}

/// PDB: `DrMultiKeyTable`. Only the members that the ported functions use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrMultiKeyTable<'a, D, T> {
    /// PDB: `DrMultiKeyTable` base `DrDataTableImpl`.
    pub base: DrDataTableImpl<'a, D>,
    /// PDB: `DrMultiKeyTable::_elMap` (+24).
    pub el_map: DrMultiKeyElMap<T>,
}

impl<D, T> Default for DrMultiKeyTable<'_, D, T> {
    /// LIFT: an empty table. The PDB constructor is not lifted.
    fn default() -> Self {
        Self {
            base: DrDataTableImpl::default(),
            el_map: DrMultiKeyElMap::default(),
        }
    }
}

impl<D, T> DrMultiKeyTable<'_, D, T> {
    /// PDB: `DrMultiKeyTable::Find` (GameDaemon 0x6fb330).
    pub fn find(&self, key: u64) -> Option<&T> {
        self.el_map.get(key)
    }
}

/// PDB: `DrMultiKeyInnerIter`.
#[derive(Clone, Copy, Debug)]
pub struct DrMultiKeyInnerIter<'a, T> {
    /// PDB: `DrMultiKeyInnerIter::elArray`.
    el_array: &'a [MultiKeyArrayElement<T>],
    /// PDB: `DrMultiKeyInnerIter::it`.
    it: i32,
    /// PDB: `DrMultiKeyInnerIter::elCount`.
    el_count: i32,
}

impl<'a, T> DrMultiKeyInnerIter<'a, T> {
    /// LIFT: the iterator that `DrMultiKeyTable::createInnerIter` makes (not lifted). It starts at `it`.
    pub fn new(el_array: &'a [MultiKeyArrayElement<T>], it: i32) -> Self {
        let el_count = i32::try_from(el_array.len()).unwrap_or(i32::MAX);
        Self {
            el_array,
            it,
            el_count,
        }
    }

    /// PDB: `DrMultiKeyInnerIter::IsValid` (GameDaemon 0x6fb180).
    pub fn is_valid(&self) -> bool {
        if self.el_count <= 0 {
            return false;
        }
        self.it < self.el_count && self.it >= 0
    }

    /// PDB: `DrMultiKeyInnerIter::Ptr` (GameDaemon 0x6fb130).
    pub fn ptr(&self) -> Option<&'a T> {
        if self.is_valid() {
            return usize::try_from(self.it)
                .ok()
                .and_then(|i| self.el_array.get(i))
                .and_then(|e| e.node.as_ref());
        }
        None
    }

    /// PDB: `DrMultiKeyInnerIter::Next` (GameDaemon 0x6fb170).
    #[allow(
        clippy::should_implement_trait,
        reason = "PDB name `Next`: the C++ iterator gives a bool"
    )]
    pub fn next(&mut self) -> bool {
        self.it = self.it.saturating_add(1);
        self.is_valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arr() -> Vec<MultiKeyArrayElement<&'static str>> {
        vec![
            MultiKeyArrayElement {
                key: 3,
                node: Some("c"),
            },
            MultiKeyArrayElement { key: 5, node: None },
            MultiKeyArrayElement {
                key: 9,
                node: Some("i"),
            },
        ]
    }

    #[test]
    fn count_map_and_reconstructed() {
        let mut m = DrMultiKeyElMap::default();
        m.el_map.insert(1, "a");
        m.el_map.insert(2, "b");
        assert_eq!(m.count(), 2);
        m.reconstructed = true;
        m.el_count = 7;
        assert_eq!(m.count(), 7);
    }

    #[test]
    fn find_map() {
        let mut t: DrMultiKeyTable<'_, (), &str> = DrMultiKeyTable::default();
        t.el_map.el_map.insert(4, "d");
        assert_eq!(t.find(4), Some(&"d"));
        assert_eq!(t.find(5), None);
    }

    #[test]
    fn find_reconstructed() {
        let mut t: DrMultiKeyTable<'_, (), &str> = DrMultiKeyTable::default();
        t.el_map.el_array = arr();
        t.el_map.el_count = 3;
        t.el_map.reconstructed = true;
        assert_eq!(t.find(9), Some(&"i"));
        assert_eq!(t.find(5), None);
        assert_eq!(t.find(4), None);
    }

    #[test]
    fn is_valid_cases() {
        let a = arr();
        assert!(DrMultiKeyInnerIter::new(&a, 0).is_valid());
        assert!(!DrMultiKeyInnerIter::new(&a, -1).is_valid());
        assert!(!DrMultiKeyInnerIter::new(&a, 3).is_valid());
        assert!(!DrMultiKeyInnerIter::<&str>::new(&[], 0).is_valid());
    }

    #[test]
    fn next_and_ptr() {
        let a = arr();
        let mut it = DrMultiKeyInnerIter::new(&a, 0);
        assert_eq!(it.ptr(), Some(&"c"));
        assert!(it.next());
        assert_eq!(it.ptr(), None, "null node");
        assert!(it.next());
        assert_eq!(it.ptr(), Some(&"i"));
        assert!(!it.next());
        assert_eq!(it.ptr(), None);
    }
}
