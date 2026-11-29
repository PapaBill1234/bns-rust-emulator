//! `DataManager.cpp` of card gd-9 (lift file `datamanager_cpp_2.cpp`): hidden field loaders of the training
//! rooms, ranking data, tendency field, public raid and battle royal field.
//!
//! LIFT: the C++ reads the records at raw byte offsets. See [`crate::data_hidden_zone`]. The loaders write
//! some members of the `Data::DataManager` object. The port keeps them in [`HiddenFieldState`].

use std::collections::BTreeMap;

use crate::data_hidden_content::fail;
use crate::data_hidden_zone::{RawTables, ZONE_LOADER_DEF, dm_crash, low_int};
use crate::data_manager::{DebugChecker, PvEStageStartInfoId, RankingPvEStageStartInfo};
use crate::data_manager_load::wide_text;
use crate::data_postproc::ITEM_LOADER_DEF;
use crate::raw_record::RawRecord;

/// The size of the `bool` arrays that the effect type members have (one flag for each effect type).
const EFFECT_TYPE_COUNT: usize = 642;

/// Members of `Data::DataManager` that the loaders of this file write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenFieldState {
    /// PDB: `Data::DataManager::_duelBotChallengeDispelEffectType` (+0x7460).
    pub duel_bot_challenge_dispel_effect_type: Vec<bool>,
    /// PDB: `Data::DataManager::_skillTrainingRoomRemainEffectType` (+0x76E2).
    pub skill_training_room_remain_effect_type: Vec<bool>,
    /// PDB: `Data::DataManager::_skillTrainingRoomAttractionKey` (+0x7BE8).
    pub skill_training_room_attraction_key: u32,
    /// PDB: `Data::DataManager::_publicRaidAttractionKey` (+0x7BEC).
    pub public_raid_attraction_key: u32,
    /// PDB: `Data::DataManager::_battleRoyalFieldAttractionKey` (+0x7BF8).
    pub battle_royal_field_attraction_key: u32,
    /// PDB: `Data::DataManager::_battleRoyalFieldJobStyleRestrictionList` (+0x7360).
    pub battle_royal_field_job_style_restriction_list: Vec<i32>,
}

impl Default for HiddenFieldState {
    fn default() -> Self {
        Self {
            duel_bot_challenge_dispel_effect_type: vec![false; EFFECT_TYPE_COUNT],
            skill_training_room_remain_effect_type: vec![false; EFFECT_TYPE_COUNT],
            skill_training_room_attraction_key: 0,
            public_raid_attraction_key: 0,
            battle_royal_field_attraction_key: 0,
            battle_royal_field_job_style_restriction_list: Vec::new(),
        }
    }
}

/// Sets a flag of an effect type array. An index outside the array writes nothing.
// BUG: the original writes outside of the `bool[642]` array for an effect type above 641 or below 0. The port
// writes nothing (client-invisible).
fn set_effect_type(flags: &mut [bool], effect: i16) {
    if let Some(flag) = usize::try_from(effect)
        .ok()
        .and_then(|index| flags.get_mut(index))
    {
        *flag = true;
    }
}

/// LIFT: the first checks that the zone loaders share. It finds the zone of the record and gives its
/// attraction. A crash gives `None` (the loader stops).
fn lookup_zone(
    dc: &mut DebugChecker,
    tables: &RawTables,
    (name, id_label): (&str, &str),
    id: i32,
    zone_key: u64,
) -> Option<i16> {
    if zone_key == 0 {
        dm_crash(
            dc,
            format_args!("[{name} data], invalid geo zone id(0), {id_label}:{id}"),
        );
        return None;
    }
    let Some(zone) = tables.find(ZONE_LOADER_DEF, zone_key) else {
        let zone_id = low_int(zone_key);
        dm_crash(
            dc,
            format_args!("[{name} data], cannot find zone, {id_label}:{id}, zone:{zone_id}"),
        );
        return None;
    };
    Some(zone.i16_at(48))
}

/// LIFT: the zone check that most of the loaders share. The zone must have no attraction. The loader writes
/// the attraction `tag` and the attraction key `value` into the zone. A crash gives `false`.
fn claim_zone(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    labels: (&str, &str, &str),
    (id, zone_key): (i32, u64),
    (tag, value): (i16, u64),
) -> bool {
    let (name, id_label, dup_label) = labels;
    let Some(attraction) = lookup_zone(dc, tables, (name, id_label), id, zone_key) else {
        return false;
    };
    if attraction != 0 {
        let zone_id = low_int(zone_key);
        dm_crash(
            dc,
            format_args!(
                "[{name} data], duplicate zone attraction!, {dup_label}:{id}, zone:{zone_id}, attraction:{attraction}"
            ),
        );
        return false;
    }
    if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) {
        zone.set_i16_at(48, tag);
        zone.set_u64_at(56, value);
    }
    true
}

/// PDB: `Data::DataManager::loadHiddenFieldFromDuelBotChallenge` (GameDaemon 0x637340).
///
/// Table 61: the zone key at +16 gets attraction 61 and the record key. The loader counts the monsters (+536,
/// up to 20) into +696. A total time (kind 0, +888) or a floor time (kind 1, +84) of 100 times the seconds
/// must stay below `ranking_time_attack_max_time`. The dispel effect types (+698, 80 entries) set flags. A
/// crash stops the loader. Gives 0 or 0x10000.
///
/// `ranking_time_attack_max_time` is the value that the original reads from the rule config of the game
/// daemon (`GamedInstance + 0xAA8`, +0x638).
pub fn load_hidden_field_from_duel_bot_challenge(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut HiddenFieldState,
    ranking_time_attack_max_time: i32,
) -> u64 {
    let mut ok = true;
    for (key, mut rec) in tables.snapshot(61) {
        let id = rec.i32_at(8);
        let labels = ("duel-bot-challenge", "duel-bot-id", "duel-bot-challenge-id");
        if !claim_zone(dc, tables, labels, (id, rec.u64_at(16)), (61, rec.u64_at(8))) {
            ok = false;
            break;
        }
        for i in 0..20_usize {
            if rec.u64_at(536 + 8 * i) == 0 {
                break;
            }
            rec.set_i8_at(696, rec.i8_at(696).wrapping_add(1));
        }
        let kind = rec.i16_at(2);
        let (time, what) = match kind {
            0 => (
                Some(100 * i64::from(rec.i16_at(888))),
                "total_timeout_duration_second",
            ),
            1 => (
                Some(100 * i64::from(rec.i16_at(84))),
                "floor_timeout_duration_second",
            ),
            _ => (None, ""),
        };
        if let Some(time) = time
            && time >= i64::from(ranking_time_attack_max_time)
        {
            dm_crash(
                dc,
                format_args!(
                    "[duel-bot-challenge data], invalid {what}, RankingTimeAttackMaxTime:{ranking_time_attack_max_time}, maxTime:{time}"
                ),
            );
            tables.put(61, key, rec);
            ok = false;
            break;
        }
        for i in 0..80_usize {
            let effect = rec.i16_at(698 + 2 * i);
            if effect != 0 {
                set_effect_type(&mut state.duel_bot_challenge_dispel_effect_type, effect);
            }
        }
        tables.put(61, key, rec);
    }
    if ok { 0 } else { 0x10000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromDuelBotTrainingRoom` (GameDaemon 0x6377a0).
///
/// Table 68: the zone key at +16 gets attraction 68 and the record key. A crash stops the loader. Gives 0 or
/// 0x20000.
pub fn load_hidden_field_from_duel_bot_training_room(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let labels = (
        "duel-bot-training-room",
        "duel-bot-id",
        "duel-bot-training-room-id",
    );
    for (_, rec) in tables.snapshot(68) {
        if !claim_zone(
            dc,
            tables,
            labels,
            (rec.i32_at(8), rec.u64_at(16)),
            (68, rec.u64_at(8)),
        ) {
            return 0x20000;
        }
    }
    0
}

/// PDB: `Data::DataManager::loadHiddenFieldFromRankingGroupReward` (GameDaemon 0x637c30).
///
/// Table 179 with the reward data (table 178). Each record has up to 20 ranges (top +16, bottom +96, reward
/// key +176). The ranges must rise and the reward data must exist. A bad range stops the range list and
/// sets the count to 0. The loader writes the count into +336 and +337 and the last bottom into +340. Gives 0
/// or 0x20_0000_0000_0000.
pub fn load_hidden_field_from_ranking_group_reward(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let mut ok = true;
    for (key, mut rec) in tables.snapshot(179) {
        let group = rec.i16_at(8);
        let mut count: i8 = 0;
        let mut before = 0_i32;
        for i in 0..20_usize {
            let top = rec.i32_at(16 + 4 * i);
            if top == 0 {
                break;
            }
            let bottom = rec.i32_at(96 + 4 * i);
            if bottom == 0 {
                break;
            }
            if top <= 0 || before >= top || top > bottom {
                fail(
                    dc,
                    format_args!(
                        "[ranking-reward-group], invalid reward group, reward group id:{group}, index:{i}, beforBottom:{before}, top:{top}, bottom:{bottom}"
                    ),
                );
                ok = false;
                count = 0;
                break;
            }
            let reward = rec.u64_at(176 + 8 * i);
            if reward == 0 {
                fail(
                    dc,
                    format_args!(
                        "[ranking-reward-group], undefined reward data, reward group id:{group}, index:{i}, top:{top}, bottom:{bottom}"
                    ),
                );
                ok = false;
                count = 0;
                break;
            }
            if tables.find(178, reward).is_none() {
                fail(
                    dc,
                    format_args!(
                        "load hidden field from ranking reward group, cannot find reward data, reward group id:{group}, index:{i}, rewardDataId:0x{reward:X}"
                    ),
                );
                ok = false;
                count = 0;
                break;
            }
            count = count.wrapping_add(1);
            before = bottom;
        }
        rec.set_i8_at(336, count);
        rec.set_i8_at(337, count);
        let last = usize::try_from(count).map_or(0, |c| 92 + 4 * c);
        rec.set_i32_at(340, rec.i32_at(last));
        tables.put(179, key, rec);
    }
    if ok { 0 } else { 0x20_0000_0000_0000 }
}

/// The names that one reward item list of a ranking reward uses in the log texts.
struct RewardList {
    /// The offset of the item keys.
    key_off: usize,
    /// The offset of the amounts.
    amount_off: usize,
    /// The offset of the byte that gets the count.
    out_off: usize,
    /// The text of the zero amount message (the original has a typo for the week list).
    zero_name: &'static str,
    /// The word in the other messages.
    word: &'static str,
    /// The text between `amount` and `, reward` of the invalid amount message.
    invalid_gap: &'static str,
}

/// LIFT: the `DM_RANK_ITEMS` macro of `loadHiddenFieldFromRankingReward`. `ok` is the state of the whole
/// loader. The count only rises while `ok` is true (as in the original).
fn check_reward_items(
    dc: &mut DebugChecker,
    tables: &RawTables,
    rec: &mut RawRecord,
    list: &RewardList,
    ok: &mut bool,
) {
    let id = rec.i32_at(8);
    let (zero_name, word, gap) = (list.zero_name, list.word, list.invalid_gap);
    let mut count: i8 = 0;
    for i in 0..4_usize {
        let key = rec.u64_at(list.key_off + 8 * i);
        let amount = rec.i32_at(list.amount_off + 4 * i);
        if key == 0 && amount == 0 {
            break;
        }
        if let Some(item) = tables.find(ITEM_LOADER_DEF, key) {
            if amount <= 0 {
                fail(
                    dc,
                    format_args!(
                        "[ranking-reward], reward item amount is zero, reward {zero_name} item id:{id}, index:{i}, rewardAmount:{amount}"
                    ),
                );
                *ok = false;
            } else if item.i16_at(2) != 2 {
                if amount == 1 {
                    if *ok {
                        count = count.wrapping_add(1);
                    }
                } else {
                    fail(
                        dc,
                        format_args!(
                            "[ranking-reward], invalid reward item amount{gap}, reward {word} item id:{id}, index:{i}, rewardAmount:{amount}"
                        ),
                    );
                    *ok = false;
                }
            } else {
                let stack = i32::from(item.i16_at(2002));
                if stack >= amount {
                    if *ok {
                        count = count.wrapping_add(1);
                    }
                } else {
                    fail(
                        dc,
                        format_args!(
                            "[ranking-reward], overflow stack count, reward {word} item id:{id}, index:{i}, stackCount:{stack}, rewardAmount:{amount}"
                        ),
                    );
                    *ok = false;
                }
            }
        } else {
            fail(
                dc,
                format_args!(
                    "[ranking-reward], cannot find reward item, reward {word} item id:{id}, index:{i}"
                ),
            );
            *ok = false;
        }
    }
    rec.set_i8_at(list.out_off, count);
}

/// PDB: `Data::DataManager::loadHiddenFieldFromRankingReward` (GameDaemon 0x637eb0).
///
/// Table 178 with the items (table 114). The week list (items +32, amounts +64) and the season list (items
/// +88, amounts +120) must have valid items and amounts. The exp (+24, +80) and money (+28, +84) must not be
/// negative. The guild bank items (+160, amounts +168) are counted into +188 when all is well. Gives 0 or
/// 0x40_0000_0000_0000.
// LIFT: the week texts keep the typo `weeik` and the blank before the comma of the original.
pub fn load_hidden_field_from_ranking_reward(dc: &mut DebugChecker, tables: &mut RawTables) -> u64 {
    let week = RewardList {
        key_off: 32,
        amount_off: 64,
        out_off: 136,
        zero_name: "weeik",
        word: "week",
        invalid_gap: " ",
    };
    let season = RewardList {
        key_off: 88,
        amount_off: 120,
        out_off: 137,
        zero_name: "season",
        word: "season",
        invalid_gap: "",
    };
    let mut ok = true;
    for (key, mut rec) in tables.snapshot(178) {
        check_reward_items(dc, tables, &mut rec, &week, &mut ok);
        check_reward_items(dc, tables, &mut rec, &season, &mut ok);
        let (week_exp, season_exp) = (rec.i32_at(24), rec.i32_at(80));
        if week_exp < 0 || season_exp < 0 || week_exp.wrapping_add(season_exp) < 0 {
            fail(
                dc,
                format_args!(
                    "[ranking-reward], invalid reward exp, week_reward_exp:{week_exp}, season_reward_exp:{season_exp}"
                ),
            );
            ok = false;
        }
        let (week_money, season_money) = (rec.i32_at(28), rec.i32_at(84));
        if week_money < 0 || season_money < 0 || week_money.wrapping_add(season_money) < 0 {
            fail(
                dc,
                format_args!(
                    "[ranking-reward], invalid reward money, week_reward_money:{week_money}, season_reward_money:{season_money}"
                ),
            );
            ok = false;
        }
        let mut bank_count: i8 = 0;
        for i in 0..5_usize {
            let bank_item = rec.i8_at(160 + i);
            let bank_amount = rec.i32_at(168 + 4 * i);
            if bank_item == 0 && bank_amount == 0 {
                break;
            }
            if bank_item > 0 && bank_amount > 0 {
                bank_count = bank_count.wrapping_add(1);
            }
            if bank_item > 0 && bank_amount == 0 {
                let id = rec.i32_at(8);
                let nth = i + 1;
                fail(
                    dc,
                    format_args!(
                        "[ranking-reward], invalid season reward guild bank item, rewardDataId:{id}, {nth} th, bankItem:{bank_item}, bankItemAmount:0"
                    ),
                );
                ok = false;
            }
        }
        if ok {
            rec.set_i8_at(188, bank_count);
        }
        tables.put(178, key, rec);
    }
    if ok { 0 } else { 0x40_0000_0000_0000 }
}

/// The answer of the geo world seam of the ranking pve stage loader. PDB: `GeoWorld::GetGeoZone`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeoZoneLookup {
    /// The zone id is 0 or not in the index.
    InvalidId,
    /// The index points to no geo zone.
    NotFound,
    /// The geo zone has no zone id.
    NoZoneId,
    /// The geo zone with the attraction and the attraction key of its zone record.
    Found {
        /// The attraction of the geo zone.
        attraction: i16,
        /// The attraction key of the geo zone.
        attraction_key: u64,
    },
}

/// PDB: `Data::DataManager::loadHiddenFieldFromRankingPvEStage` (GameDaemon 0x638380).
///
/// Table 177 with the npcs (table 154) and the zones (table 247). Each npc key (+24, until 0) finds an npc.
/// The npc gets the record key (+8) at its offset +2240. Each zone key (+104, until 0) finds a zone. When the
/// geo world finds the geo zone, the loader adds a start info (attraction, attraction key, season contents
/// type) to `start_info_map`. Gives 0, or 0x80_0000_0000_0000 and a crash.
///
/// `geo_zone(zone_id)` is `GeoWorld::GetGeoZone`.
// BUG: the original writes through a null pointer when an npc key finds no npc. The port skips the write
// (client-invisible).
// ❓ The lift has no `GeoWorld` Rust item. The port has a seam for it.
pub fn load_hidden_field_from_ranking_pv_e_stage(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    start_info_map: &mut BTreeMap<PvEStageStartInfoId, RankingPvEStageStartInfo>,
    geo_zone: &impl Fn(u32) -> GeoZoneLookup,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(177) {
        for i in 0.. {
            let npc_key = rec.u64_at(24 + 8 * i);
            if npc_key == 0 {
                break;
            }
            if let Some(npc) = tables.find_mut(154, npc_key) {
                npc.set_u64_at(2240, rec.u64_at(8));
            } else {
                let alias = wide_text(rec.alias());
                fail(
                    dc,
                    format_args!(
                        "[ranking-pve-stage-data], cannot find npc in ranking pve stage data, stageAlias:{alias}"
                    ),
                );
                ok = false;
            }
        }
        for i in 0.. {
            let zone_key = rec.i32_at(104 + 4 * i);
            if zone_key == 0 {
                break;
            }
            let Some(zone) = tables.find(ZONE_LOADER_DEF, u64::from(zone_key.cast_unsigned())) else {
                continue;
            };
            let zone_id = zone.u32_at(8);
            let (attraction, attraction_key) = match geo_zone(zone_id) {
                GeoZoneLookup::InvalidId => {
                    tracing::error!("[geo-world], GetGeoZone failed, invalid id {zone_id}");
                    continue;
                }
                GeoZoneLookup::NotFound => {
                    tracing::error!("[geo-world], GetGeoZone failed, cannot find geo zone, id {zone_id}");
                    continue;
                }
                GeoZoneLookup::NoZoneId => {
                    tracing::error!("[geo-world], GetGeoZone failed, cannot find geo zone id, id {zone_id}");
                    continue;
                }
                GeoZoneLookup::Found {
                    attraction,
                    attraction_key,
                } => (attraction, attraction_key),
            };
            let id = PvEStageStartInfoId {
                attraction,
                attraction_key,
            };
            if let std::collections::btree_map::Entry::Vacant(slot) = start_info_map.entry(id) {
                slot.insert(RankingPvEStageStartInfo {
                    id,
                    season_contents_type: rec.i8_at(8),
                });
                let season = rec.i32_at(8);
                tracing::debug!(
                    "[ranking-pve-stage-data], inserted pve stage start info, rankingNpcGeoZoneId:{zone_key}, seasonContentsType:{season}, attraction:{attraction}, attractionKey:0x{attraction_key:X}"
                );
            }
        }
    }
    if ok {
        0
    } else {
        dm_crash(
            dc,
            format_args!("[ranking-pve-stage-data], failed to load hidden field and validate,"),
        );
        0x80_0000_0000_0000
    }
}

/// LIFT: the `TF_PAIR` macro of the tendency field loader. Two keys of one slot must not be 0. `n` is the
/// tendency number and `what` the name of the pair.
fn tendency_pair(
    dc: &mut DebugChecker,
    ok: &mut bool,
    rec: &RawRecord,
    (n, slot): (usize, usize),
    (a, b): (usize, usize),
    what: &str,
) {
    if rec.u64_at(a + 8 * slot) == 0 || rec.u64_at(b + 8 * slot) == 0 {
        let count = rec.i8_at(175 + n);
        let index = slot + 1;
        let alias = wide_text(rec.alias());
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], tendency-{n}-max-play-value({count}) but empty value {what}-{index}, tendency-field-alias:{alias}"
            ),
        );
        *ok = false;
    }
}

/// LIFT: the `TF_SUM` macro. The 2 bytes at `off` must sum to 5 at most.
fn tendency_sum(dc: &mut DebugChecker, ok: &mut bool, rec: &RawRecord, off: usize, what: &str) {
    let sum = i32::from(rec.i8_at(off)) + i32::from(rec.i8_at(off + 1));
    if sum > 5 {
        let alias = wide_text(rec.alias());
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], {what}'s sum({sum}) out of max(5), tendency-field-alias={alias}"
            ),
        );
        *ok = false;
    }
}

/// The seams of the tendency field loader.
pub struct TendencyFieldSeams<'a> {
    /// `Data::DataManager::checkDuplicatedWeeklyTimeTable(alias, times, 0)`: gives true when the table is valid.
    pub check_duplicated_weekly_time_table: &'a dyn Fn(&[u16], &[u64]) -> bool,
    /// `TendencyManager::CreateTendencyField`. The loader calls it after a good load, when the rule config
    /// enables the tendency field and the tendency quest.
    pub create_tendency_field: &'a mut dyn FnMut(),
    /// `RuleConfig::_tendencyFieldEnable && RuleConfig::_tendencyQuestEnable`.
    pub tendency_enabled: bool,
}

/// The warfare checks of a buyudo tendency field (type 1). They need the npc table to mark the bosses.
fn tendency_buyudo(dc: &mut DebugChecker, tables: &mut RawTables, rec: &RawRecord, ok: &mut bool) {
    let alias = wide_text(rec.alias());
    for i in 0..7_usize {
        if rec.u64_at(32 + 8 * i) != 0 {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], buyudo type invalid sub-zone, tendency-field-alias={alias}"
                ),
            );
            *ok = false;
        }
    }
    // The pair of bosses of the tendency 1 and 2 (faction 1 and 2). The tendency 3 has 1 boss.
    for (n, count_off, boss_a, boss_b, quest_a, quest_b, sub_a, sub_b) in [
        (
            1_usize, 176_usize, 536_usize, 576_usize, 736_usize, 776_usize, 976_usize, 1016_usize,
        ),
        (2, 177, 616, 656, 816, 856, 1056, 1096),
    ] {
        for slot in 0..usize::try_from(rec.i8_at(count_off)).unwrap_or(0) {
            let (key_a, key_b) = (rec.u64_at(boss_a + 8 * slot), rec.u64_at(boss_b + 8 * slot));
            let count = rec.i8_at(count_off);
            let index = slot + 1;
            let boss_text = format!(
                "[tendency-field data], tendency-{n}-max-play-value({count}) but empty value tendency-{n}-faction1/2-warfare-boss-{index}, tendency-field-alias:{alias}"
            );
            if key_a == 0
                || key_b == 0
                || tables.find(154, key_a).is_none()
                || tables.find(154, key_b).is_none()
            {
                dm_crash(dc, format_args!("{boss_text}"));
                *ok = false;
            } else {
                for key in [key_a, key_b] {
                    if let Some(npc) = tables.find_mut(154, key) {
                        npc.set_i8_at(1994, 1);
                    }
                }
            }
            let quest = format!("tendency-{n}-faction1/2-warfare-quest");
            tendency_pair(dc, ok, rec, (n, slot), (quest_a, quest_b), &quest);
            let sub = format!("tendency-{n}-faction1/2-sub-quest");
            tendency_pair(dc, ok, rec, (n, slot), (sub_a, sub_b), &sub);
        }
    }
    for slot in 0..usize::try_from(rec.i8_at(178)).unwrap_or(0) {
        let count = rec.i8_at(178);
        let index = slot + 1;
        let boss_text = format!(
            "[tendency-field data], tendency-3-max-play-value({count}) but empty value tendency-3-warfare-boss-{index}, tendency-field-alias:{alias}"
        );
        let boss_key = rec.u64_at(696 + 8 * slot);
        if boss_key != 0 {
            if let Some(boss) = tables.find_mut(154, boss_key) {
                boss.set_i8_at(1994, 1);
            } else {
                dm_crash(dc, format_args!("{boss_text}"));
                *ok = false;
            }
        } else {
            dm_crash(dc, format_args!("{boss_text}"));
            *ok = false;
        }
        tendency_pair(
            dc,
            ok,
            rec,
            (3, slot),
            (896, 936),
            "tendency-3-faction1/2-warfare-quest",
        );
        tendency_pair(
            dc,
            ok,
            rec,
            (3, slot),
            (1136, 1176),
            "tendency-3-faction1/2-sub-quest",
        );
    }
    for (off, what) in [
        (1280, "warfare_draw_simple_quest_pack_play_section"),
        (
            1282,
            "warfare_victory_faction_light_user_simple_quest_pack_play_section",
        ),
        (
            1284,
            "warfare_victory_faction_hard_user_simple_quest_pack_play_section",
        ),
        (
            1286,
            "warfare_defeat_faction_light_user_simple_quest_pack_play_section",
        ),
        (
            1288,
            "warfare_defeat_faction_hard_user_simple_quest_pack_play_section",
        ),
    ] {
        tendency_sum(dc, ok, rec, off, what);
    }
}

/// The checks of one tendency field record after its main zone. Gives true when the loader must stop.
fn tendency_record_checks(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    rec: &mut RawRecord,
    ok: &mut bool,
    seams: &TendencyFieldSeams<'_>,
) -> bool {
    let alias = wide_text(rec.alias());
    let tf_id = rec.i32_at(8);
    let tag = 232_i16;
    for i in 0..7_usize {
        let sub_key = rec.u64_at(32 + 8 * i);
        if sub_key == 0 {
            continue;
        }
        let zone_id = low_int(sub_key);
        // BUG: the original reads through a null pointer when a sub-zone key finds no zone. The port goes on
        // with the next sub-zone (client-invisible).
        let Some(sub) = tables.find_mut(ZONE_LOADER_DEF, sub_key) else {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], cannot find sub-zone, tendency-field-id:{tf_id}, zone:{zone_id}"
                ),
            );
            *ok = false;
            continue;
        };
        if sub.i8_at(40) != 2 {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], sub-zone is not single, tendency-field-id:{tf_id}, zone:{zone_id}"
                ),
            );
            *ok = false;
        }
        let attraction = sub.i16_at(48);
        if attraction != 0 {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], duplicate sub-zone attraction!, tendency-field-id:{tf_id}, zone:{zone_id}, attraction:{attraction}"
                ),
            );
            *ok = false;
        } else {
            sub.set_i16_at(48, tag);
            sub.set_u64_at(56, rec.u64_at(8));
        }
    }
    let (interval, repetition) = (rec.i32_at(124), rec.i16_at(128));
    if interval <= 0 || repetition <= 0 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], check_score_interval_minute({interval}) or check_score_number_of_repetition({repetition}) zero, tendency-field-id={tf_id}"
            ),
        );
        *ok = false;
        return true;
    }
    rec.set_i32_at(
        140,
        60000_i32
            .wrapping_mul(interval)
            .wrapping_mul(i32::from(repetition)),
    );
    for (n, count_off, a, b) in [
        (1_usize, 176_usize, 184_usize, 304_usize),
        (2, 177, 224, 344),
        (3, 178, 264, 384),
    ] {
        let what = format!("tendency-{n}-npc-reset-stage-start/finish");
        for slot in 0..usize::try_from(rec.i8_at(count_off)).unwrap_or(0) {
            tendency_pair(dc, ok, rec, (n, slot), (a, b), &what);
        }
    }
    let (req1, req2) = (rec.i32_at(132), rec.i32_at(136));
    if req1 <= 0 || req2 <= 0 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], check_score_required_tendency_score_1({req1}) or check_score_required_tendency_score_2({req2}) are zero, tendency-field-alias={alias}"
            ),
        );
        *ok = false;
    }
    if req1 < req2 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], must check_score_required_tendency_score_1({req1}) >= check_score_required_tendency_score_2({req2}), tendency-field-alias={alias}"
            ),
        );
        *ok = false;
    }
    if rec.i32_at(148) <= 0 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], tendency in progress duration minute is zero, tendency-field-alias={alias}"
            ),
        );
        *ok = false;
        return true;
    }
    if rec.i64_at(448) <= 0 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], quest_pack_simple_quest_refresh_money is zero, tendency-field-alias={alias}"
            ),
        );
        *ok = false;
        return true;
    }
    let mut explicit_sum = 0_i32;
    for i in 0..6_usize {
        explicit_sum += i32::from(rec.i8_at(456 + i));
        if rec.i8_at(468 + i) > 100 {
            let nth = i + 1;
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], quest_pack_simple_quest_explicit_refresh_bonus_multiple-{nth} is more than 100, tendency-field-alias={alias}"
                ),
            );
            *ok = false;
        }
    }
    if explicit_sum != 100 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], quest_pack_simple_quest_explicit_refresh_bonus_prob's sum is not 100, tendency-field-alias={alias}"
            ),
        );
        *ok = false;
        return true;
    }
    let mut implicit_sum = 0_i32;
    for i in 0..6_usize {
        implicit_sum += i32::from(rec.i8_at(462 + i));
        if rec.i8_at(474 + i) > 100 {
            let nth = i + 1;
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], quest_pack_simple_quest_implicit_refresh_bonus_multiple-{nth} is more than 100, tendency-field-alias={alias}"
                ),
            );
            *ok = false;
        }
    }
    if implicit_sum < 100 {
        dm_crash(
            dc,
            format_args!(
                "[tendency-field data], quest_pack_simple_quest_implicit_refresh_bonus_prob's sum is not 100, tendency-field-alias={alias}"
            ),
        );
        *ok = false;
        return true;
    }
    let times: Vec<u64> = (0..7_usize).map(|i| rec.u64_at(480 + 8 * i)).collect();
    // LIFT: the original passes no 4th argument; the lift passes 0.
    if !(seams.check_duplicated_weekly_time_table)(rec.alias(), &times) {
        dm_crash(
            dc,
            format_args!("[tendency-field data], invalid weekly time table, tendency-field-alias={alias}"),
        );
        *ok = false;
        return true;
    }
    if rec.i16_at(2) == 1 {
        tendency_buyudo(dc, tables, rec, ok);
    }
    false
}

/// PDB: `Data::DataManager::loadHiddenFieldFromTendencyField` (GameDaemon 0x6386e0).
///
/// Table 232 with the zones (table 247) and the npcs (table 154). The main zone (+24) must be a persistent
/// zone (type 1) without attraction and gets attraction 232. The 7 sub-zones (+32) must be single zones
/// (type 2) and get attraction 232. The loader then checks the score timing, the npc resets, the quest
/// refresh values and the weekly time table. A buyudo record (type 1) gets the warfare checks and marks its
/// boss npcs (+1994). A good load calls `create_tendency_field`. Gives 0 or 0x40000.
// ❓ The lift stubs `checkDuplicatedWeeklyTimeTable` and `CreateTendencyField` for this loader. The port has
// seams for both.
pub fn load_hidden_field_from_tendency_field(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    seams: &mut TendencyFieldSeams<'_>,
) -> u64 {
    let mut ok = true;
    for (key, mut rec) in tables.snapshot(232) {
        let tf_id = rec.i32_at(8);
        let main_key = rec.u64_at(24);
        let zone_id = low_int(main_key);
        let main_attraction = if main_key == 0 {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], main-zone invalid geo zone id(0), tendency-field-id:{tf_id}"
                ),
            );
            None
        } else if let Some(zone) = tables.find(ZONE_LOADER_DEF, main_key) {
            if zone.i8_at(40) != 1 {
                dm_crash(
                    dc,
                    format_args!(
                        "[tendency-field data], main-zone is not persistent, tendency-field-id:{tf_id}, zone:{zone_id}"
                    ),
                );
                None
            } else if zone.i16_at(48) != 0 {
                let attraction = zone.i16_at(48);
                dm_crash(
                    dc,
                    format_args!(
                        "[tendency-field data], duplicate main-zone attraction!, tendency-field-id:{tf_id}, zone:{zone_id}, attraction:{attraction}"
                    ),
                );
                None
            } else {
                Some(())
            }
        } else {
            dm_crash(
                dc,
                format_args!(
                    "[tendency-field data], cannot find main-zone, tendency-field-id:{tf_id}, zone:{zone_id}"
                ),
            );
            None
        };
        if main_attraction.is_none() {
            ok = false;
            break;
        }
        if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, main_key) {
            zone.set_i16_at(48, 232);
            zone.set_u64_at(56, rec.u64_at(8));
        }
        let stop = tendency_record_checks(dc, tables, &mut rec, &mut ok, seams);
        tables.put(232, key, rec);
        if stop {
            break;
        }
    }
    if ok && seams.tendency_enabled {
        (seams.create_tendency_field)();
    }
    if ok { 0 } else { 0x40000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromSkillTrainingRoom` (GameDaemon 0x63a1a0).
///
/// Table 208: the zone key at +24 gets attraction 208 and the record id (u32 at +8). The loader keeps the last
/// id in `_skillTrainingRoomAttractionKey`. The remain effect types (+88, 50 entries) set flags. A crash stops
/// the loader. Gives 0 or 0x80000.
pub fn load_hidden_field_from_skill_training_room(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut HiddenFieldState,
) -> u64 {
    let labels = (
        "skill-training-room",
        "skill-training-room-id",
        "skill-training-room-id",
    );
    for (_, rec) in tables.snapshot(208) {
        let id = rec.u32_at(8);
        if !claim_zone(
            dc,
            tables,
            labels,
            (rec.i32_at(8), rec.u64_at(24)),
            (208, u64::from(id)),
        ) {
            return 0x80000;
        }
        state.skill_training_room_attraction_key = id;
        for i in 0..50_usize {
            let effect = rec.i16_at(88 + 2 * i);
            if effect != 0 {
                set_effect_type(&mut state.skill_training_room_remain_effect_type, effect);
            }
        }
    }
    0
}

/// PDB: `Data::DataManager::loadHiddenFieldFromSkillTrainingRoomGroup` (GameDaemon 0x63a470).
///
/// Table 209 with the subjects (table 210). Each of the 8 subject keys (+24) must find a subject without a
/// group (+16). The subject gets the group id (i32 at +8). A bad subject stops the subject list of the
/// record and the loader goes on with the next record. Gives 0 or 0x100000.
pub fn load_hidden_field_from_skill_training_room_group(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(209) {
        for i in 0..8_usize {
            let subject_key = rec.u64_at(24 + 8 * i);
            if subject_key == 0 {
                continue;
            }
            let group_id = rec.i32_at(8);
            let subject_id = low_int(subject_key);
            let Some(subject) = tables.find_mut(210, subject_key) else {
                dm_crash(
                    dc,
                    format_args!(
                        "[skill-training-room-group data], invalid subject data id, group data id:{group_id}, subject data id:{subject_id}"
                    ),
                );
                ok = false;
                break;
            };
            if subject.u64_at(16) != 0 {
                dm_crash(
                    dc,
                    format_args!(
                        "[skill-training-room-group data], subject data does not allow duplicates, subject data id:{subject_id}"
                    ),
                );
                ok = false;
                break;
            }
            subject.set_i64_at(16, i64::from(group_id));
        }
    }
    if ok { 0 } else { 0x100000 }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromDefaultRatingScoreGroup` (GameDaemon 0x63a690).
///
/// Table 55 (key: season contents type in byte 0, group id in bytes 2 and 3). The maximum rating score (+20)
/// is the minimum rating score (+16) of the next group, minus 1. The last group gets 0x7FFFFFFF. Gives 0.
pub fn load_hidden_field_from_default_rating_score_group(tables: &mut RawTables) -> u64 {
    for (key, mut rec) in tables.snapshot(55) {
        let season_contents_type = rec.i8_at(8);
        let group_id = rec.i16_at(10);
        let next_group = group_id.wrapping_add(1).cast_unsigned();
        let next_key = u64::from(season_contents_type.cast_unsigned()) | (u64::from(next_group) << 16);
        let max_rating_score = tables
            .find(55, next_key)
            .map_or(0x7FFF_FFFF, |next| next.i32_at(16).wrapping_sub(1));
        rec.set_i32_at(20, max_rating_score);
        tracing::debug!(
            "[default-rating-score-group-data] loaded default rating score group data record, season-contents-type:{season_contents_type}, group-id:{group_id}, min-rating-score:{}, max-rating-score:{max_rating_score}, default-rating-score:{}, is-placement-test:{}",
            rec.i32_at(16),
            rec.i32_at(24),
            rec.i8_at(28)
        );
        tables.put(55, key, rec);
    }
    0
}

/// PDB: `Data::DataManager::loadHiddenFieldFromPublicRaid` (GameDaemon 0x63a800).
///
/// Table 165: the zone key at +24 must find a zone. A record of kind 0 (+2) gives its zone attraction 165 and
/// the record id (u32 at +8), and the loader keeps the id in `_publicRaidAttractionKey`. A zone with another
/// attraction is a crash, but the loader goes on. A zone without a zone, or a zero key, stops the loader.
/// Gives 0 or 0x200000.
pub fn load_hidden_field_from_public_raid(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut HiddenFieldState,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(165) {
        let id = rec.i32_at(8);
        let zone_key = rec.u64_at(24);
        let Some(attraction) = lookup_zone(dc, tables, ("public-raid", "public-raid-id"), id, zone_key)
        else {
            ok = false;
            break;
        };
        if rec.i16_at(2) != 0 {
            continue;
        }
        if attraction != 0 {
            if attraction != 165 {
                let zone_id = low_int(zone_key);
                dm_crash(
                    dc,
                    format_args!(
                        "[public-raid data], zone already has attraction, public-raid-id:{id}, zone:{zone_id}, attraction:{attraction}"
                    ),
                );
                ok = false;
            }
        } else if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) {
            zone.set_i16_at(48, 165);
            zone.set_u64_at(56, u64::from(rec.u32_at(8)));
            state.public_raid_attraction_key = rec.u32_at(8);
        }
    }
    if ok { 0 } else { 0x20_0000 }
}

/// LIFT: the C `_wtoi`. It skips blanks, reads a sign and the digits, and gives 0 for a text without digits.
fn wtoi(text: &str) -> i32 {
    let text = text.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let value = digits
        .chars()
        .map_while(|c| c.to_digit(10))
        .fold(0_i32, |acc, d| {
            acc.wrapping_mul(10).wrapping_add(i32::try_from(d).unwrap_or(0))
        });
    if negative { value.wrapping_neg() } else { value }
}

/// PDB: `Data::DataManager::loadHiddenFieldFromBattleRoyalField` (GameDaemon 0x63aac0).
///
/// Table 14: the zone key at +24 gets attraction 14 and the record id (u32 at +8; the loader keeps it in
/// `_battleRoyalFieldAttractionKey`). A zone with another attraction is a crash that stops the loader. Then
/// the loader splits `jobstyle_restriction` (the rule config text `ContentsRuleConfig::Config + 0x33A`) at
/// `;` and adds each number to `_battleRoyalFieldJobStyleRestrictionList`. A token that is not a number
/// (0) logs an error and stops. Gives 0 or 1.
pub fn load_hidden_field_from_battle_royal_field(
    dc: &mut DebugChecker,
    tables: &mut RawTables,
    state: &mut HiddenFieldState,
    jobstyle_restriction: &str,
) -> u64 {
    let mut ok = true;
    for (_, rec) in tables.snapshot(14) {
        let id = rec.i32_at(8);
        let zone_key = rec.u64_at(24);
        let Some(attraction) = lookup_zone(
            dc,
            tables,
            ("battle-royal-field", "battle-royal-field-id"),
            id,
            zone_key,
        ) else {
            ok = false;
            break;
        };
        if attraction != 0 {
            if attraction != 14 {
                let zone_id = low_int(zone_key);
                dm_crash(
                    dc,
                    format_args!(
                        "[battle-royal-field data], zone already has attraction, battle-royal-field-id:{id}, zone:{zone_id}, attraction:{attraction}"
                    ),
                );
                ok = false;
                break;
            }
        } else if let Some(zone) = tables.find_mut(ZONE_LOADER_DEF, zone_key) {
            zone.set_i16_at(48, 14);
            zone.set_u64_at(56, u64::from(rec.u32_at(8)));
            state.battle_royal_field_attraction_key = rec.u32_at(8);
        }
    }
    for token in jobstyle_restriction.split(';').filter(|token| !token.is_empty()) {
        let job_style = wtoi(token);
        if job_style == 0 {
            ok = false;
            tracing::error!(
                "add battle-royal-field jobstyle restriction fail; not numeric token exists, token:{token}, jobstyle:0"
            );
            break;
        }
        state
            .battle_royal_field_job_style_restriction_list
            .push(job_style);
    }
    u64::from(!ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(size: usize) -> RawRecord {
        RawRecord::zeroed(size)
    }

    fn with(tables: &mut RawTables, index: usize, rows: Vec<(u64, RawRecord)>) {
        tables.insert(index, rows.into_iter().collect());
    }

    fn zones(keys: &[u64]) -> RawTables {
        let mut t = RawTables::default();
        with(
            &mut t,
            ZONE_LOADER_DEF,
            keys.iter().map(|&k| (k, rec(1300))).collect(),
        );
        t
    }

    fn attraction(t: &RawTables, key: u64) -> (i16, u64) {
        let z = t.find(ZONE_LOADER_DEF, key).expect("zone");
        (z.i16_at(48), z.u64_at(56))
    }

    fn duel_bot(zone: u64) -> RawRecord {
        let mut r = rec(900);
        r.set_i32_at(8, 5);
        r.set_u64_at(16, zone);
        r.set_u64_at(536, 1);
        r.set_u64_at(544, 2);
        r.set_i16_at(698, 7);
        r.set_i16_at(700, 700);
        r
    }

    #[test]
    fn duel_bot_challenge_tags_zone_counts_monsters_and_flags_effects() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9]);
        with(&mut t, 61, vec![(5, duel_bot(9))]);
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_duel_bot_challenge(&mut dc, &mut t, &mut state, 100000),
            0
        );
        assert_eq!(attraction(&t, 9), (61, 5));
        assert_eq!(t.find(61, 5).map(|r| r.i8_at(696)), Some(2));
        assert!(
            state
                .duel_bot_challenge_dispel_effect_type
                .get(7)
                .copied()
                .unwrap_or(false)
        );
        assert!(
            !state
                .duel_bot_challenge_dispel_effect_type
                .iter()
                .skip(8)
                .any(|f| *f)
        );
    }

    #[test]
    fn duel_bot_challenge_crashes_for_zone_and_time_errors() {
        for (zone, kind, field, value, bit_ok) in [
            (0_u64, 0_i16, 888, 0_i16, false),
            (77, 0, 888, 0, false),
            (9, 0, 888, 100, false),
            (9, 1, 84, 100, false),
            (9, 0, 888, 99, true),
        ] {
            let mut dc = DebugChecker::default();
            let mut t = zones(&[9]);
            let mut r = duel_bot(zone);
            r.set_i16_at(2, kind);
            r.set_i16_at(field, value);
            with(&mut t, 61, vec![(5, r)]);
            let mut state = HiddenFieldState::default();
            let result = load_hidden_field_from_duel_bot_challenge(&mut dc, &mut t, &mut state, 10000);
            assert_eq!(result == 0, bit_ok, "zone {zone} kind {kind} value {value}");
            assert_eq!(dc.data_validation_crash_count, i32::from(!bit_ok));
        }
    }

    #[test]
    fn duel_bot_challenge_duplicate_attraction_is_a_crash() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9]);
        t.find_mut(ZONE_LOADER_DEF, 9).expect("zone").set_i16_at(48, 3);
        with(&mut t, 61, vec![(5, duel_bot(9))]);
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_duel_bot_challenge(&mut dc, &mut t, &mut state, 1),
            0x10000
        );
        assert_eq!(attraction(&t, 9), (3, 0));
    }

    #[test]
    fn duel_bot_training_room_tags_zone() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9]);
        let mut r = rec(40);
        r.set_u64_at(8, 4);
        r.set_u64_at(16, 9);
        with(&mut t, 68, vec![(4, r.clone())]);
        assert_eq!(load_hidden_field_from_duel_bot_training_room(&mut dc, &mut t), 0);
        assert_eq!(attraction(&t, 9), (68, 4));
        // The zone is taken now: a second run is a duplicate.
        assert_eq!(
            load_hidden_field_from_duel_bot_training_room(&mut dc, &mut t),
            0x20000
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    fn group_reward(top: i32, bottom: i32, reward: u64) -> RawRecord {
        let mut r = rec(400);
        r.set_i16_at(8, 3);
        r.set_i32_at(16, top);
        r.set_i32_at(96, bottom);
        r.set_u64_at(176, reward);
        r
    }

    #[test]
    fn ranking_group_reward_counts_good_ranges() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut g = group_reward(1, 10, 50);
        g.set_i32_at(20, 11);
        g.set_i32_at(100, 20);
        g.set_u64_at(184, 50);
        with(&mut t, 179, vec![(1, g)]);
        with(&mut t, 178, vec![(50, rec(200))]);
        assert_eq!(load_hidden_field_from_ranking_group_reward(&mut dc, &mut t), 0);
        let g = t.find(179, 1).expect("group");
        assert_eq!((g.i8_at(336), g.i8_at(337), g.i32_at(340)), (2, 2, 20));
    }

    #[test]
    fn ranking_group_reward_errors_set_count_zero() {
        for (top, bottom, reward, table) in [(5, 3, 50, true), (1, 10, 0, true), (1, 10, 60, true)] {
            let mut dc = DebugChecker::default();
            let mut t = RawTables::default();
            with(&mut t, 179, vec![(1, group_reward(top, bottom, reward))]);
            with(&mut t, 178, if table { vec![(50, rec(200))] } else { vec![] });
            assert_eq!(
                load_hidden_field_from_ranking_group_reward(&mut dc, &mut t),
                0x20_0000_0000_0000
            );
            assert_eq!(dc.data_validation_failure_count, 1);
            let g = t.find(179, 1).expect("group");
            assert_eq!(g.i8_at(336), 0);
            assert_eq!(g.i32_at(340), g.i32_at(92));
        }
    }

    fn reward_item_tables(subtype: i16, stack: i16) -> RawTables {
        let mut t = RawTables::default();
        let mut item = rec(2100);
        item.set_i16_at(2, subtype);
        item.set_i16_at(2002, stack);
        with(&mut t, ITEM_LOADER_DEF, vec![(7, item)]);
        t
    }

    #[test]
    fn ranking_reward_counts_items_and_guild_bank() {
        let mut dc = DebugChecker::default();
        let mut t = reward_item_tables(1, 0);
        let mut r = rec(200);
        r.set_i32_at(8, 1);
        r.set_u64_at(32, 7);
        r.set_i32_at(64, 1);
        r.set_u64_at(88, 7);
        r.set_i32_at(120, 1);
        r.set_i8_at(160, 2);
        r.set_i32_at(168, 5);
        r.set_i32_at(24, 10);
        with(&mut t, 178, vec![(1, r)]);
        assert_eq!(load_hidden_field_from_ranking_reward(&mut dc, &mut t), 0);
        let r = t.find(178, 1).expect("reward");
        assert_eq!((r.i8_at(136), r.i8_at(137), r.i8_at(188)), (1, 1, 1));
    }

    #[test]
    fn ranking_reward_errors_give_the_error_bit() {
        // (subtype, stack, key, amount, exp)
        for (subtype, stack, key, amount, exp, fails) in [
            (1_i16, 0_i16, 7_u64, 0_i32, 0_i32, 1),
            (1, 0, 7, 2, 0, 1),
            (2, 1, 7, 2, 0, 1),
            (1, 0, 8, 1, 0, 1),
            (1, 0, 7, 1, -1, 1),
        ] {
            let mut dc = DebugChecker::default();
            let mut t = reward_item_tables(subtype, stack);
            let mut r = rec(200);
            r.set_u64_at(32, key);
            r.set_i32_at(64, amount);
            r.set_i32_at(24, exp);
            with(&mut t, 178, vec![(1, r)]);
            assert_eq!(
                load_hidden_field_from_ranking_reward(&mut dc, &mut t),
                0x40_0000_0000_0000
            );
            assert_eq!(dc.data_validation_failure_count, fails);
            // The bank count stays 0 after a failure.
            assert_eq!(t.find(178, 1).map(|r| r.i8_at(188)), Some(0));
        }
    }

    #[test]
    fn ranking_reward_overflow_check_uses_stack_count() {
        let mut dc = DebugChecker::default();
        let mut t = reward_item_tables(2, 5);
        let mut r = rec(200);
        r.set_u64_at(32, 7);
        r.set_i32_at(64, 5);
        with(&mut t, 178, vec![(1, r)]);
        assert_eq!(load_hidden_field_from_ranking_reward(&mut dc, &mut t), 0);
        assert_eq!(t.find(178, 1).map(|r| r.i8_at(136)), Some(1));
    }

    #[test]
    fn ranking_reward_bank_item_without_amount_fails() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut r = rec(200);
        r.set_i8_at(160, 1);
        with(&mut t, 178, vec![(1, r)]);
        assert_eq!(
            load_hidden_field_from_ranking_reward(&mut dc, &mut t),
            0x40_0000_0000_0000
        );
    }

    fn pve_stage() -> RawRecord {
        let mut r = rec(200).with_alias("stage");
        r.set_u64_at(8, 3);
        r.set_u64_at(24, 40);
        r.set_i32_at(104, 9);
        r.set_i32_at(108, 10);
        r
    }

    #[test]
    fn ranking_pv_e_stage_marks_npcs_and_adds_start_infos() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9, 10]);
        t.find_mut(ZONE_LOADER_DEF, 9).expect("zone").set_u32_at(8, 90);
        t.find_mut(ZONE_LOADER_DEF, 10).expect("zone").set_u32_at(8, 100);
        with(&mut t, 177, vec![(1, pve_stage())]);
        with(&mut t, 154, vec![(40, rec(2300))]);
        let mut map = BTreeMap::new();
        let geo = |id: u32| match id {
            90 => GeoZoneLookup::Found {
                attraction: 5,
                attraction_key: 6,
            },
            _ => GeoZoneLookup::NotFound,
        };
        assert_eq!(
            load_hidden_field_from_ranking_pv_e_stage(&mut dc, &mut t, &mut map, &geo),
            0
        );
        assert_eq!(t.find(154, 40).map(|n| n.u64_at(2240)), Some(3));
        let id = PvEStageStartInfoId {
            attraction: 5,
            attraction_key: 6,
        };
        assert_eq!(map.get(&id).map(|i| i.id), Some(id));
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn ranking_pv_e_stage_missing_npc_is_a_crash_with_error_bit() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[]);
        with(&mut t, 177, vec![(1, pve_stage())]);
        let mut map = BTreeMap::new();
        let geo = |_: u32| GeoZoneLookup::InvalidId;
        assert_eq!(
            load_hidden_field_from_ranking_pv_e_stage(&mut dc, &mut t, &mut map, &geo),
            0x80_0000_0000_0000
        );
        assert_eq!(
            (dc.data_validation_failure_count, dc.data_validation_crash_count),
            (1, 1)
        );
        assert!(map.is_empty());
    }

    /// A tendency field record that passes all checks (type 0).
    fn tendency(zone: u64) -> RawRecord {
        let mut r = rec(1300).with_alias("tf");
        r.set_i32_at(8, 2);
        r.set_u64_at(24, zone);
        r.set_i32_at(124, 2);
        r.set_i16_at(128, 3);
        r.set_i32_at(132, 10);
        r.set_i32_at(136, 5);
        r.set_i32_at(148, 60);
        r.set_i64_at(448, 1000);
        r.set_i8_at(456, 100);
        r.set_i8_at(462, 100);
        r
    }

    fn tendency_tables() -> RawTables {
        let mut t = zones(&[9, 10]);
        t.find_mut(ZONE_LOADER_DEF, 9).expect("zone").set_i8_at(40, 1);
        t.find_mut(ZONE_LOADER_DEF, 10).expect("zone").set_i8_at(40, 2);
        t
    }

    fn run_tendency(t: &mut RawTables, dc: &mut DebugChecker, weekly_ok: bool, enabled: bool) -> (u64, u32) {
        let mut created = 0_u32;
        let weekly = move |_: &[u16], _: &[u64]| weekly_ok;
        let mut create = || created += 1;
        let mut seams = TendencyFieldSeams {
            check_duplicated_weekly_time_table: &weekly,
            create_tendency_field: &mut create,
            tendency_enabled: enabled,
        };
        let result = load_hidden_field_from_tendency_field(dc, t, &mut seams);
        (result, created)
    }

    #[test]
    fn tendency_field_good_record_tags_zones_and_creates_the_field() {
        let mut dc = DebugChecker::default();
        let mut t = tendency_tables();
        let mut r = tendency(9);
        r.set_u64_at(32, 10);
        with(&mut t, 232, vec![(2, r)]);
        assert_eq!(run_tendency(&mut t, &mut dc, true, true), (0, 1));
        assert_eq!(attraction(&t, 9), (232, 2));
        assert_eq!(attraction(&t, 10), (232, 2));
        assert_eq!(t.find(232, 2).map(|r| r.i32_at(140)), Some(360_000));
        assert_eq!(run_tendency(&mut t, &mut dc, true, false).1, 0);
    }

    #[test]
    fn tendency_field_stops_on_a_bad_main_zone() {
        for (zone, zone_type, attraction_value) in [(0_u64, 1_i8, 0_i16), (77, 1, 0), (9, 2, 0), (9, 1, 4)] {
            let mut dc = DebugChecker::default();
            let mut t = tendency_tables();
            if let Some(z) = t.find_mut(ZONE_LOADER_DEF, 9) {
                z.set_i8_at(40, zone_type);
                z.set_i16_at(48, attraction_value);
            }
            with(&mut t, 232, vec![(2, tendency(zone))]);
            assert_eq!(run_tendency(&mut t, &mut dc, true, true), (0x40000, 0));
            assert_eq!(dc.data_validation_crash_count, 1);
        }
    }

    #[test]
    fn tendency_field_value_errors_each_give_a_crash() {
        type Change = fn(&mut RawRecord);
        let cases: [(Change, i32); 9] = [
            (|r| r.set_i32_at(124, 0), 1),
            (|r| r.set_i32_at(132, 0), 2),
            (|r| r.set_i32_at(136, 20), 1),
            (|r| r.set_i32_at(148, 0), 1),
            (|r| r.set_i64_at(448, 0), 1),
            (|r| r.set_i8_at(468, 101), 1),
            (|r| r.set_i8_at(456, 99), 1),
            (|r| r.set_i8_at(462, 99), 1),
            (|r| r.set_i8_at(176, 1), 1),
        ];
        for (n, (change, crashes)) in cases.into_iter().enumerate() {
            let mut dc = DebugChecker::default();
            let mut t = tendency_tables();
            let mut r = tendency(9);
            change(&mut r);
            with(&mut t, 232, vec![(2, r)]);
            let (result, created) = run_tendency(&mut t, &mut dc, true, true);
            assert_eq!((result, created), (0x40000, 0), "case {n}");
            assert!(dc.data_validation_crash_count >= crashes, "case {n}");
        }
    }

    #[test]
    fn tendency_field_bad_sub_zone_and_weekly_table() {
        let mut dc = DebugChecker::default();
        let mut t = tendency_tables();
        let mut r = tendency(9);
        r.set_u64_at(32, 77);
        r.set_u64_at(40, 9);
        with(&mut t, 232, vec![(2, r)]);
        assert_eq!(run_tendency(&mut t, &mut dc, true, true).0, 0x40000);
        // Sub-zone 77 is missing and sub-zone 9 is the main zone with attraction already set.
        assert_eq!(dc.data_validation_crash_count, 3);
        let mut dc = DebugChecker::default();
        let mut t = tendency_tables();
        with(&mut t, 232, vec![(2, tendency(9))]);
        assert_eq!(run_tendency(&mut t, &mut dc, false, true).0, 0x40000);
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn tendency_field_buyudo_marks_bosses_and_checks_pairs() {
        let mut dc = DebugChecker::default();
        let mut t = tendency_tables();
        with(
            &mut t,
            154,
            vec![(31, rec(2000)), (32, rec(2000)), (33, rec(2000))],
        );
        let mut r = tendency(9);
        r.set_i16_at(2, 1);
        r.set_i8_at(176, 1);
        r.set_u64_at(536, 31);
        r.set_u64_at(576, 32);
        r.set_u64_at(736, 1);
        r.set_u64_at(776, 1);
        r.set_u64_at(976, 1);
        r.set_u64_at(1016, 1);
        r.set_i8_at(178, 1);
        r.set_u64_at(696, 33);
        r.set_u64_at(896, 1);
        r.set_u64_at(936, 1);
        r.set_u64_at(1136, 1);
        r.set_u64_at(1176, 1);
        // The npc reset pairs of tendency 1 and 3 are empty too.
        r.set_u64_at(184, 1);
        r.set_u64_at(304, 1);
        r.set_u64_at(264, 1);
        r.set_u64_at(384, 1);
        with(&mut t, 232, vec![(2, r)]);
        assert_eq!(run_tendency(&mut t, &mut dc, true, true), (0, 1));
        for key in [31, 32, 33] {
            assert_eq!(t.find(154, key).map(|n| n.i8_at(1994)), Some(1));
        }
    }

    #[test]
    fn tendency_field_buyudo_errors() {
        let mut dc = DebugChecker::default();
        let mut t = tendency_tables();
        let mut r = tendency(9);
        r.set_i16_at(2, 1);
        r.set_u64_at(32, 10);
        r.set_i8_at(176, 1);
        r.set_i8_at(177, 1);
        r.set_i8_at(178, 1);
        r.set_i8_at(1280, 3);
        r.set_i8_at(1281, 3);
        with(&mut t, 232, vec![(2, r)]);
        let (result, _) = run_tendency(&mut t, &mut dc, true, true);
        assert_eq!(result, 0x40000);
        // sub-zone, 2 pairs for the 3 tendencies and 1 sum: the counts below are lower bounds.
        assert!(dc.data_validation_crash_count >= 10);
    }

    #[test]
    fn skill_training_room_tags_zone_and_flags_effects() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9]);
        let mut r = rec(300);
        r.set_u32_at(8, 12);
        r.set_u64_at(24, 9);
        r.set_i16_at(88, 3);
        r.set_i16_at(90, 641);
        r.set_i16_at(92, 642);
        with(&mut t, 208, vec![(12, r)]);
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_skill_training_room(&mut dc, &mut t, &mut state),
            0
        );
        assert_eq!(attraction(&t, 9), (208, 12));
        assert_eq!(state.skill_training_room_attraction_key, 12);
        let flags = &state.skill_training_room_remain_effect_type;
        assert_eq!(flags.iter().filter(|f| **f).count(), 2);
        assert!(flags.get(3).copied().unwrap_or(false) && flags.get(641).copied().unwrap_or(false));
        // A second run finds the attraction: crash.
        assert_eq!(
            load_hidden_field_from_skill_training_room(&mut dc, &mut t, &mut state),
            0x80000
        );
    }

    #[test]
    fn skill_training_room_group_assigns_the_group_to_subjects() {
        let mut dc = DebugChecker::default();
        let mut t = RawTables::default();
        let mut g = rec(100);
        g.set_i32_at(8, 6);
        g.set_u64_at(24, 1);
        g.set_u64_at(40, 2);
        with(&mut t, 209, vec![(6, g)]);
        with(&mut t, 210, vec![(1, rec(40)), (2, rec(40))]);
        assert_eq!(
            load_hidden_field_from_skill_training_room_group(&mut dc, &mut t),
            0
        );
        assert_eq!(t.find(210, 1).map(|s| s.i64_at(16)), Some(6));
        assert_eq!(t.find(210, 2).map(|s| s.i64_at(16)), Some(6));
        // The subjects have a group now: a second run is a duplicate.
        assert_eq!(
            load_hidden_field_from_skill_training_room_group(&mut dc, &mut t),
            0x100000
        );
        assert_eq!(dc.data_validation_crash_count, 1);
        // A missing subject.
        let mut t = RawTables::default();
        let mut g = rec(100);
        g.set_u64_at(24, 5);
        with(&mut t, 209, vec![(6, g)]);
        assert_eq!(
            load_hidden_field_from_skill_training_room_group(&mut dc, &mut t),
            0x100000
        );
    }

    fn rating_group(season: i8, group: i16, min: i32) -> (u64, RawRecord) {
        let key = u64::from(season.cast_unsigned()) | (u64::from(group.cast_unsigned()) << 16);
        let mut r = rec(32);
        r.set_u64_at(8, key);
        r.set_i32_at(16, min);
        (key, r)
    }

    #[test]
    fn default_rating_score_group_chains_the_ranges() {
        let mut t = RawTables::default();
        with(
            &mut t,
            55,
            vec![
                rating_group(1, 1, 0),
                rating_group(1, 2, 1000),
                rating_group(2, 1, 0),
            ],
        );
        assert_eq!(load_hidden_field_from_default_rating_score_group(&mut t), 0);
        let max = |season: i8, group: i16| t.find(55, rating_group(season, group, 0).0).map(|r| r.i32_at(20));
        assert_eq!(max(1, 1), Some(999));
        assert_eq!(max(1, 2), Some(0x7FFF_FFFF));
        assert_eq!(max(2, 1), Some(0x7FFF_FFFF));
    }

    #[test]
    fn public_raid_tags_kind_zero_and_logs_other_attractions() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9, 10]);
        t.find_mut(ZONE_LOADER_DEF, 10).expect("zone").set_i16_at(48, 4);
        let mk = |id: u32, zone: u64, kind: i16| {
            let mut r = rec(40);
            r.set_u32_at(8, id);
            r.set_u64_at(24, zone);
            r.set_i16_at(2, kind);
            r
        };
        with(
            &mut t,
            165,
            vec![(1, mk(1, 9, 0)), (2, mk(2, 10, 0)), (3, mk(3, 10, 1))],
        );
        let mut state = HiddenFieldState::default();
        // The second record has a zone with attraction 4: a crash, but the loader goes on.
        assert_eq!(
            load_hidden_field_from_public_raid(&mut dc, &mut t, &mut state),
            0x20_0000
        );
        assert_eq!(dc.data_validation_crash_count, 1);
        assert_eq!(attraction(&t, 9), (165, 1));
        assert_eq!(state.public_raid_attraction_key, 1);
        // A record that belongs to the same attraction is fine.
        assert_eq!(
            load_hidden_field_from_public_raid(&mut dc, &mut zones_with_public_raid(), &mut state),
            0
        );
    }

    fn zones_with_public_raid() -> RawTables {
        let mut t = zones(&[9]);
        t.find_mut(ZONE_LOADER_DEF, 9).expect("zone").set_i16_at(48, 165);
        let mut r = rec(40);
        r.set_u64_at(24, 9);
        with(&mut t, 165, vec![(1, r)]);
        t
    }

    #[test]
    fn public_raid_stops_for_missing_zones() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[]);
        let mut r = rec(40);
        r.set_u64_at(24, 9);
        with(&mut t, 165, vec![(1, r)]);
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_public_raid(&mut dc, &mut t, &mut state),
            0x20_0000
        );
    }

    #[test]
    fn battle_royal_field_tags_zone_and_reads_the_job_style_list() {
        let mut dc = DebugChecker::default();
        let mut t = zones(&[9]);
        let mut r = rec(40);
        r.set_u32_at(8, 8);
        r.set_u64_at(24, 9);
        with(&mut t, 14, vec![(8, r)]);
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_battle_royal_field(&mut dc, &mut t, &mut state, ";1;;23; 4;"),
            0
        );
        assert_eq!(attraction(&t, 9), (14, 8));
        assert_eq!(state.battle_royal_field_attraction_key, 8);
        assert_eq!(
            state.battle_royal_field_job_style_restriction_list,
            vec![1, 23, 4]
        );
        // The same zone again: attraction 14 is fine. A token without a number stops the list.
        let mut state = HiddenFieldState::default();
        assert_eq!(
            load_hidden_field_from_battle_royal_field(&mut dc, &mut t, &mut state, "5;x;6"),
            1
        );
        assert_eq!(state.battle_royal_field_job_style_restriction_list, vec![5]);
        // Another attraction is a crash.
        t.find_mut(ZONE_LOADER_DEF, 9).expect("zone").set_i16_at(48, 2);
        assert_eq!(
            load_hidden_field_from_battle_royal_field(&mut dc, &mut t, &mut state, ""),
            1
        );
        assert_eq!(dc.data_validation_crash_count, 1);
    }

    #[test]
    fn wtoi_reads_like_the_c_function() {
        assert_eq!(
            (wtoi("12"), wtoi(" -7x"), wtoi("+3"), wtoi("abc"), wtoi("")),
            (12, -7, 3, 0, 0)
        );
    }
}
