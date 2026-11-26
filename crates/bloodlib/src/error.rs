//! The error type of the crate.

/// An error from a BloodLib parse function.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BloodLibError {
    /// The XML text is not well formed.
    #[error("xml: line {line}: {message}")]
    Xml {
        /// The line of the error. The first line is 1.
        line: u32,
        /// What is wrong.
        message: &'static str,
    },
    /// The root element of a configuration file is not `config`, or its module name is wrong.
    #[error("config: the root element is not <config module='{expected}'>")]
    ConfigModule {
        /// The module name that the caller asked for.
        expected: String,
    },
    /// A required option is not in the configuration file.
    #[error("config: the required option '{name}' is missing")]
    ConfigMissing {
        /// The option name.
        name: &'static str,
    },
    /// The value of an option does not fit its type.
    #[error("config: line {line}: the option '{name}' has an invalid value")]
    ConfigValue {
        /// The option name.
        name: &'static str,
        /// The line of the option element.
        line: u32,
    },
}
