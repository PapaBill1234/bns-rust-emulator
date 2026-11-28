//! PDB: the `HandleLobbyGame_*` handlers of `LobbyGamePacketHandler.cpp` that call `LobbyDB` and then send a reply
//! to the gamed: the try register guild request, the try rename guild request and the update character data
//! request.
//!
//! LIFT: the C++ calls the database on the handler thread and sends the reply at once. The port gives the call to
//! the job pool as [`Job::GamedDbReply`]. The pool gives the result back as [`Msg::GamedDbDone`]. Then
//! [`LobbyDaemon::gamed_db_done`] writes the log and sends the reply.
//!
//! PARITY: the reply and the "db fail" or "ok" log come after the handler returns. Another packet of the same gamed
//! can come between the request and the reply.

use bloodlib::string_util::Id128;
use contract::{Cx, Reader};

use proto::lobby_game::LobbyGameFailReason as R;

use crate::banned_word::{SharedBannedWordFilter, filter_banned_word};
use crate::cli_session::{CliSession, LobbyError};
use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::{DbOut, DbOutcome, LobbyDbCall};
use crate::lobby_game_job_handler::Fields;
use crate::lobby_game_world_handler::WorldPcidReq;
use crate::lobby_locale::{LanguageType, LobbyLocaleSet};
use crate::logout_in_game_world_job::hex;
use crate::rule_set::{CheckNameResult, RuleSet};
use crate::{Job, LobbyDaemon, Msg};

/// PDB: the `wchar_t[33]` name buffers of the guild handlers (format `s`). The limit counts the end zero.
pub const GUILD_NAME_MAX: usize = 32;

/// PDB: the `char[512]` showcase buffer of `HandleLobbyGame_UpdateCharacterDataReq` (format `b`).
pub const SHOWCASE_MAX: usize = 512;

/// PDB: `LobbyConfig`, the guild name keys (`LobbyConfigDef.cpp`, `crate::Config::guild_name`).
///
/// LIFT: the C++ has one `LobbyConfig`. The host reads each key (`bin/lobbydaemon.rs`).
/// [`GuildNameConfig::DEFAULT`] has the C++ defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildNameConfig {
    /// PDB: `LobbyConfig::_allowedGuildNameLenMin` (`allowed-min-guild-name-length`).
    pub allowed_guild_name_len_min: i32,
    /// PDB: `LobbyConfig::_allowedGuildNameLenMax` (`allowed-max-guild-name-length`).
    pub allowed_guild_name_len_max: i32,
    /// PDB: `LobbyConfig::_allowedGuildNameSpaceAmount` (`allowed-guild-name-space-amount`).
    pub allowed_guild_name_space_amount: i32,
    /// PDB: `LobbyConfig::_enableNumericForGuildName` (`enable-numeric-for-guild-name`).
    pub enable_numeric_for_guild_name: bool,
    /// PDB: `LobbyConfig::_forceSentenceCaseForGuildName` (`force-sentence-case-for-guild-name`).
    pub force_sentence_case_for_guild_name: bool,
    /// PDB: `LobbyConfig::_enableMultilingualGuildName` (`enable-multilingual-for-guild-name`).
    pub enable_multilingual_guild_name: bool,
    /// PDB: `LobbyConfig::_forbiddenCharactersForGuildName` (`forbidden-characters-for-guild-name`).
    pub forbidden_characters_for_guild_name: Vec<u16>,
    /// PDB: `LobbyConfig::_guildNameReuseLimitDuration` (`guild-name-reuse-limit-duration`). Seconds.
    pub guild_name_reuse_limit_duration: i32,
}

impl GuildNameConfig {
    /// The C++ defaults (`LobbyConfigDef.cpp`).
    pub const DEFAULT: Self = Self {
        allowed_guild_name_len_min: 1,
        allowed_guild_name_len_max: 32,
        allowed_guild_name_space_amount: 2,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        enable_numeric_for_guild_name: false,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        force_sentence_case_for_guild_name: false,
        enable_multilingual_guild_name: true,
        forbidden_characters_for_guild_name: Vec::new(),
        guild_name_reuse_limit_duration: 604_800,
    };
}

/// LIFT: the parts of the daemon that the gamed data handlers read. [`GamedSeam::from_config`] copies the config
/// keys. The parts that the daemon does not hold yet keep the [`GamedSeam::DEFAULT`] value. The tests change them.
/// No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamedSeam {
    /// The guild name keys of `LobbyConfig`.
    pub guild_name: GuildNameConfig,
    /// PDB: `LobbyDaemon::_localeset`.
    pub localeset: LobbyLocaleSet,
    /// PDB: `LobbyDaemon::_bannedWordFilter`.
    pub banned_word_filter: Option<SharedBannedWordFilter>,
    /// PDB: `LobbyConfig::_enableFriendMessageNotification` (`enable-friend-message-notification`).
    pub enable_friend_message_notification: bool,
    /// PDB: `LobbyConfig::_friendMessageRecipientAppIdList` and `_friendMessageRecipientAppIdCount`
    /// (`friend-message-recipient-app-id-list`).
    pub friend_message_recipient_app_ids: Vec<Id128>,
    /// PDB: `BnsCommonConfig::_npAppId` (`np-app-id`).
    pub np_app_id: Id128,
    /// PDB: `BnsCommonConfig::_npClientAppId` (`np-client-app-id`).
    pub np_client_app_id: Id128,
    /// PDB: `ContentsRuleConfig::GetUseTimeBasedPlaySchedule`.
    pub use_time_based_play_schedule: bool,
    /// PDB: `ContentsRuleConfig::GetEnableAccountContents`.
    pub enable_account_contents: bool,
}

impl GamedSeam {
    /// The C++ config defaults, no locale and no filter. As in [`crate::character_seam::CharacterSeam::DEFAULT`],
    /// each name check then fails.
    pub const DEFAULT: Self = Self {
        guild_name: GuildNameConfig::DEFAULT,
        localeset: LobbyLocaleSet {
            locales: Vec::new(),
            languages: [false; LanguageType::LANGUAGE_MAX],
        },
        banned_word_filter: None,
        // Required key, no default (`LobbyConfigDef.cpp`): the host refuses a file without it. Test value.
        enable_friend_message_notification: false,
        // The default of `LobbyConfigDef.cpp` is an empty text: no recipient.
        friend_message_recipient_app_ids: Vec::new(),
        // The zero id = no `BnsCommonConfig` (`Config::bns_common_config` is `None`, tests only).
        np_app_id: Id128::ZERO,
        np_client_app_id: Id128::ZERO,
        // `ContentsRuleConfigDefinition.cpp`: the C++ defaults (rva 0x129d2a and 0x12b02a).
        use_time_based_play_schedule: false,
        enable_account_contents: false,
    };

    /// The production value: [`GamedSeam::DEFAULT`] with the config keys of `config`.
    #[must_use]
    pub fn from_config(config: &crate::Config) -> Self {
        Self {
            guild_name: config.guild_name.clone(),
            banned_word_filter: config.banned_word_filter.clone(),
            enable_friend_message_notification: config.enable_friend_message_notification,
            friend_message_recipient_app_ids: config.friend_message_recipient_app_ids.clone(),
            use_time_based_play_schedule: config.contents_rule.use_time_based_play_schedule,
            enable_account_contents: config.contents_rule.enable_account_contents,
            np_app_id: config
                .bns_common_config
                .as_ref()
                .map_or(Id128::ZERO, |c| c.np_app_id),
            np_client_app_id: config
                .bns_common_config
                .as_ref()
                .map_or(Id128::ZERO, |c| c.np_client_app_id),
            ..Self::DEFAULT
        }
    }

    /// PDB: the `RuleSet::CheckName` call of the two guild handlers, with the guild name keys.
    ///
    /// LIFT: the C++ first tests the name pointer for null. The pointer is a stack array, so the test is always
    /// false. An empty forbidden list goes as null, as in `CreateCharacterJob`.
    #[must_use]
    pub fn check_guild_name(&self, name: &[u16]) -> CheckNameResult {
        let c = &self.guild_name;
        let forbidden = &c.forbidden_characters_for_guild_name;
        RuleSet::check_name(
            &self.localeset,
            name,
            c.allowed_guild_name_len_min,
            c.allowed_guild_name_len_max,
            c.allowed_guild_name_space_amount,
            c.enable_numeric_for_guild_name,
            c.force_sentence_case_for_guild_name,
            c.enable_multilingual_guild_name,
            (!forbidden.is_empty()).then_some(forbidden.as_slice()),
            |word| filter_banned_word(self.banned_word_filter.as_deref(), word).code(),
        )
    }
}

/// LIFT: the reply step after the `LobbyDB` call of a gamed handler. It goes to the job pool with the call and
/// comes back with the result. No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GamedDbReply {
    /// `HandleLobbyGame_TryRegisterGuildReq` (0x8d590), after `LobbyDB::TryGuildRegistration`.
    TryRegisterGuild(TryRegisterGuildReq),
    /// `HandleLobbyGame_TryRenameGuildReq` (0x8dc80), after `LobbyDB::TryRenameGuild`.
    TryRenameGuild(TryRenameGuildReq),
    /// `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250), after `LobbyDB::UpdateCharacterData`.
    UpdateCharacterData {
        /// The cli key of the session that `Select_index_pcid` found.
        found: u64,
        /// The request.
        req: UpdateCharacterDataReq,
    },
    /// `HandleLobbyGame_FriendMessageNotify` (0x90f70), after `LobbyDB::UpdateCharacterLevel`.
    UpdateCharacterLevel {
        /// The cli key of the session that `Select_index_pcid` found.
        found: u64,
        /// The log fields.
        req: crate::lobby_game_other_handler::UpdateLevelReq,
    },
    /// `HandleLobbyGame_UpdateAccountDataReq` (0x8c660), after one `LobbyDB` call of its `CliSession` updates.
    AccountData(Box<crate::lobby_game_account_data_handler::AccountDataRun>),
}

/// LIFT: the decoded fields of `HandleLobbyGame_TryRegisterGuildReq` (0x8d590). No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TryRegisterGuildReq {
    /// The gamed. The reply goes to it.
    pub channel: GamedChannel,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `guildtype`.
    pub guildtype: i8,
    /// PDB: `guildname`, up to the first zero.
    pub guildname: Vec<u16>,
}

impl TryRegisterGuildReq {
    /// The log of each fail branch after the decode. The fields follow the C++ order.
    fn log_error(&self, msg: &'static str) {
        tracing::error!(
            channel_id = self.channel.wid,
            game_tid = hex(self.gametid),
            guild_type = self.guildtype,
            guild_name = %String::from_utf16_lossy(&self.guildname),
            "{msg}"
        );
    }

    /// PDB: the part of `HandleLobbyGame_TryRegisterGuildReq` (0x8d590) after `LobbyDB::TryGuildRegistration`.
    fn done(&self, cx: &mut Cx<'_, Msg, Job>, outcome: DbOutcome) {
        match outcome {
            Err(dbrtn) => {
                tracing::error!(
                    dbrtn,
                    channel_id = self.channel.wid,
                    game_tid = hex(self.gametid),
                    guild_type = self.guildtype,
                    guild_name = %String::from_utf16_lossy(&self.guildname),
                    "[gamed], handle try register guild req fail; db reg. fail"
                );
                self.channel
                    .send_try_register_guild_fail(cx, self.gametid, register_db_fail_reason(dbrtn));
            }
            Ok(out) => {
                let guildid = id_of(out);
                self.channel.send_try_register_guild_ok(cx, self.gametid, guildid);
                tracing::debug!(
                    guild_id = hex(guildid),
                    channel_id = self.channel.wid,
                    game_tid = hex(self.gametid),
                    guild_type = self.guildtype,
                    guild_name = %String::from_utf16_lossy(&self.guildname),
                    "[gamed], handle try register guild req ok"
                );
            }
        }
    }
}

/// LIFT: the decoded fields of `HandleLobbyGame_TryRenameGuildReq` (0x8dc80). No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TryRenameGuildReq {
    /// The gamed. The reply goes to it.
    pub channel: GamedChannel,
    /// PDB: `tid`.
    pub tid: u64,
    /// PDB: `guildId`.
    pub guild_id: u64,
    /// PDB: `renameGuildType`.
    pub rename_guild_type: i8,
    /// PDB: `newGuildName`, up to the first zero.
    pub new_guild_name: Vec<u16>,
}

impl TryRenameGuildReq {
    /// PDB: `GamedChannel::SendTryRenameGuildFail` with the fields of the request.
    fn send_fail(&self, cx: &mut Cx<'_, Msg, Job>, reason: R) {
        self.channel
            .send_try_rename_guild_fail(cx, self.tid, self.guild_id, self.rename_guild_type, reason);
    }

    /// PDB: the part of `HandleLobbyGame_TryRenameGuildReq` (0x8dc80) after `LobbyDB::TryRenameGuild`.
    fn done(&self, cx: &mut Cx<'_, Msg, Job>, outcome: DbOutcome) {
        let name = String::from_utf16_lossy(&self.new_guild_name);
        match outcome {
            Err(dbrtn) => {
                tracing::error!(
                    dbrtn,
                    channel_id = self.channel.wid,
                    game_tid = hex(self.tid),
                    guild_id = hex(self.guild_id),
                    rename_guild_type = self.rename_guild_type,
                    new_guild_name = %name,
                    "[gamed], rename-guild; handle try rename guild req fail; db rename fail"
                );
                self.send_fail(cx, rename_db_fail_reason(dbrtn));
            }
            Ok(out) => {
                let rename_key = id_of(out);
                self.channel.send_try_rename_guild_ok(
                    cx,
                    self.tid,
                    self.guild_id,
                    self.rename_guild_type,
                    rename_key,
                );
                tracing::debug!(
                    channel_id = self.channel.wid,
                    game_tid = hex(self.tid),
                    guild_id = hex(self.guild_id),
                    rename_guild_type = self.rename_guild_type,
                    new_guild_name = %name,
                    guild_rename_key = hex(rename_key),
                    "[gamed], rename-guild; handle try rename guild req ok"
                );
            }
        }
    }
}

/// LIFT: the decoded fields of `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250). They go to the shard of the
/// pc-id. No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateCharacterDataReq {
    /// The gamed. The reply goes to it.
    pub channel: GamedChannel,
    /// PDB: `gametid`.
    pub gametid: u64,
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `clikey`.
    pub clikey: u64,
    /// PDB: `level`.
    pub level: i16,
    /// PDB: `showcase` and `showcaseSize`.
    pub showcase: Vec<u8>,
}

impl UpdateCharacterDataReq {
    /// The log of the fail branches that have only the request fields.
    pub(crate) fn log_error(&self, msg: &'static str) {
        tracing::error!(
            channel_id = self.channel.wid,
            game_tid = hex(self.gametid),
            pcid = hex(self.pcid),
            cli_key = hex(self.clikey),
            level = self.level,
            showcase_size = self.showcase.len(),
            "{msg}"
        );
    }

    /// PDB: the "update fail" branch of `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250).
    ///
    /// ❓ The port has no `LobbyErrorDesc` table. The log gives the number; 28 or more is "LOBERR_UNDEFINED".
    fn update_fail(&self, cx: &mut Cx<'_, Msg, Job>, error: LobbyError) {
        tracing::error!(
            error = error.0,
            channel_id = self.channel.wid,
            game_tid = hex(self.gametid),
            pcid = hex(self.pcid),
            cli_key = hex(self.clikey),
            level = self.level,
            showcase_size = self.showcase.len(),
            "[gamed], handle update character-data fail; update fail"
        );
        let reason = if error == LobbyError::LOBERR_NO_SUCH_CHARACTER {
            R::LOBBYGAME_UPDATECHARACTERDATAFAILREASON_NO_SUCH_CHARACTER
        } else {
            R::LOBBYGAME_SYSTEM_ERROR
        };
        self.channel
            .send_update_character_data_fail(cx, self.gametid, reason);
    }

    /// PDB: the "no such cli-session" branch of `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250).
    pub(crate) fn no_session(&self, cx: &mut Cx<'_, Msg, Job>) {
        self.log_error("[gamed], handle update character-data fail; no such cli-session");
        self.channel
            .send_update_character_data_fail(cx, self.gametid, R::LOBBYGAME_NO_SUCH_SESSION);
    }

    /// PDB: the part of `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250) after `Select_index_pcid`, up to
    /// `LobbyDB::UpdateCharacterData` in `CliSession::UpdateCharacterData`. `found` is the key of `cs`.
    pub(crate) fn run(self, cx: &mut Cx<'_, Msg, Job>, cs: &CliSession, found: u64) {
        if cs.clikey != self.clikey {
            tracing::error!(
                found_cli_key = hex(cs.clikey),
                channel_id = self.channel.wid,
                game_tid = hex(self.gametid),
                pcid = hex(self.pcid),
                cli_key = hex(self.clikey),
                level = self.level,
                showcase_size = self.showcase.len(),
                "[gamed], handle update character-data fail; cli-key mismatch"
            );
            self.channel
                .send_update_character_data_fail(cx, self.gametid, R::LOBBYGAME_NO_SUCH_SESSION);
            return;
        }
        match cs.update_character_data(self.pcid, self.level, &self.showcase) {
            Err(error) => self.update_fail(cx, error),
            Ok(call) => cx.job(Job::GamedDbReply {
                call,
                reply: Box::new(GamedDbReply::UpdateCharacterData { found, req: self }),
            }),
        }
    }
}

/// LIFT: the id that a `TryGuildRegistration` or `TryRenameGuild` call gives. Other values give 0, the C++ start
/// value. No PDB name.
const fn id_of(out: DbOut) -> u64 {
    match out {
        DbOut::Id(id) => id,
        DbOut::None | DbOut::Until(_) => 0,
    }
}

/// LIFT: a decoded name up to the first zero, as the C++ reads the `wchar_t` buffer. No PDB name.
fn wide_cstr(mut name: Vec<u16>) -> Vec<u16> {
    if let Some(end) = name.iter().position(|&c| c == 0) {
        name.truncate(end);
    }
    name
}

/// PDB: the fail code of the "check name fail" branch of `HandleLobbyGame_TryRegisterGuildReq` (0x8d590).
#[must_use]
pub fn register_check_name_fail_reason(result: CheckNameResult) -> R {
    match result.0 {
        3 => R::LOBBYGAME_INVALID_PARAMETER,
        4..=11 => R::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NOT_ALLOWED_NAME,
        12 => R::LOBBYGAME_TRYREGISTERGUILDFAILREASON_FORBIDDEN_NAME,
        _ => R::LOBBYGAME_SYSTEM_ERROR,
    }
}

/// PDB: the fail code of the "db reg. fail" branch of `HandleLobbyGame_TryRegisterGuildReq` (0x8d590).
#[must_use]
pub fn register_db_fail_reason(dbrtn: i32) -> R {
    match dbrtn {
        1 => R::LOBBYGAME_DB_ERROR,
        2..=3 => R::LOBBYGAME_TRYREGISTERGUILDFAILREASON_NAME_IN_USE,
        _ => R::LOBBYGAME_SYSTEM_ERROR,
    }
}

/// PDB: the fail code of the "check name fail" branch of `HandleLobbyGame_TryRenameGuildReq` (0x8dc80).
#[must_use]
pub fn rename_check_name_fail_reason(result: CheckNameResult) -> R {
    match result.0 {
        3 => R::LOBBYGAME_INVALID_PARAMETER,
        4..=11 => R::LOBBYGAME_TRYRENAMEGUILDFAILREASON_NOT_ALLOWED_GUILD_NAME,
        12 => R::LOBBYGAME_TRYRENAMEGUILDFAILREASON_FORBIDDEN_GUILD_NAME,
        _ => R::LOBBYGAME_SYSTEM_ERROR,
    }
}

/// PDB: the fail code of the "db rename fail" branch of `HandleLobbyGame_TryRenameGuildReq` (0x8dc80).
#[must_use]
pub fn rename_db_fail_reason(dbrtn: i32) -> R {
    match dbrtn {
        1 => R::LOBBYGAME_DB_ERROR,
        2..=3 => R::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_USED_GUILD_NAME,
        4 => R::LOBBYGAME_TRYRENAMEGUILDFAILREASON_ALREADY_IN_TRY_STATE,
        _ => R::LOBBYGAME_SYSTEM_ERROR,
    }
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_TryRegisterGuildReq` (LobbyDaemon 0x8d590). The result is always true.
    ///
    /// ❓ `LobbyDB::TryGuildRegistration` has an unnamed `int` parameter. The lift gives 0. LTCG removed it in the
    /// original, so only IDA can give the value.
    pub(crate) fn handle_lobby_game_try_register_guild_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let guildtype = f.get(Reader::i8);
        let guildname = f.get(|r| {
            r.wstr_max(GUILD_NAME_MAX)
                .map(|s| s.units().collect::<Vec<u16>>())
        });
        if !f.ok {
            tracing::error!("[gamed], handle try register guild req fail; decompose fail");
            return true;
        }
        let req = TryRegisterGuildReq {
            channel: ch,
            gametid,
            guildtype,
            guildname: wide_cstr(guildname),
        };
        // LIFT: 0x8d590 inlines `GameWorldRegistry::Get`. The call writes the same "wid out of range" log.
        let Some(world) = self.game_world_registry.get(ch.wid) else {
            req.log_error("[gamed], handle try register guild req fail; not registered world");
            ch.send_try_register_guild_fail(cx, gametid, R::LOBBYGAME_SYSTEM_ERROR);
            return true;
        };
        let (world_wid, cluster_id) = (world.get_wid(), world.get_db().cluster_id);
        let result = self.gamed_seam.check_guild_name(&req.guildname);
        if result != CheckNameResult::CHECKNAME_OK {
            tracing::error!(
                error = result.0,
                channel_id = ch.wid,
                game_tid = hex(gametid),
                guild_type = guildtype,
                guild_name = %String::from_utf16_lossy(&req.guildname),
                "[gamed], handle try register guild req fail; check name fail"
            );
            ch.send_try_register_guild_fail(cx, gametid, register_check_name_fail_reason(result));
            return true;
        }
        if cluster_id == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::TryGuildRegistration`.
            tracing::error!("[lobbydb], try guild registration fail; invalid parameter");
            req.done(cx, Err(0));
            return true;
        }
        let call = LobbyDbCall::TryGuildRegistration {
            cluster_id,
            wid: world_wid,
            guild_type: guildtype,
            guildname: req.guildname.clone(),
        };
        cx.job(Job::GamedDbReply {
            call,
            reply: Box::new(GamedDbReply::TryRegisterGuild(req)),
        });
        true
    }

    /// PDB: `HandleLobbyGame_TryRenameGuildReq` (LobbyDaemon 0x8dc80). The result is always true.
    ///
    /// ❓ `LobbyDB::TryRenameGuild` has an unnamed `int` parameter. The lift gives 0. Only IDA can give the value.
    ///
    pub(crate) fn handle_lobby_game_try_rename_guild_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let tid = f.q();
        let guild_id = f.q();
        let rename_guild_type = f.get(Reader::i8);
        let name = f.get(|r| {
            r.wstr_max(GUILD_NAME_MAX)
                .map(|s| s.units().collect::<Vec<u16>>())
        });
        if !f.ok {
            tracing::error!("[gamed], rename-guild; handle try rename guild req fail; decompose fail");
            return true;
        }
        let req = TryRenameGuildReq {
            channel: ch,
            tid,
            guild_id,
            rename_guild_type,
            new_guild_name: wide_cstr(name),
        };
        let result = self.gamed_seam.check_guild_name(&req.new_guild_name);
        if result != CheckNameResult::CHECKNAME_OK {
            tracing::error!(
                error = result.0,
                channel_id = ch.wid,
                game_tid = hex(tid),
                guild_id = hex(guild_id),
                rename_guild_type,
                new_guild_name = %String::from_utf16_lossy(&req.new_guild_name),
                "[gamed], rename-guild; handle try rename guild req fail; check name fail"
            );
            req.send_fail(cx, rename_check_name_fail_reason(result));
            return true;
        }
        if guild_id == 0 {
            // LIFT: the inlined parameter check of `LobbyDB::TryRenameGuild`.
            tracing::error!("[lobbydb], rename-guild; try rename guild; invalid parameter");
            req.done(cx, Err(0));
            return true;
        }
        let call = LobbyDbCall::TryRenameGuild {
            guildid: guild_id,
            rename_guild_type: i32::from(rename_guild_type),
            new_guildname: req.new_guild_name.clone(),
            reuse_limit_duration: self.config.guild_name.guild_name_reuse_limit_duration,
        };
        cx.job(Job::GamedDbReply {
            call,
            reply: Box::new(GamedDbReply::TryRenameGuild(req)),
        });
        true
    }

    /// PDB: `HandleLobbyGame_UpdateCharacterDataReq` (LobbyDaemon 0x8c250). The result is always true.
    ///
    /// LIFT: the decode runs on the shard of the gamed session. The step after `Select_index_pcid` runs on the
    /// shard of the pc-id ([`UpdateCharacterDataReq::run`]).
    pub(crate) fn handle_lobby_game_update_character_data_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let gametid = f.q();
        let pcid = f.q();
        let clikey = f.q();
        let level = f.h();
        let showcase = f.get(|r| r.blob_max(SHOWCASE_MAX).map(<[u8]>::to_vec));
        if !f.ok {
            // The showcase is the last field, so a decompose fail keeps the start size 512.
            tracing::error!(
                channel_id = ch.wid,
                game_tid = hex(gametid),
                pcid = hex(pcid),
                cli_key = hex(clikey),
                level,
                showcase_size = SHOWCASE_MAX,
                "[gamed], handle update character-data fail; decompose fail"
            );
            return true;
        }
        let req = UpdateCharacterDataReq {
            channel: ch,
            gametid,
            pcid,
            clikey,
            level,
            showcase,
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, WorldPcidReq::UpdateCharacterData(req).into());
        true
    }

    /// LIFT: the step of a gamed handler after its `LobbyDB` call. See the module doc. No PDB name.
    pub(crate) fn gamed_db_done(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        reply: GamedDbReply,
        outcome: DbOutcome,
    ) {
        match reply {
            GamedDbReply::TryRegisterGuild(req) => req.done(cx, outcome),
            GamedDbReply::TryRenameGuild(req) => req.done(cx, outcome),
            GamedDbReply::UpdateCharacterData { found, req } => {
                self.update_character_data_done(cx, found, &req, outcome);
            }
            GamedDbReply::UpdateCharacterLevel { found, req } => {
                self.update_character_level_done(found, &req, outcome);
            }
            GamedDbReply::AccountData(run) => self.account_data_done(cx, *run, outcome),
        }
    }

    /// PDB: the part of `HandleLobbyGame_UpdateCharacterDataReq` (0x8c250) after `LobbyDB::UpdateCharacterData`.
    fn update_character_data_done(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        found: u64,
        req: &UpdateCharacterDataReq,
        outcome: DbOutcome,
    ) {
        let Some(cs) = self.clisessions.sessions.get_mut(&found) else {
            // LIFT: the C++ holds a reference to the session during the call, so the session cannot go. In the
            // port the session can close before the result comes. The port gives the "no such cli-session" branch.
            req.no_session(cx);
            return;
        };
        match cs.update_character_data_done(req.pcid, req.level, &req.showcase, outcome) {
            Err(error) => req.update_fail(cx, error),
            Ok(()) => {
                req.channel.send_update_character_data_ok(cx, req.gametid);
                tracing::debug!(
                    channel_id = req.channel.wid,
                    game_tid = hex(req.gametid),
                    pcid = hex(req.pcid),
                    cli_key = hex(req.clikey),
                    level = req.level,
                    showcase_size = req.showcase.len(),
                    "[gamed], handle update character-data ok"
                );
            }
        }
    }
}
