//! Stand-ins for the database of each daemon. The host has no database client yet.
//!
//! Each stand-in gives the C++ result of a call that did not run (`false`, `dbRetValue` 0).
//! A load call at the start gives no rows, because a failure there stops the daemon before
//! it opens a port. LobbyDaemon has no such load call.
//!
//! | Exe | Type | C++ class that it replaces |
//! | --- | --- | --- |
//! | LobbyDaemon | [`NoLobbyDb`] | `LobbyDB` |
//! | MarketDealerDaemon | [`NoMarketDb`] | `MarketDB` on `SQLTransaction` |
//! | PostOfficeDaemon | [`NoPostOfficeDb`] | `PostOfficeDB` on `SQLTransaction` |
//! | SmartCouponDaemon | [`NoCouponDb`] | `SmartCouponDB` |
// LIFT: host seam, no C++ source. Replace each type with the store over the game database.

use bloodlib::string_util::Id128;
use contract::service::JobRunner;
use core_lobbydaemon::lobby_db::{LobbyStore, StoreError};
use core_marketdealer::{DbCall, InMemoryMarketDb, MarketDealerDaemon};
use core_postoffice::{MemoryStore, PostOfficeDaemon};
use core_smartcoupon::error::DbError;
use core_smartcoupon::smart_coupon_db::{EventLogInfo, PublicationInfo, SmartCouponDb};

/// The LobbyDaemon store with no database. Each call gives `StoreError::Call`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLobbyDb;

impl LobbyStore for NoLobbyDb {
    fn update_last_logout(
        &mut self,
        _game_account_id: &core_lobbydaemon::id128::Id128,
        _bot_score: i32,
    ) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }

    fn update_last_play_end(&mut self, _pcid: u64) -> Result<(), StoreError> {
        Err(StoreError::Call)
    }
}

/// The MarketDealerDaemon job runner with no database. The start load gives empty tables.
#[derive(Debug)]
pub struct NoMarketDb(core_marketdealer::StoreJobRunner<InMemoryMarketDb>);

impl NoMarketDb {
    /// Makes the runner.
    #[must_use]
    pub fn new() -> Self {
        Self(core_marketdealer::StoreJobRunner::new(InMemoryMarketDb::default()))
    }
}

impl Default for NoMarketDb {
    fn default() -> Self {
        Self::new()
    }
}

impl JobRunner<MarketDealerDaemon> for NoMarketDb {
    fn run(&mut self, job: core_marketdealer::Job) -> Option<core_marketdealer::Msg> {
        let store = self.0.store_mut();
        store.calls.clear();
        store.fail_next = match job {
            core_marketdealer::Job::Db(DbCall::Load) => None,
            core_marketdealer::Job::Db(_) => Some(core_marketdealer::DbError::Failed),
        };
        self.0.run(job)
    }
}

/// PDB: the `dbRetValue` of a call that did not run.
const DB_CALL_FAILED: i32 = 0;

/// The PostOfficeDaemon job runner with no database. The start load gives an empty post list.
#[derive(Debug)]
pub struct NoPostOfficeDb(core_postoffice::StoreRunner<MemoryStore>);

impl NoPostOfficeDb {
    /// Makes the runner.
    #[must_use]
    pub fn new() -> Self {
        Self(core_postoffice::StoreRunner(MemoryStore::new()))
    }
}

impl Default for NoPostOfficeDb {
    fn default() -> Self {
        Self::new()
    }
}

impl JobRunner<PostOfficeDaemon> for NoPostOfficeDb {
    fn run(&mut self, job: core_postoffice::Job) -> Option<core_postoffice::Msg> {
        self.0.0.fail = match job {
            core_postoffice::Job::LoadPostList => None,
            _ => Some(DB_CALL_FAILED),
        };
        self.0.run(job)
    }
}

/// The C++ result of a SmartCouponDaemon database call that fails before the stored
/// procedure gives a result: `false`, `dbRetValue` 0.
const DB_FAIL: DbError = DbError { db_ret_value: 0 };

/// The SmartCouponDaemon database with no database. PDB: `SmartCouponDB`.
///
/// The two load calls of `onStart` (0x159E0) give an empty list.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCouponDb;

impl SmartCouponDb for NoCouponDb {
    fn register_game_event_log(&mut self, _: Id128, _: i16, _: i64, _: i32) -> Result<i64, DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_process_failure(&mut self, _: &EventLogInfo) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn process_character_game_event_log(
        &mut self,
        _: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        Err(DB_FAIL)
    }
    fn process_account_game_event_log(&mut self, _: &EventLogInfo) -> Result<Vec<PublicationInfo>, DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_publication_success(
        &mut self,
        _: &PublicationInfo,
        _: Option<i64>,
    ) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn update_status_to_publication_failure(&mut self, _: &PublicationInfo) -> Result<(), DbError> {
        Err(DB_FAIL)
    }
    fn load_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        Ok(Vec::new())
    }
    fn load_coupon_publication_list(&mut self) -> Result<Vec<PublicationInfo>, DbError> {
        Ok(Vec::new())
    }
    fn load_single_coupon_publication(&mut self, _: i64, _: Id128) -> Result<i32, DbError> {
        Err(DB_FAIL)
    }
    fn load_retry_ready_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        Err(DB_FAIL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_loads_give_no_rows_and_other_calls_fail() {
        let mut db = NoCouponDb;
        assert_eq!(db.load_game_event_log_list().map(|l| l.len()), Ok(0));
        assert_eq!(db.load_coupon_publication_list().map(|l| l.len()), Ok(0));
        assert_eq!(
            db.load_retry_ready_game_event_log_list().map(|l| l.len()),
            Err(DB_FAIL)
        );
        assert!(NoLobbyDb.update_last_play_end(1).is_err());
    }
}
