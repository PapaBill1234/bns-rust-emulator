//! Errors of the config parse functions.

/// Why a config text was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// The text is empty. C++: `invalid xmlfile`.
    #[error("empty config text")]
    Empty,
    /// The XML reader or the option reader of `bloodlib` refused the text.
    /// C++: `read xml file fail`, or `DaemonConfig::Load` gives null.
    #[error(transparent)]
    BloodLib(#[from] bloodlib::BloodLibError),
    /// A value is outside its limits. C++: `value outranged`.
    #[error("value out of range, name: {name}, value: {value}, min: {min}, max: {max}")]
    OutOfRange {
        /// The option name.
        name: &'static str,
        /// The loaded value.
        value: i64,
        /// The low limit.
        min: i64,
        /// The high limit.
        max: i64,
    },
    /// A GUID option is not a GUID. C++: `guid value invalid`.
    #[error("guid value invalid, name: {name}")]
    Guid {
        /// The option name.
        name: &'static str,
    },
}
