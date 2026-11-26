//! Errors of the config parse functions.

/// Why a config text was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// The text is empty. C++: `invalid xmlfile`.
    #[error("empty config text")]
    Empty,
    /// The text is not XML that the reader accepts. C++: `read xml file fail`.
    #[error("xml syntax error at line {line}: {what}")]
    Xml {
        /// The line of the error (1 = first line).
        line: u32,
        /// What the reader found.
        what: &'static str,
    },
    /// The root element is not `<config>` or the `module` attribute does not match.
    #[error("config module mismatch, required: {required}")]
    Module {
        /// The module name that the caller asked for.
        required: &'static str,
    },
    /// A required option is absent.
    #[error("required option is absent, name: {name}")]
    Missing {
        /// The option name.
        name: &'static str,
    },
    /// An option value has the wrong form (for example text for a number).
    #[error("invalid option value, name: {name}")]
    Invalid {
        /// The option name.
        name: &'static str,
    },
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
