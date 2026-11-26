//! The job that sends one coupon publication to the NP gateway.
//! C++ file: `EventNotiJob.cpp`.
//!
//! ```text
//! INIT (0) --task 1--> EVENT_NOTI (1) --request sent--> wait
//!                                     --response / close--> FIN (2)
//! ```

use bloodlib::string_util::Id128;
use shared::np_channel2::ECommand;
use shared::string_util::{wcsieq, wtoi64};

use crate::Cx;
use crate::coupon_job::{CouponJob, JobDef};
use crate::game_event_worker::{
    RetryCouponPublicationReply, SendRetryCouponPublicationFailEvent, SendRetryCouponPublicationOkEvent,
};
use crate::np_service_channel::NpResponse;
use crate::smart_coupon_daemon::{Job, SmartCouponDaemon};
use crate::smart_coupon_db::PublicationInfo;
use proto::smart_coupon_manager::SmartCouponManagerFailReason;

/// PDB: `EventNotiJob::_def` (type 1, fin 2).
pub const EVENT_NOTI_JOB_DEF: JobDef = JobDef { job_type: 1, fin: 2 };

/// The job is new. PDB: state 0 of `EventNotiJob::work`.
// LIFT: the C++ has plain numbers for the states and the tasks.
pub const STATE_INIT: i32 = 0;
/// The job sent the request or will send it.
pub const STATE_EVENT_NOTI: i32 = 1;
/// The job is done.
pub const STATE_FIN: i32 = 2;

/// Task: send the request (in state 1).
pub const TASK_EVENT_NOTI_REQ: i32 = 0;
/// Task: start the job (in state 0).
pub const TASK_INIT: i32 = 1;
/// Task: handle the response of the NP gateway.
pub const TASK_EVENT_NOTI_RES: i32 = 2;
/// Task: the wait ended with no response.
pub const TASK_EVENT_NOTI_EXPIRE: i32 = 3;

/// PDB: `_managementReason` start value. The job did not set a result.
const MANAGEMENT_REASON_NOT_SET: i32 = -1;

/// The database call that the job leaves for the end.
// LIFT: the C++ calls the database in `eventNotiRes` and waits. The core
// pushes a job when the coupon job ends (see `event_noti_job_finalize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicationStatusUpdate {
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationSuccess`.
    Success {
        /// The accept id. `None` = the response has no such field.
        accept_tid: Option<i64>,
    },
    /// PDB: `SmartCouponDB::UpdateStatusToPublicationFailure`.
    Failure,
}

/// PDB: `EventNotiJob`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventNotiJob {
    /// PDB: base class `CouponJob`.
    pub base: CouponJob,
    /// PDB: `_gameAccountId`.
    pub game_account_id: Id128,
    /// PDB: `_couponEventId`.
    pub coupon_event_id: i32,
    /// PDB: `_publicationId`.
    pub publication_id: i64,
    /// PDB: `_acceptTid`.
    pub accept_tid: i64,
    /// PDB: `_fromManagementDaemon`.
    pub from_management_daemon: bool,
    /// PDB: `_managementTid`.
    pub management_tid: i64,
    /// PDB: `_managementReason`. -1 = not set, 0 = success, more = `SmartCouponManagerFailReason`.
    pub management_reason: i32,
    /// The database call to make when the job ends.
    // LIFT: see `PublicationStatusUpdate`.
    pub status_update: Option<PublicationStatusUpdate>,
}

impl Default for EventNotiJob {
    fn default() -> Self {
        Self::new()
    }
}

impl EventNotiJob {
    /// PDB: `EventNotiJob::EventNotiJob` (SmartCouponDaemon 0x99F0).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            base: CouponJob {
                id: 0,
                state: STATE_INIT,
                last_state: 0,
            },
            game_account_id: Id128::ZERO,
            coupon_event_id: 0,
            publication_id: 0,
            accept_tid: 0,
            from_management_daemon: false,
            management_tid: 0,
            management_reason: MANAGEMENT_REASON_NOT_SET,
            status_update: None,
        }
    }

    /// Sets the publication. `management_tid` more than 0 = the manager
    /// daemon asked for it and gets a reply.
    ///
    /// PDB: `EventNotiJob::Initialize` (SmartCouponDaemon 0x9AE0).
    pub fn initialize(
        &mut self,
        game_account_id: Id128,
        coupon_event_id: i32,
        publication_id: i64,
        management_tid: i64,
    ) -> bool {
        if !game_account_id.is_zero() && coupon_event_id != 0 && publication_id != 0 {
            self.game_account_id = game_account_id;
            self.coupon_event_id = coupon_event_id;
            self.publication_id = publication_id;
            if management_tid > 0 {
                self.from_management_daemon = true;
                self.management_tid = management_tid;
            }
            return true;
        }
        tracing::error!(
            jobid = self.base.id,
            r#type = EVENT_NOTI_JOB_DEF.job_type,
            state = self.base.state,
            acc = %game_account_id,
            coupon_event_id,
            publicationid = publication_id,
            management_tid,
            "[job], init fail; invalid parameter"
        );
        false
    }

    /// The publication row of the job.
    // LIFT: helper. The C++ gives the three members to each database call.
    #[must_use]
    pub const fn publication(&self) -> PublicationInfo {
        PublicationInfo {
            publication_id: self.publication_id,
            game_account_id: self.game_account_id,
            coupon_event_id: self.coupon_event_id,
        }
    }

    /// Makes the reply for the manager daemon. `None` = the job did not come
    /// from the manager daemon.
    ///
    /// PDB: `EventNotiJob::finalize` (SmartCouponDaemon 0x9CC0). The C++
    /// destructor calls it.
    pub fn finalize(&mut self) -> Option<RetryCouponPublicationReply> {
        if !self.from_management_daemon {
            return None;
        }
        if self.management_reason == MANAGEMENT_REASON_NOT_SET {
            tracing::error!(
                jobid = self.base.id,
                r#type = EVENT_NOTI_JOB_DEF.job_type,
                state = self.base.state,
                management_tid = self.management_tid,
                "[job], finalize fail; unknown error"
            );
            self.management_reason = 1;
        }
        if self.management_reason == 0 {
            tracing::debug!(
                jobid = self.base.id,
                management_tid = self.management_tid,
                accept_tid = self.accept_tid,
                "[job], post sendRetryCouponPublicationOkEvent"
            );
            return Some(RetryCouponPublicationReply::Ok(
                SendRetryCouponPublicationOkEvent {
                    tid: self.management_tid,
                    accept_tid: self.accept_tid,
                },
            ));
        }
        tracing::debug!(
            jobid = self.base.id,
            management_tid = self.management_tid,
            reason = self.management_reason,
            "[job], post sendRetryCouponPublicationFailEvent"
        );
        // The reason is 1 to 6 here. A value out of range gives UNKNOWN_ERROR.
        let reason = u16::try_from(self.management_reason).unwrap_or(1);
        Some(RetryCouponPublicationReply::Fail(
            SendRetryCouponPublicationFailEvent {
                tid: self.management_tid,
                reason: SmartCouponManagerFailReason(reason),
            },
        ))
    }

    /// PDB: `EventNotiJob::init` (SmartCouponDaemon 0x9F90).
    fn init(&mut self) -> bool {
        tracing::debug!(
            jobid = self.base.id,
            r#type = EVENT_NOTI_JOB_DEF.job_type,
            state = self.base.state,
            acc = %self.game_account_id,
            coupon_event_id = self.coupon_event_id,
            publicationid = self.publication_id,
            management_tid = self.management_tid,
            "[job], init ok"
        );
        self.base.transit(&EVENT_NOTI_JOB_DEF, STATE_EVENT_NOTI);
        true
    }

    /// Handles the response of the NP gateway.
    ///
    /// PDB: `EventNotiJob::eventNotiRes` (SmartCouponDaemon 0xA310).
    ///
    /// | Response | Result | Database |
    /// | --- | --- | --- |
    /// | status 200, or status 400 with reason `Success` | success | success update |
    /// | error code 5809 | success | success update |
    /// | error code 42, 5812, 30002 | failure (NP_ERROR) | none |
    /// | other | failure (NP_ERROR) | failure update |
    fn event_noti_res(&mut self, param: Option<&NpResponse>) -> bool {
        let def = &EVENT_NOTI_JOB_DEF;
        let Some(res) = param else {
            tracing::error!(
                jobid = self.base.id,
                r#type = def.job_type,
                state = self.base.state,
                "[job], null param"
            );
            self.base.transit(def, STATE_FIN);
            return true;
        };
        let reason = res.reason.as_deref();
        let mut success =
            res.status_code == 200 || (res.status_code == 400 && wcsieq("Success", reason.unwrap_or("null")));
        if !success {
            match res.error_code {
                5809 => success = true,
                42 | 5812 | 30002 => {}
                _ => self.status_update = Some(PublicationStatusUpdate::Failure),
            }
        }
        if !success {
            tracing::error!(
                jobid = self.base.id,
                r#type = def.job_type,
                state = self.base.state,
                np_tid = res.txn_id,
                cmd = res.command.0,
                msg_type = res.message_type as u8,
                status_code = res.status_code,
                reason = reason.unwrap_or("null"),
                error_code = res.error_code,
                "[job], event-noti res fail"
            );
            if self.from_management_daemon {
                self.management_reason =
                    i32::from(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_NP_ERROR.0);
            }
            self.base.transit(def, STATE_FIN);
            return true;
        }
        if res.command != ECommand::SRV_REWARDBROKER_EVENT_NOTI
            && res.command != ECommand::SRV_REWARD_REQUEST_REWARD_FOR_EVENT
        {
            // The reason stays "not set". `finalize` gives UNKNOWN_ERROR.
            tracing::error!(
                jobid = self.base.id,
                r#type = def.job_type,
                state = self.base.state,
                command = res.command.0,
                "[job], invalid sts cmd"
            );
        } else {
            let accept_tid = match res.accept_tid.as_deref() {
                Some(text) => {
                    self.accept_tid = wtoi64(text);
                    if self.accept_tid <= 0 {
                        tracing::error!(
                            jobid = self.base.id,
                            acc = %self.game_account_id,
                            coupon_event_id = self.coupon_event_id,
                            publication_id = self.publication_id,
                            accept_tid = self.accept_tid,
                            "[job], event-noti res ok; invalid accept-tid"
                        );
                    }
                    Some(self.accept_tid)
                }
                None => {
                    self.accept_tid = 0;
                    None
                }
            };
            tracing::debug!(
                jobid = self.base.id,
                r#type = def.job_type,
                state = self.base.state,
                acc = %self.game_account_id,
                coupon_event_id = self.coupon_event_id,
                publication_id = self.publication_id,
                accept_tid = self.accept_tid,
                "[job], event-noti res ok, np response"
            );
            self.status_update = Some(PublicationStatusUpdate::Success { accept_tid });
            tracing::debug!(
                jobid = self.base.id,
                r#type = def.job_type,
                state = self.base.state,
                "[job], event-noti res ok"
            );
            if self.from_management_daemon {
                self.management_reason = 0;
            }
        }
        self.base.transit(def, STATE_FIN);
        true
    }

    /// PDB: `EventNotiJob::eventNotiExpire` (SmartCouponDaemon 0xA9D0).
    // ❓ No lifted code gives task 3 to a job. `NPJobTransaction::Expire` gives task 2
    // with no response (see `event_noti_res`), so the manager gets UNKNOWN_ERROR, not TIMEOUT.
    fn event_noti_expire(&mut self) -> bool {
        tracing::error!(
            jobid = self.base.id,
            r#type = EVENT_NOTI_JOB_DEF.job_type,
            state = self.base.state,
            "[job], event-noti expire"
        );
        if self.from_management_daemon {
            self.management_reason = i32::from(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_TIMEOUT.0);
        }
        self.base.transit(&EVENT_NOTI_JOB_DEF, STATE_FIN);
        true
    }
}

impl SmartCouponDaemon {
    /// PDB: `EventNotiJob::work` (SmartCouponDaemon 0x9F10).
    pub(crate) fn event_noti_job_work(
        &mut self,
        cx: &mut Cx<'_>,
        job: &mut EventNotiJob,
        mut task: i32,
        param: Option<&NpResponse>,
    ) -> bool {
        let mut result = false;
        if job.base.state == STATE_INIT && task == TASK_INIT {
            result = job.init();
            task = TASK_EVENT_NOTI_REQ;
        }
        if job.base.state == STATE_EVENT_NOTI {
            match task {
                TASK_EVENT_NOTI_REQ => return self.event_noti_job_event_noti_req(cx, job),
                TASK_EVENT_NOTI_RES => return job.event_noti_res(param),
                TASK_EVENT_NOTI_EXPIRE => return job.event_noti_expire(),
                _ => {}
            }
        }
        result
    }

    /// Sends the request to the NP gateway. On success the job waits in state 1.
    ///
    /// PDB: `EventNotiJob::eventNotiReq` (SmartCouponDaemon 0xA0E0).
    fn event_noti_job_event_noti_req(&mut self, cx: &mut Cx<'_>, job: &mut EventNotiJob) -> bool {
        let def = &EVENT_NOTI_JOB_DEF;
        let changeover = self.config.np_reward_changeover_enable;
        match self.np_channel_mgr.np_serv_channel_mut() {
            None => {
                tracing::error!(
                    jobid = job.base.id,
                    r#type = def.job_type,
                    state = job.base.state,
                    "[job], event-noti req fail; npchannel is null"
                );
            }
            Some(ch) => {
                if ch.send_request_event_noti(
                    cx.out,
                    &job.base,
                    job.game_account_id,
                    job.coupon_event_id,
                    job.publication_id,
                    changeover,
                ) {
                    tracing::debug!(
                        jobid = job.base.id,
                        r#type = def.job_type,
                        state = job.base.state,
                        "[job], event-noti req ok"
                    );
                    return true;
                }
                tracing::error!(
                    jobid = job.base.id,
                    r#type = def.job_type,
                    state = job.base.state,
                    acc = %job.game_account_id,
                    coupon_event_id = job.coupon_event_id,
                    publication_id = job.publication_id,
                    "[job], event-noti req fail; unsent"
                );
            }
        }
        if job.from_management_daemon {
            job.management_reason =
                i32::from(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_NP_NOT_AVAILABLE.0);
        }
        job.base.transit(def, STATE_FIN);
        true
    }

    /// Ends a job: the status update goes to the database, the reply goes to
    /// the manager daemon.
    ///
    /// PDB: `EventNotiJob::~EventNotiJob` (SmartCouponDaemon 0x9A80), which
    /// calls `EventNotiJob::finalize` (0x9CC0).
    // PARITY: the manager daemon gets the reply after the database call, as in the C++.
    // The reply goes with the database job and comes back in `Msg::StatusToPublicationUpdated`.
    pub(crate) fn event_noti_job_finalize(&mut self, cx: &mut Cx<'_>, mut job: EventNotiJob) {
        let reply = job.finalize();
        let publication = job.publication();
        match job.status_update {
            Some(PublicationStatusUpdate::Success { accept_tid }) => {
                cx.job(Job::UpdateStatusToPublicationSuccess {
                    publication,
                    accept_tid,
                    reply,
                });
            }
            Some(PublicationStatusUpdate::Failure) => {
                cx.job(Job::UpdateStatusToPublicationFailure { publication, reply });
            }
            None => {
                if let Some(reply) = reply {
                    self.handle_retry_coupon_publication_reply(cx, reply);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::np_channel2::EMessageType;

    const ACC: Id128 = Id128([3; 16]);

    fn response(status_code: u32, reason: Option<&str>, error_code: i32) -> NpResponse {
        NpResponse {
            command: ECommand::SRV_REWARDBROKER_EVENT_NOTI,
            message_type: EMessageType::Response,
            txn_id: 1,
            complete: true,
            status_code,
            reason: reason.map(str::to_owned),
            error_code,
            accept_tid: Some("77".to_owned()),
        }
    }

    fn waiting_job(management_tid: i64) -> EventNotiJob {
        let mut job = EventNotiJob::new();
        assert!(job.initialize(ACC, 500, 9, management_tid));
        assert!(job.init());
        job
    }

    #[test]
    fn initialize_invalid_parameter() {
        let mut job = EventNotiJob::new();
        assert!(!job.initialize(Id128::ZERO, 500, 9, 0));
        assert!(!job.initialize(ACC, 0, 9, 0));
        assert!(!job.initialize(ACC, 500, 0, 0));
        assert!(!job.from_management_daemon);
    }

    #[test]
    fn initialize_management_tid_sets_from_management_daemon() {
        let mut job = EventNotiJob::new();
        assert!(job.initialize(ACC, 500, 9, 0));
        assert!(!job.from_management_daemon);
        assert!(job.initialize(ACC, 500, 9, 4));
        assert!(job.from_management_daemon);
        assert_eq!(job.management_tid, 4);
    }

    #[test]
    fn finalize_not_from_management_daemon() {
        let mut job = waiting_job(0);
        assert_eq!(job.finalize(), None);
    }

    #[test]
    fn finalize_reason_not_set_gives_unknown_error() {
        let mut job = waiting_job(4);
        assert_eq!(
            job.finalize(),
            Some(RetryCouponPublicationReply::Fail(
                SendRetryCouponPublicationFailEvent {
                    tid: 4,
                    reason: SmartCouponManagerFailReason::SMARTCOUPONMANAGER_UNKNOWN_ERROR
                }
            ))
        );
    }

    #[test]
    fn event_noti_res_null_param() {
        let mut job = waiting_job(4);
        assert!(job.event_noti_res(None));
        assert_eq!(job.base.state, STATE_FIN);
        assert_eq!(job.management_reason, MANAGEMENT_REASON_NOT_SET);
        assert_eq!(job.status_update, None);
    }

    #[test]
    fn event_noti_res_status_200() {
        let mut job = waiting_job(4);
        assert!(job.event_noti_res(Some(&response(200, None, 0))));
        assert_eq!(
            job.status_update,
            Some(PublicationStatusUpdate::Success { accept_tid: Some(77) })
        );
        assert_eq!(
            job.finalize(),
            Some(RetryCouponPublicationReply::Ok(
                SendRetryCouponPublicationOkEvent {
                    tid: 4,
                    accept_tid: 77
                }
            ))
        );
    }

    #[test]
    fn event_noti_res_status_400_reason_success() {
        let mut job = waiting_job(0);
        assert!(job.event_noti_res(Some(&response(400, Some("SUCCESS"), 1))));
        assert!(matches!(
            job.status_update,
            Some(PublicationStatusUpdate::Success { .. })
        ));
    }

    #[test]
    fn event_noti_res_status_400_no_reason_is_failure() {
        let mut job = waiting_job(4);
        assert!(job.event_noti_res(Some(&response(400, None, 1))));
        assert_eq!(job.status_update, Some(PublicationStatusUpdate::Failure));
        assert_eq!(job.management_reason, 6);
    }

    #[test]
    fn event_noti_res_error_5809_is_success() {
        let mut job = waiting_job(0);
        assert!(job.event_noti_res(Some(&response(500, Some("x"), 5809))));
        assert!(matches!(
            job.status_update,
            Some(PublicationStatusUpdate::Success { .. })
        ));
    }

    #[test]
    fn event_noti_res_error_42_5812_30002_no_db_update() {
        for error_code in [42, 5812, 30002] {
            let mut job = waiting_job(4);
            assert!(job.event_noti_res(Some(&response(500, Some("x"), error_code))));
            assert_eq!(job.status_update, None);
            assert_eq!(job.management_reason, 6);
            assert_eq!(job.base.state, STATE_FIN);
        }
    }

    #[test]
    fn event_noti_res_invalid_sts_cmd() {
        let mut job = waiting_job(4);
        let mut res = response(200, None, 0);
        res.command = ECommand::PING;
        assert!(job.event_noti_res(Some(&res)));
        assert_eq!(job.status_update, None);
        assert_eq!(job.management_reason, MANAGEMENT_REASON_NOT_SET);
        assert_eq!(job.base.state, STATE_FIN);
    }

    #[test]
    fn event_noti_res_no_accept_tid() {
        let mut job = waiting_job(4);
        let mut res = response(200, None, 0);
        res.accept_tid = None;
        assert!(job.event_noti_res(Some(&res)));
        assert_eq!(
            job.status_update,
            Some(PublicationStatusUpdate::Success { accept_tid: None })
        );
        assert_eq!(job.accept_tid, 0);
    }

    #[test]
    fn event_noti_res_invalid_accept_tid_is_kept() {
        let mut job = waiting_job(4);
        let mut res = response(200, None, 0);
        res.accept_tid = Some("abc".to_owned());
        assert!(job.event_noti_res(Some(&res)));
        assert_eq!(
            job.status_update,
            Some(PublicationStatusUpdate::Success { accept_tid: Some(0) })
        );
    }

    #[test]
    fn event_noti_expire_sets_timeout() {
        let mut job = waiting_job(4);
        assert!(job.event_noti_expire());
        assert_eq!(job.management_reason, 3);
        assert_eq!(job.base.state, STATE_FIN);
    }
}
