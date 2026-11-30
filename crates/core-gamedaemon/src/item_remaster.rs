//! `Item.cpp` (lift file `item_cpp_1.cpp`): the remaster item functions of the card gd-12: the ability
//! detach, the level calculation, the custom parameter log, the spirit status log, the enchant roll and the
//! random option reset.
//!
//! LIFT: the functions read the tables 114 (item), 118 (item growth), 121 to 123 (random option), the
//! product type and the random helper. Those are not ported. [`RemasterItemHost`] is the seam. A test host
//! records each call.

/// LIFT: `PRODUCT_TYPE_REMASTER`.
pub const PRODUCT_TYPE_REMASTER: i16 = 2;

/// LIFT: `R_EnchantToItemResult` (PDB name).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum REnchantToItemResult {
    /// `R_ENCHANTTOITEMRESULT_SUCCESS`.
    Success = 0,
    /// `R_ENCHANTTOITEMRESULT_FAILURE`.
    #[default]
    Failure = 1,
    /// `R_ENCHANTTOITEMRESULT_ENCHANT_POINT_UP`.
    EnchantPointUp = 2,
    /// `R_ENCHANTTOITEMRESULT_ENCHANT_POINT_UP_CRACKED`.
    EnchantPointUpCracked = 3,
    /// `R_ENCHANTTOITEMRESULT_DESTROY_BY_CRACKED`.
    DestroyByCracked = 4,
    /// `R_ENCHANTTOITEMRESULT_DESTROY`.
    Destroy = 5,
}

/// LIFT: `R_RestoreEnchantFailedItemResult` (PDB name).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum RRestoreEnchantFailedItemResult {
    /// `R_RESTOREENCHANTFAILEDITEMRESULT_SUCCESS`.
    Success = 0,
    /// `R_RESTOREENCHANTFAILEDITEMRESULT_FAILURE`.
    #[default]
    Failure = 1,
}

/// LIFT: `R_PolishToItemReason` (PDB name).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum RPolishToItemReason {
    /// `R_POLISHTOITEMREASON_ENCHANT_LEVEL_UP`.
    #[default]
    EnchantLevelUp = 0,
    /// `R_POLISHTOITEMREASON_CLIENT_REQUEST`.
    ClientRequest = 1,
}

/// PDB: `Data::EffectRecordItemAbility`. The fields that `CalcItemAbilityDetach` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectRecordItemAbility {
    /// PDB: `Data::EffectRecordItemAbility::attack_power_equip_min`. The record offset is 1400.
    pub attack_power_equip_min: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_power_equip_max`. The record offset is 1402.
    pub attack_power_equip_max: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_power_equip_value`. The record offset is 1404.
    pub defend_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_resist_power_equip_value`. The record offset is 1406.
    pub defend_resist_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_hit_base_percent`. The record offset is 1408.
    pub attack_hit_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_hit_value`. The record offset is 1410.
    pub attack_hit_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_hit_value_equip`. The record offset is 1412.
    pub attack_hit_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_pierce_base_percent`. The record offset is 1414.
    pub attack_pierce_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_parry_pierce_percent`. The record offset is 1416.
    pub attack_parry_pierce_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_pierce_value`. The record offset is 1418.
    pub attack_pierce_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_pierce_value_equip`. The record offset is 1420.
    pub attack_pierce_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_base_percent`. The record offset is 1422.
    pub attack_critical_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_damage_percent`. The record offset is 1424.
    pub attack_critical_damage_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_value`. The record offset is 1426.
    pub attack_critical_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_value_equip`. The record offset is 1428.
    pub attack_critical_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_damage_value`. The record offset is 1430.
    pub attack_critical_damage_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_critical_damage_value_equip`. The record offset is 1432.
    pub attack_critical_damage_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_critical_base_percent`. The record offset is 1434.
    pub defend_critical_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_critical_damage_percent`. The record offset is 1436.
    pub defend_critical_damage_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_critical_value`. The record offset is 1438.
    pub defend_critical_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_critical_value_equip`. The record offset is 1440.
    pub defend_critical_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_dodge_base_percent`. The record offset is 1442.
    pub defend_dodge_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_dodge_value`. The record offset is 1444.
    pub defend_dodge_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_dodge_value_equip`. The record offset is 1446.
    pub defend_dodge_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_parry_base_percent`. The record offset is 1448.
    pub defend_parry_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_parry_value`. The record offset is 1450.
    pub defend_parry_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_parry_value_equip`. The record offset is 1452.
    pub defend_parry_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_stiff_duration_base_percent`. The record offset is 1454.
    pub attack_stiff_duration_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_stiff_duration_value`. The record offset is 1456.
    pub attack_stiff_duration_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_stiff_duration_base_percent`. The record offset is 1458.
    pub defend_stiff_duration_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_stiff_duration_value`. The record offset is 1460.
    pub defend_stiff_duration_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::cast_duration_base_percent`. The record offset is 1462.
    pub cast_duration_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::cast_duration_value`. The record offset is 1464.
    pub cast_duration_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_physical_damage_reduce_percent`. The record offset is 1466.
    pub defend_physical_damage_reduce_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_force_damage_reduce_percent`. The record offset is 1468.
    pub defend_force_damage_reduce_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_damage_modify_percent`. The record offset is 1470.
    pub attack_damage_modify_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_damage_modify_diff`. The record offset is 1472.
    pub attack_damage_modify_diff: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_damage_modify_percent`. The record offset is 1474.
    pub defend_damage_modify_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_damage_modify_diff`. The record offset is 1476.
    pub defend_damage_modify_diff: i16,
    /// PDB: `Data::EffectRecordItemAbility::max_hp`. The record offset is 1480.
    pub max_hp: i32,
    /// PDB: `Data::EffectRecordItemAbility::max_hp_equip`. The record offset is 1484.
    pub max_hp_equip: i32,
    /// PDB: `Data::EffectRecordItemAbility::max_guard_gauge`. The record offset is 1504.
    pub max_guard_gauge: i32,
    /// PDB: `Data::EffectRecordItemAbility::max_guard_gauge_equip`. The record offset is 1508.
    pub max_guard_gauge_equip: i32,
    /// PDB: `Data::EffectRecordItemAbility::hp_regen`. The record offset is 1488.
    pub hp_regen: i32,
    /// PDB: `Data::EffectRecordItemAbility::hp_regen_equip`. The record offset is 1492.
    pub hp_regen_equip: i32,
    /// PDB: `Data::EffectRecordItemAbility::hp_regen_combat`. The record offset is 1496.
    pub hp_regen_combat: i32,
    /// PDB: `Data::EffectRecordItemAbility::hp_regen_combat_equip`. The record offset is 1500.
    pub hp_regen_combat_equip: i32,
    /// PDB: `Data::EffectRecordItemAbility::job_ability_1`. The record offset is 1644.
    pub job_ability_1: i16,
    /// PDB: `Data::EffectRecordItemAbility::job_ability_2`. The record offset is 1646.
    pub job_ability_2: i16,
    /// PDB: `Data::EffectRecordItemAbility::heal_power_base_percent`. The record offset is 1648.
    pub heal_power_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::heal_power_value`. The record offset is 1650.
    pub heal_power_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::heal_power_diff`. The record offset is 1652.
    pub heal_power_diff: i32,
    /// PDB: `Data::EffectRecordItemAbility::aoe_defend_base_percent`. The record offset is 1656.
    pub aoe_defend_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::aoe_defend_power_value`. The record offset is 1658.
    pub aoe_defend_power_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::abnormal_attack_base_percent`. The record offset is 1660.
    pub abnormal_attack_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::abnormal_attack_power_value`. The record offset is 1662.
    pub abnormal_attack_power_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::abnormal_attack_power_value_equip`. The record offset is 1664.
    pub abnormal_attack_power_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::abnormal_defend_base_percent`. The record offset is 1666.
    pub abnormal_defend_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::abnormal_defend_power_value`. The record offset is 1668.
    pub abnormal_defend_power_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::hate_power_equip_value`. The record offset is 1670.
    pub hate_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::additional_exp_diff_by_kill`. The record offset is 1672.
    pub additional_exp_diff_by_kill: i16,
    /// PDB: `Data::EffectRecordItemAbility::additional_exp_percent_by_kill`. The record offset is 1674.
    pub additional_exp_percent_by_kill: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_concentrate_value`. The record offset is 1512.
    pub attack_concentrate_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_concentrate_value_equip`. The record offset is 1514.
    pub attack_concentrate_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_perfect_parry_reduce_percent`. The record offset is 1516.
    pub defend_perfect_parry_reduce_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::defend_counter_reduce_percent`. The record offset is 1518.
    pub defend_counter_reduce_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_attribute_value`. The record offset is 1520.
    pub attack_attribute_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_attribute_value_equip`. The record offset is 1522.
    pub attack_attribute_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::attack_attribute_base_percent`. The record offset is 1524.
    pub attack_attribute_base_percent: i16,
    /// PDB: `Data::EffectRecordItemAbility::pve_boss_level_npc_attack_power_equip_min`. The record offset is 1526.
    pub pve_boss_level_npc_attack_power_equip_min: i16,
    /// PDB: `Data::EffectRecordItemAbility::pve_boss_level_npc_attack_power_equip_max`. The record offset is 1528.
    pub pve_boss_level_npc_attack_power_equip_max: i16,
    /// PDB: `Data::EffectRecordItemAbility::pve_boss_level_npc_defend_power_equip_value`. The record offset is 1530.
    pub pve_boss_level_npc_defend_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::pvp_attack_power_equip_min`. The record offset is 1532.
    pub pvp_attack_power_equip_min: i16,
    /// PDB: `Data::EffectRecordItemAbility::pvp_attack_power_equip_max`. The record offset is 1534.
    pub pvp_attack_power_equip_max: i16,
    /// PDB: `Data::EffectRecordItemAbility::pvp_defend_power_equip_value`. The record offset is 1536.
    pub pvp_defend_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_attack_stiff_duration_equip_value`. The record offset is 1538.
    pub r_attack_stiff_duration_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_defend_stiff_duration_equip_value`. The record offset is 1540.
    pub r_defend_stiff_duration_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_aoe_defend_power_value_equip`. The record offset is 1542.
    pub r_aoe_defend_power_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_heal_power_equip_value`. The record offset is 1544.
    pub r_heal_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_defend_strength_equip_value`. The record offset is 1548.
    pub r_defend_strength_equip_value: i32,
    /// PDB: `Data::EffectRecordItemAbility::r_attack_precise_equip_value`. The record offset is 1552.
    pub r_attack_precise_equip_value: i32,
    /// PDB: `Data::EffectRecordItemAbility::r_attack_aoe_pierce_value_equip`. The record offset is 1556.
    pub r_attack_aoe_pierce_value_equip: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_attack_abnormal_hit_equip_value`. The record offset is 1558.
    pub r_attack_abnormal_hit_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_defend_abnormal_dodge_equip_value`. The record offset is 1560.
    pub r_defend_abnormal_dodge_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_support_power_equip_value`. The record offset is 1562.
    pub r_support_power_equip_value: i16,
    /// PDB: `Data::EffectRecordItemAbility::r_hypermove_power_equip_value`. The record offset is 1564.
    pub r_hypermove_power_equip_value: i16,
}

/// The raw item record of `CalcItemAbilityDetach` (the `ITEM_REC_S` / `ITEM_REC_I` reads at a byte offset).
pub trait ItemRecordRaw {
    /// A short at the byte offset.
    fn s(&self, off: usize) -> i16;
    /// An int at the byte offset.
    fn i(&self, off: usize) -> i32;
}

/// PDB: `Data::ItemRecord` (table 114). The fields that the functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemRecordView {
    /// LIFT: `Data::ItemRecord` +0x690: the item growth id.
    pub growth_id: i32,
    /// LIFT: `Data::ItemRecord` +0x694: the max level.
    pub max_level: i8,
    /// LIFT: `Data::ItemRecord` +0x6A0: the random option key.
    pub random_option_key: u64,
}

/// LIFT: `Data::ItemRandomOptionRecord` (table 122). The fields that the functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomOptionRecord {
    /// Record +0x18: the random option group key.
    pub group_key: u64,
    /// Record +0x20: the open level of each slot (5).
    pub open_level: [i8; 5],
}

/// LIFT: the random option group record (table 123): 20 effect group keys (+0x18) and probabilities (+0xB8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomOptionGroupRecord {
    /// The effect group keys.
    pub effect_group_key: [u64; 20],
    /// The effect group probabilities.
    pub effect_group_prob: [i16; 20],
}

/// LIFT: the random effect group record (table 121): 5 effect keys (+0x18) and probabilities (+0x40).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomEffectGroupRecord {
    /// The effect keys.
    pub effect_key: [u64; 5],
    /// The effect probabilities.
    pub effect_prob: [i16; 5],
}

/// PDB: `Item`. The remaster fields that the functions read and write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemasterItem {
    /// PDB: `Item::dbid`.
    pub dbid: u64,
    /// PDB: `Item::dataId`.
    pub data_id: i32,
    /// PDB: `Item::level` (`GetLevel`).
    pub level: i8,
    /// PDB: `Item::count` (`GetCount`, a short).
    pub count: i16,
    /// PDB: `Item::_owner` (the `GameObject::Id`). `None` is a null pointer.
    pub owner_id: Option<u64>,
    /// PDB: `Pc::_pcDbId` of the owner.
    pub owner_pc_db_id: u64,
    /// PDB: `Item::_reserved`.
    pub reserved: bool,
    /// PDB: `Item::data` (`GetData()._record`). `None` is a null record.
    pub data: Option<ItemRecordView>,
    /// PDB: `Item::r_enchantPoint` (`R_GetEnchantPoint`).
    pub enchant_point: i16,
    /// PDB: `Item::r_enchantConsecutiveTrial`.
    pub enchant_consecutive_trial: i8,
    /// PDB: `Item::r_enchantCrack`.
    pub enchant_crack: i8,
    /// PDB: `Item::r_enchantRestore`.
    pub enchant_restore: bool,
    /// PDB: `Item::r_randomEffectGroupId` (5).
    pub random_effect_group_id: [u64; 5],
    /// PDB: `Item::r_randomEffectId` (5).
    pub random_effect_id: [u64; 5],
}

/// The alerts of the item functions (`AlertSender::Write`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAlert {
    /// "MakeCustomParameterLog failed; bufLen is bigger than customStrBufCnt".
    CustomLogBuffer,
    /// "MakeCustomParameterLog failed; curBufWrited returns minus value".
    CustomLogWrite,
    /// "cannot select item random effect group".
    NoEffectGroup,
    /// "cannot select item random effect".
    NoEffect,
}

/// The seam of the item functions.
pub trait RemasterItemHost {
    /// `GameDaemon::_pType` (`PRODUCT_TYPE`).
    fn product_type(&self) -> i16;
    /// Table 114: the item record of the id and the level.
    fn item_record(&self, data_id: i32, level: i8) -> Option<ItemRecordView>;
    /// Table 118: the exp of the level (+0x10).
    fn growth_exp(&self, growth_id: i32, level: i8) -> Option<i32>;
    /// Table 118: the enchant point of the level (+0x14).
    fn growth_enchant_point(&self, growth_id: i32, level: i8) -> Option<i16>;
    /// `MTRandomAllocator::RandInt(range)`.
    fn rand_int(&mut self, range: i32) -> i32;
    /// Table 122: the random option record of the key.
    fn random_option(&self, key: u64) -> Option<RandomOptionRecord>;
    /// Table 123: the random option group record of the key.
    fn random_option_group(&self, key: u64) -> Option<RandomOptionGroupRecord>;
    /// Table 121: the random effect group record of the key.
    fn random_effect_group(&self, key: u64) -> Option<RandomEffectGroupRecord>;
    /// `Item::R_CheckEnchantTargetItem`.
    fn check_enchant_target_item(&mut self) -> bool;
    /// `Item::GetSpiritDataId`.
    fn spirit_data_id(&self, item: &RemasterItem) -> i32;
    /// `Item::GetSpiritAbility(i, ability, value)`.
    fn spirit_ability(&self, item: &RemasterItem, i: i8) -> Option<(i8, i32)>;
    /// `AlertSender::Write`.
    fn alert(&mut self, alert: ItemAlert);
}

/// PDB: `Item::CalcItemAbilityDetach` (GameDaemon 0x550c70).
///
/// Subtracts the item record values from the ability. The `r_` values are for the remaster product type only.
pub fn calc_item_ability_detach(
    product_type: i16,
    item_record: &dyn ItemRecordRaw,
    e_data: &mut EffectRecordItemAbility,
) {
    let rec_s = |off: usize| item_record.s(off);
    let rec_i = |off: usize| item_record.i(off);
    e_data.attack_power_equip_min = e_data.attack_power_equip_min.wrapping_sub(rec_s(1400));
    e_data.attack_power_equip_max = e_data.attack_power_equip_max.wrapping_sub(rec_s(1402));
    e_data.defend_power_equip_value = e_data.defend_power_equip_value.wrapping_sub(rec_s(1404));
    e_data.defend_resist_power_equip_value = e_data.defend_resist_power_equip_value.wrapping_sub(rec_s(1406));
    e_data.attack_hit_base_percent = e_data.attack_hit_base_percent.wrapping_sub(rec_s(1408));
    e_data.attack_hit_value = e_data.attack_hit_value.wrapping_sub(rec_s(1410));
    e_data.attack_hit_value_equip = e_data.attack_hit_value_equip.wrapping_sub(rec_s(1412));
    e_data.attack_pierce_base_percent = e_data.attack_pierce_base_percent.wrapping_sub(rec_s(1414));
    e_data.attack_parry_pierce_percent = e_data.attack_parry_pierce_percent.wrapping_sub(rec_s(1416));
    e_data.attack_pierce_value = e_data.attack_pierce_value.wrapping_sub(rec_s(1418));
    e_data.attack_pierce_value_equip = e_data.attack_pierce_value_equip.wrapping_sub(rec_s(1420));
    e_data.attack_critical_base_percent = e_data.attack_critical_base_percent.wrapping_sub(rec_s(1422));
    e_data.attack_critical_damage_percent = e_data.attack_critical_damage_percent.wrapping_sub(rec_s(1424));
    e_data.attack_critical_value = e_data.attack_critical_value.wrapping_sub(rec_s(1426));
    e_data.attack_critical_value_equip = e_data.attack_critical_value_equip.wrapping_sub(rec_s(1428));
    e_data.attack_critical_damage_value = e_data.attack_critical_damage_value.wrapping_sub(rec_s(1430));
    e_data.attack_critical_damage_value_equip = e_data
        .attack_critical_damage_value_equip
        .wrapping_sub(rec_s(1432));
    e_data.defend_critical_base_percent = e_data.defend_critical_base_percent.wrapping_sub(rec_s(1434));
    e_data.defend_critical_damage_percent = e_data.defend_critical_damage_percent.wrapping_sub(rec_s(1436));
    e_data.defend_critical_value = e_data.defend_critical_value.wrapping_sub(rec_s(1438));
    e_data.defend_critical_value_equip = e_data.defend_critical_value_equip.wrapping_sub(rec_s(1440));
    e_data.defend_dodge_base_percent = e_data.defend_dodge_base_percent.wrapping_sub(rec_s(1442));
    e_data.defend_dodge_value = e_data.defend_dodge_value.wrapping_sub(rec_s(1444));
    e_data.defend_dodge_value_equip = e_data.defend_dodge_value_equip.wrapping_sub(rec_s(1446));
    e_data.defend_parry_base_percent = e_data.defend_parry_base_percent.wrapping_sub(rec_s(1448));
    e_data.defend_parry_value = e_data.defend_parry_value.wrapping_sub(rec_s(1450));
    e_data.defend_parry_value_equip = e_data.defend_parry_value_equip.wrapping_sub(rec_s(1452));
    e_data.attack_stiff_duration_base_percent = e_data
        .attack_stiff_duration_base_percent
        .wrapping_sub(rec_s(1454));
    e_data.attack_stiff_duration_value = e_data.attack_stiff_duration_value.wrapping_sub(rec_s(1456));
    e_data.defend_stiff_duration_base_percent = e_data
        .defend_stiff_duration_base_percent
        .wrapping_sub(rec_s(1458));
    e_data.defend_stiff_duration_value = e_data.defend_stiff_duration_value.wrapping_sub(rec_s(1460));
    e_data.cast_duration_base_percent = e_data.cast_duration_base_percent.wrapping_sub(rec_s(1462));
    e_data.cast_duration_value = e_data.cast_duration_value.wrapping_sub(rec_s(1464));
    e_data.defend_physical_damage_reduce_percent = e_data
        .defend_physical_damage_reduce_percent
        .wrapping_sub(rec_s(1466));
    e_data.defend_force_damage_reduce_percent = e_data
        .defend_force_damage_reduce_percent
        .wrapping_sub(rec_s(1468));
    e_data.attack_damage_modify_percent = e_data.attack_damage_modify_percent.wrapping_sub(rec_s(1470));
    e_data.attack_damage_modify_diff = e_data.attack_damage_modify_diff.wrapping_sub(rec_s(1472));
    e_data.defend_damage_modify_percent = e_data.defend_damage_modify_percent.wrapping_sub(rec_s(1474));
    e_data.defend_damage_modify_diff = e_data.defend_damage_modify_diff.wrapping_sub(rec_s(1476));
    e_data.max_hp = e_data.max_hp.wrapping_sub(rec_i(1480));
    e_data.max_hp_equip = e_data.max_hp_equip.wrapping_sub(rec_i(1484));
    e_data.max_guard_gauge = e_data.max_guard_gauge.wrapping_sub(rec_i(1504));
    e_data.max_guard_gauge_equip = e_data.max_guard_gauge_equip.wrapping_sub(rec_i(1508));
    e_data.hp_regen = e_data.hp_regen.wrapping_sub(rec_i(1488));
    e_data.hp_regen_equip = e_data.hp_regen_equip.wrapping_sub(rec_i(1492));
    e_data.hp_regen_combat = e_data.hp_regen_combat.wrapping_sub(rec_i(1496));
    e_data.hp_regen_combat_equip = e_data.hp_regen_combat_equip.wrapping_sub(rec_i(1500));
    e_data.job_ability_1 = e_data.job_ability_1.wrapping_sub(rec_s(1644));
    e_data.job_ability_2 = e_data.job_ability_2.wrapping_sub(rec_s(1646));
    e_data.heal_power_base_percent = e_data.heal_power_base_percent.wrapping_sub(rec_s(1648));
    e_data.heal_power_value = e_data.heal_power_value.wrapping_sub(rec_s(1650));
    e_data.heal_power_diff = e_data.heal_power_diff.wrapping_sub(rec_i(1652));
    e_data.aoe_defend_base_percent = e_data.aoe_defend_base_percent.wrapping_sub(rec_s(1656));
    e_data.aoe_defend_power_value = e_data.aoe_defend_power_value.wrapping_sub(rec_s(1658));
    e_data.abnormal_attack_base_percent = e_data.abnormal_attack_base_percent.wrapping_sub(rec_s(1660));
    e_data.abnormal_attack_power_value = e_data.abnormal_attack_power_value.wrapping_sub(rec_s(1662));
    e_data.abnormal_attack_power_value_equip =
        e_data.abnormal_attack_power_value_equip.wrapping_sub(rec_s(1664));
    e_data.abnormal_defend_base_percent = e_data.abnormal_defend_base_percent.wrapping_sub(rec_s(1666));
    e_data.abnormal_defend_power_value = e_data.abnormal_defend_power_value.wrapping_sub(rec_s(1668));
    e_data.hate_power_equip_value = e_data.hate_power_equip_value.wrapping_sub(rec_s(1670));
    e_data.additional_exp_diff_by_kill = e_data.additional_exp_diff_by_kill.wrapping_sub(rec_s(1672));
    e_data.additional_exp_percent_by_kill = e_data.additional_exp_percent_by_kill.wrapping_sub(rec_s(1674));
    e_data.attack_concentrate_value = e_data.attack_concentrate_value.wrapping_sub(rec_s(1512));
    e_data.attack_concentrate_value_equip = e_data.attack_concentrate_value_equip.wrapping_sub(rec_s(1514));
    e_data.defend_perfect_parry_reduce_percent = e_data
        .defend_perfect_parry_reduce_percent
        .wrapping_sub(rec_s(1516));
    e_data.defend_counter_reduce_percent = e_data.defend_counter_reduce_percent.wrapping_sub(rec_s(1518));
    e_data.attack_attribute_value = e_data.attack_attribute_value.wrapping_sub(rec_s(1520));
    e_data.attack_attribute_value_equip = e_data.attack_attribute_value_equip.wrapping_sub(rec_s(1522));
    e_data.attack_attribute_base_percent = e_data.attack_attribute_base_percent.wrapping_sub(rec_s(1524));
    e_data.pve_boss_level_npc_attack_power_equip_min = e_data
        .pve_boss_level_npc_attack_power_equip_min
        .wrapping_sub(rec_s(1526));
    e_data.pve_boss_level_npc_attack_power_equip_max = e_data
        .pve_boss_level_npc_attack_power_equip_max
        .wrapping_sub(rec_s(1528));
    e_data.pve_boss_level_npc_defend_power_equip_value = e_data
        .pve_boss_level_npc_defend_power_equip_value
        .wrapping_sub(rec_s(1530));
    e_data.pvp_attack_power_equip_min = e_data.pvp_attack_power_equip_min.wrapping_sub(rec_s(1532));
    e_data.pvp_attack_power_equip_max = e_data.pvp_attack_power_equip_max.wrapping_sub(rec_s(1534));
    e_data.pvp_defend_power_equip_value = e_data.pvp_defend_power_equip_value.wrapping_sub(rec_s(1536));
    if product_type == PRODUCT_TYPE_REMASTER {
        e_data.r_attack_stiff_duration_equip_value = e_data
            .r_attack_stiff_duration_equip_value
            .wrapping_sub(rec_s(1538));
        e_data.r_defend_stiff_duration_equip_value = e_data
            .r_defend_stiff_duration_equip_value
            .wrapping_sub(rec_s(1540));
        e_data.r_aoe_defend_power_value_equip =
            e_data.r_aoe_defend_power_value_equip.wrapping_sub(rec_s(1542));
        e_data.r_heal_power_equip_value = e_data.r_heal_power_equip_value.wrapping_sub(rec_s(1544));
        e_data.r_defend_strength_equip_value = e_data.r_defend_strength_equip_value.wrapping_sub(rec_i(1548));
        e_data.r_attack_precise_equip_value = e_data.r_attack_precise_equip_value.wrapping_sub(rec_i(1552));
        e_data.r_attack_aoe_pierce_value_equip =
            e_data.r_attack_aoe_pierce_value_equip.wrapping_sub(rec_s(1556));
        e_data.r_attack_abnormal_hit_equip_value =
            e_data.r_attack_abnormal_hit_equip_value.wrapping_sub(rec_s(1558));
        e_data.r_defend_abnormal_dodge_equip_value = e_data
            .r_defend_abnormal_dodge_equip_value
            .wrapping_sub(rec_s(1560));
        e_data.r_support_power_equip_value = e_data.r_support_power_equip_value.wrapping_sub(rec_s(1562));
        e_data.r_hypermove_power_equip_value = e_data.r_hypermove_power_equip_value.wrapping_sub(rec_s(1564));
    }
}

impl RemasterItem {
    /// `SetData(dataId, level)`: the item record of the id and the level.
    fn set_data(&mut self, host: &impl RemasterItemHost, data_id: i32, level: i8) {
        self.data = host.item_record(data_id, level);
    }

    /// PDB: `Item::R_HandleEnchantPoint` (GameDaemon 0x551bf0).
    ///
    /// The point stays in 0..10000. When the growth record of the level needs at most this point, the item
    /// goes one level up (at most the max level) and the point is 0. Gives the new level.
    pub fn r_handle_enchant_point(&mut self, host: &impl RemasterItemHost, enchant_point: i16) -> i8 {
        if host.product_type() != PRODUCT_TYPE_REMASTER {
            return 1;
        }
        let mut point = enchant_point.clamp(0, 10_000);
        let level = self.level.max(1);
        let mut new_level = level;
        if self.data.is_none() {
            self.set_data(host, self.data_id, level);
        }
        let Some(data) = self.data else {
            return 1;
        };
        if data.growth_id != 0
            && let Some(growth_point) = host.growth_enchant_point(data.growth_id, self.level)
            && growth_point <= point
        {
            point = 0;
            new_level = if data.max_level < level.wrapping_add(1) {
                data.max_level
            } else {
                level.wrapping_add(1)
            };
            if level != new_level {
                self.set_data(host, self.data_id, new_level);
                self.level = new_level;
            }
        }
        self.enchant_point = point;
        new_level
    }

    /// PDB: `Item::R_EnchantFailDestroy` (GameDaemon 0x551dd0). The item goes one level down (at least 1),
    /// the enchant is reset, and an item above level 1 can be restored.
    pub fn r_enchant_fail_destroy(&mut self, host: &impl RemasterItemHost) {
        let old_level = self.level;
        let down_level = old_level.wrapping_sub(1);
        let new_level = if down_level < 1 {
            // PARITY: the unsigned char of the C++ is 1 here.
            1
        } else {
            down_level
        };
        self.level = new_level;
        self.set_data(host, self.data_id, new_level);
        self.r_reset_enchant(host);
        if old_level > 1 {
            self.enchant_restore = true;
        }
    }

    /// PDB: `Item::R_ResetEnchant` (GameDaemon 0x551e90).
    pub fn r_reset_enchant(&mut self, host: &impl RemasterItemHost) {
        self.r_handle_enchant_point(host, 0);
        self.enchant_consecutive_trial = 0;
        self.enchant_crack = 0;
    }

    /// PDB: `Item::R_HandleEnchant` (GameDaemon 0x551600).
    ///
    /// A destroyed item goes down one level. The fourth trial in a row resets the enchant. A second crack
    /// destroys the item. Else the point goes up: a new level is a success (the enchant is reset and the
    /// random option is rolled again), the same level gives a point up (cracked or not).
    pub fn r_handle_enchant(
        &mut self,
        host: &mut impl RemasterItemHost,
        enchant_point: i16,
        cracked: bool,
        destroyed: bool,
    ) -> REnchantToItemResult {
        if host.product_type() != PRODUCT_TYPE_REMASTER {
            return REnchantToItemResult::Failure;
        }
        let old_level = self.level;
        if destroyed {
            self.r_enchant_fail_destroy(host);
            return REnchantToItemResult::Destroy;
        }
        if self.enchant_consecutive_trial.wrapping_add(1) > 3 {
            self.r_reset_enchant(host);
        }
        if cracked {
            // PARITY: `R_IncEnchantCrack` is a char add.
            self.enchant_crack = self.enchant_crack.wrapping_add(1);
        }
        if self.enchant_crack >= 2 {
            self.r_enchant_fail_destroy(host);
            return REnchantToItemResult::DestroyByCracked;
        }
        self.enchant_restore = false;
        // PARITY: `R_IncEnchantConsecutiveTrial` is a char add. The point add is a short add.
        self.enchant_consecutive_trial = self.enchant_consecutive_trial.wrapping_add(1);
        self.r_handle_enchant_point(&*host, enchant_point.wrapping_add(self.enchant_point));
        let new_level = self.level;
        let result = if old_level == new_level {
            if cracked {
                REnchantToItemResult::EnchantPointUpCracked
            } else {
                REnchantToItemResult::EnchantPointUp
            }
        } else {
            REnchantToItemResult::Success
        };
        if result == REnchantToItemResult::Success {
            self.r_reset_enchant(host);
            self.r_reset_random_option(host, self.data, RPolishToItemReason::EnchantLevelUp, None);
            return REnchantToItemResult::Success;
        }
        result
    }

    /// PDB: `Item::R_HandleRestoreEnchantItem` (GameDaemon 0x551a60).
    ///
    /// A random value in 0..10000 up to the restore percent is a success. The restore flag goes off and the
    /// enchant is reset. A success sets the enchant point to 10000.
    pub fn r_handle_restore_enchant_item(
        &mut self,
        host: &mut impl RemasterItemHost,
        restore_percent: i32,
    ) -> RRestoreEnchantFailedItemResult {
        if host.product_type() != PRODUCT_TYPE_REMASTER {
            return RRestoreEnchantFailedItemResult::Failure;
        }
        let random_value = host.rand_int(10000);
        let result = if random_value <= restore_percent {
            RRestoreEnchantFailedItemResult::Success
        } else {
            RRestoreEnchantFailedItemResult::Failure
        };
        self.enchant_restore = false;
        self.r_reset_enchant(host);
        if result == RRestoreEnchantFailedItemResult::Success {
            self.r_handle_enchant_point(&*host, 10_000);
        }
        result
    }

    /// PDB: `Item::R_GetOpenRandomOptionSlotCount` (GameDaemon 0x552720).
    ///
    /// The slots with an open level up to the item level. A slot in use above them also counts.
    pub fn r_get_open_random_option_slot_count(
        &self,
        host: &impl RemasterItemHost,
        item_data: &ItemRecordView,
    ) -> i8 {
        let level = self.level;
        let Some(option) = host.random_option(item_data.random_option_key) else {
            return 0;
        };
        let mut open_count: i8 = 0;
        for (i, &open_level) in option.open_level.iter().enumerate() {
            if level < open_level {
                break;
            }
            open_count = i8::try_from(i + 1).unwrap_or(i8::MAX);
        }
        // ❓ The loop stops at the first slot with an effect (lift comment).
        let mut used_count: i8 = 0;
        for i in 0..5i8 {
            let idx = usize::try_from(i).unwrap_or(usize::MAX);
            if self.random_effect_group_id.get(idx).copied().unwrap_or(0) != 0
                && self.random_effect_id.get(idx).copied().unwrap_or(0) != 0
            {
                used_count = i.wrapping_add(1);
                break;
            }
        }
        if used_count > open_count {
            return used_count;
        }
        open_count
    }

    /// PDB: `Item::R_ResetRandomOption` (GameDaemon 0x551ed0).
    ///
    /// `item_data` is the record of the item (`None` is a null record). A level-up reason needs no fix
    /// info; a client request needs it. The slots that change get a new random effect group and effect.
    /// Gives the number of changed slots.
    pub fn r_reset_random_option(
        &mut self,
        host: &mut impl RemasterItemHost,
        item_data: Option<ItemRecordView>,
        req_reason: RPolishToItemReason,
        fix_random_option_infos: Option<&[bool; 5]>,
    ) -> i8 {
        if req_reason != RPolishToItemReason::EnchantLevelUp && fix_random_option_infos.is_none() {
            return 0;
        }
        let Some(item_data) = item_data else {
            return 0;
        };
        if !host.check_enchant_target_item() {
            return 0;
        }
        if self.count != 1 {
            return 0;
        }
        let open_slot_count = self.r_get_open_random_option_slot_count(host, &item_data);
        if open_slot_count == 0 {
            return 0;
        }
        let Some(random_option) = host.random_option(item_data.random_option_key) else {
            return 0;
        };
        if random_option.group_key == 0 {
            return 0;
        }
        let Some(group) = host.random_option_group(random_option.group_key) else {
            return 0;
        };
        let mut polish = [PolishSlotInfo::default(); 5];
        for i in 0..usize::try_from(open_slot_count).unwrap_or(0) {
            let Some(info) = polish.get_mut(i) else { break };
            let (group_key, effect_key) = (self.random_effect_group_id[i], self.random_effect_id[i]);
            let keep = match req_reason {
                RPolishToItemReason::EnchantLevelUp => group_key != 0 && effect_key != 0,
                RPolishToItemReason::ClientRequest => {
                    fix_random_option_infos.is_some_and(|f| f.get(i).copied().unwrap_or(false))
                }
            };
            if keep {
                info.effect_group_key = group_key;
                info.effect_key = effect_key;
                info.need_change = false;
            } else {
                info.effect_group_key = 0;
                info.effect_key = 0;
                info.need_change = true;
            }
        }
        let mut changed_count: i8 = 0;
        for slot in 0..usize::try_from(open_slot_count).unwrap_or(0) {
            if !polish[slot].need_change {
                continue;
            }
            loop {
                let mut group_value = host.rand_int(1000);
                polish[slot].effect_group_val = group_value;
                let mut effect_group_key = 0u64;
                for g in 0..20 {
                    let prob = i32::from(group.effect_group_prob[g]);
                    if group_value <= prob {
                        effect_group_key = group.effect_group_key[g];
                        break;
                    }
                    group_value -= prob;
                }
                if effect_group_key == 0 {
                    tracing::error!(
                        "== CRASH == [Item], R_ResetRandomOption, cannot select item random effect group"
                    );
                    host.alert(ItemAlert::NoEffectGroup);
                    return 0;
                }
                // An effect group can be in one slot only.
                if polish.iter().any(|p| p.effect_group_key == effect_group_key) {
                    continue;
                }
                let Some(effect_group) = host.random_effect_group(effect_group_key) else {
                    return 0;
                };
                let mut effect_value = host.rand_int(1000);
                polish[slot].effect_val = effect_value;
                let mut effect_key = 0u64;
                for e in 0..5 {
                    let prob = i32::from(effect_group.effect_prob[e]);
                    if effect_value <= prob {
                        effect_key = effect_group.effect_key[e];
                        break;
                    }
                    effect_value -= prob;
                }
                if effect_key == 0 {
                    tracing::error!(
                        "== CRASH == [Item], R_ResetRandomOption, cannot select item random effect"
                    );
                    host.alert(ItemAlert::NoEffect);
                    return 0;
                }
                polish[slot].effect_group_key = effect_group_key;
                polish[slot].effect_key = effect_key;
                self.random_effect_group_id[slot] = effect_group_key;
                self.random_effect_id[slot] = effect_key;
                changed_count = changed_count.wrapping_add(1);
                break;
            }
        }
        changed_count
    }
}

/// PDB local type `Item::R_ResetRandomOption::__l18::PolishSlotInfo` (size 0x20).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PolishSlotInfo {
    effect_group_key: u64,
    effect_key: u64,
    effect_group_val: i32,
    effect_val: i32,
    need_change: bool,
}

/// PDB: `Item::CalcLevel` (GameDaemon 0x551230).
///
/// Gives the level of the item for the exp. An unknown item gives 0 and the error line. An item with no
/// growth gives 1. The level goes up while the exp is at least the exp of the next level (at most the max
/// level). At the max level the exp becomes the exp of the last level.
pub fn calc_level(host: &impl RemasterItemHost, cur_level: i8, data_id: i32, exp: &mut i32) -> i8 {
    let Some(item_rec) = host.item_record(data_id, cur_level) else {
        tracing::error!("[item], failed to calc item level. cannot find item data");
        return 0;
    };
    if item_rec.growth_id == 0 {
        return 1;
    }
    // LIFT: the original does not check the growth record for null.
    let Some(level_exp) = host.growth_exp(item_rec.growth_id, cur_level) else {
        return 0;
    };
    let start_level = if *exp < level_exp { 1 } else { cur_level };
    let mut level_rec_exp = level_exp;
    let mut level = i32::from(start_level);
    while level < i32::from(item_rec.max_level) {
        // LIFT: the original does not check the growth record for null.
        let Some(next_exp) = host.growth_exp(item_rec.growth_id, i8::try_from(level + 1).unwrap_or(i8::MAX))
        else {
            return 0;
        };
        level_rec_exp = next_exp;
        if *exp < next_exp {
            break;
        }
        level += 1;
    }
    if i32::from(item_rec.max_level) <= level {
        *exp = level_rec_exp;
    }
    i8::try_from(level).unwrap_or(i8::MAX)
}

/// LIFT: no PDB name. `swprintf_s(buffer, count, L"%d/", value)`. Gives the number of units written (with
/// no null terminator). `None` when the text and the terminator do not fit in `count` units.
fn write_int_slash(buffer: &mut [u16], count: i32, value: i8) -> Option<usize> {
    let text = format!("{value}/");
    let units: Vec<u16> = text.encode_utf16().collect();
    let count = usize::try_from(count).ok().filter(|&c| c > 0)?;
    if units.len() + 1 > count || buffer.len() < units.len() + 1 {
        return None;
    }
    buffer[..units.len()].copy_from_slice(&units);
    buffer[units.len()] = 0;
    Some(units.len())
}

/// PDB: `Item::MakeCustomParameterLog` (GameDaemon 0x5513d0).
///
/// Writes each parameter as `%d/` into the string. The last `/` becomes the terminator. A buffer that is
/// too small gives the alert, an empty string and `false`.
pub fn make_custom_parameter_log(
    host: &mut impl RemasterItemHost,
    custom_str: &mut [u16],
    custom_str_buf_cnt: i32,
    custom_param: &[i8],
    custom_param_cnt: i32,
) -> bool {
    let mut buf_len: usize = 0;
    for i in 0..custom_param_cnt.max(0) {
        let Ok(i) = usize::try_from(i) else { break };
        if i32::try_from(buf_len).unwrap_or(i32::MAX) >= custom_str_buf_cnt {
            tracing::error!(
                "== CRASH == [item], MakeCustomParameterLog failed; bufLen is bigger than customStrBufCnt"
            );
            host.alert(ItemAlert::CustomLogBuffer);
            if let Some(first) = custom_str.first_mut() {
                *first = 0;
            }
            return false;
        }
        let Some(&param) = custom_param.get(i) else { break };
        let Some(tail) = custom_str.get_mut(buf_len..) else {
            break;
        };
        let Some(written) = write_int_slash(
            tail,
            custom_str_buf_cnt.wrapping_sub(i32::try_from(buf_len).unwrap_or(i32::MAX)),
            param,
        ) else {
            tracing::error!(
                "== CRASH == [item], MakeCustomParameterLog failed; curBufWrited returns minus value"
            );
            host.alert(ItemAlert::CustomLogWrite);
            if let Some(first) = custom_str.first_mut() {
                *first = 0;
            }
            return false;
        };
        buf_len += written;
        if i >= usize::try_from(custom_param_cnt - 1).unwrap_or(usize::MAX) && buf_len >= 1 {
            if let Some(last) = custom_str.get_mut(buf_len - 1) {
                *last = 0;
            }
            break;
        }
    }
    if let Some(end) = custom_str.get_mut(buf_len) {
        *end = 0;
    }
    true
}

/// PDB: `Item::GetSpiritStatusForGameLog` (GameDaemon 0x551530).
///
/// Writes the spirit data id and the spirit abilities of the item. A null item, a null record or a reserved
/// item gives the error line and `false`.
pub fn get_spirit_status_for_game_log(
    host: &mut impl RemasterItemHost,
    pc: Option<u64>,
    item: Option<&RemasterItem>,
    spirit_ability_count: i8,
    out_spirit_ability: &mut [i8],
    out_spirit_ability_value: &mut [i32],
    out_spirit_data_id: Option<&mut i32>,
) -> bool {
    let pc_id = pc.unwrap_or(0);
    let Some(item) = item else {
        tracing::error!(pc_id, "[item], GetSpiritStatusForGameLog; invalid item");
        return false;
    };
    if item.data.is_none() || item.reserved {
        tracing::error!(pc_id, "[item], GetSpiritStatusForGameLog; invalid item");
        return false;
    }
    if let Some(out) = out_spirit_data_id {
        *out = host.spirit_data_id(item);
    }
    for i in 0..spirit_ability_count.max(0) {
        let Ok(i) = usize::try_from(i) else { break };
        let Some(ability) = host.spirit_ability(item, i8::try_from(i).unwrap_or(i8::MAX)) else {
            continue;
        };
        if let (Some(a), Some(v)) = (out_spirit_ability.get_mut(i), out_spirit_ability_value.get_mut(i)) {
            *a = ability.0;
            *v = ability.1;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Recorder {
        ptype: i16,
        items: HashMap<(i32, i8), ItemRecordView>,
        growth_exp: HashMap<(i32, i8), i32>,
        growth_point: HashMap<(i32, i8), i16>,
        random: Vec<i32>,
        options: HashMap<u64, RandomOptionRecord>,
        groups: HashMap<u64, RandomOptionGroupRecord>,
        effect_groups: HashMap<u64, RandomEffectGroupRecord>,
        enchant_target: bool,
        spirit: Vec<(i8, i32)>,
        calls: Vec<String>,
    }

    impl Recorder {
        fn next(&mut self, fallback: i32) -> i32 {
            if self.random.is_empty() {
                fallback
            } else {
                self.random.remove(0)
            }
        }
    }

    impl RemasterItemHost for Recorder {
        fn product_type(&self) -> i16 {
            self.ptype
        }
        fn item_record(&self, data_id: i32, level: i8) -> Option<ItemRecordView> {
            self.items.get(&(data_id, level)).copied()
        }
        fn growth_exp(&self, growth_id: i32, level: i8) -> Option<i32> {
            self.growth_exp.get(&(growth_id, level)).copied()
        }
        fn growth_enchant_point(&self, growth_id: i32, level: i8) -> Option<i16> {
            self.growth_point.get(&(growth_id, level)).copied()
        }
        fn rand_int(&mut self, range: i32) -> i32 {
            self.calls.push(format!("rand {range}"));
            self.next(0).clamp(0, range)
        }
        fn random_option(&self, key: u64) -> Option<RandomOptionRecord> {
            self.options.get(&key).copied()
        }
        fn random_option_group(&self, key: u64) -> Option<RandomOptionGroupRecord> {
            self.groups.get(&key).copied()
        }
        fn random_effect_group(&self, key: u64) -> Option<RandomEffectGroupRecord> {
            self.effect_groups.get(&key).copied()
        }
        fn check_enchant_target_item(&mut self) -> bool {
            self.enchant_target
        }
        fn spirit_data_id(&self, _item: &RemasterItem) -> i32 {
            55
        }
        fn spirit_ability(&self, _item: &RemasterItem, i: i8) -> Option<(i8, i32)> {
            self.spirit.get(usize::try_from(i).unwrap_or(usize::MAX)).copied()
        }
        fn alert(&mut self, alert: ItemAlert) {
            self.calls.push(format!("alert {alert:?}"));
        }
    }

    struct Raw(Vec<u8>);

    impl ItemRecordRaw for Raw {
        fn s(&self, off: usize) -> i16 {
            i16::from_le_bytes([self.0[off], self.0[off + 1]])
        }
        fn i(&self, off: usize) -> i32 {
            i32::from_le_bytes([self.0[off], self.0[off + 1], self.0[off + 2], self.0[off + 3]])
        }
    }

    #[test]
    fn calc_item_ability_detach_subtracts() {
        // Put the offset / 2 into each short of the record and the offset into each int.
        let mut bytes = vec![0u8; 1700];
        for off in (1400..1478)
            .step_by(2)
            .chain((1512..1566).step_by(2))
            .chain((1644..1676).step_by(2))
        {
            bytes[off..off + 2].copy_from_slice(&i16::try_from(off / 2).unwrap().to_le_bytes());
        }
        for off in [
            1480usize, 1484, 1488, 1492, 1496, 1500, 1504, 1508, 1548, 1552, 1652,
        ] {
            bytes[off..off + 4].copy_from_slice(&i32::try_from(off).unwrap().to_le_bytes());
        }
        let raw = Raw(bytes);
        let mut e = EffectRecordItemAbility {
            max_hp: 1480,
            r_defend_strength_equip_value: 1548,
            attack_power_equip_min: 700,
            job_ability_1: 822,
            ..Default::default()
        };
        calc_item_ability_detach(1, &raw, &mut e);
        assert_eq!((e.max_hp, e.attack_power_equip_min, e.job_ability_1), (0, 0, 0));
        // Not remaster: the r_ values stay.
        assert_eq!(e.r_defend_strength_equip_value, 1548);
        assert_eq!(e.r_heal_power_equip_value, 0);
        // Remaster: the r_ values go down by the record.
        let mut e = EffectRecordItemAbility {
            r_defend_strength_equip_value: 3000,
            r_attack_precise_equip_value: 2000,
            r_attack_stiff_duration_equip_value: 769,
            r_hypermove_power_equip_value: 782,
            ..Default::default()
        };
        calc_item_ability_detach(PRODUCT_TYPE_REMASTER, &raw, &mut e);
        assert_eq!(e.r_defend_strength_equip_value, 3000 - 1548);
        assert_eq!(e.r_attack_precise_equip_value, 2000 - 1552);
        assert_eq!(
            (
                e.r_attack_stiff_duration_equip_value,
                e.r_hypermove_power_equip_value
            ),
            (0, 0)
        );
    }

    fn level_host() -> Recorder {
        let mut h = Recorder {
            ptype: 2,
            ..Default::default()
        };
        for lvl in 1..=5i8 {
            h.items.insert(
                (10, lvl),
                ItemRecordView {
                    growth_id: 7,
                    max_level: 5,
                    random_option_key: 0,
                },
            );
            h.growth_exp.insert((7, lvl), i32::from(lvl) * 100);
            h.growth_point.insert((7, lvl), i16::from(lvl) * 1000);
        }
        h
    }

    #[test]
    fn calc_level_branches() {
        let mut h = level_host();
        let mut exp = 0;
        assert_eq!(calc_level(&h, 3, 10, &mut exp), 1);
        exp = 250;
        assert_eq!(calc_level(&h, 1, 10, &mut exp), 2);
        exp = 299;
        assert_eq!(calc_level(&h, 4, 10, &mut exp), 2);
        assert_eq!(exp, 299);
        // Above the max level: the exp becomes the exp of the last level.
        exp = 1000;
        assert_eq!(calc_level(&h, 1, 10, &mut exp), 5);
        assert_eq!(exp, 500);
        // An unknown item gives 0. An item with no growth gives 1.
        exp = 0;
        assert_eq!(calc_level(&h, 1, 99, &mut exp), 0);
        h.items.insert((11, 1), ItemRecordView::default());
        assert_eq!(calc_level(&h, 1, 11, &mut exp), 1);
    }

    #[test]
    fn make_custom_parameter_log_cases() {
        let mut h = Recorder::default();
        let mut buf = [0xEEu16; 32];
        assert!(make_custom_parameter_log(&mut h, &mut buf, 32, &[1, -2, 30], 3));
        let text: String = String::from_utf16(&buf[..buf.iter().position(|&u| u == 0).unwrap()]).unwrap();
        assert_eq!(text, "1/-2/30");
        assert!(h.calls.is_empty());
        // No parameter: an empty string.
        let mut buf = [0xEEu16; 4];
        assert!(make_custom_parameter_log(&mut h, &mut buf, 4, &[], 0));
        assert_eq!(buf[0], 0);
        // A buffer that is too small for the next parameter.
        let mut buf = [0xEEu16; 4];
        assert!(!make_custom_parameter_log(&mut h, &mut buf, 3, &[1, 2], 2));
        assert_eq!(h.calls, ["alert CustomLogWrite"]);
        assert_eq!(buf[0], 0);
        // A text that does not fit the remaining count.
        let mut buf = [0xEEu16; 3];
        assert!(!make_custom_parameter_log(&mut h, &mut buf, 3, &[12], 1));
        assert_eq!(h.calls.last(), Some(&"alert CustomLogWrite".to_owned()));
    }

    #[test]
    fn get_spirit_status_for_game_log_cases() {
        let mut h = Recorder {
            spirit: vec![(2, 300), (4, 500), (6, 700)],
            ..Default::default()
        };
        let item = RemasterItem {
            data: Some(ItemRecordView::default()),
            ..Default::default()
        };
        let mut ab = [0i8; 3];
        let mut val = [0i32; 3];
        let mut id = 0;
        assert!(get_spirit_status_for_game_log(
            &mut h,
            Some(1),
            Some(&item),
            2,
            &mut ab,
            &mut val,
            Some(&mut id)
        ));
        assert_eq!((id, ab, val), (55, [2, 4, 0], [300, 500, 0]));
        let mut ab = [0i8; 3];
        assert!(get_spirit_status_for_game_log(
            &mut h,
            None,
            Some(&item),
            3,
            &mut ab,
            &mut val,
            None
        ));
        assert_eq!(ab, [2, 4, 6]);
        // A null item, a null record, a reserved item.
        assert!(!get_spirit_status_for_game_log(
            &mut h,
            Some(1),
            None,
            1,
            &mut ab,
            &mut val,
            None
        ));
        let bare = RemasterItem::default();
        assert!(!get_spirit_status_for_game_log(
            &mut h,
            Some(1),
            Some(&bare),
            1,
            &mut ab,
            &mut val,
            None
        ));
        let reserved = RemasterItem {
            reserved: true,
            ..item
        };
        assert!(!get_spirit_status_for_game_log(
            &mut h,
            Some(1),
            Some(&reserved),
            1,
            &mut ab,
            &mut val,
            None
        ));
    }

    fn item(level: i8, point: i16) -> RemasterItem {
        RemasterItem {
            data_id: 10,
            level,
            data: Some(ItemRecordView {
                growth_id: 7,
                max_level: 5,
                random_option_key: 0,
            }),
            enchant_point: point,
            count: 1,
            ..Default::default()
        }
    }

    #[test]
    fn r_handle_enchant_point_levels() {
        let mut h = level_host();
        let mut it = item(1, 0);
        // A negative point is 0. The level 1 record needs 1000: no level up.
        assert_eq!(it.r_handle_enchant_point(&h, -5), 1);
        assert_eq!(it.enchant_point, 0);
        // 5000 is above the 1000 of level 1: level 2, point 0.
        assert_eq!(it.r_handle_enchant_point(&h, 5000), 2);
        assert_eq!((it.enchant_point, it.level), (0, 2));
        // Level 2 needs 2000: the point stays.
        assert_eq!(it.r_handle_enchant_point(&h, 1000), 2);
        assert_eq!(it.enchant_point, 1000);
        // A point above 10000 is clamped to 10000: level 3.
        assert_eq!(it.r_handle_enchant_point(&h, 20000), 3);
        assert_eq!(it.enchant_point, 0);
        // At the max level the record still takes the point: the level stays 5, the point is 0.
        it.level = 5;
        it.data = h.items.get(&(10, 5)).copied();
        assert_eq!(it.r_handle_enchant_point(&h, 9999), 5);
        assert_eq!(it.enchant_point, 0);
        // Below the record point at the max level the point stays.
        it.level = 5;
        assert_eq!(it.r_handle_enchant_point(&h, 4999), 5);
        assert_eq!(it.enchant_point, 4999);
        // A null record is set again from the id and the level.
        it.data = None;
        assert_eq!(it.r_handle_enchant_point(&h, 10), 5);
        assert!(it.data.is_some());
        // Not remaster: 1 and no change.
        h.ptype = 1;
        it.enchant_point = 7;
        assert_eq!(it.r_handle_enchant_point(&h, 1), 1);
        assert_eq!(it.enchant_point, 7);
    }

    #[test]
    fn r_handle_enchant_branches() {
        // Destroyed: one level down and the restore flag.
        let mut h = level_host();
        let mut it = item(3, 500);
        assert_eq!(
            it.r_handle_enchant(&mut h, 100, false, true),
            REnchantToItemResult::Destroy
        );
        assert_eq!((it.level, it.enchant_restore, it.enchant_point), (2, true, 0));
        // A point up without a level change.
        let mut h = level_host();
        let mut it = item(1, 0);
        assert_eq!(
            it.r_handle_enchant(&mut h, 500, false, false),
            REnchantToItemResult::EnchantPointUp
        );
        assert_eq!((it.enchant_point, it.enchant_consecutive_trial), (500, 1));
        // Cracked: a point up, cracked, and one crack. The point 500 is below the 1000 of level 1.
        let mut it = item(1, 0);
        assert_eq!(
            it.r_handle_enchant(&mut h, 500, true, false),
            REnchantToItemResult::EnchantPointUpCracked
        );
        assert_eq!((it.enchant_crack, it.enchant_point), (1, 500));
        // A second crack destroys the item. A level 1 item can not be restored.
        assert_eq!(
            it.r_handle_enchant(&mut h, 0, true, false),
            REnchantToItemResult::DestroyByCracked
        );
        assert_eq!(it.level, 1);
        assert!(!it.enchant_restore);
        assert_eq!((it.enchant_point, it.enchant_crack), (0, 0));
        // A second crack on a level 3 item sets the restore flag.
        let mut it = item(3, 0);
        it.enchant_crack = 1;
        assert_eq!(
            it.r_handle_enchant(&mut h, 0, true, false),
            REnchantToItemResult::DestroyByCracked
        );
        assert_eq!((it.level, it.enchant_restore), (2, true));
        // A level up is a success: the enchant is reset and the random option is rolled.
        let mut it = item(1, 500);
        assert_eq!(
            it.r_handle_enchant(&mut h, 600, false, false),
            REnchantToItemResult::Success
        );
        assert_eq!(
            (it.level, it.enchant_point, it.enchant_consecutive_trial),
            (2, 0, 0)
        );
        // The fourth trial in a row resets the enchant first.
        let mut it = item(1, 0);
        it.enchant_consecutive_trial = 3;
        assert_eq!(
            it.r_handle_enchant(&mut h, 500, false, false),
            REnchantToItemResult::EnchantPointUp
        );
        assert_eq!((it.enchant_consecutive_trial, it.enchant_point), (1, 500));
        // Not remaster: failure.
        h.ptype = 1;
        assert_eq!(
            it.r_handle_enchant(&mut h, 1, false, false),
            REnchantToItemResult::Failure
        );
    }

    #[test]
    fn r_handle_restore_enchant_item_branches() {
        let mut h = level_host();
        h.random = vec![50, 60];
        let mut it = item(1, 0);
        it.enchant_restore = true;
        assert_eq!(
            it.r_handle_restore_enchant_item(&mut h, 50),
            RRestoreEnchantFailedItemResult::Success
        );
        // 10000 points: level 2, point 0. The restore flag is off.
        assert_eq!((it.enchant_restore, it.level, it.enchant_point), (false, 2, 0));
        assert_eq!(
            it.r_handle_restore_enchant_item(&mut h, 50),
            RRestoreEnchantFailedItemResult::Failure
        );
        // The reset with point 0 does not change the level.
        assert_eq!(it.level, 2);
        // A success below the record point keeps the point.
        let mut it = item(1, 0);
        h.random = vec![0];
        assert_eq!(
            it.r_handle_restore_enchant_item(&mut h, 10000),
            RRestoreEnchantFailedItemResult::Success
        );
        h.ptype = 1;
        assert_eq!(
            it.r_handle_restore_enchant_item(&mut h, 100),
            RRestoreEnchantFailedItemResult::Failure
        );
    }

    #[test]
    fn r_enchant_fail_destroy_and_reset() {
        let h = level_host();
        let mut it = item(1, 500);
        it.enchant_consecutive_trial = 2;
        it.enchant_crack = 1;
        it.r_enchant_fail_destroy(&h);
        assert_eq!((it.level, it.enchant_restore), (1, false));
        assert_eq!(
            (it.enchant_point, it.enchant_consecutive_trial, it.enchant_crack),
            (0, 0, 0)
        );
        let mut it = item(2, 500);
        it.r_reset_enchant(&h);
        assert_eq!(
            (it.enchant_point, it.enchant_consecutive_trial, it.enchant_crack),
            (0, 0, 0)
        );
        assert_eq!(it.level, 2);
    }

    fn option_host() -> Recorder {
        let mut h = level_host();
        h.enchant_target = true;
        h.options.insert(
            100,
            RandomOptionRecord {
                group_key: 200,
                open_level: [1, 3, 5, 99, 99],
            },
        );
        h.groups.insert(
            200,
            RandomOptionGroupRecord {
                effect_group_key: [300, 301, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                effect_group_prob: [400, 500, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            },
        );
        for (k, keys) in [(300u64, [400u64, 401, 0, 0, 0]), (301, [402, 403, 0, 0, 0])] {
            h.effect_groups.insert(
                k,
                RandomEffectGroupRecord {
                    effect_key: keys,
                    effect_prob: [500, 400, 0, 0, 0],
                },
            );
        }
        h
    }

    fn data() -> Option<ItemRecordView> {
        Some(ItemRecordView {
            growth_id: 7,
            max_level: 5,
            random_option_key: 100,
        })
    }

    #[test]
    fn r_get_open_random_option_slot_count_cases() {
        let h = option_host();
        let mut it = item(1, 0);
        let d = data().unwrap();
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 1);
        it.level = 3;
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 2);
        it.level = 9;
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 3);
        it.level = 0;
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 0);
        // A slot in use above the open slots counts.
        it.level = 1;
        it.random_effect_group_id[2] = 9;
        it.random_effect_id[2] = 9;
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 3);
        // A group without an effect does not count.
        it.random_effect_id[2] = 0;
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &d), 1);
        // No record.
        it.random_effect_group_id[2] = 0;
        let missing = ItemRecordView {
            random_option_key: 55,
            ..d
        };
        assert_eq!(it.r_get_open_random_option_slot_count(&h, &missing), 0);
    }

    #[test]
    fn r_reset_random_option_guards() {
        let mut h = option_host();
        let mut it = item(1, 0);
        // A client request needs the fix info.
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::ClientRequest, None),
            0
        );
        assert_eq!(
            it.r_reset_random_option(&mut h, None, RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        h.enchant_target = false;
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        h.enchant_target = true;
        it.count = 2;
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        it.count = 1;
        // No open slot (level 0 and open level 1).
        it.level = 0;
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        it.level = 1;
        // No option, no group key, no group record.
        let no_key = ItemRecordView {
            random_option_key: 55,
            ..data().unwrap()
        };
        assert_eq!(
            it.r_reset_random_option(&mut h, Some(no_key), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        h.options.insert(
            101,
            RandomOptionRecord {
                group_key: 0,
                open_level: [1, 0, 0, 0, 0],
            },
        );
        assert_eq!(
            it.r_reset_random_option(
                &mut h,
                Some(ItemRecordView {
                    random_option_key: 101,
                    ..no_key
                }),
                RPolishToItemReason::EnchantLevelUp,
                None
            ),
            0
        );
        h.options.insert(
            102,
            RandomOptionRecord {
                group_key: 999,
                open_level: [1, 0, 0, 0, 0],
            },
        );
        assert_eq!(
            it.r_reset_random_option(
                &mut h,
                Some(ItemRecordView {
                    random_option_key: 102,
                    ..no_key
                }),
                RPolishToItemReason::EnchantLevelUp,
                None
            ),
            0
        );
    }

    #[test]
    fn r_reset_random_option_rolls() {
        // Level up: the empty slot 0 changes. Group value 100 <= 400: group 300. Effect value 100 <= 500: 400.
        let mut h = option_host();
        h.random = vec![100, 100];
        let mut it = item(1, 0);
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            1
        );
        assert_eq!((it.random_effect_group_id[0], it.random_effect_id[0]), (300, 400));
        assert_eq!(h.calls, ["rand 1000", "rand 1000"]);
        // A level-up keeps a slot that has a group and an effect.
        let mut h = option_host();
        h.random = vec![100, 100];
        let mut it = item(1, 0);
        it.random_effect_group_id[0] = 9;
        it.random_effect_id[0] = 9;
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        // A client request keeps a fixed slot.
        let mut h = option_host();
        let mut it = item(1, 0);
        it.random_effect_group_id[0] = 9;
        it.random_effect_id[0] = 9;
        assert_eq!(
            it.r_reset_random_option(
                &mut h,
                data(),
                RPolishToItemReason::ClientRequest,
                Some(&[true, false, false, false, false])
            ),
            0
        );
        h.random = vec![700, 100];
        assert_eq!(
            it.r_reset_random_option(
                &mut h,
                data(),
                RPolishToItemReason::ClientRequest,
                Some(&[false; 5])
            ),
            1
        );
        // 700 > 400: 300 in the second group: group 301, effect 402.
        assert_eq!((it.random_effect_group_id[0], it.random_effect_id[0]), (301, 402));
        // A group value that selects nothing gives the alert.
        let mut h = option_host();
        h.random = vec![1000];
        let mut it = item(1, 0);
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        assert_eq!(h.calls, ["rand 1000", "alert NoEffectGroup"]);
        // A duplicated group selects again.
        let mut h = option_host();
        let mut it = item(1, 0);
        it.random_effect_group_id[1] = 300;
        it.random_effect_id[1] = 9;
        h.random = vec![100, 700, 100];
        assert_eq!(
            it.r_reset_random_option(
                &mut h,
                data(),
                RPolishToItemReason::ClientRequest,
                Some(&[false, true, false, false, false])
            ),
            1
        );
        assert_eq!(it.random_effect_group_id[0], 301);
        // An effect value that selects nothing gives the alert.
        let mut h = option_host();
        h.random = vec![100, 1000];
        let mut it = item(1, 0);
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
        assert_eq!(h.calls.last(), Some(&"alert NoEffect".to_owned()));
        // No effect group record.
        let mut h = option_host();
        h.effect_groups.remove(&300);
        h.random = vec![100];
        let mut it = item(1, 0);
        assert_eq!(
            it.r_reset_random_option(&mut h, data(), RPolishToItemReason::EnchantLevelUp, None),
            0
        );
    }
}
