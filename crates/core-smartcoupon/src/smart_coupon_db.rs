//! The database calls of the daemon. C++ file: `SmartCouponDB.cpp`.
//!
//! The C++ calls stored procedures on the worker thread and waits. The core
//! pushes a [`Job`] and gets the result as a [`Msg`]. The host runs the job
//! with [`SmartCouponDbRunner`] over a [`SmartCouponDb`] store.

use bloodlib::string_util::Id128;
use contract::service::JobRunner;

pub use crate::error::DbError;
use crate::game_event_worker::EventTargetType;
use crate::smart_coupon_daemon::{Job, Msg, SmartCouponDaemon};

/// One game event log row. PDB: `EventLogInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventLogInfo {
    /// PDB: `logId`.
    pub log_id: i64,
    /// PDB: `gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `wid`. 0 for an account event.
    pub wid: i16,
    /// PDB: `pcdbid`. 0 for an account event.
    pub pcdbid: i64,
    /// PDB: `gameEventId`.
    pub game_event_id: i32,
}

/// One coupon publication row. PDB: `PublicationInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PublicationInfo {
    /// PDB: `publicationId`.
    pub publication_id: i64,
    /// PDB: `gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `couponEventId`.
    pub coupon_event_id: i32,
}

/// The store behind the stored procedures. PDB: the static functions of `SmartCouponDB`.
///
/// A function gets parameters that passed the C++ guards. The runner does the
/// guards. `Err` carries the `dbRetValue` of the procedure.
pub trait SmartCouponDb: Send + 'static {
    /// PDB: `SmartCouponDB::RegisterGameEventLog` (SmartCouponDaemon 0x10B00).
    /// `dbo.usp_RegisterGameEventLog`. `wid` 0 and `pcdbid` 0 go to the procedure as NULL.
    /// Returns the id of the new log row.
    fn register_game_event_log(
        &mut self,
        game_account_id: Id128,
        wid: i16,
        pcdbid: i64,
        game_event_id: i32,
    ) -> Result<i64, DbError>;
    /// PDB: `SmartCouponDB::UpdateStatusToProcessFailure` (SmartCouponDaemon 0x11130).
    fn update_status_to_process_failure(&mut self, info: &EventLogInfo) -> Result<(), DbError>;
    /// PDB: `SmartCouponDB::ProcessCharacterGameEventLog` (SmartCouponDaemon 0x117C0).
    /// Returns the coupon publications that the event made.
    fn process_character_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError>;
    /// PDB: `SmartCouponDB::ProcessAccountGameEventLog` (SmartCouponDaemon 0x12170).
    /// Returns the coupon publications that the event made.
    fn process_account_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError>;
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationSuccess` (SmartCouponDaemon 0x129C0).
    /// `accept_tid` `None` goes to the procedure as NULL.
    fn update_status_to_publication_success(
        &mut self,
        info: &PublicationInfo,
        accept_tid: Option<i64>,
    ) -> Result<(), DbError>;
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationFailure` (SmartCouponDaemon 0x13060).
    fn update_status_to_publication_failure(&mut self, info: &PublicationInfo) -> Result<(), DbError>;
    /// PDB: `SmartCouponDB::LoadGameEventLogList` (SmartCouponDaemon 0x13620).
    fn load_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError>;
    /// PDB: `SmartCouponDB::LoadCouponPublicationList` (SmartCouponDaemon 0x13A30).
    fn load_coupon_publication_list(&mut self) -> Result<Vec<PublicationInfo>, DbError>;
    /// PDB: `SmartCouponDB::LoadSingleCouponPublication` (SmartCouponDaemon 0x13DD0).
    /// Returns the coupon event id. 0 = the database has no such row.
    fn load_single_coupon_publication(
        &mut self,
        publication_id: i64,
        game_account_id: Id128,
    ) -> Result<i32, DbError>;
    /// PDB: `SmartCouponDB::LoadRetryReadyGameEventLogList` (SmartCouponDaemon 0x145F0).
    fn load_retry_ready_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError>;
}

/// The C++ result for a parameter that fails a guard: `false`, `dbRetValue` 0.
const INVALID_PARAMETER: DbError = DbError { db_ret_value: 0 };

/// Runs the jobs of the core on a store.
// LIFT: the job runner of the contract. The C++ calls `SmartCouponDB` directly.
#[derive(Debug)]
pub struct SmartCouponDbRunner<D>(pub D);

impl<D: SmartCouponDb> SmartCouponDbRunner<D> {
    /// PDB: `SmartCouponDB::RegisterGameEventLog` (0x10B00), the parameter guard.
    fn register_game_event_log(
        &mut self,
        game_account_id: Id128,
        wid: i16,
        pcdbid: i64,
        game_event_id: i32,
    ) -> Result<i64, DbError> {
        if game_account_id.is_zero() || game_event_id == 0 {
            tracing::error!(account_id = %game_account_id, wid, pcdbid, game_event_id, "[smartcoupondb], invalid parameter, reg-game-event-log");
            return Err(INVALID_PARAMETER);
        }
        self.0
            .register_game_event_log(game_account_id, wid, pcdbid, game_event_id)
    }

    /// PDB: `SmartCouponDB::UpdateStatusToProcessFailure` (0x11130), the parameter guard.
    fn update_status_to_process_failure(&mut self, info: &EventLogInfo) -> Result<(), DbError> {
        if info.log_id == 0
            || info.game_account_id.is_zero()
            || info.wid < 0
            || info.pcdbid < 0
            || info.game_event_id == 0
        {
            tracing::error!(log_id = info.log_id, account_id = %info.game_account_id, wid = info.wid, pcdbid = info.pcdbid, game_event_id = info.game_event_id, "[smartcoupondb], invalid parameter, update-status-to-process-failure");
            return Err(INVALID_PARAMETER);
        }
        self.0.update_status_to_process_failure(info)
    }

    /// PDB: `SmartCouponDB::ProcessCharacterGameEventLog` (0x117C0), the parameter guard.
    fn process_character_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        if info.log_id <= 0
            || info.game_account_id.is_zero()
            || info.wid <= 0
            || info.pcdbid <= 0
            || info.game_event_id <= 0
        {
            tracing::error!(log_id = info.log_id, account_id = %info.game_account_id, wid = info.wid, pcdbid = info.pcdbid, game_event_id = info.game_event_id, "[smartcoupondb], invalid parameter, process-character-game-event-log");
            return Err(INVALID_PARAMETER);
        }
        self.0.process_character_game_event_log(info)
    }

    /// PDB: `SmartCouponDB::ProcessAccountGameEventLog` (0x12170), the parameter guard.
    fn process_account_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        if info.log_id <= 0 || info.game_account_id.is_zero() || info.game_event_id <= 0 {
            tracing::error!(log_id = info.log_id, account_id = %info.game_account_id, game_event_id = info.game_event_id, "[smartcoupondb], invalid parameter, process-account-game-event-log");
            return Err(INVALID_PARAMETER);
        }
        self.0.process_account_game_event_log(info)
    }

    /// PDB: `SmartCouponDB::UpdateStatusToPublicationSuccess` (0x129C0) and
    /// `UpdateStatusToPublicationFailure` (0x13060), the parameter guard.
    fn publication_guard(info: &PublicationInfo, what: &'static str) -> Result<(), DbError> {
        if info.publication_id == 0 || info.game_account_id.is_zero() || info.coupon_event_id == 0 {
            tracing::error!(publication_id = info.publication_id, account_id = %info.game_account_id, coupon_event_id = info.coupon_event_id, what, "[smartcoupondb], invalid parameter");
            return Err(INVALID_PARAMETER);
        }
        Ok(())
    }
}

impl<D: SmartCouponDb> JobRunner<SmartCouponDaemon> for SmartCouponDbRunner<D> {
    fn run(&mut self, job: Job) -> Option<Msg> {
        Some(match job {
            Job::RegisterGameEventLog { req } => Msg::GameEventLogRegistered {
                req,
                result: self.register_game_event_log(
                    req.game_account_id,
                    req.wid,
                    req.pcdbid,
                    req.game_event_id,
                ),
            },
            Job::LoadRetryReadyGameEventLogList { session, tid } => Msg::RetryReadyGameEventLogListLoaded {
                session,
                tid,
                result: self.0.load_retry_ready_game_event_log_list(),
            },
            Job::ProcessGameEventLog { event } => Msg::GameEventLogProcessed {
                event,
                result: match event.event_target_type {
                    EventTargetType::Account => self.process_account_game_event_log(&event.info),
                    EventTargetType::Character => self.process_character_game_event_log(&event.info),
                    // The core does not make a job for this type.
                    EventTargetType::Invalid => return None,
                },
            },
            Job::UpdateStatusToProcessFailure { event } => Msg::StatusToProcessFailureUpdated {
                event,
                result: self.update_status_to_process_failure(&event.info),
            },
            Job::LoadSingleCouponPublication {
                tid,
                game_account_id,
                publication_id,
            } => Msg::SingleCouponPublicationLoaded {
                tid,
                game_account_id,
                publication_id,
                result: self
                    .0
                    .load_single_coupon_publication(publication_id, game_account_id),
            },
            Job::UpdateStatusToPublicationSuccess {
                publication,
                accept_tid,
                reply,
            } => Msg::StatusToPublicationUpdated {
                publication,
                success: true,
                reply,
                result: Self::publication_guard(&publication, "update-status-to-publication-success")
                    .and_then(|()| {
                        self.0
                            .update_status_to_publication_success(&publication, accept_tid)
                    }),
            },
            Job::UpdateStatusToPublicationFailure { publication, reply } => Msg::StatusToPublicationUpdated {
                publication,
                success: false,
                reply,
                result: Self::publication_guard(&publication, "update-status-to-publication-failure")
                    .and_then(|()| self.0.update_status_to_publication_failure(&publication)),
            },
            Job::LoadGameEventLogList => Msg::GameEventLogListLoaded {
                result: self.0.load_game_event_log_list(),
            },
            Job::LoadCouponPublicationList => Msg::CouponPublicationListLoaded {
                result: self.0.load_coupon_publication_list(),
            },
        })
    }
}

/// The state of a log row in [`MemoryDb`].
// LIFT: the status values are in the stored procedures. The lift does not have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryEventLogStatus {
    /// The row is new. `load_game_event_log_list` returns it.
    Registered,
    /// The row made its publications.
    Processed,
    /// The process step failed. `load_retry_ready_game_event_log_list` returns it.
    ProcessFailure,
}

/// The state of a publication row in [`MemoryDb`].
// LIFT: the status values are in the stored procedures. The lift does not have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryPublicationStatus {
    /// The NP gateway did not answer yet. `load_coupon_publication_list` returns it.
    Ready,
    /// The NP gateway accepted the publication.
    Success,
    /// The NP gateway refused the publication.
    Failure,
}

/// A store in memory for tests and for a run with no database.
// LIFT: a model of the stored procedures. No PDB source.
// ❓ The stored procedures are not in the lift. The status rules here are a guess:
// which rows the load procedures return, and when a retry is ready.
#[derive(Clone, Debug)]
pub struct MemoryDb {
    /// The id of the next log row.
    pub next_log_id: i64,
    /// The id of the next publication row.
    pub next_publication_id: i64,
    /// The log rows.
    pub logs: Vec<(EventLogInfo, MemoryEventLogStatus)>,
    /// The publication rows, with the accept id of the NP gateway.
    pub publications: Vec<(PublicationInfo, MemoryPublicationStatus, Option<i64>)>,
    /// The rule table: (game event id, coupon event id). One publication for each match.
    pub coupon_events: Vec<(i32, i32)>,
    /// When set, the next call fails with this `dbRetValue`.
    pub fail_next: Option<i32>,
}

impl Default for MemoryDb {
    fn default() -> Self {
        Self {
            next_log_id: 1,
            next_publication_id: 1,
            logs: Vec::new(),
            publications: Vec::new(),
            coupon_events: Vec::new(),
            fail_next: None,
        }
    }
}

impl MemoryDb {
    /// The C++ result for a row that the procedure does not find.
    const NO_ROW: DbError = DbError { db_ret_value: 1 };

    fn scripted_failure(&mut self) -> Result<(), DbError> {
        match self.fail_next.take() {
            Some(db_ret_value) => Err(DbError { db_ret_value }),
            None => Ok(()),
        }
    }

    fn process(&mut self, info: &EventLogInfo) -> Result<Vec<PublicationInfo>, DbError> {
        self.scripted_failure()?;
        let row = self
            .logs
            .iter_mut()
            .find(|(log, _)| log.log_id == info.log_id)
            .ok_or(Self::NO_ROW)?;
        row.1 = MemoryEventLogStatus::Processed;
        let mut made = Vec::new();
        for &(_, coupon_event_id) in self
            .coupon_events
            .iter()
            .filter(|(id, _)| *id == info.game_event_id)
        {
            let publication = PublicationInfo {
                publication_id: self.next_publication_id,
                game_account_id: info.game_account_id,
                coupon_event_id,
            };
            self.next_publication_id += 1;
            self.publications
                .push((publication, MemoryPublicationStatus::Ready, None));
            made.push(publication);
        }
        Ok(made)
    }

    fn set_publication(
        &mut self,
        info: &PublicationInfo,
        status: MemoryPublicationStatus,
        accept_tid: Option<i64>,
    ) -> Result<(), DbError> {
        self.scripted_failure()?;
        let row = self
            .publications
            .iter_mut()
            .find(|(p, _, _)| {
                p.publication_id == info.publication_id && p.game_account_id == info.game_account_id
            })
            .ok_or(Self::NO_ROW)?;
        row.1 = status;
        row.2 = accept_tid;
        Ok(())
    }

    /// Adds a log row in the registered state.
    #[cfg(test)]
    pub(crate) fn register_log_for_test(
        &mut self,
        game_account_id: Id128,
        wid: i16,
        pcdbid: i64,
        game_event_id: i32,
    ) {
        let _ = self.register_game_event_log(game_account_id, wid, pcdbid, game_event_id);
    }

    fn logs_with(&self, status: MemoryEventLogStatus) -> Vec<EventLogInfo> {
        self.logs
            .iter()
            .filter(|(_, s)| *s == status)
            .map(|(log, _)| *log)
            .collect()
    }
}

impl SmartCouponDb for MemoryDb {
    fn register_game_event_log(
        &mut self,
        game_account_id: Id128,
        wid: i16,
        pcdbid: i64,
        game_event_id: i32,
    ) -> Result<i64, DbError> {
        self.scripted_failure()?;
        let log_id = self.next_log_id;
        self.next_log_id += 1;
        self.logs.push((
            EventLogInfo {
                log_id,
                game_account_id,
                wid,
                pcdbid,
                game_event_id,
            },
            MemoryEventLogStatus::Registered,
        ));
        Ok(log_id)
    }

    fn update_status_to_process_failure(&mut self, info: &EventLogInfo) -> Result<(), DbError> {
        self.scripted_failure()?;
        let row = self
            .logs
            .iter_mut()
            .find(|(log, _)| log.log_id == info.log_id)
            .ok_or(Self::NO_ROW)?;
        row.1 = MemoryEventLogStatus::ProcessFailure;
        Ok(())
    }

    fn process_character_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        self.process(info)
    }

    fn process_account_game_event_log(
        &mut self,
        info: &EventLogInfo,
    ) -> Result<Vec<PublicationInfo>, DbError> {
        self.process(info)
    }

    fn update_status_to_publication_success(
        &mut self,
        info: &PublicationInfo,
        accept_tid: Option<i64>,
    ) -> Result<(), DbError> {
        self.set_publication(info, MemoryPublicationStatus::Success, accept_tid)
    }

    fn update_status_to_publication_failure(&mut self, info: &PublicationInfo) -> Result<(), DbError> {
        self.set_publication(info, MemoryPublicationStatus::Failure, None)
    }

    fn load_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        self.scripted_failure()?;
        Ok(self.logs_with(MemoryEventLogStatus::Registered))
    }

    fn load_coupon_publication_list(&mut self) -> Result<Vec<PublicationInfo>, DbError> {
        self.scripted_failure()?;
        Ok(self
            .publications
            .iter()
            .filter(|(_, s, _)| *s == MemoryPublicationStatus::Ready)
            .map(|(p, _, _)| *p)
            .collect())
    }

    fn load_single_coupon_publication(
        &mut self,
        publication_id: i64,
        game_account_id: Id128,
    ) -> Result<i32, DbError> {
        self.scripted_failure()?;
        Ok(self
            .publications
            .iter()
            .find(|(p, _, _)| p.publication_id == publication_id && p.game_account_id == game_account_id)
            .map_or(0, |(p, _, _)| p.coupon_event_id))
    }

    fn load_retry_ready_game_event_log_list(&mut self) -> Result<Vec<EventLogInfo>, DbError> {
        self.scripted_failure()?;
        Ok(self.logs_with(MemoryEventLogStatus::ProcessFailure))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_event_worker::GameEventLogEvent;
    use crate::smart_coupon_daemon::RegisterGameEventLogReq;
    use contract::testing::session;

    const ACC: Id128 = Id128([7; 16]);

    fn runner() -> SmartCouponDbRunner<MemoryDb> {
        SmartCouponDbRunner(MemoryDb {
            coupon_events: vec![(10, 500), (10, 501)],
            ..MemoryDb::default()
        })
    }

    fn req(game_account_id: Id128, game_event_id: i32) -> RegisterGameEventLogReq {
        RegisterGameEventLogReq {
            session: session(1),
            tid: 1,
            game_account_id,
            wid: 2,
            pcdbid: 3,
            game_event_id,
            event_target_type: EventTargetType::Character,
        }
    }

    fn event(info: EventLogInfo, event_target_type: EventTargetType) -> GameEventLogEvent {
        GameEventLogEvent {
            info,
            event_target_type,
        }
    }

    #[test]
    fn register_game_event_log_ok() {
        let mut r = runner();
        let msg = r.run(Job::RegisterGameEventLog { req: req(ACC, 10) });
        assert_eq!(
            msg,
            Some(Msg::GameEventLogRegistered {
                req: req(ACC, 10),
                result: Ok(1)
            })
        );
        assert_eq!(r.0.logs.len(), 1);
    }

    #[test]
    fn register_game_event_log_zero_account() {
        let mut r = runner();
        let msg = r.run(Job::RegisterGameEventLog {
            req: req(Id128::ZERO, 10),
        });
        assert!(matches!(
            msg,
            Some(Msg::GameEventLogRegistered {
                result: Err(DbError { db_ret_value: 0 }),
                ..
            })
        ));
        assert!(r.0.logs.is_empty());
    }

    #[test]
    fn register_game_event_log_zero_game_event_id() {
        let mut r = runner();
        let msg = r.run(Job::RegisterGameEventLog { req: req(ACC, 0) });
        assert!(matches!(
            msg,
            Some(Msg::GameEventLogRegistered { result: Err(_), .. })
        ));
    }

    #[test]
    fn register_game_event_log_db_failure() {
        let mut r = runner();
        r.0.fail_next = Some(-3);
        let msg = r.run(Job::RegisterGameEventLog { req: req(ACC, 10) });
        assert!(matches!(
            msg,
            Some(Msg::GameEventLogRegistered {
                result: Err(DbError { db_ret_value: -3 }),
                ..
            })
        ));
    }

    #[test]
    fn process_character_game_event_log_makes_publications() {
        let mut r = runner();
        let log_id = r.0.register_game_event_log(ACC, 2, 3, 10).unwrap();
        let info = EventLogInfo {
            log_id,
            game_account_id: ACC,
            wid: 2,
            pcdbid: 3,
            game_event_id: 10,
        };
        let Some(Msg::GameEventLogProcessed { result: Ok(list), .. }) = r.run(Job::ProcessGameEventLog {
            event: event(info, EventTargetType::Character),
        }) else {
            panic!("no result");
        };
        assert_eq!(
            list.iter().map(|p| p.coupon_event_id).collect::<Vec<_>>(),
            [500, 501]
        );
        assert_eq!(r.0.load_coupon_publication_list().unwrap().len(), 2);
        assert!(r.0.load_game_event_log_list().unwrap().is_empty());
    }

    #[test]
    fn process_character_game_event_log_guard() {
        let mut r = runner();
        for bad in [
            EventLogInfo {
                log_id: 0,
                game_account_id: ACC,
                wid: 2,
                pcdbid: 3,
                game_event_id: 10,
            },
            EventLogInfo {
                log_id: 1,
                game_account_id: Id128::ZERO,
                wid: 2,
                pcdbid: 3,
                game_event_id: 10,
            },
            EventLogInfo {
                log_id: 1,
                game_account_id: ACC,
                wid: 0,
                pcdbid: 3,
                game_event_id: 10,
            },
            EventLogInfo {
                log_id: 1,
                game_account_id: ACC,
                wid: 2,
                pcdbid: 0,
                game_event_id: 10,
            },
            EventLogInfo {
                log_id: 1,
                game_account_id: ACC,
                wid: 2,
                pcdbid: 3,
                game_event_id: 0,
            },
        ] {
            let msg = r.run(Job::ProcessGameEventLog {
                event: event(bad, EventTargetType::Character),
            });
            assert!(matches!(
                msg,
                Some(Msg::GameEventLogProcessed {
                    result: Err(DbError { db_ret_value: 0 }),
                    ..
                })
            ));
        }
    }

    #[test]
    fn process_account_game_event_log_guard() {
        let mut r = runner();
        let bad = EventLogInfo {
            log_id: -1,
            game_account_id: ACC,
            wid: 0,
            pcdbid: 0,
            game_event_id: 10,
        };
        let msg = r.run(Job::ProcessGameEventLog {
            event: event(bad, EventTargetType::Account),
        });
        assert!(matches!(
            msg,
            Some(Msg::GameEventLogProcessed { result: Err(_), .. })
        ));
    }

    #[test]
    fn process_game_event_log_invalid_target_type_has_no_result() {
        let mut r = runner();
        let msg = r.run(Job::ProcessGameEventLog {
            event: event(EventLogInfo::default(), EventTargetType::Invalid),
        });
        assert_eq!(msg, None);
    }

    #[test]
    fn update_status_to_process_failure_guard_and_ok() {
        let mut r = runner();
        let log_id = r.0.register_game_event_log(ACC, 0, 0, 10).unwrap();
        let info = EventLogInfo {
            log_id,
            game_account_id: ACC,
            wid: 0,
            pcdbid: 0,
            game_event_id: 10,
        };
        let ok = r.run(Job::UpdateStatusToProcessFailure {
            event: event(info, EventTargetType::Account),
        });
        assert!(matches!(
            ok,
            Some(Msg::StatusToProcessFailureUpdated { result: Ok(()), .. })
        ));
        assert_eq!(r.0.load_retry_ready_game_event_log_list().unwrap(), [info]);
        let bad = EventLogInfo { wid: -1, ..info };
        let err = r.run(Job::UpdateStatusToProcessFailure {
            event: event(bad, EventTargetType::Account),
        });
        assert!(matches!(
            err,
            Some(Msg::StatusToProcessFailureUpdated { result: Err(_), .. })
        ));
    }

    #[test]
    fn update_status_to_publication_success_guard_and_ok() {
        let mut r = runner();
        let publication = PublicationInfo {
            publication_id: 1,
            game_account_id: ACC,
            coupon_event_id: 500,
        };
        r.0.publications
            .push((publication, MemoryPublicationStatus::Ready, None));
        let ok = r.run(Job::UpdateStatusToPublicationSuccess {
            publication,
            accept_tid: Some(77),
            reply: None,
        });
        assert!(matches!(
            ok,
            Some(Msg::StatusToPublicationUpdated {
                success: true,
                result: Ok(()),
                ..
            })
        ));
        assert_eq!(r.0.publications[0].1, MemoryPublicationStatus::Success);
        assert_eq!(r.0.publications[0].2, Some(77));
        let bad = PublicationInfo {
            coupon_event_id: 0,
            ..publication
        };
        let err = r.run(Job::UpdateStatusToPublicationSuccess {
            publication: bad,
            accept_tid: None,
            reply: None,
        });
        assert!(matches!(
            err,
            Some(Msg::StatusToPublicationUpdated {
                result: Err(DbError { db_ret_value: 0 }),
                ..
            })
        ));
    }

    #[test]
    fn update_status_to_publication_failure_guard_and_ok() {
        let mut r = runner();
        let publication = PublicationInfo {
            publication_id: 1,
            game_account_id: ACC,
            coupon_event_id: 500,
        };
        r.0.publications
            .push((publication, MemoryPublicationStatus::Ready, None));
        let ok = r.run(Job::UpdateStatusToPublicationFailure {
            publication,
            reply: None,
        });
        assert!(matches!(
            ok,
            Some(Msg::StatusToPublicationUpdated {
                success: false,
                result: Ok(()),
                ..
            })
        ));
        assert_eq!(r.0.publications[0].1, MemoryPublicationStatus::Failure);
        let bad = PublicationInfo {
            publication_id: 0,
            ..publication
        };
        let err = r.run(Job::UpdateStatusToPublicationFailure {
            publication: bad,
            reply: None,
        });
        assert!(matches!(
            err,
            Some(Msg::StatusToPublicationUpdated { result: Err(_), .. })
        ));
    }

    #[test]
    fn load_single_coupon_publication_no_row_gives_zero() {
        let mut r = runner();
        let msg = r.run(Job::LoadSingleCouponPublication {
            tid: 5,
            game_account_id: ACC,
            publication_id: 9,
        });
        assert_eq!(
            msg,
            Some(Msg::SingleCouponPublicationLoaded {
                tid: 5,
                game_account_id: ACC,
                publication_id: 9,
                result: Ok(0)
            })
        );
    }

    #[test]
    fn load_lists_report_db_failure() {
        let mut r = runner();
        r.0.fail_next = Some(4);
        assert_eq!(
            r.run(Job::LoadGameEventLogList),
            Some(Msg::GameEventLogListLoaded {
                result: Err(DbError { db_ret_value: 4 })
            })
        );
        assert_eq!(
            r.run(Job::LoadCouponPublicationList),
            Some(Msg::CouponPublicationListLoaded {
                result: Ok(Vec::new())
            })
        );
    }
}
