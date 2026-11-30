//! `Inventory.cpp` (lift file `inventory_cpp_1.cpp`): `Inventory::Initialize`, `GetSkillSkinSetItemInfo` and
//! `AddRevealItemAbility` of the card gd-12.
//!
//! LIFT: the functions read the tables 186, 204 and 120 and allocate the depot slots. Those are not ported.
//! [`InventoryHost`] is the seam for the tables and the alerts. The allocation of a depot can not fail in the
//! port (the C++ stops with an error line when the allocation gives null).

use crate::item_remaster::EffectRecordItemAbility;

/// LIFT: no PDB name. The number of depots of `Inventory::_depotList` (`inventory.h`). Depot 0 is not a
/// real depot.
pub const DEPOT_COUNT: usize = 13;

/// PDB: `Inventory::Slot` (size 0x8). The port keeps the item handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventorySlot {
    /// LIFT: the item of the slot (the `Item *`), as a handle.
    pub item: Option<u64>,
}

/// PDB: `Inventory::Depot`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InventoryDepot {
    /// PDB: `Inventory::Depot::capacity`.
    pub capacity: i16,
    /// PDB: `Inventory::Depot::occupiedPosCount`.
    pub occupied_pos_count: i32,
    /// PDB: `Inventory::Depot::slots` (`capacity` slots, zeroed).
    pub slots: Vec<InventorySlot>,
    /// PDB: `Inventory::Depot::occupiedPos` (`capacity` flags, false).
    pub occupied_pos: Vec<bool>,
}

/// PDB: `Inventory::SetItemInfo` (size 0x10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetItemInfo {
    /// PDB: `Inventory::SetItemInfo::setItemKey` (+0x0).
    pub set_item_key: u64,
    /// PDB: `Inventory::SetItemInfo::setItemCount` (+0x8).
    pub set_item_count: i32,
}

/// PDB: `Inventory` (the fields that the ported functions read and write).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    /// PDB: `Inventory::owner` (the `GameObject::Id` of the pc). `None` is a null pointer.
    pub owner: Option<u64>,
    /// PDB: `Inventory::_depotList` (13).
    pub depot_list: Vec<InventoryDepot>,
    /// PDB: `Inventory::_setItemList` (38).
    pub set_item_list: Vec<SetItemInfo>,
    /// PDB: `Inventory::_setItemListCount`. The number of entries of `set_item_list` that are in use.
    pub set_item_list_count: i8,
}

/// LIFT: the view of `Data::InventorySetItemRecord` (table 186): the skill skin keys of the set item counts
/// 1 to 10 (+0x3D8 to +0x420).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetItemRecordView {
    /// `count_N_skill_skin`.
    pub count_skill_skin: [u64; 10],
}

/// LIFT: the view of `Data::SkillSkinRecord` (table 204): the id (+0x8, `Key::id`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillSkinRecordView {
    /// PDB: `Data::SkillSkinRecord::Key::id`.
    pub id: i16,
}

/// LIFT: `Data::ItemRandomAbilitySlotRecord` (table 120). ❓ The PDB types of the two fields are not looked
/// up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemRandomAbilitySlotRecord {
    /// The ability sequence of the slot.
    pub ability: i8,
    /// The maximum value of the slot.
    pub value_max: i32,
}

/// LIFT: the potential values of the item record (+0x9E8 to +0x664; the view of 0x4c1150).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RevealPotential {
    /// `potential_defend_power_equip_value` (+1570).
    pub potential_defend_power_equip_value: i16,
    /// `potential_defend_resist_power_equip_value` (+1572).
    pub potential_defend_resist_power_equip_value: i16,
    /// `potential_attack_hit_base_percent` (+1574).
    pub potential_attack_hit_base_percent: i16,
    /// `potential_attack_hit_value` (+1576).
    pub potential_attack_hit_value: i16,
    /// `potential_attack_pierce_value` (+1578).
    pub potential_attack_pierce_value: i16,
    /// `potential_attack_critical_base_percent` (+1580).
    pub potential_attack_critical_base_percent: i16,
    /// `potential_attack_critical_damage_percent` (+1582).
    pub potential_attack_critical_damage_percent: i16,
    /// `potential_attack_critical_value` (+1584).
    pub potential_attack_critical_value: i16,
    /// `potential_defend_critical_base_percent` (+1586).
    pub potential_defend_critical_base_percent: i16,
    /// `potential_defend_critical_value` (+1588).
    pub potential_defend_critical_value: i16,
    /// `potential_defend_dodge_base_percent` (+1590).
    pub potential_defend_dodge_base_percent: i16,
    /// `potential_defend_dodge_value` (+1592).
    pub potential_defend_dodge_value: i16,
    /// `potential_defend_parry_base_percent` (+1594).
    pub potential_defend_parry_base_percent: i16,
    /// `potential_defend_parry_value` (+1596).
    pub potential_defend_parry_value: i16,
    /// `potential_attack_stiff_duration_base_percent` (+1598).
    pub potential_attack_stiff_duration_base_percent: i16,
    /// `potential_attack_stiff_duration_value` (+1600).
    pub potential_attack_stiff_duration_value: i16,
    /// `potential_defend_stiff_duration_base_percent` (+1602).
    pub potential_defend_stiff_duration_base_percent: i16,
    /// `potential_defend_stiff_duration_value` (+1604).
    pub potential_defend_stiff_duration_value: i16,
    /// `potential_cast_duration_base_percent` (+1606).
    pub potential_cast_duration_base_percent: i16,
    /// `potential_cast_duration_value` (+1608).
    pub potential_cast_duration_value: i16,
    /// `potential_defend_physical_damage_reduce_percent` (+1610).
    pub potential_defend_physical_damage_reduce_percent: i16,
    /// `potential_defend_force_damage_reduce_percent` (+1612).
    pub potential_defend_force_damage_reduce_percent: i16,
    /// `potential_attack_damage_modify_percent` (+1614).
    pub potential_attack_damage_modify_percent: i16,
    /// `potential_attack_damage_modify_diff` (+1616).
    pub potential_attack_damage_modify_diff: i16,
    /// `potential_defend_damage_modify_percent` (+1618).
    pub potential_defend_damage_modify_percent: i16,
    /// `potential_defend_damage_modify_diff` (+1620).
    pub potential_defend_damage_modify_diff: i16,
    /// `potential_attack_concentrate_value` (+1622).
    pub potential_attack_concentrate_value: i16,
    /// `potential_defend_perfect_parry_reduce_percent` (+1624).
    pub potential_defend_perfect_parry_reduce_percent: i16,
    /// `potential_defend_counter_reduce_percent` (+1626).
    pub potential_defend_counter_reduce_percent: i16,
    /// `potential_max_hp` (+1628).
    pub potential_max_hp: i32,
    /// `potential_hp_regen` (+1632).
    pub potential_hp_regen: i32,
    /// `potential_hp_regen_combat` (+1636).
    pub potential_hp_regen_combat: i32,
}

/// LIFT: the view of `Data::ItemRecord` / `Data::ItemRecordGem` of 0x4c1150. The ability values have the
/// field names of the lift view (the offsets 1404 to 1518 are the offsets of `CalcItemAbilityDetach`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RevealItemRecord {
    /// PDB: `DrEl::subtype` (+0x02).
    pub subtype: i16,
    /// The ability values of the record (+1404 to +1518). Only the fields that `AddRevealItemAbility` reads.
    pub ability: EffectRecordItemAbility,
    /// The potential values.
    pub potential: RevealPotential,
    /// PDB: `ItemRecordGem::gem_type` (+2000).
    pub gem_type: i8,
    /// LIFT: `ItemRecordGem::main_ability_fixed` (+2312). ❓ PDB name not looked up.
    pub main_ability_fixed: u64,
    /// LIFT: `ItemRecordGem::sub_ability_fixed` (+2320). ❓ PDB name not looked up.
    pub sub_ability_fixed: u64,
    /// LIFT: `ItemRecordGem::sub_ability_random` (+2336, 5). ❓ PDB name not looked up.
    pub sub_ability_random: [u64; 5],
}

/// The alerts of the inventory functions (`AlertSender::Write`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryAlert {
    /// "Initialize fail; capacity zero".
    CapacityZero(i32),
    /// "GetSkillSkinSetItemInfo failed; not found set item data".
    NoSetItemData(i16, u64),
}

/// The seam of the inventory functions.
pub trait InventoryHost {
    /// Table 186: the set item record of the key.
    fn set_item_record(&self, key: u64) -> Option<SetItemRecordView>;
    /// Table 204: the skill skin record of the key.
    fn skill_skin_record(&self, key: u64) -> Option<SkillSkinRecordView>;
    /// Table 120: the random ability slot record of the key.
    fn random_ability_slot(&self, key: u64) -> Option<ItemRandomAbilitySlotRecord>;
    /// `AlertSender::Write`.
    fn alert(&mut self, alert: InventoryAlert);
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

impl Inventory {
    /// LIFT: no PDB name. An inventory with 13 empty depots and 38 empty set item entries.
    pub fn new() -> Self {
        Self {
            owner: None,
            depot_list: vec![InventoryDepot::default(); DEPOT_COUNT],
            set_item_list: vec![SetItemInfo::default(); 38],
            set_item_list_count: 0,
        }
    }

    /// PDB: `Inventory::Initialize` (GameDaemon 0x4bf140).
    ///
    /// Keeps the owner and makes the depots 1 to 12 with the capacities. A capacity of 0 gives the error
    /// line and the alert, and an empty depot.
    pub fn initialize(
        &mut self,
        host: &mut impl InventoryHost,
        owner: Option<u64>,
        capacity: &[i16; DEPOT_COUNT],
    ) -> bool {
        self.owner = owner;
        for (depot, &count) in capacity.iter().enumerate().skip(1) {
            if count == 0 {
                tracing::error!("== CRASH == [inventory], Initialize fail; capacity zero");
                host.alert(InventoryAlert::CapacityZero(i32::try_from(depot).unwrap_or(0)));
            }
            // LIFT: the original allocates the slots and the position flags with zeros. The Rust allocator
            // stops the process on an out-of-memory error, thus the null test of the C++ is not here.
            let d = &mut self.depot_list[depot];
            d.slots = vec![InventorySlot::default(); usize::try_from(count.max(0)).unwrap_or(0)];
            d.occupied_pos = vec![false; usize::try_from(count.max(0)).unwrap_or(0)];
            d.capacity = count;
            d.occupied_pos_count = 0;
        }
        tracing::debug!("[inventory], Initialize");
        true
    }

    /// PDB: `Inventory::GetSkillSkinSetItemInfo` (GameDaemon 0x4c0ef0).
    ///
    /// Gives the set item entry that has the skill skin. A set item key with no record gives the error line
    /// and the alert, and the next entry is tested.
    pub fn get_skill_skin_set_item_info(
        &self,
        host: &mut impl InventoryHost,
        skill_skin_id: i16,
    ) -> Option<SetItemInfo> {
        let count = usize::try_from(self.set_item_list_count.max(0)).unwrap_or(0);
        for info in self.set_item_list.iter().take(count) {
            let Some(set_item) = host.set_item_record(info.set_item_key) else {
                tracing::error!(
                    "== CRASH == [inventory], skill-skin; GetSkillSkinSetItemInfo failed; not found set item data"
                );
                host.alert(InventoryAlert::NoSetItemData(skill_skin_id, info.set_item_key));
                continue;
            };
            for count in 1..=info.set_item_count.max(0) {
                let key = get_set_item_skill_skin(&set_item, count);
                if key == 0 {
                    continue;
                }
                if host.skill_skin_record(key).is_some_and(|r| r.id == skill_skin_id) {
                    return Some(*info);
                }
            }
        }
        None
    }
}

/// LIFT: no PDB name (`GetSetItemSkillSkin` is inlined in 0x4c0ef0). The skill skin key of the set item
/// count.
fn get_set_item_skill_skin(record: &SetItemRecordView, count: i32) -> u64 {
    usize::try_from(count)
        .ok()
        .filter(|&c| (1..=10).contains(&c))
        .and_then(|c| record.count_skill_skin.get(c - 1))
        .copied()
        .unwrap_or(0)
}

/// The fixed ability value of a gem for the sequence: the sum of the maximum values of the slots with the
/// sequence (main, sub and the random slots up to the first empty one).
fn gem_fixed_value(host: &impl InventoryHost, rec: &RevealItemRecord, item_ability_seq: i8) -> i32 {
    if rec.subtype != 3 || rec.gem_type != 3 {
        return 0;
    }
    let mut fixed = 0;
    let mut add = |key: u64| {
        if let Some(slot) = host.random_ability_slot(key)
            && slot.ability == item_ability_seq
        {
            fixed += slot.value_max;
        }
    };
    add(rec.main_ability_fixed);
    add(rec.sub_ability_fixed);
    for &key in &rec.sub_ability_random {
        if key == 0 {
            break;
        }
        add(key);
    }
    fixed
}

/// `LIFT_REVEAL_SHORT`: the value goes up to the potential of the record, minus the fixed gem value.
fn reveal_short(dst: &mut i16, value: i32, current: i16, potential: i16, fixed: i32) {
    if value.wrapping_add(i32::from(current)) < i32::from(potential).wrapping_sub(fixed) {
        *dst = low_i16(value.wrapping_add(i32::from(current)));
    } else {
        *dst = low_i16(i32::from(potential).wrapping_sub(fixed));
    }
}

/// `LIFT_REVEAL_INT`: the same for an int field.
fn reveal_int(dst: &mut i32, value: i32, current: i32, potential: i32, fixed: i32) {
    if value.wrapping_add(current) < potential.wrapping_sub(fixed) {
        *dst = value.wrapping_add(current);
    } else {
        *dst = potential.wrapping_sub(fixed);
    }
}

/// LIFT: no PDB name. `static_cast<short>` of an int.
fn low_i16(v: i32) -> i16 {
    i16::from_ne_bytes([v.to_le_bytes()[0], v.to_le_bytes()[1]])
}

/// PDB: `Inventory::AddRevealItemAbility` (GameDaemon 0x4c1150).
///
/// Adds `value` to the ability `item_ability_seq` of the item record, up to the potential of the record.
/// The fixed abilities of a gem (subtype 3, gem type 3) lower the potential. A sequence that is not in the
/// table gives the error line and `false`.
pub fn add_reveal_item_ability(
    host: &mut impl InventoryHost,
    dst: &mut EffectRecordItemAbility,
    src: &RevealItemRecord,
    item_ability_seq: i8,
    value: i32,
) -> bool {
    let fixed_value = gem_fixed_value(host, src, item_ability_seq);
    let rec = src;
    match item_ability_seq {
        2 => {
            reveal_short(
                &mut dst.defend_power_equip_value,
                value,
                rec.ability.defend_power_equip_value,
                rec.potential.potential_defend_power_equip_value,
                fixed_value,
            );
            true
        }
        3 => {
            reveal_short(
                &mut dst.defend_resist_power_equip_value,
                value,
                rec.ability.defend_resist_power_equip_value,
                rec.potential.potential_defend_resist_power_equip_value,
                fixed_value,
            );
            true
        }
        4 => {
            reveal_short(
                &mut dst.attack_hit_base_percent,
                value,
                rec.ability.attack_hit_base_percent,
                rec.potential.potential_attack_hit_base_percent,
                fixed_value,
            );
            true
        }
        5 => {
            reveal_short(
                &mut dst.attack_hit_value_equip,
                value,
                rec.ability.attack_hit_value_equip,
                rec.potential.potential_attack_hit_value,
                fixed_value,
            );
            true
        }
        6 => {
            reveal_short(
                &mut dst.attack_critical_base_percent,
                value,
                rec.ability.attack_critical_base_percent,
                rec.potential.potential_attack_critical_base_percent,
                fixed_value,
            );
            true
        }
        7 => {
            reveal_short(
                &mut dst.attack_critical_value_equip,
                value,
                rec.ability.attack_critical_value_equip,
                rec.potential.potential_attack_critical_value,
                fixed_value,
            );
            true
        }
        8 => {
            reveal_short(
                &mut dst.defend_critical_base_percent,
                value,
                rec.ability.defend_critical_base_percent,
                rec.potential.potential_defend_critical_base_percent,
                fixed_value,
            );
            true
        }
        9 => {
            reveal_short(
                &mut dst.defend_critical_value_equip,
                value,
                rec.ability.defend_critical_value_equip,
                rec.potential.potential_defend_critical_value,
                fixed_value,
            );
            true
        }
        10 => {
            reveal_short(
                &mut dst.defend_dodge_base_percent,
                value,
                rec.ability.defend_dodge_base_percent,
                rec.potential.potential_defend_dodge_base_percent,
                fixed_value,
            );
            true
        }
        11 => {
            reveal_short(
                &mut dst.defend_dodge_value_equip,
                value,
                rec.ability.defend_dodge_value_equip,
                rec.potential.potential_defend_dodge_value,
                fixed_value,
            );
            true
        }
        12 => {
            reveal_short(
                &mut dst.defend_parry_base_percent,
                value,
                rec.ability.defend_parry_base_percent,
                rec.potential.potential_defend_parry_base_percent,
                fixed_value,
            );
            true
        }
        13 => {
            reveal_short(
                &mut dst.defend_parry_value_equip,
                value,
                rec.ability.defend_parry_value_equip,
                rec.potential.potential_defend_parry_value,
                fixed_value,
            );
            true
        }
        14 => {
            reveal_short(
                &mut dst.attack_stiff_duration_base_percent,
                value,
                rec.ability.attack_stiff_duration_base_percent,
                rec.potential.potential_attack_stiff_duration_base_percent,
                fixed_value,
            );
            true
        }
        15 => {
            reveal_short(
                &mut dst.attack_stiff_duration_value,
                value,
                rec.ability.attack_stiff_duration_value,
                rec.potential.potential_attack_stiff_duration_value,
                fixed_value,
            );
            true
        }
        16 => {
            reveal_short(
                &mut dst.defend_stiff_duration_base_percent,
                value,
                rec.ability.defend_stiff_duration_base_percent,
                rec.potential.potential_defend_stiff_duration_base_percent,
                fixed_value,
            );
            true
        }
        17 => {
            reveal_short(
                &mut dst.defend_stiff_duration_value,
                value,
                rec.ability.defend_stiff_duration_value,
                rec.potential.potential_defend_stiff_duration_value,
                fixed_value,
            );
            true
        }
        18 => {
            reveal_short(
                &mut dst.cast_duration_base_percent,
                value,
                rec.ability.cast_duration_base_percent,
                rec.potential.potential_cast_duration_base_percent,
                fixed_value,
            );
            true
        }
        19 => {
            reveal_short(
                &mut dst.cast_duration_value,
                value,
                rec.ability.cast_duration_value,
                rec.potential.potential_cast_duration_value,
                fixed_value,
            );
            true
        }
        20 => {
            reveal_short(
                &mut dst.defend_physical_damage_reduce_percent,
                value,
                rec.ability.defend_physical_damage_reduce_percent,
                rec.potential.potential_defend_physical_damage_reduce_percent,
                fixed_value,
            );
            true
        }
        21 => {
            reveal_short(
                &mut dst.defend_force_damage_reduce_percent,
                value,
                rec.ability.defend_force_damage_reduce_percent,
                rec.potential.potential_defend_force_damage_reduce_percent,
                fixed_value,
            );
            true
        }
        22 => {
            reveal_short(
                &mut dst.attack_damage_modify_percent,
                value,
                rec.ability.attack_damage_modify_percent,
                rec.potential.potential_attack_damage_modify_percent,
                fixed_value,
            );
            true
        }
        23 => {
            reveal_short(
                &mut dst.attack_damage_modify_diff,
                value,
                rec.ability.attack_damage_modify_diff,
                rec.potential.potential_attack_damage_modify_diff,
                fixed_value,
            );
            true
        }
        24 => {
            reveal_short(
                &mut dst.defend_damage_modify_percent,
                value,
                rec.ability.defend_damage_modify_percent,
                rec.potential.potential_defend_damage_modify_percent,
                fixed_value,
            );
            true
        }
        25 => {
            reveal_short(
                &mut dst.defend_damage_modify_diff,
                value,
                rec.ability.defend_damage_modify_diff,
                rec.potential.potential_defend_damage_modify_diff,
                fixed_value,
            );
            true
        }
        29 => {
            reveal_short(
                &mut dst.attack_pierce_value_equip,
                value,
                rec.ability.attack_pierce_value_equip,
                rec.potential.potential_attack_pierce_value,
                fixed_value,
            );
            true
        }
        30 => {
            reveal_short(
                &mut dst.attack_concentrate_value_equip,
                value,
                rec.ability.attack_concentrate_value_equip,
                rec.potential.potential_attack_concentrate_value,
                fixed_value,
            );
            true
        }
        31 => {
            reveal_short(
                &mut dst.defend_perfect_parry_reduce_percent,
                value,
                rec.ability.defend_perfect_parry_reduce_percent,
                rec.potential.potential_defend_perfect_parry_reduce_percent,
                fixed_value,
            );
            true
        }
        32 => {
            reveal_short(
                &mut dst.defend_counter_reduce_percent,
                value,
                rec.ability.defend_counter_reduce_percent,
                rec.potential.potential_defend_counter_reduce_percent,
                fixed_value,
            );
            true
        }
        33 => {
            reveal_short(
                &mut dst.attack_critical_damage_percent,
                value,
                rec.ability.attack_critical_damage_percent,
                rec.potential.potential_attack_critical_damage_percent,
                fixed_value,
            );
            true
        }
        26 => {
            reveal_int(
                &mut dst.max_hp_equip,
                value,
                rec.ability.max_hp_equip,
                rec.potential.potential_max_hp,
                fixed_value,
            );
            true
        }
        27 => {
            reveal_int(
                &mut dst.hp_regen_equip,
                value,
                rec.ability.hp_regen_equip,
                rec.potential.potential_hp_regen,
                fixed_value,
            );
            true
        }
        28 => {
            reveal_int(
                &mut dst.hp_regen_combat_equip,
                value,
                rec.ability.hp_regen_combat_equip,
                rec.potential.potential_hp_regen_combat,
                fixed_value,
            );
            true
        }
        _ => {
            tracing::error!("[inventory], AddRevealItemAbility failed, invalid item-ability-seq");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Recorder {
        sets: HashMap<u64, SetItemRecordView>,
        skins: HashMap<u64, SkillSkinRecordView>,
        slots: HashMap<u64, ItemRandomAbilitySlotRecord>,
        calls: Vec<String>,
    }

    impl InventoryHost for Recorder {
        fn set_item_record(&self, key: u64) -> Option<SetItemRecordView> {
            self.sets.get(&key).copied()
        }
        fn skill_skin_record(&self, key: u64) -> Option<SkillSkinRecordView> {
            self.skins.get(&key).copied()
        }
        fn random_ability_slot(&self, key: u64) -> Option<ItemRandomAbilitySlotRecord> {
            self.slots.get(&key).copied()
        }
        fn alert(&mut self, alert: InventoryAlert) {
            self.calls.push(format!("alert {alert:?}"));
        }
    }

    #[test]
    fn initialize_depots() {
        let mut h = Recorder::default();
        let mut inv = Inventory::new();
        let mut cap = [4i16; DEPOT_COUNT];
        cap[0] = 99;
        cap[5] = 0;
        assert!(inv.initialize(&mut h, Some(7), &cap));
        assert_eq!(inv.owner, Some(7));
        assert_eq!(inv.depot_list[1].capacity, 4);
        assert_eq!(inv.depot_list[1].slots.len(), 4);
        assert_eq!(inv.depot_list[1].occupied_pos.len(), 4);
        assert_eq!(inv.depot_list[1].occupied_pos_count, 0);
        assert_eq!(inv.depot_list[12].capacity, 4);
        // Depot 0 is not a depot: no change.
        assert_eq!(inv.depot_list[0].capacity, 0);
        assert!(inv.depot_list[0].slots.is_empty());
        // A capacity of 0 alerts and makes an empty depot.
        assert_eq!(
            (inv.depot_list[5].capacity, inv.depot_list[5].slots.len()),
            (0, 0)
        );
        assert_eq!(h.calls, ["alert CapacityZero(5)"]);
        assert_eq!(Inventory::new(), Inventory::default());
    }

    #[test]
    fn get_skill_skin_set_item_info_cases() {
        let mut h = Recorder::default();
        let mut inv = Inventory::new();
        assert!(inv.get_skill_skin_set_item_info(&mut h, 5).is_none());
        let rec = SetItemRecordView {
            count_skill_skin: [10, 0, 30, 0, 0, 0, 0, 0, 0, 0],
        };
        h.sets.insert(1, rec);
        h.sets.insert(2, rec);
        h.skins.insert(10, SkillSkinRecordView { id: 7 });
        h.skins.insert(30, SkillSkinRecordView { id: 5 });
        inv.set_item_list[0] = SetItemInfo {
            set_item_key: 1,
            set_item_count: 3,
        };
        inv.set_item_list[1] = SetItemInfo {
            set_item_key: 2,
            set_item_count: 1,
        };
        inv.set_item_list_count = 2;
        assert_eq!(
            inv.get_skill_skin_set_item_info(&mut h, 5),
            Some(inv.set_item_list[0])
        );
        assert_eq!(
            inv.get_skill_skin_set_item_info(&mut h, 7),
            Some(inv.set_item_list[0])
        );
        // The second entry has only the skin 10 (id 7).
        assert_eq!(inv.get_skill_skin_set_item_info(&mut h, 6), None);
        // An entry past the count in use is not read.
        h.sets.insert(
            4,
            SetItemRecordView {
                count_skill_skin: [50, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            },
        );
        h.skins.insert(50, SkillSkinRecordView { id: 9 });
        inv.set_item_list[2] = SetItemInfo {
            set_item_key: 4,
            set_item_count: 1,
        };
        assert_eq!(inv.get_skill_skin_set_item_info(&mut h, 9), None);
        inv.set_item_list_count = 3;
        assert_eq!(
            inv.get_skill_skin_set_item_info(&mut h, 9),
            Some(inv.set_item_list[2])
        );
        inv.set_item_list_count = 2;
        // A set item key with no record alerts and goes on.
        inv.set_item_list[1] = SetItemInfo {
            set_item_key: 9,
            set_item_count: 1,
        };
        assert_eq!(inv.get_skill_skin_set_item_info(&mut h, 6), None);
        assert_eq!(h.calls, ["alert NoSetItemData(6, 9)"]);
        // A count above 10 has no key.
        let rec = SetItemRecordView {
            count_skill_skin: [0, 0, 0, 0, 0, 0, 0, 0, 0, 40],
        };
        h.sets.insert(3, rec);
        h.skins.insert(40, SkillSkinRecordView { id: 8 });
        inv.set_item_list[0] = SetItemInfo {
            set_item_key: 3,
            set_item_count: 11,
        };
        assert_eq!(
            inv.get_skill_skin_set_item_info(&mut h, 8),
            Some(inv.set_item_list[0])
        );
        assert_eq!(get_set_item_skill_skin(&rec, 11), 0);
        assert_eq!(get_set_item_skill_skin(&rec, 0), 0);
    }

    fn record() -> RevealItemRecord {
        RevealItemRecord {
            ability: EffectRecordItemAbility {
                defend_power_equip_value: 10,
                max_hp_equip: 100,
                attack_concentrate_value_equip: 3,
                ..Default::default()
            },
            potential: RevealPotential {
                potential_defend_power_equip_value: 50,
                potential_max_hp: 500,
                potential_attack_concentrate_value: 9,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn add_reveal_item_ability_cases() {
        let mut h = Recorder::default();
        let rec = record();
        // Below the potential: the value goes up.
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 2, 20));
        assert_eq!(dst.defend_power_equip_value, 30);
        // Above the potential: the potential.
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 2, 100));
        assert_eq!(dst.defend_power_equip_value, 50);
        // An int field.
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 26, 200));
        assert_eq!(dst.max_hp_equip, 300);
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 26, 500));
        assert_eq!(dst.max_hp_equip, 500);
        // Each short arm reads its own field.
        for seq in 3..=25 {
            let mut dst = EffectRecordItemAbility::default();
            assert!(
                add_reveal_item_ability(&mut h, &mut dst, &rec, seq, 7),
                "seq {seq}"
            );
        }
        for seq in 29..=33 {
            let mut dst = EffectRecordItemAbility::default();
            assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, seq, 1));
        }
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 30, 2));
        assert_eq!(dst.attack_concentrate_value_equip, 5);
        // An invalid sequence gives false.
        for seq in [-1i8, 0, 1, 34, 100] {
            assert!(
                !add_reveal_item_ability(&mut h, &mut dst, &rec, seq, 1),
                "seq {seq}"
            );
        }
        // The zero potential of an unset field clamps the value to 0.
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 27, 5));
        assert_eq!(dst.hp_regen_equip, 0);
    }

    #[test]
    fn add_reveal_item_ability_gem() {
        let mut h = Recorder::default();
        h.slots.insert(
            1,
            ItemRandomAbilitySlotRecord {
                ability: 2,
                value_max: 5,
            },
        );
        h.slots.insert(
            2,
            ItemRandomAbilitySlotRecord {
                ability: 2,
                value_max: 7,
            },
        );
        h.slots.insert(
            3,
            ItemRandomAbilitySlotRecord {
                ability: 9,
                value_max: 100,
            },
        );
        h.slots.insert(
            4,
            ItemRandomAbilitySlotRecord {
                ability: 2,
                value_max: 1,
            },
        );
        let mut rec = record();
        rec.subtype = 3;
        rec.gem_type = 3;
        rec.main_ability_fixed = 1;
        rec.sub_ability_fixed = 2;
        rec.sub_ability_random = [3, 4, 0, 9, 9];
        // The fixed gem value for the sequence 2 is 5 + 7 + 1 (slot 3 is another sequence; the list stops
        // at the first empty key).
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 2, 100));
        assert_eq!(dst.defend_power_equip_value, 50 - 13);
        // The random slot 3 (ability 9, value 100) lowers the sequence 9 to the potential minus 100.
        let mut dst = EffectRecordItemAbility::default();
        rec.potential.potential_defend_critical_value = 20;
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 9, 100));
        assert_eq!(dst.defend_critical_value_equip, 20 - 100);
        // A sequence with no slot has no fixed value.
        let mut dst = EffectRecordItemAbility::default();
        rec.potential.potential_defend_dodge_base_percent = 20;
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 10, 100));
        assert_eq!(dst.defend_dodge_base_percent, 20);
        // Not a gem (subtype) or gem type 3: no fixed value.
        rec.subtype = 1;
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 2, 100));
        assert_eq!(dst.defend_power_equip_value, 50);
        rec.subtype = 3;
        rec.gem_type = 1;
        let mut dst = EffectRecordItemAbility::default();
        assert!(add_reveal_item_ability(&mut h, &mut dst, &rec, 2, 100));
        assert_eq!(dst.defend_power_equip_value, 50);
    }
}
