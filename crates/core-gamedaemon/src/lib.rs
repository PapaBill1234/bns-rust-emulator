//! The GameDaemon core. C++ directory: `src/Server/GameDaemon`.
//!
//! The core has no socket, no clock, no lock and no thread. See `STYLE.md` for the
//! choices and the patterns of this crate. Card gd-1 ports the 264 scope symbols of the
//! first GameDaemon wave. See `docs/handoffs/rust-r4-gd-1.md`. Card gd-2 ports the second wave (262 symbols).
//! See `docs/handoffs/rust-r4-gd-2.md`.

#![forbid(unsafe_code)]

pub mod act_sequence_loader;
pub mod action;
pub mod alias_impl;
pub mod arena_lobby_common;
pub mod arena_room_manager;
pub mod associative_table;
pub mod attraction_state;
pub mod auto_key_table;
pub mod boss_combat_sequence;
pub mod brain_raid_boss;
pub mod challenge_party_attraction_state;
pub mod contribution;
pub mod creature;
pub mod data_reader;
pub mod data_reader_impl;
pub mod duel_bot;
pub mod duel_bot_challenge_attraction_state;
pub mod effect;
pub mod effect_content;
pub mod env_obj;
pub mod game_daemon;
pub mod game_tran;
pub mod geo_world;
pub mod inventory_action;
pub mod item;
pub mod log_archive;
pub mod md5;
pub mod move_action;
pub mod npc;
pub mod npc_party;
pub mod pc;
pub mod pc_attraction_state;
pub mod property;
pub mod public_raid;
pub mod quest_table_impl;
pub mod skill_action;
pub mod skill_result_context;
pub mod skill_training_room;
pub mod string_builder;
pub mod summoned;
pub mod table_impl;
pub mod user;
pub mod war_field_attraction_state;
pub mod zip_packed_reader_io;
pub mod zone_broadcast;
pub mod zone_serialized_object;
