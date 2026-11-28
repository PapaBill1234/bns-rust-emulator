//! PDB: `LobbyConfig` (`LobbyConfigDef.cpp`): the default value of the core config.
//!
//! The host makes the core config from `Config::default()` and sets each key that it reads. A new field thus
//! needs no change in the host.

use shared::contents_rule_config_definition::ContentsRuleConfig;

use crate::character_seam::CharacterConfig;
use crate::lobby_game_data_handler::GuildNameConfig;
use crate::{
    ACCOUNT_INVENTORY_LINK, Config, GAMED_LISTENER, LOBBY_GATE_LISTENER, LOBBY_INFO_GATE_LISTENER,
    MANAGE_LISTENER, NP_GAME_SERVICE_LINK, POST_OFFICE_LINK,
};

impl Default for Config {
    /// The PDB port ids and the C++ defaults of `LobbyConfigDef.cpp`. A required key with no C++ default gets
    /// false or 0. The parts that the host fills (NP, game worlds, daemon info) are empty.
    fn default() -> Self {
        Self {
            lobby_gate_listener: LOBBY_GATE_LISTENER,
            gamed_listener: GAMED_LISTENER,
            lobby_info_gate_listener: LOBBY_INFO_GATE_LISTENER,
            use_info_gate: false,
            reserved_min_info_gate_wid_range: 0,
            reserved_max_info_gate_wid_range: 0,
            daemon_info_table: crate::bl_daemon_info::BLDaemonInfoTable::default(),
            manage_listener: MANAGE_LISTENER,
            account_inventory_link: ACCOUNT_INVENTORY_LINK,
            post_office_link: POST_OFFICE_LINK,
            enable_auction_escrow_service: false,
            enable_game_time_schedule: false,
            np_game_service_link: NP_GAME_SERVICE_LINK,
            reserved_min_lobby_gate_wid_range: 0,
            reserved_max_lobby_gate_wid_range: 0,
            reserved_min_game_world_wid_range: 0,
            reserved_max_game_world_wid_range: 0,
            time_zone_bias: 0,
            use_grade: false,
            use_grade_level: false,
            enable_reload_grade_while_return_to_lobby: false,
            grade_level_group_id: 0,
            game_grade_key_for_get_level: 0,
            lobby_token_life_time: 600_000,
            np: None,
            lobby_job_transaction_life_time: 30_000,
            world_id: 10_050,
            timer_interval: 500,
            game_worlds: None,
            world_info_list_update_period: 5_000,
            game_mileage_effective_duration_in_days: 0,
            character: CharacterConfig::DEFAULT,
            guild_name: GuildNameConfig::DEFAULT,
            apply_charge: false,
            permit_enter_world_in_change_character_appearance: true,
            enable_friend_message_notification: false,
            friend_message_recipient_app_ids: Vec::new(),
            contents_rule: ContentsRuleValues::DEFAULT,
            banned_word_filter: None,
            bns_common_config: None,
            localeset: crate::lobby_locale::LobbyLocaleSet::default(),
        }
    }
}

/// The rows of `ContentsRule.lobbyd.config.xml` that the core reads.
///
/// LIFT: no PDB name. The C++ keeps the rows in the global `ContentsRuleConfig::Config` and reads them with the
/// inline getters (`GetEnablePlayWarrior`, ...). The host loads the file in `LobbyDaemon::initialize` with
/// `shared::contents_rule_config_definition` and copies the rows here.
///
/// | Field | Row | C++ reader |
/// | --- | --- | --- |
/// | `use_bot_priority_queue` | `use-bot-priority-queue` | `LobbyConfig::Check` (host) |
/// | `use_time_based_play_schedule` | `use-time-based-play-schedule` | `CliSession.cpp`, `LobbyDaemon::onStart` |
/// | `enable_play_warrior` | `enable-play-warrior` | `TryEnterGameWorldJob` (job 11) |
/// | `enable_account_contents` | `enable-account-contents` | `CliSession.cpp` |
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentsRuleValues {
    /// Row `dummy-data`.
    pub dummy_data: i32,
    /// Row `use-bot-priority-queue`. PDB: `ContentsRuleConfig::GetUseBotPriorityQueue`.
    pub use_bot_priority_queue: bool,
    /// Row `min-bot-score-to-apply-bot-priority-queue`.
    pub min_bot_score_to_apply_bot_priority_queue: i32,
    /// Row `use-time-based-play-schedule`. PDB: `ContentsRuleConfig::GetUseTimeBasedPlaySchedule`.
    pub use_time_based_play_schedule: bool,
    /// Row `enable-play-warrior`. PDB: `ContentsRuleConfig::GetEnablePlayWarrior`.
    pub enable_play_warrior: bool,
    /// Row `enable-account-contents`. PDB: `ContentsRuleConfig::GetEnableAccountContents`.
    pub enable_account_contents: bool,
    /// Row `enable-guild-join-renewal`.
    pub enable_guild_join_renewal: bool,
}

impl ContentsRuleValues {
    /// The C++ defaults of `ContentsRuleConfigLoad::_Def` (LobbyDaemon rva 0x205ab0).
    pub const DEFAULT: Self = Self {
        dummy_data: 123,
        use_bot_priority_queue: false,
        min_bot_score_to_apply_bot_priority_queue: i32::MAX,
        use_time_based_play_schedule: false,
        // rva 0x129d2b: DEFAULT_ENABLE_PLAY_WARRIOR = true.
        enable_play_warrior: true,
        enable_account_contents: false,
        enable_guild_join_renewal: false,
    };

    /// Copies the rows of a loaded LobbyDaemon file. A row that `config` does not have keeps its default.
    #[must_use]
    pub fn from_contents_rule_config(config: &ContentsRuleConfig) -> Self {
        let d = Self::DEFAULT;
        let int = |name, default| config.int(name).unwrap_or(default);
        let flag = |name, default| config.bool(name).unwrap_or(default);
        Self {
            dummy_data: int("dummy-data", d.dummy_data),
            use_bot_priority_queue: flag("use-bot-priority-queue", d.use_bot_priority_queue),
            min_bot_score_to_apply_bot_priority_queue: int(
                "min-bot-score-to-apply-bot-priority-queue",
                d.min_bot_score_to_apply_bot_priority_queue,
            ),
            use_time_based_play_schedule: flag(
                "use-time-based-play-schedule",
                d.use_time_based_play_schedule,
            ),
            enable_play_warrior: flag("enable-play-warrior", d.enable_play_warrior),
            enable_account_contents: flag("enable-account-contents", d.enable_account_contents),
            enable_guild_join_renewal: flag("enable-guild-join-renewal", d.enable_guild_join_renewal),
        }
    }
}

impl Default for ContentsRuleValues {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby_game_data_handler::GamedSeam;
    use crate::try_enter_game_world_job::TryEnterGameWorldSeam;

    #[test]
    fn default_seams_equal_the_seam_defaults() {
        let c = Config::default();
        assert_eq!(GamedSeam::from_config(&c), GamedSeam::DEFAULT);
        assert_eq!(
            TryEnterGameWorldSeam::from_config(&c),
            TryEnterGameWorldSeam::DEFAULT
        );
    }

    #[test]
    fn seams_copy_the_config_keys() {
        let mut c = Config::default();
        c.character.enable_second_password = true;
        c.character.second_password_type = 7;
        c.apply_charge = true;
        c.permit_enter_world_in_change_character_appearance = false;
        c.enable_friend_message_notification = true;
        c.friend_message_recipient_app_ids = vec![bloodlib::string_util::Id128::ZERO];
        c.guild_name.allowed_guild_name_len_max = 20;
        c.contents_rule.enable_play_warrior = false;
        c.contents_rule.use_time_based_play_schedule = true;
        c.contents_rule.enable_account_contents = true;
        let t = TryEnterGameWorldSeam::from_config(&c);
        assert!(t.enable_second_password && t.apply_charge);
        assert_eq!(t.second_password_type, 7);
        assert!(!t.permit_enter_world_in_change_character_appearance);
        assert!(!t.enable_play_warrior);
        let g = GamedSeam::from_config(&c);
        assert!(g.enable_friend_message_notification);
        assert_eq!(g.friend_message_recipient_app_ids.len(), 1);
        assert_eq!(g.guild_name.allowed_guild_name_len_max, 20);
        assert!(g.use_time_based_play_schedule && g.enable_account_contents);
    }

    #[test]
    fn gamed_seam_reads_the_np_app_ids_from_bns_common_config() {
        use shared::bns_common_config_definition::load_bns_common_config;
        let text = "<config module='bns-common-config'><option name='p-type' value='live'/>\
            <option name='np-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/>\
            <option name='np-client-app-id' value='11111111-2222-3333-4444-555555555555'/></config>";
        let common = load_bns_common_config(text).unwrap_or_else(|e| unreachable!("{e}"));
        let c = Config {
            bns_common_config: Some(common.clone()),
            ..Config::default()
        };
        let g = GamedSeam::from_config(&c);
        assert_eq!(g.np_app_id, common.np_app_id);
        assert_eq!(g.np_client_app_id, common.np_client_app_id);
        assert_ne!(g.np_app_id, bloodlib::string_util::Id128::ZERO);
        assert_ne!(g.np_app_id, g.np_client_app_id);
    }

    #[test]
    fn seams_copy_the_localeset() {
        use crate::character_seam::CharacterSeam;
        use crate::lobby_locale::{LanguageType, LobbyLocaleSet};
        let c = Config {
            localeset: LobbyLocaleSet::initialize("korean;english").unwrap_or_default(),
            ..Config::default()
        };
        let g = GamedSeam::from_config(&c);
        let s = CharacterSeam::from_config(&c);
        assert_eq!(g.localeset, c.localeset);
        assert_eq!(s.localeset, c.localeset);
        assert!(s.localeset.has(LanguageType::LANGUAGE_ENGLISH));
        assert!(!s.localeset.has(LanguageType::LANGUAGE_THAI));
    }

    #[test]
    fn seams_share_the_banned_word_filter() {
        use crate::banned_word::{BannedWordFilterResult, filter_banned_word, test_filter};
        use crate::character_seam::CharacterSeam;
        let c = Config {
            banned_word_filter: Some(test_filter(Some("bad"))),
            ..Config::default()
        };
        let g = GamedSeam::from_config(&c);
        let s = CharacterSeam::from_config(&c);
        assert_eq!(g.banned_word_filter, c.banned_word_filter);
        assert_eq!(s.banned_word_filter, c.banned_word_filter);
        let bad: Vec<u16> = "bad".encode_utf16().collect();
        assert_eq!(
            filter_banned_word(s.banned_word_filter.as_deref(), &bad),
            BannedWordFilterResult::Forbidden
        );
    }

    #[test]
    fn contents_rule_values_come_from_the_file() {
        use shared::contents_rule_config_definition::LOBBY_DAEMON;
        let rows = [
            ("dummy-data", "7"),
            ("use-bot-priority-queue", "yes"),
            ("min-bot-score-to-apply-bot-priority-queue", "50"),
            ("use-time-based-play-schedule", "yes"),
            ("enable-play-warrior", "no"),
            ("enable-account-contents", "yes"),
            ("enable-guild-join-renewal", "yes"),
        ];
        let mut text = format!("<config module='{}'>", LOBBY_DAEMON.module_name);
        for (name, value) in rows {
            text.push_str(&format!("<option name='{name}' value='{value}'/>"));
        }
        text.push_str("</config>");
        let loaded = ContentsRuleConfig::load_contents_rule_config(LOBBY_DAEMON, &text)
            .unwrap_or_else(|e| unreachable!("{e}"));
        let want = ContentsRuleValues {
            dummy_data: 7,
            use_bot_priority_queue: true,
            min_bot_score_to_apply_bot_priority_queue: 50,
            use_time_based_play_schedule: true,
            enable_play_warrior: false,
            enable_account_contents: true,
            enable_guild_join_renewal: true,
        };
        assert_eq!(ContentsRuleValues::from_contents_rule_config(&loaded), want);
    }
}
