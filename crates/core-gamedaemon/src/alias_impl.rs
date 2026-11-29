//! `AliasImpl.cpp` (lift file `aliasimpl_cpp.cpp`): the alias map (alias text to the 64-bit key) of the data
//! reader.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::wide::{towupper, wcsicmp, wcslen};

/// PDB: `ci_wchar_traits::compare` (GameDaemon 0x6f3310). It compares `cnt` characters after `towupper`. The
/// result is -1, 0 or 1. A missing character (past the slice end) counts as 0.
pub fn ci_compare(a: &[u16], b: &[u16], cnt: usize) -> i32 {
    for i in 0..cnt {
        let ca = towupper(a.get(i).copied().unwrap_or(0));
        let cb = towupper(b.get(i).copied().unwrap_or(0));
        if ca != cb {
            return if ca < cb { -1 } else { 1 };
        }
    }
    0
}

/// LIFT: `std::basic_string<wchar_t, ci_wchar_traits>`. The text keeps its case. The order is the
/// `basic_string::compare` order: `ci_wchar_traits::compare` on the common length, then the length.
#[derive(Clone, Debug, Default)]
pub struct CiString(pub Vec<u16>);

impl CiString {
    /// LIFT: the string of a C wide string. The text stops at the first 0.
    pub fn from_c(text: &[u16]) -> Self {
        Self(text[..wcslen(text)].to_vec())
    }

    /// LIFT: `basic_string::compare(wchar_t const *)` with `ci_wchar_traits`.
    pub fn compare(&self, other: &[u16]) -> i32 {
        let other = &other[..wcslen(other)];
        let common = self.0.len().min(other.len());
        match ci_compare(&self.0, other, common) {
            0 => match self.0.len().cmp(&other.len()) {
                Ordering::Less => -1,
                Ordering::Equal => 0,
                Ordering::Greater => 1,
            },
            r => r,
        }
    }
}

impl PartialEq for CiString {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for CiString {}

impl PartialOrd for CiString {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CiString {
    fn cmp(&self, other: &Self) -> Ordering {
        self.compare(&other.0).cmp(&0)
    }
}

/// PDB: `DrAliasMap`. The interface that `IsSubsetOf` and `InsertInto` call on the other map.
pub trait DrAliasMap {
    /// PDB: `DrAliasMap::Find`. `None` as the alias is the null pointer.
    fn find(&self, alias: Option<&[u16]>) -> Option<u64>;
    /// PDB: `DrAliasMap::Insert`. `None` as the alias is the null pointer.
    fn insert(&mut self, alias: Option<&[u16]>, key: u64) -> bool;
}

/// PDB: `DrAliasStringTable::ArrayElement`. One entry of the packed table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StringTableElement {
    /// PDB: `DrAliasStringTable::ArrayElement::key` (+0).
    pub key: u64,
    /// PDB: `DrAliasStringTable::ArrayElement::alias` (+8). The C++ keeps a pointer into `_stringTable`. The port
    /// keeps the offset into `string_table`.
    pub alias: u64,
}

/// LIFT: the size of `DrAliasStringTable::ArrayElement` in the buffer (0x10).
const STRING_TABLE_ELEMENT_SIZE: u64 = 16;

/// PDB: `DrAliasStringTable`. The packed alias table that a binary data file gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrAliasStringTable {
    /// PDB: `DrAliasStringTable::_elCount` (+0).
    pub el_count: i32,
    /// PDB: `DrAliasStringTable::_elArray` (+8). An empty vector is the null pointer.
    pub el_array: Vec<StringTableElement>,
    /// PDB: `DrAliasStringTable::_stringTable` (+16). An empty vector is the null pointer.
    pub string_table: Vec<u8>,
    /// PDB: `DrAliasStringTable::_stringTableSize` (+24).
    pub string_table_size: i32,
}

/// LIFT: read a little-endian `i32` at `offset`. The caller checks the size.
fn read_i32(buffer: &[u8], offset: usize) -> i32 {
    let mut b = [0u8; 4];
    if let Some(s) = buffer.get(offset..offset + 4) {
        b.copy_from_slice(s);
    }
    i32::from_le_bytes(b)
}

/// LIFT: read a little-endian `u64` at `offset`. The caller checks the size.
fn read_u64(buffer: &[u8], offset: usize) -> u64 {
    let mut b = [0u8; 8];
    if let Some(s) = buffer.get(offset..offset + 8) {
        b.copy_from_slice(s);
    }
    u64::from_le_bytes(b)
}

/// LIFT: `WideCharToMultiByte(CP_ACP, 0, text, -1, ...)` for the alias text, with no terminator.
// ❓ CP_ACP is the code page of the host (CP949 on a Korean host). The port maps an ASCII unit to its byte and
// any other unit to `?` (the default character). The server data has ASCII aliases.
fn to_ansi(text: &[u16]) -> Vec<u8> {
    text[..wcslen(text)]
        .iter()
        .map(|&c| u8::try_from(c).ok().filter(u8::is_ascii).unwrap_or(b'?'))
        .collect()
}

impl DrAliasStringTable {
    /// PDB: `DrAliasStringTable::Count` (inline in aliasimpl.h).
    pub fn count(&self) -> i32 {
        self.el_count
    }

    /// PDB: `DrAliasStringTable::Clear` (GameDaemon 0x6f33b0). It frees both arrays and sets the size and the
    /// count to 0.
    pub fn clear(&mut self) {
        self.el_array = Vec::new();
        self.string_table = Vec::new();
        self.string_table_size = 0;
        self.el_count = 0;
    }

    /// PDB: `DrAliasStringTable::construct` (GameDaemon 0x6f36d0). A count of 0 or less changes nothing.
    pub fn construct(&mut self, el_count: i32) {
        if el_count > 0 {
            self.clear();
            self.el_count = el_count;
            self.el_array = vec![StringTableElement::default(); usize::try_from(el_count).unwrap_or(0)];
        }
    }

    /// LIFT: the alias text of entry `index` in the string table (up to the first 0).
    // ❓ The C++ does not check the offset against `_stringTableSize`. The port gives `None` for a bad offset.
    fn alias_at(&self, index: usize) -> Option<&[u8]> {
        let start = usize::try_from(self.el_array.get(index)?.alias).ok()?;
        let rest = self.string_table.get(start..)?;
        let len = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        rest.get(..len)
    }

    /// PDB: `DrAliasStringTable::Find` (GameDaemon 0x6f3430).
    // ❓ The lift has a stub for this body, and it is not in the gd-6 scope. The port does a linear search with no
    // case (`_wcsicmp` on the ANSI text). Only IDA can give the 2019 search order.
    fn find(&self, alias: &[u16]) -> Option<u64> {
        let count = usize::try_from(self.el_count).unwrap_or(0);
        (0..count.min(self.el_array.len())).find_map(|i| {
            let text: Vec<u16> = self.alias_at(i)?.iter().map(|&b| u16::from(b)).collect();
            (wcsicmp(&text, alias) == 0).then(|| self.el_array[i].key)
        })
    }

    /// PDB: `DrAliasStringTable::ReadFromBuffer` (GameDaemon 0x6f3900). The buffer has the count (`i32`), the
    /// 16-byte entries, the string table size (`i32`) and the string table.
    pub fn read_from_buffer(&mut self, buffer: Option<&[u8]>, alias_count: u64) -> bool {
        let Some(buffer) = buffer else {
            return false;
        };
        if alias_count == 0 {
            return false;
        }
        self.clear();
        let size = buffer.len() as u64;
        // BUG(fixed): the 2019 build reads each part of the buffer before it checks the size. The lift checks the
        // size first.
        if size < 4 {
            return false;
        }
        self.el_count = read_i32(buffer, 0);
        let Ok(count) = u64::try_from(self.el_count) else {
            return false;
        };
        let offset = STRING_TABLE_ELEMENT_SIZE * count + 4;
        if offset > size {
            return false;
        }
        self.construct(self.el_count);
        for (i, element) in self.el_array.iter_mut().enumerate() {
            let at = 4 + i * 16;
            element.key = read_u64(buffer, at);
            element.alias = read_u64(buffer, at + 8);
        }
        let offset = STRING_TABLE_ELEMENT_SIZE * count + 8;
        if offset > size {
            return false;
        }
        let Ok(start) = usize::try_from(offset) else {
            return false;
        };
        self.string_table_size = read_i32(buffer, start - 4);
        let Ok(table_size) = u64::try_from(self.string_table_size) else {
            return false;
        };
        if offset + table_size > size {
            return false;
        }
        let end = start + usize::try_from(table_size).unwrap_or(0);
        self.string_table = buffer.get(start..end).map(<[u8]>::to_vec).unwrap_or_default();
        // ❓ The alias offsets are not checked against `_stringTableSize` (same in the 2019 build). The port keeps
        // the offsets and checks them when it reads an alias.
        true
    }

    /// PDB: `DrAliasStringTable::Build` (GameDaemon 0x6f3a10). It packs the aliases of `el_array` as ANSI text
    /// with a 0 after each one.
    pub fn build(&mut self, el_array: &[AliasArrayElement], el_count: i32) -> bool {
        if el_count <= 0 {
            return false;
        }
        self.construct(el_count);
        let elements = &el_array[..usize::try_from(el_count).unwrap_or(0).min(el_array.len())];
        let size: usize = elements.iter().map(|e| to_ansi(&e.alias.0).len() + 1).sum();
        if size == 0 {
            return false;
        }
        let mut table = vec![0u8; size];
        let mut p = 0usize;
        for (slot, element) in self.el_array.iter_mut().zip(elements) {
            slot.key = element.key;
            slot.alias = p as u64;
            let mut ansi = to_ansi(&element.alias.0);
            // ❓ An alias longer than 199 ANSI characters is not converted (WideCharToMultiByte fails). The port
            // writes an empty text. The server data has short aliases.
            if ansi.len() >= 200 {
                ansi.clear();
            }
            table[p..p + ansi.len()].copy_from_slice(&ansi);
            p += ansi.len() + 1;
        }
        self.string_table = table;
        self.string_table_size = i32::try_from(size).unwrap_or(i32::MAX);
        true
    }
}

/// PDB: `DrAliasMapImpl::AliasArrayElement`. One entry of the rebuilt array.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AliasArrayElement {
    /// PDB: `DrAliasMapImpl::AliasArrayElement::alias` (+0).
    pub alias: CiString,
    /// PDB: `DrAliasMapImpl::AliasArrayElement::key` (+40).
    pub key: u64,
}

/// LIFT: the size of the alias buffer in `ReadFromBuffer` (201 characters).
const MAX_ALIAS_LEN: usize = 200;

/// PDB: `DrAliasMapImpl`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrAliasMapImpl {
    /// PDB: `DrAliasMapImpl::_aliasmap` (+8). The key compares with `ci_wchar_traits` (no case).
    aliasmap: BTreeMap<CiString, u64>,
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
    pub fn clear(&mut self) {
        if self.use_string_table
            && let Some(table) = &mut self.string_table
        {
            table.clear();
        }
        self.clear_el_array();
        self.aliasmap.clear();
    }

    /// PDB: `DrAliasMapImpl::clearElArray` (GameDaemon 0x6f4280).
    fn clear_el_array(&mut self) {
        self.el_array = Vec::new();
        self.reconstructed = false;
        self.el_count = 0;
    }

    /// PDB: `DrAliasMapImpl::allocElArray` (GameDaemon 0x6f4490).
    // ❓ With a size of 0 or less, the C++ keeps the freed pointer and `_elCount` (same in the 2019 build). The
    // port keeps `el_count` and an empty array, so `find` gives no key.
    fn alloc_el_array(&mut self, size: i32) {
        self.el_array = Vec::new();
        if size > 0 {
            self.el_count = size;
            self.el_array = vec![AliasArrayElement::default(); usize::try_from(size).unwrap_or(0)];
        }
    }

    /// PDB: `DrAliasMapImpl::Find` (GameDaemon 0x6f4860). `None` as the alias is the null pointer.
    pub fn find(&self, alias: Option<&[u16]>) -> Option<u64> {
        let alias = alias?;
        if self.use_string_table
            && let Some(table) = &self.string_table
        {
            return table.find(alias);
        }
        if self.reconstructed {
            let mut low = 0i32;
            let mut high = self.el_count - 1;
            while low <= high {
                let mid = (low + high) / 2;
                // ❓ The C++ reads `_elArray[mid]` with no check. The port stops when the entry is missing.
                let element = self.el_array.get(usize::try_from(mid).ok()?)?;
                match element.alias.compare(alias) {
                    r if r < 0 => low = mid + 1,
                    0 => return Some(element.key),
                    _ => high = mid - 1,
                }
            }
            return None;
        }
        self.aliasmap.get(&CiString::from_c(alias)).copied()
    }

    /// PDB: `DrAliasMapImpl::Insert` (GameDaemon 0x6f5d50). The key is the alias in upper case (199 characters
    /// at most). The result is `false` when the alias is null or the map has the key.
    pub fn insert(&mut self, alias: Option<&[u16]>, key: u64) -> bool {
        let Some(alias) = alias else {
            return false;
        };
        // ❓ The 2019 build scans the alias for a non-printable character and does not use the result. The port
        // does not scan.
        // LIFT: the inlined upper-case copy into a 200-character buffer (lift name `aliasToUpper`).
        let upper: Vec<u16> = alias[..wcslen(alias)]
            .iter()
            .take(MAX_ALIAS_LEN - 1)
            .map(|&c| towupper(c))
            .collect();
        match self.aliasmap.entry(CiString(upper)) {
            std::collections::btree_map::Entry::Occupied(_) => false,
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(key);
                true
            }
        }
    }

    /// PDB: `DrAliasMapImpl::rebuildElArray` (GameDaemon 0x6f4a90). It moves the old array into the map, makes a
    /// sorted array of the map and builds the string table when the map uses one.
    fn rebuild_el_array(&mut self) {
        let old = std::mem::take(&mut self.el_array);
        let count = usize::try_from(self.el_count).unwrap_or(0);
        for element in old.iter().take(count) {
            if element.key != 0 {
                self.insert(Some(&element.alias.0), element.key);
            }
        }
        self.clear_el_array();
        self.alloc_el_array(i32::try_from(self.aliasmap.len()).unwrap_or(i32::MAX));
        for (slot, (alias, key)) in self.el_array.iter_mut().zip(&self.aliasmap) {
            slot.alias = alias.clone();
            slot.key = *key;
        }
        self.reconstructed = true;
        if self.use_string_table {
            let mut table = DrAliasStringTable::default();
            table.build(&self.el_array, self.el_count);
            self.string_table = Some(table);
        }
    }

    /// PDB: `DrAliasMapImpl::Reconstruct` (GameDaemon 0x6f5b30).
    pub fn reconstruct(&mut self) {
        self.rebuild_el_array();
        self.aliasmap.clear();
    }

    /// PDB: `DrAliasMapImpl::IsSubsetOf` (GameDaemon 0x6f3c70). Each alias of table `table_name` must have the
    /// same key in `superset`. `tokenize` is `DrElReaderImpl::tokenize(alias, ':', tn, 201)`: it gives the
    /// table name part, or `None` for the null result.
    // ❓ `DrElReaderImpl::tokenize` (0x6ee160) is a lift stub and is not in the gd-6 scope, so the caller gives it.
    pub fn is_subset_of<T>(&self, table_name: Option<&[u16]>, superset: &dyn DrAliasMap, tokenize: T) -> bool
    where
        T: Fn(&[u16]) -> Option<Vec<u16>>,
    {
        // BUG(fixed): the 2019 build tests (tablename == nullptr && wcslen(tablename) == 0) and reads a null
        // pointer. The lift gives false.
        let Some(table_name) = table_name else {
            return false;
        };
        for (alias, key) in &self.aliasmap {
            let Some(tn) = tokenize(&alias.0) else {
                continue;
            };
            if wcsicmp(table_name, &tn) == 0 && superset.find(Some(&alias.0)) != Some(*key) {
                return false;
            }
        }
        true
    }

    /// PDB: `DrAliasMapImpl::InsertInto` (GameDaemon 0x6f3df0). It inserts each map entry into `target`.
    pub fn insert_into(&self, target: &mut dyn DrAliasMap) {
        for (alias, key) in &self.aliasmap {
            target.insert(Some(&alias.0), *key);
        }
    }

    /// PDB: `DrAliasMapImpl::ReadFromBuffer` (GameDaemon 0x6f5fa0). Each alias in the buffer is a `u64` key, a
    /// `u8` length and the UTF-16 text. In low memory mode the aliases go into the array, not into the map.
    pub fn read_from_buffer(&mut self, buffer: Option<&[u8]>, alias_count: u64, low_memory: bool) -> bool {
        let Some(buffer) = buffer else {
            return false;
        };
        if alias_count == 0 {
            return false;
        }
        self.clear();
        if self.use_string_table {
            let table = self.string_table.get_or_insert_with(DrAliasStringTable::default);
            table.clear();
            return table.read_from_buffer(Some(buffer), alias_count);
        }
        let size = buffer.len();
        let mut offset = 0usize;
        if low_memory {
            // PARITY: the C++ casts the count to `int`.
            self.alloc_el_array(low_i32(alias_count));
        }
        let mut i = 0u32;
        while u64::from(i) < alias_count {
            // BUG(fixed): the 2019 build reads each part of the buffer before it checks the size. The lift checks
            // the size first.
            if offset + 8 > size {
                return false;
            }
            let key = read_u64(buffer, offset);
            offset += 8;
            let Some(&length) = buffer.get(offset) else {
                return false;
            };
            offset += 1;
            let length = usize::from(length);
            // BUG(fixed): the 2019 build copies up to 255 characters into a 201-character buffer (stack
            // overflow). The lift rejects a length above 200.
            if length > MAX_ALIAS_LEN {
                return false;
            }
            let Some(bytes) = buffer.get(offset..offset + 2 * length) else {
                return false;
            };
            let text: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            offset += 2 * length;
            let alias = CiString::from_c(&text);
            if low_memory {
                // ❓ The C++ writes `_elArray[i]` with no check. The port skips a missing entry.
                if let Some(slot) = self.el_array.get_mut(i as usize) {
                    slot.key = key;
                    slot.alias = alias;
                }
            } else {
                self.aliasmap.entry(alias).or_insert(key);
            }
            i = i.wrapping_add(1);
        }
        if low_memory {
            self.reconstructed = true;
        }
        true
    }
}

/// LIFT: the low 32 bits of `v` as `i32` (the C++ `(int)` cast).
fn low_i32(v: u64) -> i32 {
    let b = v.to_le_bytes();
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

impl DrAliasMap for DrAliasMapImpl {
    fn find(&self, alias: Option<&[u16]>) -> Option<u64> {
        DrAliasMapImpl::find(self, alias)
    }

    fn insert(&mut self, alias: Option<&[u16]>, key: u64) -> bool {
        DrAliasMapImpl::insert(self, alias, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    fn map_with(n: u64) -> DrAliasMapImpl {
        let mut m = DrAliasMapImpl::new();
        for i in 0..n {
            assert!(m.insert(Some(&utf16(&format!("alias{i}"))), i + 1));
        }
        m
    }

    fn alias_record(key: u64, text: &str) -> Vec<u8> {
        let units = utf16(text);
        let mut out = key.to_le_bytes().to_vec();
        out.push(u8::try_from(units.len()).unwrap_or(0));
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out
    }

    #[test]
    fn ci_compare_folds_case() {
        assert_eq!(ci_compare(&utf16("abc"), &utf16("ABD"), 2), 0);
        assert_eq!(ci_compare(&utf16("abc"), &utf16("ABD"), 3), -1);
        assert_eq!(ci_compare(&utf16("b"), &utf16("A"), 1), 1);
        assert_eq!(CiString(utf16("ab")).compare(&utf16("AB")), 0);
        assert_eq!(CiString(utf16("ab")).compare(&utf16("ABC")), -1);
        assert_eq!(CiString(utf16("abc")).compare(&utf16("AB\0x")), 1);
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
    fn insert_upper_and_find_no_case() {
        let mut m = DrAliasMapImpl::new();
        assert!(!m.insert(None, 1));
        assert!(m.insert(Some(&utf16("Npc:Goblin")), 7));
        assert!(!m.insert(Some(&utf16("NPC:GOBLIN")), 8), "same key, no case");
        assert_eq!(
            m.aliasmap.keys().next().map(|k| k.0.clone()),
            Some(utf16("NPC:GOBLIN"))
        );
        assert_eq!(m.find(Some(&utf16("npc:goblin"))), Some(7));
        assert_eq!(m.find(None), None);
        let long: String = "a".repeat(250);
        assert!(m.insert(Some(&utf16(&long)), 9));
        assert!(m.aliasmap.keys().any(|k| k.0.len() == 199));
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
        m.string_table = Some(DrAliasStringTable {
            el_count: 5,
            ..DrAliasStringTable::default()
        });
        assert_eq!(m.count(), 9, "no use flag");
        m.use_string_table = true;
        assert_eq!(m.count(), 5);
        m.string_table = None;
        assert_eq!(m.count(), 9, "null table");
    }

    #[test]
    fn clear_resets() {
        let mut m = map_with(2);
        m.reconstruct();
        m.clear();
        assert_eq!(m.count(), 0);
        assert!(m.el_array.is_empty() && !m.reconstructed);
    }

    #[test]
    fn reconstruct_sorts_and_binary_search() {
        let mut m = DrAliasMapImpl::new();
        m.insert(Some(&utf16("b")), 2);
        m.insert(Some(&utf16("a")), 1);
        m.insert(Some(&utf16("c")), 3);
        m.reconstruct();
        assert!(m.aliasmap.is_empty() && m.reconstructed);
        assert_eq!(m.count(), 3);
        assert_eq!(m.el_array[0].alias.0, utf16("A"));
        for (text, key) in [("a", 1), ("B", 2), ("c", 3)] {
            assert_eq!(m.find(Some(&utf16(text))), Some(key));
        }
        assert_eq!(m.find(Some(&utf16("d"))), None);
        // A second rebuild moves the array back through the map. A zero key is dropped.
        m.el_array[1].key = 0;
        m.reconstruct();
        assert_eq!(m.count(), 2);
    }

    #[test]
    fn reconstruct_builds_string_table() {
        let mut m = map_with(2);
        m.use_string_table = true;
        m.reconstruct();
        let table = m.string_table.clone().unwrap_or_default();
        assert_eq!(table.el_count, 2);
        assert_eq!(table.string_table, b"ALIAS0\0ALIAS1\0".to_vec());
        assert_eq!(table.string_table_size, 14);
        assert_eq!(m.find(Some(&utf16("alias1"))), Some(2));
    }

    #[test]
    fn string_table_build_rules() {
        let mut t = DrAliasStringTable::default();
        assert!(!t.build(&[], 0));
        let el = [AliasArrayElement {
            alias: CiString(utf16("x\u{d55c}")),
            key: 4,
        }];
        assert!(t.build(&el, 1));
        assert_eq!(t.string_table, b"x?\0".to_vec());
        assert_eq!(t.el_array[0], StringTableElement { key: 4, alias: 0 });
    }

    #[test]
    fn string_table_read_from_buffer() {
        let mut t = DrAliasStringTable::default();
        assert!(!t.read_from_buffer(None, 1));
        assert!(!t.read_from_buffer(Some(&[0; 8]), 0));
        assert!(!t.read_from_buffer(Some(&[1, 0]), 1));
        let mut buf = 1i32.to_le_bytes().to_vec();
        buf.extend_from_slice(&9u64.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&3i32.to_le_bytes());
        buf.extend_from_slice(b"AB\0");
        assert!(t.read_from_buffer(Some(&buf), 1));
        assert_eq!(t.count(), 1);
        assert_eq!(t.find(&utf16("ab")), Some(9));
        assert!(!t.read_from_buffer(Some(&buf[..buf.len() - 1]), 1), "short table");
        let mut neg = (-1i32).to_le_bytes().to_vec();
        neg.extend_from_slice(&[0; 8]);
        assert!(!t.read_from_buffer(Some(&neg), 1));
        assert_eq!(t.count(), -1, "the count stays as read");
    }

    #[test]
    fn read_from_buffer_map_and_low_memory() {
        let mut buf = alias_record(5, "Item:Sword");
        buf.extend(alias_record(6, "Item:Bow"));
        let mut m = DrAliasMapImpl::new();
        assert!(!m.read_from_buffer(None, 2, false));
        assert!(!m.read_from_buffer(Some(&buf), 0, false));
        assert!(m.read_from_buffer(Some(&buf), 2, false));
        assert_eq!(
            m.aliasmap.keys().next().map(|k| k.0.clone()),
            Some(utf16("Item:Bow")),
            "case stays"
        );
        assert_eq!(m.find(Some(&utf16("ITEM:SWORD"))), Some(5));
        assert!(!m.read_from_buffer(Some(&buf), 3, false), "short buffer");

        let mut low = DrAliasMapImpl::new();
        assert!(low.read_from_buffer(Some(&buf), 2, true));
        assert!(low.reconstructed);
        assert_eq!(low.count(), 2);
        assert_eq!(low.el_array[1].key, 6);

        let mut bad = 1u64.to_le_bytes().to_vec();
        bad.push(201);
        bad.extend(std::iter::repeat_n(0x41, 402));
        assert!(!m.read_from_buffer(Some(&bad), 1, false));
    }

    #[test]
    fn read_from_buffer_string_table() {
        let mut buf = 0i32.to_le_bytes().to_vec();
        buf.extend_from_slice(&0i32.to_le_bytes());
        let mut m = DrAliasMapImpl::new();
        m.use_string_table = true;
        assert!(m.read_from_buffer(Some(&buf), 1, false));
        assert_eq!(m.count(), 0);
        assert!(m.string_table.is_some());
    }

    #[test]
    fn subset_and_insert_into() {
        let tokenize = |alias: &[u16]| {
            let colon = alias.iter().position(|&c| c == u16::from(b':'))?;
            Some(alias[..colon].to_vec())
        };
        let mut small = DrAliasMapImpl::new();
        small.insert(Some(&utf16("npc:a")), 1);
        small.insert(Some(&utf16("item:b")), 2);
        let mut big = DrAliasMapImpl::new();
        assert!(!small.is_subset_of(None, &big, tokenize));
        assert!(!small.is_subset_of(Some(&utf16("npc")), &big, tokenize));
        small.insert_into(&mut big);
        assert_eq!(big.count(), 2);
        assert!(small.is_subset_of(Some(&utf16("NPC")), &big, tokenize));
        let mut other = DrAliasMapImpl::new();
        other.insert(Some(&utf16("npc:a")), 9);
        assert!(
            !small.is_subset_of(Some(&utf16("npc")), &other, tokenize),
            "key differs"
        );
        assert!(
            small.is_subset_of(Some(&utf16("zone")), &other, tokenize),
            "no alias of the table"
        );
    }
}
