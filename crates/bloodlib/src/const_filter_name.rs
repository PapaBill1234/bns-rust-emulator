//! The name filter: it finds banned words in a name.
//!
//! C++ source: `External/BannedWordFilter/ConstFilterName.cpp` (LobbyDaemon PDB).

use crate::banned_word_filter_loader::{FilterRec, level};

/// PDB: `s_halfKatakana2Hiragana` (static local of `StrNormalize`, rva 0x208a10).
/// Index: half-width katakana (U+FF66..U+FF9F) - U+FF66. Value: hiragana - U+3041.
const HALF_KATAKANA_2_HIRAGANA: [u8; 58] = [
    0x51, 0x00, 0x02, 0x04, 0x06, 0x08, 0x42, 0x44, 0x46, 0x22, 0x5b, 0x01, 0x03, 0x05, 0x07, 0x09, 0x0a,
    0x0c, 0x0e, 0x10, 0x12, 0x14, 0x16, 0x18, 0x1a, 0x1c, 0x1e, 0x20, 0x22, 0x25, 0x27, 0x29, 0x2a, 0x2b,
    0x2c, 0x2d, 0x2e, 0x31, 0x34, 0x37, 0x3a, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x45, 0x47, 0x48, 0x49,
    0x4a, 0x4b, 0x4c, 0x4e, 0x52, 0x5a, 0x5b,
];
/// PDB: `NORM_HALF_KATAKANA_BASE`.
const NORM_HALF_KATAKANA_BASE: u16 = 0xFF66;
/// PDB: `NORM_HALF_KATAKANA_MAX`.
const NORM_HALF_KATAKANA_MAX: u16 = 0xFF9F;
/// PDB: `NORM_KATAKANA_BASE`.
const NORM_KATAKANA_BASE: u16 = 0x30A1;
/// PDB: `NORM_KATAKANA_MAX`.
const NORM_KATAKANA_MAX: u16 = 0x30F6;
const SPACE: u16 = 0x20;
const STAR: u16 = 0x2A;

// LIFT: name. The body of the loop of `StrNormalize` (0x119770).
/// Gives the normalized form of one character.
///
/// | Input | Output |
/// | --- | --- |
/// | Full-width ASCII U+FF01..U+FF5E | ASCII, then the rules below |
/// | `A`..`Z` | `a`..`z` |
/// | ASCII and Latin-1 punctuation (U+0020..U+00BF, not digits or letters) | space |
/// | U+3000..U+301F, U+2010..U+2670, U+FF61..U+FF65 | space |
/// | Katakana U+30A1..U+30F6 | hiragana |
/// | Half-width katakana U+FF66..U+FF9F | hiragana |
pub fn normalize_char(ch: u16) -> u16 {
    let ch = if (0xFF01..=0xFF5E).contains(&ch) {
        ch - 0xFEE0
    } else {
        ch
    };
    match ch {
        0x41..=0x5A => ch + 0x20,
        0x20..=0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0xBF => SPACE,
        0x3000..=0x301F | 0x2010..=0x2670 | 0xFF61..=0xFF65 => SPACE,
        NORM_KATAKANA_BASE..=NORM_KATAKANA_MAX => ch - 0x60,
        NORM_HALF_KATAKANA_BASE..=NORM_HALF_KATAKANA_MAX => {
            let index = usize::from(ch - NORM_HALF_KATAKANA_BASE);
            HALF_KATAKANA_2_HIRAGANA
                .get(index)
                .map_or(ch, |v| u16::from(*v) + 0x3041)
        }
        _ => ch,
    }
}

/// Writes the normalized form of `src` and a zero to `dst`. `src` stops at its first zero.
///
/// PDB: `StrNormalize` (file static, 0x119770).
pub fn str_normalize(dst: &mut Vec<u16>, src: &[u16]) {
    dst.clear();
    dst.extend(src.iter().take_while(|c| **c != 0).map(|c| normalize_char(*c)));
    dst.push(0);
}

/// One match that is in progress. PDB: `ConstFilterName::__l4::State`.
#[derive(Clone, Copy, Default)]
struct State {
    /// The position of the first character of the match. `None`: the state is not in use.
    start: Option<usize>,
    /// The position after the last character of the longest word found.
    term: Option<usize>,
    /// The count of the child records of the last record.
    count: usize,
    /// The index of the first child record.
    offset: usize,
    start_of_word: bool,
}

/// The number of matches that can be in progress. A match of more characters loses its state.
// LIFT: name. `_countof(state)` in 0x119870.
const STATE_COUNT: usize = 26;

// LIFT: helper. An inlined binary search of 0x119870 with no name in the PDB.
/// Finds the record with the character `ch` in `list[offset..offset + count]`.
///
/// // BUG(fixed): 0x119870 does not check `offset + count` against the size
/// // of the list. Fix: the range is cut to the list. Client sees: same (a
/// // correct filter file has no such range).
fn find_child(list: &[FilterRec], offset: usize, count: usize, ch: u16) -> Option<&FilterRec> {
    let children = list.get(offset..)?;
    let children = children.get(..count).unwrap_or(children);
    // PARITY: the records of a range are in the order of `ch`. The C++ code does a lower bound search.
    let found = children.partition_point(|rec| rec.ch < ch);
    children.get(found).filter(|rec| rec.ch == ch)
}

/// Replaces each character of a banned word in `name` with `*` (spaces stay). Gives `true` if it
/// replaced a character. `name` has no zero at its end: a zero in it ends the name.
///
/// PDB: `ConstFilterName` (0x119870). The C++ function reads the global
/// `BannedWordFilterLoader::_nameFilter`. Here it is the `filters` argument.
/// `normalized` is work memory: the caller can keep it to prevent an allocation.
///
/// The filter is a trie. Record 0 gives the count of root records in its
/// `offset`. A match starts at each character that is not a space. A match
/// goes on while a child record has the next character. When it stops, the
/// characters up to the last word end become `*`.
pub fn const_filter_name(filters: &[FilterRec], name: &mut [u16], normalized: &mut Vec<u16>) -> bool {
    let Some(first) = filters.first() else {
        return false;
    };
    let root_count = usize::from(first.offset);
    str_normalize(normalized, name);
    // The length without the zero. A zero in `name` makes it shorter than `name.len()`.
    let len = normalized.len().saturating_sub(1);
    if len == 0 {
        return false;
    }

    let mut filtered = false;
    let mut state = [State::default(); STATE_COUNT];
    let mut index = 0;
    let mut start_of_word = true;

    // The loop includes the zero at the end: it stops each match that is in progress.
    for (pos, &ch) in normalized.iter().enumerate() {
        if ch == SPACE {
            start_of_word = true;
            continue;
        }

        // Start a new match at this position.
        // PARITY: 0x119870 has 26 states in a ring. A match of more than 26 characters that
        // are not spaces loses its state, and its word is not replaced.
        if let Some(s) = state.get_mut(index) {
            *s = State {
                start: Some(pos),
                term: None,
                count: root_count,
                offset: 0,
                start_of_word,
            };
        }
        index = (index + 1) % STATE_COUNT;

        for s in &mut state {
            let Some(start) = s.start else {
                continue;
            };
            match find_child(filters, s.offset, s.count, ch) {
                None => {
                    // The match stops here. Replace the part up to the last word end.
                    if let Some(term) = s.term {
                        // BUG(fixed): 0x119870 can replace the zero at the end if a record has
                        // the character 0. Fix: the range stops at the end of the name.
                        // Client sees: same.
                        let range = start..term.min(len);
                        let source = normalized.get(range.clone()).unwrap_or(&[]);
                        let target = name.get_mut(range).unwrap_or(&mut []);
                        for (dst, _) in target.iter_mut().zip(source).filter(|(_, p)| **p != SPACE) {
                            *dst = STAR;
                            filtered = true;
                        }
                    }
                    s.start = None;
                }
                Some(rec) => {
                    s.count = usize::from(rec.count);
                    s.offset = usize::from(rec.offset);

                    // PARITY: the modes include the checks of the modes below them (C++ `switch`
                    // with no `break`: 4 -> 3 -> 1 -> 2).
                    let mode = rec.level;
                    // BUG(fixed): 0x119870 reads `pos[1]` after the zero at the end. Fix: no
                    // next character is a word end. Client sees: same.
                    let next = normalized.get(pos + 1).copied().unwrap_or(0);
                    let word_end = mode != level::WHOLE_WORD || next == 0 || next == SPACE;
                    let word_start =
                        !matches!(mode, level::WHOLE_WORD | level::START_OF_WORD) || s.start_of_word;
                    let no_space =
                        mode == level::ALWAYS || !normalized.get(start..pos).unwrap_or(&[]).contains(&SPACE);
                    if (level::NO_SPACE..=level::WHOLE_WORD).contains(&mode)
                        && word_end
                        && word_start
                        && no_space
                    {
                        s.term = Some(pos + 1);
                    }
                }
            }
        }

        if ch == 0 {
            break;
        }
        start_of_word = false;
    }
    filtered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::banned_word_filter_loader::BannedWordFilterLoader;
    use proptest::prelude::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// A filter with the words: "bad" (no space), "bid" (always), "ok" (start of word),
    /// "sun" (whole word), "かな" (no space). Record 0 gives 5 root records (0, b, o, s, か).
    fn filters() -> Vec<FilterRec> {
        let text = "\
0 5 0 N
98 5 2 N
111 8 1 N
115 9 1 N
12363 11 1 N
97 7 1 N
105 12 1 N
100 0 0 AD
107 0 0 S
117 10 1 N
110 0 0 W
12394 0 0 AD
100 0 0 AN
";
        let mut loader = BannedWordFilterLoader::new();
        loader.load_name_filter(text.as_bytes());
        loader.name_filter
    }

    fn run(filters: &[FilterRec], name: &str) -> (bool, String) {
        let mut name = utf16(name);
        let filtered = const_filter_name(filters, &mut name, &mut Vec::new());
        (filtered, String::from_utf16_lossy(&name))
    }

    #[test]
    fn str_normalize_ranges() {
        let mut out = Vec::new();
        str_normalize(&mut out, &utf16("AbZ09_-ＡｚカｶﾞヶァＺ　☆é"));
        let expected = utf16("abz09  azかか\u{309B}\u{3096}ぁz  é");
        assert_eq!(out.split_last().unwrap().1, expected.as_slice());
        assert_eq!(out.last(), Some(&0));
        // The limits of each range.
        for (input, output) in [
            (0x1Fu16, 0x1Fu16),
            (0x20, 0x20),
            (0x2F, 0x20),
            (0x30, 0x30),
            (0x39, 0x39),
            (0x3A, 0x20),
            (0x40, 0x20),
            (0x41, 0x61),
            (0x5A, 0x7A),
            (0x5B, 0x20),
            (0x60, 0x20),
            (0x61, 0x61),
            (0x7A, 0x7A),
            (0x7B, 0x20),
            (0xBF, 0x20),
            (0xC0, 0xC0),
            (0x200F, 0x200F),
            (0x2010, 0x20),
            (0x2670, 0x20),
            (0x2671, 0x2671),
            (0x3000, 0x20),
            (0x301F, 0x20),
            (0x3020, 0x3020),
            (0x30A0, 0x30A0),
            (0x30A1, 0x3041),
            (0x30F6, 0x3096),
            (0x30F7, 0x30F7),
            (0xFF01, 0x20),
            (0xFF10, 0x30),
            (0xFF21, 0x61),
            (0xFF5E, 0x20),
            (0xFF5F, 0xFF5F),
            (0xFF61, 0x20),
            (0xFF65, 0x20),
            (0xFF66, 0x3092),
            (0xFF9F, 0x309C),
            (0xFFA0, 0xFFA0),
        ] {
            assert_eq!(normalize_char(input), output, "U+{input:04X}");
        }
        // The text stops at a zero.
        str_normalize(&mut out, &[0x41, 0, 0x42]);
        assert_eq!(out, [0x61, 0]);
    }

    #[test]
    fn const_filter_name_modes() {
        let f = filters();
        // No space mode: the word is found in each position, in each case form.
        assert_eq!(run(&f, "bad"), (true, "***".into()));
        assert_eq!(run(&f, "xBaDx"), (true, "x***x".into()));
        assert_eq!(run(&f, "ＢＡＤ"), (true, "***".into()));
        assert_eq!(run(&f, "ba"), (false, "ba".into()));
        assert_eq!(run(&f, "bud"), (false, "bud".into()));
        // A space in the name does not stop a match. The no space mode then refuses the word.
        assert_eq!(run(&f, "b a d"), (false, "b a d".into()));
        // Always mode: the spaces in the word stay. Punctuation is a space.
        assert_eq!(run(&f, "bid"), (true, "***".into()));
        assert_eq!(run(&f, "ab i d"), (true, "a* * *".into()));
        assert_eq!(run(&f, "b-i_d"), (true, "*-*_*".into()));
        // Start of word mode.
        assert_eq!(run(&f, "ok"), (true, "**".into()));
        assert_eq!(run(&f, "x oky"), (true, "x **y".into()));
        assert_eq!(run(&f, "look"), (false, "look".into()));
        // Whole word mode.
        assert_eq!(run(&f, "sun"), (true, "***".into()));
        assert_eq!(run(&f, "a sun!"), (true, "a ***!".into()));
        assert_eq!(run(&f, "sunny"), (false, "sunny".into()));
        assert_eq!(run(&f, "asun"), (false, "asun".into()));
        // Katakana and half-width katakana match the hiragana word.
        assert_eq!(run(&f, "かな"), (true, "**".into()));
        assert_eq!(run(&f, "xカナx"), (true, "x**x".into()));
        assert_eq!(run(&f, "ｶﾅ"), (true, "**".into()));
        // Two words in one name.
        assert_eq!(run(&f, "bad sun"), (true, "*** ***".into()));
    }

    #[test]
    fn const_filter_name_empty_input() {
        let f = filters();
        assert_eq!(run(&[], "bad"), (false, "bad".into()));
        assert_eq!(run(&f, ""), (false, String::new()));
        // A zero ends the name.
        let mut name = vec![0, 0x62, 0x61, 0x64];
        assert!(!const_filter_name(&f, &mut name, &mut Vec::new()));
        let mut name = vec![0x62, 0x61, 0x64, 0, 0x62, 0x61, 0x64];
        assert!(const_filter_name(&f, &mut name, &mut Vec::new()));
        assert_eq!(name, [0x2A, 0x2A, 0x2A, 0, 0x62, 0x61, 0x64]);
    }

    #[test]
    fn const_filter_name_bad_filter_data() {
        // A child range that is not in the list, and a record with the character 0 that ends a word.
        let bad = [
            FilterRec {
                ch: 0,
                offset: 2,
                count: 9,
                level: level::ALWAYS,
            },
            FilterRec {
                ch: 0x61,
                offset: 1,
                count: 500,
                level: level::ALWAYS,
            },
            FilterRec {
                ch: 0x62,
                offset: 60000,
                count: 60000,
                level: level::WHOLE_WORD,
            },
        ];
        assert_eq!(run(&bad, "aab"), (true, "***".into()));
    }

    proptest! {
        #[test]
        fn const_filter_name_never_panics_on_random_input(
            recs in prop::collection::vec((0u16..130, any::<u16>(), any::<u16>(), 0u8..6), 0..40),
            small in prop::collection::vec((0u16..130, 0u16..40, 0u16..40, 0u8..6), 0..40),
            name in prop::collection::vec(prop_oneof![0x20u16..0x80, any::<u16>()], 0..80),
        ) {
            for list in [recs, small] {
                let filters: Vec<FilterRec> =
                    list.into_iter().map(|(ch, offset, count, level)| FilterRec { ch, offset, count, level }).collect();
                let mut text = name.clone();
                let filtered = const_filter_name(&filters, &mut text, &mut Vec::new());
                // Only `*` is written, and only if the result is true.
                let changed = text.iter().zip(&name).filter(|(a, b)| a != b).count();
                prop_assert!(text.iter().zip(&name).all(|(a, b)| a == b || *a == 0x2A));
                prop_assert!(filtered || changed == 0);
            }
        }
    }
}
