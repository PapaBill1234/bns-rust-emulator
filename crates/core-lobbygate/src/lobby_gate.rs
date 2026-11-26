//! `LobbyGate.cpp`: the daemon object. Close timers and the cooldown.

use contract::{Action, Address, Cx, SessionId, ShardId, TimerToken};

use crate::{Job, KIND_CLIENT_SESSION_TIMER_JOB, KIND_LOBBY_GATE_COOLDOWN_TIMER, LobbyGate, Msg};

// LIFT: no PDB name. The literal 3000 is in `LobbyGate::cooldown` (LobbyGate 0x13d20)
// and in `LobbyGateCooldownTimer::HandleEvent` (0x13bf0).
const COOLDOWN_TIMER_INTERVAL_MS: u32 = 3000;

/// PDB: `LobbyGateCooldownTimer`. Each shard has its own timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateCooldownTimer {
    /// PDB: `LobbyGateCooldownTimer::_elapsed`, in ms.
    elapsed: i64,
    /// PDB: `LobbyGateCooldownTimer::_completeDelay`, in ms.
    complete_delay: i64,
}

impl LobbyGate {
    /// PDB: `LobbyGate::AddJobTimer` (LobbyGate 0x12bf0).
    ///
    /// Starts the close timer of a client that LobbyD kicked or closed.
    /// `client-close-timeout` of 0 or less = no timer.
    // PARITY: the C++ makes a new timer for each call. Here a second call moves the timer.
    pub(crate) fn add_job_timer(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId, reason: u8) {
        let Ok(timeout) = u64::try_from(self.config.client_close_timeout) else {
            return;
        };
        if timeout == 0 {
            return;
        }
        let Some(client) = self.clients.get_mut(session) else {
            return;
        };
        client.timer_reason = reason;
        cx.set_timer_in(
            TimerToken(KIND_CLIENT_SESSION_TIMER_JOB | u64::from(session.slot())),
            timeout,
        );
    }

    /// PDB: `LobbyGate::cooldown` (LobbyGate 0x13d20).
    ///
    /// The host sends [`Msg::Cooldown`] to each shard. The shard takes no new
    /// client and closes its clients each 3 s.
    pub(crate) fn cooldown(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if self.cooldown.is_some() {
            return;
        }
        tracing::info!("[lobbygate], cooldown started");
        self.cooldown = Some(LobbyGateCooldownTimer {
            elapsed: 0,
            complete_delay: 1000 * i64::from(self.config.cooldown_complete_delay),
        });
        cx.set_timer_in(
            TimerToken(KIND_LOBBY_GATE_COOLDOWN_TIMER),
            u64::from(COOLDOWN_TIMER_INTERVAL_MS),
        );
    }

    /// PDB: `LobbyGateCooldownTimer::HandleEvent` (LobbyGate 0x13bf0).
    pub(crate) fn lobby_gate_cooldown_timer_handle_event(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        let Some(mut timer) = self.cooldown else { return };
        timer.elapsed += i64::from(COOLDOWN_TIMER_INTERVAL_MS);
        self.cooldown = Some(timer);
        let remain_client = self.disconnect_all(cx);
        let remain_time = (timer.complete_delay - timer.elapsed).max(0);
        // BUG(fixed): 0x13bf0: the C++ log text says "remain-time:%d(sec)" but the value is in
        // ms. Fix: the field name has the unit. Client sees: same.
        tracing::info!(
            remain_client_count = remain_client,
            remain_time_ms = remain_time,
            "[cooldown], report status"
        );
        if remain_client != 0 && timer.complete_delay >= timer.elapsed {
            cx.set_timer_in(
                TimerToken(KIND_LOBBY_GATE_COOLDOWN_TIMER),
                u64::from(COOLDOWN_TIMER_INTERVAL_MS),
            );
            return;
        }
        tracing::info!("[lobbygate], cooldown completed");
        // PDB: `Daemon::setState(8)` (STATE_COOLDOWNED). The home shard counts the shards.
        if self.home.is_some() {
            self.cooldown_completed(cx);
        } else {
            cx.post(Address::Shard(ShardId(0)), Msg::CooldownCompleted);
        }
    }

    // LIFT: no PDB name. The C++ has one timer for the process and sets the daemon state.
    // ❓ The port stops the daemon when each shard is done. The C++ only sets the state 8;
    // the code that reads the state is in BloodLib (`Daemon`).
    /// Counts a shard that completed its cooldown. Home shard only.
    pub(crate) fn cooldown_completed(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        self.cooldowned_shards = self.cooldowned_shards.saturating_add(1);
        if self.cooldowned_shards >= cx.shard.count {
            cx.out.push(Action::Shutdown);
        }
    }
}
