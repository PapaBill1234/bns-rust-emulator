//! `ContentsRuleConfigDefinition.cpp`: the contents rule config and its list packet.

use std::fmt::Write as _;
use std::sync::Arc;

use contract::{Command, EncodeError};
use proto::FragmentPacket;
use proto::lobby_gate::{LobbyGateContentsRuleListOk, LobbyGateContentsRuleListOkItem};

use crate::frame_list::push_fragment_packet;

/// PDB: `CONTENTS_RULE_CONFIG_FILENAME`. The host reads this file for
/// [`crate::Job::LoadContentsRuleConfig`].
pub const CONTENTS_RULE_CONFIG_FILENAME: &str = "ContentsRule.lobbygate.config.xml";

// LIFT: no PDB name. The literals 65 and 0 are in MakeListPacket (LobbyGate 0x88d9).
const MAJOR_VERSION: i16 = 65;
const MINOR_VERSION: i16 = 0;

/// PDB: `XmlCfgDef::CFG_INT`, `XmlCfgDef::CFG_BOOL` with the default and the limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Int { default: i32, min: i32, max: i32 },
    Bool { default: bool },
}

/// PDB: `ContentsRuleXmlCfgDefLocal`. One row of the definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    name: &'static str,
    kind: Kind,
}

const fn int(name: &'static str, default: i32, min: i32, max: i32) -> Row {
    Row {
        name,
        kind: Kind::Int { default, min, max },
    }
}

const fn boolean(name: &'static str, default: bool) -> Row {
    Row {
        name,
        kind: Kind::Bool { default },
    }
}

/// PDB: `ROW_COUNT` has no symbol; the binary uses the literal 13.
const ROW_COUNT: usize = 13;

/// PDB: `ContentsRuleConfig::_Def` (LobbyGate 0x140092a60).
const DEF: [Row; ROW_COUNT] = [
    int("dummy-data", 123, 0, 1234),
    boolean("use-time-based-play-schedule", false),
    boolean("enable-play-warrior", true),
    boolean("enable-fish-system", false),
    boolean("enable-account-contents", false),
    int("account-contents-required-pc-level", 0, 0, 1000),
    int("account-contents-required-pc-mastery-level", 0, 0, 1000),
    int("account-contents-required-account-top-pc-level", 0, 0, 1000),
    int(
        "account-contents-required-account-top-pc-mastery-level",
        0,
        0,
        1000,
    ),
    int("account-exp-quota-per-day", 0, 0, i32::MAX),
    int("account-exp-quota-reset-time", 6, 0, 23),
    int("account-level-max", 50, 0, 1000),
    boolean("enable-guild-join-renewal", false),
];

/// The reason why the contents rule config did not load. The daemon stops.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContentsRuleConfigError {
    /// PDB: the log text `config file load failed` (LobbyGate 0x82c0).
    #[error("[ContentsRuleConfig::LoadContentsRuleConfig], config file load failed")]
    Load,
    /// A value is not a number or not a boolean.
    #[error("[ContentsRuleConfig::LoadContentsRuleConfig], config file load failed, bad value, name:{0}")]
    BadValue(&'static str),
    /// PDB: the log text `boundary check failed` (LobbyGate 0x82c0).
    #[error("[ContentsRuleConfig::LoadContentsRuleConfig], boundary check failed, name:{0}")]
    Boundary(&'static str),
    /// PDB: the log text `packet make failed` (LobbyGate 0x82c0).
    #[error("[ContentsRuleConfig::LoadContentsRuleConfig], packet make failed")]
    Packet,
}

/// PDB: `ContentsRuleConfig`. The values in the sequence of `_Def`; a boolean is 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentsRuleValues([i32; ROW_COUNT]);

impl Default for ContentsRuleValues {
    fn default() -> Self {
        Self(DEF.map(|row| match row.kind {
            Kind::Int { default, .. } => default,
            Kind::Bool { default } => i32::from(default),
        }))
    }
}

// LIFT: no PDB name. The C++ reads the file with `DaemonConfig::Load` (shared).
/// Gives the value of attribute `name` in the text of one XML element.
fn attribute<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = element;
    loop {
        let at = rest.find(name)?;
        let before_ok = rest
            .get(..at)?
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        let after = rest.get(at + name.len()..)?.trim_start();
        rest = rest.get(at + name.len()..)?;
        let Some(after) = after.strip_prefix('=') else {
            continue;
        };
        if !before_ok {
            continue;
        }
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let value = after.get(1..)?;
        return value.get(..value.find(quote)?);
    }
}

/// PDB: `ContentsRuleConfigLoad::Load` (LobbyGate 0x8220) and
/// `ContentsRuleConfig::CheckMinMaxBoundary`, as a pure function over the file text.
///
/// A row that is not in the text keeps its default value.
// ❓ The input form of the server file is not known (the parser is
// `DaemonConfig::Load` in shared). This function reads `<option name="N" value="V"/>`
// elements, which is the form of the list that the server sends to the client.
pub(crate) fn load_contents_rule_config(text: &str) -> Result<ContentsRuleValues, ContentsRuleConfigError> {
    let mut values = ContentsRuleValues::default();
    let mut rest = text;
    while let Some(at) = rest.find("<option") {
        rest = rest.get(at + "<option".len()..).unwrap_or("");
        let end = rest.find('>').ok_or(ContentsRuleConfigError::Load)?;
        let element = rest.get(..end).unwrap_or("");
        rest = rest.get(end..).unwrap_or("");
        let (Some(name), Some(value)) = (attribute(element, "name"), attribute(element, "value")) else {
            return Err(ContentsRuleConfigError::Load);
        };
        let Some((row, slot)) = DEF
            .iter()
            .zip(values.0.iter_mut())
            .find(|(row, _)| row.name == name)
        else {
            continue;
        };
        let value = value.trim();
        *slot = match row.kind {
            Kind::Int { min, max, .. } => {
                let v: i32 = value
                    .parse()
                    .map_err(|_| ContentsRuleConfigError::BadValue(row.name))?;
                if v < min || v > max {
                    return Err(ContentsRuleConfigError::Boundary(row.name));
                }
                v
            }
            // ❓ The C++ boolean words of `DaemonConfig::Load` are not known. The list packet uses `yes` and `no`.
            Kind::Bool { .. } => match value {
                "yes" | "true" | "1" => 1,
                "no" | "false" | "0" => 0,
                _ => return Err(ContentsRuleConfigError::BadValue(row.name)),
            },
        };
    }
    Ok(values)
}

/// PDB: `ContentsRuleConfig::MakeListPacket` (LobbyGate 0x8800). C++ format: `"hihhiCb;"`.
///
/// Gives the frame list of `LobbyGate_ContentsRuleListOkCmd`: the version, the
/// reload count and the config as XML text in UTF-8 blobs.
pub(crate) fn make_list_packet(
    values: &ContentsRuleValues,
    config_reload_count: i32,
) -> Result<Arc<[u8]>, EncodeError> {
    let mut fp = FragmentPacket::new(LobbyGateContentsRuleListOk::CMD);
    fp.compose(&LobbyGateContentsRuleListOk {
        unknown_65: MAJOR_VERSION,
        unknown_0: MINOR_VERSION,
        config_reload_count,
    })?;
    fp.start_repeat()?;
    let element = |fp: &mut FragmentPacket, text: &str| {
        fp.compose(&LobbyGateContentsRuleListOkItem {
            element_str: text.as_bytes(),
        })?;
        fp.inc_repeat_count()
    };
    let mut text = String::new();
    let _ = write!(
        text,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><config major-version=\"{MAJOR_VERSION}\" \
         minor-version=\"{MINOR_VERSION}\" module=\"contents-rule-config\" release-module=\"LocalizationData\" \
         release-side=\"client\">"
    );
    element(&mut fp, &text)?;
    for (row, value) in DEF.iter().zip(values.0) {
        text.clear();
        // PDB: `ContentsRuleConfig::ConvPacketElement` (LobbyGate 0x8c20).
        let _ = match row.kind {
            Kind::Int { .. } => write!(text, "<option name='{}' value='{value}'/>", row.name),
            Kind::Bool { .. } => {
                write!(
                    text,
                    "<option name='{}' value='{}'/>",
                    row.name,
                    if value != 0 { "yes" } else { "no" }
                )
            }
        };
        element(&mut fp, &text)?;
    }
    element(&mut fp, "</config>")?;
    fp.pop_repeat_count()?;
    let mut list = Vec::new();
    push_fragment_packet(&mut list, &mut fp)?;
    Ok(list.into())
}

/// PDB: the globals `ContentsRuleConfig::ConfigReloadCount`,
/// `ConfigLastReloadTime` and `ListPacket`. Each shard has a copy.
#[derive(Clone, Debug, Default)]
pub(crate) struct ContentsRuleConfig {
    /// PDB: `ContentsRuleConfig::ConfigReloadCount` (LobbyGate 0x93f90).
    pub(crate) config_reload_count: i32,
    /// PDB: `ContentsRuleConfig::ConfigLastReloadTime` (LobbyGate 0x93f98), in ms from the daemon start.
    pub(crate) config_last_reload_time: i64,
    /// PDB: `ContentsRuleConfig::ListPacket`. A frame list, made once at load.
    pub(crate) list_packet: Option<Arc<[u8]>>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
mod tests {
    use super::*;
    use crate::frame_list::tests::concat;
    use contract::Reader;

    #[test]
    fn load_contents_rule_config_defaults() {
        let v = load_contents_rule_config("<config></config>").unwrap();
        assert_eq!(v.0, [123, 0, 1, 0, 0, 0, 0, 0, 0, 0, 6, 50, 0]);
    }

    #[test]
    fn load_contents_rule_config_values() {
        let text = r#"<config><option name="dummy-data" value="7"/>
            <option value='yes' name='enable-fish-system' /><option name="other" value="x"/></config>"#;
        let v = load_contents_rule_config(text).unwrap();
        assert_eq!(v.0[0], 7);
        assert_eq!(v.0[3], 1);
    }

    #[test]
    fn load_contents_rule_config_boundary() {
        let text = r#"<option name="account-exp-quota-reset-time" value="24"/>"#;
        assert_eq!(
            load_contents_rule_config(text),
            Err(ContentsRuleConfigError::Boundary("account-exp-quota-reset-time"))
        );
        let text = r#"<option name="dummy-data" value="abc"/>"#;
        assert_eq!(
            load_contents_rule_config(text),
            Err(ContentsRuleConfigError::BadValue("dummy-data"))
        );
        assert_eq!(
            load_contents_rule_config("<option name='dummy-data'"),
            Err(ContentsRuleConfigError::Load)
        );
    }

    #[test]
    fn make_list_packet_default() {
        let list = make_list_packet(&ContentsRuleValues::default(), 3).unwrap();
        let (cmd, payload) = concat(&list);
        assert_eq!(cmd, 0x6B);
        let mut r = Reader::new(&payload);
        assert_eq!((r.i16().unwrap(), r.i16().unwrap(), r.i32().unwrap()), (65, 0, 3));
        assert_eq!(r.i16().unwrap(), 15);
        assert!(
            r.blob()
                .unwrap()
                .starts_with(b"<?xml version=\"1.0\" encoding=\"utf-8\"?><config major-version=\"65\"")
        );
        assert_eq!(r.blob().unwrap(), b"<option name='dummy-data' value='123'/>");
        assert_eq!(
            r.blob().unwrap(),
            b"<option name='use-time-based-play-schedule' value='no'/>"
        );
        assert_eq!(
            r.blob().unwrap(),
            b"<option name='enable-play-warrior' value='yes'/>"
        );
        for _ in 0..10 {
            r.blob().unwrap();
        }
        assert_eq!(r.blob().unwrap(), b"</config>");
        assert_eq!(r.remaining(), 0);
    }
}
