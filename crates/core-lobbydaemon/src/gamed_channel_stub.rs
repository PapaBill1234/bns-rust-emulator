//! LIFT: a stand-in for the game daemon link (`GamedChannel`). The gamed side is not ported.
//!
//! The charge jobs, the second password jobs and some `CliSession` functions send to a game world. This module
//! keeps each send as one [`GamedSend`] value and writes a log. // ❓ The packets go to `crates/proto` when the
//! gamed link is ported.

/// LIFT: no PDB name. One send of `GamedChannel`. The fields have the C++ argument types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GamedSend {
    /// The arguments of `GamedChannel::SendStopPlayNotify` (0x80d50).
    StopPlayNotify {
        /// The character.
        pcid: u64,
        /// The stop-play reason.
        reason: i16,
    },
    /// The arguments of `GamedChannel::SendStartChargeOk` (0x821f0).
    StartChargeOk {
        /// The game transaction.
        tid: u64,
        /// The charge key.
        charge_key: String,
        /// The remain play time in seconds.
        remain_play_time: i32,
        /// The charge base type.
        base_type: i8,
        /// The item id.
        item_id: u32,
        /// The reservations.
        reservations: i16,
    },
    /// The arguments of `GamedChannel::SendStartChargeFail` (0x82300).
    StartChargeFail {
        /// The game transaction.
        tid: u64,
        /// The error.
        error: i16,
    },
    /// The arguments of `GamedChannel::SendStopChargeOk` (0x823d0).
    StopChargeOk {
        /// The game transaction.
        tid: u64,
    },
    /// The arguments of `GamedChannel::SendStopChargeFail` (0x82490).
    StopChargeFail {
        /// The game transaction.
        tid: u64,
        /// The error.
        error: i16,
    },
    /// The arguments of `GamedChannel::SendUpdateChargeRemainTimeNotify` (0x82560).
    UpdateChargeRemainTimeNotify {
        /// The character.
        pcid: u64,
        /// The remain play time in seconds.
        remain_play_time: i32,
        /// The reservations.
        reservations: i16,
        /// The item id.
        item_id: u32,
    },
    /// The arguments of `GamedChannel::SendApplyNewChargeItemNotify` (0x82650).
    ApplyNewChargeItemNotify {
        /// The character.
        pcid: u64,
        /// The charge key.
        charge_key: String,
        /// The remain play time in seconds.
        remain_play_time: i32,
        /// The item id.
        item_id: u32,
        /// The reservations.
        reservations: i16,
    },
    /// The arguments of `GamedChannel::SendSecondPasswordGetStatusOk` (0x83520).
    SecondPasswordGetStatusOk {
        /// The game transaction.
        tid: u64,
        /// The character.
        pcid: u64,
        /// 1 = blocked.
        blocked: i8,
        /// The fail limit.
        auth_fail_limit_count: i32,
        /// The fail count.
        auth_fail_count: i32,
        /// The block end time.
        blocked_until: i64,
        /// The delete time.
        delete_at: i64,
        /// The action mask.
        action_mask: i64,
    },
    /// The arguments of `GamedChannel::SendSecondPasswordGetStatusFail` (0x83670).
    SecondPasswordGetStatusFail {
        /// The game transaction.
        tid: u64,
        /// The character.
        pcid: u64,
        /// The error.
        error: i16,
    },
    /// The arguments of `GamedChannel::SendSecondPasswordIsVerifiedOk` (0x83770).
    SecondPasswordIsVerifiedOk {
        /// The game transaction.
        tid: u64,
        /// The character.
        pcid: u64,
    },
    /// The arguments of `GamedChannel::SendSecondPasswordIsVerifiedFail` (0x83860).
    SecondPasswordIsVerifiedFail {
        /// The game transaction.
        tid: u64,
        /// The character.
        pcid: u64,
        /// The error.
        error: i16,
    },
    /// The arguments of `GamedChannel::SendChangedGradeNotify` (0x83ea0).
    ChangedGradeNotify {
        /// The character.
        pcid: u64,
        /// The grade revision of the session.
        revision: u32,
        /// The game grade key.
        game_grade_key: i32,
        /// The grade id.
        grade_id: i32,
        /// The activation.
        activation: bool,
        /// The grade count.
        grade_count: i32,
        /// The start time.
        total_effective_from: i64,
        /// The end time.
        total_effective_to: i64,
        /// The reason. Empty for a null pointer.
        reason: String,
    },
    /// The arguments of `GamedChannel::SendChangedGradeLevelNotify` (0x84090).
    ChangedGradeLevelNotify {
        /// The character.
        pcid: u64,
        /// The grade revision of the session.
        revision: u32,
        /// The level id.
        level_id: i32,
        /// The score.
        accumulate_grade_score: i32,
        /// The level minimum.
        minimum_level_score: i32,
        /// The level maximum.
        maximum_level_score: i32,
        /// The grade maximum.
        maximum_grade_score: i32,
    },
}

/// LIFT: a stand-in for a `GamedChannel` pointer. It holds only the world id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamedChannelStub {
    /// PDB: `GamedChannel::_wid`.
    pub wid: i16,
}

#[cfg(test)]
thread_local! {
    /// The sends of the test thread.
    static SENT: std::cell::RefCell<Vec<(i16, GamedSend)>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl GamedChannelStub {
    /// LIFT: `GamedChannelManager::Acquire` (not ported). // ❓ The gamed directory is not ported. The function
    /// gives a stand-in for each world id, so that the caller does its send.
    #[must_use]
    pub const fn acquire(wid: i16) -> Self {
        Self { wid }
    }

    /// LIFT: one `GamedChannel::Send*` call. It writes a log. The tests read the sends with [`take_sent`].
    pub fn send(self, send: GamedSend) {
        tracing::debug!(wid = self.wid, send = ?send, "[gamed], send; gamed link not ported");
        #[cfg(test)]
        SENT.with(|s| s.borrow_mut().push((self.wid, send)));
    }
}

/// The sends of the test thread since the last call.
#[cfg(test)]
pub(crate) fn take_sent() -> Vec<(i16, GamedSend)> {
    SENT.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// LIFT: the C++ `static_cast<short>` of a 32-bit value. It keeps the low 16 bits.
///
/// PARITY: a value out of the `short` range changes. The C++ sends the same value.
#[must_use]
pub const fn short(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}
