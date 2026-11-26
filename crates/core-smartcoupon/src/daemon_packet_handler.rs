//! The handlers of the game daemon packets. C++ file: `DaemonPacketHandler.cpp`.

use std::net::IpAddr;

use bloodlib::string_util::Id128;
use contract::{Frame, SessionId};
use shared::coupon_game_event_config::SmartCouponDaemonType;

use crate::Cx;
use crate::daemon_channel::GameEventDaemonId;
use crate::error::DbError;
use crate::game_event_worker::{EventTargetType, GameEventLogEvent};
use crate::manager_channel::send;
use crate::smart_coupon_daemon::{Job, RegisterGameEventLogReq, SmartCouponDaemon};
use crate::smart_coupon_db::EventLogInfo;
use proto::smart_coupon::{
    SmartCouponFailReason, SmartCouponGameEventByAccountFail, SmartCouponGameEventByAccountOk,
    SmartCouponGameEventByAccountReq, SmartCouponGameEventByCharacterFail, SmartCouponGameEventByCharacterOk,
    SmartCouponGameEventByCharacterReq, SmartCouponHelloFail, SmartCouponHelloOk, SmartCouponHelloReq,
};

/// The name of a daemon type for a log line.
// BUG(fixed): 0x7DC0: the C++ reads `SmartCouponDaemonTypeDesc` (2 names, 0x835F8)
// with the type byte of the peer. A type of 2 or more reads past the table.
// Fix: an unknown type gives "unknown". Client sees: same.
fn daemon_type_desc(daemon_type: u8) -> &'static str {
    SmartCouponDaemonType::from_u8(daemon_type).map_or("unknown", SmartCouponDaemonType::desc)
}

/// C++: `SMARTCOUPON_PACKET_VERSION` (`DaemonPacketHandler.cpp`).
// LIFT: no PDB symbol. The binary uses the literal 1. The name is from the C++ lift.
const SMARTCOUPON_PACKET_VERSION: i16 = 1;

impl SmartCouponDaemon {
    /// PDB: `HandleSmartCoupon_HelloReq` (SmartCouponDaemon 0x7DC0).
    ///
    /// | Guard | Reply |
    /// | --- | --- |
    /// | the session has a channel | none |
    /// | the packet is short | HelloFail SYSTEM_ERROR (2) |
    /// | version is not 1 | HelloFail INVALID_PACKET_VERSION (9) |
    /// | the service is not available | HelloFail SERVICE_NOT_AVAILABLE (8) |
    /// | the list has no such world | HelloFail SYSTEM_ERROR (2) |
    /// | the peer address is not the list address | HelloFail IP_ADDRESS_MISMATCH (0xB) |
    /// | the world has a session | HelloFail DUPLICATED_WORLD (0xD), old session closes |
    ///
    /// Each row returns false.
    pub(crate) fn handle_smart_coupon_hello_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        if self.daemon_channel_mgr.channel_of(session).is_some() {
            tracing::error!(session = sid, "already authed session");
            return false;
        }
        let fail = |cx: &mut Cx<'_>, reason| {
            send(cx, session, &SmartCouponHelloFail { reason });
            false
        };
        let Ok(req) = frame.decode::<SmartCouponHelloReq>() else {
            tracing::error!(session = sid, "failed to decompose packet");
            return fail(cx, SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR);
        };
        if req.packet_version != SMARTCOUPON_PACKET_VERSION {
            tracing::error!(
                world_id = req.world_id,
                packet_version = SMARTCOUPON_PACKET_VERSION,
                client_version = req.packet_version,
                "invalid packet version"
            );
            return fail(
                cx,
                SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION,
            );
        }
        let desc = daemon_type_desc(req.daemon_type);
        if !self.service_available {
            tracing::error!(
                packet_version = req.packet_version,
                daemon_type = desc,
                daemon_type_id = req.daemon_type,
                world_id = req.world_id,
                internal_port = req.internal_port,
                "service not available"
            );
            return fail(cx, SmartCouponFailReason::SMARTCOUPON_SERVICE_NOT_AVAILABLE);
        }
        tracing::debug!(
            packet_version = req.packet_version,
            daemon_type = desc,
            daemon_type_id = req.daemon_type,
            world_id = req.world_id,
            internal_port = req.internal_port,
            "decomposed packet"
        );
        let daemon_id = GameEventDaemonId {
            daemon_type: req.daemon_type,
            // The C++ copies the 16 bits of the world id.
            wid: u16::from_le_bytes(req.world_id.to_le_bytes()),
            reserved: 0,
        };
        let peer = self.daemon_channel_mgr.sessions.get(&session).map(|s| s.peer);
        let Some(daemon) = self.daemon_channel_mgr.find_daemon_mut(daemon_id) else {
            tracing::error!(world_id = req.world_id, "register world fail, not capable world");
            return fail(cx, SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR);
        };
        if peer != Some(IpAddr::V4(daemon.addr)) {
            tracing::error!(
                world_id = req.world_id,
                ip = ?peer,
                required_ip = %daemon.addr,
                "register world fail, ip validation fail"
            );
            return fail(
                cx,
                SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH,
            );
        }
        if let Some(old_session) = daemon.session {
            tracing::error!(
                old_session = old_session.raw(),
                "register world fail, session already exists"
            );
            // BUG(fixed): 0x81BD: the C++ makes a new channel but gives the old one to
            // `ReplaceDaemon`. The list keeps the old channel with its session until the
            // close of the old session is done. Fix: the list entry loses its session
            // at once. Client sees: a new hello right after this one succeeds with no
            // wait for the close of the old session.
            let _ = self.daemon_channel_mgr.replace_daemon(daemon_id);
            Self::d_channel_close(cx, old_session);
            tracing::debug!(old_session = old_session.raw(), "close old session");
            return fail(cx, SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD);
        }
        daemon.session = Some(session);
        let addr = daemon.addr;
        if let Some(s) = self.daemon_channel_mgr.sessions.get_mut(&session) {
            s.channel = Some(daemon_id.key());
        }
        send(cx, session, &SmartCouponHelloOk {});
        tracing::info!(
            daemon_type = desc,
            daemon_type_id = req.daemon_type,
            wid = daemon_id.wid,
            ip = %addr,
            "hello success"
        );
        true
    }

    /// PDB: `HandleSmartCoupon_GameEventByCharacterReq` (SmartCouponDaemon 0x8360),
    /// the part before the database call.
    ///
    /// | Guard | Reason |
    /// | --- | --- |
    /// | the packet is short | SYSTEM_ERROR (2) |
    /// | account id zero, wid <= 0, wid is not the channel wid, pcdbid <= 0 or event id <= 0 | INVALID_PARAMETER (7) |
    /// | the config has no such event | INVALID_PARAMETER (7) |
    /// | the event is for a different daemon type | INVALID_PARAMETER (7) |
    // PARITY: a short packet gives tid 0 in the fail packet. The C++ can give a tid that it read in part.
    pub(crate) fn handle_smart_coupon_game_event_by_character_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        let Some(channel) = self.daemon_channel_mgr.channel_of(session).copied() else {
            tracing::error!(session = sid, "[packet], not authed session");
            return false;
        };
        let Ok(req) = frame.decode::<SmartCouponGameEventByCharacterReq>() else {
            tracing::error!(session = sid, "[packet], failed to decompose packet");
            Self::game_event_fail(
                cx,
                session,
                EventTargetType::Character,
                0,
                SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR,
            );
            return true;
        };
        let channel_wid = channel.daemon_id.wid;
        let req = RegisterGameEventLogReq {
            session,
            tid: req.tid,
            game_account_id: Id128(req.game_account_id),
            wid: req.wid,
            pcdbid: req.pcdbid,
            game_event_id: req.game_event_id,
            event_target_type: EventTargetType::Character,
        };
        let invalid = req.game_account_id.is_zero()
            || req.wid <= 0
            || i32::from(req.wid) != i32::from(channel_wid)
            || req.pcdbid <= 0
            || req.game_event_id <= 0;
        self.register_game_event_log(cx, req, invalid, channel.daemon_id);
        true
    }

    /// PDB: `HandleSmartCoupon_GameEventByAccountReq` (SmartCouponDaemon 0x8E80),
    /// the part before the database call.
    ///
    /// | Guard | Reason |
    /// | --- | --- |
    /// | the packet is short | SYSTEM_ERROR (2) |
    /// | account id zero or event id <= 0 | INVALID_PARAMETER (7) |
    /// | the config has no such event | INVALID_PARAMETER (7) |
    /// | the event is for a different daemon type | INVALID_PARAMETER (7) |
    // BUG(fixed): 0x8E80: one C++ log line of this handler says "game-event-by-char".
    // Fix: the log lines say "game-event-by-acc". Client sees: same.
    pub(crate) fn handle_smart_coupon_game_event_by_account_req(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        let Some(channel) = self.daemon_channel_mgr.channel_of(session).copied() else {
            tracing::error!(session = sid, "[packet], not authed session");
            return false;
        };
        let Ok(req) = frame.decode::<SmartCouponGameEventByAccountReq>() else {
            tracing::error!(session = sid, "[packet], failed to decompose packet");
            Self::game_event_fail(
                cx,
                session,
                EventTargetType::Account,
                0,
                SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR,
            );
            return true;
        };
        let req = RegisterGameEventLogReq {
            session,
            tid: req.tid,
            game_account_id: Id128(req.game_account_id),
            wid: 0,
            pcdbid: 0,
            game_event_id: req.game_event_id,
            event_target_type: EventTargetType::Account,
        };
        let invalid = req.game_account_id.is_zero() || req.game_event_id <= 0;
        self.register_game_event_log(cx, req, invalid, channel.daemon_id);
        true
    }

    /// The guards that the two game event handlers share, then the database job.
    // LIFT: helper. The two C++ handlers (0x8360, 0x8E80) have the same code after the first guard.
    fn register_game_event_log(
        &mut self,
        cx: &mut Cx<'_>,
        req: RegisterGameEventLogReq,
        invalid: bool,
        channel_id: GameEventDaemonId,
    ) {
        let sid = req.session.raw();
        let reason = 'fail: {
            if invalid {
                tracing::error!(
                    session = sid,
                    tid = req.tid,
                    wid = req.wid,
                    channel_wid = channel_id.wid,
                    account_id = %req.game_account_id,
                    pcdbid = req.pcdbid,
                    game_event_id = req.game_event_id,
                    "[packet], invalid parameter"
                );
                break 'fail SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER;
            }
            let Some(info) = self.game_event_config.find_game_event_info(req.game_event_id) else {
                tracing::error!(
                    session = sid,
                    tid = req.tid,
                    account_id = %req.game_account_id,
                    game_event_id = req.game_event_id,
                    "[packet], invalid game event id"
                );
                break 'fail SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER;
            };
            if info.daemon_type as u8 != channel_id.daemon_type {
                tracing::error!(
                    session = sid,
                    tid = req.tid,
                    account_id = %req.game_account_id,
                    game_event_id = req.game_event_id,
                    config_type = info.daemon_type as u8,
                    channel_type = channel_id.daemon_type,
                    "[packet], invalid daemon type"
                );
                break 'fail SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER;
            }
            tracing::debug!(
                session = sid,
                tid = req.tid,
                wid = req.wid,
                account_id = %req.game_account_id,
                pcdbid = req.pcdbid,
                game_event_id = req.game_event_id,
                "[packet], decomposed packet"
            );
            cx.job(Job::RegisterGameEventLog { req });
            return;
        };
        Self::game_event_fail(cx, req.session, req.event_target_type, req.tid, reason);
    }

    /// PDB: `HandleSmartCoupon_GameEventByCharacterReq` (SmartCouponDaemon 0x8360) and
    /// `HandleSmartCoupon_GameEventByAccountReq` (0x8E80), the part after the database call.
    // PARITY: the C++ handler waits for the database, so its session cannot close
    // before the reply. Here the session can close in the wait. Then the core sends
    // no reply. The log row is in the database, so the event continues.
    pub(crate) fn game_event_log_registered(
        &mut self,
        cx: &mut Cx<'_>,
        req: RegisterGameEventLogReq,
        result: Result<i64, DbError>,
    ) {
        let open = self.daemon_channel_mgr.has_session(req.session);
        let log_id = match result {
            Ok(log_id) => log_id,
            Err(e) => {
                tracing::error!(
                    session = req.session.raw(),
                    tid = req.tid,
                    account_id = %req.game_account_id,
                    game_event_id = req.game_event_id,
                    db_ret_value = e.db_ret_value,
                    "[packet], failed to register game event log in db"
                );
                if open {
                    let reason = SmartCouponFailReason::SMARTCOUPON_DB_ERROR;
                    Self::game_event_fail(cx, req.session, req.event_target_type, req.tid, reason);
                }
                return;
            }
        };
        if open {
            if req.event_target_type == EventTargetType::Character {
                send(
                    cx,
                    req.session,
                    &SmartCouponGameEventByCharacterOk {
                        tid: req.tid,
                        game_event_log_id: log_id,
                    },
                );
            } else {
                send(
                    cx,
                    req.session,
                    &SmartCouponGameEventByAccountOk {
                        tid: req.tid,
                        game_event_log_id: log_id,
                    },
                );
            }
        }
        tracing::debug!(
            session = req.session.raw(),
            tid = req.tid,
            account_id = %req.game_account_id,
            game_event_id = req.game_event_id,
            log_id,
            "[packet], register game event log, success"
        );
        self.game_event_log_event_handle_event(
            cx,
            GameEventLogEvent {
                info: EventLogInfo {
                    log_id,
                    game_account_id: req.game_account_id,
                    wid: req.wid,
                    pcdbid: req.pcdbid,
                    game_event_id: req.game_event_id,
                },
                event_target_type: req.event_target_type,
            },
        );
    }

    /// The fail path of the two game event handlers.
    // LIFT: helper. The C++ has this code at the end of each handler.
    fn game_event_fail(
        cx: &mut Cx<'_>,
        session: SessionId,
        target: EventTargetType,
        tid: i64,
        reason: SmartCouponFailReason,
    ) {
        if target == EventTargetType::Character {
            send(
                cx,
                session,
                &SmartCouponGameEventByCharacterFail {
                    tid,
                    fail_reason: reason,
                },
            );
            tracing::error!(
                session = session.raw(),
                tid,
                fail_reason = reason.0,
                "[packet], sent game-event-by-char failure ack"
            );
        } else {
            send(
                cx,
                session,
                &SmartCouponGameEventByAccountFail {
                    tid,
                    fail_reason: reason,
                },
            );
            tracing::error!(
                session = session.raw(),
                tid,
                fail_reason = reason.0,
                "[packet], sent game-event-by-acc failure ack"
            );
        }
    }
}
