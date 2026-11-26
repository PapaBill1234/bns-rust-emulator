//! The loader of the banned word filter data.
//!
//! C++ source: `External/BannedWordFilter/BannedWordFilterLoader.{h,cpp}` (LobbyDaemon PDB).
//!
//! The filter file is text. Each line is one record of a trie:
//!
//! ```text
//! <ch> <offset> <count> <level>
//! ```
//!
//! | Field | Content |
//! | --- | --- |
//! | `ch` | The character code (decimal, UTF-16 unit). |
//! | `offset`, `count` | The range of the child records. Record 0: `offset` is the count of root records. |
//! | `level` | The match mode as text. See [`level_from_text`]. |

/// One record of the filter trie.
///
/// PDB: `FilterRec` (sizeof 10: `ch`, `offset`, `count`, `level[3]`).
///
/// // BUG(fixed): the C++ loader sets only `level[0]` and copies 2
/// // uninitialized bytes. No code reads them. Fix: `level` is one byte.
/// // Client sees: same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilterRec {
    /// The character of this trie node, in normalized form.
    pub ch: u16,
    /// The index of the first child record.
    pub offset: u16,
    /// The count of child records.
    pub count: u16,
    /// The match mode, 0..=4. See [`level`].
    pub level: u8,
}

/// The match modes of a record.
// LIFT: names. The PDB has no names for the modes 0..4 (`addFilterName`, `ConstFilterName` 0x119870).
// ❓ The names give the behaviour of `ConstFilterName`. The original names are not known.
pub mod level {
    /// File text `N` and unknown text. No word ends at this record.
    pub const NONE: u8 = 0;
    /// File text `AD`. A word ends here if the match has no space in it.
    pub const NO_SPACE: u8 = 1;
    /// File text `AN`. A word ends here.
    pub const ALWAYS: u8 = 2;
    /// File text `S`, and `A` + other. As [`NO_SPACE`], and the match must start at the start of a word.
    pub const START_OF_WORD: u8 = 3;
    /// File text `W`. As [`START_OF_WORD`], and the match must end at the end of a word.
    pub const WHOLE_WORD: u8 = 4;
}

/// Gives the match mode for the level text of a filter file line.
///
/// PDB: the `switch` of `BannedWordFilterLoader::addFilterName` (inlined in `LoadNameFilter`, 0x1191f0).
pub fn level_from_text(text: &[u8]) -> u8 {
    match (text.first(), text.get(1)) {
        (Some(b'A'), Some(b'D')) => level::NO_SPACE,
        (Some(b'A'), Some(b'N')) => level::ALWAYS,
        (Some(b'A'), _) | (Some(b'S'), _) => level::START_OF_WORD,
        (Some(b'W'), _) => level::WHOLE_WORD,
        _ => level::NONE,
    }
}

/// The filter data. PDB: `BannedWordFilterLoader` (`_chatFilter`, `_nameFilter`).
///
/// The C++ class is a global (`_instance`). The Rust value is owned by the caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BannedWordFilterLoader {
    /// PDB: `_nameFilter`.
    pub name_filter: Vec<FilterRec>,
    /// PDB: `_chatFilter`. No lifted code fills it (`LoadChatFilter` is not in the binary).
    pub chat_filter: Vec<FilterRec>,
}

// LIFT: helper. The C++ code uses `sscanf_s` ("%u %hu %hu %s").
/// A reader for the fields of one line, with the rules of `sscanf`.
struct Scan<'a>(&'a [u8]);

impl Scan<'_> {
    fn skip_space(&mut self) {
        while let Some((c, rest)) = self.0.split_first() {
            if !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
                break;
            }
            self.0 = rest;
        }
    }

    /// `%u` and `%hu`: optional sign, then decimal digits. The value is cut to 16 bits.
    fn unsigned(&mut self) -> Option<u16> {
        self.skip_space();
        let negative = match self.0.split_first() {
            Some((b'-', rest)) => {
                self.0 = rest;
                true
            }
            Some((b'+', rest)) => {
                self.0 = rest;
                false
            }
            _ => false,
        };
        let mut value: u32 = 0;
        let mut digits = 0;
        while let Some((c, rest)) = self.0.split_first() {
            if !c.is_ascii_digit() {
                break;
            }
            value = value.wrapping_mul(10).wrapping_add(u32::from(c - b'0'));
            digits += 1;
            self.0 = rest;
        }
        if digits == 0 {
            return None;
        }
        if negative {
            value = value.wrapping_neg();
        }
        // PARITY: the C++ code reads only the low 16 bits of each number.
        u16::try_from(value & 0xFFFF).ok()
    }

    /// `%s` with a buffer of 16 bytes: 1 to 15 characters that are not space.
    fn token(&mut self) -> Option<&[u8]> {
        self.skip_space();
        let end = self
            .0
            .iter()
            .position(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C))
            .unwrap_or(self.0.len());
        let (token, rest) = self.0.split_at_checked(end)?;
        self.0 = rest;
        // `sscanf_s` fails if the text and its zero do not fit in the buffer.
        (1..16).contains(&token.len()).then_some(token)
    }
}

impl BannedWordFilterLoader {
    /// PDB: `BannedWordFilterLoader::InitBannedWordFilterLoader` (0x119170).
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the record of one line. A line that does not have the 4 fields is ignored.
    ///
    /// PDB: `BannedWordFilterLoader::addFilterName` (inlined in `LoadNameFilter`, 0x1191f0).
    ///
    /// // BUG(fixed): the C++ code reads `ch` with "%u" into a 16-bit
    /// // variable (the stack slot has 4 bytes). Fix: the value is cut to 16
    /// // bits, which is what the C++ code reads back. Client sees: same.
    fn add_filter_name(&mut self, line: &[u8]) {
        let mut scan = Scan(line);
        let (Some(ch), Some(offset), Some(count)) = (scan.unsigned(), scan.unsigned(), scan.unsigned())
        else {
            return;
        };
        let Some(text) = scan.token() else {
            return;
        };
        self.name_filter.push(FilterRec {
            ch,
            offset,
            count,
            level: level_from_text(text),
        });
    }

    /// Reads the text of a name filter file and adds its records. The text stops at the first
    /// zero byte, as a C string does.
    ///
    /// PDB: `BannedWordFilterLoader::LoadNameFilter` (0x1191f0). The C++
    /// function gets the buffer of `CreateFileBuffer` (0x119430). In Rust the
    /// host reads the file. A file that does not open gives `false` in C++:
    /// the host must do the same.
    pub fn load_name_filter(&mut self, file_buffer: &[u8]) -> bool {
        let text = file_buffer.split(|c| *c == 0).next().unwrap_or(&[]);
        for line in text.split(|c| *c == b'\n').filter(|line| !line.is_empty()) {
            self.add_filter_name(line);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn load_name_filter_reads_lines() {
        let mut loader = BannedWordFilterLoader::new();
        assert!(loader.load_name_filter(
            b"0 3 0 N\r\n97 3 1 AD\n\n  98\t4 2 AN\n99 0 0 AX\n100 0 0 S\n101 0 0 W\n102 0 0 Q\n"
        ));
        let rec = |ch, offset, count, level| FilterRec {
            ch,
            offset,
            count,
            level,
        };
        assert_eq!(
            loader.name_filter,
            [
                rec(0, 3, 0, level::NONE),
                rec(97, 3, 1, level::NO_SPACE),
                rec(98, 4, 2, level::ALWAYS),
                rec(99, 0, 0, level::START_OF_WORD),
                rec(100, 0, 0, level::START_OF_WORD),
                rec(101, 0, 0, level::WHOLE_WORD),
                rec(102, 0, 0, level::NONE),
            ]
        );
    }

    #[test]
    fn add_filter_name_ignores_bad_lines() {
        let mut loader = BannedWordFilterLoader::new();
        for line in [
            "",
            "1 2 3",
            "x 2 3 N",
            "1 2 N",
            "1 2 3 ",
            "1 2 3 ABCDEFGHIJKLMNOP",
        ] {
            loader.add_filter_name(line.as_bytes());
        }
        assert!(loader.name_filter.is_empty());
        // The rules of sscanf: a number ends at the first character that is not a digit.
        loader.add_filter_name(b"65537 +2 3W rest");
        // 15 characters fit in the buffer of 16.
        loader.add_filter_name(b"-1 70000 3 ABCDEFGHIJKLMNO");
        assert_eq!(
            loader.name_filter,
            [
                FilterRec {
                    ch: 1,
                    offset: 2,
                    count: 3,
                    level: level::WHOLE_WORD
                },
                FilterRec {
                    ch: 0xFFFF,
                    offset: 4464,
                    count: 3,
                    level: level::START_OF_WORD
                },
            ]
        );
    }

    #[test]
    fn load_name_filter_stops_at_zero() {
        let mut loader = BannedWordFilterLoader::new();
        assert!(loader.load_name_filter(b"1 2 3 N\n\x004 5 6 N\n"));
        assert_eq!(loader.name_filter.len(), 1);
    }

    proptest! {
        #[test]
        fn load_name_filter_never_panics_on_random_input(text in prop::collection::vec(any::<u8>(), 0..300)) {
            let mut loader = BannedWordFilterLoader::new();
            prop_assert!(loader.load_name_filter(&text));
        }
    }
}
