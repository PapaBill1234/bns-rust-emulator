//! `Item.cpp` (lift file `item_cpp_1.cpp`) and `Inventory.cpp`: the accessory and gem remaster getters and the
//! gem slot test.

/// The random effect fields of a remaster property. PDB: `AccessoryProperty::__remaster__` and
/// `GemProperty::__remaster__` (fields `random_effect_id_1` .. `_5`, `random_effect_group_id_1` .. `_5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemasterRandomEffect {
    /// PDB: `random_effect_id_1` to `random_effect_id_5`.
    pub random_effect_id: [i64; 5],
    /// PDB: `random_effect_group_id_1` to `random_effect_group_id_5`.
    pub random_effect_group_id: [i64; 5],
}

impl RemasterRandomEffect {
    /// LIFT: the switch on the group index of the `R_GetRandomEffectId` bodies. A group index outside 0 to 4 gives 0.
    fn effect_id(&self, group_index: i8) -> i64 {
        usize::try_from(group_index)
            .ok()
            .and_then(|i| self.random_effect_id.get(i).copied())
            .unwrap_or(0)
    }

    /// LIFT: the switch on the group index of the `R_GetRandomEffectGroupId` bodies.
    fn group_id(&self, group_index: i8) -> i64 {
        usize::try_from(group_index)
            .ok()
            .and_then(|i| self.random_effect_group_id.get(i).copied())
            .unwrap_or(0)
    }
}

/// PDB: `AccessoryItem`. Only the remaster part of the property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessoryItem {
    /// PDB: `AccessoryProperty::Remaster`.
    pub remaster: RemasterRandomEffect,
}

impl AccessoryItem {
    /// PDB: `AccessoryItem::R_GetRandomEffectId` (GameDaemon 0x557fe0). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_id(&self, group_index: i8) -> i64 {
        self.remaster.effect_id(group_index)
    }

    /// PDB: `AccessoryItem::R_GetRandomEffectGroupId` (GameDaemon 0x558090). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_group_id(&self, group_index: i8) -> i64 {
        self.remaster.group_id(group_index)
    }
}

/// PDB: `GemItem`. Only the remaster part of the property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GemItem {
    /// PDB: `GemProperty::Remaster`.
    pub remaster: RemasterRandomEffect,
}

impl GemItem {
    /// PDB: `GemItem::R_GetRandomEffectId` (GameDaemon 0x558b50). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_id(&self, group_index: i8) -> i64 {
        self.remaster.effect_id(group_index)
    }

    /// PDB: `GemItem::R_GetRandomEffectGroupId` (GameDaemon 0x558ba0). A group index outside 0 to 4 gives 0.
    pub fn r_get_random_effect_group_id(&self, group_index: i8) -> i64 {
        self.remaster.group_id(group_index)
    }
}

/// PDB: `Inventory::IsActivatedGemSlot` (GameDaemon 0x4bec40).
///
/// Gem id 0 and the gem ids 65001 to 65011 are not an activated slot.
pub fn inventory_is_activated_gem_slot(gem_id: u32) -> bool {
    gem_id != 0 && !(65_001..=65_011).contains(&gem_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: RemasterRandomEffect = RemasterRandomEffect {
        random_effect_id: [11, 12, 13, 14, 15],
        random_effect_group_id: [21, 22, 23, 24, 25],
    };

    #[test]
    fn accessory_getters_switch_on_group_index() {
        let a = AccessoryItem { remaster: R };
        let ids: Vec<i64> = (0..5).map(|i| a.r_get_random_effect_id(i)).collect();
        let groups: Vec<i64> = (0..5).map(|i| a.r_get_random_effect_group_id(i)).collect();
        assert_eq!(ids, [11, 12, 13, 14, 15]);
        assert_eq!(groups, [21, 22, 23, 24, 25]);
        assert_eq!(a.r_get_random_effect_id(5), 0);
        assert_eq!(a.r_get_random_effect_group_id(-1), 0);
    }

    #[test]
    fn gem_getters_switch_on_group_index() {
        let g = GemItem { remaster: R };
        let ids: Vec<i64> = (0..5).map(|i| g.r_get_random_effect_id(i)).collect();
        let groups: Vec<i64> = (0..5).map(|i| g.r_get_random_effect_group_id(i)).collect();
        assert_eq!(ids, [11, 12, 13, 14, 15]);
        assert_eq!(groups, [21, 22, 23, 24, 25]);
        assert_eq!(g.r_get_random_effect_id(-1), 0);
        assert_eq!(g.r_get_random_effect_group_id(5), 0);
    }

    #[test]
    fn activated_gem_slot_excludes_0_and_65001_to_65011() {
        assert!(!inventory_is_activated_gem_slot(0));
        for id in 65_001..=65_011 {
            assert!(!inventory_is_activated_gem_slot(id), "{id}");
        }
        assert!(inventory_is_activated_gem_slot(1));
        assert!(inventory_is_activated_gem_slot(65_000));
        assert!(inventory_is_activated_gem_slot(65_012));
    }
}
