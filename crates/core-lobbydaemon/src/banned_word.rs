//! `LobbyDaemon.cpp`: the banned word check of the names that a client gives.
//!
//! The host loads the filter in `LobbyDaemon::initialize` (0x9b300) and puts it in [`crate::Config`]. The jobs
//! and the guild handlers get a copy of the [`SharedBannedWordFilter`] and give it to [`filter_banned_word`].

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use bloodlib::banned_word_filter_lib::BannedWordFilterLib;

/// PDB: `LobbyDaemon::_bannedWordFilter` (the object that `LobbyDaemon::initialize` loads).
///
/// LIFT: no PDB name. The C++ daemon has one filter that each part reads. Here the config and the job seams
/// share it with an `Arc`. `BannedWordFilterLib` has no `PartialEq`: two values are equal when they point to the
/// same filter.
#[derive(Clone)]
pub struct SharedBannedWordFilter(pub Arc<BannedWordFilterLib>);

impl SharedBannedWordFilter {
    /// Shares `filter`.
    #[must_use]
    pub fn new(filter: BannedWordFilterLib) -> Self {
        Self(Arc::new(filter))
    }
}

impl Deref for SharedBannedWordFilter {
    type Target = BannedWordFilterLib;

    fn deref(&self) -> &BannedWordFilterLib {
        &self.0
    }
}

impl PartialEq for SharedBannedWordFilter {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SharedBannedWordFilter {}

impl fmt::Debug for SharedBannedWordFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedBannedWordFilter")
            .field("name_filter_records", &self.0.loader().name_filter.len())
            .finish()
    }
}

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

impl BannedWordFilterResult {
    /// The C++ value. See [`crate::rule_set::banned_word_filter_result`].
    #[must_use]
    pub const fn code(self) -> i32 {
        self as i32
    }
}

/// A filter that bans one word, or no word (`None`). Tests use it.
///
/// LIFT: test helper. The file text is a trie: one line for each character, the last line ends the word (`AD`).
#[cfg(test)]
pub(crate) fn test_filter(word: Option<&str>) -> SharedBannedWordFilter {
    let units: Vec<u16> = word.unwrap_or_default().to_lowercase().encode_utf16().collect();
    // Record 0: its offset is the count of root records (record 0 and the first character).
    let mut text = format!("0 {} 0 N\n", if units.is_empty() { 1 } else { 2 });
    for (i, unit) in units.iter().enumerate() {
        if i + 1 == units.len() {
            text.push_str(&format!("{unit} 0 0 AD\n"));
        } else {
            text.push_str(&format!("{unit} {} 1 N\n", i + 2));
        }
    }
    let mut f = BannedWordFilterLib::initialize();
    assert!(f.load_name_filter_buffer(Some(text.as_bytes())));
    SharedBannedWordFilter::new(f)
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
    fn test_filter_bans_its_word() {
        let f = test_filter(Some("Hong"));
        assert_eq!(
            filter_banned_word(Some(&f), &utf16("Hong")),
            BannedWordFilterResult::Forbidden
        );
        assert_eq!(
            filter_banned_word(Some(&f), &utf16("Hang")),
            BannedWordFilterResult::Ok
        );
        let none = test_filter(None);
        assert_eq!(
            filter_banned_word(Some(&none), &utf16("Hong")),
            BannedWordFilterResult::Ok
        );
        assert_eq!(BannedWordFilterResult::Forbidden.code(), 3);
        assert_eq!(f.clone(), f);
        assert_ne!(f, test_filter(Some("Hong")));
    }

    #[test]
    fn clean_word_is_ok() {
        let f = filter();
        let mut word = utf16("Bat");
        word.push(0);
        assert_eq!(filter_banned_word(Some(&f), &word), BannedWordFilterResult::Ok);
    }
}
