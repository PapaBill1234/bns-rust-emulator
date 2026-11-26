//! The option file of a daemon: `<config module='..'><option name='..' value='..'/></config>`.
//!
// LIFT: stand-in for bloodlib::DaemonConfig (`DaemonConfig::LoadFromXml`,
// `DaemonConfig::Def`) until the step 3 merge.
// ❓ The option format comes from the sample files (`bns.common.config.xml`,
// `smartcoupond.config.xml`). The loader code is in the closed XML DLL path.

use crate::error::ConfigError;
use crate::string_util::wtoi64;
use crate::xml_reader;

/// The options of one config file, in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DaemonConfigOptions {
    options: Vec<(String, String)>,
}

impl DaemonConfigOptions {
    /// Reads the options of `text`. `module` must match the `module`
    /// attribute of the root element.
    ///
    /// An `<option>` with no `name` is skipped. An absent `value` is the empty
    /// text. When a name occurs two times, the last value is used.
    pub fn parse(text: &str, module: &'static str) -> Result<Self, ConfigError> {
        if text.trim().is_empty() {
            return Err(ConfigError::Empty);
        }
        let root = xml_reader::read(text)?;
        if root.name != "config" || root.attribute("module") != Some(module) {
            return Err(ConfigError::Module { required: module });
        }
        let mut options: Vec<(String, String)> = Vec::new();
        for node in root.children.iter().filter(|n| n.name == "option") {
            let Some(name) = node.attribute_non_empty("name") else {
                tracing::error!(line = node.line, "[config], option has no name");
                continue;
            };
            let value = node.attribute("value").unwrap_or("");
            match options.iter_mut().find(|(n, _)| n == name) {
                Some(slot) => slot.1 = value.to_owned(),
                None => options.push((name.to_owned(), value.to_owned())),
            }
        }
        Ok(Self { options })
    }

    /// The text of an option. `None` when the file does not have it.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// A text option (`DaemonConfig` type STR). An absent option gives `default`.
    #[must_use]
    pub fn str_or(&self, name: &str, default: &str) -> String {
        self.get(name).unwrap_or(default).to_owned()
    }

    /// A number option (type INT). An absent option gives `default`.
    /// Text that is not a number is an error.
    pub fn int_or(&self, name: &'static str, default: i64) -> Result<i64, ConfigError> {
        match self.get(name) {
            None => Ok(default),
            Some(text) => {
                let t = text.trim();
                let digits = t.strip_prefix(['-', '+']).unwrap_or(t);
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(ConfigError::Invalid { name });
                }
                Ok(wtoi64(t))
            }
        }
    }

    /// A yes/no option (type BOOL). An absent option gives `default`.
    /// `yes`, `true`, `1` are true. `no`, `false`, `0` are false. Case does not matter.
    // ❓ The samples use only `yes` and `no`. The other words are a guess.
    pub fn bool_or(&self, name: &'static str, default: bool) -> Result<bool, ConfigError> {
        match self.get(name).map(str::trim) {
            None => Ok(default),
            Some(t) if ["yes", "true", "1"].iter().any(|w| t.eq_ignore_ascii_case(w)) => Ok(true),
            Some(t) if ["no", "false", "0"].iter().any(|w| t.eq_ignore_ascii_case(w)) => Ok(false),
            Some(_) => Err(ConfigError::Invalid { name }),
        }
    }

    /// Returns an error when a required option is absent or empty.
    pub fn require(&self, name: &'static str) -> Result<&str, ConfigError> {
        self.get(name)
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing { name })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "<?xml version='1.0' encoding='utf-8'?>\n<config module='m'>\n\
        <!-- note -->\n<option name='a' value='1'/>\n<option name='b' value='yes'/>\n\
        <option value='x'/>\n<option name='a' value='2'/>\n<option name='c'/>\n<other/>\n</config>";

    #[test]
    fn parse_reads_options_last_wins() {
        let o = DaemonConfigOptions::parse(TEXT, "m").unwrap();
        assert_eq!(o.get("a"), Some("2"));
        assert_eq!(o.int_or("a", 9), Ok(2));
        assert_eq!(o.int_or("z", 9), Ok(9));
        assert_eq!(o.bool_or("b", false), Ok(true));
        assert_eq!(o.bool_or("z", true), Ok(true));
        assert_eq!(o.get("c"), Some(""));
        assert_eq!(o.require("c"), Err(ConfigError::Missing { name: "c" }));
        assert_eq!(o.require("b"), Ok("yes"));
        assert_eq!(o.str_or("z", "d"), "d");
    }

    #[test]
    fn parse_refuses_wrong_module_and_empty() {
        assert_eq!(
            DaemonConfigOptions::parse(TEXT, "n"),
            Err(ConfigError::Module { required: "n" })
        );
        assert_eq!(
            DaemonConfigOptions::parse("<cfg module='m'/>", "m"),
            Err(ConfigError::Module { required: "m" })
        );
        assert_eq!(DaemonConfigOptions::parse(" \n", "m"), Err(ConfigError::Empty));
    }

    #[test]
    fn int_or_and_bool_or_refuse_bad_text() {
        let o = DaemonConfigOptions::parse(
            "<config module='m'><option name='n' value='12x'/><option name='e' value=''/></config>",
            "m",
        )
        .unwrap();
        assert_eq!(o.int_or("n", 0), Err(ConfigError::Invalid { name: "n" }));
        assert_eq!(o.int_or("e", 0), Err(ConfigError::Invalid { name: "e" }));
        assert_eq!(o.bool_or("n", false), Err(ConfigError::Invalid { name: "n" }));
    }
}
