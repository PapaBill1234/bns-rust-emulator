//! The world list. C++ source: `WorldConfigManager.cpp`, `WorldConfig.h`.
//!
//! The file is `gamed-list.config.xml`:
//!
//! ```xml
//! <gamed-list>
//!     <gamed wid='1020' ip-address='10.0.0.2' internal-port='20100'/>
//! </gamed-list>
//! ```

use thiserror::Error;

/// One world. PDB: `WorldConfig`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldConfig {
    /// PDB: `_wid`.
    pub wid: u16,
    /// PDB: `_ipAddress`. The value of `inet_addr`: the first octet is the low byte.
    pub ip_address: u32,
    /// PDB: `_internalPort`.
    pub internal_port: u16,
}

/// Why the world list text is refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorldConfigError {
    /// The text is not the expected XML.
    #[error("invalid world config xml: {0}")]
    Xml(&'static str),
    /// An attribute is missing, empty or zero.
    #[error("invalid world config attribute: {0}")]
    Attribute(&'static str),
    /// Two entries have the same wid.
    #[error("world config duplication, wid:{0}")]
    Duplicate(u16),
}

fn attribute<'a>(tag: &'a str, name: &'static str) -> Result<&'a str, WorldConfigError> {
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let quote = after.chars().next().filter(|c| *c == '\'' || *c == '"');
        let Some(quote) = quote else {
            return Err(WorldConfigError::Xml("attribute value has no quote"));
        };
        let Some(end) = after[1..].find(quote) else {
            return Err(WorldConfigError::Xml("attribute value has no end quote"));
        };
        let value = &after[1..=end];
        if key.rsplit(char::is_whitespace).next() == Some(name) {
            return if value.is_empty() {
                Err(WorldConfigError::Attribute(name))
            } else {
                Ok(value)
            };
        }
        rest = &after[end + 2..];
    }
    Err(WorldConfigError::Attribute(name))
}

fn inet_addr(text: &str) -> Option<u32> {
    let mut octets = [0u8; 4];
    let mut parts = text.split('.');
    for o in &mut octets {
        *o = parts.next()?.parse().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(u32::from_le_bytes(octets))
}

/// Reads the world list from the XML text. A pure function; the host reads the file.
///
/// PDB: `WorldConfigManager::LoadWorldConfig`. ❓ The address is not in the lift notes.
pub fn load_world_config(xml: &str) -> Result<Vec<WorldConfig>, WorldConfigError> {
    let mut worlds: Vec<WorldConfig> = Vec::new();
    let mut rest = xml;
    let mut depth = 0u32;
    let mut root_seen = false;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt..];
        if let Some(body) = rest.strip_prefix("<!--") {
            let end = body
                .find("-->")
                .ok_or(WorldConfigError::Xml("comment has no end"))?;
            rest = &body[end + 3..];
            continue;
        }
        let end = rest.find('>').ok_or(WorldConfigError::Xml("tag has no end"))?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if tag.starts_with('?') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if depth != 1 || !name.trim().eq_ignore_ascii_case("gamed-list") {
                return Err(WorldConfigError::Xml("unexpected end tag"));
            }
            depth = 0;
            continue;
        }
        let (tag, empty) = match tag.strip_suffix('/') {
            Some(t) => (t, true),
            None => (tag, false),
        };
        let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
        let (name, attrs) = tag.split_at(name_end);
        if depth == 0 {
            if root_seen || !name.eq_ignore_ascii_case("gamed-list") {
                return Err(WorldConfigError::Xml("root is not gamed-list"));
            }
            root_seen = true;
            depth = u32::from(!empty);
            continue;
        }
        if !name.eq_ignore_ascii_case("gamed") || !empty {
            return Err(WorldConfigError::Xml("child is not an empty gamed element"));
        }
        let wid: u16 = attribute(attrs, "wid")?.parse().unwrap_or(0);
        let ip_address = inet_addr(attribute(attrs, "ip-address")?).unwrap_or(0);
        let internal_port: u16 = attribute(attrs, "internal-port")?.parse().unwrap_or(0);
        if wid == 0 {
            return Err(WorldConfigError::Attribute("wid"));
        }
        if ip_address == 0 {
            return Err(WorldConfigError::Attribute("ip-address"));
        }
        if internal_port == 0 {
            return Err(WorldConfigError::Attribute("internal-port"));
        }
        if worlds.iter().any(|w| w.wid == wid) {
            return Err(WorldConfigError::Duplicate(wid));
        }
        worlds.push(WorldConfig {
            wid,
            ip_address,
            internal_port,
        });
    }
    if !root_seen || depth != 0 {
        return Err(WorldConfigError::Xml("no gamed-list root"));
    }
    Ok(worlds)
}

/// PDB: `WorldConfigManager::CheckWorldConfig`.
#[must_use]
pub fn check_world_config(worlds: &[WorldConfig], wid: u16, ip_address: u32, port_no: u16) -> bool {
    if wid == 0 || ip_address == 0 || port_no == 0 {
        return false;
    }
    let Some(world) = worlds.iter().find(|w| w.wid == wid) else {
        tracing::error!("[world-config], no such world config, wid:{wid}");
        return false;
    };
    world.ip_address == ip_address && world.internal_port == port_no
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version='1.0' encoding='UTF-8'?>\r\n<gamed-list>\r\n    <!-- <gamed wid='[world-id]' ip-address='[internal-IP]' internal-port='[internal-port]'/> -->\r\n    <gamed wid='1020' ip-address='10.0.0.2' internal-port='20100'/>\r\n    <GAMED wid=\"1030\" ip-address=\"10.0.0.3\" internal-port=\"20101\" />\r\n</gamed-list>\r\n";

    #[test]
    fn load_world_config_ok() {
        let worlds = load_world_config(SAMPLE).unwrap();
        assert_eq!(worlds.len(), 2);
        assert_eq!(
            worlds[0],
            WorldConfig {
                wid: 1020,
                ip_address: 0x0200_000A,
                internal_port: 20100
            }
        );
        assert_eq!(worlds[1].wid, 1030);
        assert_eq!(load_world_config("<gamed-list>\n</gamed-list>").unwrap(), vec![]);
    }

    #[test]
    fn load_world_config_fail() {
        let wrap = |inner: &str| format!("<gamed-list>{inner}</gamed-list>");
        assert!(load_world_config("").is_err());
        assert!(load_world_config("<other/>").is_err());
        assert!(load_world_config("<gamed-list>").is_err());
        assert!(load_world_config(&wrap("<world wid='1' ip-address='1.1.1.1' internal-port='1'/>")).is_err());
        assert_eq!(
            load_world_config(&wrap("<gamed ip-address='1.1.1.1' internal-port='1'/>")),
            Err(WorldConfigError::Attribute("wid"))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='' ip-address='1.1.1.1' internal-port='1'/>")),
            Err(WorldConfigError::Attribute("wid"))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='5' ip-address='bad' internal-port='1'/>")),
            Err(WorldConfigError::Attribute("ip-address"))
        );
        assert_eq!(
            load_world_config(&wrap("<gamed wid='5' ip-address='1.1.1.1' internal-port='0'/>")),
            Err(WorldConfigError::Attribute("internal-port"))
        );
        let two = "<gamed wid='5' ip-address='1.1.1.1' internal-port='1'/>".repeat(2);
        assert_eq!(
            load_world_config(&wrap(&two)),
            Err(WorldConfigError::Duplicate(5))
        );
    }

    #[test]
    fn check_world_config_branches() {
        let worlds = load_world_config(SAMPLE).unwrap();
        assert!(check_world_config(&worlds, 1020, 0x0200_000A, 20100));
        assert!(!check_world_config(&worlds, 0, 0x0200_000A, 20100));
        assert!(!check_world_config(&worlds, 1021, 0x0200_000A, 20100));
        assert!(!check_world_config(&worlds, 1020, 0x0200_000B, 20100));
        assert!(!check_world_config(&worlds, 1020, 0x0200_000A, 20101));
    }
}
