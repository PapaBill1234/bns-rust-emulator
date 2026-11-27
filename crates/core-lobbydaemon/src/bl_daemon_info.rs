//! `BLDaemonInfo.cpp`: the daemon list (lobby gates, game daemons, info gates) from the XML files.
//!
//! The core does no file IO. The host reads the file and gives the bytes and the file name.
//! The callers (`LobbyDaemon::initNetwork`, the game daemon hello and the info gate packet handlers) are not
//! ported yet. They use [`BLDaemonInfoTable::load_table`] and [`BLDaemonInfoTable::find`].

use std::collections::BTreeMap;

use bloodlib::xml_reader::{XmlDoc, XmlElement};
use shared::string_util::{wcsieq, wtoi};

/// PDB: `BLDaemonKind`. The values of [`BLDaemonId::kind`].
// LIFT: the PDB enum is an `int` field. The constants keep the values.
pub mod bl_daemon_kind {
    /// PDB: `BLDAEMONKIND_INVALID`.
    pub const INVALID: i32 = 0;
    /// PDB: `BLDAEMONKIND_GAMED`.
    pub const GAMED: i32 = 1;
    /// PDB: `BLDAEMONKIND_CACHED`.
    pub const CACHED: i32 = 2;
    /// PDB: `BLDAEMONKIND_LOBBY_GATE`.
    pub const LOBBY_GATE: i32 = 3;
    /// PDB: `BLDAEMONKIND_INFO_GATE`.
    pub const INFO_GATE: i32 = 4;
    /// PDB: `BLDAEMONKIND_MOBILE_GATE`.
    pub const MOBILE_GATE: i32 = 5;
}

/// PDB: `BLDaemonID`. The order is the order of `BLDaemonID::operator<`: the kind, then the wid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BLDaemonId {
    /// PDB: `BLDaemonID::kind`. See [`bl_daemon_kind`].
    pub kind: i32,
    /// PDB: `BLDaemonID::wid`.
    pub wid: i16,
}

/// PDB: `BLDaemonInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BLDaemonInfo {
    /// PDB: `BLDaemonInfo::id`.
    pub id: BLDaemonId,
    /// PDB: `BLDaemonInfo::internal_ipv4`. The value of `inet_addr`: the first octet is the low byte.
    pub internal_ipv4: u32,
    /// PDB: `BLDaemonInfo::ind.gamed.internal_port` (all union members are at offset 0).
    pub internal_port: u16,
}

/// PDB: `BLDaemonInfoTable`.
///
/// PDB: `BLDaemonInfoTable::BLDaemonInfoTable` (LobbyDaemon 0x403c0) is `Default`: an empty table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BLDaemonInfoTable {
    /// PDB: `BLDaemonInfoTable::_daemons`.
    daemons: BTreeMap<BLDaemonId, BLDaemonInfo>,
}

/// PDB: `Network::GetAddress`.
// ❓ The body of `Network::GetAddress` is in BloodLib and is not lifted. The port reads 4 decimal parts as
// `inet_addr` does. Other text gives 0xFFFFFFFF (`INADDR_NONE`), as a failed `inet_addr`.
fn get_address(text: &str) -> u32 {
    text.trim()
        .parse::<std::net::Ipv4Addr>()
        .map_or(u32::MAX, |a| u32::from_le_bytes(a.octets()))
}

// LIFT: inlined five times in `BLDaemonInfoTable::load` (LobbyDaemon 0x40510), one copy for each element kind.
/// Reads one daemon element. Gives `None` when an attribute is missing or empty.
fn read_daemon_element(elem: &XmlElement<'_>, kind: i32) -> Option<BLDaemonInfo> {
    let (Some(wid), Some(ip_address), Some(internal_port)) = (
        elem.attribute_non_empty("wid"),
        elem.attribute_non_empty("ip-address"),
        elem.attribute_non_empty("internal-port"),
    ) else {
        tracing::error!(
            line = elem.line_number(),
            "[daemon-list], load exception;invalid attribute value"
        );
        return None;
    };
    // PARITY: the C++ casts the `_wtoi` result to `short` and `unsigned short`. A value out of range wraps.
    let wid = wtoi(wid).to_le_bytes();
    let port = wtoi(internal_port).to_le_bytes();
    Some(BLDaemonInfo {
        id: BLDaemonId {
            kind,
            wid: i16::from_le_bytes([wid[0], wid[1]]),
        },
        internal_ipv4: get_address(ip_address),
        internal_port: u16::from_le_bytes([port[0], port[1]]),
    })
}

impl BLDaemonInfoTable {
    /// PDB: `BLDaemonInfoTable::load` (LobbyDaemon 0x40510).
    ///
    /// `xml` is the file name (for the logs). `buffer` is the content of the file. Gives `None` on a fail.
    // LIFT: the branches "module missing", "create xmlreader fail", "xmlreader version mismatch" and
    // "init xmlreader fail" cannot occur. The reader is in `bloodlib`, not in `XmlReader_sv64.dll`.
    #[must_use]
    pub fn load(xml: &str, buffer: &[u8]) -> Option<Vec<BLDaemonInfo>> {
        if xml.is_empty() {
            tracing::error!(xml, "[daemon-list], load fail;invalid parameter");
            return None;
        }
        let Ok(doc) = XmlDoc::read_bytes(buffer) else {
            tracing::error!(xml, "[daemon-list], load fail;read xml fail");
            return None;
        };
        let mut out = Vec::new();
        if let Some(root) = doc.root().filter(|r| r.child_element_count() > 0) {
            for elem in root.child_elements() {
                let name = elem.name();
                let kind = if wcsieq(name, "cached") {
                    bl_daemon_kind::CACHED
                } else if wcsieq(name, "gamed") {
                    bl_daemon_kind::GAMED
                } else if wcsieq(name, "lobby-gate") {
                    bl_daemon_kind::LOBBY_GATE
                } else if wcsieq(name, "infogate") {
                    bl_daemon_kind::INFO_GATE
                } else if wcsieq(name, "mobile-gate") {
                    bl_daemon_kind::MOBILE_GATE
                } else {
                    tracing::error!(
                        element = name,
                        line = elem.line_number(),
                        "[daemon-list], load exception;unknown element"
                    );
                    continue;
                };
                out.extend(read_daemon_element(&elem, kind));
            }
            if out.len() < root.child_element_count() {
                tracing::error!("[daemon-list], shrink output...");
            }
        }
        tracing::info!(count = out.len(), xml, "[daemon-list], load xml ok");
        Some(out)
    }

    /// PDB: `BLDaemonInfoTable::add` (LobbyDaemon 0x40e30). Fails when the id is in the table.
    // LIFT: the "[daemon-list], add fail; invalid parameter" branch (null input) cannot occur.
    pub fn add(&mut self, daemon: BLDaemonInfo) -> bool {
        let std::collections::btree_map::Entry::Vacant(e) = self.daemons.entry(daemon.id) else {
            tracing::error!(
                kind = daemon.id.kind,
                wid = daemon.id.wid,
                "[daemon-list], add fail"
            );
            return false;
        };
        e.insert(daemon);
        tracing::debug!(
            kind = daemon.id.kind,
            wid = daemon.id.wid,
            "[daemon-list], add ok"
        );
        true
    }

    /// PDB: `BLDaemonInfoTable::Load` (LobbyDaemon 0x40f30). Adds the daemons of one file.
    ///
    /// A duplicate id is an error in the log. The first entry stays.
    pub fn load_table(&mut self, xml: &str, buffer: &[u8]) -> bool {
        let Some(loaded) = Self::load(xml, buffer) else {
            tracing::error!("[daemon-list], load fail; load xml fail");
            return false;
        };
        for info in loaded {
            if !self.add(info) {
                tracing::error!(
                    kind = info.id.kind,
                    wid = info.id.wid,
                    "[daemon-list], load exception; add daemon-info fail; daemon info duplicated"
                );
            }
        }
        tracing::info!(final_count = self.daemons.len(), xml, "[daemon-list], load ok");
        true
    }

    /// PDB: `BLDaemonInfoTable::Update` (LobbyDaemon 0x41090). Changes the known daemons and adds the new ones.
    ///
    /// BUG(fixed): 0x41090: the C++ does not free the loaded entry when the id is in the table, or when `add`
    /// fails. Fix: no raw allocation exists. Client sees: same.
    pub fn update(&mut self, xml: &str, buffer: &[u8]) {
        let Some(loaded) = Self::load(xml, buffer) else {
            tracing::error!("[daemon-list], update fail; load xml fail");
            return;
        };
        for info in loaded {
            if let Some(found) = self.daemons.get_mut(&info.id) {
                if *found != info {
                    *found = info;
                    tracing::info!(kind = info.id.kind, wid = info.id.wid, "[daemon-list], update");
                }
            } else if self.add(info) {
                tracing::info!(kind = info.id.kind, wid = info.id.wid, "[daemon-list], add");
            }
        }
    }

    /// PDB: `BLDaemonInfoTable::Find` (LobbyDaemon 0x41210).
    #[must_use]
    pub fn find(&self, id: &BLDaemonId) -> Option<&BLDaemonInfo> {
        self.daemons.get(id)
    }

    /// PDB: `BLDaemonInfoTable::Clear` (LobbyDaemon 0x412d0). Removes all daemons.
    pub fn clear(&mut self) {
        self.daemons.clear();
    }

    /// The number of daemons. PDB: `BLDaemonInfoTable::_daemons.size()` (read in `Load`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.daemons.len()
    }

    /// True when the table has no daemon.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.daemons.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"<?xml version="1.0"?>
<daemon-list>
  <lobby-gate wid="11" ip-address="10.0.0.1" internal-port="10900"/>
  <GAMED wid="1101" ip-address="10.0.0.2" internal-port="11000"/>
  <cached wid="5" ip-address="10.0.0.3" internal-port="12000"/>
  <infogate wid="7" ip-address="10.0.0.4" internal-port="13000"/>
  <mobile-gate wid="8" ip-address="10.0.0.5" internal-port="14000"/>
</daemon-list>"#;

    fn id(kind: i32, wid: i16) -> BLDaemonId {
        BLDaemonId { kind, wid }
    }

    fn info(kind: i32, wid: i16, ip: [u8; 4], port: u16) -> BLDaemonInfo {
        BLDaemonInfo {
            id: id(kind, wid),
            internal_ipv4: u32::from_le_bytes(ip),
            internal_port: port,
        }
    }

    #[test]
    fn load_reads_each_kind() {
        let out = BLDaemonInfoTable::load("list.xml", LIST.as_bytes());
        assert_eq!(
            out,
            Some(vec![
                info(bl_daemon_kind::LOBBY_GATE, 11, [10, 0, 0, 1], 10900),
                info(bl_daemon_kind::GAMED, 1101, [10, 0, 0, 2], 11000),
                info(bl_daemon_kind::CACHED, 5, [10, 0, 0, 3], 12000),
                info(bl_daemon_kind::INFO_GATE, 7, [10, 0, 0, 4], 13000),
                info(bl_daemon_kind::MOBILE_GATE, 8, [10, 0, 0, 5], 14000),
            ])
        );
    }

    #[test]
    fn load_empty_name_fails() {
        assert_eq!(BLDaemonInfoTable::load("", LIST.as_bytes()), None);
    }

    #[test]
    fn load_bad_xml_fails() {
        assert_eq!(BLDaemonInfoTable::load("list.xml", b"<daemon-list>"), None);
    }

    #[test]
    fn load_empty_root_gives_no_daemon() {
        assert_eq!(
            BLDaemonInfoTable::load("list.xml", b"<daemon-list/>"),
            Some(vec![])
        );
    }

    #[test]
    fn load_skips_unknown_and_bad_elements() {
        let xml = r#"<l>
  <other wid="1" ip-address="10.0.0.1" internal-port="1"/>
  <gamed wid="" ip-address="10.0.0.1" internal-port="1"/>
  <gamed wid="2" internal-port="1"/>
  <gamed wid="3" ip-address="10.0.0.1"/>
  <gamed wid="70000" ip-address="host" internal-port="70000"/>
</l>"#;
        // The last element: the wid and the port wrap as the C++ casts do. A bad address gives INADDR_NONE.
        assert_eq!(
            BLDaemonInfoTable::load("list.xml", xml.as_bytes()),
            Some(vec![BLDaemonInfo {
                id: id(bl_daemon_kind::GAMED, 4464),
                internal_ipv4: u32::MAX,
                internal_port: 4464,
            }])
        );
    }

    #[test]
    fn add_refuses_duplicate() {
        let mut t = BLDaemonInfoTable::default();
        assert!(t.add(info(1, 5, [1, 2, 3, 4], 9)));
        assert!(!t.add(info(1, 5, [5, 6, 7, 8], 9)));
        assert_eq!(t.find(&id(1, 5)), Some(&info(1, 5, [1, 2, 3, 4], 9)));
        assert!(t.add(info(2, 5, [1, 2, 3, 4], 9)));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn load_table_adds_and_keeps_first_duplicate() {
        let mut t = BLDaemonInfoTable::default();
        assert!(t.load_table("list.xml", LIST.as_bytes()));
        assert_eq!(t.len(), 5);
        let dup = r#"<l><gamed wid="1101" ip-address="9.9.9.9" internal-port="1"/></l>"#;
        assert!(t.load_table("dup.xml", dup.as_bytes()));
        assert_eq!(t.len(), 5);
        assert_eq!(
            t.find(&id(bl_daemon_kind::GAMED, 1101)),
            Some(&info(bl_daemon_kind::GAMED, 1101, [10, 0, 0, 2], 11000))
        );
        assert!(!t.load_table("", LIST.as_bytes()));
    }

    #[test]
    fn find_misses_unknown_id() {
        let mut t = BLDaemonInfoTable::default();
        assert!(t.load_table("list.xml", LIST.as_bytes()));
        assert_eq!(t.find(&id(bl_daemon_kind::GAMED, 11)), None);
        assert_eq!(t.find(&id(bl_daemon_kind::INVALID, 0)), None);
    }

    #[test]
    fn update_changes_and_adds() {
        let mut t = BLDaemonInfoTable::default();
        assert!(t.load_table("list.xml", LIST.as_bytes()));
        let xml = r#"<l>
  <lobby-gate wid="11" ip-address="10.0.0.1" internal-port="10900"/>
  <gamed wid="1101" ip-address="10.0.0.9" internal-port="11001"/>
  <gamed wid="1102" ip-address="10.0.0.10" internal-port="11000"/>
</l>"#;
        t.update("new.xml", xml.as_bytes());
        assert_eq!(t.len(), 6);
        assert_eq!(
            t.find(&id(bl_daemon_kind::GAMED, 1101)),
            Some(&info(bl_daemon_kind::GAMED, 1101, [10, 0, 0, 9], 11001))
        );
        assert_eq!(
            t.find(&id(bl_daemon_kind::GAMED, 1102)),
            Some(&info(bl_daemon_kind::GAMED, 1102, [10, 0, 0, 10], 11000))
        );
        // A bad file changes nothing.
        t.update("bad.xml", b"<l>");
        assert_eq!(t.len(), 6);
    }

    #[test]
    fn clear_removes_all() {
        let mut t = BLDaemonInfoTable::default();
        assert!(t.load_table("list.xml", LIST.as_bytes()));
        t.clear();
        assert!(t.is_empty());
    }
}
