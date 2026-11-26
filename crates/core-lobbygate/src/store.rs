//! The blocking work of LobbyGate: one file read.
//!
//! The core queues a [`Job`]. The host runs it on a job thread with a
//! [`StoreRunner`] and gives the result back as a [`Msg`].

use contract::service::JobRunner;

use crate::{LobbyGate, Msg};

/// The blocking calls that LobbyGate can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Read `ContentsRule.lobbygate.config.xml` from the config directory.
    /// PDB: `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220).
    LoadContentsRuleConfig,
}

/// The files that LobbyGate reads. The host implements it over the file system.
pub trait Store: Send + 'static {
    /// Gives the text of `ContentsRule.lobbygate.config.xml`. `None` = the
    /// file cannot be read.
    fn read_contents_rule_config(&mut self) -> Option<String>;
}

// LIFT: no PDB name. The link between `Job` and `Store`.
/// Runs each [`Job`] on a [`Store`].
#[derive(Debug)]
pub struct StoreRunner<S>(pub S);

impl<S: Store> JobRunner<LobbyGate> for StoreRunner<S> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        match job {
            Job::LoadContentsRuleConfig => {
                Some(Msg::ContentsRuleConfigLoaded(self.0.read_contents_rule_config()))
            }
        }
    }
}

/// A [`Store`] in memory, for tests and for the load simulator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryStore {
    /// The text of `ContentsRule.lobbygate.config.xml`.
    pub contents_rule_config: Option<String>,
}

impl Store for MemoryStore {
    fn read_contents_rule_config(&mut self) -> Option<String> {
        self.contents_rule_config.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_runner_load_contents_rule_config() {
        let mut runner = StoreRunner(MemoryStore {
            contents_rule_config: Some("<config/>".into()),
        });
        assert_eq!(
            runner.run(Job::LoadContentsRuleConfig),
            Some(Msg::ContentsRuleConfigLoaded(Some("<config/>".into())))
        );
        let mut runner = StoreRunner(MemoryStore::default());
        assert_eq!(
            runner.run(Job::LoadContentsRuleConfig),
            Some(Msg::ContentsRuleConfigLoaded(None))
        );
    }
}
