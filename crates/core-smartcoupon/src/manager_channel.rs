//! The channel to the manager daemon. C++ file: `ManagerChannel.cpp`.

use std::collections::HashMap;

use contract::{Command, Encode, SessionId};

use crate::Cx;
use crate::smart_coupon_daemon::SmartCouponDaemon;
use proto::smart_coupon_manager::{
    SmartCouponManagerFailReason, SmartCouponManagerHelloReq,
    SmartCouponManagerLoadRetryReadyGameEventLogListReq, SmartCouponManagerRetryCouponPublicationFail,
    SmartCouponManagerRetryCouponPublicationOk, SmartCouponManagerRetryCouponPublicationReq,
};

/// Sends a packet. A packet that does not fit gives a log line.
// LIFT: helper. The C++ `Session::Send` has no result.
pub(crate) fn send<P: Command + Encode>(cx: &mut Cx<'_>, session: SessionId, packet: &P) {
    if let Err(e) = cx.send(session, packet) {
        tracing::error!(session = session.raw(), cmd = P::CMD, error = %e, "send fail");
    }
}

/// PDB: `ManagerChannel` (base `Channel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerChannel {
    /// PDB: `_managerWid`. `ManagerChannel::GetId` (SmartCouponDaemon 0xEEC0) returns it.
    pub manager_wid: u16,
    /// PDB: `Channel::_session`.
    pub session: SessionId,
}

impl ManagerChannel {
    /// PDB: `ManagerChannel::SendRetryCouponPublicationOk` (SmartCouponDaemon 0xEB80).
    // PARITY: the C++ logs "invalid session; send fail" when the channel has no
    // connected session. The Rust channel leaves the daemon when its session closes.
    pub(crate) fn send_retry_coupon_publication_ok(self, cx: &mut Cx<'_>, tid: i64, accept_tid: i64) {
        send(
            cx,
            self.session,
            &SmartCouponManagerRetryCouponPublicationOk { tid, accept_tid },
        );
    }

    /// PDB: `ManagerChannel::SendRetryCouponPublicationFail` (SmartCouponDaemon 0xED20).
    pub(crate) fn send_retry_coupon_publication_fail(
        self,
        cx: &mut Cx<'_>,
        tid: i64,
        reason: SmartCouponManagerFailReason,
    ) {
        send(
            cx,
            self.session,
            &SmartCouponManagerRetryCouponPublicationFail {
                tid,
                fail_reason: reason,
            },
        );
    }
}

/// PDB: `ManagerSessionHandler`.
#[derive(Debug, Default)]
pub struct ManagerSessionHandler {
    /// The sessions of the manage listener. The value is `Session::GetChannel`.
    // LIFT: the C++ keeps the channel pointer in the session object.
    pub(crate) sessions: HashMap<SessionId, Option<ManagerChannel>>,
}

impl ManagerSessionHandler {
    /// True when `session` came from the manage listener.
    #[must_use]
    pub fn has_session(&self, session: SessionId) -> bool {
        self.sessions.contains_key(&session)
    }

    /// The channel of a session. PDB: `Session::GetChannel`.
    #[must_use]
    pub fn channel(&self, session: SessionId) -> Option<ManagerChannel> {
        self.sessions.get(&session).copied().flatten()
    }
}

impl SmartCouponDaemon {
    /// PDB: `ManagerSessionHandler::OnAccept` (SmartCouponDaemon 0xE7A0).
    pub(crate) fn manager_session_handler_on_accept(&mut self, session: SessionId) -> bool {
        tracing::info!(
            session_id = session.raw(),
            "[ManagerSessionHandler], accepted manager session"
        );
        self.manager_session_handler.sessions.insert(session, None);
        true
    }

    /// PDB: `ManagerSessionHandler::OnClose` (SmartCouponDaemon 0xE830).
    // BUG(fixed): 0xE830: the C++ sets `SmartCouponDaemon::_managerChannel` to null
    // when any authorized manager session closes. That drops the channel of a newer
    // session too. Fix: clear it only when it is the channel of this session.
    // Client sees: a manager daemon that said hello again keeps its replies.
    pub(crate) fn manager_session_handler_on_close(&mut self, session: SessionId) {
        match self.manager_session_handler.sessions.remove(&session).flatten() {
            Some(channel) => {
                if self.manager_channel.is_some_and(|c| c.session == session) {
                    self.manager_channel = None;
                }
                tracing::info!(
                    wid = channel.manager_wid,
                    session_id = session.raw(),
                    "[ManagerSessionHandler], closed connection with manager session"
                );
            }
            None => tracing::info!(
                session_id = session.raw(),
                "[ManagerSessionHandler], closed connection with unknown manager session"
            ),
        }
    }

    /// Returns false when the host must close the session.
    ///
    /// PDB: `ManagerSessionHandler::PacketHandler` (SmartCouponDaemon 0xE980).
    /// The handler table has the commands 1, 4 and 7.
    pub(crate) fn manager_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: contract::Frame<'_>,
    ) -> bool {
        let channel = self.manager_session_handler.channel(session);
        if channel.is_none() && frame.cmd != SmartCouponManagerHelloReq::CMD {
            tracing::error!(
                command = frame.cmd,
                session_id = session.raw(),
                "[ManagerSessionHandler], invalid packet command of not authorized session"
            );
            return false;
        }
        match frame.cmd {
            SmartCouponManagerHelloReq::CMD => self.handle_smart_coupon_manager_hello_req(cx, session, frame),
            SmartCouponManagerRetryCouponPublicationReq::CMD => {
                self.handle_smart_coupon_manager_retry_coupon_publication_req(cx, session, frame)
            }
            SmartCouponManagerLoadRetryReadyGameEventLogListReq::CMD => {
                self.handle_smart_coupon_manager_load_retry_ready_game_event_log_list_req(cx, session, frame)
            }
            _ => {
                tracing::error!(
                    command = frame.cmd,
                    manager_wid = channel.map_or(0, |c| c.manager_wid),
                    session_id = session.raw(),
                    "[ManagerSessionHandler], invalid manager packet command"
                );
                false
            }
        }
    }
}
