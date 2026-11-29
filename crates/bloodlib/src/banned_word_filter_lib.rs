//! The entry points of the banned word filter.
//!
//! C++ source: `External/BannedWordFilter/BannedWordFilterLib.{h,cpp}` (LobbyDaemon PDB).

use crate::banned_word_filter_loader::BannedWordFilterLoader;
use crate::const_filter_name::const_filter_name;

/// The banned word filter. PDB: `BannedWordFilterLib` (no members: the C++ state is global).
///
/// The Rust value owns the filter data. A core holds one and gives the names of clients to
/// [`BannedWordFilterLib::filter_name`].
#[derive(Clone, Debug, Default)]
pub struct BannedWordFilterLib {
    loader: BannedWordFilterLoader,
}

impl BannedWordFilterLib {
    /// PDB: `BannedWordFilterLib::Initialize` (inline in `LobbyDaemon::initialize`, 0x9b300).
    /// The C++ memory manager argument has no use in Rust.
    pub fn initialize() -> Self {
        Self::default()
    }

    /// Loads the text of a name filter file. The host reads the file.
    ///
    /// PDB: `BannedWordFilterLib::LoadNameFilterFile` (inline in 0x9b300) and
    /// PDB: `BannedWordFilterLib::LoadNameFilterBuffer` (GameDaemon 0x6ea100). `None` is a file that the host
    /// could not read: the result is `false`, as in C++. The C++ copies the buffer and adds a 0. The loader
    /// stops at the first 0, thus the copy has no effect. The C++ null checks of the memory manager and of the
    /// loader have no Rust form.
    pub fn load_name_filter_buffer(&mut self, file_buffer: Option<&[u8]>) -> bool {
        match file_buffer {
            Some(buffer) => self.loader.load_name_filter(buffer),
            None => false,
        }
    }

    /// Gives `true` if `name_str` has a banned word. `name_str` is UTF-16 with or without a zero
    /// at its end.
    ///
    /// PDB: `BannedWordFilterLib::FilterName` (0x118a70). The C++ function
    /// gives the result in `*isFiltered` and returns `false` only if the
    /// library is not initialized. That state does not exist in Rust.
    ///
    /// This function allocates (a copy of the name and its normalized form).
    /// A name check occurs a small number of times in a session.
    pub fn filter_name(&self, name_str: &[u16]) -> bool {
        let mut name = name_str.to_vec();
        const_filter_name(&self.loader.name_filter, &mut name, &mut Vec::new())
    }

    /// The filter data, for a caller that uses [`const_filter_name`] to get the text with `*`.
    pub fn loader(&self) -> &BannedWordFilterLoader {
        &self.loader
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_name_uses_the_loaded_file() {
        let mut lib = BannedWordFilterLib::initialize();
        let name: Vec<u16> = "Bad".encode_utf16().collect();
        assert!(!lib.filter_name(&name));
        assert!(!lib.load_name_filter_buffer(None));
        assert!(lib.load_name_filter_buffer(Some(b"0 2 0 N\n98 2 1 N\n97 3 1 N\n100 0 0 AD\n")));
        assert_eq!(lib.loader().name_filter.len(), 4);
        assert!(lib.filter_name(&name));
        assert!(!lib.filter_name(&"Bat".encode_utf16().collect::<Vec<u16>>()));
    }
}
