//! The name rules. C++ file: `RuleSet.cpp`.

use crate::lobby_locale::{LanguageType, LobbyLocale, LobbyLocaleSet};

/// PDB: `RuleSet::CheckNameResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckNameResult(pub i32);

impl CheckNameResult {
    /// PDB: `CHECKNAME_OK`.
    pub const CHECKNAME_OK: Self = Self(0);
    /// PDB: `CHECKNAME_UNKNOWN`.
    pub const CHECKNAME_UNKNOWN: Self = Self(1);
    /// PDB: `CHECKNAME_SYSTEM_ERROR`.
    pub const CHECKNAME_SYSTEM_ERROR: Self = Self(2);
    /// PDB: `CHECKNAME_INVALID_PARAMTER` (the PDB spelling).
    pub const CHECKNAME_INVALID_PARAMTER: Self = Self(3);
    /// PDB: `CHECKNAME_TOO_SHORT`.
    pub const CHECKNAME_TOO_SHORT: Self = Self(4);
    /// PDB: `CHECKNAME_TOO_LONG`.
    pub const CHECKNAME_TOO_LONG: Self = Self(5);
    /// PDB: `CHECKNAME_NOT_ALLOWED`.
    pub const CHECKNAME_NOT_ALLOWED: Self = Self(6);
    /// PDB: `CHECKNAME_SIDE_SPACE`.
    pub const CHECKNAME_SIDE_SPACE: Self = Self(7);
    /// PDB: `CHECKNAME_DOUBLE_SPACE`.
    pub const CHECKNAME_DOUBLE_SPACE: Self = Self(8);
    /// PDB: `CHECKNAME_SPACE_OVERFLOW`.
    pub const CHECKNAME_SPACE_OVERFLOW: Self = Self(9);
    /// PDB: `CHECKNAME_SENTENCE_CASE`.
    pub const CHECKNAME_SENTENCE_CASE: Self = Self(10);
    /// PDB: `CHECKNAME_MULTILINGUAL`.
    pub const CHECKNAME_MULTILINGUAL: Self = Self(11);
    /// PDB: `CHECKNAME_FORBIDDEN`.
    pub const CHECKNAME_FORBIDDEN: Self = Self(12);
    /// PDB: `CHECKNAME_SIDE_SPECIAL_CHAR`.
    pub const CHECKNAME_SIDE_SPECIAL_CHAR: Self = Self(13);
    /// PDB: `CHECKNAME_DOUBLE_SPECIAL_CHAR`.
    pub const CHECKNAME_DOUBLE_SPECIAL_CHAR: Self = Self(14);
    /// PDB: `CHECKNAME_SPECIAL_CHAR_OVERFLOW`.
    pub const CHECKNAME_SPECIAL_CHAR_OVERFLOW: Self = Self(15);
}

/// PDB: `LobbyDaemon::BannedWordFilterResult` values. `LobbyDaemon::FilterBannedWord` gives them.
///
/// [`RuleSet::check_name`] takes the filter as a function that gives the C++ value: the callers give
/// [`crate::banned_word::filter_banned_word`] with [`crate::banned_word::BannedWordFilterResult::code`].
pub mod banned_word_filter_result {
    /// PDB: `SWF_OK`.
    pub const SWF_OK: i32 = 0;
    /// PDB: `SWF_ERROR`.
    pub const SWF_ERROR: i32 = 1;
    /// PDB: `SWF_INVALID_PARAMETER`.
    pub const SWF_INVALID_PARAMETER: i32 = 2;
    /// PDB: `SWF_FORBIDDEN`.
    pub const SWF_FORBIDDEN: i32 = 3;
}

/// PDB: `JapaneseSpecialCharRule`.
#[derive(Clone, Copy, Debug)]
struct JapaneseSpecialCharRule {
    /// PDB: `ch`.
    ch: u16,
    /// PDB: `amount`.
    amount: i32,
    /// PDB: `onlyInfix`.
    only_infix: bool,
    /// PDB: `iterative`.
    iterative: bool,
}

/// PDB: `japanSpecialCharRuleList` (LobbyDaemon .data 0003:2640). Values from the 2019 + PDB exe.
const JAPAN_SPECIAL_CHAR_RULE_LIST: [JapaneseSpecialCharRule; 3] = [
    JapaneseSpecialCharRule {
        ch: 0x30fb,
        amount: 2,
        only_infix: false,
        iterative: false,
    },
    JapaneseSpecialCharRule {
        ch: 0x3005,
        amount: 2,
        only_infix: false,
        iterative: false,
    },
    JapaneseSpecialCharRule {
        ch: 0x30fc,
        amount: 2,
        only_infix: false,
        iterative: false,
    },
];

/// PDB: `RuleSet`. It has only the static `CheckName`.
#[derive(Clone, Copy, Debug)]
pub struct RuleSet;

impl RuleSet {
    /// PDB: `RuleSet::CheckName` (LobbyDaemon 0x6bfc0).
    ///
    /// `name` ends at its first zero unit, as with `wcslen`. `filter_banned_word` is
    /// `LobbyDaemon::FilterBannedWord`: it gets the name without its spaces and gives a
    /// [`banned_word_filter_result`] value.
    #[expect(clippy::too_many_arguments, reason = "the C++ signature")]
    pub fn check_name(
        lcset: &LobbyLocaleSet,
        name: &[u16],
        allowed_min_length: i32,
        allowed_max_length: i32,
        allow_space_amount: i32,
        enable_numeric: bool,
        force_sentence_case: bool,
        enable_multilingual: bool,
        forbidden_characters: Option<&[u16]>,
        filter_banned_word: impl FnOnce(&[u16]) -> i32,
    ) -> CheckNameResult {
        use banned_word_filter_result::{SWF_FORBIDDEN, SWF_INVALID_PARAMETER, SWF_OK};

        let name = &name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())];
        let mut length = i32::try_from(name.len()).unwrap_or(i32::MAX);
        if lcset.has(LanguageType::LANGUAGE_THAI) || lcset.has(LanguageType::LANGUAGE_VIETNAMESE) {
            let cell_length = LobbyLocale::get_string_length_with_cell_combination(name);
            if cell_length != 0 {
                length = cell_length;
            }
        }
        if length < allowed_min_length {
            return CheckNameResult::CHECKNAME_TOO_SHORT;
        }
        if length > allowed_max_length {
            return CheckNameResult::CHECKNAME_TOO_LONG;
        }

        if force_sentence_case && !LobbyLocale::is_sentence_case(name) {
            return CheckNameResult::CHECKNAME_SENTENCE_CASE;
        }
        if !enable_multilingual && !LobbyLocale::is_monolingual_string(name, lcset) {
            return CheckNameResult::CHECKNAME_MULTILINGUAL;
        }

        let last = name.len().wrapping_sub(1);
        let mut space_amount = 0;
        let mut continuous_space = 0;
        let mut japanese_special_character_count = [0_i32; 3];
        let mut prev = 0_u16;
        let mut word = Vec::with_capacity(name.len());
        for (i, &ch) in name.iter().enumerate() {
            let allowed = lcset
                .locales
                .iter()
                .flatten()
                .any(|l| l.is_allowed_char(ch, enable_numeric, forbidden_characters));
            if allowed {
                continuous_space = 0;
            } else if ch == u16::from(b' ') {
                continuous_space += 1;
                space_amount += 1;
                if space_amount > allow_space_amount {
                    return CheckNameResult::CHECKNAME_SPACE_OVERFLOW;
                }
                if i == 0 || i == last {
                    return CheckNameResult::CHECKNAME_SIDE_SPACE;
                }
                if continuous_space > 1 {
                    return CheckNameResult::CHECKNAME_DOUBLE_SPACE;
                }
                prev = ch;
                continue;
            } else {
                let rule = if lcset.has(LanguageType::LANGUAGE_JAPANESE) {
                    JAPAN_SPECIAL_CHAR_RULE_LIST.iter().position(|r| r.ch == ch)
                } else {
                    None
                };
                let Some(rule) = rule else {
                    return CheckNameResult::CHECKNAME_NOT_ALLOWED;
                };
                let spec = JAPAN_SPECIAL_CHAR_RULE_LIST[rule];
                japanese_special_character_count[rule] += 1;
                if japanese_special_character_count[rule] > spec.amount {
                    return CheckNameResult::CHECKNAME_SPECIAL_CHAR_OVERFLOW;
                }
                if spec.only_infix && (i == 0 || i == last) {
                    return CheckNameResult::CHECKNAME_SIDE_SPECIAL_CHAR;
                }
                if !spec.iterative && ch == prev {
                    return CheckNameResult::CHECKNAME_DOUBLE_SPECIAL_CHAR;
                }
            }
            word.push(ch);
            prev = ch;
        }

        match filter_banned_word(&word) {
            SWF_OK => CheckNameResult::CHECKNAME_OK,
            SWF_INVALID_PARAMETER => CheckNameResult::CHECKNAME_INVALID_PARAMTER,
            SWF_FORBIDDEN => CheckNameResult::CHECKNAME_FORBIDDEN,
            _ => CheckNameResult::CHECKNAME_SYSTEM_ERROR,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::banned_word_filter_result::{SWF_ERROR, SWF_FORBIDDEN, SWF_INVALID_PARAMETER, SWF_OK};
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn set(langs: &[LanguageType]) -> LobbyLocaleSet {
        let mut s = LobbyLocaleSet::default();
        for &l in langs {
            s.locales.push(LobbyLocale::create_locale(l));
            s.languages[usize::try_from(l.0).unwrap()] = true;
        }
        s
    }

    /// Checks `name` with min 2, max 8, one space, no digits, no sentence case, monolingual, and a filter that
    /// gives `swf`.
    fn check(lcset: &LobbyLocaleSet, name: &[u16], swf: i32) -> CheckNameResult {
        RuleSet::check_name(lcset, name, 2, 8, 1, false, false, false, None, |_| swf)
    }

    /// As [`check`], but multilingual names are allowed. The Japanese special characters have no language.
    fn check_multi(lcset: &LobbyLocaleSet, name: &[u16]) -> CheckNameResult {
        RuleSet::check_name(lcset, name, 2, 8, 1, false, false, true, None, |_| SWF_OK)
    }

    #[test]
    fn check_name_ok_gives_the_word_without_spaces() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        let mut seen = Vec::new();
        let r = RuleSet::check_name(&ko, &w("ab cd"), 2, 8, 1, false, false, false, None, |word| {
            seen = word.to_vec();
            SWF_OK
        });
        assert_eq!(r, CheckNameResult::CHECKNAME_OK);
        assert_eq!(seen, w("abcd"));
    }

    #[test]
    fn check_name_too_short_and_too_long() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        assert_eq!(check(&ko, &w("a"), SWF_OK), CheckNameResult::CHECKNAME_TOO_SHORT);
        assert_eq!(
            check(&ko, &w("abcdefghi"), SWF_OK),
            CheckNameResult::CHECKNAME_TOO_LONG
        );
        // The name ends at the first zero.
        assert_eq!(
            check(&ko, &[u16::from(b'a'), 0, 0x41, 0x41], SWF_OK),
            CheckNameResult::CHECKNAME_TOO_SHORT
        );
    }

    #[test]
    fn check_name_thai_counts_cells() {
        let th = set(&[LanguageType::LANGUAGE_THAI]);
        // Three units, but the tone mark joins the first cell: two cells.
        let name = [0x0e01, 0x0e48, 0x0e01];
        assert_eq!(
            RuleSet::check_name(&th, &name, 3, 8, 0, false, false, false, None, |_| SWF_OK),
            CheckNameResult::CHECKNAME_TOO_SHORT
        );
    }

    #[test]
    fn check_name_sentence_case() {
        let en = set(&[LanguageType::LANGUAGE_ENGLISH]);
        let r = RuleSet::check_name(&en, &w("abc"), 2, 8, 0, false, true, false, None, |_| SWF_OK);
        assert_eq!(r, CheckNameResult::CHECKNAME_SENTENCE_CASE);
    }

    #[test]
    fn check_name_multilingual() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        assert_eq!(
            check(&ko, &[0x61, 0xac00], SWF_OK),
            CheckNameResult::CHECKNAME_MULTILINGUAL
        );
        let r = RuleSet::check_name(&ko, &[0x61, 0xac00], 2, 8, 0, false, false, true, None, |_| {
            SWF_OK
        });
        assert_eq!(r, CheckNameResult::CHECKNAME_OK);
    }

    #[test]
    fn check_name_space_rules() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        assert_eq!(
            check(&ko, &w("a b c"), SWF_OK),
            CheckNameResult::CHECKNAME_SPACE_OVERFLOW
        );
        assert_eq!(
            check(&ko, &w(" ab"), SWF_OK),
            CheckNameResult::CHECKNAME_SIDE_SPACE
        );
        assert_eq!(
            check(&ko, &w("ab "), SWF_OK),
            CheckNameResult::CHECKNAME_SIDE_SPACE
        );
        let r = RuleSet::check_name(&ko, &w("a  b"), 2, 8, 2, false, false, false, None, |_| SWF_OK);
        assert_eq!(r, CheckNameResult::CHECKNAME_DOUBLE_SPACE);
    }

    #[test]
    fn check_name_not_allowed() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        assert_eq!(
            check(&ko, &w("ab1"), SWF_OK),
            CheckNameResult::CHECKNAME_NOT_ALLOWED
        );
        // The Japanese rules apply only with the Japanese locale.
        assert_eq!(
            check_multi(&ko, &[0x61, 0x30fb, 0x62]),
            CheckNameResult::CHECKNAME_NOT_ALLOWED
        );
        // A null locale entry allows nothing.
        let mut empty = set(&[]);
        empty.locales.push(None);
        let r = RuleSet::check_name(&empty, &w("ab"), 2, 8, 0, false, false, true, None, |_| SWF_OK);
        assert_eq!(r, CheckNameResult::CHECKNAME_NOT_ALLOWED);
    }

    #[test]
    fn check_name_japanese_special_chars() {
        let ja = set(&[LanguageType::LANGUAGE_JAPANESE]);
        let name = [0x30a2, 0x30fc, 0x30a2];
        assert_eq!(check_multi(&ja, &name), CheckNameResult::CHECKNAME_OK);
        let name = [0x30a2, 0x30fc, 0x30fc];
        assert_eq!(
            check_multi(&ja, &name),
            CheckNameResult::CHECKNAME_DOUBLE_SPECIAL_CHAR
        );
        let name = [0x30a2, 0x30fc, 0x30a2, 0x30fc, 0x30a2, 0x30fc];
        assert_eq!(
            check_multi(&ja, &name),
            CheckNameResult::CHECKNAME_SPECIAL_CHAR_OVERFLOW
        );
    }

    #[test]
    fn check_name_side_special_char_is_not_reachable() {
        // No rule in the list has `onlyInfix`, so a special character at the side is accepted.
        let ja = set(&[LanguageType::LANGUAGE_JAPANESE]);
        assert!(JAPAN_SPECIAL_CHAR_RULE_LIST.iter().all(|r| !r.only_infix));
        assert_eq!(check_multi(&ja, &[0x30fc, 0x30a2]), CheckNameResult::CHECKNAME_OK);
    }

    #[test]
    fn check_name_filter_results() {
        let ko = set(&[LanguageType::LANGUAGE_KOREAN]);
        assert_eq!(
            check(&ko, &w("ab"), SWF_INVALID_PARAMETER),
            CheckNameResult::CHECKNAME_INVALID_PARAMTER
        );
        assert_eq!(
            check(&ko, &w("ab"), SWF_FORBIDDEN),
            CheckNameResult::CHECKNAME_FORBIDDEN
        );
        assert_eq!(
            check(&ko, &w("ab"), SWF_ERROR),
            CheckNameResult::CHECKNAME_SYSTEM_ERROR
        );
    }
}
