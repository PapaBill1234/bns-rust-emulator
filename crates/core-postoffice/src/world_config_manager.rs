//! The world list. C++ source: `WorldConfigManager.cpp`, `WorldConfig.h`.
//!
//! The file is `gamed-list.config.xml`:
//!
//! ```xml
//! <gamed-list>
//!     <gamed wid='1020' ip-address='10.0.0.2' internal-port='20100'/>
//! </gamed-list>
//! ```
//!
//! | C++ step | Port |
//! | --- | --- |
//! | `initConfigManager`, `createWorldConfigFile` (file I/O) | the host (`bin/postoffice.rs`) |
//! | `loadWorldConfigFile` (xmlreader DLL), `setupWorldConfigList` | `load_world_config` (pure) |
//! | `updateWorldList`, `CheckWorldConfig` | `WorldConfigManager` in the core |

use std::collections::BTreeMap;

use thiserror::Error;
use tracing::{debug, error};

use crate::cached_watchdog::{ARRAY_SIZE, WID_BUCKETS};

/// The file name. PDB: the name in `WorldConfigManager::setWorldConfigFilePath` (0xe560).
pub const WORLD_CONFIG_FILE: &str = "gamed-list.config.xml";

/// One world. PDB: `WorldConfig`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldConfig {
    /// PDB: `_wid`.
    pub wid: u16,
    /// PDB: `_ipAddress`. The value of `inet_addr`: the first octet is the low byte.
    pub ip_address: u32,
    /// PDB: `_port`.
    pub internal_port: u16,
}

/// Why the world list text is refused. Each value is one error log of `setupWorldConfigList`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorldConfigError {
    /// The text is not XML that the parser can read.
    #[error("failed to read world config xml file: {0}")]
    Xml(&'static str),
    /// The document has no root element.
    #[error("root element is nothing")]
    NoRoot,
    /// A child of the root is not `gamed`.
    #[error("unknown element, elementName:{0}")]
    UnknownElement(String),
    /// An attribute is missing.
    #[error("invalid attribute; attribute string is null: {0}")]
    AttributeNull(&'static str),
    /// An attribute is empty.
    #[error("invalid attribute; string length is zero: {0}")]
    AttributeEmpty(&'static str),
    /// The wid, the address or the port is 0.
    #[error("invalid world config, wid:{wid}, ipAddress:{ip_address}, port:{port}")]
    Invalid {
        /// The wid.
        wid: u16,
        /// The `inet_addr` value.
        ip_address: u32,
        /// The port.
        port: u16,
    },
    /// Two entries have the same wid.
    #[error("failed to add world config, wid:{0}")]
    Duplicate(u16),
}

/// One element of the document: name, attribute text and children.
struct Element<'a> {
    name: &'a str,
    attrs: &'a str,
    children: Vec<Element<'a>>,
}

/// Reads the elements of the XML text. It skips the declaration, comments, text and CDATA.
// LIFT: no C++ source. The C++ uses the xmlreader DLL (`XmlReader::Read`). This small parser reads
// only the parts that `setupWorldConfigList` needs.
fn parse_elements(xml: &str) -> Result<Vec<Element<'_>>, WorldConfigError> {
    let mut stack: Vec<Element<'_>> = vec![Element {
        name: "",
        attrs: "",
        children: Vec::new(),
    }];
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt..];
        if let Some(body) = rest.strip_prefix("<!--") {
            let end = body
                .find("-->")
                .ok_or(WorldConfigError::Xml("comment has no end"))?;
            rest = &body[end + 3..];
            continue;
        }
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body
                .find("]]>")
                .ok_or(WorldConfigError::Xml("cdata has no end"))?;
            rest = &body[end + 3..];
            continue;
        }
        let end = tag_end(rest).ok_or(WorldConfigError::Xml("tag has no end"))?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            let open = stack.pop().filter(|_| !stack.is_empty());
            let Some(open) = open.filter(|e| e.name == name.trim()) else {
                return Err(WorldConfigError::Xml("end tag does not match"));
            };
            if let Some(parent) = stack.last_mut() {
                parent.children.push(open);
            }
            continue;
        }
        let (tag, empty) = match tag.strip_suffix('/') {
            Some(t) => (t, true),
            None => (tag, false),
        };
        let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
        let (name, attrs) = tag.split_at(name_end);
        if name.is_empty() {
            return Err(WorldConfigError::Xml("element has no name"));
        }
        let element = Element {
            name,
            attrs,
            children: Vec::new(),
        };
        if empty {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(element);
            }
        } else {
            stack.push(element);
        }
    }
    if stack.len() != 1 {
        return Err(WorldConfigError::Xml("element has no end tag"));
    }
    let document = stack.pop().map(|d| d.children).unwrap_or_default();
    if document.len() > 1 {
        return Err(WorldConfigError::Xml("more than one root element"));
    }
    Ok(document)
}

/// The index of the `>` that ends the tag at the start of `text`. A quoted `>` does not count.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices().skip(1) {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// The value of an attribute. `None` when it is not there (the C++ `Attribute` gives null).
fn attribute<'a>(attrs: &'a str, name: &str) -> Result<Option<&'a str>, WorldConfigError> {
    let mut rest = attrs;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '\'' || *c == '"') else {
            return Err(WorldConfigError::Xml("attribute value has no quote"));
        };
        let Some(end) = after[1..].find(quote) else {
            return Err(WorldConfigError::Xml("attribute value has no end quote"));
        };
        if key == name {
            return Ok(Some(&after[1..=end]));
        }
        rest = &after[end + 2..];
    }
    Ok(None)
}

/// The MSVC `_wtoi`: spaces, a sign and the leading digits. Out of range gives
/// `INT_MAX` or `INT_MIN`.
// LIFT: no PDB name. The C++ calls the CRT `_wtoi` (0xe8c0).
fn wtoi(text: &str) -> i32 {
    let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut value: i64 = 0;
    for b in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(b - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
}

/// The low 16 bits. The C++ casts the `int` to `unsigned short`.
fn low_u16(value: i32) -> u16 {
    (value.cast_unsigned() & 0xFFFF) as u16
}

/// The Winsock `inet_addr`: one to four parts, each decimal, octal (`0`) or hex (`0x`).
/// The last part fills the bytes that are left. A bad text gives `INADDR_NONE` (0xFFFFFFFF).
// LIFT: no PDB name. The C++ calls the Winsock `inet_addr` (0xe8c0).
// ❓ The Winsock rules for trailing text and for a text of more than 30 bytes (the C++ buffer
// has 31 bytes) are not verified. The port refuses trailing text other than spaces.
fn inet_addr(text: &str) -> u32 {
    const INADDR_NONE: u32 = u32::MAX;
    let text = text.trim_end_matches(' ');
    let mut parts: Vec<u64> = Vec::new();
    for part in text.split('.') {
        let (digits, radix) = if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
            (hex, 16)
        } else if part.len() > 1 && part.starts_with('0') {
            (&part[1..], 8)
        } else {
            (part, 10)
        };
        if digits.is_empty() && radix != 16 {
            return INADDR_NONE;
        }
        let Ok(value) = u64::from_str_radix(if digits.is_empty() { "0" } else { digits }, radix) else {
            return INADDR_NONE;
        };
        parts.push(value);
    }
    let (last, head) = match parts.split_last() {
        Some(split) if parts.len() <= 4 => split,
        _ => return INADDR_NONE,
    };
    if head.iter().any(|&p| p > 0xFF) || *last >= 1u64 << (8 * (4 - head.len())) {
        return INADDR_NONE;
    }
    let mut host: u64 = *last;
    for (i, &p) in head.iter().enumerate() {
        host |= p << (24 - 8 * i);
    }
    // The value is in network order: the first octet is the low byte.
    u32::try_from(host).map_or(INADDR_NONE, u32::swap_bytes)
}

/// Reads the world list from the XML text. A pure function; the host reads the file.
///
/// PDB: `WorldConfigManager::setupWorldConfigList` (PostOfficeDaemon 0xe8c0).
/// PDB: `WorldConfigManager::loadWorldConfigFile` (0xe5f0) without the file read.
///
/// | Check | Error |
/// | --- | --- |
/// | no root element | `NoRoot` |
/// | a child of the root is not `gamed` (any case) | `UnknownElement` |
/// | `wid`, `ip-address` or `internal-port` is missing | `AttributeNull` |
/// | one of them is empty | `AttributeEmpty` |
/// | the value of one of them is 0 | `Invalid` |
/// | the wid is there two times | `Duplicate` |
///
/// The name of the root is not checked. The children of `gamed` are not read.
// ❓ The C++ `IsValid` check of each node is not known. The port has no such check.
// ❓ The xmlreader decodes entities (`&amp;`) in the values. The port does not.
pub fn load_world_config(xml: &str) -> Result<Vec<WorldConfig>, WorldConfigError> {
    let document = parse_elements(xml)?;
    let Some(root) = document.first() else {
        error!("[world-config], root element is nothing");
        return Err(WorldConfigError::NoRoot);
    };
    let mut worlds: BTreeMap<u16, WorldConfig> = BTreeMap::new();
    for element in &root.children {
        if !element.name.eq_ignore_ascii_case("gamed") {
            error!("[world-config], unknown element, elementName:{}", element.name);
            return Err(WorldConfigError::UnknownElement(element.name.to_owned()));
        }
        let mut values = [""; 3];
        for (value, name) in values.iter_mut().zip(["wid", "ip-address", "internal-port"]) {
            let Some(text) = attribute(element.attrs, name)? else {
                error!("[world-config], invalid attribute; attribute string is null, {name}");
                return Err(WorldConfigError::AttributeNull(name));
            };
            *value = text;
        }
        for (value, name) in values.iter().zip(["wid", "ip-address", "internal-port"]) {
            if value.is_empty() {
                error!("[world-config], invalid attribute; string length is zero, {name}");
                return Err(WorldConfigError::AttributeEmpty(name));
            }
        }
        let [wid_str, ip_str, port_str] = values;
        // The C++ casts the `int` to `unsigned short`: the low 16 bits.
        let config = WorldConfig {
            wid: low_u16(wtoi(wid_str)),
            ip_address: inet_addr(ip_str),
            internal_port: low_u16(wtoi(port_str)),
        };
        if config.wid == 0 || config.ip_address == 0 || config.internal_port == 0 {
            error!(
                "[world-config], invalid world config, wid:{}, ipAddress:{}, port:{}",
                config.wid,
                config.ip_address.cast_signed(),
                config.internal_port
            );
            return Err(WorldConfigError::Invalid {
                wid: config.wid,
                ip_address: config.ip_address,
                port: config.internal_port,
            });
        }
        if worlds.contains_key(&config.wid) {
            error!("[world-config], failed to add world config, wid:{}", config.wid);
            return Err(WorldConfigError::Duplicate(config.wid));
        }
        debug!(
            "[world-config], loaded world config, wid:{}, ipAddress:{}, port:{}",
            config.wid,
            address_string(config.ip_address),
            config.internal_port
        );
        worlds.insert(config.wid, config);
    }
    // The C++ `WorldConfigList` is a map by wid.
    Ok(worlds.into_values().collect())
}

/// The text of the sample file. The host writes it when there is no file.
///
/// PDB: `WorldConfigManager::writeSampleConfigFormat` (PostOfficeDaemon 0xef40). Each line is
/// one `writeConfigString` call.
#[must_use]
pub fn write_sample_config_format() -> String {
    [
        "<?xml version='1.0' encoding='UTF-8'?>\r\n",
        "<gamed-list>\r\n",
        "    <!-- <gamed wid='[world-id]' ip-address='[internal-IP]' internal-port='[internal-port]'/> -->\r\n",
        "</gamed-list>\r\n",
    ]
    .concat()
}

/// The dotted text of an `inet_addr` value. PDB: `Network::GetAddressStringW`.
fn address_string(ip_address: u32) -> std::net::Ipv4Addr {
    std::net::Ipv4Addr::from(ip_address.to_le_bytes())
}

/// PDB: `WorldConfigManager`. Each shard holds the full list.
#[derive(Debug, Default)]
pub(crate) struct WorldConfigManager {
    configs: BTreeMap<u16, WorldConfig>,
}

impl WorldConfigManager {
    /// PDB: `WorldConfigManager::updateWorldList` (PostOfficeDaemon 0xdb30). A known wid gets
    /// the new address and port. A new wid is added. A wid that is no more in the list stays.
    pub(crate) fn update_world_list(&mut self, worlds: &[WorldConfig]) -> bool {
        for world in worlds {
            let wid = world.wid;
            let bucket = wid / ARRAY_SIZE;
            let index = wid % ARRAY_SIZE;
            if bucket >= WID_BUCKETS {
                error!(
                    "[world-config], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
                );
                return false;
            }
            let ok = if self.configs.contains_key(&wid) {
                self.update_world_config(world)
            } else {
                self.add_world_config(world)
            };
            if !ok {
                error!(
                    "== CRASH == [world-config], failed to update world config, wid:{wid}, bucketIndex:{bucket}, worldIndex:{index}, ipAddr:{}, port:{}",
                    address_string(world.ip_address),
                    world.internal_port
                );
                return false;
            }
        }
        true
    }

    /// PDB: `WorldConfigManager::addWorldConfig` (PostOfficeDaemon 0xdfd0).
    fn add_world_config(&mut self, world: &WorldConfig) -> bool {
        let wid = world.wid;
        if wid == 0 || wid / ARRAY_SIZE >= WID_BUCKETS {
            error!("== CRASH == [world-config], invalid parameter, wid:{wid}");
            return false;
        }
        self.configs.insert(wid, *world);
        debug!(
            "[world-config], succeeded to add world config, wid:{wid}, ipAddr:{}, port:{}",
            address_string(world.ip_address),
            world.internal_port
        );
        true
    }

    /// PDB: `WorldConfigManager::updateWorldConfig` (PostOfficeDaemon 0xe190). Logs only a change.
    fn update_world_config(&mut self, world: &WorldConfig) -> bool {
        let wid = world.wid;
        if wid == 0 || wid / ARRAY_SIZE >= WID_BUCKETS {
            error!("== CRASH == [world-config], invalid parameter, wid:{wid}");
            return false;
        }
        let Some(current) = self.configs.get_mut(&wid) else {
            return false;
        };
        if current != world {
            current.ip_address = world.ip_address;
            current.internal_port = world.internal_port;
            debug!(
                "[world-config], succeeded to update world config, wid:{wid}, ipAddr:{}, port:{}",
                address_string(current.ip_address),
                current.internal_port
            );
        }
        true
    }

    /// PDB: `WorldConfigManager::getWorldConfig` (PostOfficeDaemon 0xe310).
    pub(crate) fn get_world_config(&self, wid: u16) -> Option<&WorldConfig> {
        if wid == 0 {
            error!("[world-config], invalid parameter, wid:{wid}");
            return None;
        }
        let bucket = wid / ARRAY_SIZE;
        if bucket >= WID_BUCKETS {
            error!(
                "[world-config], wid out of range, wid:{wid}, bucketIndex:{bucket}, bucketCount:{WID_BUCKETS}"
            );
            return None;
        }
        // The C++ makes the bucket array at the first wid of the bucket.
        let first = bucket * ARRAY_SIZE;
        if self.configs.range(first..first + ARRAY_SIZE).next().is_none() {
            error!("[world-config], no such container list, wid:{wid}, bucketIndex:{bucket}");
            return None;
        }
        self.configs.get(&wid)
    }

    /// True when the wid has a config. No log.
    pub(crate) fn contains(&self, wid: u16) -> bool {
        self.configs.contains_key(&wid)
    }

    /// PDB: `WorldConfigManager::CheckWorldConfig` (PostOfficeDaemon 0xe430).
    #[must_use]
    pub(crate) fn check_world_config(&self, wid: u16, ip_address: u32, port_no: u16) -> bool {
        if wid == 0 || ip_address == 0 || port_no == 0 {
            error!(
                "[world-config], invalid parameter, wid:{wid}, ipAddr:{}, port:{port_no}",
                address_string(ip_address)
            );
            return false;
        }
        let Some(world) = self.get_world_config(wid) else {
            error!("[world-config], no such world config, wid:{wid}, worldConfig:0x0");
            return false;
        };
        world.wid == wid && world.ip_address == ip_address && world.internal_port == port_no
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version='1.0' encoding='UTF-8'?>\r\n<gamed-list>\r\n    <!-- <gamed wid='[world-id]' ip-address='[internal-IP]' internal-port='[internal-port]'/> -->\r\n    <gamed wid='1030' ip-address='10.0.0.3' internal-port='20101'></gamed>\r\n    <GAMED wid=\"1020\" ip-address=\"10.0.0.2\" internal-port=\"20100\" />\r\n</gamed-list>\r\n";

    fn wrap(inner: &str) -> String {
        format!("<gamed-list>{inner}</gamed-list>")
    }

    #[test]
    fn world_config_manager_setup_world_config_list_reads_each_gamed_element_in_wid_order() {
        let worlds = load_world_config(SAMPLE).unwrap();
        assert_eq!(
            worlds,
            vec![
                WorldConfig {
                    wid: 1020,
                    ip_address: 0x0200_000A,
                    internal_port: 20100
                },
                WorldConfig {
                    wid: 1030,
                    ip_address: 0x0300_000A,
                    internal_port: 20101
                },
            ]
        );
        // The root name is not checked. An empty root is an empty list.
        assert_eq!(load_world_config("<other/>").unwrap(), vec![]);
        assert_eq!(load_world_config("<gamed-list>\n</gamed-list>").unwrap(), vec![]);
        // The children of `gamed` are not read.
        let nested = wrap("<gamed wid='5' ip-address='1.1.1.1' internal-port='1'><x/></gamed>");
        assert_eq!(load_world_config(&nested).unwrap().len(), 1);
    }

    #[test]
    fn world_config_manager_setup_world_config_list_refuses_each_bad_entry() {
        assert_eq!(load_world_config(""), Err(WorldConfigError::NoRoot));
        assert!(matches!(
            load_world_config("<gamed-list>"),
            Err(WorldConfigError::Xml(_))
        ));
        assert_eq!(
            load_world_config(&wrap("<world wid='1' ip-address='1.1.1.1' internal-port='1'/>")),
            Err(WorldConfigError::UnknownElement("world".into()))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed ip-address='1.1.1.1' internal-port='1'/>")),
            Err(WorldConfigError::AttributeNull("wid"))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='5' ip-address='' internal-port='1'/>")),
            Err(WorldConfigError::AttributeEmpty("ip-address"))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='x' ip-address='1.1.1.1' internal-port='1'/>")),
            Err(WorldConfigError::Invalid {
                wid: 0,
                ip_address: 0x0101_0101,
                port: 1
            })
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='5' ip-address='0.0.0.0' internal-port='1'/>")),
            Err(WorldConfigError::Invalid {
                wid: 5,
                ip_address: 0,
                port: 1
            })
        );
        assert_eq!(
            load_world_config(&wrap(
                "<gamed wid='5' ip-address='1.1.1.1' internal-port='65536'/>"
            )),
            Err(WorldConfigError::Invalid {
                wid: 5,
                ip_address: 0x0101_0101,
                port: 0
            })
        );
        let two = "<gamed wid='5' ip-address='1.1.1.1' internal-port='1'/>".repeat(2);
        assert_eq!(
            load_world_config(&wrap(&two)),
            Err(WorldConfigError::Duplicate(5))
        );
    }

    #[test]
    fn world_config_manager_setup_world_config_list_uses_the_crt_number_rules() {
        // `_wtoi` takes the leading digits; the cast keeps the low 16 bits.
        let w = load_world_config(&wrap(
            "<gamed wid=' 1020abc' ip-address='bad' internal-port='85636'/>",
        ))
        .unwrap();
        // A bad address is `INADDR_NONE`. It is not 0, so the C++ takes it.
        assert_eq!(
            w,
            vec![WorldConfig {
                wid: 1020,
                ip_address: u32::MAX,
                internal_port: 20100
            }]
        );
        assert_eq!(wtoi("-5"), -5);
        assert_eq!(wtoi("99999999999"), i32::MAX);
        assert_eq!(wtoi("-99999999999"), i32::MIN);
        assert_eq!(inet_addr("10.0.0.2"), 0x0200_000A);
        assert_eq!(inet_addr("0x0a.0.0.010"), 0x0800_000A);
        assert_eq!(inet_addr("10.258"), 0x0201_000A);
        assert_eq!(inet_addr("1.2.3.4.5"), u32::MAX);
        assert_eq!(inet_addr("1.256.3.4"), u32::MAX);
    }

    #[test]
    fn world_config_manager_write_sample_config_format_is_the_four_lines() {
        let sample = write_sample_config_format();
        assert_eq!(sample.matches("\r\n").count(), 4);
        // The sample is a valid file with no world.
        assert_eq!(load_world_config(&sample).unwrap(), vec![]);
    }

    #[test]
    fn world_config_manager_update_world_list_adds_and_updates() {
        let mut manager = WorldConfigManager::default();
        let a = WorldConfig {
            wid: 1020,
            ip_address: 0x0200_000A,
            internal_port: 20100,
        };
        assert!(manager.update_world_list(&[a]));
        let moved = WorldConfig {
            internal_port: 20200,
            ..a
        };
        let b = WorldConfig { wid: 2020, ..a };
        assert!(manager.update_world_list(&[moved, b]));
        assert_eq!(manager.get_world_config(1020), Some(&moved));
        assert!(manager.contains(2020));
        // Out of range: wid / 1000 >= 33.
        assert!(!manager.update_world_list(&[WorldConfig { wid: 33_000, ..a }]));
        assert!(!manager.add_world_config(&WorldConfig { wid: 0, ..a }));
        assert!(!manager.update_world_config(&WorldConfig { wid: 0, ..a }));
    }

    #[test]
    fn world_config_manager_check_world_config_branches() {
        let mut manager = WorldConfigManager::default();
        assert!(manager.update_world_list(&load_world_config(SAMPLE).unwrap()));
        assert!(manager.check_world_config(1020, 0x0200_000A, 20100));
        assert!(!manager.check_world_config(0, 0x0200_000A, 20100));
        assert!(!manager.check_world_config(1021, 0x0200_000A, 20100));
        assert!(!manager.check_world_config(5021, 0x0200_000A, 20100));
        assert!(!manager.check_world_config(40_000, 0x0200_000A, 20100));
        assert!(!manager.check_world_config(1020, 0x0200_000B, 20100));
        assert!(!manager.check_world_config(1020, 0x0200_000A, 20101));
    }
}
