//! `Creature.cpp` and `Creature.h` (lift files `creature_cpp_2.cpp` and `creature_h.cpp`): the badge slot getter
//! and the changed property id sets of `Creature`.
//!
//! LIFT: R15 asks for one module for each C++ file. The two lift files hold the same class, thus they share this
//! module.

use std::collections::BTreeSet;

/// LIFT: the badge equip slot values (creature_cpp_2.cpp, from the pseudocode).
// ❓ The PDB enumerator names are not looked up.
pub mod badge_equip_slot {
    /// LIFT: `BADGE_EQUIP_SLOT_NONE` (no PDB name looked up).
    pub const NONE: i8 = 0;
    /// LIFT: `BADGE_EQUIP_SLOT_PAGE1` (no PDB name looked up).
    pub const PAGE1: i8 = 10;
    /// LIFT: `BADGE_EQUIP_SLOT_PAGE2` (no PDB name looked up).
    pub const PAGE2: i8 = 11;
    /// LIFT: `BADGE_EQUIP_SLOT_PAGE3` (no PDB name looked up).
    pub const PAGE3: i8 = 12;
}

/// PDB: `Creature`. Only the fields that the ported functions use.
// LIFT: the lift reads the fields through a view (Prop.State at +0xD8, `activated_badge_page` at +0x378).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Creature {
    /// PDB: `CreatureProperty::__state__::activated_badge_page`.
    pub activated_badge_page: i8,
    /// PDB: `Creature::_changedPropertyIdListSet` (+0xC08, `Creature::ChangedPropertyIdSet`).
    // LIFT: the C++ set orders the ids with `std::less<__int64>`. A `u16` widens to the same order.
    pub changed_property_id_list_set: BTreeSet<u16>,
    /// PDB: `Creature::_changedExtraPropertyIdListSet` (+0xC28, `Creature::ChangedPropertyIdSet`).
    pub changed_extra_property_id_list_set: BTreeSet<u16>,
}

impl Creature {
    /// PDB: `Creature::GetActivatedBadgeEquipSlot` (GameDaemon 0x2749f0).
    pub fn get_activated_badge_equip_slot(&self) -> i8 {
        match self.activated_badge_page {
            1 => badge_equip_slot::PAGE1,
            2 => badge_equip_slot::PAGE2,
            3 => badge_equip_slot::PAGE3,
            _ => badge_equip_slot::NONE,
        }
    }

    /// PDB: `Creature::AddChangedPropertyId` (GameDaemon 0x1d240). It adds the field id to the changed property
    /// set. An id that is in the set already does not change the set.
    pub fn add_changed_property_id(&mut self, field_id: u16) {
        self.changed_property_id_list_set.insert(field_id);
    }

    /// PDB: `Creature::AddChangedExtraPropertyId` (GameDaemon 0x1d280). It adds the field id to the changed extra
    /// property set. An id that is in the set already does not change the set.
    pub fn add_changed_extra_property_id(&mut self, field_id: u16) {
        self.changed_extra_property_id_list_set.insert(field_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_activated_badge_equip_slot_pages() {
        let slot = |page| {
            Creature {
                activated_badge_page: page,
                ..Default::default()
            }
            .get_activated_badge_equip_slot()
        };
        assert_eq!(slot(1), 10);
        assert_eq!(slot(2), 11);
        assert_eq!(slot(3), 12);
    }

    #[test]
    fn get_activated_badge_equip_slot_other() {
        let slot = |page| {
            Creature {
                activated_badge_page: page,
                ..Default::default()
            }
            .get_activated_badge_equip_slot()
        };
        assert_eq!(slot(0), 0);
        assert_eq!(slot(4), 0);
        assert_eq!(slot(-1), 0);
    }

    #[test]
    fn add_changed_property_id_set() {
        let mut c = Creature::default();
        c.add_changed_property_id(9);
        c.add_changed_property_id(2);
        c.add_changed_property_id(9);
        assert_eq!(
            c.changed_property_id_list_set.iter().copied().collect::<Vec<_>>(),
            vec![2, 9]
        );
        assert!(c.changed_extra_property_id_list_set.is_empty());
    }

    #[test]
    fn add_changed_extra_property_id_set() {
        let mut c = Creature::default();
        c.add_changed_extra_property_id(0xFFFF);
        c.add_changed_extra_property_id(0);
        c.add_changed_extra_property_id(0);
        assert_eq!(
            c.changed_extra_property_id_list_set
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            vec![0, 0xFFFF]
        );
        assert!(c.changed_property_id_list_set.is_empty());
    }
}
