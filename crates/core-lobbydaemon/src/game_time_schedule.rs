//! PDB: `GameTimeQueue` and `GameTimeScheduler` (GameTimeSchedule.obj). The game-time service: each hour of the
//! week has one queue of sessions. At the start of an hour the scheduler blocks the queue of that hour and stops
//! the play of each session in it.
//!
//! Each shard keeps its own scheduler for the sessions that it owns.
//!
//! ❓ `GameTimeScheduler::Start` (0x4c150, local time), `Schedule` (0x4c390) and `Unschedule` (0x4c6a0) are not
//! ported. `LobbyConfig::_enableGameTimeSchedule` is not in the core config. So the daemon has no scheduler and
//! the timer never starts.

use contract::{Cx, TimerToken};

use crate::cli_session::LobbyError;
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller LobbyDaemon::initialize (enableGameTimeSchedule) not ported"
        )
    )]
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "caller LobbyDaemon::initialize (enableGameTimeSchedule) not ported"
        )
    )]
    pub(crate) fn initialize(&mut self) -> bool {
        for (i, q) in (0i32..).zip(self.queues.iter_mut()) {
            q.index = i;
        }
        tracing::debug!("[game-time], init scheduler ok");
        true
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
