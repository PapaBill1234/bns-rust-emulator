//! The file backend of the core stores. PDB: the file calls below `Daemon::confDir`.
//!
//! | Core trait | File | C++ source |
//! | --- | --- | --- |
//! | `core_lobbygate::Store` | `ContentsRule.lobbygate.config.xml` | `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220) |
//! | `core_cachegate::CachedListStore` | `cached-list.config.xml` | `CacheDList` (CacheGate 0x2b20, 0x3060) |

use std::io::Write as _;
use std::path::PathBuf;

use core_cachegate::{CACHED_LIST_CONFIG_FILE, CachedListStore, StoreError};
use core_lobbygate::CONTENTS_RULE_CONFIG_FILENAME;

/// The files of a daemon in its config directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStore {
    /// PDB: `Daemon::confDir`. The value of the key `config-path`.
    pub config_path: PathBuf,
}

impl FileStore {
    /// Makes a store on the config directory.
    #[must_use]
    pub fn new(config_path: impl Into<PathBuf>) -> Self {
        Self {
            config_path: config_path.into(),
        }
    }
}

impl core_lobbygate::Store for FileStore {
    /// PDB: `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220): `PathCombineW(confDir, CONTENTS_RULE_CONFIG_FILENAME)`.
    fn read_contents_rule_config(&mut self) -> Option<String> {
        let path = self.config_path.join(CONTENTS_RULE_CONFIG_FILENAME);
        match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::error!(path = %path.display(), %error, "[lobbygate], cannot read the contents rule config");
                None
            }
        }
    }
}

impl CachedListStore for FileStore {
    /// PDB: `CacheDList::LoadCachedListConfigFile` (CacheGate 0x2b20), the file read.
    fn read_cached_list_config(&mut self) -> Result<String, StoreError> {
        let path = self.config_path.join(CACHED_LIST_CONFIG_FILE);
        std::fs::read_to_string(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => StoreError::NotFound,
            _ => StoreError::Other(e.to_string()),
        })
    }

    /// PDB: `CacheDList::CreateCachedListConfigFile` (CacheGate 0x3060): `CreateFileW(.., CREATE_NEW, ..)`.
    fn create_cached_list_config(&mut self, text: &str) -> Result<(), StoreError> {
        let path = self.config_path.join(CACHED_LIST_CONFIG_FILE);
        let mut file = std::fs::File::create_new(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => StoreError::AlreadyExists,
            _ => StoreError::Other(e.to_string()),
        })?;
        file.write_all(text.as_bytes())
            .map_err(|e| StoreError::Other(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use core_lobbygate::Store as _;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("host-headless-file-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cached_list_create_does_not_replace_a_file() {
        let dir = temp_dir("cached");
        let mut store = FileStore::new(&dir);
        assert!(matches!(
            store.read_cached_list_config(),
            Err(StoreError::NotFound)
        ));
        store.create_cached_list_config("<a/>").unwrap();
        assert_eq!(store.read_cached_list_config().unwrap(), "<a/>");
        assert!(matches!(
            store.create_cached_list_config("<b/>"),
            Err(StoreError::AlreadyExists)
        ));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn contents_rule_read_gives_none_without_a_file() {
        let dir = temp_dir("rule");
        let mut store = FileStore::new(&dir);
        assert_eq!(store.read_contents_rule_config(), None);
        std::fs::write(dir.join(CONTENTS_RULE_CONFIG_FILENAME), "<r/>").unwrap();
        assert_eq!(store.read_contents_rule_config().as_deref(), Some("<r/>"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
