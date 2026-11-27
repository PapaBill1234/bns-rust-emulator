//! The charge, stop-play, pc-cafe and grade functions of `CliSession` (card ld-session, charge part). C++ file:
//! `CliSession.cpp`.
//!
//! LIFT: the functions are in a second module, so that parallel work on `cli_session.rs` has no conflicts.

use shared::np_channel2::EMessageType;

use crate::Env;
use crate::cli_session::{CliSession, LobbyError, Presence, ServiceLocation};
use crate::gamed_channel_stub::{GamedChannelStub, GamedSend, short};
use crate::lobby_gate_channel_send::{ChangedGrade, ChangedGradeLevel};
use crate::lobby_predefine::CliState;
use crate::np_service_channel::{
    self as np, GradeNotifyGradeChanged, GradeNotifyScoreChanged, NpRequestBody, NpSend,
};

/// PDB: `StopPlayTimerEvent`. The timer of a reserved stop play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopPlayTimerEvent {
    /// PDB: `_clikey`.
    pub clikey: u64,
    /// PDB: `_kickReason`.
    pub kick_reason: i32,
    /// LIFT: the identity of the event. The C++ compares the event pointers.
    pub seq: u64,
}

/// PDB: `GradeLevel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradeLevel {
    /// PDB: `level`.
    pub level: i32,
    /// PDB: `score`.
    pub score: i32,
    /// PDB: `minLevelScore`.
    pub min_level_score: i32,
    /// PDB: `maxLevelScore`.
    pub max_level_score: i32,
    /// PDB: `maxScore`.
    pub max_score: i32,
}

/// PDB: `GradeService`. Only the members that ported code reads.
///
/// LIFT: `_gradeList` is not ported. // ❓ The grade list waits for the port of `GradeService`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradeService {
    /// PDB: `_revision`.
    pub revision: u32,
    /// PDB: `_gradeLevel`.
    pub grade_level: GradeLevel,
    /// PDB: `_initGradeLevel`.
    pub init_grade_level: bool,
    /// PDB: `_initGradeList`.
    pub init_grade_list: bool,
}

impl GradeService {
    // LIFT: `GradeService::ApplyChangedGrade` (0x539d0) is a LIFT_STUB in the lift. // ❓ Only IDA can give the
    // body. The stand-in changes nothing and gives true.
    fn apply_changed_grade(&mut self, _owner: (u64, CliState), _changed: &GradeNotifyGradeChanged) -> bool {
        true
    }

    // LIFT: a copy of `GradeService::ApplyChangedGradeLevel` (0x541f0). The function is not in this chunk. The
    // port of `GradeService` replaces this helper.
    fn apply_changed_grade_level(
        &mut self,
        owner: (u64, CliState),
        changed: &GradeNotifyScoreChanged,
    ) -> Result<(), LobbyError> {
        if changed.level_id < 0
            || changed.accumulate_grade_score < 0
            || (self.grade_level.level == changed.level_id
                && self.grade_level.score == changed.accumulate_grade_score)
        {
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        }
        self.grade_level = GradeLevel {
            level: changed.level_id,
            score: changed.accumulate_grade_score,
            min_level_score: changed.minimum_level_score,
            max_level_score: changed.maximum_level_score,
            max_score: changed.maximum_grade_score,
        };
        self.revision = self.revision.wrapping_add(1);
        tracing::debug!(
            revision = self.revision,
            cli_key = owner.0,
            cli_state = %owner.1,
            level_id = changed.level_id,
            accumulate_grade_score = changed.accumulate_grade_score,
            minimum_level_score = changed.minimum_level_score,
            maximum_level_score = changed.maximum_level_score,
            maximum_grade_score = changed.maximum_grade_score,
            "[grade], grade level info updated"
        );
        Ok(())
    }
}

/// PDB: `PcCafe` and its class `TencentNetBar`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PcCafe {
    /// PDB: `TencentNetBar`.
    TencentNetBar {
        /// PDB: `TencentNetBar::_sigType`.
        sig_type: u32,
        /// PDB: `TencentNetBar::_level`.
        level: u32,
    },
}

impl PcCafe {
    // LIFT: `TencentNetBar::onSet` (0x63350) is a LIFT_STUB in the lift. // ❓ Only IDA can give the body.
    fn on_set(self, clikey: u64) {
        tracing::debug!(pc_cafe = ?self, cli_key = clikey, "[cs], pc-cafe on set; not ported");
    }

    // LIFT: `TencentNetBar::onUnset` has no body in the lift. // ❓ Only IDA can give the body.
    fn on_unset(self, clikey: u64) {
        tracing::debug!(pc_cafe = ?self, cli_key = clikey, "[cs], pc-cafe on unset; not ported");
    }
}

/// LIFT: `_wtoi` of the MSVC runtime. It skips the white space, reads a sign and the digits, and stops at the
/// first other character. A value out of range gives `i32::MAX` or `i32::MIN`.
#[must_use]
pub fn wtoi(text: &str) -> i32 {
    let text = text.trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut value: i64 = 0;
    for d in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(d - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
}

/// LIFT: the session states in which `NotifyChangedGrade` and `NotifyChangedGradeLevel` tell the presence.
const fn grade_notify_state(state: CliState) -> bool {
    matches!(
        state,
        CliState::S1_3 | CliState::S2_0 | CliState::S3_1 | CliState::S3_2 | CliState::S4_0
    )
}

impl Presence {
    /// PDB: `LobbyGatePresence::NotifyChangedGrade` (LobbyDaemon 0x3aca0).
    ///
    /// LIFT: `AnonymousLobbyGatePresence` has an empty body. The game world form (0x3b1c0) sends to the gamed
    /// stand-in.
    fn notify_changed_grade(
        &self,
        env: &mut Env<'_, '_>,
        clikey: u64,
        revision: u32,
        changed: &GradeNotifyGradeChanged,
    ) {
        let reason = changed.reason.as_deref().unwrap_or("");
        match *self {
            Self::AnonymousLobbyGate { .. } => {}
            Self::LobbyGate { gatewid, .. } => {
                if let Some(lgate) = env.gates.acquire(gatewid) {
                    lgate.send_changed_grade_notify(
                        env.cx,
                        clikey,
                        &ChangedGrade {
                            game_grade_key: wtoi(&changed.game_grade_key),
                            grade_id: changed.grade_id,
                            activation: changed.activation,
                            grade_count: changed.grade_count,
                            total_effective_from: changed.total_effective_from,
                            total_effective_to: changed.total_effective_to,
                            reason,
                        },
                    );
                }
            }
            Self::GameWorld { wid, pcid, .. } => {
                GamedChannelStub::acquire(wid).send(GamedSend::ChangedGradeNotify {
                    pcid,
                    revision,
                    game_grade_key: wtoi(&changed.game_grade_key),
                    grade_id: changed.grade_id,
                    activation: changed.activation,
                    grade_count: changed.grade_count,
                    total_effective_from: changed.total_effective_from,
                    total_effective_to: changed.total_effective_to,
                    reason: reason.to_owned(),
                });
            }
        }
    }

    /// PDB: `LobbyGatePresence::NotifyChangedGradeLevel` (LobbyDaemon 0x3ad60).
    ///
    /// LIFT: `AnonymousLobbyGatePresence` has an empty body. The game world form (0x3b290) sends to the gamed
    /// stand-in.
    fn notify_changed_grade_level(
        &self,
        env: &mut Env<'_, '_>,
        clikey: u64,
        revision: u32,
        changed: &GradeNotifyScoreChanged,
    ) {
        match *self {
            Self::AnonymousLobbyGate { .. } => {}
            Self::LobbyGate { gatewid, .. } => {
                if let Some(lgate) = env.gates.acquire(gatewid) {
                    lgate.send_changed_grade_level_notify(
                        env.cx,
                        clikey,
                        &ChangedGradeLevel {
                            level_id: changed.level_id,
                            accumulate_grade_score: changed.accumulate_grade_score,
                            minimum_level_score: changed.minimum_level_score,
                            maximum_level_score: changed.maximum_level_score,
                            maximum_grade_score: changed.maximum_grade_score,
                        },
                    );
                }
            }
            Self::GameWorld { wid, pcid, .. } => {
                GamedChannelStub::acquire(wid).send(GamedSend::ChangedGradeLevelNotify {
                    pcid,
                    revision,
                    level_id: changed.level_id,
                    accumulate_grade_score: changed.accumulate_grade_score,
                    minimum_level_score: changed.minimum_level_score,
                    maximum_level_score: changed.maximum_level_score,
                    maximum_grade_score: changed.maximum_grade_score,
                });
            }
        }
    }
}

impl ServiceLocation {
    /// PDB: `GameServiceLocation::ReserveStopPlay` (LobbyDaemon 0x3bb60).
    ///
    /// The null checks of the owner and the event are not necessary: the caller gives both values.
    fn reserve_stop_play(&mut self, owner: (u64, CliState), event: StopPlayTimerEvent) -> bool {
        if self.reserved_stop_play.is_some() {
            tracing::error!(
                wid = self.wid, cli_key = owner.0, cli_state = %owner.1,
                "[wr], reserve stop play fail; already reserved"
            );
            return false;
        }
        self.reserved_stop_play = Some(event);
        tracing::debug!(
            event = event.seq, wid = self.wid, cli_key = owner.0, cli_state = %owner.1,
            "[wr], reserve stop play ok"
        );
        true
    }

    /// PDB: `GameServiceLocation::TimeoutStopPlay` (LobbyDaemon 0x3bc80).
    ///
    /// The null checks of the owner and the event are not necessary: the caller gives both values.
    fn timeout_stop_play(&mut self, owner: (u64, CliState), event: StopPlayTimerEvent) -> bool {
        if self.reserved_stop_play != Some(event) {
            tracing::error!(
                reserved_event = ?self.reserved_stop_play.map(|e| e.seq), event = event.seq,
                cli_key = owner.0, cli_state = %owner.1,
                "[wr], timeout stop play fail; event mismatch"
            );
            return false;
        }
        self.reserved_stop_play = None;
        tracing::debug!(
            event = event.seq, cli_key = owner.0, cli_state = %owner.1,
            "[wr], timeout stop play ok"
        );
        true
    }

    // LIFT: a copy of `GameServiceLocation::NotifyStopPlay` (0x3bda0). The function is not in this chunk.
    // PARITY: the C++ cuts the reason to a `short`.
    fn notify_stop_play(&self, reason: i32) {
        GamedChannelStub::acquire(self.wid).send(GamedSend::StopPlayNotify {
            pcid: self.pcid,
            reason: short(reason),
        });
    }

    // LIFT: the game world location. PDB: `GetKind() == ServiceLocation::KIND_GAMEWORLD`.
    const fn is_game_world(&self) -> bool {
        self.kind == 0
    }
}

impl CliSession {
    /// PDB: `CliSession::setChargeKey` (LobbyDaemon 0x35e20).
    ///
    /// BUG(fixed): 0x35e20: `wcscpy_s(_chargeKey, 65, ..)` stops the process when the key has more than 64
    /// characters. Fix: the Rust code keeps the first 64 characters. Client sees: same (the NP side gives the
    /// key, and it has at most 64 characters).
    pub fn set_charge_key(&mut self, charge_key: Option<&str>) {
        self.charge_key = charge_key.map(|k| k.chars().take(64).collect());
    }

    /// PDB: `CliSession::completeRequestChargeStop` (LobbyDaemon 0x35eb0).
    pub fn complete_request_charge_stop(&mut self, env: &mut Env<'_, '_>, ok: bool) {
        if self.charge_stop_request_txn_id == 0 {
            return;
        }
        if env.np.is_available() {
            if ok {
                let send = NpSend {
                    command: np::SRV_CHARGE_REQUEST_STOP,
                    message_type: EMessageType::Response,
                    txn_id: self.charge_stop_request_txn_id,
                    body: NpRequestBody::ResponseChargeRequestStop {
                        status_code: 0,
                        reason: None,
                        error_code: 0,
                    },
                    response: false,
                    tran: None,
                };
                let _ = env.np.send(env.cx, send);
            } else {
                let _ = env.np.send_response_charge_request_stop_fail(
                    env.cx,
                    self.charge_stop_request_txn_id,
                    Some("ErrBadData"),
                    4,
                );
            }
        }
        tracing::debug!(
            txn_id = self.charge_stop_request_txn_id, cli_key = self.clikey, cli_state = %self.state,
            "[cs], requested stop charge complete"
        );
        self.charge_stop_request_txn_id = 0;
    }

    /// PDB: `CliSession::cleanupCharge` (LobbyDaemon 0x35fc0).
    pub fn cleanup_charge(&mut self, env: &mut Env<'_, '_>) {
        if let Some(charge_key) = self.charge_key.take() {
            tracing::debug!(
                charge_key = charge_key.as_str(), cli_key = self.clikey, cli_state = %self.state,
                "[cs], cleanup unhandled charge-key; force to stop"
            );
            if env.np.is_available() {
                let _ =
                    env.np
                        .send_request_charge_stop(env.cx, None, self.acb.userid, self.ipv4, &charge_key);
            }
            self.set_charge_key(None);
            if self.pc_cafe_charged {
                self.on_pc_cafe_charge_stop();
            }
        }
        self.complete_request_charge_stop(env, true);
    }

    /// PDB: `CliSession::NotifyChangedGrade` (LobbyDaemon 0x360a0).
    ///
    /// LIFT: the C++ holds `_lock`. The shard owns the session, so the Rust function has no lock (R4).
    ///
    /// # Errors
    /// The error of `GradeService::ApplyChangedGrade`. // ❓ the stand-in gives no error.
    pub fn notify_changed_grade(
        &mut self,
        env: &mut Env<'_, '_>,
        changed: &GradeNotifyGradeChanged,
    ) -> Result<(), LobbyError> {
        let state = self.state;
        if self.grade_service.init_grade_list {
            if !self
                .grade_service
                .apply_changed_grade((self.clikey, state), changed)
            {
                return Err(LobbyError::LOBERR_SYSTEM);
            }
            if grade_notify_state(state)
                && let Some(presence) = self.presence
            {
                presence.notify_changed_grade(env, self.clikey, self.grade_service.revision, changed);
            }
        }
        Ok(())
    }

    /// PDB: `CliSession::NotifyChangedGradeLevel` (LobbyDaemon 0x36170).
    ///
    /// LIFT: the C++ holds `_lock`. The shard owns the session, so the Rust function has no lock (R4).
    ///
    /// # Errors
    /// `LOBERR_INVALID_PARAMETER` from `GradeService::ApplyChangedGradeLevel`.
    pub fn notify_changed_grade_level(
        &mut self,
        env: &mut Env<'_, '_>,
        changed: &GradeNotifyScoreChanged,
    ) -> Result<(), LobbyError> {
        let state = self.state;
        if self.grade_service.init_grade_level {
            self.grade_service
                .apply_changed_grade_level((self.clikey, state), changed)?;
            if grade_notify_state(state)
                && let Some(presence) = self.presence
            {
                presence.notify_changed_grade_level(env, self.clikey, self.grade_service.revision, changed);
            }
        }
        Ok(())
    }

    /// PDB: `CliSession::ReserveStopPlay` (LobbyDaemon 0x39820).
    ///
    /// ❓ The C++ adds a timer of `LobbyConfig::_stopPlayGameWorldTimeout` for the event. The timer work
    /// (`StopPlayTimerEvent::HandleEvent`, 0xbbcf0) is a LIFT_STUB in the lift, so the Rust code adds no timer.
    ///
    /// # Errors
    /// `LOBERR_STOP_PLAY_ALREADY_RESERVED`, `LOBERR_INVALID_STATE` or `LOBERR_SYSTEM`.
    pub fn reserve_stop_play(
        &mut self,
        logout: bool,
        stop_play_reason: i32,
        kick_reason: i32,
    ) -> Result<(), LobbyError> {
        if self.reserved_stop_play.is_some() {
            return Err(LobbyError::LOBERR_STOP_PLAY_ALREADY_RESERVED);
        }
        if self.state != CliState::S4_0 {
            return Err(LobbyError::LOBERR_INVALID_STATE);
        }
        let owner = (self.clikey, self.state);
        let Some(srvloc) = self.srvloc.as_mut() else {
            return Err(LobbyError::LOBERR_SYSTEM);
        };
        self.stop_play_seq = self.stop_play_seq.wrapping_add(1);
        let event = StopPlayTimerEvent {
            clikey: self.clikey,
            kick_reason,
            seq: self.stop_play_seq,
        };
        if logout {
            self.reserved_stop_play = Some(event);
        } else if !srvloc.reserve_stop_play(owner, event) {
            return Err(LobbyError::LOBERR_STOP_PLAY_ALREADY_RESERVED);
        }
        srvloc.notify_stop_play(stop_play_reason);
        tracing::debug!(
            event = event.seq,
            logout = if logout { "yes" } else { "no" },
            stop_play_reason,
            kick_reason,
            cli_key = self.clikey,
            cli_state = %self.state,
            "[cs], stop play reserved"
        );
        Ok(())
    }

    /// PDB: `CliSession::TimeoutStopPlay` (LobbyDaemon 0x39a70).
    ///
    /// LIFT: the null check of the event is not necessary. The type has no null value.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller StopPlayTimerEvent::HandleEvent not ported")
    )]
    pub(crate) fn timeout_stop_play(&mut self, event: StopPlayTimerEvent) -> bool {
        if self.reserved_stop_play == Some(event) {
            self.reserved_stop_play = None;
            return true;
        }
        let owner = (self.clikey, self.state);
        if let Some(srvloc) = self.srvloc.as_mut() {
            return srvloc.timeout_stop_play(owner, event);
        }
        tracing::error!(
            reserved = ?self.reserved_stop_play.map(|e| e.seq), event = event.seq,
            cli_key = self.clikey, cli_state = %self.state,
            "[cs], timeout stop play fail; not in service location"
        );
        false
    }

    /// PDB: `CliSession::OnChargeStopRequested` (LobbyDaemon 0x39be0).
    ///
    /// # Errors
    /// `LOBERR_CHARGE_NOT_STARTED` or `LOBERR_INVALID_SESSION_STATE`.
    pub fn on_charge_stop_requested(&mut self, txnid: u32) -> Result<(), LobbyError> {
        if self.state != CliState::S4_0 {
            return Err(LobbyError::LOBERR_INVALID_SESSION_STATE);
        }
        if self.charge_key.is_none() {
            return Err(LobbyError::LOBERR_CHARGE_NOT_STARTED);
        }
        self.charge_stop_request_txn_id = txnid;
        tracing::debug!(
            txn_id = txnid, cli_key = self.clikey, cli_state = %self.state,
            "[cs], response reserved for charge stop request"
        );
        Ok(())
    }

    // LIFT: the game world location of the session. PDB: the `GameServiceLocation` cast of
    // `ApplyNewChargeItem` and `NotifyChargeRemainTime`.
    fn game_location(&self) -> Option<ServiceLocation> {
        self.srvloc.filter(ServiceLocation::is_game_world)
    }

    /// PDB: `CliSession::ApplyNewChargeItem` (LobbyDaemon 0x39cc0).
    ///
    /// PARITY: the C++ sets `TLobbyError` (`LOBERR_INVALID_SESSION_STATE` or `LOBERR_CHARGE_NOT_STARTED`) and
    /// then returns true. No caller reads the error, so the Rust function only returns true.
    pub fn apply_new_charge_item(
        &mut self,
        charge_key: &str,
        remain_play_time: i32,
        item_id: u32,
        reservations: i16,
    ) -> bool {
        if self.state != CliState::S4_0 || self.charge_key.is_none() {
            return true;
        }
        tracing::debug!(
            charge_key,
            remain_play_time,
            item_id,
            reservations,
            cli_key = self.clikey,
            cli_state = %self.state,
            "[cs], new charge key applied"
        );
        self.set_charge_key(Some(charge_key));
        if let Some(location) = self.game_location() {
            GamedChannelStub::acquire(location.wid).send(GamedSend::ApplyNewChargeItemNotify {
                pcid: location.pcid,
                charge_key: charge_key.to_owned(),
                remain_play_time,
                item_id,
                reservations,
            });
        }
        true
    }

    /// PDB: `CliSession::NotifyChargeRemainTime` (LobbyDaemon 0x39e50).
    ///
    /// PARITY: the same error form as [`CliSession::apply_new_charge_item`]. The function always returns true.
    pub fn notify_charge_remain_time(&self, remain_play_time: i32, reservations: i16, item_id: u32) -> bool {
        if self.state != CliState::S4_0 || self.charge_key.is_none() {
            return true;
        }
        if let Some(location) = self.game_location() {
            GamedChannelStub::acquire(location.wid).send(GamedSend::UpdateChargeRemainTimeNotify {
                pcid: location.pcid,
                remain_play_time,
                reservations,
                item_id,
            });
        }
        true
    }

    /// PDB: `CliSession::setPcCafeCode` (LobbyDaemon 0x3a000).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller StartCliSessionWnpTokenJob not ported")
    )]
    pub(crate) fn set_pc_cafe_code(&mut self, pc_cafe_code: Option<&str>) -> bool {
        self.pc_cafe_code = pc_cafe_code.map(str::to_owned);
        tracing::debug!(
            pc_cafe_code = pc_cafe_code.unwrap_or("N/A"), cli_key = self.clikey, cli_state = %self.state,
            "[cs], set pc-cafe-code"
        );
        true
    }

    /// PDB: `CliSession::setPcCafe` (LobbyDaemon 0x3a100).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller StartCliSessionWnpTokenJob not ported")
    )]
    pub(crate) fn set_pc_cafe(&mut self, pc_cafe: Option<PcCafe>) {
        if let Some(old) = self.pc_cafe.take() {
            old.on_unset(self.clikey);
        }
        if let Some(new) = pc_cafe {
            self.pc_cafe = Some(new);
            new.on_set(self.clikey);
        }
    }

    /// PDB: `CliSession::onPcCafeChargeStart` (LobbyDaemon 0x3a190).
    ///
    /// ❓ The C++ then gives a start message to each pc-cafe mileage of `LobbyDaemon::_mileageManager`. The
    /// mileage system is a LIFT_STUB in the lift, so the Rust function stops after the log.
    pub fn on_pc_cafe_charge_start(&mut self) {
        self.pc_cafe_charged = true;
        tracing::debug!(
            pc_cafe = ?self.pc_cafe, cli_key = self.clikey, cli_state = %self.state,
            "[cs], start pc-cafe charge"
        );
    }

    /// PDB: `CliSession::onPcCafeChargeStop` (LobbyDaemon 0x3a2c0).
    ///
    /// ❓ With no pc-cafe, the C++ first gives a stop message to each pc-cafe mileage of
    /// `LobbyDaemon::_mileageManager`. The mileage system is a LIFT_STUB in the lift.
    pub fn on_pc_cafe_charge_stop(&mut self) {
        self.pc_cafe_charged = false;
        tracing::debug!(
            pc_cafe = ?self.pc_cafe, cli_key = self.clikey, cli_state = %self.state,
            "[cs], stop pc-cafe charge"
        );
    }
}
