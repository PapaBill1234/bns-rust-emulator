//! The file work of CacheGate: `cached-list.config.xml`.
//!
//! The core does no file I/O. A reload is a [`Job`]. The host gives the job
//! to a [`StoreJobRunner`] on the job pool.

use crate::cache_d::{CACHED_LIST_SAMPLE_CONFIG, CachedListFile, parse_cached_list_config};
use crate::cache_gate::{CacheGate, Job, Msg};
use crate::error::{CachedListError, StoreError};
use contract::service::JobRunner;
use std::sync::Arc;

/// LIFT: no PDB name. Where `cached-list.config.xml` is. The host gives a
/// file backend (`config-path` + [`crate::CACHED_LIST_CONFIG_FILE`]).
pub trait CachedListStore: Send + 'static {
    /// Reads the text of the file.
    fn read_cached_list_config(&mut self) -> Result<String, StoreError>;
    /// Makes the file with this text. It must fail when the file exists
    /// (`CREATE_NEW`, `CacheDList::CreateCachedListConfigFile` 0x3060).
    ///
    /// PDB: `CacheDList::writeConfigString` (CacheGate 0x32c0) is the write
    /// of each part: UTF-8 bytes with no terminator (`size - 1`). A Rust
    /// `str` is UTF-8, so the store writes `text.as_bytes()`.
    fn create_cached_list_config(&mut self, text: &str) -> Result<(), StoreError>;
}

/// PDB: the read part of `CacheDList::LoadCachedListConfigFile`
/// (CacheGate 0x2b20).
pub fn load_cached_list_config_file<T: CachedListStore + ?Sized>(
    store: &mut T,
) -> Result<CachedListFile, CachedListError> {
    let text = store.read_cached_list_config()?;
    parse_cached_list_config(&text)
}

/// PDB: `CacheDList::CreateCachedListConfigFile` (CacheGate 0x3060). Writes
/// the sample file.
pub fn create_cached_list_config_file<T: CachedListStore + ?Sized>(store: &mut T) -> Result<(), StoreError> {
    store.create_cached_list_config(CACHED_LIST_SAMPLE_CONFIG)
}

/// PDB: the cached list part of `CacheGate::initialize` (CacheGate 0x4510). The
/// host calls it before it makes [`crate::Config`].
///
/// When the load fails, or the file has an element that is not `cached`,
/// the C++ writes the sample file (if no file exists) and stops the start.
pub fn init_cached_list<T: CachedListStore + ?Sized>(
    store: &mut T,
) -> Result<CachedListFile, CachedListError> {
    match load_cached_list_config_file(store) {
        Ok(file) if file.result => Ok(file),
        other => {
            tracing::error!("[cg], failed to load cached list config file");
            if let Err(error) = create_cached_list_config_file(store) {
                tracing::debug!(%error, "[cg], sample cached list config file not made");
            }
            match other {
                Ok(_) => Err(CachedListError::Syntax(0)),
                Err(error) => Err(error),
            }
        }
    }
}

/// The job runner of CacheGate. One for each pool thread.
#[derive(Debug)]
pub struct StoreJobRunner<T> {
    store: T,
}

impl<T: CachedListStore> StoreJobRunner<T> {
    /// Makes a runner on a store.
    pub const fn new(store: T) -> Self {
        Self { store }
    }
}

impl<T: CachedListStore> JobRunner<CacheGate> for StoreJobRunner<T> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        match job {
            Job::LoadCachedListConfigFile { reload } => Some(Msg::CachedListLoaded {
                reload,
                result: load_cached_list_config_file(&mut self.store).map(Arc::new),
            }),
        }
    }
}

/// A store in memory, for tests and for a host with no file.
#[derive(Clone, Debug, Default)]
pub struct InMemoryCachedListStore {
    /// The text of the file. `None`: no file.
    pub text: Option<String>,
}

impl CachedListStore for InMemoryCachedListStore {
    fn read_cached_list_config(&mut self) -> Result<String, StoreError> {
        self.text.clone().ok_or(StoreError::NotFound)
    }

    fn create_cached_list_config(&mut self, text: &str) -> Result<(), StoreError> {
        if self.text.is_some() {
            return Err(StoreError::AlreadyExists);
        }
        self.text = Some(text.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_cached_list_no_file_writes_the_sample_and_fails() {
        let mut store = InMemoryCachedListStore::default();
        assert_eq!(
            init_cached_list(&mut store),
            Err(CachedListError::Store(StoreError::NotFound))
        );
        assert_eq!(store.text.as_deref(), Some(CACHED_LIST_SAMPLE_CONFIG));
        // The second start reads the sample: no entries, ok.
        assert!(init_cached_list(&mut store).unwrap().entries.is_empty());
    }

    #[test]
    fn init_cached_list_bad_element_fails_and_keeps_the_file() {
        let text = "<l><other/></l>".to_owned();
        let mut store = InMemoryCachedListStore {
            text: Some(text.clone()),
        };
        assert!(init_cached_list(&mut store).is_err());
        assert_eq!(store.text, Some(text));
    }

    #[test]
    fn run_load_cached_list_config_file_gives_the_message() {
        let mut runner = StoreJobRunner::new(InMemoryCachedListStore {
            text: Some("<l><cached wid='3' ip-address='1.1.1.1' economy-port='9'/></l>".to_owned()),
        });
        let Some(Msg::CachedListLoaded { reload, result }) =
            runner.run(Job::LoadCachedListConfigFile { reload: true })
        else {
            unreachable!("the job gives a message")
        };
        assert!(reload);
        assert_eq!(result.unwrap().entries.len(), 1);

        let mut runner = StoreJobRunner::new(InMemoryCachedListStore::default());
        let Some(Msg::CachedListLoaded { result, .. }) =
            runner.run(Job::LoadCachedListConfigFile { reload: true })
        else {
            unreachable!("the job gives a message")
        };
        assert_eq!(result, Err(CachedListError::Store(StoreError::NotFound)));
    }
}
