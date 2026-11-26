//! The error types of the core.

/// A config text is not correct.
// LIFT: the C++ returns `false` and writes a log line. No PDB source.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// The option file or a list file is not correct.
    #[error(transparent)]
    Shared(#[from] shared::ConfigError),
    /// C++ log: `[scd], invalid configuration`.
    #[error("[scd], invalid configuration")]
    Invalid,
}

/// A database call failed. PDB: the `dbRetValue` out parameter of `SmartCouponDB`.
///
/// The value is 0 when the call failed before the stored procedure gave a
/// result (bad parameter, no transaction, bind or execute failure).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("db call failed, dbRetValue:{db_ret_value}")]
pub struct DbError {
    /// PDB: `dbRetValue`.
    pub db_ret_value: i32,
}
