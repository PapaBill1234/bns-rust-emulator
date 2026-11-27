//! `LobbyGate.cpp`: the daemon object. Close timers and the cooldown.

use contract::{Action, Address, Cx, SessionId, ShardId, TimerToken};

use crate::{Job, KIND_CLIENT_SESSION_TIMER_JOB, KIND_LOBBY_GATE_COOLDOWN_TIMER, LobbyGate, Msg};

// LIFT: no PDB name. The literal 3000 is in `LobbyGate::cooldown` (LobbyGate 0x13d20)
// and in `LobbyGateCooldownTimer::HandleEvent` (0x13bf0).
const COOLDOWN_TIMER_INTERVAL_MS: u32 = 3000;

/// PDB: `LobbyGate::ShortName` (LobbyGate 0x12690).
pub const SHORT_NAME: &str = "lobbygate";
/// PDB: `LobbyGate::Name` (LobbyGate 0x126a0).
pub const NAME: &str = "LobbyGate";
/// PDB: `LobbyGate::ServiceName` (LobbyGate 0x126b0).
pub const SERVICE_NAME: &str = "BnS lobby gate";
/// PDB: `LobbyGate::Descriptions` (LobbyGate 0x126c0).
pub const DESCRIPTIONS: &str = "Blade&Soul Lobby Gate";
/// The text after the version. The host writes it for `--version`.
///
/// PDB: `LobbyGate::PrintDependency` (LobbyGate 0x12b60).
pub const PRINT_DEPENDENCY: &str = "packet lobbygate 58.0\npacket lobby-lobbygate 58.0\nlib xmlreader 15.0\n\
security cert 6.0\nconfig bns-common-config 2\nconfig contents-rule-client 65.0\nconfig contents-rule-server 72.0\n";

/// PDB: `LobbyGateCooldownTimer`. Each shard has its own timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LobbyGateCooldownTimer {
    /// PDB: `LobbyGateCooldownTimer::_elapsed`, in ms.
    elapsed: i64,
    /// PDB: `LobbyGateCooldownTimer::_completeDelay`, in ms.
    complete_delay: i64,
}

impl LobbyGate {
    /// PDB: `LobbyGate::initialize` (LobbyGate 0x12e70), the contents rule config part.
    /// PDB: `LobbyGate::initNetwork` (LobbyGate 0x13220), the LobbyD part (`LobbyD::Hello`).
    /// PDB: `LobbyGate::onStart` (LobbyGate 0x13550).
    ///
    /// The home shard loads the contents rule config and connects to LobbyD.
    /// Another shard does nothing. The host does the rest of the C++ start:
    /// the config, the certification file, the client port and the idle limit.
    // PARITY: the C++ also loads `bns.common.config.xml`. No LobbyGate code reads a value of it,
    // thus the port does not load it.
    pub(crate) fn init_network(&mut self, cx: &mut Cx<'_, Msg, Job>) {
        if self.home.is_none() {
            return;
        }
        cx.job(Job::LoadContentsRuleConfig);
        cx.out.push(Action::Connect {
            link: self.lobby_d_link,
        });
        tracing::info!("[lobbygate], ready");
    }

    /// PDB: `LobbyGate::shutdown` (LobbyGate 0x13580).
    ///
    /// The C++ frees the managers and the LobbyD channel. Here `Drop` does that,
    /// and the runtime closes the sessions.
    pub(crate) fn shutdown(&mut self) {
        if self.home.is_some() {
            tracing::info!("[lobbygate], shutdown");
        }
    }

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
