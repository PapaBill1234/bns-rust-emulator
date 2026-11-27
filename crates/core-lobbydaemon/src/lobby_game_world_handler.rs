//! PDB: the `HandleLobbyGame_*` handlers that start the game world jobs (LobbyGamePacketHandler.cpp): the enter
//! world request, the leave world request and the logout notify.
//!
//! Shard model: the enter world request goes to the shard of the token key, because that shard issued the token.
//! The leave world request and the logout notify find the session by pc-id, as the handlers of
//! `lobby_game_pcid_handler` do (`GamedPcidReq::World`).
//!
//! LIFT: `LobbyJobManager::Start` cannot fail in the port. So the "start job fail" branches (lines 379, 446 and
//! 547 of the lift) cannot occur.

use std::net::Ipv4Addr;

use contract::{Address, Cx};

use proto::lobby_game::LobbyGameFailReason as R;

use crate::enter_game_world_job::EnterGameWorldJob;
use crate::gamed_channel::GamedChannel;
use crate::leave_game_world_job::LeaveGameWorldJob;
use crate::lobby_game_data_handler::UpdateCharacterDataReq;
use crate::lobby_game_job_handler::Fields;
use crate::lobby_job::{CliSessionJobKind, shard_of_key};
use crate::lobby_token::{Kind, VerifyFail};
use crate::logout_in_game_world_job::{LogoutInGameWorldJob, hex};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the decoded fields of `HandleLobbyGame_EnterWorldReq` (0x89270). They go to the shard of the token key.
/// No PDB name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnterWorldReq {
    /// The gamed. The replies go to it.
    pub channel: GamedChannel,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `clikey`.
    pub clikey: u64,
    /// PDB: `tokenkey`.
    pub tokenkey: u64,
    /// PDB: `addr`. The client address in memory order.
    pub addr: u32,
}

/// LIFT: the work of the world handlers after `Select_index_pcid`, as an owned value. It can go to another shard.
/// No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldPcidReq {
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_LeaveWorldReq` (0x899a0).
    LeaveWorld {
        /// The gamed. The replies go to it.
        channel: GamedChannel,
        /// PDB: `gametid`.
        gametid: u64,
        /// PDB: `clikey`.
        clikey: u64,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_LogoutNotify` (0x8a060).
    Logout {
        /// PDB: `clikey`.
        clikey: u64,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250).
    UpdateCharacterData(UpdateCharacterDataReq),
}

impl WorldPcidReq {
    /// LIFT: the "no such cli-session" branch of each handler. No PDB name.
    pub(crate) fn no_session(&self, cx: &mut Cx<'_, Msg, Job>, wid: i16, pcid: u64) {
        match self {
            Self::LeaveWorld {
                channel,
                gametid,
                clikey,
            } => {
                tracing::error!(
                    channel_id = wid,
                    game_tid = hex(*gametid),
                    pcid = hex(pcid),
                    cli_key = hex(*clikey),
                    "[gamed], handle leave world req fail; no such cli-session"
                );
                channel.send_leave_world_fail(cx, *gametid, R::LOBBYGAME_NO_SUCH_SESSION);
            }
            Self::Logout { clikey } => tracing::error!(
                channel_id = wid,
                pcid = hex(pcid),
                cli_key = hex(*clikey),
                "[gamed], handle logout notify fail; no such cli-session"
            ),
            Self::UpdateCharacterData(req) => req.no_session(cx),
        }
    }
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_EnterWorldReq` (LobbyDaemon 0x89270). The result is always true.
    ///
    /// LIFT: the decode runs on the shard of the gamed session. The step after it runs on the shard of the token
    /// key ([`Self::gamed_enter_world`]).
    pub(crate) fn handle_lobby_game_enter_world_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let clikey = f.q();
        let tokenkey = f.q();
        let addr = f.get(contract::Reader::u32);
        let req = EnterWorldReq {
            channel: ch,
            gametid,
            clikey,
            tokenkey,
            addr,
        };
        if !f.ok {
            enter_world_log(&req, "[gamed], handle enter world req fail; decompose fail");
            return true;
        }
        let owner = shard_of_key(tokenkey);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(Address::Shard(owner), Msg::GamedEnterWorld(req));
            return true;
        }
        self.gamed_enter_world(cx, req);
        true
    }

    /// LIFT: the step of `HandleLobbyGame_EnterWorldReq` (0x89270) after the decode, on the shard of the token key.
    /// No PDB name.
    ///
    /// LIFT: the Rust token holds the cli-key, not a session pointer. A token whose session is gone gives the
    /// "token has no cli-session" branch. `AlertSender::Write` of that branch is not ported; the log line stays.
    ///
    /// LIFT: `LobbyTokenDesk::verify_token` removes the token. So the `LobbyToken::Expire` calls of the "not target
    /// world" and "initialize job fail" branches have nothing to do.
    pub(crate) fn gamed_enter_world(&mut self, cx: &mut Cx<'_, Msg, Job>, req: EnterWorldReq) {
        let ch = req.channel;
        let token =
            match self
                .token_desk
                .verify_token(Kind::TOKEN_ENTER_GAME_WORLD, req.tokenkey, req.clikey, cx.now)
            {
                Ok(token) => token,
                Err(VerifyFail::Expired) => {
                    enter_world_log(&req, "[gamed], handle enter world req fail; expired token");
                    ch.send_enter_world_fail(
                        cx,
                        req.gametid,
                        R::LOBBYGAME_ENTERWORLDFAILREASON_TOKEN_EXPIRED,
                    );
                    return;
                }
                Err(VerifyFail::Fail) => {
                    enter_world_log(
                        &req,
                        "[gamed], handle enter world req fail; token verification fail",
                    );
                    ch.send_enter_world_fail(
                        cx,
                        req.gametid,
                        R::LOBBYGAME_ENTERWORLDFAILREASON_TOKEN_VERIFICATION_FAIL,
                    );
                    return;
                }
            };
        if self.clisessions.select(token.clikey).is_none() {
            enter_world_log(
                &req,
                "== CRASH == [gamed], handle enter world req fail; token has no cli-session",
            );
            ch.send_enter_world_fail(cx, req.gametid, R::LOBBYGAME_SYSTEM_ERROR);
            return;
        }
        if token.target_game_world != ch.wid {
            enter_world_log(&req, "[gamed], handle enter world req fail; not target world");
            ch.send_enter_world_fail(
                cx,
                req.gametid,
                R::LOBBYGAME_ENTERWORLDFAILREASON_NOT_TARGET_WORLD,
            );
            return;
        }
        let Some(job) = EnterGameWorldJob::initialize(ch, req.gametid, token.target_pcid) else {
            enter_world_log(&req, "[gamed], handle enter world req fail; initialize job fail");
            ch.send_enter_world_fail(cx, req.gametid, R::LOBBYGAME_INVALID_PARAMETER);
            return;
        };
        let _ = self.start_job(
            cx,
            token.clikey,
            CliSessionJobKind::EnterGameWorld(job),
            EnterGameWorldJob::TASK_INIT,
        );
        enter_world_log(&req, "[gamed], handle enter world req ok");
    }

    /// PDB: `HandleLobbyGame_LeaveWorldReq` (LobbyDaemon 0x899a0). The result is always true.
    pub(crate) fn handle_lobby_game_leave_world_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let pcid = f.q();
        let clikey = f.q();
        if !f.ok {
            tracing::error!(
                channel_id = ch.wid,
                game_tid = hex(gametid),
                pcid = hex(pcid),
                cli_key = hex(clikey),
                "[gamed], handle leave world req fail; decompose fail"
            );
            return true;
        }
        let req = WorldPcidReq::LeaveWorld {
            channel: ch,
            gametid,
            clikey,
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, req.into());
        true
    }

    /// PDB: `HandleLobbyGame_LogoutNotify` (LobbyDaemon 0x8a060). The result is always true.
    pub(crate) fn handle_lobby_game_logout_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let pcid = f.q();
        let clikey = f.q();
        if !f.ok {
            tracing::error!(
                channel_id = ch.wid,
                pcid = hex(pcid),
                cli_key = hex(clikey),
                "[gamed], handle logout notify fail; decompose fail"
            );
            return true;
        }
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, WorldPcidReq::Logout { clikey }.into());
        true
    }

    /// LIFT: the step of the world handlers after `Select_index_pcid`. `found` is the cli key of the index. No PDB
    /// name.
    pub(crate) fn world_pcid_run(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        found: u64,
        wid: i16,
        pcid: u64,
        req: WorldPcidReq,
    ) {
        let Some(cs) = self.clisessions.select(found) else {
            req.no_session(cx, wid, pcid);
            return;
        };
        let found_cli_key = hex(cs.clikey);
        let cs_clikey = cs.clikey;
        match req {
            WorldPcidReq::LeaveWorld {
                channel,
                gametid,
                clikey,
            } => {
                let (game_tid, pcid_x, cli_key) = (hex(gametid), hex(pcid), hex(clikey));
                if cs_clikey != clikey {
                    tracing::error!(
                        clisession_cli_key = found_cli_key,
                        channel_id = wid,
                        game_tid,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle leave world req fail; clikey mismatch"
                    );
                    channel.send_leave_world_fail(cx, gametid, R::LOBBYGAME_NO_SUCH_SESSION);
                    return;
                }
                let Some(job) = LeaveGameWorldJob::initialize(channel, gametid, pcid) else {
                    tracing::error!(
                        channel_id = wid,
                        game_tid,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle leave world req fail; initialize job fail"
                    );
                    // BUG: 0x899a0 sends an enter world fail, not a leave world fail. Kept as in the original.
                    channel.send_enter_world_fail(cx, gametid, R::LOBBYGAME_INVALID_PARAMETER);
                    return;
                };
                let _ = self.start_job(
                    cx,
                    found,
                    CliSessionJobKind::LeaveGameWorld(job),
                    LeaveGameWorldJob::TASK_INIT,
                );
                tracing::debug!(
                    channel_id = wid,
                    game_tid,
                    pcid = pcid_x,
                    cli_key,
                    "[gamed], handle leave world req ok"
                );
            }
            WorldPcidReq::Logout { clikey } => {
                let (pcid_x, cli_key) = (hex(pcid), hex(clikey));
                if cs_clikey != clikey {
                    tracing::error!(
                        found_cli_key,
                        channel_id = wid,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle logout notify fail; cli-key mismatch"
                    );
                    return;
                }
                let Some(job) = LogoutInGameWorldJob::initialize(wid) else {
                    tracing::error!(
                        channel_id = wid,
                        pcid = pcid_x,
                        cli_key,
                        "[gamed], handle logout notify fail; init job fail"
                    );
                    return;
                };
                let _ = self.start_job(
                    cx,
                    found,
                    CliSessionJobKind::LogoutInGameWorld(job),
                    LogoutInGameWorldJob::TASK_INIT,
                );
                tracing::debug!(
                    channel_id = wid,
                    pcid = pcid_x,
                    cli_key,
                    "[gamed], handle logout notify ok"
                );
            }
            WorldPcidReq::UpdateCharacterData(req) => {
                if let Some(cs) = self.clisessions.select(found) {
                    req.run(cx, cs, found);
                }
            }
        }
    }
}

/// LIFT: the log of each branch of `HandleLobbyGame_EnterWorldReq` (0x89270). Each branch has the same fields. No
/// PDB name.
///
/// BUG: 0x89270: the log format is `token:0x%I64d`, a decimal value after "0x". Kept as in the original.
fn enter_world_log(req: &EnterWorldReq, msg: &'static str) {
    let token = format!("0x{}", req.tokenkey);
    let ip_address = Ipv4Addr::from(req.addr.to_le_bytes());
    let (channel_id, game_tid, cli_key) = (req.channel.wid, hex(req.gametid), hex(req.clikey));
    if msg.ends_with(" ok") {
        tracing::debug!(channel_id, game_tid, cli_key, token, %ip_address, "{msg}");
    } else {
        tracing::error!(channel_id, game_tid, cli_key, token, %ip_address, "{msg}");
    }
}
