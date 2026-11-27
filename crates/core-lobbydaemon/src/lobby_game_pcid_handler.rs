//! PDB: the `HandleLobbyGame_*` handlers that find the cli session with `CliSessionManager::Select_index_pcid`
//! (LobbyGamePacketHandler.cpp): the bot score notify and the start, stop and abandon charge requests.
//!
//! Shard model: each shard has its own pc-id index. The shard of the gamed session looks first. If its index does
//! not have the pc-id, the request goes to the next shard as [`Msg::GamedPcid`]. The last shard logs "no such
//! cli-session".
//!
//! PARITY: the C++ has one index for the process. A request that visits other shards can run after a later
//! request.
//!
//! LIFT: `LobbyJobManager::Start` cannot fail in the port. So the "start job fail" branches of the charge handlers
//! (lines 828, 888 and 944 of the lift) cannot occur.

use contract::{Address, Cx, ShardId};

use proto::lobby_game::LobbyGameFailReason as R;

use crate::abandon_charge_job::AbandonChargeJob;
use crate::gamed_channel::GamedChannel;
use crate::gamed_channel_stub::GamedChannelStub;
use crate::lobby_game_job_handler::Fields;
use crate::lobby_game_other_handler::OtherPcidReq;
use crate::lobby_game_world_handler::WorldPcidReq;
use crate::lobby_job::CliSessionJobKind;
use crate::start_charge_job::StartChargeJob;
use crate::stop_charge_job::StopChargeJob;
use crate::{Job, LobbyDaemon, Msg};

/// PDB: the `chargeKey` buffer (`wchar_t[65]`) of the stop and abandon charge handlers. The limit of format `s`
/// counts the end zero.
const CHARGE_KEY_MAX: usize = 64;

/// LIFT: the work of one pc-id handler after the decode, as an owned value. It can go to another shard. No PDB
/// name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GamedPcidReq {
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_UpdateBotScoreNotify` (0x89d90).
    UpdateBotScore {
        /// PDB: `clikey`.
        clikey: u64,
        /// PDB: `botScore`.
        bot_score: i32,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_StartChargeReq` (0x8b5b0).
    StartCharge {
        /// The gamed. The fail reply goes to it.
        channel: GamedChannel,
        /// PDB: `tid`.
        tid: u64,
        /// PDB: `clikey`.
        clikey: u64,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_StopChargeReq` (0x8b9b0).
    StopCharge {
        /// The gamed. The fail reply goes to it.
        channel: GamedChannel,
        /// PDB: `tid`.
        tid: u64,
        /// PDB: `clikey`.
        clikey: u64,
        /// PDB: `chargeKey`.
        charge_key: String,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_AbandonChargeNotify` (0x8be60).
    AbandonCharge {
        /// PDB: `clikey`.
        clikey: u64,
        /// PDB: `chargeKey`.
        charge_key: String,
    },
    /// The world handlers. See `lobby_game_world_handler`.
    World(WorldPcidReq),
    /// The NP and jumping handlers. See `lobby_game_other_handler`.
    Other(OtherPcidReq),
}

impl From<WorldPcidReq> for GamedPcidReq {
    fn from(req: WorldPcidReq) -> Self {
        Self::World(req)
    }
}

impl From<OtherPcidReq> for GamedPcidReq {
    fn from(req: OtherPcidReq) -> Self {
        Self::Other(req)
    }
}

impl GamedPcidReq {
    /// LIFT: the "no such cli-session" branch of each handler. No PDB name.
    fn no_session(&self, cx: &mut Cx<'_, Msg, Job>, wid: i16, pcid: u64) {
        match self {
            Self::UpdateBotScore { clikey, bot_score } => tracing::error!(
                channel_id = wid,
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                bot_score,
                "[gamed], handle update bot score notify fail; no such cli-session"
            ),
            Self::StartCharge { channel, tid, clikey } => {
                tracing::error!(
                    wid,
                    tid = format_args!("0x{tid:X}"),
                    pcid = format_args!("0x{pcid:X}"),
                    cli_key = format_args!("0x{clikey:X}"),
                    "[gamed], handle start charge request fail; no such cli-session"
                );
                channel.send_start_charge_fail(cx, *tid, R::LOBBYGAME_NO_SUCH_SESSION);
            }
            Self::StopCharge {
                channel,
                tid,
                clikey,
                charge_key,
            } => {
                tracing::error!(
                    wid,
                    tid = format_args!("0x{tid:X}"),
                    pcid = format_args!("0x{pcid:X}"),
                    cli_key = format_args!("0x{clikey:X}"),
                    charge_key,
                    "[gamed], handle stop charge request fail; no such cli-session"
                );
                channel.send_stop_charge_fail(cx, *tid, R::LOBBYGAME_NO_SUCH_SESSION);
            }
            Self::AbandonCharge { clikey, charge_key } => tracing::error!(
                wid,
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                charge_key,
                "[gamed], handle abandon charge req fail; no such cli-session"
            ),
            Self::World(req) => req.no_session(cx, wid, pcid),
            Self::Other(req) => req.no_session(cx, wid, pcid),
        }
    }
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_UpdateBotScoreNotify` (LobbyDaemon 0x89d90). The result is always true.
    pub(crate) fn handle_lobby_game_update_bot_score_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let pcid = f.q();
        let clikey = f.q();
        let bot_score = f.i();
        if !f.ok {
            tracing::error!(
                channel_id = ch.wid,
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                bot_score,
                "[gamed], handle update bot score notify fail; decompose fail"
            );
            return true;
        }
        self.gamed_pcid_route(
            cx,
            ch.wid,
            pcid,
            1,
            GamedPcidReq::UpdateBotScore { clikey, bot_score },
        );
        true
    }

    /// PDB: `HandleLobbyGame_StartChargeReq` (LobbyDaemon 0x8b5b0). The result is always true.
    pub(crate) fn handle_lobby_game_start_charge_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let pcid = f.q();
        let clikey = f.q();
        if !f.ok {
            tracing::error!(
                wid = ch.wid,
                tid = format_args!("0x{tid:X}"),
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                "[gamed], handle start charge request fail; decompose fail"
            );
            return true;
        }
        let req = GamedPcidReq::StartCharge {
            channel: ch,
            tid,
            clikey,
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, req);
        true
    }

    /// PDB: `HandleLobbyGame_StopChargeReq` (LobbyDaemon 0x8b9b0). The result is always true.
    pub(crate) fn handle_lobby_game_stop_charge_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let pcid = f.q();
        let clikey = f.q();
        let charge_key = f.get(|r| r.wstr_max(CHARGE_KEY_MAX).map(|k| k.to_string_lossy()));
        if !f.ok {
            tracing::error!(
                wid = ch.wid,
                tid = format_args!("0x{tid:X}"),
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                charge_key,
                "[gamed], handle stop charge request fail; decompose fail"
            );
            return true;
        }
        let req = GamedPcidReq::StopCharge {
            channel: ch,
            tid,
            clikey,
            charge_key,
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, req);
        true
    }

    /// PDB: `HandleLobbyGame_AbandonChargeNotify` (LobbyDaemon 0x8be60). The result is always true.
    pub(crate) fn handle_lobby_game_abandon_charge_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let pcid = f.q();
        let clikey = f.q();
        let charge_key = f.get(|r| r.wstr_max(CHARGE_KEY_MAX).map(|k| k.to_string_lossy()));
        if !f.ok {
            tracing::error!(
                wid = ch.wid,
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                charge_key,
                "[gamed], handle abandon charge req fail; decompose fail"
            );
            return true;
        }
        let req = GamedPcidReq::AbandonCharge { clikey, charge_key };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, req);
        true
    }

    /// LIFT: `CliSessionManager::Select_index_pcid` over the shards. `hops` counts the shards that looked,
    /// this shard included. No PDB name.
    pub(crate) fn gamed_pcid_route(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        wid: i16,
        pcid: u64,
        hops: u16,
        req: GamedPcidReq,
    ) {
        if let Some(clikey) = self.clisessions.index.select_index_pcid(wid, pcid) {
            self.gamed_pcid_run(cx, clikey, wid, pcid, req);
            return;
        }
        if hops < self.shard.count {
            let next = ShardId((self.shard.id.0 + 1) % self.shard.count);
            cx.post(
                Address::Shard(next),
                Msg::GamedPcid {
                    wid,
                    pcid,
                    hops: hops + 1,
                    req,
                },
            );
            return;
        }
        req.no_session(cx, wid, pcid);
    }

    /// LIFT: the step after `Select_index_pcid`. `found` is the cli key of the index. No PDB name.
    ///
    /// LIFT: an index entry with no session gives the "no such cli-session" branch. The C++ index holds the
    /// session pointer, so this case cannot occur there.
    fn gamed_pcid_run(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        found: u64,
        wid: i16,
        pcid: u64,
        req: GamedPcidReq,
    ) {
        let Some(cs) = self.clisessions.sessions.get_mut(&found) else {
            req.no_session(cx, wid, pcid);
            return;
        };
        let found_cli_key = format_args!("0x{:X}", cs.clikey).to_string();
        match req {
            GamedPcidReq::UpdateBotScore { clikey, bot_score } => {
                if cs.clikey != clikey {
                    tracing::error!(
                        found_cli_key,
                        channel_id = wid,
                        pcid = format_args!("0x{pcid:X}"),
                        cli_key = format_args!("0x{clikey:X}"),
                        bot_score,
                        "[gamed], handle update bot score notify fail; cli-key mismatch"
                    );
                } else if let Err(error) = cs.update_bot_score(pcid, bot_score) {
                    // BUG: the original log text says update character-data in the bot score handler (0x89d90).
                    // ❓ The port has no `LobbyErrorDesc` table. The log gives the number; 28 or more is
                    // "LOBERR_UNDEFINED".
                    tracing::error!(
                        error = error.0,
                        channel_id = wid,
                        pcid = format_args!("0x{pcid:X}"),
                        cli_key = format_args!("0x{clikey:X}"),
                        bot_score,
                        "[gamed], handle update character-data fail; update fail"
                    );
                } else {
                    tracing::debug!(
                        channel_id = wid,
                        pcid = format_args!("0x{pcid:X}"),
                        cli_key = format_args!("0x{clikey:X}"),
                        bot_score,
                        "[gamed], handle update bot score notify ok"
                    );
                }
            }
            GamedPcidReq::StartCharge { channel, tid, clikey } => {
                let (tid_x, pcid_x, cli_key) = (hex(tid), hex(pcid), hex(clikey));
                if cs.clikey != clikey {
                    tracing::error!(
                        found_cli_key,
                        wid,
                        tid = tid_x,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle start charge request fail; cli-key mismatch"
                    );
                    channel.send_start_charge_fail(cx, tid, R::LOBBYGAME_NO_SUCH_SESSION);
                    return;
                }
                let Some(job) =
                    StartChargeJob::initialize(cs, Some(GamedChannelStub::acquire(channel.wid)), tid, pcid)
                else {
                    tracing::error!(
                        wid,
                        tid = tid_x,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle start charge request fail; init job fail"
                    );
                    channel.send_start_charge_fail(cx, tid, R::LOBBYGAME_SYSTEM_ERROR);
                    return;
                };
                let _ = self.start_job(
                    cx,
                    found,
                    CliSessionJobKind::StartCharge(job),
                    StartChargeJob::TASK_INIT,
                );
                tracing::debug!(
                    wid,
                    tid = tid_x,
                    pcid = pcid_x,
                    cli_key,
                    "[gamed], handle start charge request ok"
                );
            }
            GamedPcidReq::StopCharge {
                channel,
                tid,
                clikey,
                charge_key,
            } => {
                let (tid_x, pcid_x, cli_key) = (hex(tid), hex(pcid), hex(clikey));
                if cs.clikey != clikey {
                    tracing::error!(
                        found_cli_key,
                        wid,
                        tid = tid_x,
                        pcid = pcid_x,
                        cli_key,
                        charge_key,
                        "[gamed], handle stop charge request fail; cli-key mismatch"
                    );
                    channel.send_stop_charge_fail(cx, tid, R::LOBBYGAME_NO_SUCH_SESSION);
                    return;
                }
                let gamed = Some(GamedChannelStub::acquire(channel.wid));
                let Some(job) = StopChargeJob::initialize(cs, gamed, tid, pcid, Some(&charge_key)) else {
                    tracing::error!(
                        wid,
                        tid = tid_x,
                        pcid = pcid_x,
                        cli_key,
                        charge_key,
                        "[gamed], handle stop charge request fail; init job fail"
                    );
                    channel.send_stop_charge_fail(cx, tid, R::LOBBYGAME_SYSTEM_ERROR);
                    return;
                };
                let _ = self.start_job(
                    cx,
                    found,
                    CliSessionJobKind::StopCharge(job),
                    StopChargeJob::TASK_INIT,
                );
                tracing::debug!(
                    wid,
                    tid = tid_x,
                    pcid = pcid_x,
                    cli_key,
                    charge_key,
                    "[gamed], handle stop charge request ok"
                );
            }
            GamedPcidReq::AbandonCharge { clikey, charge_key } => {
                let (pcid_x, cli_key) = (hex(pcid), hex(clikey));
                if cs.clikey != clikey {
                    tracing::error!(
                        found_cli_key,
                        wid,
                        pcid = pcid_x,
                        cli_key,
                        charge_key,
                        "[gamed], handle abandon charge req fail; cli-key mismatch"
                    );
                    return;
                }
                let Some(job) = AbandonChargeJob::initialize(cs, pcid, Some(&charge_key)) else {
                    tracing::error!(
                        wid,
                        pcid = pcid_x,
                        cli_key,
                        charge_key,
                        "[gamed], handle abandon charge req fail; init job fail"
                    );
                    return;
                };
                let _ = self.start_job(
                    cx,
                    found,
                    CliSessionJobKind::AbandonCharge(job),
                    AbandonChargeJob::TASK_INIT,
                );
                tracing::debug!(
                    wid,
                    pcid = pcid_x,
                    cli_key,
                    charge_key,
                    "[gamed], handle abandon charge req ok"
                );
            }
            GamedPcidReq::World(req) => self.world_pcid_run(cx, found, wid, pcid, req),
            GamedPcidReq::Other(req) => self.other_pcid_run(cx, found, wid, pcid, req),
        }
    }
}

/// LIFT: the `0x%I64X` form of the logs. No PDB name.
fn hex(v: u64) -> String {
    format!("0x{v:X}")
}
