//! `LobbyDaemon.cpp`: the banned word check of the names that a client gives.
//!
//! The callers (the character create and rename jobs) are not ported yet. The daemon load of the filter
//! (`LobbyDaemon::initialize`, 0x9b300) is not ported yet. So the check is a function that takes the filter.

use bloodlib::banned_word_filter_lib::BannedWordFilterLib;

/// PDB: `LobbyDaemon::BannedWordFilterResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannedWordFilterResult {
    /// PDB: `SWF_OK`.
    Ok = 0,
    /// PDB: `SWF_ERROR`.
    Error = 1,
    /// PDB: `SWF_INVALID_PARAMETER`.
    InvalidParameter = 2,
    /// PDB: `SWF_FORBIDDEN`.
    Forbidden = 3,
}

/// PDB: `LobbyDaemon::FilterBannedWord` (LobbyDaemon 0x9f240).
///
/// `filter` is `LobbyDaemon::_bannedWordFilter` (`None` = not loaded). `word` is UTF-16. A zero ends it.
// LIFT: the "[lobby], filter word fail;try fail" branch cannot occur. `BannedWordFilterLib::FilterName` fails only
// when the library is not initialized, and that state does not exist in Rust.
#[must_use]
pub fn filter_banned_word(filter: Option<&BannedWordFilterLib>, word: &[u16]) -> BannedWordFilterResult {
    let len = word.iter().position(|&c| c == 0).unwrap_or(word.len());
    let word = word.get(..len).unwrap_or_default();
    if word.is_empty() {
        return BannedWordFilterResult::InvalidParameter;
    }
    let Some(filter) = filter else {
        tracing::error!(
            word = %String::from_utf16_lossy(word),
            "[lobby], filter word fail;not ready"
        );
        return BannedWordFilterResult::Error;
    };
    if filter.filter_name(word) {
        tracing::debug!(
            name = %String::from_utf16_lossy(word),
            "[lobby], forbidden word"
        );
        return BannedWordFilterResult::Forbidden;
    }
    BannedWordFilterResult::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn filter() -> BannedWordFilterLib {
        let mut f = BannedWordFilterLib::initialize();
        assert!(f.load_name_filter_buffer(Some(b"0 2 0 N\n98 2 1 N\n97 3 1 N\n100 0 0 AD\n")));
        f
    }

    #[test]
    fn empty_word_is_invalid_parameter() {
        let f = filter();
        assert_eq!(
            filter_banned_word(Some(&f), &[]),
            BannedWordFilterResult::InvalidParameter
        );
        assert_eq!(
            filter_banned_word(Some(&f), &[0, 0x41]),
            BannedWordFilterResult::InvalidParameter
        );
        assert_eq!(
            filter_banned_word(None, &[]),
            BannedWordFilterResult::InvalidParameter
        );
    }

    #[test]
    fn no_filter_is_error() {
        assert_eq!(
            filter_banned_word(None, &utf16("name")),
            BannedWordFilterResult::Error
        );
    }

    #[test]
    fn banned_word_is_forbidden() {
        let f = filter();
        assert_eq!(
            filter_banned_word(Some(&f), &utf16("Bad")),
            BannedWordFilterResult::Forbidden
        );
    }

    #[test]
    fn clean_word_is_ok() {
        let f = filter();
        let mut word = utf16("Bat");
        word.push(0);
        assert_eq!(filter_banned_word(Some(&f), &word), BannedWordFilterResult::Ok);
    }
}
