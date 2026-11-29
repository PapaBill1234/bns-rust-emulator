//! `Daemon::SetPublicAddressWithSetting` and the CIDR address ranges (C++ `Daemon.cpp`).

/// PDB: `_cidraddress`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CidrAddress {
    /// PDB: `_cidraddress::address`. The `inet_addr` value (network byte order).
    pub address: u32,
    /// PDB: `_cidraddress::netmask`. `~(0xFFFFFFFF << bits)`.
    pub netmask: u32,
}

/// LIFT: the part of `Daemon` that the ported functions write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Daemon {
    /// PDB `publicAddress`. The IPv4 address in network byte order (as `in_addr`).
    pub public_address: u32,
    /// PDB `internalAddress` (+0x2DC). The IPv4 address in network byte order (as `in_addr`).
    pub internal_address: u32,
    /// PDB `publicAddrString` (`wchar_t[20]`).
    pub public_addr_string: [u16; 20],
    /// PDB: `Daemon::setInternalCIDR`.
    pub set_internal_cidr: bool,
    /// PDB: `Daemon::internalCIDR`.
    pub internal_cidr: CidrAddress,
    /// PDB: `Daemon::setPublicCIDR`.
    pub set_public_cidr: bool,
    /// PDB: `Daemon::publicCIDR`.
    pub public_cidr: CidrAddress,
}

/// LIFT: the MSVC `_wtoi`: spaces, a sign and the leading digits. Out of range gives `INT_MAX` or `INT_MIN`.
// LIFT: the same helper is private in `core-postoffice` (`world_config_manager.rs`). A core does not use
// another core, thus this module has its own copy.
fn wtoi(text: &str) -> i32 {
    let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, text.get(1..).unwrap_or("")),
        Some(b'+') => (false, text.get(1..).unwrap_or("")),
        _ => (false, text),
    };
    let mut value: i64 = 0;
    for b in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(b - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
}

/// LIFT: the Winsock `inet_addr`: one to four parts, each decimal, octal (`0`) or hex (`0x`). The last part
/// fills the bytes that are left. A bad text gives `INADDR_NONE` (0xFFFFFFFF).
// ❓ The Winsock rules for trailing text are not verified. The port refuses trailing text other than spaces
// (the same rule as `core-postoffice`).
fn inet_addr(text: &str) -> u32 {
    const INADDR_NONE: u32 = u32::MAX;
    let text = text.trim_end_matches(' ');
    let mut parts: Vec<u64> = Vec::new();
    for part in text.split('.') {
        let (digits, radix) = if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
            (hex, 16)
        } else if part.len() > 1 && part.starts_with('0') {
            (part.get(1..).unwrap_or(""), 8)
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
    u32::try_from(host).map_or(INADDR_NONE, u32::swap_bytes)
}

/// PDB: `parseCIDRAddress` (GameDaemon 0x68dba0).
///
/// Splits the text at `/` (`wcstok_s`, empty tokens are skipped). The first token is the address
/// (`inet_addr`). The second token is the bit count (`_wtoi`). `None` when a token is missing.
// LIFT: the C++ copies at most 128 characters with `wcsncpy` and gives no terminator to a longer text.
// BUG(fixed): a text of 128 characters or more reads past the buffer in the C++. The port reads the first 128.
// ❓ The address goes through `WideCharToMultiByte(CP_ACP)`. The port changes a non-ASCII character to `?`.
fn parse_cidr_address(text: &[u16]) -> Option<CidrAddress> {
    let len = crate::wide::wcslen(text).min(128);
    let text = text.get(..len)?;
    let mut tokens = text.split(|&c| c == u16::from(b'/')).filter(|t| !t.is_empty());
    let address = tokens.next()?;
    let netmask = tokens.next()?;
    let address: String = char::decode_utf16(address.iter().copied())
        .map(|c| c.ok().filter(char::is_ascii).unwrap_or('?'))
        .collect();
    let netmask = String::from_utf16_lossy(netmask);
    // PARITY: the x64 `shl` uses the low 5 bits of the count.
    let bits = wtoi(&netmask).cast_unsigned() & 31;
    Some(CidrAddress {
        address: inet_addr(&address),
        netmask: !(u32::MAX << bits),
    })
}

/// PDB `Network::GetAddressStringW` for one IPv4 address: the dotted form of the `in_addr` bytes.
pub(crate) fn address_string(address: u32) -> String {
    let [a, b, c, d] = address.to_le_bytes();
    format!("{a}.{b}.{c}.{d}")
}

impl Daemon {
    /// PDB: `Daemon::setInternalAddressRange` (GameDaemon 0x68dcc0).
    ///
    /// A null or empty text gives false. A parse fail logs an error and gives false. Else the internal range
    /// is set. `short_name` is `Daemon::ShortName()` for the log.
    pub fn set_internal_address_range(&mut self, short_name: &str, internal_cidr: Option<&[u16]>) -> bool {
        let Some(text) = internal_cidr.filter(|t| t.first().is_some_and(|&c| c != 0)) else {
            return false;
        };
        let Some(cidr) = parse_cidr_address(text) else {
            tracing::error!(
                "[{short_name}], cannot set CIDR address; parse failed, internal:{}",
                String::from_utf16_lossy(&text[..crate::wide::wcslen(text)])
            );
            return false;
        };
        self.set_internal_cidr = true;
        self.internal_cidr = cidr;
        true
    }

    /// PDB: `Daemon::setPublicAddressRange` (GameDaemon 0x68dd50).
    ///
    /// A null or empty text gives false. A parse fail logs an error and gives false. Else the public range is
    /// set. `short_name` is `Daemon::ShortName()` for the log.
    pub fn set_public_address_range(&mut self, short_name: &str, public_cidr: Option<&[u16]>) -> bool {
        let Some(text) = public_cidr.filter(|t| t.first().is_some_and(|&c| c != 0)) else {
            return false;
        };
        let Some(cidr) = parse_cidr_address(text) else {
            tracing::error!(
                "[{short_name}], cannot set CIDR address; parse failed, public:{}",
                String::from_utf16_lossy(&text[..crate::wide::wcslen(text)])
            );
            return false;
        };
        self.set_public_cidr = true;
        self.public_cidr = cidr;
        true
    }

    /// PDB: `getInternalAddress` (GameDaemon 0x1a4fe0). The publisher library C API gives `Daemon::Instance->internalAddress`.
    // LIFT: the C++ reads the global `Daemon::Instance`. The caller of this port owns the one `Daemon` (R4).
    pub const fn get_internal_address(&self) -> u32 {
        self.internal_address
    }

    /// PDB: `getPublicAddress` (GameDaemon 0x1a4ff0). The publisher library C API gives `Daemon::Instance->publicAddress`.
    // LIFT: the C++ reads the global `Daemon::Instance`. The caller of this port owns the one `Daemon` (R4).
    pub const fn get_public_address(&self) -> u32 {
        self.public_address
    }

    /// PDB: `Daemon::SetPublicAddressWithSetting` (GameDaemon 0x68d9e0).
    ///
    /// // BUG: ❓ the C++ `wcsncpy` copies only 4 characters (HR shows the count 4), with no
    /// terminator. The rest of `publicAddrString` keeps its old value.
    pub fn set_public_address_with_setting(&mut self, address: u32) {
        self.public_address = address;
        let text: Vec<u16> = address_string(address).encode_utf16().collect();
        for (i, slot) in self.public_addr_string.iter_mut().take(4).enumerate() {
            // PARITY: wcsncpy pads with 0 when the source is shorter than the count.
            *slot = text.get(i).copied().unwrap_or(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_4_characters_and_keeps_the_rest() {
        let mut d = Daemon {
            public_addr_string: [u16::from(b'x'); 20],
            ..Daemon::default()
        };
        d.set_public_address_with_setting(u32::from_le_bytes([192, 168, 0, 1]));
        assert_eq!(d.public_address, u32::from_le_bytes([192, 168, 0, 1]));
        let expect: Vec<u16> = "192.".encode_utf16().collect();
        assert_eq!(&d.public_addr_string[..4], expect.as_slice());
        assert_eq!(d.public_addr_string[4], u16::from(b'x'));
    }

    #[test]
    fn parse_cidr_address_branches() {
        use crate::wide::utf16;
        assert_eq!(
            parse_cidr_address(&utf16("10.1.2.3/24")),
            Some(CidrAddress {
                address: u32::from_le_bytes([10, 1, 2, 3]),
                netmask: 0x00FF_FFFF,
            })
        );
        assert_eq!(parse_cidr_address(&utf16("10.1.2.3")), None, "no mask");
        assert_eq!(parse_cidr_address(&utf16("/24")), None, "one token");
        let skip = parse_cidr_address(&utf16("//1.2.3.4//8")).unwrap();
        assert_eq!(skip.netmask, 0xFF, "empty tokens are skipped");
        assert_eq!(
            parse_cidr_address(&utf16("1.2.3.4/32")).unwrap().netmask,
            0,
            "shift count 32 is 0"
        );
        assert_eq!(parse_cidr_address(&utf16("1.2.3.4/0")).unwrap().netmask, 0);
        assert_eq!(
            parse_cidr_address(&utf16("bad/8")).unwrap().address,
            u32::MAX,
            "INADDR_NONE"
        );
        assert_eq!(wtoi(" -5x"), -5);
        assert_eq!(wtoi("99999999999"), i32::MAX);
    }

    #[test]
    fn set_address_range_branches() {
        use crate::wide::utf16;
        let mut d = Daemon::default();
        assert!(!d.set_internal_address_range("gamed", None), "null");
        assert!(!d.set_internal_address_range("gamed", Some(&[0])), "empty");
        assert!(
            !d.set_internal_address_range("gamed", Some(&utf16("1.2.3.4"))),
            "parse fail"
        );
        assert!(!d.set_internal_cidr);
        assert!(d.set_internal_address_range("gamed", Some(&utf16("1.2.3.4/16"))));
        assert!(d.set_internal_cidr);
        assert_eq!(d.internal_cidr.netmask, 0xFFFF);
        assert!(!d.set_public_address_range("gamed", None), "null");
        assert!(!d.set_public_address_range("gamed", Some(&[])), "empty");
        assert!(
            !d.set_public_address_range("gamed", Some(&utf16("x"))),
            "parse fail"
        );
        assert!(d.set_public_address_range("gamed", Some(&utf16("5.6.7.8/8"))));
        assert!(d.set_public_cidr);
        assert_eq!(d.public_cidr.address, u32::from_le_bytes([5, 6, 7, 8]));
    }

    #[test]
    fn publisher_address_getters() {
        let d = Daemon {
            public_address: u32::from_le_bytes([1, 2, 3, 4]),
            internal_address: u32::from_le_bytes([10, 0, 0, 9]),
            ..Daemon::default()
        };
        assert_eq!(d.get_public_address(), u32::from_le_bytes([1, 2, 3, 4]));
        assert_eq!(d.get_internal_address(), u32::from_le_bytes([10, 0, 0, 9]));
    }

    #[test]
    fn address_string_is_dotted_in_addr() {
        assert_eq!(address_string(u32::from_le_bytes([10, 0, 0, 7])), "10.0.0.7");
    }
}
