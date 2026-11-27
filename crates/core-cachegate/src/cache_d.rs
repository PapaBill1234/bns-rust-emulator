//! `CacheD.cpp`: one CacheD daemon link (`CacheD`), the list of all links
//! (`CacheDList`) and the parser of `cached-list.config.xml`.
//!
//! Shard model: every shard has the full `CacheDList` (it is small: one entry
//! for each world). The shard that owns the link session sets `status` and
//! `session` and tells the other shards with `Msg::CacheDStatus`.

use crate::error::CachedListError;
use contract::SessionId;
use core::net::Ipv4Addr;
use std::collections::BTreeMap;

/// LIFT: no PDB name. The value 0 of `CacheD::_status`: no hello ok yet
/// (`CacheD::Initialize` 0x2430, `CacheDChannel::onClose` 0x3e40).
pub const CACHED_STATUS_CLOSED: u8 = 0;
/// LIFT: no PDB name. The value 1 of `CacheD::_status`: the CacheD sent
/// `CacheGate_HelloOkCmd` (`HandleCacheGateHelloOk` 0x4f20).
pub const CACHED_STATUS_HELLO_OK: u8 = 1;

/// LIFT: no PDB name. The file name literal in `CacheGate.cpp` (0x4510).
pub const CACHED_LIST_CONFIG_FILE: &str = "cached-list.config.xml";

/// PDB: `CacheDList::writeSampleConfigFormat` (CacheGate 0x3230): the text
/// of its four `writeConfigString` calls, in order. The C++ test of an
/// invalid file handle has no Rust form: the store owns the file.
pub const CACHED_LIST_SAMPLE_CONFIG: &str = "<?xml version='1.0' encoding='UTF-8'?>\r\n\
<cached-list>\r\n    \
<!-- <cached wid='[world-id]' ip-address='[internal-IP]' internal-port='[internal-port]' economy-port='[economy-port]'/> -->\r\n\
</cached-list>\r\n";

/// One `<cached>` element of `cached-list.config.xml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CachedListEntry {
    /// Attribute `wid`: the world id.
    pub wid: u16,
    /// Attribute `ip-address`.
    pub addr: Ipv4Addr,
    /// Attribute `economy-port`.
    pub port: u16,
}

/// The parsed `cached-list.config.xml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedListFile {
    /// The `<cached>` elements before the first element with another name.
    pub entries: Vec<CachedListEntry>,
    /// The C++ return value. It is `false` when an element with another name
    /// stopped the load. The C++ still applies the entries before it.
    pub result: bool,
}

/// PDB: `CacheD` (CacheGate PDB): one outgoing link to a CacheD daemon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheD {
    /// PDB: `_id`: the world id.
    pub id: u16,
    /// PDB: `_addr`.
    pub addr: Ipv4Addr,
    /// PDB: `_port`.
    pub port: u16,
    /// PDB: `_status`. See [`CACHED_STATUS_HELLO_OK`].
    pub status: u8,
    /// PDB: `Channel::_session`: the link session, when the link is up.
    pub session: Option<SessionId>,
    /// LIFT: no PDB name. True while the key `_daemonInvalidInfoKey` is in the
    /// invalid list of the pipe console (`PipeConsole::SetInvalidInfo`).
    pub invalid: bool,
}

impl CacheD {
    /// PDB: `CacheD::Initialize` (CacheGate 0x2430). The C++ ignores its
    /// `status` argument and sets 0.
    #[must_use]
    pub const fn initialize(id: u16, addr: Ipv4Addr, port: u16) -> Self {
        Self {
            id,
            addr,
            port,
            status: CACHED_STATUS_CLOSED,
            session: None,
            invalid: true,
        }
    }

    /// PDB: `CacheD::GetId` (CacheGate 0x23a0).
    #[must_use]
    pub const fn get_id(&self) -> u64 {
        self.id as u64
    }

    /// PDB: `CacheD::Verify` (CacheGate 0x2530). Returns 0 for ok.
    ///
    /// LIFT: the C++ compares `_addr` and `_port` with the peer of the
    /// session and returns 2 on a difference. Here the host opens
    /// `LinkId(wid)` to the address of this entry, so the compare is always
    /// true and only the `SetSession` part stays.
    pub(crate) fn verify(&mut self, session: SessionId) -> i32 {
        if self.session.is_none() {
            self.session = Some(session);
        }
        0
    }

    /// PDB: `CacheD::_daemonInvalidInfoKey`. The C++ format is
    /// `L"cached disconnected wid:%d"`.
    #[must_use]
    pub fn daemon_invalid_info_key(&self) -> String {
        format!("cached disconnected wid:{}", self.id)
    }
}

/// PDB: `CacheDList` (CacheGate PDB).
#[derive(Debug, Default)]
pub(crate) struct CacheDList {
    /// PDB: `_cachedMap` (`CacheDMap`, wid to `CacheD`).
    cached_map: BTreeMap<u16, CacheD>,
}

impl CacheDList {
    /// PDB: `CacheDList::Find` (CacheGate 0x2710).
    pub(crate) fn find(&self, id: u16) -> Option<&CacheD> {
        self.cached_map.get(&id)
    }

    /// PDB: `CacheDList::Find`, for a change of the entry.
    pub(crate) fn find_mut(&mut self, id: u16) -> Option<&mut CacheD> {
        self.cached_map.get_mut(&id)
    }

    /// PDB: `CacheDList::add` (CacheGate 0x3490).
    pub(crate) fn add(&mut self, cached: CacheD) -> bool {
        if cached.id == 0 {
            tracing::error!("[cached list], add cached fail, add invalid cached.");
            return false;
        }
        if self.cached_map.contains_key(&cached.id) {
            return false;
        }
        self.cached_map.insert(cached.id, cached);
        true
    }

    /// PDB: `CacheDList::del` (CacheGate 0x3550).
    pub(crate) fn del(&mut self, id: u16) -> bool {
        if id == 0 {
            tracing::error!(id, "[cached list], del fail, invalid param");
            return false;
        }
        self.cached_map.remove(&id);
        true
    }

    /// PDB: `CacheDList::clear` (CacheGate 0x3640).
    pub(crate) fn clear(&mut self) {
        self.cached_map.clear();
    }

    /// PDB: `CacheDList::addCacheD` (CacheGate 0x3700), without the connect.
    /// The caller pushes the connect action (`CacheD::TryConnect`).
    pub(crate) fn add_cache_d(&mut self, wid: u16, addr: Ipv4Addr, port: u16) -> bool {
        self.add(CacheD::initialize(wid, addr, port))
    }

    /// All entries in wid order (the order of the C++ `std::map`).
    pub(crate) fn iter(&self) -> impl Iterator<Item = &CacheD> {
        self.cached_map.values()
    }
}

/// LIFT: no PDB name. The C runtime `_wtoi`: skips white space, reads a sign
/// and decimal digits, and stops at the first other character.
fn wtoi(text: &str) -> i32 {
    let mut chars = text.trim_start().chars().peekable();
    let negative = match chars.peek() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };
    let mut value: i32 = 0;
    for c in chars {
        let Some(digit) = c.to_digit(10) else { break };
        // The digit is below 10, so the cast keeps the value.
        value = value.wrapping_mul(10).wrapping_add(digit.cast_signed());
    }
    if negative { value.wrapping_neg() } else { value }
}

/// LIFT: no PDB name. Winsock `inet_addr` for the dotted form with four
/// parts. Any other text gives `INADDR_NONE` (255.255.255.255).
/// ❓ `inet_addr` also accepts forms with one to three parts and hex or octal
/// parts. A config file with such a form gives another address here.
fn inet_addr(text: &str) -> Ipv4Addr {
    text.trim().parse().unwrap_or(Ipv4Addr::BROADCAST)
}

/// One element tag of the XML scanner.
struct Tag<'a> {
    name: &'a str,
    attributes: Vec<(&'a str, &'a str)>,
    self_closing: bool,
}

impl<'a> Tag<'a> {
    /// PDB: `XmlElement::Attribute`. A missing attribute gives `""`.
    /// ❓ The C++ gives a null pointer to `_wtoi` for a missing attribute.
    fn attribute(&self, name: &str) -> &'a str {
        self.attributes
            .iter()
            .find(|(n, _)| *n == name)
            .map_or("", |(_, v)| *v)
    }
}

/// LIFT: no PDB name. A small XML scanner for the config file. It is a
/// stand-in for the C++ `XmlReader_sv64.dll` (`XmlReader::Read`). It reads
/// elements, attributes, comments and processing instructions. It does not
/// decode entities.
struct XmlScanner<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> XmlScanner<'a> {
    fn rest(&self) -> &'a str {
        self.text.get(self.pos..).unwrap_or("")
    }

    fn syntax(&self) -> CachedListError {
        CachedListError::Syntax(self.pos)
    }

    /// Moves after the next `end` marker.
    fn skip_past(&mut self, end: &str) -> Result<(), CachedListError> {
        let at = self.rest().find(end).ok_or_else(|| self.syntax())?;
        self.pos += at + end.len();
        Ok(())
    }

    /// Moves to the next `<` that starts an element tag or an end tag.
    /// Skips text, comments, CDATA, declarations and instructions.
    fn next_tag_start(&mut self) -> Result<(), CachedListError> {
        loop {
            let at = self.rest().find('<').ok_or_else(|| self.syntax())?;
            self.pos += at;
            let rest = self.rest();
            if rest.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if rest.starts_with("<![CDATA[") {
                self.skip_past("]]>")?;
            } else if rest.starts_with("<?") {
                self.skip_past("?>")?;
            } else if rest.starts_with("<!") {
                self.skip_past(">")?;
            } else {
                return Ok(());
            }
        }
    }

    fn skip_white_space(&mut self) {
        let rest = self.rest();
        self.pos += rest.len() - rest.trim_start().len();
    }

    fn name(&mut self) -> Result<&'a str, CachedListError> {
        let rest = self.rest();
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/' | '<'))
            .unwrap_or(rest.len());
        if end == 0 {
            return Err(self.syntax());
        }
        self.pos += end;
        Ok(rest.get(..end).unwrap_or(""))
    }

    /// Reads an element start tag. The position is on its `<`.
    fn open_tag(&mut self) -> Result<Tag<'a>, CachedListError> {
        self.pos += 1;
        let name = self.name()?;
        let mut attributes = Vec::new();
        loop {
            self.skip_white_space();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.pos += 2;
                return Ok(Tag {
                    name,
                    attributes,
                    self_closing: true,
                });
            }
            if rest.starts_with('>') {
                self.pos += 1;
                return Ok(Tag {
                    name,
                    attributes,
                    self_closing: false,
                });
            }
            let key = self.name()?;
            self.skip_white_space();
            if !self.rest().starts_with('=') {
                return Err(self.syntax());
            }
            self.pos += 1;
            self.skip_white_space();
            let rest = self.rest();
            let quote = match rest.chars().next() {
                Some(q @ ('\'' | '"')) => q,
                _ => return Err(self.syntax()),
            };
            let body = rest.get(1..).unwrap_or("");
            let end = body.find(quote).ok_or_else(|| self.syntax())?;
            attributes.push((key, body.get(..end).unwrap_or("")));
            self.pos += end + 2;
        }
    }

    /// Skips the content of an open element, to the end of its end tag.
    fn skip_content(&mut self) -> Result<(), CachedListError> {
        let mut depth = 1usize;
        while depth > 0 {
            self.next_tag_start()?;
            if self.rest().starts_with("</") {
                self.skip_past(">")?;
                depth -= 1;
            } else if !self.open_tag()?.self_closing {
                depth += 1;
            }
        }
        Ok(())
    }
}

/// Parses the text of `cached-list.config.xml`.
///
/// PDB: the read part of `CacheDList::LoadCachedListConfigFile`
/// (CacheGate 0x2b20). The apply part is
/// `CacheGate::load_cached_list_config_file`.
///
/// | C++ | Here |
/// | --- | --- |
/// | `doc == nullptr` or no root | `Err(CachedListError::Syntax)` |
/// | a child element that is not `cached` | `result = false`, the load stops |
/// | `_wtoi` of `wid` and `economy-port`, cast to `unsigned short` | the same |
/// | `inet_addr` of `ip-address` | [`Ipv4Addr`] parse; a bad text gives 255.255.255.255 |
///
/// BUG(fixed): 0x2b20: the C++ returns success when `CreateXmlReader` fails
/// and does not free the library on the version error paths. Fix: there is no
/// DLL. Client sees: same.
pub fn parse_cached_list_config(text: &str) -> Result<CachedListFile, CachedListError> {
    let mut xml = XmlScanner {
        text: text.strip_prefix('\u{feff}').unwrap_or(text),
        pos: 0,
    };
    xml.next_tag_start()?;
    if xml.rest().starts_with("</") {
        return Err(xml.syntax());
    }
    let root = xml.open_tag()?;
    // The C++ reads the full document first. Do the same, so that a syntax
    // error after a good element gives no entries.
    let mut children = Vec::new();
    if !root.self_closing {
        loop {
            xml.next_tag_start()?;
            if xml.rest().starts_with("</") {
                xml.skip_past(">")?;
                break;
            }
            let tag = xml.open_tag()?;
            if !tag.self_closing {
                xml.skip_content()?;
            }
            children.push(tag);
        }
    }

    let mut file = CachedListFile {
        entries: Vec::with_capacity(children.len()),
        result: true,
    };
    for element in &children {
        // The C++ compares the full name (`wcscmp`).
        if element.name != "cached" {
            file.result = false;
            break;
        }
        // PARITY: the C++ casts the `_wtoi` result to `unsigned short`.
        #[allow(clippy::cast_possible_truncation)]
        let (wid, port) = (
            wtoi(element.attribute("wid")).cast_unsigned() as u16,
            wtoi(element.attribute("economy-port")).cast_unsigned() as u16,
        );
        file.entries.push(CachedListEntry {
            wid,
            addr: inet_addr(element.attribute("ip-address")),
            port,
        });
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(wid: u16, addr: [u8; 4], port: u16) -> CachedListEntry {
        CachedListEntry {
            wid,
            addr: Ipv4Addr::from(addr),
            port,
        }
    }

    #[test]
    fn parse_cached_list_config_reads_entries() {
        let text = "\u{feff}<?xml version='1.0' encoding='UTF-8'?>\r\n<cached-list>\r\n\
            <!-- <cached wid='9' ip-address='9.9.9.9' economy-port='9'/> -->\r\n\
            <cached wid='1101' ip-address='10.0.0.5' internal-port='1' economy-port='20900'/>\r\n\
            <cached wid=\"1102\" ip-address = \"10.0.0.6\" economy-port=\"20901\"></cached>\r\n\
            </cached-list>\r\n";
        let file = parse_cached_list_config(text).unwrap();
        assert!(file.result);
        assert_eq!(
            file.entries,
            vec![
                entry(1101, [10, 0, 0, 5], 20900),
                entry(1102, [10, 0, 0, 6], 20901)
            ]
        );
    }

    #[test]
    fn parse_cached_list_config_sample_is_empty_and_ok() {
        let file = parse_cached_list_config(CACHED_LIST_SAMPLE_CONFIG).unwrap();
        assert!(file.result);
        assert!(file.entries.is_empty());
        assert!(
            parse_cached_list_config("<cached-list/>")
                .unwrap()
                .entries
                .is_empty()
        );
    }

    #[test]
    fn parse_cached_list_config_other_element_stops_with_failure() {
        let text = "<l><cached wid='1' ip-address='1.2.3.4' economy-port='5'/><other/>\
            <cached wid='2' ip-address='1.2.3.4' economy-port='5'/></l>";
        let file = parse_cached_list_config(text).unwrap();
        assert!(!file.result);
        assert_eq!(file.entries, vec![entry(1, [1, 2, 3, 4], 5)]);
    }

    #[test]
    fn parse_cached_list_config_syntax_errors() {
        for text in [
            "",
            "no xml",
            "<a><cached wid='1'",
            "<a><cached wid=1/></a>",
            "<a>",
            "</a>",
            "<a><b></a>",
        ] {
            assert!(
                matches!(parse_cached_list_config(text), Err(CachedListError::Syntax(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn parse_cached_list_config_c_runtime_conversions() {
        let text = "<l><cached wid=' 70000x' ip-address='bad' economy-port='-1'/><cached/></l>";
        let file = parse_cached_list_config(text).unwrap();
        assert_eq!(
            file.entries,
            vec![
                entry(4464, [255, 255, 255, 255], 65535),
                entry(0, [255, 255, 255, 255], 0)
            ]
        );
    }

    #[test]
    fn cache_d_list_add_del_find() {
        let mut list = CacheDList::default();
        assert!(!list.add_cache_d(0, Ipv4Addr::LOCALHOST, 1));
        assert!(list.add_cache_d(5, Ipv4Addr::LOCALHOST, 1));
        assert!(!list.add_cache_d(5, Ipv4Addr::LOCALHOST, 2));
        let cached = *list.find(5).unwrap();
        assert_eq!(cached.status, CACHED_STATUS_CLOSED);
        assert!(cached.invalid);
        assert_eq!(cached.get_id(), 5);
        assert_eq!(cached.daemon_invalid_info_key(), "cached disconnected wid:5");
        assert!(!list.del(0));
        assert!(list.del(5));
        assert!(list.del(5));
        assert!(list.find(5).is_none());
        list.add_cache_d(6, Ipv4Addr::LOCALHOST, 1);
        list.clear();
        assert_eq!(list.iter().count(), 0);
    }
}
