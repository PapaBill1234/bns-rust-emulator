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
use std::process::ExitCode;

use core_lobbydaemon::character_seam::CharacterConfig;
use core_lobbydaemon::lobby_db::LobbyDbRunner;
use core_lobbydaemon::lobby_game_data_handler::GuildNameConfig;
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

/// Makes the core config from the `[daemon]` section.
///
/// The function starts from `Config::default()` and sets each key that the core reads.
#[expect(
    clippy::field_reassign_with_default,
    reason = "a struct literal needs each field: a new core field must not need a host change"
)]
fn make_config(file: &LobbyDaemonSection) -> Result<Config, Error> {
    // PDB: `DaemonConfig::Load` of `LobbyConfig::_Def`. A missing required key fails the load.
    let r = RequiredKeys::read(file)?;
    // PDB: `LobbyConfig::Check` (LobbyDaemon 0x98980). The C++ calls it after the load.
    // ❓ The host does not load `ContentsRuleConfig`. `_useBotPriorityQueue` keeps its C++ default (false).
    // LIFT: no core part reads the initial user name prefix list yet.
    let mut d = file.clone();
    let lists = d.check(false).map_err(|reason| Error::Launch(reason.into()))?;
    let d = &d;
    // LIFT: one warning for each host seam.
    tracing::warn!("[lobbyd], no database in this host: each db call gives the fail result");
    // LIFT: host seam. PDB: `LobbyDaemon::SetTimeZoneBias` reads `GetTimeZoneInformation`.
    // `std` has no time zone call, thus the bias is 0 (UTC).
    tracing::warn!("[lobbyd], SetTimeZoneBias, the host has no time zone source: bias(minutes):0");
    let mut c = Config::default();
    c.enable_auction_escrow_service = d.enable_auction_escrow_service;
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
    host_headless::run::<LobbyDaemon, _>(|file| make_config(&file.daemon), |_, _| Ok(launcher))
}

#[cfg(test)]
mod tests {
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
        assert!(make_config(&section()).is_ok());
        for (want, clear) in keys {
            let mut d = section();
            clear(&mut d);
            let got = make_config(&d);
            assert!(
                matches!(got, Err(Error::ConfigMissing { key }) if key == want),
                "{want}"
            );
        }
    }

    #[test]
    fn default_keys_give_the_cpp_defaults() {
        let c = make_config(&section()).unwrap_or_else(|e| unreachable!("{e}"));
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
        let c = make_config(&d).unwrap_or_else(|e| unreachable!("{e}"));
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
