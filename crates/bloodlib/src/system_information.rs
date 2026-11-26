//! System information: the pure parts.
//!
//! C++ source: `Server/BloodLib/source/SystemInformation.cpp` (class `SysInfo`).
//! The C++ functions call the operating system (`GetSystemInfo`,
//! `gethostname`, `getaddrinfo`, `GetAdaptersAddresses`). The Rust host makes
//! those calls. This module has the data and the rules.

/// The values of `SysInfo::Get`. The host fills them at start.
///
/// PDB: `SysInfo::_ProcessorCount`, `SysInfo::_PageSize`, `SysInfo::_Granularity`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SysInfo {
    /// PDB: `SysInfo::ProcessorCount`.
    pub processor_count: i32,
    /// PDB: `SysInfo::MemoryPageSize`.
    pub page_size: i32,
    /// PDB: `SysInfo::MemnoryAllocationGranularity` (PDB spelling).
    pub granularity: i32,
}

/// PDB: the result values of `SysInfo::Hostname` and `SysInfo::IpAddress`.
// LIFT: names. The PDB has no enum for these values.
pub mod result {
    /// `Hostname`: success.
    pub const HOSTNAME_OK: i32 = 0;
    /// `IpAddress`: success.
    pub const IP_ADDRESS_OK: i32 = 1;
    /// An argument is invalid.
    pub const INVALID_ARGUMENT: i32 = 3;
    /// `WSAStartup` failed.
    pub const NETWORK_START_FAILED: i32 = 4;
    /// The host name lookup failed.
    pub const LOOKUP_FAILED: i32 = 5;
}

/// Gives the host name with no domain: the text before the first `.`.
///
/// PDB: `SysInfo::Hostname` (SmartCouponDaemon 0x1FB80), the loop after the lookup.
pub fn hostname_without_domain(hostname: &str) -> &str {
    hostname.split('.').next().unwrap_or(hostname)
}

/// A list of IPv4 addresses with a fixed capacity and no duplicates.
///
/// PDB: the `address` and `count` arguments of `SysInfo::IpAddress`
/// (SmartCouponDaemon 0x1FCE0). The C++ function adds the addresses of
/// `getaddrinfo`, then `gethostbyname`, then the adapters, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressList {
    address: Vec<u32>,
    capacity: usize,
}

impl AddressList {
    /// Makes an empty list. `None` if `capacity` is 0 (the C++ function gives 3).
    pub fn new(capacity: usize) -> Option<Self> {
        (capacity > 0).then(|| Self {
            address: Vec::with_capacity(capacity),
            capacity,
        })
    }

    // LIFT: name. Inline helper of `SysInfo::IpAddress` with no PDB name (0x1FCE0).
    /// Adds `value` if it is not in the list and there is space.
    pub fn add_unique_address(&mut self, value: u32) {
        if self.address.len() < self.capacity && !self.address.contains(&value) {
            self.address.push(value);
        }
    }

    /// The addresses, in the order of the first `add_unique_address` of each.
    pub fn as_slice(&self) -> &[u32] {
        &self.address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_cuts_at_first_dot() {
        assert_eq!(hostname_without_domain("bns01.example.internal"), "bns01");
        assert_eq!(hostname_without_domain("bns01"), "bns01");
        assert_eq!(hostname_without_domain(".x"), "");
        assert_eq!(hostname_without_domain(""), "");
    }

    #[test]
    fn ip_address_list_is_unique_and_bounded() {
        assert!(AddressList::new(0).is_none());
        let mut list = AddressList::new(3).unwrap();
        for value in [5, 7, 5, 9, 7, 11, 13] {
            list.add_unique_address(value);
        }
        assert_eq!(list.as_slice(), &[5, 7, 9]);
    }
}
