//! The GameDaemon core. C++ directory: `src/Server/GameDaemon`.
//!
//! The core has no socket, no clock, no lock and no thread. See `STYLE.md` for the
//! choices and the patterns of this crate. Card gd-1 ports the 264 scope symbols of the
//! first GameDaemon wave. See `docs/handoffs/rust-r4-gd-1.md`. Card gd-2 ports the second wave (262 symbols).
//! See `docs/handoffs/rust-r4-gd-2.md`.

#![forbid(unsafe_code)]

pub mod act_sequence_loader;
pub mod alias_impl;
pub mod arena_lobby_common;
pub mod arena_room_manager;
pub mod associative_table;
pub mod auto_key_table;
pub mod boss_combat_sequence;
pub mod creature;
pub mod data_reader;
pub mod data_reader_impl;
pub mod duel_bot;
pub mod effect;
pub mod effect_content;
pub mod env_obj;
pub mod game_daemon;
pub mod game_tran;
pub mod geo_world;
pub mod item;
pub mod log_archive;
pub mod md5;
pub mod npc;
pub mod pc;
pub mod property;
pub mod skill_result_context;
pub mod string_builder;
pub mod summoned;
pub mod table_impl;
pub mod zip_packed_reader_io;
pub mod zone_serialized_object;
