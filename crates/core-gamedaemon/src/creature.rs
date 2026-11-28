//! `Creature.cpp` (lift file `creature_cpp_2.cpp`): the badge slot getter of `Creature`.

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

/// PDB: `Creature`. Only the field that the ported getter reads.
// LIFT: the lift reads the field through a view (Prop.State at +0xD8, `activated_badge_page` at +0x378).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Creature {
    /// PDB: `CreatureProperty::__state__::activated_badge_page`.
    pub activated_badge_page: i8,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_activated_badge_equip_slot_pages() {
        let slot = |page| {
            Creature {
                activated_badge_page: page,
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
            }
            .get_activated_badge_equip_slot()
        };
        assert_eq!(slot(0), 0);
        assert_eq!(slot(4), 0);
        assert_eq!(slot(-1), 0);
    }
}
