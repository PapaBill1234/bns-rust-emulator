//! `ItemPouch.cpp` (lift file `itempouch.cpp`): the reward roll of `ItemPouch`, the put and take of items, the
//! effect pouch and the selected reward check.
//!
//! LIFT: the pouch reads the tables 180 (reward), 114 (item) and 15 (battle royal effect pouch), the random
//! helpers of `GameDaemon`, the config flags, and calls the effect factory. Those are not ported.
//! [`ItemPouchHost`] is the seam. A test host gives fixed random values and records each call.

use crate::item_pouch::{ItemPouch, MAX_ITEM_COUNT};

/// PDB: `Data::RewardRecord` (table 180). The fields that the roll reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewardRecord {
    /// PDB: `Data::RewardRecord::money_min`.
    pub money_min: i16,
    /// PDB: `Data::RewardRecord::money_max`.
    pub money_max: i16,
    /// PDB: `Data::RewardRecord::money_multiply`.
    pub money_multiply: i32,
    /// PDB: `Data::RewardRecord::money_probability`.
    pub money_probability: i16,
    /// PDB: `Data::RewardRecord::fixed_item` (8).
    pub fixed_item: [u64; 8],
    /// PDB: `Data::RewardRecord::fixed_item_min` (8).
    pub fixed_item_min: [i16; 8],
    /// PDB: `Data::RewardRecord::fixed_item_max` (8).
    pub fixed_item_max: [i16; 8],
    /// PDB: `Data::RewardRecord::group_1_2_probability`.
    pub group_1_2_probability: i16,
    /// PDB: `Data::RewardRecord::group_1_prob_weight`.
    pub group_1_prob_weight: i16,
    /// PDB: `Data::RewardRecord::group_1_item` (12).
    pub group_1_item: [u64; 12],
    /// PDB: `Data::RewardRecord::group_1_assured_count`.
    pub group_1_assured_count: i8,
    /// PDB: `Data::RewardRecord::group_1_item_total_count`.
    pub group_1_item_total_count: i8,
    /// PDB: `Data::RewardRecord::group_2_prob_weight`.
    pub group_2_prob_weight: i16,
    /// PDB: `Data::RewardRecord::group_2_item` (12).
    pub group_2_item: [u64; 12],
    /// PDB: `Data::RewardRecord::group_2_assured_count`.
    pub group_2_assured_count: i8,
    /// PDB: `Data::RewardRecord::group_2_item_total_count`.
    pub group_2_item_total_count: i8,
    /// PDB: `Data::RewardRecord::group_1_2_total_prob_weight`.
    pub group_1_2_total_prob_weight: i32,
    /// PDB: `Data::RewardRecord::group_3_probability`.
    pub group_3_probability: i16,
    /// PDB: `Data::RewardRecord::group_3_item` (24).
    pub group_3_item: [u64; 24],
    /// PDB: `Data::RewardRecord::group_3_item_prob_weight` (24).
    pub group_3_item_prob_weight: [i16; 24],
    /// PDB: `Data::RewardRecord::group_3_item_total_prob_weight`.
    pub group_3_item_total_prob_weight: i32,
    /// PDB: `Data::RewardRecord::group_3_item_total_count`.
    pub group_3_item_total_count: i8,
    /// PDB: `Data::RewardRecord::group_4_probability`.
    pub group_4_probability: i16,
    /// PDB: `Data::RewardRecord::group_4_item` (10).
    pub group_4_item: [u64; 10],
    /// PDB: `Data::RewardRecord::group_4_selected_count`.
    pub group_4_selected_count: i8,
    /// PDB: `Data::RewardRecord::group_4_item_min` (10).
    pub group_4_item_min: [i32; 10],
    /// PDB: `Data::RewardRecord::group_4_item_max` (10).
    pub group_4_item_max: [i32; 10],
    /// PDB: `Data::RewardRecord::group_4_item_total_count`.
    pub group_4_item_total_count: i8,
    /// PDB: `Data::RewardRecord::group_5_probability`.
    pub group_5_probability: i16,
    /// PDB: `Data::RewardRecord::group_5_item` (10).
    pub group_5_item: [u64; 10],
    /// PDB: `Data::RewardRecord::group_5_selected_count`.
    pub group_5_selected_count: i8,
    /// PDB: `Data::RewardRecord::group_5_item_min` (10).
    pub group_5_item_min: [i32; 10],
    /// PDB: `Data::RewardRecord::group_5_item_max` (10).
    pub group_5_item_max: [i32; 10],
    /// PDB: `Data::RewardRecord::group_5_item_total_count`.
    pub group_5_item_total_count: i8,
    /// PDB: `Data::RewardRecord::rare_item` (16).
    pub rare_item: [u64; 16],
    /// PDB: `Data::RewardRecord::rare_item_prob_weight` (16).
    pub rare_item_prob_weight: [i16; 16],
    /// PDB: `Data::RewardRecord::rare_item_total_count`.
    pub rare_item_total_count: i8,
    /// PDB: `Data::RewardRecord::rare_item_1_min`.
    pub rare_item_1_min: i16,
    /// PDB: `Data::RewardRecord::rare_item_1_max`.
    pub rare_item_1_max: i16,
    /// PDB: `Data::RewardRecord::selected_item` (64).
    pub selected_item: [u64; 64],
    /// PDB: `Data::RewardRecord::selected_item_count` (64).
    pub selected_item_count: [i16; 64],
    /// PDB: `Data::RewardRecord::selected_item_assured_count`.
    pub selected_item_assured_count: i8,
}

impl Default for RewardRecord {
    fn default() -> Self {
        Self {
            money_min: 0,
            money_max: 0,
            money_multiply: 0,
            money_probability: 0,
            fixed_item: [0; 8],
            fixed_item_min: [0; 8],
            fixed_item_max: [0; 8],
            group_1_2_probability: 0,
            group_1_prob_weight: 0,
            group_1_item: [0; 12],
            group_1_assured_count: 0,
            group_1_item_total_count: 0,
            group_2_prob_weight: 0,
            group_2_item: [0; 12],
            group_2_assured_count: 0,
            group_2_item_total_count: 0,
            group_1_2_total_prob_weight: 0,
            group_3_probability: 0,
            group_3_item: [0; 24],
            group_3_item_prob_weight: [0; 24],
            group_3_item_total_prob_weight: 0,
            group_3_item_total_count: 0,
            group_4_probability: 0,
            group_4_item: [0; 10],
            group_4_selected_count: 0,
            group_4_item_min: [0; 10],
            group_4_item_max: [0; 10],
            group_4_item_total_count: 0,
            group_5_probability: 0,
            group_5_item: [0; 10],
            group_5_selected_count: 0,
            group_5_item_min: [0; 10],
            group_5_item_max: [0; 10],
            group_5_item_total_count: 0,
            rare_item: [0; 16],
            rare_item_prob_weight: [0; 16],
            rare_item_total_count: 0,
            rare_item_1_min: 0,
            rare_item_1_max: 0,
            selected_item: [0; 64],
            selected_item_count: [0; 64],
            selected_item_assured_count: 0,
        }
    }
}

/// LIFT: the two fields of `Data::ItemRecord` (table 114) that `put` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemPouchAppearance {
    /// PDB: `Data::ItemRecord::pouch_appearance_priority` (+0x212).
    pub pouch_appearance_priority: i16,
    /// PDB: `Data::ItemRecord::pouch_appearance` (+0x214).
    pub pouch_appearance: u8,
}

/// LIFT: the fields of `Data::BattleRoyalFieldEffectPouchRecord` (table 15) that `TakeEffect` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectPouchRecord {
    /// PDB: `Data::BattleRoyalFieldEffectPouchRecord::effect` (4).
    pub effect: [u64; 4],
    /// PDB: `Data::BattleRoyalFieldEffectPouchRecord::group`.
    pub group: i8,
}

/// PDB: `SelectedRewardItemIndexInfo` (size 0x18). The selected items of a client request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectedRewardItemIndexInfo<'a> {
    /// PDB: `SelectedRewardItemIndexInfo::count` (+0x00).
    pub count: i32,
    /// PDB: `SelectedRewardItemIndexInfo::indexs` (+0x08, `char *`).
    pub indexs: &'a [i8],
    /// PDB: `SelectedRewardItemIndexInfo::dataKeys` (+0x10).
    pub data_keys: &'a [u64],
}

/// LIFT: the count of `selected_item` in `Data::RewardRecord` (64).
pub const SELECTED_ITEM_COUNT: usize = 64;

/// The alerts of the pouch (`AlertSender::Write`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PouchAlert {
    /// "put failed; invalid dataId or count".
    PutInvalid,
    /// "selected item, invalid selected item index count" (`make`).
    SelectedCountMake,
    /// "selected item, invalid selected index" (`make`).
    SelectedIndexMake(i32),
    /// "selected item, selected item data key mismatch" (`make`).
    SelectedKeyMake,
    /// "selected item, put failed" (`make`).
    SelectedPutMake,
    /// "selected item, check, invalid selected index" (`CheckSelectedReward`).
    SelectedIndexCheck,
    /// "selected item, check, selected index empty".
    SelectedEmpty,
}

/// The seam of the pouch.
pub trait ItemPouchHost {
    /// Table 180: the reward record of the key.
    fn reward_record(&self, key: u64) -> Option<RewardRecord>;
    /// Table 114: the item record of the key.
    fn item_record(&self, key: u64) -> Option<ItemPouchAppearance>;
    /// Table 15: the effect pouch record of the pouch id.
    fn effect_pouch(&self, pouch_id: i16) -> Option<EffectPouchRecord>;
    /// `GameDaemon::randomValue(a, b)`.
    fn random_value(&mut self, a: i32, b: i32) -> i32;
    /// `GameDaemon::randomValue2(max)`.
    fn random_value2(&mut self, max: i32) -> i32;
    /// `GameDaemon::tryProbability(prob)`.
    fn try_probability(&mut self, prob: i16) -> bool;
    /// `MTRandomAllocator::RandInt(range)`.
    fn rand_int(&mut self, range: i32) -> i32;
    /// `GamedConfig::_testServerEnable`.
    fn test_server_enable(&self) -> bool;
    /// `ContentsRuleConfig::_testServerItemDropControlEnable`.
    fn test_server_item_drop_control_enable(&self) -> bool;
    /// `ContentsRuleConfig::_testServerItemDropControlRareProb`.
    fn test_server_item_drop_control_rare_prob(&self) -> i32;
    /// `RuleConfig::_applyItemPouchRenewal`.
    fn apply_item_pouch_renewal(&self) -> bool;
    /// `EffectFactory::InvokeEffect(SOURCE_SKILL, zone, caster, caster, -1, 0, effectKey, 0)`. The result is
    /// the `EffectAttachFail` value.
    fn invoke_effect(&mut self, caster: u64, effect_key: u64) -> i32;
    /// `Pc::SetEffectPouch(group, pouchId)`.
    fn set_effect_pouch(&mut self, caster: u64, group: i8, pouch_id: i16);
    /// `AlertSender::Write`.
    fn alert(&mut self, alert: PouchAlert);
}

/// LIFT: `EFFECTATTACHFAIL_SUCCESS` (0).
pub const EFFECTATTACHFAIL_SUCCESS: i32 = 0;

impl ItemPouch {
    /// PDB: `ItemPouch::Initialize` (GameDaemon 0x40d890).
    ///
    /// Keeps the owner and looks up the reward records (table 180). The event reward is looked up only when
    /// one of the other records is there. `false` when no record is there.
    #[allow(clippy::too_many_arguments, reason = "the PDB function has 8 parameters")]
    pub fn initialize(
        &mut self,
        host: &impl ItemPouchHost,
        owner: Option<u64>,
        reward: u64,
        event_reward: u64,
        additional_reward: u64,
        additional_reward2: u64,
        additional_reward3: u64,
        additional_reward4: u64,
        additional_reward5: u64,
    ) -> bool {
        use crate::item_pouch::reward_slot as s;
        self.owner = owner;
        self.rewards[s::REWARD] = host.reward_record(reward).map(|_| reward);
        self.rewards[s::ADDITIONAL_REWARD] = host.reward_record(additional_reward).map(|_| additional_reward);
        self.rewards[s::ADDITIONAL_REWARD2] =
            host.reward_record(additional_reward2).map(|_| additional_reward2);
        self.rewards[s::ADDITIONAL_REWARD3] =
            host.reward_record(additional_reward3).map(|_| additional_reward3);
        self.rewards[s::ADDITIONAL_REWARD4] =
            host.reward_record(additional_reward4).map(|_| additional_reward4);
        self.rewards[s::ADDITIONAL_REWARD5] =
            host.reward_record(additional_reward5).map(|_| additional_reward5);
        let found = self
            .rewards
            .iter()
            .enumerate()
            .any(|(i, r)| i != s::EVENT_REWARD && r.is_some());
        if !found {
            return false;
        }
        self.rewards[s::EVENT_REWARD] = host.reward_record(event_reward).map(|_| event_reward);
        true
    }

    /// PDB: `ItemPouch::Put` (GameDaemon 0x40d9f0). Adds an item at the end of the list. A zero key, a count
    /// below 1 or a full list gives `false`.
    pub fn put_raw(
        &mut self,
        host: &mut impl ItemPouchHost,
        data_key: u64,
        count: i16,
        additional_info: i8,
    ) -> bool {
        if data_key == 0 || count <= 0 {
            tracing::error!("== CRASH == [item pouch], put failed; invalid dataId or count");
            host.alert(PouchAlert::PutInvalid);
            return false;
        }
        if self.item_count >= i32::try_from(MAX_ITEM_COUNT).unwrap_or(i32::MAX) {
            tracing::error!("[item-pouch], put failed; invalid item Max count");
            return false;
        }
        let index = usize::try_from(self.item_count).unwrap_or(usize::MAX);
        let Some(slot) = self.item.get_mut(index) else {
            return false;
        };
        *slot = crate::item_pouch::DroppedItem {
            data_key,
            count,
            valid: 1,
            index: i8::try_from(index).unwrap_or(i8::MAX),
            additional_info,
        };
        self.item_count += 1;
        self.total_item_count = self.item_count;
        true
    }

    /// PDB: `ItemPouch::Take` (GameDaemon 0x40db10). Takes `count` from the item at `index`. Gives the item
    /// key. A bad index, a count below 1, a no item key pointer, an empty slot or a count that is too large
    /// give 0.
    pub fn take(&mut self, index: i8, count: i16, item_key: Option<&mut u64>) -> i16 {
        let Some(item_key) = item_key else {
            tracing::error!("[item pouch], take, invalid index");
            return 0;
        };
        let slot = usize::try_from(index).ok().and_then(|i| self.item.get_mut(i));
        let Some(slot) = slot else {
            tracing::error!("[item pouch], take, invalid index");
            return 0;
        };
        if count <= 0 || slot.valid == 0 || count > slot.count {
            return 0;
        }
        slot.count -= count;
        if slot.count == 0 {
            slot.valid = 0;
            self.item_count -= 1;
        }
        *item_key = slot.data_key;
        count
    }

    /// PDB: `ItemPouch::TakeEffect` (GameDaemon 0x40dbb0).
    ///
    /// Invokes the effects of the effect pouch record (table 15) on the caster, then sets the effect pouch.
    /// An unknown pouch id sets the pouch id to 0.
    pub fn take_effect(&mut self, host: &mut impl ItemPouchHost, zone: bool, caster: Option<u64>) {
        let (true, Some(caster)) = (zone, caster) else {
            tracing::error!("[item pouch], take effect, invalid param, is null zone or pc");
            return;
        };
        let Some(data) = host.effect_pouch(self.pouch_id) else {
            tracing::error!("[item pouch], take effect, invalid pouch id");
            self.pouch_id = 0;
            return;
        };
        for (i, &effect_key) in data.effect.iter().enumerate() {
            if effect_key == 0 {
                break;
            }
            let reason = host.invoke_effect(caster, effect_key);
            if reason != EFFECTATTACHFAIL_SUCCESS {
                tracing::error!(
                    effect_index = i,
                    reason,
                    "[item pouch], take effect, fail to invoke effect"
                );
            }
        }
        host.set_effect_pouch(caster, data.group, self.pouch_id);
        self.pouch_id = 0;
    }

    /// PDB: `ItemPouch::put` (GameDaemon 0x40dde0).
    ///
    /// The item record (table 114) must be there. `Put` adds the item. A higher appearance priority changes
    /// the appearance. The additional info bit goes into the pouch info.
    pub fn put(
        &mut self,
        host: &mut impl ItemPouchHost,
        item_key: u64,
        count: i32,
        additional_info: i8,
    ) -> bool {
        let Some(data) = host.item_record(item_key) else {
            return false;
        };
        // PARITY: `static_cast<short>(count)` in the C++.
        let count = i16::try_from(count).unwrap_or_else(|_| low_i16(count));
        if !self.put_raw(host, item_key, count, additional_info) {
            return false;
        }
        if i32::from(self.max_appearance_prioirty) < i32::from(data.pouch_appearance_priority) {
            // PARITY: the unsigned short field gets the signed short of the record.
            self.max_appearance_prioirty = low_u16(data.pouch_appearance_priority);
            self.appearance = data.pouch_appearance;
        }
        // PARITY: `1 << info` on a char: a shift of 7 or more is undefined in the C++ (a char has 8 bits).
        let bit = i32::from(
            1i8.checked_shl(u32::try_from(additional_info).unwrap_or(32))
                .unwrap_or(0),
        );
        self.item_pouch_additional_info |= i8::try_from(bit).unwrap_or(0);
        true
    }

    /// PDB: `ItemPouch::Make` (GameDaemon 0x40dea0).
    ///
    /// Rolls each reward record that is there. A pouch id gives appearance 2. The selected items go to the
    /// main reward only. The additional rewards 4 and 5 use the additional info 1.
    pub fn make(
        &mut self,
        host: &mut impl ItemPouchHost,
        revised_ratio: i32,
        fixed_min_reward: bool,
        selected: Option<&SelectedRewardItemIndexInfo<'_>>,
    ) {
        use crate::item_pouch::reward_slot as s;
        if self.pouch_id != 0 {
            self.appearance = 2;
        }
        for (slot, info, with_selected) in [
            (s::REWARD, 0i8, true),
            (s::EVENT_REWARD, 0, false),
            (s::ADDITIONAL_REWARD, 0, false),
            (s::ADDITIONAL_REWARD2, 0, false),
            (s::ADDITIONAL_REWARD3, 0, false),
            (s::ADDITIONAL_REWARD4, 1, false),
            (s::ADDITIONAL_REWARD5, 1, false),
        ] {
            if let Some(key) = self.rewards.get(slot).copied().flatten() {
                self.make_reward(
                    host,
                    key,
                    revised_ratio,
                    fixed_min_reward,
                    info,
                    if with_selected { selected } else { None },
                );
            }
        }
    }

    /// The random index loop of the item groups: a new index while the index is selected, and the item is
    /// there. An index out of the items gives `None`.
    fn pick_index(
        host: &mut impl ItemPouchHost,
        items: &[u64],
        selected: &[bool],
        second: bool,
    ) -> Option<usize> {
        let total = i32::try_from(items.len()).unwrap_or(i32::MAX);
        let mut index = Self::random_index(host, total, second);
        loop {
            let (Some(&item), Some(&used)) = (items.get(index), selected.get(index)) else {
                return None;
            };
            if !used || item == 0 {
                break;
            }
            index = Self::random_index(host, total, second);
        }
        Some(index)
    }

    fn random_index(host: &mut impl ItemPouchHost, total: i32, second: bool) -> usize {
        let v = if second {
            host.random_value2(total)
        } else {
            host.random_value(0, total)
        };
        usize::try_from(v).unwrap_or(usize::MAX)
    }

    /// The item groups 4 and 5: a selected count of items, each with a random count.
    #[allow(clippy::too_many_arguments, reason = "the group has 7 values")]
    fn make_weighted_group(
        &mut self,
        host: &mut impl ItemPouchHost,
        items: &[u64],
        selected_count: i8,
        mins: &[i32],
        maxs: &[i32],
        info: i8,
    ) {
        let selected_count = i32::from(selected_count).max(0);
        let mut selected = [false; 10];
        for _ in 0..selected_count {
            let Some(index) = Self::pick_index(host, items, &selected, true) else {
                return;
            };
            let (min, max) = (
                mins.get(index).copied().unwrap_or(0),
                maxs.get(index).copied().unwrap_or(0),
            );
            let range = max.wrapping_sub(min);
            let value = host.rand_int(range.max(0)).wrapping_add(min);
            let mut count = value / 100;
            if host.try_probability(i16::try_from(value % 100).unwrap_or(0)) {
                count += 1;
            }
            if let Some(s) = selected.get_mut(index) {
                *s = true;
            }
            if count != 0 {
                self.put(host, items[index], count, info);
            }
        }
    }

    /// PDB: `ItemPouch::make` (GameDaemon 0x40e050). Rolls one reward record.
    pub fn make_reward(
        &mut self,
        host: &mut impl ItemPouchHost,
        reward: u64,
        revised_ratio: i32,
        fixed_min_reward: bool,
        info: i8,
        selected: Option<&SelectedRewardItemIndexInfo<'_>>,
    ) {
        let Some(data) = host.reward_record(reward) else {
            return;
        };
        // Money.
        if host.try_probability(data.money_probability) {
            let mut add_money = data
                .money_multiply
                .wrapping_mul(host.random_value(i32::from(data.money_min), i32::from(data.money_max)));
            if revised_ratio != 100 {
                add_money = revised_ratio.wrapping_mul(add_money) / 100;
            }
            self.money = self.money.wrapping_add(add_money);
            if !host.apply_item_pouch_renewal() {
                self.appearance = if self.appearance != 0 { self.appearance } else { 1 };
            }
        }
        // Fixed items.
        if revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)) {
            for i in 0..data.fixed_item.len() {
                if data.fixed_item[i] == 0 {
                    break;
                }
                let count = if fixed_min_reward {
                    data.fixed_item_min[i]
                } else {
                    low_i16(host.random_value(
                        i32::from(data.fixed_item_min[i]),
                        i32::from(data.fixed_item_max[i]),
                    ))
                };
                if count > 0 {
                    self.put(host, data.fixed_item[i], i32::from(count), info);
                }
            }
        }
        let drop_control = host.test_server_enable() && host.test_server_item_drop_control_enable();
        // Groups 1 and 2.
        if (revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)))
            && data.group_1_2_total_prob_weight > 0
            && host.random_value(0, 100) < i32::from(data.group_1_2_probability)
        {
            let mut weight1 = data.group_1_prob_weight;
            let mut weight2 = data.group_2_prob_weight;
            let mut total_weight = data.group_1_2_total_prob_weight;
            if drop_control {
                if weight1 > 0 {
                    weight1 = 1;
                }
                if weight2 > 0 {
                    weight2 = 1;
                }
                total_weight = i32::from(weight1) + i32::from(weight2);
            }
            let group_value = host.random_value(0, total_weight);
            let (items, total_count, assured) = if group_value < i32::from(weight1) {
                (
                    data.group_1_item,
                    data.group_1_item_total_count,
                    data.group_1_assured_count,
                )
            } else {
                (
                    data.group_2_item,
                    data.group_2_item_total_count,
                    data.group_2_assured_count,
                )
            };
            let mut selected_items = [false; 12];
            // LIFT: `randomValue(totalCount)` with the item count of the group. `pick_index` uses the item
            // count of the array (12) as the C++ array bound.
            let _ = total_count;
            for _ in 0..i32::from(assured).max(0) {
                if let Some(index) = Self::pick_index(host, &items, &selected_items, false) {
                    self.put(host, items[index], 1, info);
                    selected_items[index] = true;
                }
            }
        }
        // Group 3.
        if (revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)))
            && data.group_3_item_total_prob_weight > 0
            && host.random_value(0, 100) < i32::from(data.group_3_probability)
        {
            let total_weight = if drop_control {
                i32::from(data.group_3_item_total_count)
            } else {
                data.group_3_item_total_prob_weight
            };
            let mut value = host.random_value(0, total_weight);
            for i in 0..usize::try_from(data.group_3_item_total_count).unwrap_or(0) {
                let weight = if drop_control {
                    1
                } else {
                    i32::from(data.group_3_item_prob_weight[i])
                };
                if value < weight {
                    self.put(host, data.group_3_item[i], 1, info);
                    self.dice_result = i8::try_from(i).unwrap_or(i8::MAX);
                    break;
                }
                value = (value - weight).max(0);
            }
        }
        // Groups 4 and 5.
        if (revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)))
            && host.try_probability(data.group_4_probability)
        {
            {
                self.make_weighted_group(
                    host,
                    &data.group_4_item,
                    data.group_4_selected_count,
                    &data.group_4_item_min,
                    &data.group_4_item_max,
                    info,
                );
            }
        }
        if (revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)))
            && host.try_probability(data.group_5_probability)
        {
            {
                self.make_weighted_group(
                    host,
                    &data.group_5_item,
                    data.group_5_selected_count,
                    &data.group_5_item_min,
                    &data.group_5_item_max,
                    info,
                );
            }
        }
        // Rare items.
        if drop_control {
            self.make_test_server_rare_item(host, &data, revised_ratio, info);
        } else {
            let mut value = host.random_value(0, 10000);
            if revised_ratio > 0 {
                if revised_ratio != 100 {
                    value = 100 * value / revised_ratio;
                }
                for i in 0..usize::try_from(data.rare_item_total_count).unwrap_or(0) {
                    let Some(&weight) = data.rare_item_prob_weight.get(i) else {
                        break;
                    };
                    if value < i32::from(weight) {
                        let count = if i == 0 {
                            host.random_value(
                                i32::from(data.rare_item_1_min),
                                i32::from(data.rare_item_1_max),
                            )
                        } else {
                            1
                        };
                        if !self.put(host, data.rare_item[i], count, info) {
                            tracing::error!("[item-pouch], put failed; invalid item count");
                        }
                        break;
                    }
                    value = (value - i32::from(weight)).max(0);
                }
            }
        }
        // Selected items.
        let Some(selected) = selected else { return };
        if data.selected_item[0] != 0
            && data.selected_item_assured_count > 0
            && (revised_ratio >= 100 || host.try_probability(i16::try_from(revised_ratio).unwrap_or(0)))
        {
            let assured = i32::from(data.selected_item_assured_count);
            if assured != selected.count {
                tracing::error!("[item-pouch], selected item, invalid selected item index count");
                host.alert(PouchAlert::SelectedCountMake);
                return;
            }
            for i in 0..assured {
                let Ok(i) = usize::try_from(i) else { break };
                let (Some(&index), Some(&want_key)) = (selected.indexs.get(i), selected.data_keys.get(i))
                else {
                    break;
                };
                if index < 0 || usize::try_from(index).unwrap_or(SELECTED_ITEM_COUNT) >= SELECTED_ITEM_COUNT {
                    tracing::error!("[item-pouch], selected item, invalid selected index");
                    host.alert(PouchAlert::SelectedIndexMake(i32::from(index)));
                    continue;
                }
                let index = usize::try_from(index).unwrap_or(0);
                if data.selected_item[index] == 0 || data.selected_item[index] != want_key {
                    tracing::error!("[item-pouch], selected item, selected item data key mismatch");
                    continue;
                }
                if !self.put(
                    host,
                    data.selected_item[index],
                    i32::from(data.selected_item_count[index]),
                    info,
                ) {
                    tracing::error!("[item-pouch], selected item, put failed");
                    host.alert(PouchAlert::SelectedPutMake);
                }
            }
        }
    }

    /// PDB: `ItemPouch::makeTestServerRareItem` (GameDaemon 0x40f0d0). Not in the card scope; `make` calls it.
    pub fn make_test_server_rare_item(
        &mut self,
        host: &mut impl ItemPouchHost,
        data: &RewardRecord,
        revised_ratio: i32,
        info: i8,
    ) {
        let rare = 10000 * host.test_server_item_drop_control_rare_prob() / 100;
        let mut value = host.random_value(0, 10000);
        if revised_ratio <= 0 {
            return;
        }
        if revised_ratio != 100 {
            value = 100 * value / revised_ratio;
        }
        let total = i32::from(data.rare_item_total_count);
        let mut weight: i16 = if total > 0 { low_i16(rare / total) } else { 0 };
        for i in 0..total.max(0) {
            if total - 1 == i {
                weight = weight.wrapping_add(low_i16(rare % total));
            }
            if value < i32::from(weight) {
                let count = if i == 0 {
                    i32::from(data.rare_item_1_max)
                } else {
                    1
                };
                let Ok(u) = usize::try_from(i) else { break };
                if !self.put(host, data.rare_item[u], count, info) {
                    tracing::error!("[item-pouch], put failed; invalid item count");
                }
                return;
            }
            value -= i32::from(weight);
            value = value.max(0);
        }
    }

    /// PDB: `ItemPouch::CheckSelectedReward` (GameDaemon 0x40f290).
    ///
    /// A main reward with no selected items gives `true`. Else the selection must have the assured count, and
    /// each index must be in range, must have the data key, a known item and must not be used two times.
    pub fn check_selected_reward(
        &mut self,
        host: &mut impl ItemPouchHost,
        selected: Option<&SelectedRewardItemIndexInfo<'_>>,
    ) -> bool {
        use crate::item_pouch::reward_slot as s;
        let Some(&Some(key)) = self.rewards.get(s::REWARD) else {
            return true;
        };
        let Some(data) = host.reward_record(key) else {
            return true;
        };
        if data.selected_item[0] == 0 || data.selected_item_assured_count <= 0 {
            return true;
        }
        let Some(selected) = selected.filter(|s| s.count > 0) else {
            tracing::error!("[item-pouch], selected item, check, selected index empty");
            host.alert(PouchAlert::SelectedEmpty);
            return false;
        };
        let assured = i32::from(data.selected_item_assured_count);
        if assured != selected.count {
            tracing::error!("[item-pouch], selected item, check, invalid selected item index count");
            return false;
        }
        let mut used = [false; SELECTED_ITEM_COUNT];
        for i in 0..assured.max(0) {
            let Ok(i) = usize::try_from(i) else { return false };
            let (Some(&index), Some(&want_key)) = (selected.indexs.get(i), selected.data_keys.get(i)) else {
                return false;
            };
            let index_u = usize::try_from(index).unwrap_or(SELECTED_ITEM_COUNT);
            if index < 0 || index_u >= SELECTED_ITEM_COUNT {
                tracing::error!("[item-pouch], selected item, check, invalid selected index");
                host.alert(PouchAlert::SelectedIndexCheck);
                return false;
            }
            if data.selected_item[index_u] == 0 || data.selected_item[index_u] != want_key {
                tracing::error!("[item-pouch], selected item, check, selected item data key mismatch");
                return false;
            }
            if host.item_record(data.selected_item[index_u]).is_none() {
                tracing::error!("[item-pouch], selected item, check, invalid item data");
                return false;
            }
            if used[index_u] {
                tracing::error!("[item-pouch], selected item, check, already used index");
                return false;
            }
            used[index_u] = true;
        }
        true
    }
}

/// LIFT: no PDB name. `static_cast<short>` of an int.
fn low_i16(v: i32) -> i16 {
    i16::from_ne_bytes([v.to_le_bytes()[0], v.to_le_bytes()[1]])
}

/// LIFT: no PDB name. An unsigned short field that gets a signed short.
fn low_u16(v: i16) -> u16 {
    u16::from_ne_bytes(v.to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_pouch::reward_slot as s;

    /// A host with fixed values. A random helper takes the first value of its list. An empty list gives the
    /// low bound (`random_value`), 0 (`random_value2`, `rand_int`) or `prob >= 1` (`try_probability`).
    #[derive(Default)]
    struct Recorder {
        rewards: Vec<(u64, RewardRecord)>,
        items: Vec<(u64, ItemPouchAppearance)>,
        pouches: Vec<(i16, EffectPouchRecord)>,
        random: Vec<i32>,
        random2: Vec<i32>,
        probs: Vec<bool>,
        rand: Vec<i32>,
        test_server: bool,
        drop_control: bool,
        rare_prob: i32,
        renewal: bool,
        calls: Vec<String>,
    }

    /// Gives the first value of the list, or `fallback`.
    fn next(list: &mut Vec<i32>, fallback: i32) -> i32 {
        if list.is_empty() { fallback } else { list.remove(0) }
    }

    impl ItemPouchHost for Recorder {
        fn reward_record(&self, key: u64) -> Option<RewardRecord> {
            self.rewards.iter().find(|(k, _)| *k == key).map(|(_, r)| *r)
        }
        fn item_record(&self, key: u64) -> Option<ItemPouchAppearance> {
            self.items.iter().find(|(k, _)| *k == key).map(|(_, r)| *r)
        }
        fn effect_pouch(&self, pouch_id: i16) -> Option<EffectPouchRecord> {
            self.pouches.iter().find(|(k, _)| *k == pouch_id).map(|(_, r)| *r)
        }
        fn random_value(&mut self, a: i32, b: i32) -> i32 {
            self.calls.push(format!("rv {a} {b}"));
            next(&mut self.random, a)
        }
        fn random_value2(&mut self, max: i32) -> i32 {
            self.calls.push(format!("rv2 {max}"));
            next(&mut self.random2, 0).clamp(0, max.saturating_sub(1))
        }
        fn try_probability(&mut self, prob: i16) -> bool {
            self.calls.push(format!("prob {prob}"));
            if self.probs.is_empty() {
                prob >= 1
            } else {
                self.probs.remove(0)
            }
        }
        fn rand_int(&mut self, range: i32) -> i32 {
            self.calls.push(format!("rand {range}"));
            next(&mut self.rand, 0).clamp(0, range)
        }
        fn test_server_enable(&self) -> bool {
            self.test_server
        }
        fn test_server_item_drop_control_enable(&self) -> bool {
            self.drop_control
        }
        fn test_server_item_drop_control_rare_prob(&self) -> i32 {
            self.rare_prob
        }
        fn apply_item_pouch_renewal(&self) -> bool {
            self.renewal
        }
        fn invoke_effect(&mut self, caster: u64, effect_key: u64) -> i32 {
            self.calls.push(format!("effect {caster:x} {effect_key:x}"));
            0
        }
        fn set_effect_pouch(&mut self, caster: u64, group: i8, pouch_id: i16) {
            self.calls
                .push(format!("set_pouch {caster:x} {group} {pouch_id}"));
        }
        fn alert(&mut self, alert: PouchAlert) {
            self.calls.push(format!("alert {alert:?}"));
        }
    }

    fn item(_key: u64, priority: i16) -> ItemPouchAppearance {
        ItemPouchAppearance {
            pouch_appearance_priority: priority,
            pouch_appearance: u8::try_from(priority & 0xFF).unwrap_or(0),
        }
    }

    fn keys(p: &ItemPouch) -> Vec<(u64, i16)> {
        p.item
            .iter()
            .take(usize::try_from(p.item_count).unwrap_or(0))
            .map(|i| (i.data_key, i.count))
            .collect()
    }

    #[test]
    fn initialize_records() {
        let mut h = Recorder::default();
        h.rewards.push((1, RewardRecord::default()));
        h.rewards.push((5, RewardRecord::default()));
        h.rewards.push((9, RewardRecord::default()));
        let mut p = ItemPouch::new();
        assert!(p.initialize(&h, Some(7), 1, 9, 2, 3, 4, 5, 6));
        assert_eq!(p.owner, Some(7));
        assert_eq!(p.rewards, [Some(1), Some(9), None, None, None, Some(5), None]);
        let mut p = ItemPouch::new();
        assert!(!p.initialize(&h, None, 2, 9, 3, 4, 6, 7, 8));
        assert_eq!(p.rewards, [None; 7]);
        assert_eq!(p.owner, None);
    }

    #[test]
    fn put_raw_and_take() {
        let mut h = Recorder::default();
        let mut p = ItemPouch::new();
        assert!(!p.put_raw(&mut h, 0, 1, 0));
        assert!(!p.put_raw(&mut h, 1, 0, 0));
        assert_eq!(h.calls, ["alert PutInvalid", "alert PutInvalid"]);
        for i in 0..16u64 {
            assert!(p.put_raw(&mut h, i + 1, 5, i8::try_from(i).unwrap()));
        }
        assert!(!p.put_raw(&mut h, 99, 1, 0));
        assert_eq!(h.calls.len(), 2);
        assert_eq!((p.item_count, p.total_item_count), (16, 16));
        assert_eq!(p.item[15].index, 15);
        let mut key = 0u64;
        assert_eq!(p.take(0, 2, Some(&mut key)), 2);
        assert_eq!(key, 1);
        assert_eq!(p.item[0].count, 3);
        assert_eq!(p.take(0, 3, Some(&mut key)), 3);
        assert_eq!(p.item[0].valid, 0);
        assert_eq!(p.item_count, 15);
        assert_eq!(p.take(0, 1, Some(&mut key)), 0);
        assert_eq!(p.take(1, 6, Some(&mut key)), 0);
        assert_eq!(p.take(1, 0, Some(&mut key)), 0);
        assert_eq!(p.take(-1, 1, Some(&mut key)), 0);
        assert_eq!(p.take(16, 1, Some(&mut key)), 0);
        let mut p2 = ItemPouch::new();
        assert_eq!(p2.take(0, 1, None), 0);
    }

    #[test]
    fn put_appearance_and_info() {
        let mut h = Recorder::default();
        h.items.push((10, item(10, 5)));
        h.items.push((20, item(20, 9)));
        h.items.push((30, item(30, 2)));
        let mut p = ItemPouch::new();
        assert!(!p.put(&mut h, 99, 1, 0));
        assert!(p.put(&mut h, 10, 2, 0));
        assert_eq!(
            (
                p.appearance,
                p.max_appearance_prioirty,
                p.item_pouch_additional_info
            ),
            (5, 5, 1)
        );
        assert!(p.put(&mut h, 20, 1, 1));
        assert_eq!((p.appearance, p.max_appearance_prioirty), (9, 9));
        assert_eq!(p.item_pouch_additional_info, 3);
        assert!(p.put(&mut h, 30, 1, 2));
        assert_eq!((p.appearance, p.max_appearance_prioirty), (9, 9));
        assert_eq!(p.item_pouch_additional_info, 7);
        for _ in 0..13 {
            assert!(p.put(&mut h, 10, 1, 0));
        }
        assert!(!p.put(&mut h, 10, 1, 0));
        assert_eq!(p.item_count, 16);
    }

    #[test]
    fn take_effect_pouch() {
        let mut h = Recorder::default();
        h.pouches.push((
            3,
            EffectPouchRecord {
                effect: [100, 0, 200, 300],
                group: 4,
            },
        ));
        let mut p = ItemPouch::new();
        p.pouch_id = 3;
        p.take_effect(&mut h, false, Some(1));
        p.take_effect(&mut h, true, None);
        assert!(h.calls.is_empty());
        p.take_effect(&mut h, true, Some(1));
        assert_eq!(h.calls, ["effect 1 64", "set_pouch 1 4 3"]);
        assert_eq!(p.pouch_id, 0);
        p.pouch_id = 9;
        p.take_effect(&mut h, true, Some(1));
        assert_eq!(p.pouch_id, 0);
        assert_eq!(h.calls.len(), 2);
    }

    /// The record of the plain roll: money (prob 50, x2, 10..20) and two fixed items.
    fn record() -> RewardRecord {
        RewardRecord {
            money_probability: 50,
            money_multiply: 2,
            money_min: 10,
            money_max: 20,
            fixed_item: [100, 200, 0, 0, 0, 0, 0, 0],
            fixed_item_min: [1, 2, 0, 0, 0, 0, 0, 0],
            fixed_item_max: [1, 5, 0, 0, 0, 0, 0, 0],
            ..Default::default()
        }
    }

    fn host_with_record() -> (Recorder, ItemPouch) {
        let mut h = Recorder::default();
        h.rewards.push((1, record()));
        h.items.push((100, item(100, 1)));
        h.items.push((200, item(200, 1)));
        let mut p = ItemPouch::new();
        p.rewards[s::REWARD] = Some(1);
        (h, p)
    }

    #[test]
    fn make_plain_roll() {
        // The low bound of each random range: money 2 * 10, item 100 x1, item 200 x2.
        let (mut h, mut p) = host_with_record();
        p.make(&mut h, 100, false, None);
        assert_eq!(p.money, 20);
        assert_eq!(keys(&p), [(100, 1), (200, 2)]);
        assert_eq!(p.appearance, 1);
        assert_eq!(
            h.calls,
            [
                "prob 50",
                "rv 10 20",
                "rv 1 1",
                "rv 2 5",
                "prob 0",
                "prob 0",
                "rv 0 10000"
            ]
        );
        // The fixed minimum rewards use the minimum count.
        let (mut h, mut p) = host_with_record();
        p.make(&mut h, 100, true, None);
        assert_eq!(keys(&p), [(100, 1), (200, 2)]);
        assert!(!h.calls.iter().any(|c| c == "rv 2 5"));
        // The renewal flag keeps the appearance from the money. (An item record sets it by its priority.)
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = RewardRecord {
            fixed_item: [0; 8],
            ..record()
        };
        h.renewal = true;
        p.make(&mut h, 100, false, None);
        assert_eq!((p.money, p.appearance), (20, 0));
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = RewardRecord {
            fixed_item: [0; 8],
            ..record()
        };
        p.make(&mut h, 100, false, None);
        assert_eq!(p.appearance, 1);
        // A pouch id gives appearance 2 before the roll (a money-only record keeps it).
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = RewardRecord {
            fixed_item: [0; 8],
            ..record()
        };
        h.renewal = true;
        p.pouch_id = 5;
        p.make(&mut h, 100, false, None);
        assert_eq!(p.appearance, 2);
    }

    #[test]
    fn make_revised_ratio() {
        // Ratio 50: the money is 2 * 10 * 50 / 100 = 10. Each block needs a probability pass.
        let (mut h, mut p) = host_with_record();
        h.random = vec![20];
        p.make(&mut h, 50, true, None);
        assert_eq!(p.money, 20);
        assert_eq!(p.item_count, 2);
        assert_eq!(
            h.calls,
            [
                "prob 50",
                "rv 10 20",
                "prob 50",
                "prob 50",
                "prob 50",
                "prob 50",
                "prob 0",
                "prob 50",
                "prob 0",
                "rv 0 10000"
            ]
        );
        // The fixed items fail the ratio pass (the second probability).
        let (mut h, mut p) = host_with_record();
        h.probs = vec![true, false];
        p.make(&mut h, 50, true, None);
        assert_eq!(p.item_count, 0);
        assert_eq!(p.money, 10);
    }

    #[test]
    fn make_all_records_and_additional_info() {
        let mut h = Recorder::default();
        for k in 1..=7u64 {
            h.rewards.push((k, record()));
        }
        h.items.push((100, item(100, 1)));
        h.items.push((200, item(200, 1)));
        let mut p = ItemPouch::new();
        p.rewards = [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)];
        p.make(&mut h, 100, false, None);
        assert_eq!(p.money, 7 * 20);
        assert_eq!(p.item_count, 14);
        // The additional rewards 4 and 5 use info 1: the bit 1 of the pouch info. The others use bit 0.
        assert_eq!(p.item_pouch_additional_info, 3);
        // A missing record slot makes no roll.
        let (mut h, mut p) = host_with_record();
        p.rewards[s::ADDITIONAL_REWARD5] = Some(1);
        p.make(&mut h, 100, true, None);
        assert_eq!(p.money, 40);
    }

    #[test]
    fn make_groups_1_2_and_3() {
        let (mut h, mut p) = host_with_record();
        let mut r = record();
        r.money_probability = 0;
        r.fixed_item = [0; 8];
        r.group_1_2_probability = 100;
        r.group_1_2_total_prob_weight = 10;
        r.group_1_prob_weight = 5;
        r.group_1_item = [1000, 1001, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_1_assured_count = 2;
        r.group_1_item_total_count = 2;
        r.group_2_prob_weight = 5;
        r.group_2_item = [2000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_2_assured_count = 1;
        r.group_3_probability = 100;
        r.group_3_item_total_prob_weight = 3;
        r.group_3_item = [
            3000, 3001, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        r.group_3_item_prob_weight = [
            1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        r.group_3_item_total_count = 2;
        h.rewards[0].1 = r;
        for k in [1000u64, 1001, 2000, 3001] {
            h.items.push((k, item(k, 1)));
        }
        // Group 1 (value 0 < 5): two assured items. The second look re-rolls index 0 (selected) to index 1.
        // Group 3: value 1 skips weight 1 and is below weight 2: item 1.
        h.random = vec![0, 0, 0, 0, 1, 0, 1, 5];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(1000, 1), (1001, 1), (3001, 1)]);
        assert_eq!(p.dice_result, 1);
        // Group 2 (value 5 >= 5): one assured item.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = r;
        h.items.push((2000, item(2000, 1)));
        h.random = vec![0, 5, 0, 0, 0, 0, 5];
        p.make(&mut h, 100, false, None);
        assert_eq!(p.item[0].data_key, 2000);
        // The group probability fails: no item, and no random draw for the group value.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = r;
        h.random = vec![0, 100, 0, 100, 0];
        p.make(&mut h, 100, false, None);
        assert_eq!(p.item_count, 0);
        // The drop control sets each weight to 1 and the group 3 weight to the item count.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = r;
        for k in [1000u64, 1001, 3000] {
            h.items.push((k, item(k, 1)));
        }
        h.test_server = true;
        h.drop_control = true;
        h.random = vec![0, 0, 0, 0, 1, 0, 0, 0];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(1000, 1), (1001, 1), (3000, 1)]);
        // The test server flag off keeps the drop control off.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = r;
        h.drop_control = true;
        h.random = vec![0, 0, 0, 0, 1, 0, 1, 0];
        p.make(&mut h, 100, false, None);
        assert_eq!(p.dice_result, 1);
    }

    #[test]
    fn make_groups_4_5_and_rare() {
        let (mut h, mut p) = host_with_record();
        let mut r = record();
        r.money_probability = 0;
        r.fixed_item = [0; 8];
        r.group_4_probability = 100;
        r.group_4_item = [4000, 4001, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_4_selected_count = 2;
        r.group_4_item_min = [100, 250, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_4_item_max = [200, 250, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_4_item_total_count = 2;
        r.group_5_probability = 100;
        r.group_5_item = [5000, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_5_selected_count = 1;
        r.group_5_item_min = [999, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_5_item_max = [999, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.group_5_item_total_count = 1;
        r.rare_item = [6000, 6001, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.rare_item_prob_weight = [10, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.rare_item_total_count = 2;
        r.rare_item_1_min = 1;
        r.rare_item_1_max = 3;
        h.rewards[0].1 = r;
        for k in [4000u64, 4001, 5000, 6001] {
            h.items.push((k, item(k, 1)));
        }
        // Group 4: item 0 gets value 150 (count 1 + the 50 percent pass = 2), item 1 gets value 250
        // (count 2, the 50 percent pass fails). Group 5: value 999 (count 9, the 99 percent pass fails).
        // Rare: value 15 is below the second weight: item 1, count 1.
        h.probs = vec![false, true, true, false, true, false];
        h.random = vec![15];
        h.random2 = vec![0, 1, 0];
        h.rand = vec![50, 0, 0];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(4000, 2), (4001, 2), (5000, 9), (6001, 1)]);
        assert_eq!(
            h.calls,
            [
                "prob 0",
                "prob 100",
                "rv2 10",
                "rand 100",
                "prob 50",
                "rv2 10",
                "rand 0",
                "prob 50",
                "prob 100",
                "rv2 10",
                "rand 0",
                "prob 99",
                "rv 0 10000",
            ]
        );
        // Rare item 0: the count is random in 1..=3.
        let (mut h, mut p) = host_with_record();
        let mut rare = record();
        rare.money_probability = 0;
        rare.fixed_item = [0; 8];
        rare.rare_item = [6000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        rare.rare_item_prob_weight = [10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        rare.rare_item_total_count = 1;
        rare.rare_item_1_min = 1;
        rare.rare_item_1_max = 3;
        h.rewards[0].1 = rare;
        h.items.push((6000, item(6000, 1)));
        h.random = vec![5, 2];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(6000, 2)]);
        // A revised ratio scales the rare value: 100 * 15 / 50 = 30 is above the weight 10.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = rare;
        h.random = vec![15];
        p.make(&mut h, 50, false, None);
        assert_eq!(p.item_count, 0);
        assert!(h.calls.contains(&"rv 0 10000".to_owned()));
    }

    #[test]
    fn make_test_server_rare() {
        let (mut h, mut p) = host_with_record();
        let mut r = record();
        r.money_probability = 0;
        r.fixed_item = [0; 8];
        r.rare_item = [6000, 6001, 6002, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        r.rare_item_total_count = 3;
        r.rare_item_1_max = 4;
        h.rewards[0].1 = r;
        h.items.push((6000, item(6000, 1)));
        h.items.push((6002, item(6002, 1)));
        h.test_server = true;
        h.drop_control = true;
        h.rare_prob = 75;
        // Total weight 7500: 2500 each. Value 100 < 2500: item 0 with count 4.
        h.random = vec![100];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(6000, 4)]);
        // Value 6000: 3500 after item 0, 1000 after item 1, below item 2.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = r;
        h.items.push((6002, item(6002, 1)));
        h.test_server = true;
        h.drop_control = true;
        h.rare_prob = 75;
        h.random = vec![6000];
        p.make(&mut h, 100, false, None);
        assert_eq!(keys(&p), [(6002, 1)]);
    }

    /// A 64-entry array with the values at the start.
    fn arr64<T: Copy + Default>(vals: &[T]) -> [T; 64] {
        let mut a = [T::default(); 64];
        for (i, v) in vals.iter().enumerate() {
            a[i] = *v;
        }
        a
    }

    /// The record of the selected item tests.
    fn selected_record() -> RewardRecord {
        let mut r = record();
        r.money_probability = 0;
        r.fixed_item = [0; 8];
        r.selected_item = arr64(&[7000, 7001]);
        r.selected_item_count = arr64(&[3, 4]);
        r.selected_item_assured_count = 2;
        r
    }

    #[test]
    fn make_selected_items() {
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        h.items.push((7001, item(7001, 1)));
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 7001],
        };
        p.make(&mut h, 100, false, Some(&info));
        assert_eq!(keys(&p), [(7000, 3), (7001, 4)]);
        // A count mismatch gives the alert and stops.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        let bad = SelectedRewardItemIndexInfo {
            count: 1,
            indexs: &[0],
            data_keys: &[7000],
        };
        p.make(&mut h, 100, false, Some(&bad));
        assert_eq!(h.calls.last(), Some(&"alert SelectedCountMake".to_owned()));
        assert_eq!(p.item_count, 0);
        // An index out of range gives the alert; the next index still goes in.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7001, item(7001, 1)));
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[64, 1],
            data_keys: &[7000, 7001],
        };
        p.make(&mut h, 100, false, Some(&info));
        assert!(h.calls.contains(&"alert SelectedIndexMake(64)".to_owned()));
        assert_eq!(keys(&p), [(7001, 4)]);
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[-1, 1],
            data_keys: &[7000, 7001],
        };
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7001, item(7001, 1)));
        p.make(&mut h, 100, false, Some(&info));
        assert!(h.calls.contains(&"alert SelectedIndexMake(-1)".to_owned()));
        // A key mismatch skips the item with no alert.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        h.items.push((7001, item(7001, 1)));
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 9],
        };
        p.make(&mut h, 100, false, Some(&info));
        assert_eq!(keys(&p), [(7000, 3)]);
        assert!(h.calls.iter().all(|c| !c.starts_with("alert")));
        // A put that fails (no item record) gives the alert.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 7001],
        };
        p.make(&mut h, 100, false, Some(&info));
        assert!(h.calls.contains(&"alert SelectedPutMake".to_owned()));
        assert_eq!(keys(&p), [(7000, 3)]);
        // No selection info: nothing. The additional rewards never get the selection.
        let (mut h, mut p) = host_with_record();
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        h.items.push((7001, item(7001, 1)));
        p.make(&mut h, 100, false, None);
        assert_eq!(p.item_count, 0);
        p.rewards[s::ADDITIONAL_REWARD] = Some(1);
        let info = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 7001],
        };
        p.make(&mut h, 100, false, Some(&info));
        assert_eq!(keys(&p), [(7000, 3), (7001, 4)]);
    }

    #[test]
    fn check_selected_reward_branches() {
        let (mut h, mut p) = host_with_record();
        assert!(p.check_selected_reward(&mut h, None));
        h.rewards[0].1 = selected_record();
        h.items.push((7000, item(7000, 1)));
        h.items.push((7001, item(7001, 1)));
        let good = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 7001],
        };
        assert!(p.check_selected_reward(&mut h, Some(&good)));
        // No selection, or a count 0: the empty alert and false.
        assert!(!p.check_selected_reward(&mut h, None));
        let empty = SelectedRewardItemIndexInfo {
            count: 0,
            indexs: &[],
            data_keys: &[],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&empty)));
        assert_eq!(h.calls, ["alert SelectedEmpty", "alert SelectedEmpty"]);
        // A count mismatch: false with no alert.
        let one = SelectedRewardItemIndexInfo {
            count: 1,
            indexs: &[0],
            data_keys: &[7000],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&one)));
        assert_eq!(h.calls.len(), 2);
        // An index out of range: false and alert.
        let bad_index = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[64, 1],
            data_keys: &[7000, 7001],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&bad_index)));
        let neg = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[-1, 1],
            data_keys: &[7000, 7001],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&neg)));
        assert_eq!(h.calls.len(), 4);
        // A key mismatch, an unknown item and a used index give false with no alert.
        let mismatch = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 1],
            data_keys: &[7000, 9],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&mismatch)));
        h.items.clear();
        assert!(!p.check_selected_reward(&mut h, Some(&good)));
        h.items.push((7000, item(7000, 1)));
        h.items.push((7001, item(7001, 1)));
        let used = SelectedRewardItemIndexInfo {
            count: 2,
            indexs: &[0, 0],
            data_keys: &[7000, 7000],
        };
        assert!(!p.check_selected_reward(&mut h, Some(&used)));
        assert_eq!(h.calls.len(), 4);
        // No main reward: true.
        let mut p3 = ItemPouch::new();
        assert!(p3.check_selected_reward(&mut h, None));
    }
}
