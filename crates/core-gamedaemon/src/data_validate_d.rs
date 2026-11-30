//! `DataManager.cpp` of card gd-11 (lift file `datamanager_cpp_3.cpp`): `Data::validate*` functions for guild
//! bank item, guild craft recipe, guild uniform component/category/quota, item fusion, item random ability and
//! option, job style, and jumping character.
//!
//! LIFT: the C++ reads the data table records at raw byte offsets. See [`crate::data_hidden_zone`].

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::DebugChecker;
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The loader index of the guild bank item table.
const GUILD_BANK_ITEM_LOADER_DEF: usize = 99;
/// The loader index of the guild craft recipe table.
const GUILD_CRAFT_RECIPE_LOADER_DEF: usize = 102;
/// The loader index of the guild uniform component table.
const GUILD_UNIFORM_COMPONENT_LOADER_DEF: usize = 106;
/// The loader index of the guild uniform param type category table.
const GUILD_UNIFORM_PARAM_TYPE_CATEGORY_LOADER_DEF: usize = 107;
/// The loader index of the guild uniform recipe table.
const GUILD_UNIFORM_RECIPE_LOADER_DEF: usize = 108;
/// The loader index of the guild uniform registration quota table.
const GUILD_UNIFORM_REGISTRATION_QUOTA_LOADER_DEF: usize = 109;
/// The loader index of the item brand table.
const ITEM_BRAND_LOADER_DEF: usize = 112;
/// The loader index of the item fusion table.
const ITEM_FUSION_LOADER_DEF: usize = 117;
/// The loader index of the item random ability section table.
const ITEM_RANDOM_ABILITY_SECTION_LOADER_DEF: usize = 119;
/// The loader index of the item random ability slot table.
const ITEM_RANDOM_ABILITY_SLOT_LOADER_DEF: usize = 120;
/// The loader index of the item random effect group table.
const ITEM_RANDOM_EFFECT_GROUP_LOADER_DEF: usize = 121;
/// The loader index of the item random option table.
const ITEM_RANDOM_OPTION_LOADER_DEF: usize = 122;
/// The loader index of the item random option group table.
const ITEM_RANDOM_OPTION_GROUP_LOADER_DEF: usize = 123;
/// The loader index of the job style table.
const JOB_STYLE_LOADER_DEF: usize = 133;
/// The loader index of the jumping character table.
const JUMPING_CHARACTER_LOADER_DEF: usize = 135;
/// The loader index of the skill trait table.
const SKILL_TRAIT_LOADER_DEF: usize = 211;

/// Unpacks a packed item key (`id` in low 32 bits, signed `level` in byte 4).
fn unpack_item_key(packed: u64) -> (i32, i8) {
    let b = packed.to_le_bytes();
    let id = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let level = i8::from_le_bytes([b[4]]);
    (id, level)
}

/// Formats a `u64` like MSVC `%#I64x` (`"0"` for zero, `"0x<hex>"` otherwise).
fn fmt_alt_hex(value: u64) -> String {
    if value == 0 {
        "0".to_owned()
    } else {
        format!("0x{value:x}")
    }
}

/// PDB: `Data::validateGuildBankItem` (GameDaemon 0x650640).
///
/// Walks table 99. Requires `bank_item` (+16) to have non-zero item id and level 1, `bank_item_round_lot >= 0`
/// (+24), and `bank_item_max_count >= 0` (+32). Returns 0 or `0x10_0000_0000`.
pub fn validate_guild_bank_item(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(GUILD_BANK_ITEM_LOADER_DEF) {
        let packed = rec.u64_at(16);
        let (data, level) = unpack_item_key(packed);
        let round_lot = rec.i16_at(24);
        let max_count = rec.i64_at(32);
        if data == 0 || i16::from(level) != 1 || round_lot < 0 || max_count < 0 {
            fail(
                dc,
                format_args!(
                    "[guild-bank-item], invalid guild bank item data, itemData:{data}, itemLevel:{level}, itemRoundLot:{round_lot}, itemMaxCount:0x{:X}",
                    max_count.cast_unsigned()
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x10_0000_0000 }
}

/// PDB: `Data::validateGuildCraftRecipe` (GameDaemon 0x650790).
///
/// Walks table 102 for active recipes (`use_state == 2` at +399). Checks `contract_bm_item` (+120),
/// `rent_bm_item` (+136), up to 15 `material` slots (+152, counts +272), up to 3 `brand_material` slots (+336,
/// condition types +360 in `1..49`, counts +364, against table 112), and `result` (+384, count +392 > 0) against
/// table 114. Returns 0 or `0x20_0000_0000`.
// BUG(fixed): 0x650790: the DIFF lift in `datamanager_cpp_3.cpp` placed the merged `ok = false` tail outside the
// `result` failure `if`/`else`, which cleared `ok` on valid `use_state == 2` recipes without logging. Fix: clear
// `ok` only on the two `result` failure branches. Client sees: valid guild craft recipes pass validation.
// ❓ Only IDA disassembly of 0x650790 can confirm the exact jump target past the merged `ok = false` block.
pub fn validate_guild_craft_recipe(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(GUILD_CRAFT_RECIPE_LOADER_DEF) {
        if rec.i8_at(399) != 2 {
            continue;
        }
        let recipe_id = rec.i32_at(8);
        let contract_bm = rec.u64_at(120);
        if contract_bm != 0 && tables.find(ITEM_LOADER_DEF, contract_bm).is_none() {
            let (id, level) = unpack_item_key(contract_bm);
            fail(
                dc,
                format_args!(
                    "[guild-craft-recipe], invalid guild craft contract bm item, recipeId:{recipe_id}, contractBMItemId:{id}, constractBMItemLevel:{level}"
                ),
            );
            ok = false;
        }
        let rent_bm = rec.u64_at(136);
        if rent_bm != 0 && tables.find(ITEM_LOADER_DEF, rent_bm).is_none() {
            let (id, level) = unpack_item_key(rent_bm);
            fail(
                dc,
                format_args!(
                    "[guild-craft-recipe], invalid guild craft rent bm item, recipeId:{recipe_id}, rentBMItemId:{id}, rentBMItemLevel:{level}"
                ),
            );
            ok = false;
        }
        for i in 0..15_usize {
            let mat = rec.u64_at(152 + 8 * i);
            let mat_count = rec.i16_at(272 + 2 * i);
            if mat == 0 && mat_count == 0 {
                break;
            }
            if tables.find(ITEM_LOADER_DEF, mat).is_none() {
                let (id, level) = unpack_item_key(mat);
                fail(
                    dc,
                    format_args!(
                        "[guild-craft-recipe], invalid guild craft material item, recipeId:{recipe_id}, materialItemId:{id}, materialItemLevel:{level}"
                    ),
                );
                ok = false;
            }
        }
        for i in 0..3_usize {
            let brand = rec.u64_at(336 + 8 * i);
            let brand_count = rec.i16_at(364 + 2 * i);
            if brand == 0 && brand_count == 0 {
                break;
            }
            let cond = rec.i8_at(360 + i);
            let brand_id = low_int(brand);
            if !(1..49).contains(&cond) {
                fail(
                    dc,
                    format_args!(
                        "[guild-craft-recipe], invalid guild craft brand material condition type, recipeId:{recipe_id}, brandId:{brand_id}, conditionType:{cond}"
                    ),
                );
                ok = false;
            }
            if tables.find(ITEM_BRAND_LOADER_DEF, brand).is_none() {
                fail(
                    dc,
                    format_args!(
                        "[guild-craft-recipe], invalid guild craft brand material item, recipeId:{recipe_id}, brandId:{brand_id}, conditionType:{cond}"
                    ),
                );
                ok = false;
            }
        }
        let result = rec.u64_at(384);
        let result_count = rec.i16_at(392);
        if result != 0 && result_count > 0 {
            if tables.find(ITEM_LOADER_DEF, result).is_none() {
                let (id, level) = unpack_item_key(result);
                fail(
                    dc,
                    format_args!(
                        "[guild-craft-recipe], invalid guild craft production item, recipeId:{recipe_id}, productionItemId:{id}, productionItemLevel:{level}"
                    ),
                );
                ok = false;
            }
        } else {
            fail(
                dc,
                format_args!(
                    "[guild-craft-recipe], invalid guild craft recipe, not exist result, recipeId:{recipe_id}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x20_0000_0000 }
}

/// PDB: `Data::validateGuildUniformComponent` (GameDaemon 0x650b90).
///
/// Walks table 106 for usable components (+18 != 0). Requires `recipe_id` (+24) in table 108, up to 5 bank items
/// (+48, counts +88) in table 114 as grocery (+2 == 2) bank items (+2394 != 0), and up to 2 required items (+16,
/// counts +32) in table 114. Returns 0 or `0x40_0000_0000`.
pub fn validate_guild_uniform_component(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(GUILD_UNIFORM_COMPONENT_LOADER_DEF) {
        if rec.u8_at(18) == 0 {
            continue;
        }
        let param_type = rec.i32_at(8);
        let param_value = rec.i32_at(12);
        let recipe_key = rec.u64_at(24);
        let Some(recipe) = tables.find(GUILD_UNIFORM_RECIPE_LOADER_DEF, recipe_key) else {
            let recipe_id_low = low_int(recipe_key);
            fail(
                dc,
                format_args!(
                    "[guild-uniform-recipe], invalid recipe id, paramType:{param_type}, paramValue:{param_value}, recipeId:{recipe_id_low}"
                ),
            );
            ok = false;
            continue;
        };
        let recipe_id = recipe.i32_at(8);
        for i in 0..5_usize {
            let bank_item = recipe.u64_at(48 + 8 * i);
            let bank_count = recipe.i32_at(88 + 4 * i);
            if bank_item == 0 && bank_count == 0 {
                break;
            }
            match tables.find(ITEM_LOADER_DEF, bank_item) {
                None => {
                    fail(
                        dc,
                        format_args!(
                            "[guild-uniform-recipe], not found required bank item, paramType:{param_type}, paramValue:{param_value}, recipeId:{recipe_id}, bankItemIndex:{i}"
                        ),
                    );
                    ok = false;
                }
                Some(item) if item.i16_at(2) == 2 => {
                    if item.u8_at(2394) == 0 {
                        fail(
                            dc,
                            format_args!(
                                "[guild-uniform-recipe], is not bank item, paramType:{param_type}, paramValue:{param_value}, recipeId:{recipe_id}, bankItemIndex:{i}"
                            ),
                        );
                        ok = false;
                    }
                }
                Some(_) => {
                    fail(
                        dc,
                        format_args!(
                            "[guild-uniform-recipe], is not grocery bank item, paramType:{param_type}, paramValue:{param_value}, recipdeId:{recipe_id}, bankItemIndex:{i}"
                        ),
                    );
                    ok = false;
                }
            }
        }
        for i in 0..2_usize {
            let req_item = recipe.u64_at(16 + 8 * i);
            let req_count = recipe.i32_at(32 + 4 * i);
            if req_item == 0 && req_count == 0 {
                break;
            }
            if tables.find(ITEM_LOADER_DEF, req_item).is_none() {
                fail(
                    dc,
                    format_args!(
                        "[guild-uniform-recipe], not found required item, paramType:{param_type}, paramValue:{param_value}, recipeId:{recipe_id}, bankItemIndex:{i}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x40_0000_0000 }
}

/// PDB: `Data::validateGuildUniformParamTypeCategory` (GameDaemon 0x650e50).
///
/// Walks table 107. Requires `payment_type == 1` (+132) and requires `master_param_type` (+128) to appear in
/// `param_type[0..28]` (+16, terminated by 0). Returns 0 or `0x80_0000_0000`.
pub fn validate_guild_uniform_param_type_category(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(GUILD_UNIFORM_PARAM_TYPE_CATEGORY_LOADER_DEF) {
        let key = rec.u64_at(8);
        let payment_type = rec.i8_at(132);
        if payment_type != 1 {
            fail(
                dc,
                format_args!(
                    "[guild-uniform-param-type-category], invalid payment type, category:0x{key:X}, paymentType:{payment_type}"
                ),
            );
            ok = false;
        }
        let master = rec.i32_at(128);
        let mut found = false;
        for i in 0..28_usize {
            let pt = rec.i32_at(16 + 4 * i);
            if pt == 0 {
                break;
            }
            if !found && master == pt {
                found = true;
            }
        }
        if !found {
            fail(
                dc,
                format_args!(
                    "[guild-uniform-param-type-category], not exist master param, category:0x{key:X}, masteryParam:{master}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x80_0000_0000 }
}

/// PDB: `Data::validateGuildUniformRegistrationQuota` (GameDaemon 0x650ff0).
///
/// Walks table 109. Requires non-zero `payment_item` (+16) and positive `payment_item_count` (+24), with the item
/// present in table 114. Logs a crash summary when any record fails. Returns 0 or `0x100_0000_0000`.
pub fn validate_guild_uniform_registration_quota(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(GUILD_UNIFORM_REGISTRATION_QUOTA_LOADER_DEF) {
        let step = rec.i8_at(8);
        let payment = rec.u64_at(16);
        let count = rec.i32_at(24);
        let (item_id, item_level) = unpack_item_key(payment);
        if payment != 0 && count > 0 {
            if tables.find(ITEM_LOADER_DEF, payment).is_none() {
                fail(
                    dc,
                    format_args!(
                        "[data], invalid guild uniform registration quota, cannot find payment item, increase-step:{step}, paymentItemId:{item_id}, paymentItemLevel:{item_level}"
                    ),
                );
                ok = false;
            }
        } else {
            fail(
                dc,
                format_args!(
                    "[data], invalid guild uniform registration quota, invalid payment item data, increase-step:{step}, paymentItemId:{item_id}, paymentItemLevel:{item_level}, paymentItemCount:{count}"
                ),
            );
            ok = false;
        }
    }
    if !ok {
        dm_crash(
            dc,
            format_args!("[data], invalid guild uniform registration quota,"),
        );
    }
    if ok { 0 } else { 0x100_0000_0000 }
}

/// PDB: `Data::validateItemFusion` (GameDaemon 0x65fac0).
///
/// Walks table 117. Requires `category` (+8) in `1..40` and `result_item_rate_total == 10000` (+832). Returns 0
/// or `0x1000_0000_0000_0000`.
pub fn validate_item_fusion(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ITEM_FUSION_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        let category = rec.i16_at(8);
        if !(1..40).contains(&category) {
            fail(
                dc,
                format_args!(
                    "[data], validate item-fusion, invalid category, alias:{alias}, category:{category}"
                ),
            );
            ok = false;
        }
        let rate_total = rec.i32_at(832);
        if rate_total != 10000 {
            fail(
                dc,
                format_args!(
                    "[data], validate item-fusion, invalid result-item-rate-total, alias:{alias}, result-item-rate-total:{rate_total}"
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x1000_0000_0000_0000 }
}

/// PDB: `Data::validateItemRandomAbility` (GameDaemon 0x650190).
///
/// Walks slot table 120 (requiring at least one 100% section in `+40..+43` / `+48..+72` found in table 119, and
/// `ability` at +24 in `{0} | 2..=33`) and section table 119 (requiring non-zero `distribution_type` at +40).
/// Returns 0 or `0x2000_0000`.
pub fn validate_item_random_ability(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, slot) in tables.snapshot(ITEM_RANDOM_ABILITY_SLOT_LOADER_DEF) {
        let alias = wide_text(slot.alias());
        let has_100 = (0..3_usize).any(|i| {
            slot.i8_at(40 + i) == 100
                && tables
                    .find(ITEM_RANDOM_ABILITY_SECTION_LOADER_DEF, slot.u64_at(48 + 8 * i))
                    .is_some()
        });
        if !has_100 {
            dm_crash(
                dc,
                format_args!(
                    "[data], item random ability slot has no 100 percent section, item-random-ability-slot-alias:{alias}"
                ),
            );
            ok = false;
        }
        let ability = slot.i8_at(24);
        if !matches!(ability, 0 | 2..=33) {
            dm_crash(
                dc,
                format_args!(
                    "[data], item random ability slot, invalid ability(item-ability), item-random-ability-slot-alias:{alias}, ability:{ability}"
                ),
            );
            ok = false;
        }
    }
    for (_, section) in tables.snapshot(ITEM_RANDOM_ABILITY_SECTION_LOADER_DEF) {
        if section.u64_at(40) == 0 {
            dm_crash(
                dc,
                format_args!(
                    "[data], item random ability section has not available random distribution type, item-random-ability-section-alias:{}",
                    wide_text(section.alias())
                ),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 0x2000_0000 }
}

/// PDB: `Data::validateItemRandomOption` (GameDaemon 0x65ec60).
///
/// Walks table 122. Checks `r_random_option_group` (+24) in table 123, non-negative `r_random_option_enchant_level`
/// (+32..+37), group count >= enchant count, group weight sum == 1000 (+184), and each referenced effect group in
/// table 121 (at least one effect at +24 and effect weight sum == 1000 at +64). Returns 0 or `0x40_0000_0000_0000`.
// ❓ The format string for negative `r_random_option_enchant_level` (`aDataDataValida_252`) is not in the lift
// cache; the lift wording is kept.
pub fn validate_item_random_option(dc: &mut DebugChecker, tables: &RawTables) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(ITEM_RANDOM_OPTION_LOADER_DEF) {
        let alias = wide_text(rec.alias());
        let group_key = rec.u64_at(24);
        if group_key == 0 {
            fail(
                dc,
                format_args!("validate item-random-option, invalid r-random-option-group, data:{alias}"),
            );
            ok = false;
            continue;
        }
        let Some(group) = tables.find(ITEM_RANDOM_OPTION_GROUP_LOADER_DEF, group_key) else {
            let gk_hex = fmt_alt_hex(group_key);
            fail(
                dc,
                format_args!(
                    "validate item-random-option, can not find r-random-option-group, data:{alias}, r-random-option-group key:{gk_hex}"
                ),
            );
            ok = false;
            continue;
        };
        let mut enchant_count = 0_i32;
        for i in 0..5_usize {
            if rec.i8_at(32 + i) < 0 {
                fail(
                    dc,
                    format_args!(
                        "validate item-random-option, invalid r-random-option-enchant-level, data:{alias}, r-random-option-enchant-level:{},{},{},{},{}",
                        rec.i8_at(32),
                        rec.i8_at(33),
                        rec.i8_at(34),
                        rec.i8_at(35),
                        rec.i8_at(36)
                    ),
                );
                ok = false;
                break;
            }
            enchant_count += 1;
        }
        // PARITY: 0x65ec60 tests the outer `ok` flag before running the group weight and effect group checks.
        if !ok {
            continue;
        }
        let group_alias = wide_text(group.alias());
        let mut group_count = 0_i32;
        let mut group_weight_sum = 0_i32;
        for i in 0..20_usize {
            if group.u64_at(24 + 8 * i) != 0 {
                group_count += 1;
                group_weight_sum = group_weight_sum.wrapping_add(i32::from(group.i16_at(184 + 2 * i)));
            }
        }
        if enchant_count > group_count {
            fail(
                dc,
                format_args!(
                    "validate item-random-option, must be al least {enchant_count} r-effect-group-1~20, item-random-option:{alias}, item-random-option-group:{group_alias}, count:{group_count}"
                ),
            );
            ok = false;
        }
        if group_weight_sum != 1000 {
            fail(
                dc,
                format_args!(
                    "validate item-random-option, The sum of r-effect-group-weight should be 1000. r-effect-group-weight-1~20, item-random-option:{alias}, item-random-option-group:{group_alias}, sum:{group_weight_sum}"
                ),
            );
            ok = false;
        }
        for i in 0..20_usize {
            let eg_key = group.u64_at(24 + 8 * i);
            let eg_weight = group.i16_at(184 + 2 * i);
            if eg_key == 0 && eg_weight == 0 {
                continue;
            }
            let Some(eg) = tables.find(ITEM_RANDOM_EFFECT_GROUP_LOADER_DEF, eg_key) else {
                let nth = i + 1;
                let eg_hex = fmt_alt_hex(eg_key);
                fail(
                    dc,
                    format_args!(
                        "validate item-random-option, can not find r-effect-group from item-random-option-group, item-random-option:{alias}, item-random-option-group:{group_alias}, r-effect-group-{nth}:{eg_hex}"
                    ),
                );
                ok = false;
                continue;
            };
            let eg_alias = wide_text(eg.alias());
            let mut has_effect = false;
            let mut effect_weight_sum = 0_i32;
            for k in 0..5_usize {
                if eg.u64_at(24 + 8 * k) != 0 {
                    has_effect = true;
                    effect_weight_sum = effect_weight_sum.wrapping_add(i32::from(eg.i16_at(64 + 2 * k)));
                }
            }
            if !has_effect {
                fail(
                    dc,
                    format_args!(
                        "validate item-random-option, must be al least one r-effect-1~5, item-random-option:{alias}, item-random-option-group:{group_alias}, item-random-effect-group:{eg_alias}"
                    ),
                );
                ok = false;
            }
            if effect_weight_sum != 1000 {
                fail(
                    dc,
                    format_args!(
                        "validate item-random-option, The sum of r-effect-weight should be 1000. r-effect-group-weight-1~20, item-random-option:{alias}, item-random-option-group:{group_alias}, item-random-effect-group:{eg_alias}, sum:{effect_weight_sum}"
                    ),
                );
                ok = false;
            }
        }
    }
    if ok { 0 } else { 0x40_0000_0000_0000 }
}

/// Class enable flags in `GamedConfig` (+0x303..=+0x30A) shared by job/skill validators.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobEnableRules {
    /// Job 4 (`GamedConfig::_shooterEnable`, +0x306).
    pub shooter_enable: bool,
    /// Job 8 (`GamedConfig::_swordMasterEnable`, +0x303).
    pub sword_master_enable: bool,
    /// Job 9 (`GamedConfig::_warlockEnable`, +0x304).
    pub warlock_enable: bool,
    /// Job 10 (`GamedConfig::_soulFighterEnable`, +0x305).
    pub soul_fighter_enable: bool,
    /// Job 11 (`GamedConfig::_warriorEnable`, +0x307).
    pub warrior_enable: bool,
    /// Job 12 (`GamedConfig::_archerEnable`, +0x308).
    pub archer_enable: bool,
    /// Job 13 (`GamedConfig::_spearMasterEnable`, +0x309).
    pub spear_master_enable: bool,
    /// Job 14 (`GamedConfig::_thundererEnable`, +0x30A).
    pub thunderer_enable: bool,
}

impl JobEnableRules {
    /// Returns `true` when `job` (`1..15`) is enabled by `GamedConfig`.
    pub fn is_job_enabled(self, job: i32) -> bool {
        match job {
            4 => self.shooter_enable,
            8 => self.sword_master_enable,
            9 => self.warlock_enable,
            10 => self.soul_fighter_enable,
            11 => self.warrior_enable,
            12 => self.archer_enable,
            13 => self.spear_master_enable,
            14 => self.thunderer_enable,
            _ => true,
        }
    }
}

/// PDB: `Data::validateJobStyle` (GameDaemon 0x65d8b0).
///
/// Iterates enabled jobs `1..15` and styles `0..10`. Whenever table 211 contains `(job, style, tier=0, var=1)`,
/// requires table 133 to contain `(job, style)` with byte +16 non-zero. Returns 0 or `0x10_0000_0000_0000`.
// ❓ `CreatureProperty::JOB_NAMES`, `Data::SKILLTRAIT_JOB_STYLE_NAMES`, and the two failure format strings
// (`aDataDataValida_638`, `aDataDataValida_613`) are not in the lift cache; name closures and lift wordings are used.
pub fn validate_job_style(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rules: JobEnableRules,
    job_name: &impl Fn(i32) -> String,
    style_name: &impl Fn(i32) -> String,
) -> u64 {
    let mut ok = true;
    for job in 1..15_i32 {
        if !rules.is_job_enabled(job) {
            continue;
        }
        let job_byte = u32::from(job.to_le_bytes()[0]);
        for style in 0..10_i32 {
            let style_byte = u32::from(style.to_le_bytes()[0]);
            let skill_trait_key = u64::from(job_byte | (style_byte << 8) | (1_u32 << 24));
            if tables.find(SKILL_TRAIT_LOADER_DEF, skill_trait_key).is_none() {
                continue;
            }
            let job_style_key = u64::from(job_byte | (style_byte << 8));
            match tables.find(JOB_STYLE_LOADER_DEF, job_style_key) {
                None => {
                    let jn = job_name(job);
                    let sn = style_name(style);
                    fail(
                        dc,
                        format_args!(
                            "validate job style, job style data not exist, job:{jn}, job-style:{sn}"
                        ),
                    );
                    ok = false;
                }
                Some(rec) if rec.u8_at(16) == 0 => {
                    let jn = job_name(job);
                    let sn = style_name(style);
                    fail(
                        dc,
                        format_args!("validate job style, invalid job style data, job:{jn}, job-style:{sn}"),
                    );
                    ok = false;
                }
                Some(_) => {}
            }
        }
    }
    if ok { 0 } else { 0x10_0000_0000_0000 }
}

/// Seams for `Data::JumpingCharacterData` methods that are `LIFT_STUB` in `bns-lift`.
// ❓ `addJumpingTutorialZone` (0x617880) and `addJumpingCharacter` (0x617760) are `LIFT_STUB` in `bns-lift`.
pub trait JumpingCharacterSeams {
    /// PDB: `Data::JumpingCharacterData::addJumpingTutorialZone` (GameDaemon 0x617880).
    fn add_jumping_tutorial_zone(&mut self, job: i8, zone_id: u32) -> bool;

    /// PDB: `Data::JumpingCharacterData::addJumpingCharacter` (GameDaemon 0x617760).
    fn add_jumping_character(&mut self, job: i8, record_key: u64) -> bool;
}

/// Returns `true` when `item`'s 4-byte equip job list at +127 is either empty (first byte 0) or contains `job`.
fn item_allows_job(item: &RawRecord, job: i8) -> bool {
    let mut all_empty = true;
    for j in 0..4_usize {
        let entry = item.i8_at(127 + j);
        if entry == 0 {
            break;
        }
        if entry == job {
            return true;
        }
        all_empty = false;
    }
    all_empty
}

/// PDB: `Data::validateJumpingCharacter` (GameDaemon 0x653ef0).
///
/// Walks table 135. Checks up to 4 tutorial zones (+32) in table 247, optional `equip_costume` (+64) and
/// `equip_weapon` (+72) in table 114, and registers creation-enabled records (+80 != 0) via `seams`. Returns 0 or 1.
// ❓ `Data::ItemRecordSubDefs`, `ITEM_EQUIP_TYPE_NAMES`, and `ITEM_TIME_LIMIT_TYPE_NAMES` are empty in the lift
// (`L""`).
pub fn validate_jumping_character(
    dc: &mut DebugChecker,
    tables: &RawTables,
    seams: &mut impl JumpingCharacterSeams,
) -> u64 {
    let mut ok = true;
    for (key, rec) in tables.snapshot(JUMPING_CHARACTER_LOADER_DEF) {
        let job = rec.i8_at(8);
        let jlevel = rec.i8_at(9);
        let alias = wide_text(rec.alias());

        for i in 0..4_usize {
            let zone_key = rec.u64_at(32 + 8 * i);
            if zone_key == 0 {
                break;
            }
            if let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) {
                if !seams.add_jumping_tutorial_zone(job, zone.u32_at(8)) {
                    ok = false;
                }
            } else {
                let idx = i + 1;
                fail(
                    dc,
                    format_args!(
                        "cannot found tutorial zone data, job:{job}, alias:{alias}, index:{idx}, zoneKey:{}",
                        zone_key.cast_signed()
                    ),
                );
                ok = false;
            }
        }

        let costume_key = rec.u64_at(64);
        if costume_key != 0 {
            if let Some(item) = tables.find(ITEM_LOADER_DEF, costume_key) {
                let item_id = item.i32_at(8);
                let item_level = item.i8_at(12);
                if item.i16_at(2) != 1 || item.i8_at(133) != 2 || item.i8_at(1937) != 1 {
                    fail(
                        dc,
                        format_args!(
                            "validateJumpingCharacter; invalid equip costume item, job:{job}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}, itemSubType:, equipType:, timeLimitType:"
                        ),
                    );
                    ok = false;
                } else if !item_allows_job(item, job) {
                    fail(
                        dc,
                        format_args!(
                            "validateJumpingCharacter; cannot equip costume, job:{job}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}"
                        ),
                    );
                    ok = false;
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "[data], validateJumpingCharacter; cannot found equip costume item data, job:{job}, alias:{alias}, costumeKey:{}",
                        costume_key.cast_signed()
                    ),
                );
                ok = false;
            }
        }

        let weapon_key = rec.u64_at(72);
        if weapon_key != 0 {
            if let Some(item) = tables.find(ITEM_LOADER_DEF, weapon_key) {
                let item_id = item.i32_at(8);
                let item_level = item.i8_at(12);
                if item.i16_at(2) == 0 && item.i8_at(133) == 1 && item.i8_at(1937) == 1 {
                    if !item_allows_job(item, job) {
                        fail(
                            dc,
                            format_args!(
                                "validateJumpingCharacter; cannot equip weapon, job:{job}, jumpingLevel:{jlevel}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}"
                            ),
                        );
                        ok = false;
                    }
                    let equip_level = item.i8_at(124);
                    if jlevel < equip_level {
                        fail(
                            dc,
                            format_args!(
                                "validateJumpingCharacter; invalid equip-level, job:{job}, jumpingLevel:{jlevel}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}, itemEquipLevel:{equip_level}"
                            ),
                        );
                        ok = false;
                    }
                    let pc_cafe = item.u8_at(1676);
                    let equip_faction = item.i64_at(520);
                    let equip_faction_level = item.i16_at(528);
                    let filter_equip = item.i64_at(56);
                    if pc_cafe != 0 || equip_faction != 0 || equip_faction_level != 0 || filter_equip != 0 {
                        let ef_low = low_int(equip_faction.cast_unsigned());
                        let fe_low = low_int(filter_equip.cast_unsigned());
                        fail(
                            dc,
                            format_args!(
                                "validateJumpingCharacter; invalid field value, job:{job}, jumpingLevel:{jlevel}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}, pccafe_ncsoft_korea_only:{pc_cafe}, equip_faction:{ef_low}, equip_faction_level:{equip_faction_level}, filter_equip:{fe_low}"
                            ),
                        );
                        ok = false;
                    }
                } else {
                    fail(
                        dc,
                        format_args!(
                            "validateJumpingCharacter; invalid equip weapon item, job:{job}, jumpingLevel:{jlevel}, alias:{alias}, itemDataId:{item_id}, itemLevel:{item_level}, itemSubType:, equipType:, timeLimitType:"
                        ),
                    );
                    ok = false;
                }
            } else {
                fail(
                    dc,
                    format_args!(
                        "[data], validateJumpingCharacter; cannot found equip weapon item data, job:{job}, jumpingLevel:{jlevel}, alias:{alias}, weaponKey:{}",
                        weapon_key.cast_signed()
                    ),
                );
                ok = false;
            }
        }

        if rec.u8_at(80) != 0 && !seams.add_jumping_character(job, key) {
            ok = false;
        }
    }
    if ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_item(id: u32, level: u8) -> u64 {
        u64::from(id) | (u64::from(level) << 32)
    }

    #[test]
    fn validate_guild_bank_item_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut ok_rec = RawRecord::zeroed(40);
        ok_rec.set_u64_at(16, pack_item(10, 1));
        ok_rec.set_i16_at(24, 5);
        ok_rec.set_i64_at(32, 100);
        t.insert(GUILD_BANK_ITEM_LOADER_DEF, [(1, ok_rec.clone())].into());
        assert_eq!(validate_guild_bank_item(&mut dc, &t), 0);

        let mut bad_lvl = ok_rec.clone();
        bad_lvl.set_u64_at(16, pack_item(10, 2));
        let mut bad_lot = ok_rec.clone();
        bad_lot.set_i16_at(24, -1);
        let mut bad_max = ok_rec;
        bad_max.set_i64_at(32, -5);
        t.insert(
            GUILD_BANK_ITEM_LOADER_DEF,
            [(1, bad_lvl), (2, bad_lot), (3, bad_max)].into(),
        );
        assert_eq!(validate_guild_bank_item(&mut dc, &t), 0x10_0000_0000);
        assert_eq!(dc.data_validation_failure_count, 3);
    }

    #[test]
    fn validate_guild_craft_recipe_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let item = RawRecord::zeroed(32);
        let brand = RawRecord::zeroed(16);
        t.insert(ITEM_LOADER_DEF, [(100, item)].into());
        t.insert(ITEM_BRAND_LOADER_DEF, [(200, brand)].into());

        // Inactive (use_state != 2) and valid active (use_state == 2) both pass.
        let mut inactive = RawRecord::zeroed(408);
        inactive.set_i8_at(399, 1);
        let mut valid = RawRecord::zeroed(408);
        valid.set_i32_at(8, 1);
        valid.set_u64_at(120, 100);
        valid.set_u64_at(136, 100);
        valid.set_u64_at(152, 100);
        valid.set_i16_at(272, 1);
        valid.set_u64_at(336, 200);
        valid.set_i8_at(360, 1);
        valid.set_i16_at(364, 1);
        valid.set_u64_at(384, 100);
        valid.set_i16_at(392, 1);
        valid.set_i8_at(399, 2);
        t.insert(GUILD_CRAFT_RECIPE_LOADER_DEF, [(1, inactive), (2, valid)].into());
        assert_eq!(validate_guild_craft_recipe(&mut dc, &t), 0);

        // Missing contract, rent, material, bad brand cond + missing brand, missing result item, and empty result.
        let mut bad1 = RawRecord::zeroed(408);
        bad1.set_i8_at(399, 2);
        bad1.set_u64_at(120, 999);
        bad1.set_u64_at(136, 999);
        bad1.set_u64_at(152, 999);
        bad1.set_i16_at(272, 1);
        bad1.set_u64_at(336, 999);
        bad1.set_i8_at(360, 0);
        bad1.set_i16_at(364, 1);
        bad1.set_u64_at(384, 999);
        bad1.set_i16_at(392, 1);
        let mut bad2 = RawRecord::zeroed(408);
        bad2.set_i8_at(399, 2);
        t.insert(GUILD_CRAFT_RECIPE_LOADER_DEF, [(1, bad1), (2, bad2)].into());
        assert_eq!(validate_guild_craft_recipe(&mut dc, &t), 0x20_0000_0000);
        assert_eq!(dc.data_validation_failure_count, 7);
    }

    #[test]
    fn validate_guild_uniform_component_category_and_quota() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        let mut grocery_bank = RawRecord::zeroed(2400);
        grocery_bank.set_i16_at(2, 2);
        grocery_bank.set_u8_at(2394, 1);
        let mut grocery_non_bank = RawRecord::zeroed(2400);
        grocery_non_bank.set_i16_at(2, 2);
        let mut weapon = RawRecord::zeroed(2400);
        weapon.set_i16_at(2, 0);
        t.insert(
            ITEM_LOADER_DEF,
            [(1, grocery_bank), (2, grocery_non_bank), (3, weapon)].into(),
        );

        let mut recipe_ok = RawRecord::zeroed(112);
        recipe_ok.set_i32_at(8, 10);
        recipe_ok.set_u64_at(48, 1);
        recipe_ok.set_i32_at(88, 1);
        recipe_ok.set_u64_at(16, 3);
        recipe_ok.set_i32_at(32, 1);
        let mut recipe_bad = RawRecord::zeroed(112);
        recipe_bad.set_u64_at(48, 99);
        recipe_bad.set_i32_at(88, 1);
        recipe_bad.set_u64_at(56, 2);
        recipe_bad.set_i32_at(92, 1);
        recipe_bad.set_u64_at(64, 3);
        recipe_bad.set_i32_at(96, 1);
        recipe_bad.set_u64_at(16, 99);
        recipe_bad.set_i32_at(32, 1);
        t.insert(
            GUILD_UNIFORM_RECIPE_LOADER_DEF,
            [(10, recipe_ok), (11, recipe_bad)].into(),
        );

        let mut comp_ok = RawRecord::zeroed(32);
        comp_ok.set_u8_at(18, 1);
        comp_ok.set_u64_at(24, 10);
        let mut comp_unused = RawRecord::zeroed(32);
        comp_unused.set_u64_at(24, 999);
        t.insert(
            GUILD_UNIFORM_COMPONENT_LOADER_DEF,
            [(1, comp_ok), (2, comp_unused)].into(),
        );
        assert_eq!(validate_guild_uniform_component(&mut dc, &t), 0);

        let mut comp_missing = RawRecord::zeroed(32);
        comp_missing.set_u8_at(18, 1);
        comp_missing.set_u64_at(24, 999);
        let mut comp_bad = RawRecord::zeroed(32);
        comp_bad.set_u8_at(18, 1);
        comp_bad.set_u64_at(24, 11);
        t.insert(
            GUILD_UNIFORM_COMPONENT_LOADER_DEF,
            [(1, comp_missing), (2, comp_bad)].into(),
        );
        assert_eq!(validate_guild_uniform_component(&mut dc, &t), 0x40_0000_0000);

        // ParamTypeCategory.
        let mut cat_ok = RawRecord::zeroed(136);
        cat_ok.set_i32_at(16, 7);
        cat_ok.set_i32_at(128, 7);
        cat_ok.set_i8_at(132, 1);
        t.insert(GUILD_UNIFORM_PARAM_TYPE_CATEGORY_LOADER_DEF, [(1, cat_ok)].into());
        assert_eq!(validate_guild_uniform_param_type_category(&mut dc, &t), 0);
        let cat_bad = RawRecord::zeroed(136);
        t.insert(
            GUILD_UNIFORM_PARAM_TYPE_CATEGORY_LOADER_DEF,
            [(1, cat_bad)].into(),
        );
        assert_eq!(
            validate_guild_uniform_param_type_category(&mut dc, &t),
            0x80_0000_0000
        );

        // RegistrationQuota.
        let mut quota_ok = RawRecord::zeroed(32);
        quota_ok.set_u64_at(16, 1);
        quota_ok.set_i32_at(24, 2);
        t.insert(
            GUILD_UNIFORM_REGISTRATION_QUOTA_LOADER_DEF,
            [(1, quota_ok)].into(),
        );
        assert_eq!(validate_guild_uniform_registration_quota(&mut dc, &t), 0);
        let mut quota_missing = RawRecord::zeroed(32);
        quota_missing.set_u64_at(16, 999);
        quota_missing.set_i32_at(24, 1);
        let quota_zero = RawRecord::zeroed(32);
        t.insert(
            GUILD_UNIFORM_REGISTRATION_QUOTA_LOADER_DEF,
            [(1, quota_missing), (2, quota_zero)].into(),
        );
        assert_eq!(
            validate_guild_uniform_registration_quota(&mut dc, &t),
            0x100_0000_0000
        );
    }

    #[test]
    fn validate_item_fusion_and_random_ability_and_option() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();

        // ItemFusion.
        let mut fus_ok = RawRecord::zeroed(840);
        fus_ok.set_i16_at(8, 1);
        fus_ok.set_i32_at(832, 10000);
        t.insert(ITEM_FUSION_LOADER_DEF, [(1, fus_ok)].into());
        assert_eq!(validate_item_fusion(&mut dc, &t), 0);
        let mut fus_bad = RawRecord::zeroed(840);
        fus_bad.set_i16_at(8, 40);
        fus_bad.set_i32_at(832, 9999);
        t.insert(ITEM_FUSION_LOADER_DEF, [(1, fus_bad)].into());
        assert_eq!(validate_item_fusion(&mut dc, &t), 0x1000_0000_0000_0000);

        // ItemRandomAbility.
        let mut sec_ok = RawRecord::zeroed(48);
        sec_ok.set_u64_at(40, 1);
        let mut slot_ok = RawRecord::zeroed(72);
        slot_ok.set_i8_at(24, 2);
        slot_ok.set_i8_at(40, 100);
        slot_ok.set_u64_at(48, 10);
        t.insert(ITEM_RANDOM_ABILITY_SECTION_LOADER_DEF, [(10, sec_ok)].into());
        t.insert(ITEM_RANDOM_ABILITY_SLOT_LOADER_DEF, [(1, slot_ok)].into());
        assert_eq!(validate_item_random_ability(&mut dc, &t), 0);

        let sec_bad = RawRecord::zeroed(48);
        let mut slot_bad = RawRecord::zeroed(72);
        slot_bad.set_i8_at(24, 1); // ability 1 is disallowed
        t.insert(ITEM_RANDOM_ABILITY_SECTION_LOADER_DEF, [(10, sec_bad)].into());
        t.insert(ITEM_RANDOM_ABILITY_SLOT_LOADER_DEF, [(1, slot_bad)].into());
        assert_eq!(validate_item_random_ability(&mut dc, &t), 0x2000_0000);

        // ItemRandomOption.
        let mut eg = RawRecord::zeroed(80);
        eg.set_u64_at(24, 1);
        eg.set_i16_at(64, 1000);
        t.insert(ITEM_RANDOM_EFFECT_GROUP_LOADER_DEF, [(100, eg)].into());
        let mut grp = RawRecord::zeroed(224);
        for i in 0..5_usize {
            grp.set_u64_at(24 + 8 * i, 100);
            grp.set_i16_at(184 + 2 * i, 200);
        }
        t.insert(ITEM_RANDOM_OPTION_GROUP_LOADER_DEF, [(50, grp)].into());
        let mut opt = RawRecord::zeroed(168);
        opt.set_u64_at(24, 50);
        t.insert(ITEM_RANDOM_OPTION_LOADER_DEF, [(1, opt)].into());
        assert_eq!(validate_item_random_option(&mut dc, &t), 0);

        let opt_zero = RawRecord::zeroed(168);
        let mut opt_missing = RawRecord::zeroed(168);
        opt_missing.set_u64_at(24, 999);
        let mut opt_neg = RawRecord::zeroed(168);
        opt_neg.set_u64_at(24, 50);
        opt_neg.set_i8_at(32, -1);
        t.insert(
            ITEM_RANDOM_OPTION_LOADER_DEF,
            [(1, opt_zero), (2, opt_missing), (3, opt_neg)].into(),
        );
        assert_eq!(validate_item_random_option(&mut dc, &t), 0x40_0000_0000_0000);

        // Bad group weights and bad effect group weights.
        let mut eg_bad = RawRecord::zeroed(80);
        eg_bad.set_i16_at(64, 500);
        let mut grp_bad = RawRecord::zeroed(224);
        grp_bad.set_u64_at(24, 101);
        grp_bad.set_i16_at(184, 500);
        grp_bad.set_u64_at(32, 999);
        t.insert(ITEM_RANDOM_EFFECT_GROUP_LOADER_DEF, [(101, eg_bad)].into());
        t.insert(ITEM_RANDOM_OPTION_GROUP_LOADER_DEF, [(51, grp_bad)].into());
        let mut opt2 = RawRecord::zeroed(168);
        opt2.set_u64_at(24, 51);
        t.insert(ITEM_RANDOM_OPTION_LOADER_DEF, [(1, opt2)].into());
        assert_eq!(validate_item_random_option(&mut dc, &t), 0x40_0000_0000_0000);
    }

    #[test]
    fn validate_job_style_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let trait_key = u64::from(1_u32 | (2_u32 << 8) | (1_u32 << 24));
        let disabled_trait_key = u64::from(4_u32 | (1_u32 << 24));
        t.insert(
            SKILL_TRAIT_LOADER_DEF,
            [
                (trait_key, RawRecord::zeroed(16)),
                (disabled_trait_key, RawRecord::zeroed(16)),
            ]
            .into(),
        );
        let mut js = RawRecord::zeroed(24);
        js.set_u8_at(16, 1);
        t.insert(JOB_STYLE_LOADER_DEF, [(1 | (2 << 8), js)].into());
        let rules = JobEnableRules::default();
        let jn = |j: i32| format!("j{j}");
        let sn = |s: i32| format!("s{s}");
        assert_eq!(validate_job_style(&mut dc, &t, rules, &jn, &sn), 0);

        // Byte +16 == 0 fails; missing record fails.
        t.insert(
            JOB_STYLE_LOADER_DEF,
            [(1 | (2 << 8), RawRecord::zeroed(24))].into(),
        );
        assert_eq!(
            validate_job_style(&mut dc, &t, rules, &jn, &sn),
            0x10_0000_0000_0000
        );
        t.insert(JOB_STYLE_LOADER_DEF, Default::default());
        assert_eq!(
            validate_job_style(&mut dc, &t, rules, &jn, &sn),
            0x10_0000_0000_0000
        );
    }

    struct TestJumpSeams {
        zone_ok: bool,
        char_ok: bool,
    }

    impl JumpingCharacterSeams for TestJumpSeams {
        fn add_jumping_tutorial_zone(&mut self, _job: i8, _zone_id: u32) -> bool {
            self.zone_ok
        }
        fn add_jumping_character(&mut self, _job: i8, _record_key: u64) -> bool {
            self.char_ok
        }
    }

    #[test]
    fn validate_jumping_character_branches() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut zone = RawRecord::zeroed(16);
        zone.set_u32_at(8, 77);
        t.insert(ZONE_LOADER_DEF, [(10, zone)].into());

        let mut costume = RawRecord::zeroed(1950);
        costume.set_i16_at(2, 1);
        costume.set_i8_at(127, 2);
        costume.set_i8_at(133, 2);
        costume.set_i8_at(1937, 1);

        let mut weapon = RawRecord::zeroed(1950);
        weapon.set_i16_at(2, 0);
        weapon.set_i8_at(124, 50);
        weapon.set_i8_at(127, 2);
        weapon.set_i8_at(133, 1);
        weapon.set_i8_at(1937, 1);
        t.insert(ITEM_LOADER_DEF, [(20, costume), (30, weapon)].into());

        let mut jc = RawRecord::zeroed(88);
        jc.set_i8_at(8, 2);
        jc.set_i8_at(9, 50);
        jc.set_u64_at(32, 10);
        jc.set_u64_at(64, 20);
        jc.set_u64_at(72, 30);
        jc.set_u8_at(80, 1);
        t.insert(JUMPING_CHARACTER_LOADER_DEF, [(1, jc.clone())].into());

        let mut seams = TestJumpSeams {
            zone_ok: true,
            char_ok: true,
        };
        assert_eq!(validate_jumping_character(&mut dc, &t, &mut seams), 0);

        // Wrong job, low jumping_level, extra weapon flags, missing tutorial zone.
        jc.set_i8_at(8, 3);
        jc.set_i8_at(9, 10);
        jc.set_u64_at(40, 999);
        if let Some(w) = t.find_mut(ITEM_LOADER_DEF, 30) {
            w.set_u8_at(1676, 1);
        }
        t.insert(JUMPING_CHARACTER_LOADER_DEF, [(1, jc)].into());
        assert_eq!(validate_jumping_character(&mut dc, &t, &mut seams), 1);
    }
}
