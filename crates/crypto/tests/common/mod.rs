//! The reader for `tests/data/kat.txt` (known-answer vectors from the C++ lift).
#![allow(dead_code)] // Reason: each test file uses a part of this module.

use std::collections::HashMap;

/// The vectors by name.
pub(crate) struct Kat(HashMap<&'static str, Vec<u8>>);

impl Kat {
    /// Reads the vector file.
    pub(crate) fn load() -> Self {
        let text = include_str!("../data/kat.txt");
        let mut map = HashMap::new();
        for line in text.lines() {
            if line.starts_with('#') {
                continue;
            }
            let Some((name, value)) = line.split_once(" = ") else {
                continue;
            };
            let value = value.trim();
            if value.len() % 2 != 0 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            let bytes = (0..value.len() / 2)
                .map(|i| u8::from_str_radix(&value[2 * i..2 * i + 2], 16).unwrap_or(0))
                .collect();
            map.insert(name, bytes);
        }
        Self(map)
    }

    /// Gives one vector. Panics if the name is unknown.
    pub(crate) fn get(&self, name: &str) -> &[u8] {
        let v = self.0.get(name);
        assert!(v.is_some(), "no vector {name}");
        v.map_or(&[], Vec::as_slice)
    }
}
