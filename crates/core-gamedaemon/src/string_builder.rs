//! `StringBuilder.cpp` (lift file `stringbuilder.cpp`): the fixed buffer wide string builder.
//!
//! The C++ formats with `_vsnwprintf_s`. In Rust the caller gives `format_args!`; the builder counts UTF-16 units.

use std::fmt::Write as _;

/// PDB: `StringBuilderW`. The buffer has a fixed capacity in `wchar_t` units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StringBuilderW {
    /// PDB: `StringBuilderW::_str`. `None` is the null buffer. The vector length is `_capacity`.
    str: Option<Vec<u16>>,
    /// PDB: `StringBuilderW::_len`. The count of units before the terminator.
    len: usize,
}

impl StringBuilderW {
    /// LIFT: a builder with an own zeroed buffer of `capacity` units (`_delete = true` in the C++).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            str: Some(vec![0; capacity]),
            len: 0,
        }
    }

    /// LIFT: the text before the terminator.
    pub fn as_units(&self) -> &[u16] {
        match &self.str {
            Some(buf) => buf.get(..self.len).unwrap_or_default(),
            None => &[],
        }
    }

    /// PDB: `StringBuilderW::AppendFormat` (GameDaemon 0x69dd40).
    ///
    /// `_vsnwprintf_s(&_str[_len], _capacity - _len - 1, _TRUNCATE, ...)` writes at most
    /// `_capacity - _len - 2` units and a terminator. When the text is longer, it gives -1 and the C++ puts the
    /// terminator back at `_len`: the builder keeps the old text and gives `false`.
    pub fn append_format(&mut self, args: std::fmt::Arguments<'_>) -> bool {
        let Some(buf) = self.str.as_mut() else {
            return false;
        };
        // ❓ A buffer size of 0 (`_capacity - _len - 1 == 0`) calls the CRT invalid parameter handler. The port
        // gives `false` and keeps the text.
        let size = buf.len().saturating_sub(self.len).saturating_sub(1);
        let mut text = String::new();
        let units: Vec<u16> = match text.write_fmt(args) {
            Ok(()) => text.encode_utf16().collect(),
            Err(_) => return false,
        };
        if size == 0 || units.len() >= size {
            if let Some(end) = buf.get_mut(self.len) {
                *end = 0;
            }
            return false;
        }
        let end = self.len + units.len();
        if let Some(dst) = buf.get_mut(self.len..end) {
            dst.copy_from_slice(&units);
        }
        self.len = end;
        if let Some(term) = buf.get_mut(self.len) {
            *term = 0;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(b: &StringBuilderW) -> String {
        String::from_utf16_lossy(b.as_units())
    }

    #[test]
    fn append_format_null_buffer() {
        let mut b = StringBuilderW::default();
        assert!(!b.append_format(format_args!("x")));
    }

    #[test]
    fn append_format_appends() {
        let mut b = StringBuilderW::with_capacity(16);
        assert!(b.append_format(format_args!("ab{}", 1)));
        assert!(b.append_format(format_args!("-{}", "cd")));
        assert_eq!(text(&b), "ab1-cd");
    }

    #[test]
    fn append_format_truncate_keeps_old_text() {
        // Capacity 8: the first call has a buffer of 7 units, thus at most 6 units of text.
        let mut b = StringBuilderW::with_capacity(8);
        assert!(b.append_format(format_args!("123456")));
        assert_eq!(text(&b), "123456");
        let mut c = StringBuilderW::with_capacity(8);
        assert!(!c.append_format(format_args!("1234567")));
        assert_eq!(text(&c), "");
        assert!(!b.append_format(format_args!("x")), "size 1 leaves no room");
        assert_eq!(text(&b), "123456");
    }
}
