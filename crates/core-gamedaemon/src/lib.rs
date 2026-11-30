//! The GameDaemon core. C++ directory: `src/Server/GameDaemon`.
//!
//! The core has no socket, no clock, no lock and no thread. See `STYLE.md` for the
//! choices and the patterns of this crate. Card gd-1 ports the 264 scope symbols of the
//! first GameDaemon wave. See `docs/handoffs/rust-r4-gd-1.md`. Card gd-2 ports the second wave (262 symbols).
//! See `docs/handoffs/rust-r4-gd-2.md`. Card gd-3 ports the 30 symbols that bns-lift `91f2150` added. See
//! `docs/handoffs/rust-r4-gd-3.md`. Card gd-4 ports the fourth wave (320 symbols) and adds the game client seam
//! (`game_packet_handler`, `proto::game_client`). See `docs/handoffs/rust-r4-gd-4.md`. Card gd-5 ports the 11
//! `Data::DataManager` symbols (`data_manager`) and moves the `Pc` sends into the seam. See
//! `docs/handoffs/rust-r4-gd-5.md`. Card gd-6 ports the 181 symbols that bns-lift `9c24377` added (data
//! manager, data reader, small getters). See `docs/handoffs/rust-r4-gd-6.md`. Card gd-7 ports the 49 symbols of the
//! log archive file manager, the Base64 decoder, the address getters and the publisher C API
//! (`log_archive_file_manager`, `base64`, `publisher_libs`). See `docs/handoffs/rust-r4-gd-7.md`. Card gd-8 ports the `TencentLog` writers, 5 GM debug tasks and 8 `DataManager`
//! loaders and finders (`tlog`, `game_debug_task`, `data_manager_load`). See `docs/handoffs/rust-r4-gd-8.md`.

#![forbid(unsafe_code)]

pub mod act_sequence_loader;
pub mod action;
pub mod action_cancel;
pub mod alias_impl;
pub mod arena_lobby_common;
pub mod arena_room_manager;
pub mod arena_session;
pub mod associative_table;
pub mod attraction_state;
pub mod auto_key_table;
pub mod base64;
pub mod battle_royal_field;
pub mod board_gacha;
pub mod boss_combat_sequence;
pub mod brain;
pub mod brain_raid_boss;
pub mod capture_the_flag;
pub mod challenge_party_attraction_state;
pub mod content_quota;
pub mod contribution;
pub mod creature;
pub mod creature_job;
pub mod creature_misc;
pub mod creature_zone;
pub mod daemon;
pub mod data_hidden_achievement;
pub mod data_hidden_badge;
pub mod data_hidden_content;
pub mod data_hidden_jumping;
pub mod data_hidden_misc;
pub mod data_hidden_ranking;
pub mod data_hidden_skill;
pub mod data_hidden_squad;
pub mod data_hidden_validate;
pub mod data_hidden_zone;
pub mod data_jumping_character;
pub mod data_load;
pub mod data_loader_defs;
pub mod data_manager;
pub mod data_manager_load;
pub mod data_manager_weekly;
pub mod data_postproc;
pub mod data_reader;
pub mod data_reader_impl;
pub mod data_soul_exceed;
pub mod data_validate_a;
pub mod data_validate_b;
pub mod data_validate_c;
pub mod data_validate_d;
pub mod data_validate_e;
pub mod data_validate_f;
pub mod data_validate_g;
pub mod dr_util;
pub mod duel_bot;
pub mod duel_bot_challenge_attraction_state;
pub mod duel_bot_spawn;
pub mod duel_bot_training_room;
pub mod duel_round;
pub mod effect;
pub mod effect_container;
pub mod effect_content;
pub mod effect_content_1;
pub mod effect_content_common;
pub mod el_reader_impl;
pub mod env_obj;
pub mod fsd_composer;
pub mod game_daemon;
pub mod game_daemon_info;
pub mod game_debug_task;
pub mod game_locale;
pub mod game_math;
pub mod game_misc;
pub mod game_packet_handler;
pub mod game_tran;
pub mod geo_world;
pub mod guild_misc;
pub mod http_client;
pub mod id_manager;
pub mod instant_payment;
pub mod inventory_action;
pub mod inventory_gd12;
pub mod item;
pub mod item_pouch;
pub mod item_pouch_reward;
pub mod item_remaster;
pub mod lead_the_ball_manager;
pub mod log_archive;
pub mod log_archive_file_manager;
pub mod log_archive_util;
pub mod log_network;
pub mod log_server;
pub mod md5;
pub mod move_action;
pub mod npc;
pub mod npc_party;
pub mod npc_spawn_info;
pub mod npc_squad;
pub mod packet_util;
pub mod party_battle_manager;
pub mod party_match_maker;
pub mod pc;
pub mod pc_attraction_state;
pub mod pc_ranking_reward;
pub mod pc_state;
pub mod peer_log_handler;
pub mod petition;
pub mod property;
pub mod property_db;
pub mod property_sync;
pub mod public_raid;
pub mod publisher_libs;
pub mod quest_journal;
pub mod quest_table_impl;
pub mod quest_table_load;
pub mod raid_dungeon;
pub mod ranking_reward;
pub mod ranking_season;
pub mod raw_record;
pub mod recycle_time;
pub mod remain_time;
pub mod remaster_item;
pub mod script_table;
pub mod serialized_object;
pub mod session_handler;
pub mod skill;
pub mod skill_action;
pub mod skill_action_target;
pub mod skill_container;
pub mod skill_result_context;
pub mod skill_training_room;
pub mod string_builder;
pub mod summoned;
pub mod table_impl;
pub mod task;
pub mod team;
pub mod time_based_play;
pub mod tlog;
pub mod transaction_expire_checker;
pub mod twofish2;
pub mod user;
pub mod war_field_attraction_state;
pub mod wide;
pub mod zip_packed_reader_io;
pub mod zone;
pub mod zone_broadcast;
pub mod zone_serialized_object;
