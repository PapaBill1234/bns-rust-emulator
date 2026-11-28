//! Each sample config in `config/` must load, and must give the C++ defaults.
#![allow(missing_docs, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use host_headless::ExeConfig;
use host_headless::exe::{CacheGate, Exe, LobbyDaemon, LobbyGate, MarketDealer, PostOffice, SmartCoupon};

fn sample<E: Exe>() -> (ExeConfig<E::Daemon>, String) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("config")
        .join(format!("{}.toml", E::BIN));
    let text = std::fs::read_to_string(&path).unwrap();
    (ExeConfig::<E::Daemon>::from_toml(&text, &path).unwrap(), text)
}

/// The sample equals the defaults, but the certificate path is `keyhere`.
fn check<E: Exe>(set_cert: impl FnOnce(&mut E::Daemon))
where
    E::Daemon: PartialEq + std::fmt::Debug,
{
    let (file, text) = sample::<E>();
    let mut want = ExeConfig::<E::Daemon>::default();
    set_cert(&mut want.daemon);
    assert_eq!(file, want, "{}", E::BIN);
    // The sample must show each key: the text has all keys of the full dump.
    let dumped = toml::Value::try_from(&want).unwrap();
    for (table, keys) in dumped.as_table().unwrap() {
        assert!(
            text.contains(&format!("[{table}]")),
            "{}: no table {table}",
            E::BIN
        );
        for key in keys.as_table().unwrap().keys() {
            assert!(text.contains(&format!("\n{key} = ")), "{}: no key {key}", E::BIN);
        }
    }
    assert!(E::listeners(&file.daemon).is_ok());
    assert!(E::links(&file.daemon).is_ok());
}

#[test]
fn sample_lobbygate_gives_the_defaults() {
    check::<LobbyGate>(|d| d.cert_file = "keyhere".into());
}

#[test]
fn sample_lobbydaemon_gives_the_defaults() {
    check::<LobbyDaemon>(|d| {
        d.cert_file = "keyhere".into();
        d.set_required_keys(false);
    });
}

#[test]
fn sample_cachegate_gives_the_defaults() {
    check::<CacheGate>(|_| {});
}

#[test]
fn sample_marketdealer_gives_the_defaults() {
    check::<MarketDealer>(|d| d.cert_file = "keyhere".into());
}

#[test]
fn sample_smartcoupon_gives_the_defaults() {
    check::<SmartCoupon>(|d| d.cert_file = "keyhere".into());
}

#[test]
fn sample_postoffice_gives_the_defaults() {
    check::<PostOffice>(|d| d.cert_file = "keyhere".into());
}

#[test]
fn samples_hold_no_secret() {
    for bin in [
        "lobbygate",
        "lobbydaemon",
        "cachegate",
        "marketdealer",
        "smartcoupon",
        "postoffice",
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("config")
            .join(format!("{bin}.toml"));
        let text = std::fs::read_to_string(path).unwrap();
        for line in text.lines().filter(|l| l.starts_with("cert")) {
            assert!(line.ends_with("= \"keyhere\""), "{bin}: {line}");
        }
    }
}
