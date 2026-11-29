//! `PropertyDb.cpp` (lift file `propertydb.cpp`): the SQL text buffer of the property save and the `WHERE` clause
//! of a sync define.

use crate::wide::wcslen;

/// PDB: `QueryString`. A growing wide text buffer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryString {
    // LIFT: `memsec` (+0x00) selects the C++ memory manager. Rust has one allocator, thus the port does not keep
    // it.
    /// PDB: `QueryString::query` (+0x08). `max` units with a 0 after the text. Empty is the null pointer.
    pub query: Vec<u16>,
    /// PDB: `QueryString::len` (+0x10). The text length in units.
    pub len: u64,
    /// PDB: `QueryString::max` (+0x18). The buffer size in units.
    pub max: u64,
}

/// LIFT: a `usize` as the C++ `unsigned long long`.
fn as_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl QueryString {
    /// LIFT: the inline `QueryString::Length`.
    pub fn length(&self) -> u64 {
        self.len
    }

    /// LIFT: the text up to the first 0.
    pub fn text(&self) -> &[u16] {
        &self.query[..wcslen(&self.query)]
    }

    /// PDB: `QueryString::Append` (GameDaemon 0x6ae400). The first buffer has 256 units. Each new buffer has 2
    /// times the units, until the text and its 0 fit.
    pub fn append(&mut self, s: &[u16]) {
        let length = as_u64(wcslen(s));
        while self.len + length + 1 > self.max {
            if self.max == 0 {
                self.max = 256;
                self.query = vec![0; 256];
            } else {
                self.max *= 2;
                self.query
                    .resize(usize::try_from(self.max).unwrap_or(usize::MAX), 0);
            }
        }
        // LIFT: `wcsncat` appends at the first 0 of the buffer, then writes a 0.
        let at = wcslen(&self.query);
        let n = usize::try_from(length).unwrap_or(0);
        if let Some(dst) = self.query.get_mut(at..at + n + 1) {
            dst[..n].copy_from_slice(&s[..n]);
            dst[n] = 0;
        }
        self.len += length;
    }
}

/// LIFT: the ASCII text `s` as wide units.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// PDB: `DbSyncDefine::MakeWhereClause` (GameDaemon 0x6ae310). It appends `" WHERE "` (an empty query) or
/// `" AND "`, then `name=value`. `field_name` is the `name` of the `Field::Def` (64 units at +6).
// LIFT: the C++ code does not use the `DbSyncDefine` object. It reads its registers as (query, field def, value).
// PARITY: a null query or field def logs "== CRASH == ASSERT CRASH" and the C++ stops the daemon (`MakeCrash`). The
// port logs the line and appends nothing.
pub fn make_where_clause(query: Option<&mut QueryString>, field_name: Option<&[u16]>, value: i64) {
    let (Some(query), Some(name)) = (query, field_name) else {
        tracing::error!("== CRASH == ASSERT CRASH");
        return;
    };
    let separator = if query.length() != 0 { " AND " } else { " WHERE " };
    query.append(&wide(separator));
    query.append(&name[..wcslen(name).min(64)]);
    query.append(&wide("="));
    query.append(&wide(&value.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    #[test]
    fn append_grows_by_two() {
        let mut q = QueryString::default();
        q.append(&utf16("ab"));
        assert_eq!((q.len, q.max, q.text()), (2, 256, &utf16("ab")[..]));
        let long = vec![u16::from(b'x'); 300];
        q.append(&long);
        assert_eq!((q.len, q.max), (302, 512));
        q.append(&[0, 5]);
        assert_eq!(q.len, 302);
        // The text with its 0 fits: 302 + 209 + 1 = 512.
        q.append(&vec![u16::from(b'y'); 209]);
        assert_eq!((q.len, q.max), (511, 512));
        q.append(&utf16("z"));
        assert_eq!((q.len, q.max), (512, 1024));
        assert_eq!(q.text().len(), 512);
    }

    #[test]
    fn where_clause() {
        let mut q = QueryString::default();
        make_where_clause(Some(&mut q), Some(&utf16("pc_id")), 42);
        make_where_clause(Some(&mut q), Some(&utf16("slot\0x")), -7);
        assert_eq!(q.text(), &utf16(" WHERE pc_id=42 AND slot=-7")[..]);
        make_where_clause(None, Some(&utf16("a")), 1);
        make_where_clause(Some(&mut q), None, 1);
        assert_eq!(q.len, 27);
    }
}
