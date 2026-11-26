//! The database calls. C++ file: `LobbyDB.cpp`.
//!
//! The C++ calls the database from the handler thread and waits. The Rust core pushes a [`Job`]. The job pool
//! runs it on a [`LobbyStore`].

use contract::service::JobRunner;

use crate::{Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// A failure of a store call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The procedure gave a result code that is not 0. PDB: the `dbrtn` output parameter.
    #[error("db return code {0}")]
    Dbrtn(i32),
    /// The call did not run (for example no connection). PDB: the `false` result.
    #[error("db call fail")]
    Call,
}

/// The database of the LobbyDaemon. PDB: the static functions of `LobbyDB`.
///
/// A call may block. Only a [`JobRunner`] calls this trait.
pub trait LobbyStore: Send + 'static {
    /// PDB: `LobbyDB::UpdateLastLogout` (LobbyDaemon 0xa1580).
    fn update_last_logout(&mut self, game_account_id: &Id128, bot_score: i32) -> Result<(), StoreError>;

    /// PDB: `LobbyDB::UpdateLastPlayEnd` (LobbyDaemon 0xa5690).
    fn update_last_play_end(&mut self, pcid: u64) -> Result<(), StoreError>;
}

/// Runs the jobs of the LobbyDaemon on one store.
#[derive(Debug)]
pub struct LobbyDbRunner<S> {
    /// The store. The host makes one for each pool thread.
    pub store: S,
}

impl<S: LobbyStore> JobRunner<LobbyDaemon> for LobbyDbRunner<S> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        match job {
            Job::UpdateLastLogout {
                game_account_id,
                bot_score,
            } => {
                // PARITY: `CliSession::logout` (0x34750) does not use the result.
                // LIFT: the log is new. The C++ has no log at this point.
                if let Err(error) = self.store.update_last_logout(&game_account_id, bot_score) {
                    tracing::error!(%error, "update last logout fail");
                }
                None
            }
            Job::UpdateLastPlayEnd { pcid } => {
                if let Err(error) = self.store.update_last_play_end(pcid) {
                    let dbrtn = if let StoreError::Dbrtn(n) = error { n } else { 0 };
                    tracing::error!(dbrtn, pcid, "[pc], end game-world play exception; update db fail");
                }
                None
            }
        }
    }
}

/// A store in memory. It is for tests and for a run with no database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryLobbyStore {
    /// Each `update_last_logout` call, in sequence.
    pub last_logout: Vec<(Id128, i32)>,
    /// Each `update_last_play_end` call, in sequence.
    pub last_play_end: Vec<u64>,
    /// If set, each call fails with this error.
    pub fail: Option<StoreError>,
}

impl LobbyStore for MemoryLobbyStore {
    fn update_last_logout(&mut self, game_account_id: &Id128, bot_score: i32) -> Result<(), StoreError> {
        self.fail.map_or(Ok(()), Err)?;
        self.last_logout.push((*game_account_id, bot_score));
        Ok(())
    }

    fn update_last_play_end(&mut self, pcid: u64) -> Result<(), StoreError> {
        self.fail.map_or(Ok(()), Err)?;
        self.last_play_end.push(pcid);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_update_last_logout_writes_store() {
        let mut runner = LobbyDbRunner {
            store: MemoryLobbyStore::default(),
        };
        let id = Id128::from_halves(7, 9);
        assert_eq!(
            runner.run(Job::UpdateLastLogout {
                game_account_id: id,
                bot_score: 3
            }),
            None
        );
        assert_eq!(runner.run(Job::UpdateLastPlayEnd { pcid: 0x11 }), None);
        assert_eq!(runner.store.last_logout, vec![(id, 3)]);
        assert_eq!(runner.store.last_play_end, vec![0x11]);
    }

    #[test]
    fn run_store_failure_gives_no_message() {
        let mut runner = LobbyDbRunner {
            store: MemoryLobbyStore {
                fail: Some(StoreError::Dbrtn(5)),
                ..Default::default()
            },
        };
        assert_eq!(
            runner.run(Job::UpdateLastLogout {
                game_account_id: Id128::ZERO,
                bot_score: 0
            }),
            None
        );
        assert_eq!(runner.run(Job::UpdateLastPlayEnd { pcid: 1 }), None);
        assert!(runner.store.last_logout.is_empty());
        assert!(runner.store.last_play_end.is_empty());
    }
}
