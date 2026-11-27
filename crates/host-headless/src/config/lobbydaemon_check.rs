//! The check of the `[daemon]` section of `lobbydaemon.toml`. C++ file: `LobbyConfig.cpp`.
//!
//! | Step | C++ log line |
//! | --- | --- |
//! | World id reservation ranges | 510, 515, 520, 525, 530, 535 |
//! | Character and guild name length ranges | 543, 551 |
//! | Friend message recipient app-id list | 562, 595 |
//! | Free play type, grade, grade level, grade priority queue | 612, 622, 630, 636, 641 |
//! | Game mileage | 654 |
//! | Initial user-name prefix list | 668 |
//! | RMS inquiry and the bot priority queue | 719, 728 |

use bloodlib::string_util::{Id128, get_id128_from_guid_string};

use crate::config::lobbydaemon::LobbyDaemonSection;

/// PDB: `LobbyConfig::FREEPLAYTYPE_F2P`. The highest valid `free-play-type`.
pub const FREEPLAYTYPE_F2P: i32 = 2;

/// The lists that `LobbyConfig::Check` makes from the `;` strings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyConfigLists {
    /// PDB: `LobbyConfig::_friendMessageRecipientAppIdList` and `_friendMessageRecipientAppIdCount`.
    pub friend_message_recipient_app_id_list: Vec<Id128>,
    /// PDB: `LobbyConfig::_initialUserNamePrefixList` and `_initialUserNamePrefixCount`. Each item is one
    /// `InitialUserNamePrefix` (`prefix`, `len`).
    pub initial_user_name_prefix_list: Vec<String>,
}

/// LIFT: the tokens of `wcstok_s(buffer, L";", &next)`. `wcstok_s` skips empty tokens.
fn tokens(list: &str) -> impl Iterator<Item = &str> {
    list.split(';').filter(|t| !t.is_empty())
}

/// LIFT: the check of one world id reservation range. The C++ repeats it for each kind. Only the minimum has a
/// bound check.
fn check_wid_range(kind: &str, min: i32, max: i32) -> Result<(), &'static str> {
    if min <= 0 || min > 0x7FFF {
        tracing::error!(
            "[lobby], {kind} world id reservation is out of range[1 ~ {}], min:{min}, max:{max}",
            0x7FFF
        );
        return Err("world id reservation is out of range");
    }
    Ok(())
}

impl LobbyDaemonSection {
    /// PDB: `LobbyConfig::Check` (LobbyDaemon 0x98980).
    ///
    /// `use_bot_priority_queue` is `ContentsRuleConfig::GetUseBotPriorityQueue()`. The function gives the parsed
    /// lists, or the reason of the first fail. It can clear `use_grade_priority_queue` (the C++ writes through a
    /// `const_cast`).
    ///
    /// PARITY: the C++ fails when `friend-message-recipient-app-id-list` or `initial-user-name-prefix-list` is a
    /// null string (lines 562 and 668). A TOML string is never null. Each key has a default, so the branch cannot
    /// occur.
    ///
    /// # Errors
    ///
    /// Gives the reason of the first check that fails. The C++ logs it and gives false.
    pub fn check(&mut self, use_bot_priority_queue: bool) -> Result<LobbyConfigLists, &'static str> {
        check_wid_range(
            "lobby-gate",
            self.reserved_min_lobby_gate_wid_range,
            self.reserved_max_lobby_gate_wid_range,
        )?;
        check_wid_range(
            "game-world",
            self.reserved_min_game_world_wid_range,
            self.reserved_max_game_world_wid_range,
        )?;
        check_wid_range(
            "info-gate",
            self.reserved_min_info_gate_wid_range,
            self.reserved_max_info_gate_wid_range,
        )?;
        for (kind, min, max) in [
            (
                "lobby-gate",
                self.reserved_min_lobby_gate_wid_range,
                self.reserved_max_lobby_gate_wid_range,
            ),
            (
                "game-world",
                self.reserved_min_game_world_wid_range,
                self.reserved_max_game_world_wid_range,
            ),
            (
                "info-gate",
                self.reserved_min_info_gate_wid_range,
                self.reserved_max_info_gate_wid_range,
            ),
        ] {
            if min > max {
                tracing::error!("[lobby], invalid {kind} world id range reservation, min:{min}, max:{max}");
                return Err("invalid world id range reservation");
            }
        }
        for (kind, min, max) in [
            (
                "character",
                self.allowed_character_name_len_min,
                self.allowed_character_name_len_max,
            ),
            (
                "guild",
                self.allowed_guild_name_len_min,
                self.allowed_guild_name_len_max,
            ),
        ] {
            if min <= 0 || max > 32 || max - min < 0 {
                tracing::error!("[lobby], invalid {kind} name length range, min:{min}, max:{max}");
                return Err("invalid name length range");
            }
        }

        let mut lists = LobbyConfigLists::default();
        for (index, token) in tokens(&self.friend_message_recipient_app_id_list_string).enumerate() {
            let Some(id) = get_id128_from_guid_string(token) else {
                tracing::error!(
                    "[lobby], check config fail; invalid friend message recipient app-id, index:{index}, \
                     app-id-string:{token}"
                );
                return Err("invalid friend message recipient app-id");
            };
            lists.friend_message_recipient_app_id_list.push(id);
        }

        if !(0..=FREEPLAYTYPE_F2P).contains(&self.free_play_type) {
            tracing::error!("[lobby], check config fail; invalid free-play-type");
            return Err("invalid free-play-type");
        }
        if !self.use_grade && self.use_grade_priority_queue {
            tracing::error!(
                "[lobby], check config exception; cannot use grade priority queue when not using grade; force to \
                 disable"
            );
            self.use_grade_priority_queue = false;
        }
        if self.use_grade_level {
            if !self.use_grade {
                tracing::error!(
                    "[lobby], check config fail; use-grade-level can be set only when using grade"
                );
                return Err("use-grade-level can be set only when using grade");
            }
            let group = self.grade_level_group_id;
            let key = self.game_grade_key_for_get_level;
            if !(group > 0 && key == 0) && !(key > 0 && group == 0) {
                tracing::error!(
                    "[lobby], check config fail; either grade-level-group-id or game-grade-key-for-get-level must \
                     be properly defined when using grade level"
                );
                return Err("either grade-level-group-id or game-grade-key-for-get-level must be defined");
            }
        }
        if self.use_grade_priority_queue && self.grade_priority_queue_game_grade_key <= 0 {
            tracing::error!(
                "[lobby], check config fail; proper grade-priority-queue-game-grade-key must be defined when \
                 grade-priority-queue is enabled"
            );
            return Err("grade-priority-queue-game-grade-key must be defined");
        }
        if self.enable_game_mileage
            && (self.game_mileage_virtual_currency_id <= 0
                || self.game_mileage_deposit_request_code <= 0
                || self.game_mileage_deposit_reason_code <= 0
                || self.game_mileage_effective_duration_in_days < 0)
        {
            tracing::error!("[lobby], check config fail; invalid configuration for game-mileage");
            return Err("invalid configuration for game-mileage");
        }

        lists.initial_user_name_prefix_list = tokens(&self.initial_user_name_prefix_string)
            .map(str::to_owned)
            .collect();

        if self.enable_rms_inquiry && !self.enable_content_ban {
            tracing::error!("[lobby], check config fail; to use RMS Inquiry ContentBan must be enabled");
            return Err("to use RMS Inquiry ContentBan must be enabled");
        }
        if self.use_grade_priority_queue && use_bot_priority_queue {
            tracing::error!(
                "[lobby], check config fail; cannot use both VIP(Grade) Priority Queue and BOT Priority Queue"
            );
            return Err("cannot use both VIP(Grade) Priority Queue and BOT Priority Queue");
        }
        tracing::debug!("[lobby], check config ok");
        Ok(lists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID_A: &str = "B0D42105-0CB6-BC9F-3CB2-BE28A0662340";
    const GUID_B: &str = "206A130F-BF96-667A-4E4B-FE1A62583117";

    fn ok_section() -> LobbyDaemonSection {
        LobbyDaemonSection {
            reserved_min_lobby_gate_wid_range: 1,
            reserved_max_lobby_gate_wid_range: 10,
            reserved_min_game_world_wid_range: 1,
            reserved_max_game_world_wid_range: 10,
            reserved_min_info_gate_wid_range: 1,
            reserved_max_info_gate_wid_range: 10,
            ..LobbyDaemonSection::default()
        }
    }

    fn fails(mut s: LobbyDaemonSection) -> &'static str {
        s.check(false).expect_err("check must fail")
    }

    #[test]
    fn check_ok_with_defaults_and_ranges() {
        let mut s = ok_section();
        let lists = s.check(false).expect("ok");
        assert!(lists.friend_message_recipient_app_id_list.is_empty());
        assert_eq!(lists.initial_user_name_prefix_list, ["QQID_"]);
    }

    #[test]
    fn check_wid_range_bounds() {
        let set: [fn(&mut LobbyDaemonSection, i32); 3] = [
            |s, v| s.reserved_min_lobby_gate_wid_range = v,
            |s, v| s.reserved_min_game_world_wid_range = v,
            |s, v| s.reserved_min_info_gate_wid_range = v,
        ];
        for f in set {
            for bad in [0, -1, 0x8000] {
                let mut s = ok_section();
                f(&mut s, bad);
                assert_eq!(fails(s), "world id reservation is out of range");
            }
            // The min above the max.
            let mut s = ok_section();
            f(&mut s, 11);
            assert_eq!(fails(s), "invalid world id range reservation");
        }
        // Only the minimum has a bound check.
        let mut s = ok_section();
        s.reserved_max_lobby_gate_wid_range = 0x1_0000;
        assert!(s.check(false).is_ok());
    }

    #[test]
    fn check_name_length_ranges() {
        let cases: [(i32, i32); 3] = [(0, 12), (1, 33), (5, 4)];
        for (min, max) in cases {
            let mut s = ok_section();
            s.allowed_character_name_len_min = min;
            s.allowed_character_name_len_max = max;
            assert_eq!(fails(s), "invalid name length range");
            let mut s = ok_section();
            s.allowed_guild_name_len_min = min;
            s.allowed_guild_name_len_max = max;
            assert_eq!(fails(s), "invalid name length range");
        }
        let mut s = ok_section();
        s.allowed_character_name_len_min = 4;
        s.allowed_character_name_len_max = 4;
        s.allowed_guild_name_len_min = 1;
        s.allowed_guild_name_len_max = 32;
        assert!(s.check(false).is_ok());
    }

    #[test]
    fn check_friend_app_id_list() {
        let mut s = ok_section();
        s.friend_message_recipient_app_id_list_string = format!(";{GUID_A};;{GUID_B};");
        let lists = s.check(false).expect("ok");
        assert_eq!(
            lists.friend_message_recipient_app_id_list,
            [
                get_id128_from_guid_string(GUID_A).expect("guid"),
                get_id128_from_guid_string(GUID_B).expect("guid")
            ]
        );
        let mut s = ok_section();
        s.friend_message_recipient_app_id_list_string = format!("{GUID_A};not-a-guid");
        assert_eq!(fails(s), "invalid friend message recipient app-id");
    }

    #[test]
    fn check_free_play_type() {
        for bad in [-1, 3] {
            let mut s = ok_section();
            s.free_play_type = bad;
            assert_eq!(fails(s), "invalid free-play-type");
        }
        let mut s = ok_section();
        s.free_play_type = FREEPLAYTYPE_F2P;
        assert!(s.check(false).is_ok());
    }

    #[test]
    fn check_grade_priority_queue_off_without_grade() {
        let mut s = ok_section();
        s.use_grade_priority_queue = true;
        s.grade_priority_queue_game_grade_key = 0;
        // The queue goes off, so the key check and the bot check do not fail.
        assert!(s.check(true).is_ok());
        assert!(!s.use_grade_priority_queue);
    }

    #[test]
    fn check_grade_level() {
        let mut s = ok_section();
        s.use_grade_level = true;
        assert_eq!(fails(s), "use-grade-level can be set only when using grade");
        for (group, key, ok) in [
            (0, 0, false),
            (1, 1, false),
            (3, 0, true),
            (0, 4, true),
            (-1, 0, false),
        ] {
            let mut s = ok_section();
            s.use_grade = true;
            s.use_grade_level = true;
            s.grade_level_group_id = group;
            s.game_grade_key_for_get_level = key;
            assert_eq!(s.check(false).is_ok(), ok, "group {group} key {key}");
        }
    }

    #[test]
    fn check_grade_priority_queue_key_and_bot_queue() {
        let mut s = ok_section();
        s.use_grade = true;
        s.use_grade_priority_queue = true;
        s.grade_priority_queue_game_grade_key = 0;
        assert_eq!(fails(s), "grade-priority-queue-game-grade-key must be defined");
        let mut s = ok_section();
        s.use_grade = true;
        s.use_grade_priority_queue = true;
        s.grade_priority_queue_game_grade_key = 7;
        assert!(s.clone().check(false).is_ok());
        assert_eq!(
            s.check(true).expect_err("bot queue"),
            "cannot use both VIP(Grade) Priority Queue and BOT Priority Queue"
        );
    }

    #[test]
    fn check_game_mileage() {
        let good = |s: &mut LobbyDaemonSection| {
            s.enable_game_mileage = true;
            s.game_mileage_virtual_currency_id = 1;
            s.game_mileage_deposit_request_code = 2;
            s.game_mileage_deposit_reason_code = 3;
            s.game_mileage_effective_duration_in_days = 0;
        };
        let mut s = ok_section();
        good(&mut s);
        assert!(s.check(false).is_ok());
        let breaks: [fn(&mut LobbyDaemonSection); 4] = [
            |s| s.game_mileage_virtual_currency_id = 0,
            |s| s.game_mileage_deposit_request_code = 0,
            |s| s.game_mileage_deposit_reason_code = 0,
            |s| s.game_mileage_effective_duration_in_days = -1,
        ];
        for b in breaks {
            let mut s = ok_section();
            good(&mut s);
            b(&mut s);
            assert_eq!(fails(s), "invalid configuration for game-mileage");
        }
        // Off: the values are not checked.
        let mut s = ok_section();
        s.game_mileage_virtual_currency_id = -5;
        assert!(s.check(false).is_ok());
    }

    #[test]
    fn check_initial_user_name_prefixes_and_rms() {
        let mut s = ok_section();
        s.initial_user_name_prefix_string = "A_;;BB_;".to_owned();
        assert_eq!(
            s.check(false).expect("ok").initial_user_name_prefix_list,
            ["A_", "BB_"]
        );
        let mut s = ok_section();
        s.initial_user_name_prefix_string = String::new();
        assert!(
            s.check(false)
                .expect("ok")
                .initial_user_name_prefix_list
                .is_empty()
        );
        let mut s = ok_section();
        s.enable_rms_inquiry = true;
        assert_eq!(fails(s), "to use RMS Inquiry ContentBan must be enabled");
        let mut s = ok_section();
        s.enable_rms_inquiry = true;
        s.enable_content_ban = true;
        assert!(s.check(false).is_ok());
    }
}
