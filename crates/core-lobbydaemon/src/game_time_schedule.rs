//! PDB: `GameTimeQueue` and `GameTimeScheduler` (GameTimeSchedule.obj). The game-time service: each hour of the
//! week has one queue of sessions. At the start of an hour the scheduler blocks the queue of that hour and stops
//! the play of each session in it.
//!
//! Each shard keeps its own scheduler for the sessions that it owns. `LobbyConfig::_enableGameTimeSchedule` makes
//! it ([`crate::Config::enable_game_time_schedule`]).
//!
//! PARITY: the C++ uses the local time of the system (`_localtime64_s`, `_mktime64`). The core has no time zone
//! data. It uses UTC plus [`crate::Config::time_zone_bias`] (`LobbyDaemon::_timeZoneBias`, seconds east of UTC)
//! as the local time. A daylight saving change during the run does not move the hours.
//!
//! ❓ The only caller of [`GameTimeScheduler::schedule`] is `StartCliSessionWnpTokenJob::loginAccount` (0xdb950),
//! and the time table comes from `getGameTimeResponse` (0xd8360, `LIFT_STUB`). Both are not ported.

use contract::{Cx, TimerToken};

use crate::cli_session::{CliSession, LobbyError};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the timer of `GameTimeScheduler` (`LobbyDaemon::AddTimer(..., this)`). No PDB name.
pub const GAME_TIME_SCHEDULER_TIMER: TimerToken = TimerToken(0x4754_0001);

/// The queues of one week: 7 days x 24 hours.
pub const QUEUE_COUNT: usize = 168;

/// The seconds of one hour.
const HOUR: i64 = 3600;

/// PDB: `GameTimeQueue`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameTimeQueue {
    /// PDB: `_index`.
    pub index: i32,
    /// PDB: `_block`.
    pub block: bool,
    /// PDB: `_queue`. The cli keys of the `GameTimeScheduleNode` items.
    pub queue: Vec<u64>,
}

impl GameTimeQueue {
    /// PDB: `GameTimeQueue::GameTimeQueue` (LobbyDaemon 0x4b9a0).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            index: -1,
            block: false,
            queue: Vec::new(),
        }
    }

    /// PDB: `GameTimeQueue::Block` (LobbyDaemon 0x4bb80). This is the part under the queue lock. It gives the cli
    /// keys that were in the queue. [`LobbyDaemon::game_time_queue_block`] does the session part.
    pub fn block(&mut self) -> Vec<u64> {
        if self.block {
            tracing::error!(
                queue_index = self.index,
                "== CRASH == [game-time], block queue fail; already blocked"
            );
            return Vec::new();
        }
        self.block = true;
        tracing::debug!(
            queue_index = self.index,
            queue_size = self.queue.len(),
            "[game-time], block queue ok"
        );
        std::mem::take(&mut self.queue)
    }

    /// PDB: `GameTimeQueue::Pushback` (LobbyDaemon 0x4ba80).
    ///
    /// LIFT: the C++ null node check (`LOBERR_INVALID_PARAMETER`) and the `RefCntList::Pushback` fail
    /// (`LOBERR_SYSTEM`, a node that is in a list) can not occur: the port pushes a new cli key.
    ///
    /// # Errors
    ///
    /// `LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME` when the queue is blocked.
    pub fn pushback(&mut self, clikey: u64) -> Result<(), LobbyError> {
        if self.block {
            return Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME);
        }
        self.queue.push(clikey);
        Ok(())
    }

    /// PDB: `GameTimeQueue::Remove` (inline in `GameTimeScheduler::Unschedule`, LobbyDaemon 0x4c6a0).
    ///
    /// LIFT: `RefCntList::Remove` gives false with no log for a node that is in no list. `Block` takes the nodes
    /// out of the queue, so a node of a blocked hour is not found. Each session has at most one node, so the first
    /// cli key that is equal is the node.
    ///
    /// PARITY: the port keeps no node identity. If `Block` took the old node of a session and the same queue later
    /// has a new node of that session, this removes the new node. The C++ removes nothing.
    pub fn remove(&mut self, clikey: u64) {
        if let Some(pos) = self.queue.iter().position(|&k| k == clikey) {
            self.queue.remove(pos);
        }
    }

    /// PDB: `GameTimeQueue::Release` (LobbyDaemon 0x4bf90).
    pub fn release(&mut self) {
        if !self.block {
            tracing::error!(
                queue_index = self.index,
                "== CRASH == [game-time], release queue fail; not blocked"
            );
            return;
        }
        self.block = false;
        tracing::debug!(queue_index = self.index, "[game-time], requeue queue ok");
    }
}

impl Default for GameTimeQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `GameTimeScheduleNode`. The C++ node is reference counted. The port keeps a copy in the queue (the cli
/// key) and in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameTimeScheduleNode {
    /// PDB: `_clikey`.
    pub clikey: u64,
    /// PDB: `_queueIndex`.
    pub queue_index: i32,
}

/// PDB: `IDEV612_TimeTable`. One flag for each hour of the week (Monday 00:00 first). True = play is allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Idev612TimeTable {
    /// PDB: `_table`.
    pub table: [bool; QUEUE_COUNT],
}

impl Idev612TimeTable {
    /// PDB: `IDEV612_TimeTable::Initialize` (LobbyDaemon 0x4b8e0). The text has 42 hex digits. Each digit gives
    /// 4 hours, most significant bit first.
    ///
    /// LIFT: the C++ fills `_table` in place and gives false on a bad text. The table can then be part filled.
    /// The port gives `None`.
    #[must_use]
    pub fn initialize(time_table_str: &str) -> Option<Self> {
        let bytes = time_table_str.as_bytes();
        if bytes.len() != 42 {
            return None;
        }
        let mut table = [false; QUEUE_COUNT];
        for (hours, &c) in table.as_chunks_mut::<4>().0.iter_mut().zip(bytes) {
            let value = char::from(c).to_digit(16)?;
            for (bit, hour) in hours.iter_mut().enumerate() {
                *hour = (value << bit) & 8 != 0;
            }
        }
        Some(Self { table })
    }
}

/// LIFT: the local time of `now` as the C++ gets it from `_localtime64_s`: the queue index `hour + 24 * weekday`
/// (the week starts on Monday), the weekday, the hour, and the UTC time of the start of the local hour
/// (`tm_min = tm_sec = 0`, `_mktime64`). No PDB name. See the PARITY note of the module.
fn local_queue_time(now: i64, time_zone_bias: i64) -> (usize, usize, usize, i64) {
    let local = now.saturating_add(time_zone_bias);
    let days = local.div_euclid(86_400);
    let second_of_day = local.rem_euclid(86_400);
    // 1970-01-01 is a Thursday: weekday 3 when Monday is 0.
    let weekday = usize::try_from((days + 3).rem_euclid(7)).unwrap_or(0);
    let hour = usize::try_from(second_of_day / HOUR).unwrap_or(0);
    let hour_start = local - local.rem_euclid(HOUR) - time_zone_bias;
    (hour + 24 * weekday, weekday, hour, hour_start)
}

/// PDB: `GameTimeScheduler`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameTimeScheduler {
    /// PDB: `_queues`. The index is `hour + 24 * weekday`. The week starts on Monday.
    pub queues: Vec<GameTimeQueue>,
    /// PDB: `_currentQueue`.
    pub current_queue: usize,
    /// PDB: `_currentQueueTime`. The UTC time of the start of the current hour.
    pub current_queue_time: i64,
    /// PDB: `_run`.
    pub run: bool,
}

impl GameTimeScheduler {
    /// PDB: `GameTimeScheduler::GameTimeScheduler` (LobbyDaemon 0x4c020).
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            queues: vec![GameTimeQueue::new(); QUEUE_COUNT],
            current_queue: 0,
            current_queue_time: 0,
            run: false,
        }
    }

    /// LIFT: PDB method with no own symbol. LTCG inlines `GameTimeScheduler::Initialize` in
    /// `LobbyDaemon::initialize` (0x9b300).
    pub(crate) fn initialize(&mut self) -> bool {
        for (i, q) in (0i32..).zip(self.queues.iter_mut()) {
            q.index = i;
        }
        tracing::debug!("[game-time], init scheduler ok");
        true
    }

    /// PDB: `GameTimeScheduler::Schedule` (LobbyDaemon 0x4c390). The session ends at the first hour (from now)
    /// that the time table does not allow. Gives the closest end time (UTC seconds).
    ///
    /// LIFT: the C++ null session check (log at line 336) is not here: `cs` is a reference. The C++ checks of the
    /// two queue indexes (`LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE` and the log at line 364) can not fail:
    /// both indexes are in `0..168`. The C++ writes the end time only when `outClosestEndTime` is not null. The
    /// only caller gives a pointer, so the port always gives it.
    ///
    /// # Errors
    ///
    /// - `LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE`: the table allows all hours.
    /// - `LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME`: the table does not allow this hour, or the queue of
    ///   the end hour is blocked.
    pub fn schedule(
        &mut self,
        cs: &mut CliSession,
        table: &Idev612TimeTable,
        now: i64,
        time_zone_bias: i64,
    ) -> Result<i64, LobbyError> {
        let (index, weekday, hour, hour_start) = local_queue_time(now, time_zone_bias);
        let Some(offset) = (0..QUEUE_COUNT).find(|i| !table.table[(index + i) % QUEUE_COUNT]) else {
            return Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE);
        };
        let pos = (index + offset) % QUEUE_COUNT;
        let end_weekday = pos / 24;
        let end_hour = pos % 24;
        if end_weekday == weekday && end_hour == hour {
            return Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME);
        }
        let queue_index = 24 * end_weekday + end_hour;
        if self.queues[queue_index].pushback(cs.clikey).is_err() {
            return Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME);
        }
        tracing::debug!(
            queue_index,
            weekday = end_weekday,
            hour = end_hour,
            cli_key = cs.clikey,
            "[game-time], schedule ok"
        );
        let node = GameTimeScheduleNode {
            clikey: cs.clikey,
            queue_index: i32::try_from(queue_index).unwrap_or(i32::MAX),
        };
        cs.set_scheduled_end_time(node, Some(self));
        // `endHour + 24 * (endWeekday - weekday) - hour`, plus 168 when negative. `pos` is after `index` in the
        // week, so this is `offset`.
        let hours = i64::try_from(offset).unwrap_or(0);
        Ok(hour_start + hours * HOUR)
    }

    /// PDB: `GameTimeScheduler::Unschedule` (LobbyDaemon 0x4c6a0).
    ///
    /// LIFT: the C++ invalid parameter branch (null session or null node, log at line 403) is not here: the
    /// arguments are references.
    pub fn unschedule(&mut self, cs: &CliSession, node: &GameTimeScheduleNode) {
        let queue = usize::try_from(node.queue_index)
            .ok()
            .and_then(|i| self.queues.get_mut(i));
        let Some(queue) = queue else {
            tracing::error!(
                index = node.queue_index,
                cli_key = cs.clikey,
                "== CRASH == [game-time], unschedule fail; queue index out of range"
            );
            return;
        };
        queue.remove(node.clikey);
        tracing::debug!(
            index = node.queue_index,
            cli_key = cs.clikey,
            "[game-time], unschedule ok"
        );
    }
}

/// The delay of the next hour timer: `1000 * ((long)(currentQueueTime - now) + 3600)`.
///
/// PARITY: the C++ gives the value to `AddTimer` as a `long`. A late timer can give a negative value. The port
/// uses 0 for it.
fn next_hour_delay_ms(current_queue_time: i64, now: i64) -> u64 {
    let secs = current_queue_time.saturating_sub(now).saturating_add(HOUR);
    u64::try_from(secs.saturating_mul(1000)).unwrap_or(0)
}

impl LobbyDaemon {
    /// PDB: `GameTimeScheduler::Start` (LobbyDaemon 0x4c150). Blocks the queue of this hour and sets the timer of
    /// the next hour.
    ///
    /// LIFT: the C++ check of the queue index (log at line 285) can not fail: the index is in `0..168`.
    ///
    /// Returns true when there is no scheduler.
    pub(crate) fn game_time_scheduler_start(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        let time_zone_bias = i64::from(self.config.time_zone_bias);
        let Some(scheduler) = self.game_time_scheduler.as_mut() else {
            return true;
        };
        if scheduler.run {
            tracing::error!("== CRASH == [game-time], start scheduler fail; already started");
            return false;
        }
        let now = cx.wall.0;
        let (index, _, _, hour_start) = local_queue_time(now, time_zone_bias);
        scheduler.current_queue = index;
        scheduler.current_queue_time = hour_start;
        scheduler.run = true;
        let delay = next_hour_delay_ms(hour_start, now);
        // The C++ blocks the queue before it sets `_currentQueue`. The order has no effect.
        self.game_time_queue_block(cx, index);
        cx.set_timer_in(GAME_TIME_SCHEDULER_TIMER, delay);
        true
    }

    /// PDB: `GameTimeScheduler::HandleEvent` (LobbyDaemon 0x4c2e0). Each hour: release the current queue, then
    /// block the next queue.
    pub(crate) fn game_time_scheduler_handle_event(&mut self, cx: &mut Cx<'_, Msg, Job>) -> bool {
        let Some(scheduler) = self.game_time_scheduler.as_mut() else {
            return true;
        };
        if !scheduler.run {
            return true;
        }
        scheduler.queues[scheduler.current_queue].release();
        scheduler.current_queue_time += HOUR;
        scheduler.current_queue += 1;
        if scheduler.current_queue >= QUEUE_COUNT {
            scheduler.current_queue = 0;
        }
        let index = scheduler.current_queue;
        let delay = next_hour_delay_ms(scheduler.current_queue_time, cx.wall.0);
        self.game_time_queue_block(cx, index);
        cx.set_timer_in(GAME_TIME_SCHEDULER_TIMER, delay);
        true
    }

    /// PDB: `GameTimeQueue::Block` (LobbyDaemon 0x4bb80). This is the session part, after the queue lock: stop the
    /// play of each session, or kick it.
    ///
    /// LIFT: the C++ does not release the node when the session is not found (no `removeReferenceCount` at line
    /// 206). The port has no node reference counts.
    pub(crate) fn game_time_queue_block(&mut self, cx: &mut Cx<'_, Msg, Job>, index: usize) {
        let Some(scheduler) = self.game_time_scheduler.as_mut() else {
            return;
        };
        let Some(queue) = scheduler.queues.get_mut(index) else {
            return;
        };
        let queue_index = queue.index;
        for clikey in queue.block() {
            let Some(cs) = self.clisessions.sessions.get_mut(&clikey) else {
                continue;
            };
            match cs.reserve_stop_play(true, 6, 12) {
                Ok(()) => tracing::debug!(
                    queue_index,
                    cli_key = clikey,
                    "[game-time], block queue; reserve stop play ok"
                ),
                Err(LobbyError::LOBERR_STOP_PLAY_ALREADY_RESERVED) => tracing::debug!(
                    queue_index,
                    cli_key = clikey,
                    "[game-time], block queue; stop play already reserved"
                ),
                Err(reason) => {
                    tracing::debug!(
                        reason = reason.0,
                        queue_index,
                        cli_key = clikey,
                        "[game-time], block queue; kick cli-session"
                    );
                    self.kick(cx, clikey, 12, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2019-01-01 00:00:00 UTC, a Tuesday (queue index 24).
    const TUESDAY: i64 = 1_546_300_800;

    fn scheduler() -> GameTimeScheduler {
        let mut s = GameTimeScheduler::new();
        assert!(s.initialize());
        s
    }

    /// A table that allows all hours but `blocked`.
    fn table(blocked: &[usize]) -> Idev612TimeTable {
        let mut t = Idev612TimeTable {
            table: [true; QUEUE_COUNT],
        };
        for &i in blocked {
            t.table[i] = false;
        }
        t
    }

    #[test]
    fn initialize_reads_42_hex_digits() {
        // "8" = the first hour of 4, "1" = the last hour of 4, "F"/"f" = all 4 hours.
        let text = format!("81Ff{}", "0".repeat(38));
        let t = Idev612TimeTable::initialize(&text).unwrap();
        let mut want = [false; QUEUE_COUNT];
        want[0] = true;
        want[7] = true;
        for w in &mut want[8..16] {
            *w = true;
        }
        assert_eq!(t.table, want);
    }

    #[test]
    fn initialize_bad_text_fails() {
        assert_eq!(Idev612TimeTable::initialize(&"0".repeat(41)), None);
        assert_eq!(Idev612TimeTable::initialize(&"0".repeat(43)), None);
        assert_eq!(
            Idev612TimeTable::initialize(&format!("g{}", "0".repeat(41))),
            None
        );
    }

    #[test]
    fn local_queue_time_uses_time_zone_bias() {
        assert_eq!(local_queue_time(TUESDAY + 59, 0), (24, 1, 0, TUESDAY));
        assert_eq!(local_queue_time(TUESDAY, 9 * 3600), (33, 1, 9, TUESDAY));
        // Local Monday 23:00.
        assert_eq!(local_queue_time(TUESDAY, -3600), (23, 0, 23, TUESDAY));
        // Local Tuesday 00:30: the hour started 30 minutes ago.
        assert_eq!(local_queue_time(TUESDAY, 1800), (24, 1, 0, TUESDAY - 1800));
        // Local Sunday 23:00.
        assert_eq!(
            local_queue_time(TUESDAY - 3600 - 86_400, 0),
            (167, 6, 23, TUESDAY - 3600 - 86_400)
        );
    }

    #[test]
    fn pushback_into_blocked_queue_fails() {
        let mut q = GameTimeQueue::new();
        assert_eq!(q.pushback(7), Ok(()));
        let _ = q.block();
        assert_eq!(
            q.pushback(8),
            Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME)
        );
        assert!(q.queue.is_empty());
    }

    #[test]
    fn remove_takes_the_first_equal_key() {
        let mut q = GameTimeQueue::new();
        q.queue = vec![1, 2, 1];
        q.remove(1);
        assert_eq!(q.queue, vec![2, 1]);
        // Not in the queue: no change.
        q.remove(9);
        assert_eq!(q.queue, vec![2, 1]);
    }

    #[test]
    fn schedule_ends_at_the_first_blocked_hour() {
        let mut s = scheduler();
        let mut cs = CliSession::new(0x77);
        // Now: Tuesday 00:10 (index 24). Tuesday 03:00 (index 27) is blocked.
        let end = s.schedule(&mut cs, &table(&[27, 100]), TUESDAY + 600, 0);
        assert_eq!(end, Ok(TUESDAY + 3 * 3600));
        assert_eq!(s.queues[27].queue, vec![0x77]);
        assert_eq!(
            cs.scheduled_end_time,
            Some(GameTimeScheduleNode {
                clikey: 0x77,
                queue_index: 27
            })
        );
    }

    #[test]
    fn schedule_wraps_to_the_start_of_the_week() {
        let mut s = scheduler();
        let mut cs = CliSession::new(0x77);
        // Now: Sunday 23:00 (index 167). Monday 02:00 (index 2) is blocked: 3 hours later.
        let now = TUESDAY - 3600 - 86_400;
        assert_eq!(s.schedule(&mut cs, &table(&[2]), now, 0), Ok(now + 3 * 3600));
        assert_eq!(s.queues[2].queue, vec![0x77]);
    }

    #[test]
    fn schedule_all_hours_allowed_needs_no_schedule() {
        let mut s = scheduler();
        let mut cs = CliSession::new(0x77);
        assert_eq!(
            s.schedule(&mut cs, &table(&[]), TUESDAY, 0),
            Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_NO_NEED_TO_SCHEDULE)
        );
        assert_eq!(cs.scheduled_end_time, None);
    }

    #[test]
    fn schedule_in_blocked_hour_fails() {
        let mut s = scheduler();
        let mut cs = CliSession::new(0x77);
        assert_eq!(
            s.schedule(&mut cs, &table(&[24]), TUESDAY, 0),
            Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME)
        );
        assert!(s.queues[24].queue.is_empty());
        assert_eq!(cs.scheduled_end_time, None);
    }

    #[test]
    fn schedule_into_blocked_queue_fails() {
        let mut s = scheduler();
        let _ = s.queues[27].block();
        let mut cs = CliSession::new(0x77);
        assert_eq!(
            s.schedule(&mut cs, &table(&[27]), TUESDAY, 0),
            Err(LobbyError::LOBERR_GAME_TIME_SCHEDULE_IN_SCHEDULED_BLOCK_TIME)
        );
        assert_eq!(cs.scheduled_end_time, None);
    }

    #[test]
    fn schedule_again_releases_the_old_node() {
        let mut s = scheduler();
        let mut cs = CliSession::new(0x77);
        assert!(s.schedule(&mut cs, &table(&[27]), TUESDAY, 0).is_ok());
        // The C++ logs a crash, releases the old node and keeps the new node.
        assert!(s.schedule(&mut cs, &table(&[30]), TUESDAY, 0).is_ok());
        assert!(s.queues[27].queue.is_empty());
        assert_eq!(s.queues[30].queue, vec![0x77]);
        assert_eq!(cs.scheduled_end_time.map(|n| n.queue_index), Some(30));
    }

    #[test]
    fn unschedule_removes_the_node() {
        let mut s = scheduler();
        s.queues[27].queue = vec![5, 0x77];
        let cs = CliSession::new(0x77);
        let node = GameTimeScheduleNode {
            clikey: 0x77,
            queue_index: 27,
        };
        s.unschedule(&cs, &node);
        assert_eq!(s.queues[27].queue, vec![5]);
    }

    #[test]
    fn unschedule_index_out_of_range_does_nothing() {
        let mut s = scheduler();
        let before = s.clone();
        let cs = CliSession::new(0x77);
        for queue_index in [-1, 168] {
            s.unschedule(
                &cs,
                &GameTimeScheduleNode {
                    clikey: 0x77,
                    queue_index,
                },
            );
        }
        assert_eq!(s, before);
    }
}
