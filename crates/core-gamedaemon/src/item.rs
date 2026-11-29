//! `Item.cpp` and `Item.h` (lift files `item_cpp_1.cpp`, `item_h_2.cpp`): the weapon remaster getters and the
//! `ItemBase<Trait>` getters.
//!
//! The item property tables (`WeaponProperty`, `AccessoryProperty`) are not ported yet. The views keep only the
//! fields that the getters read.

/// PDB: `WeaponProperty::__remaster__`. The random effect fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponRemaster {
    /// PDB: `WeaponProperty::__remaster__::random_effect_id_1` to `random_effect_id_5`.
    pub random_effect_id: [i64; 5],
    /// PDB: `WeaponProperty::__remaster__::random_effect_group_id_1` to `random_effect_group_id_5`.
    pub random_effect_group_id: [i64; 5],
}

/// PDB: `WeaponItem`. Only the remaster part of the property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponItem {
    /// PDB: `WeaponProperty::Remaster` (through `ItemBase<WeaponTrait>::prop`).
    pub remaster: WeaponRemaster,
}

impl WeaponItem {
    /// PDB: `WeaponItem::R_GetRandomEffectId` (GameDaemon 0x5535f0). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_id(&self, group_index: i8) -> i64 {
        usize::try_from(group_index)
            .ok()
            .and_then(|i| self.remaster.random_effect_id.get(i).copied())
            .unwrap_or(0)
    }

    /// PDB: `WeaponItem::R_GetRandomEffectGroupId` (GameDaemon 0x5536a0). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_group_id(&self, group_index: i8) -> i64 {
        usize::try_from(group_index)
            .ok()
            .and_then(|i| self.remaster.random_effect_group_id.get(i).copied())
            .unwrap_or(0)
    }
}

/// LIFT: the item class values that `ItemBase<Trait>::GetClass` gives (item_h_2.cpp).
// ❓ The PDB enumerator names are not looked up.
pub mod item_class {
    /// LIFT: the grocery class (0x66ba90).
    pub const GROCERY: i8 = 3;
    /// LIFT: the gem class (0x66d510).
    pub const GEM: i8 = 4;
    /// LIFT: the accessory class (0x66edf0).
    pub const ACCESSORY: i8 = 5;
}

/// PDB: `ItemBase<WeaponTrait>`. Only the constant getter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponItemBase;

impl WeaponItemBase {
    /// PDB: `ItemBase<WeaponTrait>::GetFieldCount` (GameDaemon 0x668830).
    // ❓ The source can use `WeaponProperty::FIELD_COUNT`. The PDB gives no value for it. 48 is the exe value.
    pub fn get_field_count(&self) -> i16 {
        48
    }
}

/// PDB: `ItemBase<GroceryTrait>`. Only the constant getter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroceryItemBase;

impl GroceryItemBase {
    /// PDB: `ItemBase<GroceryTrait>::GetClass` (GameDaemon 0x66ba90).
    pub fn get_class(&self) -> i8 {
        item_class::GROCERY
    }
}

/// PDB: `ItemBase<GemTrait>`. Only the constant getter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GemItemBase;

impl GemItemBase {
    /// PDB: `ItemBase<GemTrait>::GetClass` (GameDaemon 0x66d510).
    pub fn get_class(&self) -> i8 {
        item_class::GEM
    }
}

/// PDB: `AccessoryProperty::__default__`. The fields that the getters read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessoryDefault {
    /// PDB: `AccessoryProperty::__default__::pos`.
    pub pos: u16,
    /// PDB: `AccessoryProperty::__default__::depot`.
    pub depot: u8,
    /// PDB: `AccessoryProperty::__default__::data_id`.
    pub data_id: i32,
    /// PDB: `AccessoryProperty::__default__::sequestration`.
    pub sequestration: bool,
}

/// PDB: `ItemBase<AccessoryTrait>`. Only the `Default` part of the property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessoryItemBase {
    /// PDB: `ItemBase<AccessoryTrait>::prop` (the `Default` group).
    pub default: AccessoryDefault,
}

impl AccessoryItemBase {
    /// PDB: `ItemBase<AccessoryTrait>::GetPos` (GameDaemon 0x668870).
    pub fn get_pos(&self) -> u16 {
        self.default.pos
    }

    /// PDB: `ItemBase<AccessoryTrait>::GetDepot` (GameDaemon 0x66baa0).
    pub fn get_depot(&self) -> u8 {
        self.default.depot
    }

    /// PDB: `ItemBase<AccessoryTrait>::GetDataId` (GameDaemon 0x66ede0).
    pub fn get_data_id(&self) -> i32 {
        self.default.data_id
    }

    /// PDB: `ItemBase<AccessoryTrait>::GetClass` (GameDaemon 0x66edf0).
    pub fn get_class(&self) -> i8 {
        item_class::ACCESSORY
    }

    /// PDB: `ItemBase<AccessoryTrait>::GetSequestration` (GameDaemon 0x66ee10).
    pub fn get_sequestration(&self) -> bool {
        self.default.sequestration
    }

    /// PDB: `AccessoryItem::GetDurability` (GameDaemon 0x6dcc40). An accessory has no durability: the getter
    /// gives 0.
    // ❓ The lift has no body for this address (the linker folds it with a getter of the same bytes). The value 0
    // follows the folded `xor eax, eax` shape of the lift card.
    pub fn get_durability(&self) -> i16 {
        0
    }

    /// PDB: `AccessoryItem::R_CheckEnchantTargetItem` (GameDaemon 0x68f080). An accessory is always a valid
    /// enchant target. The body is the folded `return true` (the same address as `postprocItemUsableRelation`).
    pub fn r_check_enchant_target_item(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapon() -> WeaponItem {
        WeaponItem {
            remaster: WeaponRemaster {
                random_effect_id: [11, 12, 13, 14, 15],
                random_effect_group_id: [21, 22, 23, 24, 25],
            },
        }
    }

    #[test]
    fn r_get_random_effect_id_cases() {
        let w = weapon();
        let got: Vec<i64> = (0..5).map(|i| w.r_get_random_effect_id(i)).collect();
        assert_eq!(got, vec![11, 12, 13, 14, 15]);
        assert_eq!(w.r_get_random_effect_id(5), 0);
        assert_eq!(w.r_get_random_effect_id(-1), 0);
    }

    #[test]
    fn r_get_random_effect_group_id_cases() {
        let w = weapon();
        let got: Vec<i64> = (0..5).map(|i| w.r_get_random_effect_group_id(i)).collect();
        assert_eq!(got, vec![21, 22, 23, 24, 25]);
        assert_eq!(w.r_get_random_effect_group_id(5), 0);
        assert_eq!(w.r_get_random_effect_group_id(-1), 0);
    }

    #[test]
    fn get_class_values() {
        assert_eq!(GroceryItemBase.get_class(), 3);
        assert_eq!(GemItemBase.get_class(), 4);
        assert_eq!(AccessoryItemBase::default().get_class(), 5);
        assert_eq!(WeaponItemBase.get_field_count(), 48);
    }

    #[test]
    fn accessory_getters() {
        let a = AccessoryItemBase {
            default: AccessoryDefault {
                pos: 7,
                depot: 2,
                data_id: 900,
                sequestration: true,
            },
        };
        assert_eq!(a.get_pos(), 7);
        assert_eq!(a.get_depot(), 2);
        assert_eq!(a.get_data_id(), 900);
        assert!(a.get_sequestration());
    }

    #[test]
    fn accessory_durability_and_enchant_target() {
        let a = AccessoryItemBase::default();
        assert_eq!(a.get_durability(), 0);
        assert!(a.r_check_enchant_target_item());
    }
}
