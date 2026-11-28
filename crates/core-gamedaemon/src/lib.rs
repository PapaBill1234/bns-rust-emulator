//! The GameDaemon core. C++ directory: `src/Server/GameDaemon`.
//!
//! The core has no socket, no clock, no lock and no thread. See `STYLE.md` for the
//! choices and the patterns of this crate. Card gd-1 ports the 264 scope symbols of the
//! first GameDaemon wave. See `docs/handoffs/rust-r4-gd-1.md`.

#![forbid(unsafe_code)]

pub mod act_sequence_loader;
pub mod arena_lobby_common;
pub mod arena_room_manager;
pub mod boss_combat_sequence;
pub mod creature;
pub mod effect;
pub mod effect_content;
pub mod env_obj;
pub mod game_daemon;
pub mod game_tran;
pub mod geo_world;
pub mod item;
pub mod log_archive;
pub mod md5;
pub mod property;
pub mod string_builder;
pub mod zip_packed_reader_io;
pub mod zone_serialized_object;
