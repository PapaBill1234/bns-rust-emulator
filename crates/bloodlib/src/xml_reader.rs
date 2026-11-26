//! A small XML reader for the configuration files of the servers.
//!
//! C++ source: `Server/BloodLib/include/XmlReader.h` (CacheGate PDB).
//!
// LIFT: the C++ servers load `XmlReader_sv64.dll` (interface version "15"). The lift has only
// the interfaces of the DLL, not its code. This module is a new reader with the same access
// functions (`XmlDoc`, `XmlElement`). It reads the XML subset that the configuration files use.
// ❓ The DLL can accept or refuse text that this reader does not. The lift cannot settle it.
//!
//! | Supported | Not supported (error or ignored) |
//! | --- | --- |
//! | Declaration `<?xml ...?>` and other `<?...?>` (ignored) | DTD with an internal subset |
//! | Comments | Entities that the file defines |
//! | Elements, attributes with `'` or `"` | Namespaces (a prefix is a part of the name) |
//! | Text, `<![CDATA[...]]>` | |
//! | `&lt; &gt; &amp; &quot; &apos; &#N; &#xN;` | |

use crate::error::BloodLibError;

/// The largest depth of elements. A deeper file is an error.
// LIFT: limit. It bounds the memory of the reader for bad input.
pub const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ElementData {
    name: String,
    line: u32,
    attributes: Vec<(String, String)>,
    children: Vec<usize>,
    text: String,
}

/// A parsed XML document. PDB: `XmlDoc`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlDoc {
    /// All elements. The root is at index 0.
    elements: Vec<ElementData>,
}

/// One element of an [`XmlDoc`]. PDB: `XmlElement`.
#[derive(Clone, Copy, Debug)]
pub struct XmlElement<'a> {
    doc: &'a XmlDoc,
    data: &'a ElementData,
}

impl XmlDoc {
    /// Reads the bytes of a file. The text is UTF-8 (with or without a byte order mark) or
    /// UTF-16 little endian with a byte order mark.
    ///
    /// PDB: `XmlReader::Read` (the buffer overload, vtable slot 7).
    pub fn read_bytes(buffer: &[u8]) -> Result<Self, BloodLibError> {
        if let Some(rest) = buffer.strip_prefix(&[0xFF, 0xFE]) {
            let units = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
            let text: String = char::decode_utf16(units)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            return Self::read(&text);
        }
        let buffer = buffer.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(buffer);
        let text = core::str::from_utf8(buffer).map_err(|_| BloodLibError::Xml {
            line: 1,
            message: "the text is not UTF-8",
        })?;
        Self::read(text)
    }

    /// Reads XML text. A byte order mark (U+FEFF) at the start is ignored.
    pub fn read(text: &str) -> Result<Self, BloodLibError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Parser { rest: text, line: 1 }.document()
    }

    /// The root element. PDB: `XmlDoc::Root`.
    pub fn root(&self) -> Option<XmlElement<'_>> {
        self.elements.first().map(|data| XmlElement { doc: self, data })
    }
}

impl<'a> XmlElement<'a> {
    /// PDB: `XmlElement::Name`.
    pub fn name(&self) -> &'a str {
        &self.data.name
    }

    /// The line of the start tag. The first line is 1. PDB: `XmlElement::LineNumber`.
    pub fn line_number(&self) -> u32 {
        self.data.line
    }

    /// PDB: `XmlElement::ChildElementCount`.
    pub fn child_element_count(&self) -> usize {
        self.data.children.len()
    }

    /// The child elements, in file order. PDB: `XmlElement::FirstChildElement` + `NextElement`.
    pub fn child_elements(&self) -> impl Iterator<Item = XmlElement<'a>> + use<'a> {
        let doc = self.doc;
        self.data
            .children
            .iter()
            .filter_map(move |i| doc.elements.get(*i))
            .map(move |data| XmlElement { doc, data })
    }

    /// PDB: `XmlElement::AttributeCount`.
    pub fn attribute_count(&self) -> usize {
        self.data.attributes.len()
    }

    /// The value of the attribute `name`. PDB: `XmlElement::Attribute` (name overload, slot 8).
    pub fn attribute(&self, name: &str) -> Option<&'a str> {
        self.data
            .attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The value of the attribute `name` when it is not empty text.
    // LIFT: helper. The C++ callers test the value for null and for `L'\0'`
    // (`Server/Shared/CouponGameEventConfig.cpp`).
    pub fn attribute_non_empty(&self, name: &str) -> Option<&'a str> {
        self.attribute(name).filter(|value| !value.is_empty())
    }

    /// The value of the attribute at `index`. PDB: `XmlElement::Attribute` (index overload, slot 7).
    pub fn attribute_at(&self, index: usize) -> Option<&'a str> {
        self.data.attributes.get(index).map(|(_, v)| v.as_str())
    }

    /// PDB: `XmlElement::AttributeName`.
    pub fn attribute_name(&self, index: usize) -> Option<&'a str> {
        self.data.attributes.get(index).map(|(n, _)| n.as_str())
    }

    /// PDB: `XmlElement::AttributeIndex`.
    pub fn attribute_index(&self, name: &str) -> Option<usize> {
        self.data.attributes.iter().position(|(n, _)| n == name)
    }

    /// The text directly in this element, entities resolved. PDB: `XmlTextNode::Value`.
    pub fn text(&self) -> &'a str {
        &self.data.text
    }
}

// LIFT: the parser. It has no C++ source (see the module comment).
struct Parser<'a> {
    rest: &'a str,
    line: u32,
}

impl<'a> Parser<'a> {
    fn error<T>(&self, message: &'static str) -> Result<T, BloodLibError> {
        Err(BloodLibError::Xml {
            line: self.line,
            message,
        })
    }

    /// Goes over `count` bytes and counts the lines.
    fn advance(&mut self, count: usize) -> &'a str {
        let (head, tail) = self.rest.split_at_checked(count).unwrap_or((self.rest, ""));
        let lines = head.bytes().filter(|b| *b == b'\n').count();
        self.line = self.line.saturating_add(u32::try_from(lines).unwrap_or(u32::MAX));
        self.rest = tail;
        head
    }

    fn skip_space(&mut self) {
        let count = self.rest.len() - self.rest.trim_start_matches([' ', '\t', '\r', '\n']).len();
        self.advance(count);
    }

    /// Goes over the text up to and including `end`. Gives the text before `end`.
    fn until(&mut self, end: &str, message: &'static str) -> Result<&'a str, BloodLibError> {
        let Some(at) = self.rest.find(end) else {
            return self.error(message);
        };
        let head = self.advance(at);
        self.advance(end.len());
        Ok(head)
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if self.rest.starts_with(prefix) {
            self.advance(prefix.len());
            true
        } else {
            false
        }
    }

    fn name(&mut self) -> Result<&'a str, BloodLibError> {
        let end = self
            .rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')))
            .unwrap_or(self.rest.len());
        if end == 0 {
            return self.error("a name is necessary");
        }
        Ok(self.advance(end))
    }

    /// Resolves the entities of `raw` and adds the result to `out`.
    fn unescape(&self, raw: &str, out: &mut String) -> Result<(), BloodLibError> {
        let mut rest = raw;
        while let Some((head, tail)) = rest.split_once('&') {
            out.push_str(head);
            let Some((entity, tail)) = tail.split_once(';') else {
                return self.error("an entity has no ';'");
            };
            let c = match entity {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let code = match entity.strip_prefix("#x") {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => entity.strip_prefix('#').and_then(|dec| dec.parse::<u32>().ok()),
                    };
                    match code.and_then(char::from_u32) {
                        Some(c) => c,
                        None => return self.error("an entity is not known"),
                    }
                }
            };
            out.push(c);
            rest = tail;
        }
        out.push_str(rest);
        Ok(())
    }

    /// Goes over comments, processing instructions, a DOCTYPE and space. `true` if it went over a thing.
    fn misc(&mut self) -> Result<bool, BloodLibError> {
        if self.eat("<!--") {
            self.until("-->", "a comment has no end")?;
        } else if self.eat("<?") {
            self.until("?>", "a processing instruction has no end")?;
        } else if self.eat("<!DOCTYPE") {
            let body = self.until(">", "a DOCTYPE has no end")?;
            if body.contains('[') {
                return self.error("a DOCTYPE with an internal subset is not supported");
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// Reads a start tag after its `<`. Gives the element and `true` if the tag is empty (`/>`).
    fn start_tag(&mut self) -> Result<(ElementData, bool), BloodLibError> {
        let line = self.line;
        let name = self.name()?.to_owned();
        let mut attributes: Vec<(String, String)> = Vec::new();
        loop {
            let before = self.rest.len();
            self.skip_space();
            if self.eat("/>") {
                return Ok((
                    ElementData {
                        name,
                        line,
                        attributes,
                        children: Vec::new(),
                        text: String::new(),
                    },
                    true,
                ));
            }
            if self.eat(">") {
                return Ok((
                    ElementData {
                        name,
                        line,
                        attributes,
                        children: Vec::new(),
                        text: String::new(),
                    },
                    false,
                ));
            }
            if self.rest.is_empty() {
                return self.error("a tag has no end");
            }
            if before == self.rest.len() && !attributes.is_empty() {
                return self.error("a space is necessary between attributes");
            }
            let attribute = self.name()?;
            self.skip_space();
            if !self.eat("=") {
                return self.error("an attribute has no '='");
            }
            self.skip_space();
            let quote = if self.eat("'") {
                "'"
            } else if self.eat("\"") {
                "\""
            } else {
                return self.error("an attribute value has no quote");
            };
            let raw = self.until(quote, "an attribute value has no end")?;
            if raw.contains('<') {
                return self.error("an attribute value has a '<'");
            }
            if attributes.iter().any(|(n, _)| n == attribute) {
                return self.error("an attribute is in the tag two times");
            }
            let mut value = String::new();
            self.unescape(raw, &mut value)?;
            attributes.push((attribute.to_owned(), value));
        }
    }

    fn document(mut self) -> Result<XmlDoc, BloodLibError> {
        let mut elements: Vec<ElementData> = Vec::new();
        // The indexes of the open elements.
        let mut open: Vec<usize> = Vec::new();
        let mut root_done = false;

        loop {
            if open.is_empty() {
                self.skip_space();
                if self.rest.is_empty() {
                    break;
                }
            }
            if self.misc()? {
                continue;
            }
            if self.eat("<![CDATA[") {
                let text = self.until("]]>", "a CDATA section has no end")?;
                match open.last().and_then(|i| elements.get_mut(*i)) {
                    Some(parent) => parent.text.push_str(text),
                    None => return self.error("text is not in an element"),
                }
            } else if self.eat("</") {
                let name = self.name()?;
                self.skip_space();
                if !self.eat(">") {
                    return self.error("an end tag has no '>'");
                }
                let matches = open
                    .pop()
                    .and_then(|i| elements.get(i))
                    .is_some_and(|e| e.name == name);
                if !matches {
                    return self.error("an end tag does not agree with its start tag");
                }
            } else if self.eat("<") {
                if open.is_empty() && root_done {
                    return self.error("there is more than one root element");
                }
                if open.len() >= MAX_DEPTH {
                    return self.error("the elements are too deep");
                }
                let (element, empty) = self.start_tag()?;
                let index = elements.len();
                elements.push(element);
                if let Some(parent) = open.last().and_then(|i| elements.get_mut(*i)) {
                    parent.children.push(index);
                }
                root_done = true;
                if !empty {
                    open.push(index);
                }
            } else {
                let end = self.rest.find('<').unwrap_or(self.rest.len());
                let Some(index) = open.last().copied() else {
                    return self.error("text is not in an element");
                };
                if end == self.rest.len() {
                    return self.error("an element has no end tag");
                }
                let raw = self.advance(end);
                let mut text = String::new();
                self.unescape(raw, &mut text)?;
                if let Some(parent) = elements.get_mut(index) {
                    parent.text.push_str(&text);
                }
            }
        }
        if !open.is_empty() {
            return self.error("an element has no end tag");
        }
        if elements.is_empty() {
            return self.error("there is no root element");
        }
        Ok(XmlDoc { elements })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const CONFIG: &str = "<?xml version='1.0' encoding='utf-8'?>\n<config module='cacheGate'>\n\n\t<!-- ==== path ==== -->\n\t<!-- [REQ] full root path -->\n\t<option name='root-path' value='E:\\Service\\CacheGate'/>\n\t<option name=\"a&amp;b\" value='&lt;&#65;&#x42;&gt;' />\n</config>\n";

    #[test]
    fn read_config_file() {
        let doc = XmlDoc::read(CONFIG).unwrap();
        let root = doc.root().unwrap();
        assert_eq!((root.name(), root.line_number()), ("config", 2));
        assert_eq!(root.attribute("module"), Some("cacheGate"));
        assert_eq!(root.attribute("none"), None);
        assert_eq!(root.child_element_count(), 2);
        let options: Vec<_> = root.child_elements().collect();
        assert_eq!((options[0].name(), options[0].line_number()), ("option", 6));
        assert_eq!(options[0].attribute("value"), Some("E:\\Service\\CacheGate"));
        assert_eq!(options[0].attribute_count(), 2);
        assert_eq!(options[0].attribute_name(1), Some("value"));
        assert_eq!(options[0].attribute_index("value"), Some(1));
        assert_eq!(options[0].attribute_at(0), Some("root-path"));
        assert_eq!(options[0].attribute_at(2), None);
        assert_eq!(options[1].attribute("name"), Some("a&b"));
        assert_eq!(options[1].attribute("value"), Some("<AB>"));
        assert_eq!(options[1].line_number(), 7);
    }

    #[test]
    fn read_list_file_with_text() {
        let text = "<cached-list>\r\n <cached wid='1' ip-address='127.0.0.1' internal-port='20200' />\r\n <note>a &amp; b<![CDATA[ <raw> ]]><i/>c</note>\r\n</cached-list>";
        let doc = XmlDoc::read(text).unwrap();
        let root = doc.root().unwrap();
        let children: Vec<_> = root.child_elements().collect();
        assert_eq!(children[0].attribute("internal-port"), Some("20200"));
        assert_eq!(children[1].text(), "a & b <raw> c");
        assert_eq!(children[1].child_elements().next().map(|e| e.name()), Some("i"));
        assert_eq!(children[1].line_number(), 3);
    }

    #[test]
    fn read_bytes_encodings() {
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice("<a v='é'/>".as_bytes());
        assert_eq!(
            XmlDoc::read_bytes(&utf8).unwrap().root().unwrap().attribute("v"),
            Some("é")
        );
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend("<a v='é'/>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(
            XmlDoc::read_bytes(&utf16).unwrap().root().unwrap().attribute("v"),
            Some("é")
        );
        assert!(XmlDoc::read_bytes(&[b'<', b'a', 0xFF, b'/', b'>']).is_err());
    }

    #[test]
    fn read_bad_text() {
        for (text, line) in [
            ("", 1),
            ("  \n ", 2),
            ("text", 1),
            ("<a>", 1),
            ("<a>\n</b>", 2),
            ("<a/><b/>", 1),
            ("<a x=1/>", 1),
            ("<a x='1' x='2'/>", 1),
            ("<a x='1'y='2'/>", 1),
            ("<a x='1/>", 1),
            ("<a x='<'/>", 1),
            ("<a\n\nx/>", 3),
            ("<a>&unknown;</a>", 1),
            ("<a>&#xD800;</a>", 1),
            ("<a>&amp</a>", 1),
            ("<a><!-- no end</a>", 1),
            ("<?xml no end", 1),
            ("<a><![CDATA[x</a>", 1),
            ("<!DOCTYPE a [<!ENTITY x 'y'>]><a/>", 1),
            ("<a/>text", 1),
            ("<a></a", 1),
            ("< a/>", 1),
            ("<a", 1),
        ] {
            match XmlDoc::read(text) {
                Err(BloodLibError::Xml { line: l, .. }) => assert_eq!(l, line, "{text:?}"),
                other => panic!("{text:?}: {other:?}"),
            }
        }
        // The depth limit.
        let deep = "<a>".repeat(MAX_DEPTH + 1) + &"</a>".repeat(MAX_DEPTH + 1);
        assert!(XmlDoc::read(&deep).is_err());
        let ok = "<a>".repeat(MAX_DEPTH) + &"</a>".repeat(MAX_DEPTH);
        assert!(XmlDoc::read(&ok).is_ok());
        assert!(XmlDoc::read("<!DOCTYPE a><a/><!-- end -->\n").is_ok());
    }

    proptest! {
        #[test]
        fn read_never_panics_on_random_input(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
            let _ = XmlDoc::read_bytes(&bytes);
        }

        #[test]
        fn read_never_panics_on_markup(text in "[<>/a-c ='\"&;!?\\[\\]\n#x0-2-]{0,80}") {
            let _ = XmlDoc::read(&text);
        }
    }
}
