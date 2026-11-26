//! A small XML reader for the config files.
//!
// LIFT: stand-in for XmlReader_sv64.dll (`IXmlReader`, `IXmlDoc`, `IXmlNode`,
// `IXmlAttr`). The DLL is closed. This reader gives the same view: elements
// in document order, attributes by name, and the line of each element.
//
// PARITY: no DTD and no namespace work. Text content is skipped; the config
// files keep all data in attributes.

use std::borrow::Cow;

use crate::error::ConfigError;

/// The deepest element nesting that the reader accepts.
// LIFT: a limit so that a bad file cannot use much memory. The config files use depth 3.
pub const MAX_DEPTH: usize = 32;

/// One XML element. PDB: `IXmlNode`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlNode<'a> {
    /// The element name. PDB: `IXmlNode::GetName`.
    pub name: &'a str,
    /// The line of the start tag (1 = first line). PDB: `IXmlNode::GetLine`.
    pub line: u32,
    /// The attributes in document order.
    pub attributes: Vec<(&'a str, Cow<'a, str>)>,
    /// The child elements in document order.
    pub children: Vec<XmlNode<'a>>,
}

impl<'a> XmlNode<'a> {
    /// The value of an attribute. PDB: `IXmlNode::GetAttribute` + `IXmlAttr::GetValue`.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_ref())
    }

    /// The value of an attribute, when it is present and not empty.
    ///
    /// The C++ loaders test `attr != nullptr && value != nullptr && value[0] != 0`.
    #[must_use]
    pub fn attribute_non_empty(&self, name: &str) -> Option<&str> {
        self.attribute(name).filter(|v| !v.is_empty())
    }
}

/// Reads one document and returns the root element.
///
/// PDB: `IXmlReader::Read` + `IXmlDoc::GetRoot`.
pub fn read(text: &str) -> Result<XmlNode<'_>, ConfigError> {
    Parser::new(text).document()
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
    line: u32,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        // A byte order mark can be at the start of a config file.
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        Self {
            text,
            pos: 0,
            line: 1,
        }
    }

    fn err<T>(&self, what: &'static str) -> Result<T, ConfigError> {
        Err(ConfigError::Xml {
            line: self.line,
            what,
        })
    }

    fn rest(&self) -> &'a str {
        self.text.get(self.pos..).unwrap_or("")
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Moves forward by `n` bytes and counts the lines.
    fn advance(&mut self, n: usize) {
        let end = (self.pos + n).min(self.text.len());
        let skipped = self.text.get(self.pos..end).unwrap_or("");
        let lines = skipped.bytes().filter(|b| *b == b'\n').count();
        self.line = self.line.saturating_add(u32::try_from(lines).unwrap_or(u32::MAX));
        self.pos = end;
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        let n = rest.len() - rest.trim_start().len();
        self.advance(n);
    }

    /// Skips to the end of `pat` (for a comment or a declaration).
    fn skip_past(&mut self, pat: &str, what: &'static str) -> Result<(), ConfigError> {
        match self.rest().find(pat) {
            Some(i) => {
                self.advance(i + pat.len());
                Ok(())
            }
            None => self.err(what),
        }
    }

    /// Skips comments, declarations and text until the next tag. Returns false at the end.
    fn skip_misc(&mut self) -> Result<bool, ConfigError> {
        loop {
            match self.rest().find('<') {
                Some(i) => self.advance(i),
                None => {
                    self.advance(self.rest().len());
                    return Ok(false);
                }
            }
            let rest = self.rest();
            if rest.starts_with("<!--") {
                self.skip_past("-->", "comment has no end")?;
            } else if rest.starts_with("<![CDATA[") {
                self.skip_past("]]>", "CDATA has no end")?;
            } else if rest.starts_with("<?") {
                self.skip_past("?>", "declaration has no end")?;
            } else if rest.starts_with("<!") {
                self.skip_past(">", "declaration has no end")?;
            } else {
                return Ok(true);
            }
        }
    }

    fn name(&mut self) -> Result<&'a str, ConfigError> {
        let rest = self.rest();
        let n = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '/' | '>' | '<' | '\'' | '"'))
            .unwrap_or(rest.len());
        if n == 0 {
            return self.err("name is absent");
        }
        self.advance(n);
        Ok(rest.get(..n).unwrap_or(""))
    }

    fn attribute_value(&mut self) -> Result<Cow<'a, str>, ConfigError> {
        let Some(quote @ ('\'' | '"')) = self.peek() else {
            return self.err("attribute value has no quote");
        };
        self.advance(1);
        let rest = self.rest();
        let Some(n) = rest.find(quote) else {
            return self.err("attribute value has no end");
        };
        let raw = rest.get(..n).unwrap_or("");
        self.advance(n + 1);
        Ok(unescape(raw))
    }

    /// Reads a start tag from `<`. Returns the node and true when the tag closes itself.
    fn start_tag(&mut self) -> Result<(XmlNode<'a>, bool), ConfigError> {
        let line = self.line;
        self.advance(1);
        let name = self.name()?;
        let mut attributes = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                Some('>') => {
                    self.advance(1);
                    return Ok((
                        XmlNode {
                            name,
                            line,
                            attributes,
                            children: Vec::new(),
                        },
                        false,
                    ));
                }
                Some('/') => {
                    if !self.rest().starts_with("/>") {
                        return self.err("tag has no end");
                    }
                    self.advance(2);
                    return Ok((
                        XmlNode {
                            name,
                            line,
                            attributes,
                            children: Vec::new(),
                        },
                        true,
                    ));
                }
                Some(_) => {
                    let key = self.name()?;
                    self.skip_space();
                    if self.peek() != Some('=') {
                        return self.err("attribute has no value");
                    }
                    self.advance(1);
                    self.skip_space();
                    let value = self.attribute_value()?;
                    attributes.push((key, value));
                }
                None => return self.err("tag has no end"),
            }
        }
    }

    fn document(mut self) -> Result<XmlNode<'a>, ConfigError> {
        // The open elements. The last one is the element that the reader is in.
        let mut stack: Vec<XmlNode<'a>> = Vec::new();
        loop {
            if !self.skip_misc()? {
                return self.err(if stack.is_empty() {
                    "no root element"
                } else {
                    "element has no end tag"
                });
            }
            if self.rest().starts_with("</") {
                self.advance(2);
                let name = self.name()?;
                self.skip_space();
                if self.peek() != Some('>') {
                    return self.err("end tag has no end");
                }
                self.advance(1);
                let Some(node) = stack.pop() else {
                    return self.err("end tag has no start tag");
                };
                if node.name != name {
                    return self.err("end tag does not match the start tag");
                }
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => return Ok(node),
                }
                continue;
            }
            let (node, closed) = self.start_tag()?;
            if closed {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => return Ok(node),
                }
            } else {
                if stack.len() >= MAX_DEPTH {
                    return self.err("too many nested elements");
                }
                stack.push(node);
            }
        }
    }
}

/// Replaces the five XML entities and the numeric character references.
/// An unknown entity stays as it is.
fn unescape(raw: &str) -> Cow<'_, str> {
    if !raw.contains('&') {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let replaced = tail.find(';').and_then(|end| {
            let entity = tail.get(1..end)?;
            let c = match entity {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let code = match entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => entity.strip_prefix('#')?.parse::<u32>().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end + 1))
        });
        match replaced {
            Some((c, used)) => {
                out.push(c);
                rest = tail.get(used..).unwrap_or("");
            }
            None => {
                out.push('&');
                rest = tail.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_elements_attributes_and_lines() {
        let text = "\u{FEFF}<?xml version='1.0' encoding='UTF-8'?>\r\n<!-- note -->\r\n<list a=\"1\">\r\n  \
                    <item id='7' name = 'x &amp; y'/>\r\n  <group>\n    <item id=''/>\n  </group>\r\n</list>\r\n";
        let root = read(text).unwrap();
        assert_eq!(root.name, "list");
        assert_eq!(root.line, 3);
        assert_eq!(root.attribute("a"), Some("1"));
        assert_eq!(root.children.len(), 2);
        let item = &root.children[0];
        assert_eq!((item.name, item.line), ("item", 4));
        assert_eq!(item.attribute("name"), Some("x & y"));
        assert_eq!(item.attribute("none"), None);
        let inner = &root.children[1].children[0];
        assert_eq!(inner.line, 6);
        assert_eq!(inner.attribute("id"), Some(""));
        assert_eq!(inner.attribute_non_empty("id"), None);
    }

    #[test]
    fn read_skips_comment_with_tags() {
        let root = read("<a><!-- <b x='1'/> --><c/>text</a>").unwrap();
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].name, "c");
    }

    #[test]
    fn read_bad_documents() {
        for text in [
            "",
            "   ",
            "<a>",
            "<a></b>",
            "</a>",
            "<a x=1/>",
            "<a x='1/>",
            "<a x/>",
            "<!-- open",
            "<a",
            "< a/>",
        ] {
            assert!(matches!(read(text), Err(ConfigError::Xml { .. })), "{text:?}");
        }
    }

    #[test]
    fn read_depth_limit() {
        let deep = "<a>".repeat(MAX_DEPTH + 1);
        assert_eq!(
            read(&deep),
            Err(ConfigError::Xml {
                line: 1,
                what: "too many nested elements"
            })
        );
    }

    #[test]
    fn unescape_entities() {
        assert_eq!(unescape("&lt;&gt;&quot;&apos;&#65;&#x42;"), "<>\"'AB");
        assert_eq!(unescape("a & b &unknown; &#xZZ;"), "a & b &unknown; &#xZZ;");
    }
}
