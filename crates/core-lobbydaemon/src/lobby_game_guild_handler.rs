//! PDB: the guild notify handlers of `LobbyGamePacketHandler.cpp`. Each handler decodes the packet, calls one
//! `LobbyDB` function and writes a log. The gamed gets no reply.
//!
//! LIFT: the C++ calls the database on the handler thread. The port gives the call to the job pool as
//! [`Job::GamedDb`]. The job pool writes the "db fail" or "ok" log after the call ([`GamedDbLog::done`]).
//!
//! PARITY: the "db fail" and "ok" logs come from the job pool, after the handler returns.

use contract::Cx;

use crate::character_seam::CharacterConfig;
use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::{DbOutcome, LobbyDbCall};
use crate::lobby_game_job_handler::Fields;
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the log fields of one guild notify handler. The job pool writes the log after the database call. No PDB
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamedDbLog {
    /// `HandleLobbyGame_FinishRegisterGuildNotify` (0x8d9a0).
    FinishRegisterGuild {
        /// PDB: `LgpChannelId(channel)`.
        channel_id: i16,
        /// PDB: `gametid`.
        gametid: u64,
        /// PDB: `guildid`.
        guildid: u64,
    },
    /// `HandleLobbyGame_CancelRegisterGuildNotify` (0x8db10).
    CancelRegisterGuild {
        /// PDB: `LgpChannelId(channel)`.
        channel_id: i16,
        /// PDB: `gametid`.
        gametid: u64,
        /// PDB: `guildid`.
        guildid: u64,
    },
    /// `HandleLobbyGame_FinishRenameGuildNotify` (0x8e010).
    FinishRenameGuild {
        /// PDB: `LgpChannelId(channel)`.
        channel_id: i16,
        /// PDB: `tid`.
        tid: u64,
        /// PDB: `guildId`.
        guild_id: u64,
        /// PDB: `renameKey`.
        rename_key: u64,
    },
    /// `HandleLobbyGame_CancelRenameGuildNotify` (0x8e220).
    CancelRenameGuild {
        /// PDB: `LgpChannelId(channel)`.
        channel_id: i16,
        /// PDB: `renameKey`.
        rename_key: u64,
    },
    /// `HandleLobbyGame_DeleteGuildNotify` (0x8e390).
    DeleteGuild {
        /// PDB: `LgpChannelId(channel)`.
        channel_id: i16,
        /// PDB: `gametid`.
        gametid: u64,
        /// PDB: `guildid`.
        guildid: u64,
    },
}

impl GamedDbLog {
    /// LIFT: the logs of the handler after the `LobbyDB` call. `Err(dbrtn)` is the C++ `false` result.
    pub fn done(&self, outcome: &DbOutcome) {
        let dbrtn = outcome.as_ref().err().copied();
        match (*self, dbrtn) {
            (
                Self::FinishRegisterGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                Some(dbrtn),
            ) => tracing::error!(
                dbrtn,
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle finish register guild notify fail; db fail"
            ),
            (
                Self::FinishRegisterGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                None,
            ) => tracing::debug!(
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle finish register guild notify ok"
            ),
            (
                Self::CancelRegisterGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                Some(dbrtn),
            ) => tracing::error!(
                dbrtn,
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle cancel register guild notify fail; db fail"
            ),
            (
                Self::CancelRegisterGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                None,
            ) => tracing::debug!(
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle cancel register guild notify ok"
            ),
            (
                Self::FinishRenameGuild {
                    channel_id,
                    tid,
                    guild_id,
                    rename_key,
                },
                Some(dbrtn),
            ) => tracing::error!(
                dbrtn,
                channel_id,
                game_tid = format_args!("0x{tid:X}"),
                guild_id = format_args!("0x{guild_id:X}"),
                guild_rename_key = format_args!("0x{rename_key:X}"),
                "[gamed], rename-guild; handle finish rename guild notify fail; db fail"
            ),
            (
                Self::FinishRenameGuild {
                    channel_id,
                    tid,
                    guild_id,
                    rename_key,
                },
                None,
            ) => tracing::debug!(
                channel_id,
                game_tid = format_args!("0x{tid:X}"),
                guild_id = format_args!("0x{guild_id:X}"),
                guild_rename_key = format_args!("0x{rename_key:X}"),
                "[gamed], rename-guild; handle finish rename guild notify ok"
            ),
            (
                Self::CancelRenameGuild {
                    channel_id,
                    rename_key,
                },
                Some(dbrtn),
            ) => tracing::error!(
                dbrtn,
                channel_id,
                guild_rename_key = format_args!("0x{rename_key:X}"),
                "[gamed], rename-guild; handle cancel rename guild notify fail; db fail"
            ),
            (
                Self::CancelRenameGuild {
                    channel_id,
                    rename_key,
                },
                None,
            ) => tracing::debug!(
                channel_id,
                guild_rename_key = format_args!("0x{rename_key:X}"),
                "[gamed], rename-guild; handle cancel rename guild notify ok"
            ),
            (
                Self::DeleteGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                Some(dbrtn),
            ) => tracing::error!(
                dbrtn,
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle delete guild notify fail; db fail"
            ),
            (
                Self::DeleteGuild {
                    channel_id,
                    gametid,
                    guildid,
                },
                None,
            ) => tracing::debug!(
                channel_id,
                game_tid = format_args!("0x{gametid:X}"),
                guild_id = format_args!("0x{guildid:X}"),
                "[gamed], handle delete guild notify ok"
            ),
        }
    }
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_FinishRegisterGuildNotify` (LobbyDaemon 0x8d9a0). The result is always true.
    pub(crate) fn handle_lobby_game_finish_register_guild_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let guildid = f.q();
        if !f.ok {
            tracing::error!("[gamed], handle finish register guild notify fail; decompose fail");
            return true;
        }
        let log = GamedDbLog::FinishRegisterGuild {
            channel_id: ch.wid,
            gametid,
            guildid,
        };
        if guildid == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::FinishGuildRegistration`.
            tracing::error!("[lobbydb], finish guild registration fail; invalid parameter");
            log.done(&Err(0));
            return true;
        }
        gamed_db(cx, LobbyDbCall::FinishGuildRegistration { guildid }, log);
        true
    }

    /// PDB: `HandleLobbyGame_CancelRegisterGuildNotify` (LobbyDaemon 0x8db10). The result is always true.
    pub(crate) fn handle_lobby_game_cancel_register_guild_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let guildid = f.q();
        if !f.ok {
            tracing::error!("[gamed], handle cancel register guild notify fail; decompose fail");
            return true;
        }
        let log = GamedDbLog::CancelRegisterGuild {
            channel_id: ch.wid,
            gametid,
            guildid,
        };
        if guildid == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::CancelGuildRegistration`.
            tracing::error!("[lobbydb], cancel guild registration fail; invalid parameter");
            log.done(&Err(0));
            return true;
        }
        gamed_db(cx, LobbyDbCall::CancelGuildRegistration { guildid }, log);
        true
    }

    /// PDB: `HandleLobbyGame_FinishRenameGuildNotify` (LobbyDaemon 0x8e010). The result is always true.
    ///
    /// ❓ The inlined check of the lift tests `renameKey`. `LobbyDB::FinishRenameGuild` (0xa6c60) tests `guildId`
    /// with the same log text. The port keeps both tests. Only IDA can settle the register of the inlined test.
    pub(crate) fn handle_lobby_game_finish_rename_guild_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let guild_id = f.q();
        let rename_key = f.q();
        if !f.ok {
            tracing::error!("[gamed], rename-guild; handle finish rename guild notify fail; decompose fail");
            return true;
        }
        tracing::debug!(
            channel_id = ch.wid,
            game_tid = format_args!("0x{tid:X}"),
            guild_id = format_args!("0x{guild_id:X}"),
            guild_rename_key = format_args!("0x{rename_key:X}"),
            "[gamed], rename-guild; handle finish rename guild notify; packet decomposed"
        );
        let log = GamedDbLog::FinishRenameGuild {
            channel_id: ch.wid,
            tid,
            guild_id,
            rename_key,
        };
        if rename_key == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::FinishRenameGuild`.
            tracing::error!("[lobbydb], finish rename guild; invalid parameter");
            log.done(&Err(0));
            return true;
        }
        gamed_db(
            cx,
            LobbyDbCall::FinishRenameGuild {
                guild_id,
                renamekey: rename_key,
            },
            log,
        );
        true
    }

    /// PDB: `HandleLobbyGame_CancelRenameGuildNotify` (LobbyDaemon 0x8e220). The result is always true.
    pub(crate) fn handle_lobby_game_cancel_rename_guild_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let rename_key = f.q();
        if !f.ok {
            tracing::error!("[gamed], rename-guild; handle cancel rename guild notify fail; decompose fail");
            return true;
        }
        tracing::debug!(
            channel_id = ch.wid,
            guild_rename_key = format_args!("0x{rename_key:X}"),
            "[gamed], rename-guild; handle cancel rename guild notify packet decomposed"
        );
        let log = GamedDbLog::CancelRenameGuild {
            channel_id: ch.wid,
            rename_key,
        };
        gamed_db(cx, LobbyDbCall::CancelRenameGuild { rename_key }, log);
        true
    }

    /// PDB: `HandleLobbyGame_DeleteGuildNotify` (LobbyDaemon 0x8e390). The result is always true.
    ///
    /// LIFT: the daemon holds no `LobbyConfig::_guildNameReuseLimitDuration`. The host does not read the key, so
    /// the port uses the C++ default ([`CharacterConfig::DEFAULT`]).
    pub(crate) fn handle_lobby_game_delete_guild_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let guildid = f.q();
        if !f.ok {
            tracing::error!("[gamed], handle delete guild notify fail; decompose fail");
            return true;
        }
        let log = GamedDbLog::DeleteGuild {
            channel_id: ch.wid,
            gametid,
            guildid,
        };
        if guildid == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::DeleteGuild`.
            tracing::error!("[lobbydb], guild deletion fail; invalid parameter");
            log.done(&Err(0));
            return true;
        }
        gamed_db(
            cx,
            LobbyDbCall::DeleteGuild {
                guildid,
                reuse_limit_duration: CharacterConfig::DEFAULT.guild_name_reuse_limit_duration,
            },
            log,
        );
        true
    }
}

/// LIFT: gives the database call of a guild notify handler to the job pool. No PDB name.
fn gamed_db(cx: &mut Cx<'_, Msg, Job>, call: LobbyDbCall, log: GamedDbLog) {
    cx.job(Job::GamedDb { call, log });
}
