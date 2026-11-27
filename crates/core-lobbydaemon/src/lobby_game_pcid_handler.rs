//! PDB: the `HandleLobbyGame_*` handlers that find the cli session with `CliSessionManager::Select_index_pcid`
//! (LobbyGamePacketHandler.cpp). This card ports the bot score notify.
//!
//! Shard model: each shard has its own pc-id index. The shard of the gamed session looks first. If its index does
//! not have the pc-id, the request goes to the next shard as [`Msg::GamedPcid`]. The last shard logs "no such
//! cli-session".
//!
//! PARITY: the C++ has one index for the process. A request that visits other shards can run after a later
//! request. The gamed does not wait for a reply.

use contract::{Address, Cx, ShardId};

use crate::gamed_channel::GamedChannel;
use crate::lobby_game_job_handler::Fields;
use crate::{Job, LobbyDaemon, Msg};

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
}

impl GamedPcidReq {
    /// LIFT: the log text of "no such cli-session". No PDB name.
    fn log_no_session(&self, channel_id: i16, pcid: u64) {
        match self {
            Self::UpdateBotScore { clikey, bot_score } => tracing::error!(
                channel_id,
                pcid = format_args!("0x{pcid:X}"),
                cli_key = format_args!("0x{clikey:X}"),
                bot_score,
                "[gamed], handle update bot score notify fail; no such cli-session"
            ),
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
            self.gamed_pcid_run(clikey, wid, pcid, &req);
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
        req.log_no_session(wid, pcid);
    }

    /// LIFT: the step after `Select_index_pcid`. `found` is the cli key of the index. No PDB name.
    ///
    /// LIFT: an index entry with no session gives the "no such cli-session" log. The C++ index holds the session
    /// pointer, so this case cannot occur there.
    fn gamed_pcid_run(&mut self, found: u64, channel_id: i16, pcid: u64, req: &GamedPcidReq) {
        let Some(cs) = self.clisessions.sessions.get_mut(&found) else {
            req.log_no_session(channel_id, pcid);
            return;
        };
        match *req {
            GamedPcidReq::UpdateBotScore { clikey, bot_score } => {
                if cs.clikey != clikey {
                    tracing::error!(
                        found_cli_key = format_args!("0x{:X}", cs.clikey),
                        channel_id,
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
                        channel_id,
                        pcid = format_args!("0x{pcid:X}"),
                        cli_key = format_args!("0x{clikey:X}"),
                        bot_score,
                        "[gamed], handle update character-data fail; update fail"
                    );
                } else {
                    tracing::debug!(
                        channel_id,
                        pcid = format_args!("0x{pcid:X}"),
                        cli_key = format_args!("0x{clikey:X}"),
                        bot_score,
                        "[gamed], handle update bot score notify ok"
                    );
                }
            }
        }
    }
}
