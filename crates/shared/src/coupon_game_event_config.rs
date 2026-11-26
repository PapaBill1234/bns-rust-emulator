//! `CouponGameEventConfig.cpp`: the game event list of the coupon daemons.
//!
//! File: `game-event.config.xml` in the config path. The host reads the file.
//! The parse function here takes the text.
//!
//! ```xml
//! <game-event-list>
//!   <gamed>
//!     <event id='10001' name='LevelUp15' type='2' enable='true'/>
//!   </gamed>
//! </game-event-list>
//! ```

use std::collections::BTreeMap;

use bloodlib::xml_reader::XmlDoc;

use crate::error::ConfigError;
use crate::string_util::{wcsieq, wtoi};

/// PDB: `GameEventConfig::Load` (SmartCouponDaemon 0x3430) file name.
pub const GAME_EVENT_CONFIG_FILE: &str = "game-event.config.xml";

/// The longest event name. C++: `wchar_t name[260]` with the end mark.
pub const GAME_EVENT_NAME_MAX: usize = 259;

/// PDB: `SmartCouponDaemonType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SmartCouponDaemonType {
    /// PDB: `SMARTCOUPON_DAEMON_TYPE_NONE`.
    None = 0,
    /// PDB: `SMARTCOUPON_DAEMON_TYPE_GAME`.
    Game = 1,
}

impl SmartCouponDaemonType {
    /// PDB: `SmartCouponDaemonTypeDesc`. The XML element name of each type.
    pub const DESC: [&'static str; 2] = ["none", "gamed"];

    /// The type for a wire value. `None` for a value that the table does not have.
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Game),
            _ => None,
        }
    }

    /// PDB: `SmartCouponDaemonTypeDesc[type]`.
    #[must_use]
    pub const fn desc(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Game => "gamed",
        }
    }

    /// Finds the type for an XML element name. Case does not matter.
    #[must_use]
    pub fn from_desc(name: &str) -> Option<Self> {
        if wcsieq(name, Self::None.desc()) {
            Some(Self::None)
        } else if wcsieq(name, Self::Game.desc()) {
            Some(Self::Game)
        } else {
            None
        }
    }
}

/// PDB: `GameEventConfig::GameEventInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameEventInfo {
    /// The game event id (`id`).
    pub id: i32,
    /// The event name (`name`). At most [`GAME_EVENT_NAME_MAX`] characters.
    pub name: String,
    /// The event type (`type`).
    pub event_type: i8,
    /// False: the event is off (`enable`).
    pub enable: bool,
    /// The daemon type that can send this event.
    pub daemon_type: SmartCouponDaemonType,
}

/// PDB: `GameEventConfig`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameEventConfig {
    // LIFT: the C++ map type is a BloodLib hash map. The order of `Dump` is by id here.
    game_event_list: BTreeMap<i32, GameEventInfo>,
}

impl GameEventConfig {
    /// PDB: `GameEventConfig::GameEventConfig` (SmartCouponDaemon 0x2a40).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the game event list and merges it into `self`.
    ///
    /// PDB: `GameEventConfig::SetupGameEventListFromXml` (SmartCouponDaemon 0x2c80).
    ///
    /// - An event with a known id gets the new name, type, daemon type and enable flag.
    /// - An event with a new id is added.
    /// - An event that is no longer in the file stays (as the C++ does).
    /// - A bad element is logged and skipped. Only empty text or bad XML is an error.
    // BUG(fixed): 0x2c80: the reader, the document and the DLL handle leak on each
    // return path. Fix: the Rust reader has no handles. Client sees: same.
    pub fn setup_game_event_list_from_xml(&mut self, text: &str) -> Result<(), ConfigError> {
        if text.trim().is_empty() {
            tracing::error!("[game-event-cfg], setup game event list fail, invalid xmlfile");
            return Err(ConfigError::Empty);
        }
        let doc = XmlDoc::read(text).inspect_err(|e| {
            tracing::error!(error = %e, "[game-event-cfg], setup game event list fail, read xml file fail");
        })?;
        for group in doc.root().into_iter().flat_map(|root| root.child_elements()) {
            // The C++ accepts only table index 1 (`gamed`).
            let daemon_type = match SmartCouponDaemonType::from_desc(group.name()) {
                Some(t @ SmartCouponDaemonType::Game) => t,
                _ => {
                    tracing::error!(
                        element = group.name(),
                        line = group.line_number(),
                        "[game-event-cfg], setup game-event-list exception, unknown element"
                    );
                    continue;
                }
            };
            for event in group.child_elements().filter(|n| wcsieq(n.name(), "event")) {
                let (Some(id), Some(name), Some(event_type), Some(enable)) = (
                    event.attribute_non_empty("id"),
                    event.attribute_non_empty("name"),
                    event.attribute_non_empty("type"),
                    event.attribute_non_empty("enable"),
                ) else {
                    tracing::error!(
                        line = event.line_number(),
                        "[game-event-cfg], setup game-event-list exception, invalid attribute value"
                    );
                    continue;
                };
                let info = GameEventInfo {
                    id: wtoi(id),
                    name: name.chars().take(GAME_EVENT_NAME_MAX).collect(),
                    // C++: `(char)_wtoi(type)`. The cast keeps the low 8 bits.
                    event_type: wtoi(event_type).to_le_bytes()[0] as i8,
                    enable: wcsieq(enable, "true"),
                    daemon_type,
                };
                match self.game_event_list.get_mut(&info.id) {
                    Some(old) => *old = info,
                    None => {
                        let _ = self.add_game_event_info(info);
                    }
                }
            }
        }
        Ok(())
    }

    /// PDB: `GameEventConfig::addGameEventInfo` (SmartCouponDaemon 0x3260).
    /// Returns false when the id exists.
    pub fn add_game_event_info(&mut self, info: GameEventInfo) -> bool {
        if self.game_event_list.contains_key(&info.id) {
            tracing::error!(
                event_id = info.id,
                event_name = %info.name,
                "[game-event-cfg], register game-event-info fail; already exists"
            );
            return false;
        }
        self.game_event_list.insert(info.id, info);
        true
    }

    /// PDB: `GameEventConfig::FindGameEventInfo` (SmartCouponDaemon 0x3390).
    #[must_use]
    pub fn find_game_event_info(&self, id: i32) -> Option<&GameEventInfo> {
        self.game_event_list.get(&id)
    }

    /// The number of events.
    #[must_use]
    pub fn len(&self) -> usize {
        self.game_event_list.len()
    }

    /// True when there is no event.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.game_event_list.is_empty()
    }

    /// Writes one log line for each event.
    /// PDB: `GameEventConfig::Dump` (SmartCouponDaemon 0x3580).
    pub fn dump(&self) {
        for info in self.game_event_list.values() {
            tracing::info!(
                daemon = info.daemon_type.desc(),
                daemon_type = info.daemon_type as u8,
                id = info.id,
                name = %info.name,
                r#type = info.event_type,
                enable = info.enable,
                "[game-event-cfg]"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version='1.0' encoding='UTF-8'?>\r\n<game-event-list>\r\n  <gamed>\r\n    \
        <event id='10001' name='LevelUp15' type='2' enable='true'/>\r\n    \
        <event id='10002' name='Login' type='1' enable='FALSE'/>\r\n  </gamed>\r\n</game-event-list>\r\n";

    #[test]
    fn setup_game_event_list_from_xml_sample() {
        let mut cfg = GameEventConfig::new();
        cfg.setup_game_event_list_from_xml(SAMPLE).unwrap();
        assert_eq!(cfg.len(), 2);
        assert_eq!(
            cfg.find_game_event_info(10001),
            Some(&GameEventInfo {
                id: 10001,
                name: "LevelUp15".into(),
                event_type: 2,
                enable: true,
                daemon_type: SmartCouponDaemonType::Game,
            })
        );
        assert!(!cfg.find_game_event_info(10002).unwrap().enable);
        assert!(cfg.find_game_event_info(1).is_none());
        cfg.dump();
    }

    #[test]
    fn setup_game_event_list_from_xml_empty_text() {
        let mut cfg = GameEventConfig::new();
        assert_eq!(cfg.setup_game_event_list_from_xml(""), Err(ConfigError::Empty));
        assert!(matches!(
            cfg.setup_game_event_list_from_xml("<a>"),
            Err(ConfigError::BloodLib(_))
        ));
        assert!(cfg.is_empty());
    }

    #[test]
    fn setup_game_event_list_from_xml_unknown_element_is_skipped() {
        let mut cfg = GameEventConfig::new();
        cfg.setup_game_event_list_from_xml(
            "<l><lobbyd><event id='1' name='a' type='1' enable='true'/></lobbyd>\
             <none><event id='2' name='b' type='1' enable='true'/></none>\
             <GAMED><EVENT id='3' name='c' type='1' enable='true'/><other id='4'/></GAMED></l>",
        )
        .unwrap();
        assert_eq!(cfg.len(), 1);
        assert!(cfg.find_game_event_info(3).is_some());
    }

    #[test]
    fn setup_game_event_list_from_xml_invalid_attribute_is_skipped() {
        let mut cfg = GameEventConfig::new();
        cfg.setup_game_event_list_from_xml(
            "<l><gamed><event id='1' name='a' type='1'/><event id='2' name='' type='1' enable='true'/>\
             <event id='3' name='c' type='300' enable='yes'/></gamed></l>",
        )
        .unwrap();
        assert_eq!(cfg.len(), 1);
        let info = cfg.find_game_event_info(3).unwrap();
        assert_eq!(info.event_type, 44);
        assert!(!info.enable);
    }

    #[test]
    fn setup_game_event_list_from_xml_reload_updates_and_keeps() {
        let mut cfg = GameEventConfig::new();
        cfg.setup_game_event_list_from_xml(SAMPLE).unwrap();
        cfg.setup_game_event_list_from_xml(
            "<l><gamed><event id='10001' name='LevelUp20' type='3' enable='false'/>\
             <event id='10003' name='New' type='1' enable='true'/></gamed></l>",
        )
        .unwrap();
        assert_eq!(cfg.len(), 3);
        let info = cfg.find_game_event_info(10001).unwrap();
        assert_eq!(
            (info.name.as_str(), info.event_type, info.enable),
            ("LevelUp20", 3, false)
        );
        assert!(cfg.find_game_event_info(10002).is_some());
    }

    #[test]
    fn add_game_event_info_duplicate() {
        let mut cfg = GameEventConfig::new();
        let info = GameEventInfo {
            id: 5,
            name: "x".into(),
            event_type: 1,
            enable: true,
            daemon_type: SmartCouponDaemonType::Game,
        };
        assert!(cfg.add_game_event_info(info.clone()));
        assert!(!cfg.add_game_event_info(info));
    }

    #[test]
    fn smart_coupon_daemon_type_desc() {
        assert_eq!(
            SmartCouponDaemonType::from_desc("GameD"),
            Some(SmartCouponDaemonType::Game)
        );
        assert_eq!(SmartCouponDaemonType::from_desc("x"), None);
        assert_eq!(
            SmartCouponDaemonType::from_u8(1),
            Some(SmartCouponDaemonType::Game)
        );
        assert_eq!(SmartCouponDaemonType::from_u8(2), None);
        assert_eq!(SmartCouponDaemonType::DESC[1], SmartCouponDaemonType::Game.desc());
    }
}
