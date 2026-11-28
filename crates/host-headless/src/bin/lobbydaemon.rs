//! The LobbyDaemon exe. PDB: `LobbyDaemon::Main`.
//!
//! The binary loads `lobbydaemon.toml`, makes the core config and runs the core
//! `core_lobbydaemon::LobbyDaemon` on `runtime` and `net`.
//!
//! | Socket | Id | First crypt | C++ source (`LobbyDaemon::initNetwork`) |
//! | --- | --- | --- | --- |
//! | `lobby-gate-port` | `LOBBY_GATE_LISTENER` | trusted | port 4, `TrustedPacketBufferHandler` |
//! | `world-port` | `GAMED_LISTENER` | trusted | port 5, `TrustedPacketBufferHandler` |
//! | `info-gate-port` | `LOBBY_INFO_GATE_LISTENER` | trusted | port 6, `TrustedPacketBufferHandler` |
//! | `manage-port` | `MANAGE_LISTENER` | trusted | port 1, `TrustedPacketBufferHandler` |
//! | `post-office-port` | `POST_OFFICE_LINK` | trusted | port 7, `TrustedPacketBufferHandler` |
//! | `account-inventory-port` | `ACCOUNT_INVENTORY_LINK` | trusted | port 3, `TrustedPacketBufferHandler` |
//! | `np-port` | `NP_GAME_SERVICE_LINK` | raw | port 2, `RawPacketBufferHandler` |
//!
//! C++ source: `src/Server/LobbyDaemon/LobbyDaemon.cpp`.
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use bloodlib::banned_word_filter_lib::BannedWordFilterLib;
use core_lobbydaemon::banned_word::SharedBannedWordFilter;
use core_lobbydaemon::character_seam::CharacterConfig;
use core_lobbydaemon::lobby_config::ContentsRuleValues;
use core_lobbydaemon::lobby_db::LobbyDbRunner;
use core_lobbydaemon::lobby_game_data_handler::GuildNameConfig;
use core_lobbydaemon::lobby_locale::LobbyLocaleSet;
use core_lobbydaemon::{
    ACCOUNT_INVENTORY_LINK, Config, GAMED_LISTENER, LOBBY_GATE_LISTENER, LOBBY_INFO_GATE_LISTENER,
    MANAGE_LISTENER, NP_GAME_SERVICE_LINK, POST_OFFICE_LINK,
};
use host_headless::config::lobbydaemon::LobbyDaemonSection;
use host_headless::config::{bad, required, short};
use host_headless::crypt::{raw, trusted};
use host_headless::exe::LobbyDaemon;
use host_headless::no_db::NoLobbyDb;
use host_headless::{Error, StackLauncher};
use shared::ConfigError;
use shared::bns_common_config_definition::{BNS_COMMON_CONFIG_FILE, BnsCommonConfig, load_bns_common_config};
use shared::contents_rule_config_definition::{ContentsRuleConfig, LOBBY_DAEMON};

type Core = core_lobbydaemon::LobbyDaemon;

/// The values of the `[daemon]` keys that are required and have no C++ default.
///
/// LIFT: no PDB name. The C++ config load fails on the first missing row, in the order of `LobbyConfig::_Def`.
struct RequiredKeys {
    enable_friend_message_notification: bool,
    enable_second_password: bool,
    wait_character_deletion: bool,
    enable_numeric_for_character_name: bool,
    force_sentence_case_for_character_name: bool,
    enable_numeric_for_guild_name: bool,
    force_sentence_case_for_guild_name: bool,
    use_account_inventory: bool,
    apply_charge: bool,
}

impl RequiredKeys {
    /// PDB: the `CFG_REQUIRED` rows with no default of `LobbyConfig::_Def` (`LobbyConfigDef.cpp`), in table
    /// order.
    ///
    /// LIFT: the other required rows with no default (for example `root-path` and `use-info-gate`) keep the host
    /// default.
    fn read(d: &LobbyDaemonSection) -> Result<Self, Error> {
        Ok(Self {
            enable_friend_message_notification: required(
                "enable-friend-message-notification",
                d.enable_friend_message_notification,
            )?,
            enable_second_password: required("enable-second-password", d.enable_second_password)?,
            wait_character_deletion: required("wait-character-deletion", d.wait_character_deletion)?,
            enable_numeric_for_character_name: required(
                "enable-numeric-for-character-name",
                d.enable_numeric_for_character_name,
            )?,
            force_sentence_case_for_character_name: required(
                "force-sentence-case-for-character-name",
                d.force_sentence_case_for_character_name,
            )?,
            enable_numeric_for_guild_name: required(
                "enable-numeric-for-guild-name",
                d.enable_numeric_for_guild_name,
            )?,
            force_sentence_case_for_guild_name: required(
                "force-sentence-case-for-guild-name",
                d.force_sentence_case_for_guild_name,
            )?,
            use_account_inventory: required("use-account-inventory", d.use_account_inventory)?,
            apply_charge: required("apply-charge", d.apply_charge)?,
        })
    }
}

/// The keys of the character jobs (`Config::character`).
fn character_config(d: &LobbyDaemonSection, r: &RequiredKeys) -> CharacterConfig {
    let mut c = CharacterConfig::DEFAULT;
    c.enable_content_ban = d.enable_content_ban;
    c.content_ban_id_for_jumping_character = d.content_ban_id_for_jumping_character;
    c.allowed_character_name_len_min = d.allowed_character_name_len_min;
    c.allowed_character_name_len_max = d.allowed_character_name_len_max;
    c.allowed_character_name_space_amount = d.allowed_character_name_space_amount;
    c.enable_numeric_for_character_name = r.enable_numeric_for_character_name;
    c.force_sentence_case_for_character_name = r.force_sentence_case_for_character_name;
    c.enable_multilingual_character_name = d.enable_multilingual_character_name;
    // PDB: a `CFG_STR` key: the core reads the UTF-16 units of the text.
    c.forbidden_characters_for_character_name =
        d.forbidden_characters_for_character_name.encode_utf16().collect();
    c.enable_jumping_character_creation = d.enable_jumping_character_creation;
    c.use_jumping_character_creation_quota = d.use_jumping_character_creation_quota;
    c.use_jumping_character_creation_quota_in_world = d.use_jumping_character_creation_quota_in_world;
    c.tencent_uic_enable = d.tencent_uic_enable;
    c.enable_second_password = r.enable_second_password;
    c.second_password_type = d.second_password_type;
    c.use_account_inventory = r.use_account_inventory;
    c.check_character_goods_for_character_deletion = d.check_character_goods_for_character_deletion;
    c.wait_character_deletion = r.wait_character_deletion;
    c.short_term_wait_character_deletion_time = d.short_term_wait_character_deletion_time;
    c.long_term_wait_character_deletion_time = d.long_term_wait_character_deletion_time;
    c.long_term_wait_character_deletion_criteria_level = d.long_term_wait_character_deletion_criteria_level;
    c.item_data_ids_for_extend_jumping_character_creation_quota = Cow::Owned(
        d.item_data_ids_for_extend_jumping_character_creation_quota
            .clone(),
    );
    c
}

/// The guild name keys (`Config::guild_name`).
fn guild_name_config(d: &LobbyDaemonSection, r: &RequiredKeys) -> GuildNameConfig {
    let mut g = GuildNameConfig::DEFAULT;
    g.allowed_guild_name_len_min = d.allowed_guild_name_len_min;
    g.allowed_guild_name_len_max = d.allowed_guild_name_len_max;
    g.allowed_guild_name_space_amount = d.allowed_guild_name_space_amount;
    g.enable_numeric_for_guild_name = r.enable_numeric_for_guild_name;
    g.force_sentence_case_for_guild_name = r.force_sentence_case_for_guild_name;
    g.enable_multilingual_guild_name = d.enable_multilingual_guild_name;
    g.forbidden_characters_for_guild_name = d.forbidden_characters_for_guild_name.encode_utf16().collect();
    g.guild_name_reuse_limit_duration = d.guild_name_reuse_limit_duration;
    g
}

/// Loads `bns.common.config.xml` from the `config-path` directory.
///
/// PDB: `BnsCommonConfig::LoadBnsCommonConfig` (LobbyDaemon 0x13e0), step 1 of `LobbyDaemon::initialize`
/// (0x9b300). The file is `PathCombineW(Daemon::confDir, CONFIG_FILENAME)`. A fail stops the start.
///
/// PARITY: `Daemon::confDir` is the exe directory or `--conf` (`BloodDaemonMain` 0xa690). The host uses
/// `config-path`, as for the contents rule file. An empty `config-path` gives the current directory.
///
/// | C++ step | Log of the step |
/// | --- | --- |
/// | `BnsCommonConfigLoad::Load` gives null | "config file load failed" |
/// | `CheckMinMaxBoundary` fails | "boundary check failed" |
///
/// `UpdateAllVariable` cannot fail in Rust (`load_bns_common_config` keeps the full text).
///
/// PARITY: the C++ waits 3 s (`Sleep(3000)`) before it returns false. The host does not wait.
fn load_bns_common(
    config_path: &Path,
    read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
) -> Result<BnsCommonConfig, Error> {
    let path = config_path.join(BNS_COMMON_CONFIG_FILE);
    let failed = |e: &dyn std::fmt::Display| {
        tracing::error!("[lobbydaemon], initialize, failed to initialize bns common config");
        Error::Launch(format!("failed to initialize bns common config: {e}").into())
    };
    let load_failed = |e: &dyn std::fmt::Display| {
        // PDB: `DaemonConfig::Load` (0xc600) logs the file and the error, then the load step logs.
        tracing::error!(
            "[config], cannot load config, file: {}, error: {e}",
            path.display()
        );
        tracing::error!("[BnsCommonConfig::LoadBnsCommonConfig], config file load failed");
        failed(e)
    };
    let text = read(&path)
        .and_then(|b| String::from_utf8(b).map_err(io::Error::other))
        .map_err(|e| load_failed(&e))?;
    load_bns_common_config(&text).map_err(|e| match e {
        ConfigError::OutOfRange { .. } | ConfigError::Guid { .. } => {
            tracing::error!("[BnsCommonConfig::LoadBnsCommonConfig], boundary check failed");
            failed(&e)
        }
        ConfigError::Empty | ConfigError::BloodLib(_) => load_failed(&e),
    })
}

/// Loads `ContentsRule.lobbyd.config.xml` from the `config-path` directory.
///
/// PDB: `ContentsRuleConfig::LoadContentsRuleConfig` (LobbyDaemon 0x297d0), called from
/// `LobbyDaemon::initialize` (0x9b300) after `BnsCommonConfig::LoadBnsCommonConfig`. The file is
/// `PathCombineW(Daemon::confDir, CONTENTS_RULE_CONFIG_FILENAME)`. A fail stops the start.
///
/// PARITY: the host uses `config-path`, not `Daemon::confDir` (see [`load_bns_common`]).
///
/// PARITY: the C++ waits 3 s (`Sleep(3000)`) before it returns false. The host does not wait.
fn load_contents_rule_config(
    config_path: &Path,
    read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
) -> Result<ContentsRuleConfig, Error> {
    let failed = || {
        tracing::error!("[lobbydaemon], initialize, failed to initialize contents rule config");
        Error::Launch("failed to initialize contents rule config".into())
    };
    let path = config_path.join(LOBBY_DAEMON.file_name);
    let text = read(&path)
        .and_then(|b| String::from_utf8(b).map_err(io::Error::other))
        .map_err(|e| {
            // PDB: `DaemonConfig::Load` (0xc600) logs the read fail, then `LoadContentsRuleConfig` logs its step.
            tracing::error!(
                "[config], cannot load config, file: {}, error: {e}",
                path.display()
            );
            tracing::error!("[ContentsRuleConfig::LoadContentsRuleConfig], config file load failed");
            failed()
        })?;
    ContentsRuleConfig::load_contents_rule_config(LOBBY_DAEMON, &text).map_err(|e| {
        tracing::error!(
            "[config], cannot load config, file: {}, error: {e}",
            path.display()
        );
        failed()
    })
}

/// The banned word file in the `data-path` directory. PDB: the literal in `LobbyDaemon::initialize` (0x9b300).
const BANNED_WORD_FILTER_FILE_NAME: &str = "BnSFilterName.txt";

/// Loads `BnSFilterName.txt` from the `data-path` directory.
///
/// PDB: the banned word step of `LobbyDaemon::initialize` (0x9b300): `BannedWordFilterLib::Initialize`, then
/// `_wmakepath_s(nullptr, _dataPath, L"BnSFilterName.txt")` and `BannedWordFilterLib::LoadNameFilterFile`. A load
/// fail stops the start.
///
/// LIFT: `BannedWordFilterLib::Initialize` cannot fail in Rust, so the "[lobby], init banned-word-filter fail" and
/// "[lobby], failed to make banned word filter file path" branches do not occur. `Path::join` has no 260-character
/// limit.
/// PARITY: the C++ loads the filter after the database and world setup of `LobbyDaemon::initialize`. The host
/// loads it when it makes the config, before each socket opens.
fn load_banned_word_filter(
    data_path: &Path,
    read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
) -> Result<SharedBannedWordFilter, Error> {
    let mut filter = BannedWordFilterLib::initialize();
    tracing::info!("[lobby], init banned-word-filter ok");
    let path = data_path.join(BANNED_WORD_FILTER_FILE_NAME);
    // PDB: `LoadNameFilterFile` fails when it cannot read the file.
    if !filter.load_name_filter_buffer(read(&path).ok().as_deref()) {
        tracing::error!(
            "[lobby], load banned-word-filter resource fail, path:{}",
            path.display()
        );
        return Err(Error::Launch(
            format!("load banned-word-filter resource fail, path:{}", path.display()).into(),
        ));
    }
    tracing::info!(
        "[lobby], load banned-word-filter resource ok, path:{}",
        path.display()
    );
    Ok(SharedBannedWordFilter::new(filter))
}

/// Makes the core config from the `[daemon]` section, the contents rule file and the banned word file.
///
/// The function starts from `Config::default()` and sets each key that the core reads. `read` reads a file
/// (`std::fs::read` in production).
#[expect(
    clippy::field_reassign_with_default,
    reason = "a struct literal needs each field: a new core field must not need a host change"
)]
fn make_config(
    file: &LobbyDaemonSection,
    mut read: impl FnMut(&Path) -> io::Result<Vec<u8>>,
) -> Result<Config, Error> {
    // PDB: `DaemonConfig::Load` of `LobbyConfig::_Def`. A missing required key fails the load.
    let r = RequiredKeys::read(file)?;
    // PDB: step 1 of `LobbyDaemon::initialize` (0x9b300).
    let bns_common_config = load_bns_common(&file.config_path, &mut read)?;
    let contents_rule = load_contents_rule_config(&file.config_path, &mut read)?;
    // PDB: `BnsCommonConfig::Dump` (0x1880), then `ContentsRuleConfig::Dump` (0x29c30) with
    // `ConfigReloadCount` 0.
    // PARITY: the C++ dumps the two after `LobbyConfig::Dump`. The host has no `LobbyConfig::Dump`, so the two
    // dumps come first.
    bns_common_config.dump();
    contents_rule.dump(0);
    let contents_rule = ContentsRuleValues::from_contents_rule_config(&contents_rule);
    // PDB: `LobbyConfig::Check` (LobbyDaemon 0x98980). The C++ calls it after the load. It reads
    // `ContentsRuleConfig::GetUseBotPriorityQueue`.
    // LIFT: no core part reads the initial user name prefix list yet.
    let mut d = file.clone();
    let lists = d
        .check(contents_rule.use_bot_priority_queue)
        .map_err(|reason| Error::Launch(reason.into()))?;
    let d = &d;
    // PDB: the locale set step of `LobbyDaemon::initialize` (0x9b300), after the database step. A fail stops
    // the start.
    let localeset =
        LobbyLocaleSet::initialize(&d.support_languages).map_err(|e| Error::Launch(e.to_string().into()))?;
    let banned_word_filter = load_banned_word_filter(&d.data_path, &mut read)?;
    // LIFT: one warning for each host seam.
    tracing::warn!("[lobbyd], no database in this host: each db call gives the fail result");
    // LIFT: host seam. PDB: `LobbyDaemon::SetTimeZoneBias` reads `GetTimeZoneInformation`.
    // `std` has no time zone call, thus the bias is 0 (UTC).
    tracing::warn!("[lobbyd], SetTimeZoneBias, the host has no time zone source: bias(minutes):0");
    let mut c = Config::default();
    c.enable_auction_escrow_service = d.enable_auction_escrow_service;
    c.enable_game_time_schedule = d.enable_game_time_schedule;
    c.use_info_gate = d.use_info_gate;
    c.reserved_min_info_gate_wid_range = short(
        "reserved-info-gate-wid-range-min",
        d.reserved_min_info_gate_wid_range,
    )?;
    c.reserved_max_info_gate_wid_range = short(
        "reserved-info-gate-wid-range-max",
        d.reserved_max_info_gate_wid_range,
    )?;
    // LIFT: the host does not load the daemon info file yet. The table is empty (`Config::default`), so each
    // info gate hello fails with `LOBBYINFOGATE_HELLOFAIL_NO_SUCH_INFO_GATE`.
    c.reserved_min_lobby_gate_wid_range = short(
        "reserved-lobby-gate-wid-range-min",
        d.reserved_min_lobby_gate_wid_range,
    )?;
    c.reserved_max_lobby_gate_wid_range = short(
        "reserved-lobby-gate-wid-range-max",
        d.reserved_max_lobby_gate_wid_range,
    )?;
    c.reserved_min_game_world_wid_range = short(
        "reserved-game-world-wid-range-min",
        d.reserved_min_game_world_wid_range,
    )?;
    c.reserved_max_game_world_wid_range = short(
        "reserved-game-world-wid-range-max",
        d.reserved_max_game_world_wid_range,
    )?;
    c.time_zone_bias = 0;
    c.use_grade = d.use_grade;
    c.use_grade_level = d.use_grade_level;
    c.enable_reload_grade_while_return_to_lobby = d.enable_reload_grade_while_return_to_lobby;
    c.grade_level_group_id = d.grade_level_group_id;
    c.game_grade_key_for_get_level = d.game_grade_key_for_get_level;
    c.lobby_token_life_time = u64::try_from(d.lobby_token_life_time)
        .map_err(|_| bad("lobby-token-life-time", d.lobby_token_life_time))?;
    // LIFT: the host has no STS codec yet (StsMsgSrv64.dll). The NP channel stays off (`np: None`).
    c.lobby_job_transaction_life_time = d.lobby_job_transaction_life_time;
    c.world_id = short("lobby-world-id", d.world_id)?;
    c.timer_interval =
        u64::try_from(d.timer_interval).map_err(|_| bad("timer-interval", d.timer_interval))?;
    // LIFT: the host has no lobby database (`NoLobbyDb`). The world registry stays empty (`game_worlds: None`).
    c.world_info_list_update_period = d.world_info_list_update_period;
    c.game_mileage_effective_duration_in_days = d.game_mileage_effective_duration_in_days;
    c.character = character_config(d, &r);
    c.guild_name = guild_name_config(d, &r);
    c.apply_charge = r.apply_charge;
    c.permit_enter_world_in_change_character_appearance = d.permit_enter_world_in_change_character_appearance;
    c.enable_friend_message_notification = r.enable_friend_message_notification;
    c.friend_message_recipient_app_ids = lists.friend_message_recipient_app_id_list;
    c.contents_rule = contents_rule;
    c.banned_word_filter = Some(banned_word_filter);
    c.bns_common_config = Some(bns_common_config);
    c.localeset = localeset;
    Ok(c)
}

fn main() -> ExitCode {
    let launcher = StackLauncher::<Core, _>::new(|_| LobbyDbRunner { store: NoLobbyDb })
        .listener_crypt(LOBBY_GATE_LISTENER, trusted())
        .listener_crypt(GAMED_LISTENER, trusted())
        .listener_crypt(LOBBY_INFO_GATE_LISTENER, trusted())
        .listener_crypt(MANAGE_LISTENER, trusted())
        .link_crypt(POST_OFFICE_LINK, trusted())
        .link_crypt(ACCOUNT_INVENTORY_LINK, trusted())
        // PDB: port 2 has a `RawPacketBufferHandler` (`LobbyDaemon::initNetwork`). The core does
        // not connect this link and closes each session on it.
        .link_crypt(NP_GAME_SERVICE_LINK, raw());
    host_headless::run::<LobbyDaemon, _>(
        |file| make_config(&file.daemon, |path| std::fs::read(path)),
        |_, _| Ok(launcher),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use core_lobbydaemon::lobby_locale::LanguageType;

    use super::*;

    /// A section that passes `LobbyConfig::Check`, with each required key set to false.
    fn section() -> LobbyDaemonSection {
        let mut d = LobbyDaemonSection {
            reserved_min_lobby_gate_wid_range: 4000,
            reserved_max_lobby_gate_wid_range: 4100,
            reserved_min_game_world_wid_range: 1000,
            reserved_max_game_world_wid_range: 1100,
            reserved_min_info_gate_wid_range: 5000,
            reserved_max_info_gate_wid_range: 5100,
            ..LobbyDaemonSection::default()
        };
        d.set_required_keys(false);
        d
    }

    /// A `ContentsRule.lobbyd.config.xml` text with each row. The rows that `set` does not name get the C++ default.
    fn rule_text(set: &[(&str, &str)]) -> String {
        let rows = [
            ("dummy-data", "123"),
            ("use-bot-priority-queue", "no"),
            ("min-bot-score-to-apply-bot-priority-queue", "2147483647"),
            ("use-time-based-play-schedule", "no"),
            ("enable-play-warrior", "yes"),
            ("enable-account-contents", "no"),
            ("enable-guild-join-renewal", "no"),
        ];
        let mut text = format!("<config module='{}'>", LOBBY_DAEMON.module_name);
        for (name, value) in rows {
            let value = set.iter().find(|(n, _)| *n == name).map_or(value, |(_, v)| *v);
            text.push_str(&format!("<option name='{name}' value='{value}'/>"));
        }
        text.push_str("</config>");
        text
    }

    /// A `BnSFilterName.txt` text that bans the word "bad".
    const FILTER_TEXT: &str = "0 2 0 N\n98 2 1 N\n97 3 1 N\n100 0 0 AD\n";

    /// A `bns.common.config.xml` text with two NP app ids.
    const BNS_COMMON: &str = "<config module='bns-common-config'><option name='p-type' value='live'/>\
        <option name='np-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/>\
        <option name='np-client-app-id' value='11111111-2222-3333-4444-555555555555'/></config>";

    /// Reads the files of `make_config`: `rule` is the contents rule text. The banned word file bans "bad".
    fn files(rule: String) -> impl FnMut(&Path) -> io::Result<Vec<u8>> {
        move |path: &Path| match path.file_name().and_then(|n| n.to_str()) {
            Some(BNS_COMMON_CONFIG_FILE) => Ok(BNS_COMMON.as_bytes().to_vec()),
            Some(n) if n == LOBBY_DAEMON.file_name => Ok(rule.clone().into_bytes()),
            Some(BANNED_WORD_FILTER_FILE_NAME) => Ok(FILTER_TEXT.as_bytes().to_vec()),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    /// Reads the contents rule file with the C++ defaults and the banned word file.
    fn rules(path: &Path) -> io::Result<Vec<u8>> {
        assert!(
            path == Path::new(LOBBY_DAEMON.file_name)
                || path == Path::new(BANNED_WORD_FILTER_FILE_NAME)
                || path == Path::new(BNS_COMMON_CONFIG_FILE),
            "{}",
            path.display()
        );
        files(rule_text(&[]))(path)
    }

    #[test]
    fn contents_rule_rows_reach_the_core_config() {
        let text = rule_text(&[
            ("use-time-based-play-schedule", "yes"),
            ("enable-play-warrior", "no"),
            ("enable-account-contents", "yes"),
        ]);
        let mut d = section();
        d.config_path = "conf".into();
        let mut read = files(text);
        let c = make_config(&d, |path| {
            if path.file_name() == Some(LOBBY_DAEMON.file_name.as_ref()) {
                assert_eq!(path, Path::new("conf").join(LOBBY_DAEMON.file_name));
            }
            read(path)
        })
        .unwrap_or_else(|e| unreachable!("{e}"));
        assert!(c.contents_rule.use_time_based_play_schedule);
        assert!(!c.contents_rule.enable_play_warrior);
        assert!(c.contents_rule.enable_account_contents);
        assert!(!c.contents_rule.use_bot_priority_queue);
    }

    #[test]
    fn a_bad_contents_rule_file_fails_the_start() {
        let missing = |_: &Path| Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(matches!(make_config(&section(), missing), Err(Error::Launch(_))));
        let no_row = files(format!("<config module='{}'></config>", LOBBY_DAEMON.module_name));
        assert!(matches!(make_config(&section(), no_row), Err(Error::Launch(_))));
        let out_of_range = files(rule_text(&[("dummy-data", "5000")]));
        assert!(matches!(
            make_config(&section(), out_of_range),
            Err(Error::Launch(_))
        ));
    }

    #[test]
    fn the_bot_priority_queue_row_reaches_the_config_check() {
        // `LobbyConfig::Check` refuses the bot priority queue together with the grade priority queue.
        let mut d = section();
        d.use_grade = true;
        d.use_grade_priority_queue = true;
        d.grade_priority_queue_game_grade_key = 7;
        assert!(make_config(&d, rules).is_ok());
        let bot = || files(rule_text(&[("use-bot-priority-queue", "yes")]));
        assert!(matches!(make_config(&d, bot()), Err(Error::Launch(_))));
        let c = make_config(&section(), bot()).unwrap_or_else(|e| unreachable!("{e}"));
        assert!(c.contents_rule.use_bot_priority_queue);
    }

    #[test]
    fn the_banned_word_file_reaches_the_core_config() {
        use core_lobbydaemon::banned_word::{BannedWordFilterResult, filter_banned_word};
        let mut d = section();
        d.data_path = "data".into();
        let mut read = files(rule_text(&[]));
        let c = make_config(&d, |path| {
            if path.file_name() == Some(BANNED_WORD_FILTER_FILE_NAME.as_ref()) {
                assert_eq!(path, Path::new("data").join(BANNED_WORD_FILTER_FILE_NAME));
            }
            read(path)
        })
        .unwrap_or_else(|e| unreachable!("{e}"));
        let check = |name: &str| {
            let word: Vec<u16> = name.encode_utf16().collect();
            filter_banned_word(c.banned_word_filter.as_deref(), &word)
        };
        // The filter lowercases the name before the check.
        assert_eq!(check("Bad"), BannedWordFilterResult::Forbidden);
        assert_eq!(check("Hong"), BannedWordFilterResult::Ok);
    }

    #[test]
    fn bns_common_config_reaches_the_core_config() {
        let mut d = section();
        d.config_path = "conf".into();
        let mut read = files(rule_text(&[]));
        let c = make_config(&d, |path| {
            if path.file_name() == Some(BNS_COMMON_CONFIG_FILE.as_ref()) {
                assert_eq!(path, Path::new("conf").join(BNS_COMMON_CONFIG_FILE));
            }
            read(path)
        })
        .unwrap_or_else(|e| unreachable!("{e}"));
        let want = load_bns_common_config(BNS_COMMON).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(c.bns_common_config.as_ref(), Some(&want));
        assert_eq!(want.np_app_id_str, "B0D42105-0CB6-BC9F-3CB2-BE28A0662340");
    }

    #[test]
    fn a_bad_bns_common_config_fails_the_start() {
        // One reader for each fail: no file, no `p-type` (load), a bad program id and a bad GUID (boundary).
        let with = |common: &'static str| {
            let mut read = files(rule_text(&[]));
            move |path: &Path| {
                if path.file_name() == Some(BNS_COMMON_CONFIG_FILE.as_ref()) {
                    return if common.is_empty() {
                        Err(io::Error::from(io::ErrorKind::NotFound))
                    } else {
                        Ok(common.as_bytes().to_vec())
                    };
                }
                read(path)
            }
        };
        let bad = [
            "",
            "<config module='bns-common-config'></config>",
            "<config module='bns-common-config'><option name='p-type' value='live'/>\
                <option name='np-program-id' value='20000'/></config>",
            "<config module='bns-common-config'><option name='p-type' value='live'/>\
                <option name='np-app-id' value='not-a-guid'/></config>",
        ];
        for common in bad {
            assert!(
                matches!(make_config(&section(), with(common)), Err(Error::Launch(_))),
                "{common}"
            );
        }
        // The contents rule file is not read when the first step fails.
        let mut names = Vec::new();
        let _ = make_config(&section(), |path: &Path| {
            names.push(path.to_path_buf());
            with("")(path)
        });
        assert_eq!(names, [PathBuf::from(BNS_COMMON_CONFIG_FILE)]);
    }

    #[test]
    fn a_missing_banned_word_file_fails_the_start() {
        let rule = rule_text(&[]);
        let no_filter = move |path: &Path| match path.file_name().and_then(|n| n.to_str()) {
            Some(BNS_COMMON_CONFIG_FILE) => Ok(BNS_COMMON.as_bytes().to_vec()),
            Some(n) if n == LOBBY_DAEMON.file_name => Ok(rule.clone().into_bytes()),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        };
        assert!(matches!(
            make_config(&section(), no_filter),
            Err(Error::Launch(_))
        ));
    }

    #[test]
    fn support_languages_reach_the_core_config() {
        let mut d = section();
        d.support_languages = "korean;thai".to_owned();
        let c = make_config(&d, rules).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(c.localeset.locales.len(), 2);
        assert!(c.localeset.has(LanguageType::LANGUAGE_KOREAN));
        assert!(c.localeset.has(LanguageType::LANGUAGE_THAI));
        assert!(!c.localeset.has(LanguageType::LANGUAGE_DEFAULT));
        // The C++ default "default" gives one default locale.
        let c = make_config(&section(), rules).unwrap_or_else(|e| unreachable!("{e}"));
        assert!(c.localeset.has(LanguageType::LANGUAGE_DEFAULT));
        d.support_languages = ";".to_owned();
        assert!(matches!(make_config(&d, rules), Err(Error::Launch(_))));
    }

    #[test]
    fn enable_game_time_schedule_reaches_the_core_config() {
        let mut d = section();
        let c = make_config(&d, rules).unwrap_or_else(|e| unreachable!("{e}"));
        assert!(!c.enable_game_time_schedule);
        d.enable_game_time_schedule = true;
        let c = make_config(&d, rules).unwrap_or_else(|e| unreachable!("{e}"));
        assert!(c.enable_game_time_schedule);
    }

    /// `config-path` (`LobbyConfig::_configPath`, `CFG_DIR`) is a directory for `_wmakepath_s`. The lift does not
    /// make an empty value the exe directory: `_wmakepath_s(.., nullptr, L"", file, nullptr)` gives `file`, a
    /// path in the current directory. ❓ `XmlReader_sv64.dll` parses `CFG_DIR`. It is not in the lift.
    #[test]
    fn an_empty_config_path_reads_from_the_current_directory() {
        let d = section();
        assert_eq!(d.config_path, PathBuf::new());
        let mut paths = Vec::new();
        let mut read = files(rule_text(&[]));
        let c = make_config(&d, |p: &Path| {
            paths.push(p.to_path_buf());
            read(p)
        });
        assert!(c.is_ok());
        assert_eq!(
            paths[..2],
            [
                PathBuf::from(BNS_COMMON_CONFIG_FILE),
                PathBuf::from(LOBBY_DAEMON.file_name)
            ]
        );
    }

    type Clear = fn(&mut LobbyDaemonSection);

    #[test]
    fn a_missing_required_key_fails_the_start() {
        let keys: [(&str, Clear); 9] = [
            ("enable-friend-message-notification", |d| {
                d.enable_friend_message_notification = None
            }),
            ("enable-second-password", |d| d.enable_second_password = None),
            ("wait-character-deletion", |d| d.wait_character_deletion = None),
            ("enable-numeric-for-character-name", |d| {
                d.enable_numeric_for_character_name = None
            }),
            ("force-sentence-case-for-character-name", |d| {
                d.force_sentence_case_for_character_name = None;
            }),
            ("enable-numeric-for-guild-name", |d| {
                d.enable_numeric_for_guild_name = None
            }),
            ("force-sentence-case-for-guild-name", |d| {
                d.force_sentence_case_for_guild_name = None
            }),
            ("use-account-inventory", |d| d.use_account_inventory = None),
            ("apply-charge", |d| d.apply_charge = None),
        ];
        assert!(make_config(&section(), rules).is_ok());
        for (want, clear) in keys {
            let mut d = section();
            clear(&mut d);
            let got = make_config(&d, rules);
            assert!(
                matches!(got, Err(Error::ConfigMissing { key }) if key == want),
                "{want}"
            );
        }
    }

    #[test]
    fn default_keys_give_the_cpp_defaults() {
        let c = make_config(&section(), rules).unwrap_or_else(|e| unreachable!("{e}"));
        let mut character = CharacterConfig::DEFAULT;
        character.wait_character_deletion = false;
        assert_eq!(c.character, character);
        assert_eq!(c.guild_name, GuildNameConfig::DEFAULT);
        assert!(!c.apply_charge);
        assert!(c.permit_enter_world_in_change_character_appearance);
        assert!(!c.enable_friend_message_notification);
        assert!(c.friend_message_recipient_app_ids.is_empty());
    }

    #[test]
    fn set_keys_reach_the_core_config() {
        let mut d = section();
        d.set_required_keys(true);
        d.enable_content_ban = true;
        d.content_ban_id_for_jumping_character = 9;
        d.allowed_character_name_len_min = 2;
        d.allowed_character_name_len_max = 10;
        d.allowed_character_name_space_amount = 1;
        d.enable_multilingual_character_name = false;
        d.forbidden_characters_for_character_name = "#가".to_owned();
        d.enable_jumping_character_creation = false;
        d.use_jumping_character_creation_quota = true;
        d.use_jumping_character_creation_quota_in_world = true;
        d.tencent_uic_enable = true;
        d.second_password_type = 1;
        d.check_character_goods_for_character_deletion = true;
        d.short_term_wait_character_deletion_time = 60;
        d.long_term_wait_character_deletion_time = 120;
        d.long_term_wait_character_deletion_criteria_level = 30;
        d.item_data_ids_for_extend_jumping_character_creation_quota = "5;6".to_owned();
        d.allowed_guild_name_len_min = 3;
        d.allowed_guild_name_len_max = 20;
        d.allowed_guild_name_space_amount = 0;
        d.enable_multilingual_guild_name = false;
        d.forbidden_characters_for_guild_name = "!".to_owned();
        d.guild_name_reuse_limit_duration = 100;
        d.permit_enter_world_in_change_character_appearance = false;
        d.friend_message_recipient_app_id_list_string = "B0D42105-0CB6-BC9F-3CB2-BE28A0662340".to_owned();
        let c = make_config(&d, rules).unwrap_or_else(|e| unreachable!("{e}"));
        let want = CharacterConfig {
            enable_content_ban: true,
            content_ban_id_for_jumping_character: 9,
            allowed_character_name_len_min: 2,
            allowed_character_name_len_max: 10,
            allowed_character_name_space_amount: 1,
            enable_numeric_for_character_name: true,
            force_sentence_case_for_character_name: true,
            enable_multilingual_character_name: false,
            forbidden_characters_for_character_name: "#가".encode_utf16().collect(),
            enable_jumping_character_creation: false,
            use_jumping_character_creation_quota: true,
            use_jumping_character_creation_quota_in_world: true,
            tencent_uic_enable: true,
            enable_second_password: true,
            second_password_type: 1,
            use_account_inventory: true,
            check_character_goods_for_character_deletion: true,
            wait_character_deletion: true,
            short_term_wait_character_deletion_time: 60,
            long_term_wait_character_deletion_time: 120,
            long_term_wait_character_deletion_criteria_level: 30,
            item_data_ids_for_extend_jumping_character_creation_quota: Cow::Borrowed("5;6"),
        };
        assert_eq!(c.character, want);
        let want = GuildNameConfig {
            allowed_guild_name_len_min: 3,
            allowed_guild_name_len_max: 20,
            allowed_guild_name_space_amount: 0,
            enable_numeric_for_guild_name: true,
            force_sentence_case_for_guild_name: true,
            enable_multilingual_guild_name: false,
            forbidden_characters_for_guild_name: vec![u16::from(b'!')],
            guild_name_reuse_limit_duration: 100,
        };
        assert_eq!(c.guild_name, want);
        assert!(c.apply_charge);
        assert!(!c.permit_enter_world_in_change_character_appearance);
        assert!(c.enable_friend_message_notification);
        assert_eq!(c.friend_message_recipient_app_ids.len(), 1);
    }
}
