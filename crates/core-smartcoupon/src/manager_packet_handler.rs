//! The handlers of the manager daemon packets. C++ file: `ManagerPacketHandler.cpp`.

use bloodlib::string_util::Id128;
use contract::{Command, Frame, SessionId};

use crate::Cx;
use crate::error::DbError;
use crate::game_event_worker::RetryCouponPublicationEvent;
use crate::manager_channel::{ManagerChannel, send};
use crate::smart_coupon_daemon::{Job, SmartCouponDaemon};
use crate::smart_coupon_db::EventLogInfo;
use proto::smart_coupon_manager::{
    SmartCouponManagerFailReason, SmartCouponManagerHelloFail, SmartCouponManagerHelloOk,
    SmartCouponManagerHelloReq, SmartCouponManagerLoadRetryReadyGameEventLogListFail,
    SmartCouponManagerLoadRetryReadyGameEventLogListOk, SmartCouponManagerLoadRetryReadyGameEventLogListReq,
    SmartCouponManagerRetryCouponPublicationFail, SmartCouponManagerRetryCouponPublicationReq,
};

/// C++: `SMARTCOUPONMANAGER_PACKET_VERSION` (`ManagerPacketHandler.cpp`).
// LIFT: no PDB symbol. The binary uses the literal 2. The name is from the C++ lift.
const SMARTCOUPONMANAGER_PACKET_VERSION: i16 = 2;

impl SmartCouponDaemon {
    /// PDB: `HandleSmartCouponManager_HelloReq` (SmartCouponDaemon 0xEF40).
    ///
    /// | Guard | Reason |
    /// | --- | --- |
    /// | the session has a channel with an id that is not 0 | DUPLICATION_HELLO_REQ (8) |
    /// | the packet is short | SYSTEM_ERROR (2) |
    /// | version is not 2 | INVALID_PACKET_VERSION (9) |
    // BUG(fixed): 0xEF40: the C++ does not check the allocation of the channel.
    // Fix: the channel is a value. Client sees: same.
    pub(crate) fn handle_smart_coupon_manager_hello_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        let mut manager_wid = 0u16;
        let reason = 'fail: {
            if self
                .manager_session_handler
                .channel(session)
                .is_some_and(|c| c.manager_wid != 0)
            {
                tracing::error!(session = sid, "[mgr-ch], already hello req");
                break 'fail SmartCouponManagerFailReason::SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ;
            }
            let Ok(req) = frame.decode::<SmartCouponManagerHelloReq>() else {
                tracing::error!(session = sid, "[mgr-ch], failed to decompose packet, hello req");
                break 'fail SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR;
            };
            manager_wid = req.manager_wid;
            tracing::debug!(
                session = sid,
                smartcouponmanger_packet_version = req.version,
                manager_wid,
                "[mgr-ch], decomposed packet, hello req"
            );
            if req.version != SMARTCOUPONMANAGER_PACKET_VERSION {
                tracing::error!(
                    session = sid,
                    my_version = SMARTCOUPONMANAGER_PACKET_VERSION,
                    client_version = req.version,
                    "[mgr-ch], invalid packet version, hello req"
                );
                break 'fail SmartCouponManagerFailReason::SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION;
            }
            let channel = ManagerChannel { manager_wid, session };
            self.manager_session_handler
                .sessions
                .insert(session, Some(channel));
            self.set_manager_channel(Some(channel));
            send(cx, session, &SmartCouponManagerHelloOk {});
            tracing::info!(session = sid, manager_wid, "[mgr-ch], sent hello success ack");
            return true;
        };
        send(cx, session, &SmartCouponManagerHelloFail { fail_reason: reason });
        tracing::info!(
            session = sid,
            manager_wid,
            fail_reason = reason.0,
            "[mgr-ch], sent hello failure ack"
        );
        false
    }

    /// PDB: `HandleSmartCouponManager_RetryCouponPublicationReq` (SmartCouponDaemon 0xF2F0).
    ///
    /// | Guard | Reason |
    /// | --- | --- |
    /// | the packet is short | SYSTEM_ERROR (2) |
    /// | tid <= 0, account id zero or publication id <= 0 | INVALID_PARAMETER (7) |
    // PARITY: a short packet gives tid 0 in the fail packet. The C++ can give a tid that it read in part.
    // BUG(fixed): 0xF2F0: the C++ does not check the allocation of the event. It leaks
    // the event when the worker handle is null. Fix: the event is a value. Client sees: same.
    pub(crate) fn handle_smart_coupon_manager_retry_coupon_publication_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        if self.manager_session_handler.channel(session).is_none() {
            tracing::error!(session = sid, "[mgr-ch], not authed session");
            return false;
        }
        let mut tid = 0;
        let reason = match frame.decode::<SmartCouponManagerRetryCouponPublicationReq>() {
            Err(_) => {
                tracing::error!(session = sid, "[mgr-ch], failed to decompose packet");
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR
            }
            Ok(req) => {
                tid = req.tid;
                if req.tid > 0 && !Id128(req.game_account_id).is_zero() && req.publication_id > 0 {
                    self.retry_coupon_publication_event_handle_event(
                        cx,
                        RetryCouponPublicationEvent {
                            tid: req.tid,
                            game_account_id: Id128(req.game_account_id),
                            publication_id: req.publication_id,
                        },
                    );
                    return true;
                }
                tracing::error!(
                    session = sid,
                    cmd = frame.cmd,
                    tid = req.tid,
                    account_id = %Id128(req.game_account_id),
                    publication_id = req.publication_id,
                    "[mgr-ch], invalid parameter"
                );
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_INVALID_PARAMETER
            }
        };
        send(
            cx,
            session,
            &SmartCouponManagerRetryCouponPublicationFail {
                tid,
                fail_reason: reason,
            },
        );
        tracing::error!(
            session = sid,
            cmd = frame.cmd,
            tid,
            fail_reason = reason.0,
            "[mgr-ch], retry coupon publication failure ack"
        );
        true
    }

    /// PDB: `HandleSmartCouponManager_LoadRetryReadyGameEventLogListReq` (SmartCouponDaemon 0xF7F0),
    /// the part before the database call.
    ///
    /// | Guard | Reason |
    /// | --- | --- |
    /// | the packet is short | SYSTEM_ERROR (2) |
    /// | tid <= 0 | INVALID_PARAMETER (7) |
    pub(crate) fn handle_smart_coupon_manager_load_retry_ready_game_event_log_list_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        if self.manager_session_handler.channel(session).is_none() {
            tracing::error!(session = sid, "[mgr-ch], not authed session");
            return false;
        }
        let mut tid = 0;
        let reason = match frame.decode::<SmartCouponManagerLoadRetryReadyGameEventLogListReq>() {
            Err(_) => {
                tracing::error!(session = sid, "[mgr-ch], failed to decompose packet");
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR
            }
            Ok(req) if req.tid <= 0 => {
                tid = req.tid;
                tracing::error!(session = sid, cmd = frame.cmd, tid, "[mgr-ch], invalid parameter");
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_INVALID_PARAMETER
            }
            Ok(req) => {
                tracing::debug!(
                    session = sid,
                    cmd = frame.cmd,
                    tid = req.tid,
                    "[mgr-ch], load-retryready-game-event-log-list"
                );
                cx.job(Job::LoadRetryReadyGameEventLogList {
                    session,
                    tid: req.tid,
                });
                return true;
            }
        };
        Self::load_retry_ready_game_event_log_list_fail(cx, session, tid, reason);
        true
    }

    /// PDB: `HandleSmartCouponManager_LoadRetryReadyGameEventLogListReq` (SmartCouponDaemon 0xF7F0),
    /// the part after the database call.
    // PARITY: the rows start their work also when the manager session closed
    // in the wait. The C++ cannot see a close in the handler.
    pub(crate) fn retry_ready_game_event_log_list_loaded(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        tid: i64,
        result: Result<Vec<EventLogInfo>, DbError>,
    ) {
        let open = self.manager_session_handler.has_session(session);
        match result {
            Err(e) => {
                tracing::error!(
                    session = session.raw(),
                    cmd = SmartCouponManagerLoadRetryReadyGameEventLogListReq::CMD,
                    tid,
                    db_ret_value = e.db_ret_value,
                    "[mgr-ch], failed to LoadRetryReadyGameEventLogList"
                );
                if open {
                    let reason = SmartCouponManagerFailReason::SMARTCOUPONMANAGER_DB_ERROR;
                    Self::load_retry_ready_game_event_log_list_fail(cx, session, tid, reason);
                }
            }
            Ok(list) => {
                if !list.is_empty() {
                    let _ = self.game_event_manager_post_game_event_log_list(cx, &list);
                }
                if open {
                    send(
                        cx,
                        session,
                        &SmartCouponManagerLoadRetryReadyGameEventLogListOk { tid },
                    );
                    tracing::debug!(
                        session = session.raw(),
                        cmd = SmartCouponManagerLoadRetryReadyGameEventLogListReq::CMD,
                        tid,
                        count = list.len(),
                        "[mgr-ch], load-retryready-game-event-log-list success ack"
                    );
                }
            }
        }
    }

    /// The fail path of the load-retry-ready handler.
    // LIFT: helper. The C++ has this code at the end of the handler (0xF7F0).
    fn load_retry_ready_game_event_log_list_fail(
        cx: &mut Cx<'_>,
        session: SessionId,
        tid: i64,
        reason: SmartCouponManagerFailReason,
    ) {
        send(
            cx,
            session,
            &SmartCouponManagerLoadRetryReadyGameEventLogListFail {
                tid,
                fail_reason: reason,
            },
        );
        tracing::error!(
            session = session.raw(),
            cmd = SmartCouponManagerLoadRetryReadyGameEventLogListReq::CMD,
            tid,
            fail_reason = reason.0,
            "[mgr-ch], load-retryready-game-event-log-list failure ack"
        );
    }
}
