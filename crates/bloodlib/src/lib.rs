//! BloodLib utilities of the C++ lift that are not network or crypt: strings, configuration, system
//! information, the banned word filter and the FSD reader. [`session_map`] is the table of the
//! state that the C++ keeps behind `Session*`.
//!
//! All functions are pure. They read text or bytes that the host gives. See `STYLE.md`.
#![forbid(unsafe_code)]

pub mod banned_word_filter_lib;
pub mod banned_word_filter_loader;
pub mod const_filter_name;
pub mod daemon_config;
pub mod error;
pub mod fsd_decomposer;
pub mod session_map;
pub mod string_util;
pub mod system_information;
pub mod xml_reader;

pub use error::BloodLibError;
