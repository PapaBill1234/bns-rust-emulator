//! `ContentsRuleConfigDefinition.cpp`: the contents rule config and its list packet.
//!
//! The file reader is `shared::contents_rule_config_definition` with the [`LOBBY_GATE`] tables. This module
//! makes the list packet and keeps the reload globals.

use std::sync::Arc;

use proto::client::{ClientDialect, ContentsRuleOption, ContentsRuleValue, EncodeError, ServerMsg};
use shared::contents_rule_config_definition::{self as rule, LOBBY_GATE};

/// PDB: `CONTENTS_RULE_CONFIG_FILENAME`. The host reads this file for
/// [`crate::Job::LoadContentsRuleConfig`].
pub const CONTENTS_RULE_CONFIG_FILENAME: &str = LOBBY_GATE.file_name;

/// PDB: `ContentsRuleConfig::MakeListPacket` (LobbyGate 0x8800).
///
/// Gives the frame list of the contents rule list for one client dialect.
/// The core gives the options (PDB: `ContentsRuleConfig::_Def` and the
/// values); the dialect writes the packet and the XML text.
pub(crate) fn make_list_packet(
    dialect: &dyn ClientDialect,
    config: &rule::ContentsRuleConfig,
    config_reload_count: i32,
) -> Result<Arc<[u8]>, EncodeError> {
    let options: Vec<ContentsRuleOption<'_>> = config
        .spec()
        .def
        .iter()
        .zip(config.values())
        .map(|(def, value)| ContentsRuleOption {
            name: def.name,
            value: match *value {
                rule::ContentsRuleValue::Int(v) => ContentsRuleValue::Int(v),
                // PDB: `ContentsRuleConfig::ConvPacketElement` (LobbyGate 0x8c20): not 0 = `yes`.
                rule::ContentsRuleValue::Bool(v) => ContentsRuleValue::Bool(v),
            },
        })
        .collect();
    let mut list = Vec::new();
    dialect.encode(
        &ServerMsg::ContentsRuleListOk {
            config_reload_count,
            options: &options,
        },
        &mut list,
    )?;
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
    use crate::tests::concat;
    use contract::Reader;
    use proto::client::{DialectId, dialect};

    #[test]
    fn make_list_packet_default() {
        let config =
            rule::ContentsRuleConfig::load_contents_rule_config(LOBBY_GATE, &LOBBY_GATE.default_text())
                .unwrap();
        let list = make_list_packet(dialect(DialectId::R2019), &config, 3).unwrap();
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
