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

/// Makes a key blob `[len: i32][number]` for each number.
pub(crate) fn key_blob(numbers: &[&[u8]]) -> Vec<u8> {
    let mut blob = Vec::new();
    for n in numbers {
        blob.extend_from_slice(&i32::try_from(n.len()).unwrap_or(0).to_le_bytes());
        blob.extend_from_slice(n);
    }
    blob
}

/// Gives the Prng of the C++ test program at the point where it used the seed `last`.
/// The C++ program has one Prng. Each seed goes on top of the state before it.
pub(crate) fn prng_at(kat: &Kat, last: &str) -> crypto::prng::Prng {
    let seeds = [
        "prime_seed",
        "prng_seed",
        "prng_seed2",
        "hs_client_seed",
        "hs_server_seed",
        "hs_fail_seed",
    ];
    let mut prng = None::<crypto::prng::Prng>;
    for name in seeds {
        let seed: &[u8; 128] = kat.get(name).try_into().unwrap_or(&[0; 128]);
        match &mut prng {
            Some(p) => assert!(p.reseed(seed).is_ok()),
            None => prng = crypto::prng::Prng::from_seed(seed).ok(),
        }
        if name == last {
            break;
        }
    }
    assert!(prng.is_some());
    prng.unwrap_or_else(|| unreachable!())
}
