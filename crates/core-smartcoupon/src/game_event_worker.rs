//! The events of the game event worker. C++ file: `GameEventWorker.cpp`.
//!
//! The C++ posts event objects to a worker IOCP and each `HandleEvent` calls
//! the database and waits. The core runs each event at once on the shard.
//! Where the C++ waits for the database, the core pushes a [`Job`] and
//! continues in the `Msg` of the result.
//!
//! | C++ event | Start | Continue |
//! | --- | --- | --- |
//! | `GameEventLogEvent` | `game_event_log_event_handle_event` | `game_event_log_processed` |
//! | `SendPublicationEvent` | `send_publication_event_handle_event` | none |
//! | `RetryCouponPublicationEvent` | `retry_coupon_publication_event_handle_event` | `single_coupon_publication_loaded` |
//!
//! The worker threads (`GameEventWorker::run`, 0xB410) are not here.

use bloodlib::string_util::Id128;

use crate::Cx;
use crate::error::DbError;
use crate::event_noti_job::{EventNotiJob, TASK_INIT};
use crate::smart_coupon_daemon::{Job, SmartCouponDaemon};
use crate::smart_coupon_db::{EventLogInfo, PublicationInfo};
use proto::smart_coupon_manager::SmartCouponManagerFailReason;

/// The target of a game event. PDB: `GameEventLogEvent::_eventTargetType`.
// LIFT: the C++ has the plain numbers 0, 1 and 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EventTargetType {
    /// The row has only one of `wid` and `pcdbid`.
    Invalid = 0,
    /// `wid` and `pcdbid` are 0.
    Account = 1,
    /// `wid` and `pcdbid` are not 0.
    Character = 2,
}

impl EventTargetType {
    /// The type of a row that the database gave.
    ///
    /// PDB: part of `GameEventManager::PostGameEventLogList` (SmartCouponDaemon 0xB140).
    #[must_use]
    pub const fn of(info: &EventLogInfo) -> Self {
        if info.wid == 0 && info.pcdbid == 0 {
            Self::Account
        } else if info.wid != 0 && info.pcdbid != 0 {
            Self::Character
        } else {
            Self::Invalid
        }
    }
}

/// PDB: `GameEventLogEvent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEventLogEvent {
    /// PDB: `_logId`, `_gameAccountId`, `_wid`, `_pcdbid`, `_gameEventId`.
    pub info: EventLogInfo,
    /// PDB: `_eventTargetType`.
    pub event_target_type: EventTargetType,
}

impl GameEventLogEvent {
    /// PDB: `GameEventLogEvent::EventId` (SmartCouponDaemon 0x7D80).
    pub const EVENT_ID: u32 = 128;
}

/// PDB: `SendPublicationEvent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendPublicationEvent {
    /// PDB: `_publicationId`.
    pub publication_id: i64,
    /// PDB: `_gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `_couponEventId`.
    pub coupon_event_id: i32,
    /// PDB: `_managementTid`. More than 0 = the manager daemon gets a reply.
    pub management_tid: i64,
}

impl SendPublicationEvent {
    /// PDB: `SendPublicationEvent::EventId` (SmartCouponDaemon 0xAA90).
    pub const EVENT_ID: u32 = 129;
}

/// PDB: `RetryCouponPublicationEvent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryCouponPublicationEvent {
    /// PDB: `_tid`.
    pub tid: i64,
    /// PDB: `_gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `_publicationId`.
    pub publication_id: i64,
}

impl RetryCouponPublicationEvent {
    /// PDB: `RetryCouponPublicationEvent::EventId` (SmartCouponDaemon 0xEF00).
    pub const EVENT_ID: u32 = 130;
}

/// PDB: `SendRetryCouponPublicationOkEvent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendRetryCouponPublicationOkEvent {
    /// PDB: `_tid`.
    pub tid: i64,
    /// PDB: `_acceptTid`.
    pub accept_tid: i64,
}

impl SendRetryCouponPublicationOkEvent {
    /// PDB: `SendRetryCouponPublicationOkEvent::EventId` (SmartCouponDaemon 0x9970).
    pub const EVENT_ID: u32 = 131;
}

/// PDB: `SendRetryCouponPublicationFailEvent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendRetryCouponPublicationFailEvent {
    /// PDB: `_tid`.
    pub tid: i64,
    /// PDB: `_reason`.
    pub reason: SmartCouponManagerFailReason,
}

impl SendRetryCouponPublicationFailEvent {
    /// PDB: `SendRetryCouponPublicationFailEvent::EventId` (SmartCouponDaemon 0x99B0).
    pub const EVENT_ID: u32 = 132;
}

/// The reply to a retry request of the manager daemon.
// LIFT: the two C++ reply events as one value, so that a database job can carry it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryCouponPublicationReply {
    /// The NP gateway accepted the publication.
    Ok(SendRetryCouponPublicationOkEvent),
    /// The retry failed.
    Fail(SendRetryCouponPublicationFailEvent),
}

impl SmartCouponDaemon {
    /// Starts one `GameEventLogEvent` for each row.
    ///
    /// PDB: `GameEventManager::PostGameEventLogList` (SmartCouponDaemon 0xB140).
    // PARITY: the C++ returns false when the worker IOCP handle is null. The core has no handle.
    pub(crate) fn game_event_manager_post_game_event_log_list(
        &mut self,
        cx: &mut Cx<'_>,
        list: &[EventLogInfo],
    ) -> bool {
        for (index, info) in list.iter().enumerate() {
            let event = GameEventLogEvent {
                info: *info,
                event_target_type: EventTargetType::of(info),
            };
            tracing::debug!(
                event_log_id = info.log_id,
                index,
                count = list.len(),
                "post game-event-log-list, post"
            );
            self.game_event_log_event_handle_event(cx, event);
        }
        true
    }

    /// PDB: `GameEventLogEvent::HandleEvent` (SmartCouponDaemon 0xB6E0), the part before the database call.
    pub(crate) fn game_event_log_event_handle_event(&mut self, cx: &mut Cx<'_>, event: GameEventLogEvent) {
        let info = &event.info;
        tracing::debug!(
            log_id = info.log_id,
            acc = %info.game_account_id,
            wid = info.wid,
            pcdbid = info.pcdbid,
            game_event_id = info.game_event_id,
            "[event-log], handle event"
        );
        if event.event_target_type == EventTargetType::Invalid {
            tracing::error!(
                log_id = info.log_id,
                acc = %info.game_account_id,
                wid = info.wid,
                pcdbid = info.pcdbid,
                game_event_id = info.game_event_id,
                target_type = event.event_target_type as u8,
                "[event-log], handle event, fail, invalid target type"
            );
            return;
        }
        cx.job(Job::ProcessGameEventLog { event });
    }

    /// PDB: `GameEventLogEvent::HandleEvent` (SmartCouponDaemon 0xB6E0), the part after the database call.
    pub(crate) fn game_event_log_processed(
        &mut self,
        cx: &mut Cx<'_>,
        event: GameEventLogEvent,
        result: Result<Vec<PublicationInfo>, DbError>,
    ) {
        let info = &event.info;
        let list = match result {
            Ok(list) => list,
            Err(e) => {
                tracing::error!(
                    log_id = info.log_id,
                    acc = %info.game_account_id,
                    wid = info.wid,
                    pcdbid = info.pcdbid,
                    game_event_id = info.game_event_id,
                    db_ret_value = e.db_ret_value,
                    "[event-log], handle game event log, failed in db"
                );
                cx.job(Job::UpdateStatusToProcessFailure { event });
                return;
            }
        };
        for publication in list {
            // BUG(fixed): 0xBC19: the C++ reads the event for the log line after it
            // posted the event. A worker can free it first. Fix: the values are
            // copies. Client sees: same.
            tracing::debug!(
                publication_id = publication.publication_id,
                acc = %publication.game_account_id,
                coupon_event_id = publication.coupon_event_id,
                "[event-log], post publication event"
            );
            self.send_publication_event_handle_event(
                cx,
                SendPublicationEvent {
                    publication_id: publication.publication_id,
                    game_account_id: publication.game_account_id,
                    coupon_event_id: publication.coupon_event_id,
                    management_tid: 0,
                },
            );
        }
    }

    /// PDB: `GameEventLogEvent::HandleEvent` (SmartCouponDaemon 0xB6E0), the result of `UpdateStatusToProcessFailure`.
    pub(crate) fn status_to_process_failure_updated(event: &GameEventLogEvent, result: Result<(), DbError>) {
        if let Err(e) = result {
            let info = &event.info;
            tracing::error!(
                log_id = info.log_id,
                acc = %info.game_account_id,
                wid = info.wid,
                pcdbid = info.pcdbid,
                game_event_id = info.game_event_id,
                db_ret_value = e.db_ret_value,
                "[event-log], handle game event log, db update fail"
            );
        }
    }

    /// Makes an `EventNotiJob` for one publication and starts it.
    ///
    /// PDB: `SendPublicationEvent::HandleEvent` (SmartCouponDaemon 0xBE30).
    pub(crate) fn send_publication_event_handle_event(&mut self, cx: &mut Cx<'_>, ev: SendPublicationEvent) {
        tracing::debug!(
            acc = %ev.game_account_id,
            publication_id = ev.publication_id,
            coupon_event_id = ev.coupon_event_id,
            "[publication-event], handle event start"
        );
        let mut job = EventNotiJob::new();
        if !job.initialize(
            ev.game_account_id,
            ev.coupon_event_id,
            ev.publication_id,
            ev.management_tid,
        ) {
            tracing::error!(
                acc = %ev.game_account_id,
                publication_id = ev.publication_id,
                coupon_event_id = ev.coupon_event_id,
                "[publication-event], handle event fail, init job fail"
            );
            if ev.management_tid > 0 {
                let reason = SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR;
                tracing::debug!(
                    tid = ev.management_tid,
                    fail_reason = reason.0,
                    "[publication-event], handle event, post retry-coupon-publication-fail-event"
                );
                self.handle_retry_coupon_publication_reply(
                    cx,
                    RetryCouponPublicationReply::Fail(SendRetryCouponPublicationFailEvent {
                        tid: ev.management_tid,
                        reason,
                    }),
                );
            }
            return;
        }
        match self.job_mgr.register(job) {
            Some(jobid) => {
                // `CouponJob::execute(1, nullptr)`. A job that ends here leaves the table.
                let _ = self.job_manager_execute_w(cx, jobid, TASK_INIT, None);
                tracing::debug!(
                    acc = %ev.game_account_id,
                    publication_id = ev.publication_id,
                    coupon_event_id = ev.coupon_event_id,
                    "[publication-event], handle event end"
                );
            }
            None => {
                tracing::error!(
                    acc = %ev.game_account_id,
                    publication_id = ev.publication_id,
                    coupon_event_id = ev.coupon_event_id,
                    "[publication-event], handle event fail, start job fail"
                );
                // The C++ drops the job here. Its destructor sends the reply.
                self.event_noti_job_finalize(cx, job);
            }
        }
    }

    /// PDB: `RetryCouponPublicationEvent::HandleEvent` (SmartCouponDaemon 0xC2F0), the part before the database call.
    pub(crate) fn retry_coupon_publication_event_handle_event(
        &mut self,
        cx: &mut Cx<'_>,
        ev: RetryCouponPublicationEvent,
    ) {
        tracing::debug!(
            tid = ev.tid,
            acc = %ev.game_account_id,
            publication_id = ev.publication_id,
            "[retry-coupon-publication], handle event"
        );
        cx.job(Job::LoadSingleCouponPublication {
            tid: ev.tid,
            game_account_id: ev.game_account_id,
            publication_id: ev.publication_id,
        });
    }

    /// PDB: `RetryCouponPublicationEvent::HandleEvent` (SmartCouponDaemon 0xC2F0), the part after the database call.
    ///
    /// | Result | Reply |
    /// | --- | --- |
    /// | database error | Fail, DB_ERROR (4) |
    /// | coupon event id 0 | Fail, NO_SUCH_PUBLICATIONID (10) |
    /// | other | none here; a `SendPublicationEvent` starts |
    pub(crate) fn single_coupon_publication_loaded(
        &mut self,
        cx: &mut Cx<'_>,
        ev: RetryCouponPublicationEvent,
        result: Result<i32, DbError>,
    ) {
        let reason = match result {
            Err(e) => {
                tracing::error!(
                    tid = ev.tid,
                    acc = %ev.game_account_id,
                    publication_id = ev.publication_id,
                    db_ret_value = e.db_ret_value,
                    "[retry-coupon-publication], handle event, failed to load"
                );
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_DB_ERROR
            }
            Ok(0) => SmartCouponManagerFailReason::SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID,
            Ok(coupon_event_id) => {
                tracing::debug!(
                    publication_id = ev.publication_id,
                    acc = %ev.game_account_id,
                    coupon_event_id,
                    management_tid = ev.tid,
                    "[retry-coupon-publication], handle event, post publication-event"
                );
                self.send_publication_event_handle_event(
                    cx,
                    SendPublicationEvent {
                        publication_id: ev.publication_id,
                        game_account_id: ev.game_account_id,
                        coupon_event_id,
                        management_tid: ev.tid,
                    },
                );
                return;
            }
        };
        tracing::debug!(
            tid = ev.tid,
            fail_reason = reason.0,
            "[retry-coupon-publication], handle event, post retry-coupon-publication-fail-event"
        );
        self.handle_retry_coupon_publication_reply(
            cx,
            RetryCouponPublicationReply::Fail(SendRetryCouponPublicationFailEvent { tid: ev.tid, reason }),
        );
    }

    /// Sends the reply to the manager daemon.
    ///
    /// PDB: `SendRetryCouponPublicationOkEvent::HandleEvent` (SmartCouponDaemon 0xC6E0).
    /// PDB: `SendRetryCouponPublicationFailEvent::HandleEvent` (SmartCouponDaemon 0xC7D0).
    pub(crate) fn handle_retry_coupon_publication_reply(
        &mut self,
        cx: &mut Cx<'_>,
        reply: RetryCouponPublicationReply,
    ) {
        match (reply, self.manager_channel) {
            (RetryCouponPublicationReply::Ok(ev), Some(ch)) => {
                ch.send_retry_coupon_publication_ok(cx, ev.tid, ev.accept_tid);
            }
            (RetryCouponPublicationReply::Fail(ev), Some(ch)) => {
                ch.send_retry_coupon_publication_fail(cx, ev.tid, ev.reason);
            }
            (RetryCouponPublicationReply::Ok(ev), None) => tracing::error!(
                tid = ev.tid,
                accept_tid = ev.accept_tid,
                "[retry-coupon-publication-ok-event], handle event, invalid management channel"
            ),
            (RetryCouponPublicationReply::Fail(ev), None) => tracing::error!(
                tid = ev.tid,
                reason = ev.reason.0,
                "[retry-coupon-publication-fail-event], handle event, invalid management channel"
            ),
        }
    }

    /// The result of the status update that an `EventNotiJob` left for its end.
    ///
    /// PDB: `EventNotiJob::eventNotiRes` (SmartCouponDaemon 0xA310), the two
    /// database calls. The reply of `EventNotiJob::finalize` goes out after them.
    pub(crate) fn status_to_publication_updated(
        &mut self,
        cx: &mut Cx<'_>,
        publication: &PublicationInfo,
        success: bool,
        reply: Option<RetryCouponPublicationReply>,
        result: Result<(), DbError>,
    ) {
        if let Err(e) = result {
            if success {
                tracing::error!(
                    acc = %publication.game_account_id,
                    coupon_event_id = publication.coupon_event_id,
                    publication_id = publication.publication_id,
                    db_ret_value = e.db_ret_value,
                    "[job], event-noti res ok, db update fail"
                );
            } else {
                tracing::error!(
                    acc = %publication.game_account_id,
                    coupon_event_id = publication.coupon_event_id,
                    publication_id = publication.publication_id,
                    db_ret_value = e.db_ret_value,
                    "[job], event-noti res fail, db update fail"
                );
            }
        }
        if let Some(reply) = reply {
            self.handle_retry_coupon_publication_reply(cx, reply);
        }
    }
}
