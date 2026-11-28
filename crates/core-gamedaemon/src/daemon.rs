//! `Daemon::SetPublicAddressWithSetting` (C++ `Daemon.cpp`).

/// LIFT: the part of `Daemon` that `set_public_address_with_setting` writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Daemon {
    /// PDB `publicAddress`. The IPv4 address in network byte order (as `in_addr`).
    pub public_address: u32,
    /// PDB `publicAddrString` (`wchar_t[20]`).
    pub public_addr_string: [u16; 20],
}

/// PDB `Network::GetAddressStringW` for one IPv4 address: the dotted form of the `in_addr` bytes.
pub(crate) fn address_string(address: u32) -> String {
    let [a, b, c, d] = address.to_le_bytes();
    format!("{a}.{b}.{c}.{d}")
}

impl Daemon {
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
    fn address_string_is_dotted_in_addr() {
        assert_eq!(address_string(u32::from_le_bytes([10, 0, 0, 7])), "10.0.0.7");
    }
}
