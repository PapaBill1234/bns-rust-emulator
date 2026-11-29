//! `HTTPClient.cpp` (lift file `httpclient.cpp`): the URL split, the response text and the UTF-8 text helpers of
//! the WinINet client.
//!
//! The WinINet calls (`connect`, `Request`, `response`) are host work. They are not ported here.
//!
//! LIFT: `MultiByteToWideChar(CP_UTF8, 0, ...)` is `String::from_utf8_lossy` and `WideCharToMultiByte(CP_UTF8, 0,
//! ...)` is [`crate::log_archive_util::utf8_of`]. A bad sequence becomes U+FFFD.
// ❓ Windows and Rust can make a different count of U+FFFD for one bad UTF-8 sequence.

use crate::log_archive_util::utf8_of;
use crate::wide::wcslen;

/// PDB: `HTTPClient` (only the response bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpClient {
    /// PDB: `HTTPClient::_httpResponseBytes` (+0x40) and `_httpResponseBytesCount` (+0x48). `None` is the null
    /// pointer.
    pub http_response_bytes: Option<Vec<u8>>,
}

/// LIFT: the wide text of an ASCII literal.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// LIFT: the C++ `std::wstring::find` of `c` from `from`. `None` is `npos`.
fn find(s: &[u16], c: u8, from: usize) -> Option<usize> {
    s.get(from..)?
        .iter()
        .position(|&u| u == u16::from(c))
        .map(|i| i + from)
}

/// LIFT: the C++ `std::wstring::substr(pos, n)`. The C++ throws `out_of_range` for `pos > size`; the port gives an
/// empty text.
fn substr(s: &[u16], pos: usize, n: usize) -> Vec<u16> {
    s.get(pos..)
        .map(|rest| rest[..n.min(rest.len())].to_vec())
        .unwrap_or_default()
}

/// LIFT: the CRT `_wtol`: blanks, a sign, then the digits.
// ❓ An overflow gives `LONG_MAX` or `LONG_MIN` here. The MSVC CRT result is not checked.
fn wtol(s: &[u16]) -> i32 {
    let mut it = s.iter().copied().take_while(|&c| c != 0).peekable();
    while it.next_if(|&c| c == 0x20 || (0x09..=0x0D).contains(&c)).is_some() {}
    let negative = match it.peek() {
        Some(&c) if c == u16::from(b'-') => {
            it.next();
            true
        }
        Some(&c) if c == u16::from(b'+') => {
            it.next();
            false
        }
        _ => false,
    };
    let mut value: i64 = 0;
    while let Some(d) = it.next_if(|c| (u16::from(b'0')..=u16::from(b'9')).contains(c)) {
        value = (value * 10 + i64::from(d - u16::from(b'0'))).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
}

impl HttpClient {
    /// PDB: `HTTPClient::GetHttpResponseUnicodeString` (GameDaemon 0x6a2810). The response bytes up to the first 0,
    /// as UTF-8 text. No response gives an empty text.
    pub fn get_http_response_unicode_string(&self) -> Vec<u16> {
        match self.http_response_bytes.as_deref() {
            // LIFT: both C++ paths (with and with no 0 at the end) give the text up to the first 0, because
            // `ConvertMultiByteToWideChar` reads `c_str()` with the length -1.
            Some(bytes) if !bytes.is_empty() => web_util::convert_multi_byte_to_wide_char(bytes, CP_UTF8),
            _ => Vec::new(),
        }
    }

    /// PDB: `HTTPClient::parseURL` (GameDaemon 0x6a29c0). It splits `url` into the protocol, the host, the port and
    /// the path. With no path, `uri` does not change.
    pub fn parse_url(
        url: &[u16],
        protocol: &mut Vec<u16>,
        address: &mut Vec<u16>,
        port: &mut u16,
        uri: &mut Vec<u16>,
    ) {
        let size = url.len();
        // LIFT: the C++ keeps the find result as a 32-bit value. A URL is shorter than 4 G characters.
        let scheme_pos = find(url, b':', 0);
        let scheme = scheme_pos.filter(|&p| url.get(p + 1) == Some(&u16::from(b'/')));
        // BUG(fixed): the C++ reads `url[schemePos + 1]` with no bound check. Fix: a ':' at the end is no scheme.
        // Client sees: same (the server makes the URLs).
        *protocol = match scheme {
            Some(p) => url[..p].to_vec(),
            None => wide("http"),
        };
        let host_begin = scheme.map_or(0, |p| p + 3);
        let host_end = find(url, b'/', host_begin).unwrap_or(size).min(size);
        let colon = (host_begin..=host_end).find(|&i| url.get(i) == Some(&u16::from(b':')));
        match colon {
            None => {
                let https = protocol.windows(5).any(|w| w == wide("https"));
                *port = if https { 443 } else { 80 };
                *address = substr(url, host_begin, host_end.saturating_sub(host_begin));
            }
            Some(colon_pos) => {
                let port_string = substr(url, colon_pos + 1, host_end - colon_pos - 1);
                // LIFT: the C++ `static_cast<unsigned short>` keeps the low 16 bits.
                let b = wtol(&port_string).to_le_bytes();
                *port = u16::from_le_bytes([b[0], b[1]]);
                *address = substr(url, host_begin, colon_pos - host_begin);
            }
        }
        if host_end < size {
            *uri = url[host_end..].to_vec();
        }
    }
}

/// LIFT: the Windows code page `CP_UTF8` (65001).
pub const CP_UTF8: u32 = 65001;

/// `WebUtil`: the UTF-8 text helpers of `HTTPClient.cpp`.
pub mod web_util {
    use super::{utf8_of, wcslen};

    /// PDB: `WebUtil::ConvertMultiByteToWideChar` (GameDaemon 0x6a2e70). The UTF-8 bytes up to the first 0 as wide
    /// text.
    // BUG: the C++ does not use `codePage`. It always reads UTF-8. The port keeps that.
    pub fn convert_multi_byte_to_wide_char(source_string: &[u8], _code_page: u32) -> Vec<u16> {
        let len = source_string
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(source_string.len());
        let wide: Vec<u16> = String::from_utf8_lossy(&source_string[..len])
            .encode_utf16()
            .collect();
        // LIFT: the C++ copies the result with `wcslen`. A U+0000 cannot come from text with no 0 byte.
        wide[..wcslen(&wide)].to_vec()
    }

    /// PDB: `WebUtil::ConvertWideCharToMultiByte` (GameDaemon 0x6a30a0). The wide text up to the first 0 as UTF-8
    /// bytes.
    // BUG: the C++ does not use `codePage`. It always writes UTF-8. The port keeps that.
    pub fn convert_wide_char_to_multi_byte(source_string: &[u16], _code_page: u32) -> Vec<u8> {
        utf8_of(source_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    fn parse(url: &str) -> (String, String, u16, String) {
        let (mut protocol, mut address, mut port, mut uri) = (Vec::new(), Vec::new(), 0, utf16("keep"));
        HttpClient::parse_url(&utf16(url), &mut protocol, &mut address, &mut port, &mut uri);
        let s = |v: &[u16]| String::from_utf16_lossy(v);
        (s(&protocol), s(&address), port, s(&uri))
    }

    #[test]
    fn parse_url_forms() {
        assert_eq!(
            parse("https://api.host.com:8443/v1/x?a=1"),
            ("https".into(), "api.host.com".into(), 8443, "/v1/x?a=1".into())
        );
        assert_eq!(
            parse("http://host/p"),
            ("http".into(), "host".into(), 80, "/p".into())
        );
        assert_eq!(
            parse("https://host"),
            ("https".into(), "host".into(), 443, "keep".into())
        );
        assert_eq!(
            parse("host:99"),
            ("http".into(), "host".into(), 99, "keep".into())
        );
        assert_eq!(parse("host/a"), ("http".into(), "host".into(), 80, "/a".into()));
        assert_eq!(parse("h:70000/"), ("http".into(), "h".into(), 4464, "/".into()));
        assert_eq!(parse("a:/"), ("a".into(), "".into(), 80, "keep".into()));
        assert_eq!(parse("x:"), ("http".into(), "x".into(), 0, "keep".into()));
    }

    #[test]
    fn response_and_convert() {
        let mut c = HttpClient::default();
        assert!(c.get_http_response_unicode_string().is_empty());
        c.http_response_bytes = Some(Vec::new());
        assert!(c.get_http_response_unicode_string().is_empty());
        c.http_response_bytes = Some(b"ok\xED\x95\x9C".to_vec());
        assert_eq!(c.get_http_response_unicode_string(), utf16("ok한"));
        c.http_response_bytes = Some(b"ab\0cd\0".to_vec());
        assert_eq!(c.get_http_response_unicode_string(), utf16("ab"));
        assert_eq!(
            web_util::convert_multi_byte_to_wide_char(b"\xFFa", 0),
            [0xFFFD, 97]
        );
        assert_eq!(
            web_util::convert_wide_char_to_multi_byte(&utf16("한\0x"), CP_UTF8),
            b"\xED\x95\x9C"
        );
        assert_eq!(wtol(&utf16("  -12x")), -12);
        assert_eq!(wtol(&utf16("99999999999")), i32::MAX);
    }
}
