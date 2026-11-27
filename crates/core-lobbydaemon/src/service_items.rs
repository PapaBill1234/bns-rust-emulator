//! The item data id lists of the lobby service items. C++ file: `LobbyDaemon.cpp`.

/// PDB: `LobbyDaemon::ServiceItemType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ServiceItemType(pub i32);

impl ServiceItemType {
    /// PDB: `SERVICEITEMTYPE_CHANGE_CHARACTER_APPEARANCE`.
    pub const CHANGE_CHARACTER_APPEARANCE: Self = Self(0);
    /// PDB: `SERVICEITEMTYPE_RENAME_CHARACTER`.
    pub const RENAME_CHARACTER: Self = Self(1);
    /// PDB: `SERVICEITEMTYPE_ADD_SLOT`.
    pub const ADD_SLOT: Self = Self(2);
    /// PDB: `SERVICEITEMTYPE_CHANGE_USER_NAME`.
    pub const CHANGE_USER_NAME: Self = Self(3);
    /// PDB: `SERVICEITEMTYPE_EXTEND_JUMPING_CHARACTER_CREATION_QUOTA`.
    pub const EXTEND_JUMPING_CHARACTER_CREATION_QUOTA: Self = Self(4);
    /// PDB: `SERVICEITEMTYPE_CHANGE_CHARACTER_SEX`.
    pub const CHANGE_CHARACTER_SEX: Self = Self(5);
    /// PDB: `SERVICEITEMTYPE_CHANGE_CHARACTER_RACE`.
    pub const CHANGE_CHARACTER_RACE: Self = Self(6);
    /// PDB: `SERVICEITEMTYPE_RENAME_CHARACTER_BY_SYSTEM`.
    pub const RENAME_CHARACTER_BY_SYSTEM: Self = Self(7);
    /// PDB: `SERVICEITEMTYPE_MAX`.
    pub const MAX: Self = Self(8);

    /// The list index of a valid type. C++: `static_cast<unsigned int>(type) > SERVICEITEMTYPE_RENAME_CHARACTER_BY_SYSTEM`
    /// is the invalid case.
    // LIFT: no PDB name. The range test of `ServiceItems::Add` (0x99ac0) and `CheckServiceItemDataId` (0x9f340).
    fn index(self) -> Option<usize> {
        usize::try_from(self.0).ok().filter(|&i| i < 8)
    }
}

/// PDB: `ServiceItems`. One sorted item data id list for each service item type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceItems {
    /// PDB: `_idList`.
    pub id_list: [Vec<u32>; 8],
}

/// C++ `_wtoi`: skip white space, read a sign and the decimal digits, stop at the first other character.
// LIFT: no PDB name. CRT function. ❓ The VS2010 CRT result on an overflow is not checked; this helper saturates.
fn wtoi(token: &str) -> i32 {
    let s = token.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (negative, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut value: i64 = 0;
    for b in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(b - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    i32::try_from(value.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
}

impl ServiceItems {
    /// PDB: `ServiceItems::Add` (LobbyDaemon 0x99ac0).
    ///
    /// Adds the ids of a `;` list to the list of `ty` and sorts the list. `None` is the C++ null string.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "caller LobbyDaemon::onStart not ported")
    )]
    pub(crate) fn add(&mut self, ty: ServiceItemType, id_list_string: Option<&str>) -> bool {
        let (Some(index), Some(source)) = (ty.index(), id_list_string) else {
            tracing::error!(
                r#type = ty.0,
                source_str = id_list_string.unwrap_or("null"),
                "[lobby], add service item id candidates fail; invalid param"
            );
            return false;
        };
        if !source.is_empty() {
            let id_list = &mut self.id_list[index];
            // C++: `wcstok_s` skips empty tokens.
            for token in source.split(';').filter(|t| !t.is_empty()) {
                let id = wtoi(token).cast_unsigned();
                if id == 0 {
                    // LIFT: the ids that were added before stay in the list (the original has no rollback).
                    tracing::error!(
                        token,
                        r#type = ty.0,
                        "[lobby], add service item id candidates fail; not numeric token exists"
                    );
                    return false;
                }
                id_list.push(id);
            }
            id_list.sort_unstable();
        }
        tracing::debug!(
            r#type = ty.0,
            source,
            "[lobby], add service item id candidates ok"
        );
        true
    }
}

/// PDB: `LobbyDaemon::CheckServiceItemDataId` (LobbyDaemon 0x9f340).
///
/// True when `item_data_id` is in the list of `ty`. `service_items` is the C++ `_serviceItems` (null = `None`).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "caller HandleLobbyLobbyGate_* service item handlers not ported"
    )
)]
pub(crate) fn check_service_item_data_id(
    service_items: Option<&ServiceItems>,
    ty: ServiceItemType,
    item_data_id: u32,
) -> bool {
    let (Some(items), Some(index)) = (service_items, ty.index()) else {
        return false;
    };
    // C++: an inline `std::binary_search`.
    items.id_list[index].binary_search(&item_data_id).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_invalid_type_or_null_fails() {
        let mut s = ServiceItems::default();
        assert!(!s.add(ServiceItemType::MAX, Some("1")));
        assert!(!s.add(ServiceItemType(-1), Some("1")));
        assert!(!s.add(ServiceItemType::ADD_SLOT, None));
        assert_eq!(s, ServiceItems::default());
    }

    #[test]
    fn add_empty_string_is_ok() {
        let mut s = ServiceItems::default();
        assert!(s.add(ServiceItemType::ADD_SLOT, Some("")));
        assert_eq!(s, ServiceItems::default());
    }

    #[test]
    fn add_sorts_and_skips_empty_tokens() {
        let mut s = ServiceItems::default();
        assert!(s.add(ServiceItemType::RENAME_CHARACTER_BY_SYSTEM, Some(";30;;10; 20x;")));
        assert_eq!(s.id_list[7], [10, 20, 30]);
        assert!(s.add(ServiceItemType::RENAME_CHARACTER_BY_SYSTEM, Some("5;-1")));
        assert_eq!(s.id_list[7], [5, 10, 20, 30, u32::MAX]);
    }

    #[test]
    fn add_not_numeric_token_fails_and_keeps_earlier_ids() {
        let mut s = ServiceItems::default();
        assert!(!s.add(ServiceItemType::CHANGE_USER_NAME, Some("7;abc;9")));
        assert_eq!(s.id_list[3], [7]);
    }

    #[test]
    fn wtoi_saturates() {
        assert_eq!(wtoi("99999999999"), i32::MAX);
        assert_eq!(wtoi("-99999999999"), i32::MIN);
        assert_eq!(wtoi("+12"), 12);
    }

    #[test]
    fn check_service_item_data_id_branches() {
        let mut s = ServiceItems::default();
        assert!(s.add(ServiceItemType::ADD_SLOT, Some("4;2;8")));
        assert!(!check_service_item_data_id(None, ServiceItemType::ADD_SLOT, 2));
        assert!(!check_service_item_data_id(Some(&s), ServiceItemType::MAX, 2));
        assert!(check_service_item_data_id(Some(&s), ServiceItemType::ADD_SLOT, 8));
        assert!(!check_service_item_data_id(
            Some(&s),
            ServiceItemType::ADD_SLOT,
            5
        ));
        assert!(!check_service_item_data_id(
            Some(&s),
            ServiceItemType::ADD_SLOT,
            9
        ));
    }
}
