//! PDB: `LobbyConfig` (`LobbyConfigDef.cpp`): the default value of the core config.
//!
//! The host makes the core config from `Config::default()` and sets each key that it reads. A new field thus
//! needs no change in the host.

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
        }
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
        let t = TryEnterGameWorldSeam::from_config(&c);
        assert!(t.enable_second_password && t.apply_charge);
        assert_eq!(t.second_password_type, 7);
        assert!(!t.permit_enter_world_in_change_character_appearance);
        let g = GamedSeam::from_config(&c);
        assert!(g.enable_friend_message_notification);
        assert_eq!(g.friend_message_recipient_app_ids.len(), 1);
        assert_eq!(g.guild_name.allowed_guild_name_len_max, 20);
    }
}
