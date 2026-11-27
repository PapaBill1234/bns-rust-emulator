//! The error type of the host.

use std::path::PathBuf;

/// An error of the host: config, logs, plan or launch.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The config file cannot be read.
    #[error("[config], cannot load config, file: {path}, error: {source}")]
    ConfigRead {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The config file is not valid TOML, or a key or a value is bad.
    #[error("[config], cannot load config, file: {path}, error: {source}")]
    ConfigParse {
        /// The file.
        path: PathBuf,
        /// The cause, with line and column.
        source: Box<toml::de::Error>,
    },
    /// A config value is out of range (for example a port above 65535).
    #[error("[config], bad value, key: {key}, value: {value}")]
    ConfigValue {
        /// The TOML key.
        key: &'static str,
        /// The value in the file.
        value: i64,
    },
    /// A required `[daemon]` key with no C++ default is not in the file. PDB: the C++ `XmlCfgDef` row has
    /// `CFG_REQUIRED` and no default.
    #[error("[config], required key missing, key: {key}")]
    ConfigMissing {
        /// The TOML key.
        key: &'static str,
    },
    /// The log output cannot start.
    #[error("log initialize failed: {0}")]
    Log(String),
    /// The signal handler cannot be set.
    #[error("cannot set the signal handler: {0}")]
    Signal(String),
    /// A file write failed (metrics dump).
    #[error("cannot write file: {path}, error: {source}")]
    Write {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The operating system does not have the function, or it is not written yet.
    #[error("not supported: {0}")]
    Unsupported(&'static str),
    /// The launcher failed.
    #[error("launch failed: {0}")]
    Launch(Box<dyn std::error::Error + Send + Sync>),
}
