//! `Effect.cpp` (lift file `effect_cpp_2.cpp`): the detach, find and clear functions of `EffectContainer`.
//!
//! LIFT: the container calls `PassiveEffect::getEventType`, `PassiveEffect::detached`, the reference count and
//! the schedule of the owner. Those are not ported. [`EffectContainerHost`] is the seam. A test host records
//! each call.
//!
//! LIFT: a `PassiveEffect *` is an [`EffectHandle`] (an index in `EffectContainer::effects`). The port has no
//! pointer identity problem: a released effect is `None` in the arena.

/// LIFT: `EffectContainer::DetachOptions` bits (effect_cpp_2.cpp).
pub mod detach_option {
    /// LIFT: `DETACH_OPTION_CACHE_DELETE`.
    pub const CACHE_DELETE: i32 = 1;
    /// LIFT: `DETACH_OPTION_IGNORE_DETACH_EFFECT`.
    pub const IGNORE_DETACH_EFFECT: i32 = 2;
    /// LIFT: `DETACH_OPTION_IGNORE_DONOTDETACHBY_RULE_DISPEL`.
    pub const IGNORE_DONOTDETACHBY_RULE_DISPEL: i32 = 4;
    /// LIFT: `DETACH_OPTION_BY_EXCEPT_EXPLODE`.
    pub const BY_EXCEPT_EXPLODE: i32 = 8;
}

/// LIFT: the `DetachReason` values that the container uses (effect_cpp_2.cpp).
pub mod detach_reason {
    /// LIFT: `DETACHREASON_DETACH_BY_RULE`.
    pub const DETACH_BY_RULE: i32 = 1;
    /// LIFT: `DETACHREASON_DETACH_BY_SOURCE`.
    pub const DETACH_BY_SOURCE: i32 = 2;
    /// LIFT: `DETACHREASON_DISPELED`.
    pub const DISPELED: i32 = 3;
    /// LIFT: `DETACHREASON_DETACH_BY_SYSTEM`.
    pub const DETACH_BY_SYSTEM: i32 = 7;
}

/// LIFT: the `EffectSlot` values that the container uses (effect_cpp_2.cpp).
pub mod effect_slot {
    /// LIFT: `SLOT_NONE`.
    pub const SLOT_NONE: i32 = -1;
    /// LIFT: `SLOT_BUFF`.
    pub const SLOT_BUFF: i32 = 0;
    /// LIFT: `SLOT_DEBUFF`.
    pub const SLOT_DEBUFF: i32 = 1;
    /// LIFT: `SLOT_DYNAMIC`.
    pub const SLOT_DYNAMIC: i32 = 2;
    /// LIFT: `SLOT_GEO`.
    pub const SLOT_GEO: i32 = 3;
    /// LIFT: the binding skill step slot.
    pub const SLOT_BINDING_SKILL_STEP: i32 = 10;
    /// LIFT: the faction score slot.
    pub const SLOT_FACTION_SCORE: i32 = 13;
    /// LIFT: `SLOT_SOUL_MASK`.
    pub const SLOT_SOUL_MASK: i32 = 14;
    /// LIFT: `SLOT_STATIC_COUNT_EFFECT`.
    pub const SLOT_STATIC_COUNT_EFFECT: i32 = 18;
}

/// LIFT: `EffectContainer::DETACH_SLOT_COUNT`.
pub const DETACH_SLOT_COUNT: usize = 4;
/// LIFT: `EffectContainer::SLOT_COUNT`.
pub const SLOT_COUNT: usize = 19;
/// LIFT: the `EffectEventType` value that means "no event" (the count of the enum).
pub const EFFECT_EVENT_TYPE_NONE: i32 = 20;
/// LIFT: the number of event lists (`EffectContainer::eventList`).
pub const EVENT_TYPE_COUNT: usize = 20;
/// LIFT: `GamedConfig::_effectReleaseType` value that keeps the effect in the detached list.
pub const EFFECT_RELEASE_TYPE_DELAYED: i32 = 2;
/// LIFT: the schedule interval of the detached list, in ms (`SetScheduleInterval(10000)` in `Detach`).
pub const DETACHED_SCHEDULE_INTERVAL_MS: i64 = 10_000;
/// LIFT: `EFFECT_RECORD_SUB_NONE`.
pub const EFFECT_RECORD_SUB_NONE: i16 = 0;

/// PDB: `Data::EffectRecord` (the fields that the container reads, lift `EffectRecordView`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectRecordView {
    /// PDB: `DrEl::subtype` (+0x02).
    pub subtype: i16,
    /// PDB: `Data::EffectRecord::Key::key` (+0x08).
    pub key: u64,
    /// PDB: `Data::EffectRecord::level` (+0x18).
    pub level: i16,
    /// PDB: `Data::EffectRecord::binding_skill_step_type` (+0x39).
    pub binding_skill_step_type: i8,
    /// PDB: `Data::EffectRecord::attribute_value` (+0x50).
    pub attribute_value: u64,
    /// PDB: `Data::EffectRecord::attribute_value_2` (+0x58).
    pub attribute_value_2: u64,
    /// PDB: `Data::EffectRecord::attribute_value_3` (+0x60).
    pub attribute_value_3: u64,
    /// PDB: `Data::EffectRecord::detach_slot` (+0xA7, 4 bytes).
    pub detach_slot: [i8; DETACH_SLOT_COUNT],
    /// PDB: `Data::EffectRecord::faction_score_min` (+0xB8).
    pub faction_score_min: i32,
    /// PDB: `Data::EffectRecord::faction_score_max` (+0xBC).
    pub faction_score_max: i32,
    /// PDB: `Data::EffectRecord::leave_zone_detach` (+0xC0).
    pub leave_zone_detach: bool,
    /// PDB: `Data::EffectRecord::not_dead_to_exhaustion_detach` (+0xC1).
    pub not_dead_to_exhaustion_detach: bool,
    /// PDB: `Data::EffectRecord::do_not_detach_by_rule_dispel` (+0xC3).
    pub do_not_detach_by_rule_dispel: bool,
}

/// PDB: `EffectProperty::__default__` (the fields that the container reads).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectDefaultProp {
    /// PDB: `EffectProperty::__default__::data_id`.
    pub data_id: u32,
}

/// LIFT: a `PassiveEffect *`. The index of the effect in `EffectContainer::effects`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EffectHandle(pub usize);

/// PDB: `PassiveEffect` (the fields that the container reads).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassiveEffectEntry {
    /// PDB: `Effect::data`. `None` is a null record pointer.
    pub data: Option<EffectRecordView>,
    /// PDB: `PassiveEffect::effectSlot`.
    pub effect_slot: i32,
    /// PDB: `PassiveEffect::_slotIndex`.
    pub slot_index: i32,
    /// PDB: `PassiveEffect::groupId`.
    pub group_id: u32,
    /// PDB: `PassiveEffect::_prop.Default`.
    pub prop_default: EffectDefaultProp,
    /// PDB: `PassiveEffect::broadcastEnable`.
    pub broadcast_enable: bool,
}

/// PDB: `EffectSlotList`. The effects of one slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectSlotList {
    /// PDB: `EffectSlotList::capacity`.
    pub capacity: usize,
    /// PDB: `EffectSlotList::count`.
    pub count: i32,
    /// PDB: `EffectSlotList::effects`. `None` is a null pointer.
    pub effects: Vec<Option<EffectHandle>>,
}

impl EffectSlotList {
    /// LIFT: no PDB name. A list with `capacity` empty slots.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            count: 0,
            effects: vec![None; capacity],
        }
    }
}

/// PDB: `EffectNode` of one `EffectList` of `EffectContainer::eventList`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectEventNode {
    /// PDB: `EffectNode::effectData`.
    pub effect_data: Option<EffectHandle>,
    /// PDB: `EffectNode::deleteReserved`.
    pub delete_reserved: bool,
}

/// The calls of the container on the seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectContainerCall {
    /// `PassiveEffect::detached(detachReason, ignoreDetachEffect, byExceptExplode)`.
    Detached {
        /// The effect.
        effect: EffectHandle,
        /// The detach reason.
        reason: i32,
        /// The ignore-detach-effect option.
        ignore_detach_effect: bool,
        /// The by-except-explode option.
        by_except_explode: bool,
    },
    /// `sendDeleteCache(effect)`.
    DeleteCache {
        /// The effect.
        effect: EffectHandle,
    },
    /// `effect->removeReferenceCount(EFFECT_H_FILE, 240)`.
    Release {
        /// The effect.
        effect: EffectHandle,
    },
    /// `SetScheduleInterval(ms)`.
    SetScheduleInterval {
        /// The interval in ms.
        ms: i64,
    },
    /// `AlertSender::Write` of one crash line.
    Alert,
}

/// The seam of the container.
pub trait EffectContainerHost {
    /// `GamedConfig::_checkSOLifecycleWithPc`.
    fn check_so_lifecycle_with_pc(&self) -> bool;
    /// `GamedConfig::_effectReleaseType`.
    fn effect_release_type(&self) -> i32;
    /// `RuleConfig::_printEffectLog`.
    fn print_effect_log(&self) -> bool;
    /// `PassiveEffect::getEventType(detachSlotType)`.
    fn get_event_type(&self, effect: &PassiveEffectEntry, detach_slot_type: i8) -> i32;
    /// Does one call.
    fn call(&mut self, call: EffectContainerCall);
}

/// PDB: `EffectContainer`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectContainer {
    /// PDB: `EffectContainer::ownerId`.
    pub owner_id: u64,
    /// PDB: `EffectContainer::leaved`.
    pub leaved: bool,
    /// PDB: `EffectContainer::leaveZoneDetachCnt`.
    pub leave_zone_detach_cnt: i16,
    /// PDB: `EffectContainer::ownerEffectSlot` (`GetEffectSlotList`): one list for each slot 0 to 18.
    /// `None` is a slot that the owner type does not have (`GetEffectSlotList` gives null).
    pub slots: Vec<Option<EffectSlotList>>,
    /// LIFT: the arena of the passive effects of the owner. An index is an [`EffectHandle`].
    pub effects: Vec<Option<PassiveEffectEntry>>,
    /// PDB: `EffectContainer::eventList`.
    pub event_list: Vec<Vec<EffectEventNode>>,
    /// PDB: `EffectContainer::detachedList`.
    pub detached_list: Vec<EffectHandle>,
}

impl EffectContainer {
    /// LIFT: no PDB name. A container with `slots.len()` slot lists, an empty event list and no effect.
    pub fn new(owner_id: u64, slots: Vec<Option<EffectSlotList>>) -> Self {
        Self {
            owner_id,
            slots,
            event_list: vec![Vec::new(); EVENT_TYPE_COUNT],
            ..Default::default()
        }
    }

    /// `GetEffectSlotList(slot)`: the list of a valid slot.
    pub fn slot_list(&mut self, slot: i32) -> Option<&mut EffectSlotList> {
        let index = usize::try_from(slot).ok()?;
        self.slots.get_mut(index)?.as_mut()
    }

    /// LIFT: no PDB name. The capacity of the list of a valid slot.
    fn slot_capacity(&self, slot: i32) -> Option<usize> {
        self.slot_list_ref(slot).map(|l| l.capacity)
    }

    /// LIFT: no PDB name. The effect at index `i` of the list of a valid slot.
    fn slot_handle(&self, slot: i32, i: usize) -> Option<EffectHandle> {
        self.slot_list_ref(slot)?.effects.get(i).copied().flatten()
    }

    fn slot_list_ref(&self, slot: i32) -> Option<&EffectSlotList> {
        let index = usize::try_from(slot).ok()?;
        self.slots.get(index)?.as_ref()
    }

    /// LIFT: no PDB name (`Attach` is not ported). Adds an effect to the arena and to the end of the free
    /// slots of its slot list. Gives the handle.
    pub fn attach(&mut self, mut effect: PassiveEffectEntry) -> Option<EffectHandle> {
        let slot = effect.effect_slot;
        let index = self
            .slot_list_ref(effect.effect_slot)?
            .effects
            .iter()
            .position(|e| e.is_none())?;
        let free = self.effects.iter().position(|e| e.is_none());
        let handle = match free {
            Some(i) => {
                effect.slot_index = i32::try_from(index).unwrap_or(i32::MAX);
                self.effects[i] = Some(effect);
                EffectHandle(i)
            }
            None => {
                effect.slot_index = i32::try_from(index).unwrap_or(i32::MAX);
                self.effects.push(Some(effect));
                EffectHandle(self.effects.len() - 1)
            }
        };
        self.slot_list(slot)?.effects.as_mut_slice()[index] = Some(handle);
        if let Some(l) = self.slot_list(slot) {
            l.count += 1;
        }
        Some(handle)
    }

    /// The entry of a handle, or `None` when the effect is released or unknown.
    pub fn effect(&self, handle: EffectHandle) -> Option<&PassiveEffectEntry> {
        self.effects.get(handle.0).and_then(|e| e.as_ref())
    }

    /// PDB: `EffectContainer::Detach` (GameDaemon 0x5ab430).
    ///
    /// Removes the effect from its slot, reserves its event nodes, calls `detached`, and then releases the
    /// effect or puts it in the detached list.
    pub fn detach(
        &mut self,
        host: &mut impl EffectContainerHost,
        effect: EffectHandle,
        detach_reason: i32,
        option: i32,
    ) -> bool {
        let cache_delete = option & detach_option::CACHE_DELETE != 0;
        let ignore_detach_effect = option & detach_option::IGNORE_DETACH_EFFECT != 0;
        let ignore_do_not_detach = option & detach_option::IGNORE_DONOTDETACHBY_RULE_DISPEL != 0;
        let by_except_explode = option & detach_option::BY_EXCEPT_EXPLODE != 0;
        if self.leaved
            && host.check_so_lifecycle_with_pc()
            && (!ignore_detach_effect || detach_reason != detach_reason::DETACH_BY_SYSTEM)
        {
            tracing::error!("== CRASH == [effect container], detach failed; owner is leaved");
            host.call(EffectContainerCall::Alert);
            return false;
        }
        // BUG(fixed): 0x5ab430: the C++ reads `data`, `effectSlot` and `_slotIndex` of a null or released
        // effect and stops the daemon. Fix: return false. Client sees: same (no output before the fault).
        let Some(&entry) = self.effect(effect) else {
            return false;
        };
        if let Some(data) = entry.data
            && data.do_not_detach_by_rule_dispel
            && !ignore_do_not_detach
            && matches!(
                detach_reason,
                detach_reason::DETACH_BY_RULE | detach_reason::DISPELED
            )
        {
            return false;
        }
        let Some(list) = self.slot_list(entry.effect_slot) else {
            tracing::error!("== CRASH == [effect container], detach failed; invalid slot");
            host.call(EffectContainerCall::Alert);
            return false;
        };
        let index = usize::try_from(entry.slot_index).unwrap_or(usize::MAX);
        if entry.slot_index < 0 || index >= list.capacity {
            tracing::error!("== CRASH == [effect container], detach failed; invalid slotIndex");
            host.call(EffectContainerCall::Alert);
            return false;
        }
        if list.effects.get(index).copied().flatten() != Some(effect) {
            tracing::error!("[effect container], detach failed; effect is invalid");
            return false;
        }
        list.effects[index] = None;
        list.count -= 1;
        // BUG(fixed): 0x5ab430: the C++ reads `detach_slot` of a null record and stops the daemon. Fix:
        // skip the event loop. Client sees: same (no output before the fault).
        if let Some(data) = entry.data {
            for slot_type in data.detach_slot {
                let event_type = host.get_event_type(&entry, slot_type);
                if event_type == EFFECT_EVENT_TYPE_NONE {
                    continue;
                }
                if let Ok(i) = usize::try_from(event_type)
                    && let Some(nodes) = self.event_list.get_mut(i)
                {
                    for node in nodes.iter_mut() {
                        if node.effect_data == Some(effect) {
                            node.delete_reserved = true;
                            node.effect_data = None;
                            break;
                        }
                    }
                }
            }
        }
        if cache_delete {
            host.call(EffectContainerCall::DeleteCache { effect });
        }
        host.call(EffectContainerCall::Detached {
            effect,
            reason: detach_reason,
            ignore_detach_effect,
            by_except_explode,
        });
        if entry.data.is_some_and(|d| d.leave_zone_detach)
            && matches!(
                entry.effect_slot,
                effect_slot::SLOT_BUFF
                    | effect_slot::SLOT_DEBUFF
                    | effect_slot::SLOT_STATIC_COUNT_EFFECT
                    | effect_slot::SLOT_SOUL_MASK
            )
        {
            // PARITY: the C++ keeps the difference in an int, then cuts it to a short.
            let cnt = self.leave_zone_detach_cnt.wrapping_sub(1).max(0);
            self.leave_zone_detach_cnt = cnt;
        }
        if host.effect_release_type() == EFFECT_RELEASE_TYPE_DELAYED {
            self.detached_list.push(effect);
            if !self.leaved {
                host.call(EffectContainerCall::SetScheduleInterval {
                    ms: DETACHED_SCHEDULE_INTERVAL_MS,
                });
            }
        } else {
            host.call(EffectContainerCall::Release { effect });
            if let Some(e) = self.effects.get_mut(effect.0) {
                *e = None;
            }
        }
        true
    }

    /// The "owner is leaved" test that the detach-by functions share. `true` = return false.
    fn leaved_fail(&self, host: &mut impl EffectContainerHost) -> bool {
        if self.leaved && host.check_so_lifecycle_with_pc() {
            host.call(EffectContainerCall::Alert);
            true
        } else {
            false
        }
    }

    /// The list of a slot, or the invalid-slot alert.
    fn list_or_alert(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
    ) -> Option<&mut EffectSlotList> {
        match self.slot_list(slot) {
            Some(list) => Some(list),
            None => {
                tracing::error!("== CRASH == [effect container], invalid slot");
                host.call(EffectContainerCall::Alert);
                None
            }
        }
    }

    /// The loop of `DetachByGroupId` and `DetachByDataId`: detach each effect of the slot that matches.
    fn detach_in_slot(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
        matches: impl Fn(&PassiveEffectEntry) -> bool,
        reason: i32,
    ) -> bool {
        if self.list_or_alert(host, slot).is_none() {
            return false;
        }
        let cap = self.slot_capacity(slot).unwrap_or(0);
        let mut result = false;
        for i in 0..cap {
            let Some(handle) = self.slot_handle(slot, i) else {
                continue;
            };
            let Some(entry) = self.effect(handle) else {
                continue;
            };
            if matches(entry) {
                self.detach(host, handle, reason, 3);
                result = true;
            }
        }
        result
    }

    /// PDB: `EffectContainer::DetachByGroupId` (GameDaemon 0x5ab7a0).
    ///
    /// LIFT: the 2019 build ignores `detachReason` and passes `DETACHREASON_DETACH_BY_SOURCE` (2) and
    /// option 3.
    pub fn detach_by_group_id(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
        group_id: u32,
        _detach_reason: i32,
    ) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], detachByGroupId failed owner is leaved");
            return false;
        }
        self.detach_in_slot(
            host,
            slot,
            |e| e.group_id == group_id,
            detach_reason::DETACH_BY_SOURCE,
        )
    }

    /// PDB: `EffectContainer::DetachByDataId` (GameDaemon 0x5ab910).
    pub fn detach_by_data_id(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
        data_id: u32,
        detach_reason: i32,
    ) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], EffectContainer::DetachByDataId; failed");
            return false;
        }
        self.detach_in_slot(host, slot, |e| e.prop_default.data_id == data_id, detach_reason)
    }

    /// PDB: `EffectContainer::DetachByAttributeValue` (GameDaemon 0x5aba90).
    ///
    /// The search slots are 0 and 1. An effect with a record matches when one of its three attribute values
    /// has a bit of the argument. `dispel_count` > 0 stops after that many effects.
    // ❓ PDB static local SEARCH_SLOT (rva 0xCEBBE0): the values 0 and 1 are an assumption of the lift.
    #[allow(clippy::too_many_arguments, reason = "the PDB function has 8 parameters")]
    pub fn detach_by_attribute_value(
        &mut self,
        host: &mut impl EffectContainerHost,
        _slot: i32,
        attribute_value_1: u64,
        attribute_value_2: u64,
        attribute_value_3: u64,
        dispel_count: i8,
        ignore_do_not_detach: bool,
    ) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], detachByAttributeValue failed; owner is leaved");
            return false;
        }
        const SEARCH_SLOT: [i32; 2] = [effect_slot::SLOT_BUFF, effect_slot::SLOT_DEBUFF];
        let option = detach_option::CACHE_DELETE
            | if ignore_do_not_detach {
                detach_option::IGNORE_DONOTDETACHBY_RULE_DISPEL
            } else {
                0
            };
        let mut result = false;
        let mut detach_count: i32 = 0;
        for &slot in &SEARCH_SLOT {
            let Some(cap) = self.slot_capacity(slot) else {
                continue;
            };
            for i in 0..cap {
                let Some(handle) = self.slot_handle(slot, i) else {
                    continue;
                };
                let Some(entry) = self.effect(handle) else {
                    continue;
                };
                let hit = entry.data.is_some_and(|d| {
                    (attribute_value_1 & d.attribute_value) != 0
                        || (attribute_value_2 & d.attribute_value_2) != 0
                        || (attribute_value_3 & d.attribute_value_3) != 0
                });
                if hit {
                    self.detach(host, handle, detach_reason::DISPELED, option);
                    result = true;
                    detach_count += 1;
                }
                if dispel_count > 0 && detach_count >= i32::from(dispel_count) {
                    return result;
                }
            }
        }
        result
    }

    /// PDB: `EffectContainer::DetachByType` (GameDaemon 0x5abf80).
    pub fn detach_by_type(
        &mut self,
        host: &mut impl EffectContainerHost,
        effect_type: i16,
        detach_reason: i32,
        dispel_level: i16,
        dispel_key: i64,
        ignore_do_not_detach: bool,
    ) -> bool {
        if effect_type == EFFECT_RECORD_SUB_NONE {
            return false;
        }
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], detachByType failed; owner is leaved");
            return false;
        }
        let option = detach_option::CACHE_DELETE
            | if ignore_do_not_detach {
                detach_option::IGNORE_DONOTDETACHBY_RULE_DISPEL
            } else {
                0
            };
        if let Some(effect) = self.find(host, effect_type) {
            // LIFT: the C++ reads the record of the effect without a null test.
            let Some(entry) = self.effect(effect) else {
                return false;
            };
            let key = entry.data.map_or(0, |d| d.key);
            let level = entry.data.map_or(0, |d| d.level);
            if dispel_key > 0 {
                if key == u64::try_from(dispel_key).unwrap_or(u64::MAX) {
                    self.detach(host, effect, detach_reason, option);
                    return true;
                }
            } else if dispel_level <= 0 || level <= dispel_level {
                self.detach(host, effect, detach_reason, option);
                return true;
            }
        }
        false
    }

    /// PDB: `EffectContainer::DetachAll` (GameDaemon 0x5ac0a0).
    pub fn detach_all(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
        detach_reason: i32,
        option: i32,
    ) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], detachAll failed; owner is leaved");
            return false;
        }
        let Some(cap) = self.list_or_alert(host, slot).map(|l| l.capacity) else {
            return false;
        };
        let mut result = false;
        for i in 0..cap {
            let Some(handle) = self.slot_handle(slot, i) else {
                continue;
            };
            self.detach(host, handle, detach_reason, option);
            result = true;
        }
        result
    }

    /// PDB: `EffectContainer::DetachBindingSkillStep` (GameDaemon 0x5ac200).
    pub fn detach_binding_skill_step(&mut self, host: &mut impl EffectContainerHost, finish: bool) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], detachBindingSkillStep failed; owner is leaved");
            return false;
        }
        let slot = effect_slot::SLOT_BINDING_SKILL_STEP;
        let Some(cap) = self.list_or_alert(host, slot).map(|l| l.capacity) else {
            return false;
        };
        let mut result = false;
        for i in 0..cap {
            let Some(handle) = self.slot_handle(slot, i) else {
                continue;
            };
            let Some(entry) = self.effect(handle) else {
                continue;
            };
            // LIFT: the C++ reads the record of the effect without a null test. Type 1 is the step that
            // stays until `finish`.
            let stays = entry.data.is_some_and(|d| d.binding_skill_step_type == 1);
            if !stays || finish {
                self.detach(
                    host,
                    handle,
                    detach_reason::DETACH_BY_RULE,
                    detach_option::CACHE_DELETE,
                );
                result = true;
            }
        }
        result
    }

    /// PDB: `EffectContainer::DetachFactionScore` (GameDaemon 0x5ac380).
    ///
    /// An effect of the faction score slot detaches when the score is out of its range.
    // BUG: 0x5ac380: the crash log format has `owner-id` first, but the 2019 build passes `this` first.
    // Kept for log parity (the log has no client effect).
    pub fn detach_faction_score(&mut self, host: &mut impl EffectContainerHost, faction_score: i32) -> bool {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], DetachFactionScore failed; owner is leaved");
            return false;
        }
        let slot = effect_slot::SLOT_FACTION_SCORE;
        let Some(cap) = self.list_or_alert(host, slot).map(|l| l.capacity) else {
            return false;
        };
        let mut result = false;
        for i in 0..cap {
            let Some(handle) = self.slot_handle(slot, i) else {
                continue;
            };
            let Some(entry) = self.effect(handle) else {
                continue;
            };
            let out = entry
                .data
                .is_some_and(|d| d.faction_score_min > faction_score || faction_score > d.faction_score_max);
            if out {
                self.detach(
                    host,
                    handle,
                    detach_reason::DETACH_BY_RULE,
                    detach_option::CACHE_DELETE,
                );
                result = true;
            }
        }
        result
    }

    /// PDB: `EffectContainer::Find(EffectSlot, EffectRecordSubType, PassiveEffect**)` (GameDaemon 0x5ac670).
    pub fn find_in_slot(
        &mut self,
        host: &mut impl EffectContainerHost,
        slot: i32,
        effect_type: i16,
    ) -> Option<EffectHandle> {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], find failed; owner is leaved");
            return None;
        }
        let cap = self.list_or_alert(host, slot)?.capacity;
        if slot == effect_slot::SLOT_NONE {
            return None;
        }
        (0..cap).filter_map(|i| self.slot_handle(slot, i)).find(|&h| {
            self.effect(h)
                .is_some_and(|e| e.data.is_some_and(|d| d.subtype == effect_type))
        })
    }

    /// PDB: `EffectContainer::Find(EffectRecordSubType, PassiveEffect**)` (GameDaemon 0x5ac510).
    ///
    /// The search goes through the buff slot, the debuff slot, the static count slot and (for a pc, a
    /// summoned, a controlled creature or a duel bot) the soul mask slot.
    pub fn find(&mut self, host: &mut impl EffectContainerHost, effect_type: i16) -> Option<EffectHandle> {
        if self.leaved_fail(host) {
            tracing::error!("== CRASH == [effect container], find failed; owner is leaved");
            return None;
        }
        if let Some(h) = self.find_in_slot(host, effect_slot::SLOT_BUFF, effect_type) {
            return Some(h);
        }
        let Some(h) = self.find_in_slot(host, effect_slot::SLOT_DEBUFF, effect_type) else {
            return self.find_soul_mask(host, effect_type);
        };
        Some(h)
    }

    /// The last part of `Find`: the static count slot, then the soul mask slot for some owner types.
    fn find_soul_mask(
        &mut self,
        host: &mut impl EffectContainerHost,
        effect_type: i16,
    ) -> Option<EffectHandle> {
        if let Some(h) = self.find_in_slot(host, effect_slot::SLOT_STATIC_COUNT_EFFECT, effect_type) {
            return Some(h);
        }
        // LIFT: object type in the high word of the id.
        let owner_type = u16::try_from(self.owner_id >> 48).unwrap_or(u16::MAX);
        if !matches!(owner_type, 1 | 2 | 3 | 240) {
            return None;
        }
        self.find_in_slot(host, effect_slot::SLOT_SOUL_MASK, effect_type)
    }

    /// The debug log of the clear functions.
    fn detach_log(&self, host: &impl EffectContainerHost, where_: &str, effect: EffectHandle) {
        if host.print_effect_log() {
            let id = self.effect(effect).and_then(|e| e.data).map_or(0, |d| d.key);
            tracing::debug!(owner = %self.owner_id, effect = id, "[passive effect], detached in {where_}");
        }
    }

    /// PDB: `EffectContainer::clearGeoEffects` (GameDaemon 0x5ac7c0).
    pub fn clear_geo_effects(&mut self, host: &mut impl EffectContainerHost) {
        let Some(cap) = self
            .list_or_alert(host, effect_slot::SLOT_GEO)
            .map(|l| l.capacity)
        else {
            return;
        };
        for i in 0..cap {
            let Some(handle) = self.slot_handle(effect_slot::SLOT_GEO, i) else {
                continue;
            };
            self.detach_log(host, "clearGeoEffects()", handle);
            self.detach(
                host,
                handle,
                detach_reason::DETACH_BY_RULE,
                detach_option::IGNORE_DETACH_EFFECT,
            );
        }
    }

    /// PDB: `EffectContainer::clearEffectsByLeaveZone` (GameDaemon 0x5acba0).
    // ❓ PDB static local SEARCH_SLOT (rva 0xCEC3E0): the slots 0, 1, 18 and 14 are an assumption of the lift.
    pub fn clear_effects_by_leave_zone(&mut self, host: &mut impl EffectContainerHost) {
        if self.leave_zone_detach_cnt <= 0 {
            return;
        }
        const SEARCH_SLOT: [i32; 4] = [
            effect_slot::SLOT_BUFF,
            effect_slot::SLOT_DEBUFF,
            effect_slot::SLOT_STATIC_COUNT_EFFECT,
            effect_slot::SLOT_SOUL_MASK,
        ];
        for &slot in &SEARCH_SLOT {
            let Some(cap) = self.slot_capacity(slot) else {
                continue;
            };
            for i in 0..cap {
                let Some(handle) = self.slot_handle(slot, i) else {
                    continue;
                };
                if !self
                    .effect(handle)
                    .is_some_and(|e| e.data.is_some_and(|d| d.leave_zone_detach))
                {
                    continue;
                }
                self.detach_log(host, "clearEffectsByLeaveZone()", handle);
                self.detach(
                    host,
                    handle,
                    detach_reason::DETACH_BY_RULE,
                    detach_option::CACHE_DELETE
                        | detach_option::IGNORE_DETACH_EFFECT
                        | detach_option::BY_EXCEPT_EXPLODE,
                );
            }
        }
    }

    /// PDB: `EffectContainer::clearEffects` (GameDaemon 0x5acf80).
    ///
    /// Detaches each effect of each slot by system. A leaved owner gets an error line, but the loop runs.
    pub fn clear_effects(&mut self, host: &mut impl EffectContainerHost) {
        if self.leaved && host.check_so_lifecycle_with_pc() {
            tracing::error!("[effect container], clearEffects failed; owner is leaved");
        }
        for slot in 0..SLOT_COUNT {
            let slot = i32::try_from(slot).unwrap_or(i32::MAX);
            let Some(cap) = self.slot_capacity(slot) else {
                continue;
            };
            for i in 0..cap {
                let Some(handle) = self.slot_handle(slot, i) else {
                    continue;
                };
                self.detach_log(host, "clearEffects()", handle);
                if let Some(e) = self.effects.get_mut(handle.0).and_then(|e| e.as_mut()) {
                    e.broadcast_enable = false;
                }
                self.detach(
                    host,
                    handle,
                    detach_reason::DETACH_BY_SYSTEM,
                    detach_option::IGNORE_DETACH_EFFECT,
                );
            }
        }
    }

    /// PDB: `EffectContainer::DetachAllBuffDebuff` (GameDaemon 0x5ad2e0).
    // ❓ PDB static local SEARCH_SLOT: the slots 0, 1, 2, 14 and 18 are an assumption of the lift.
    // ❓ `exceptExplode` is not read in the 2019 build. The detach calls pass `byExceptExplode` = true.
    pub fn detach_all_buff_debuff(
        &mut self,
        host: &mut impl EffectContainerHost,
        not_dead_to_exhaustion: bool,
        _except_explode: bool,
    ) {
        if self.leaved && host.check_so_lifecycle_with_pc() {
            tracing::error!("[effect container], detachAllBuffDebuff failed; owner is leaved");
            return;
        }
        const SEARCH_SLOT: [i32; 5] = [
            effect_slot::SLOT_BUFF,
            effect_slot::SLOT_DEBUFF,
            effect_slot::SLOT_DYNAMIC,
            effect_slot::SLOT_SOUL_MASK,
            effect_slot::SLOT_STATIC_COUNT_EFFECT,
        ];
        for &slot in &SEARCH_SLOT {
            let Some(cap) = self.slot_capacity(slot) else {
                continue;
            };
            for i in 0..cap {
                let Some(handle) = self.slot_handle(slot, i) else {
                    continue;
                };
                let detach_now = !not_dead_to_exhaustion
                    || self
                        .effect(handle)
                        .is_some_and(|e| e.data.is_some_and(|d| d.not_dead_to_exhaustion_detach));
                if !detach_now {
                    continue;
                }
                self.detach_log(host, "DetachAllBuffDebuff()", handle);
                self.detach(
                    host,
                    handle,
                    detach_reason::DETACH_BY_RULE,
                    detach_option::CACHE_DELETE
                        | detach_option::IGNORE_DETACH_EFFECT
                        | detach_option::BY_EXCEPT_EXPLODE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The record of a test effect.
    fn record(subtype: i16, key: u64) -> EffectRecordView {
        EffectRecordView {
            subtype,
            key,
            ..Default::default()
        }
    }

    /// A passive effect in `effect_slot`.
    fn entry(slot: i32, data: Option<EffectRecordView>) -> PassiveEffectEntry {
        PassiveEffectEntry {
            data,
            effect_slot: slot,
            ..Default::default()
        }
    }

    #[derive(Default)]
    struct Recorder {
        so_lifecycle: bool,
        release_type: i32,
        print_log: bool,
        event_type: i32,
        calls: Vec<EffectContainerCall>,
    }

    impl EffectContainerHost for Recorder {
        fn check_so_lifecycle_with_pc(&self) -> bool {
            self.so_lifecycle
        }
        fn effect_release_type(&self) -> i32 {
            self.release_type
        }
        fn print_effect_log(&self) -> bool {
            self.print_log
        }
        fn get_event_type(&self, _effect: &PassiveEffectEntry, _detach_slot_type: i8) -> i32 {
            self.event_type
        }
        fn call(&mut self, call: EffectContainerCall) {
            self.calls.push(call);
        }
    }

    /// A pc container with the slots 0 to 18, and three effects: buff (handle 0), debuff (1), geo (2).
    fn full() -> (EffectContainer, Recorder, [EffectHandle; 3]) {
        let mut c = EffectContainer::new(
            1 << 48 | 5,
            (0..SLOT_COUNT).map(|_| Some(EffectSlotList::new(4))).collect(),
        );
        let h0 = c.attach(entry(0, Some(record(7, 100)))).unwrap();
        let h1 = c.attach(entry(1, Some(record(8, 200)))).unwrap();
        let h2 = c.attach(entry(3, Some(record(9, 300)))).unwrap();
        let r = Recorder {
            release_type: 1,
            ..Default::default()
        };
        (c, r, [h0, h1, h2])
    }

    /// Puts an effect back into the arena and into `index` of its slot list. Gives the handle.
    fn refill(c: &mut EffectContainer, slot: i32, index: usize, mut e: PassiveEffectEntry) -> EffectHandle {
        e.effect_slot = slot;
        e.slot_index = i32::try_from(index).unwrap_or(i32::MAX);
        let handle = match c.effects.iter().position(|x| x.is_none()) {
            Some(i) => {
                c.effects[i] = Some(e);
                EffectHandle(i)
            }
            None => {
                c.effects.push(Some(e));
                EffectHandle(c.effects.len() - 1)
            }
        };
        let list = c.slot_list(slot).unwrap();
        if list.effects[index].is_none() {
            list.count += 1;
        }
        list.effects[index] = Some(handle);
        handle
    }

    fn detached(h: EffectHandle, reason: i32, ignore: bool, explode: bool) -> EffectContainerCall {
        EffectContainerCall::Detached {
            effect: h,
            reason,
            ignore_detach_effect: ignore,
            by_except_explode: explode,
        }
    }

    #[test]
    fn detach_ok_and_release() {
        let (mut c, mut h, hs) = full();
        assert!(c.detach(&mut h, hs[0], detach_reason::DETACH_BY_RULE, 1));
        assert_eq!(
            h.calls,
            [
                EffectContainerCall::DeleteCache { effect: hs[0] },
                detached(hs[0], 1, false, false),
                EffectContainerCall::Release { effect: hs[0] }
            ]
        );
        assert_eq!(c.slot_list_ref(0).unwrap().count, 0);
        assert!(c.effect(hs[0]).is_none());
        assert!(c.detached_list.is_empty());
    }

    #[test]
    fn detach_delayed_release() {
        let (mut c, mut h, hs) = full();
        h.release_type = 2;
        assert!(c.detach(&mut h, hs[0], detach_reason::DETACH_BY_RULE, 0));
        assert_eq!(
            h.calls,
            [
                detached(hs[0], 1, false, false),
                EffectContainerCall::SetScheduleInterval { ms: 10_000 }
            ]
        );
        assert_eq!(c.detached_list, [hs[0]]);
        assert!(c.effect(hs[0]).is_some());
        // A leaved owner (and no SO lifecycle) sets no schedule.
        c.leaved = true;
        h.calls.clear();
        assert!(c.detach(&mut h, hs[1], detach_reason::DETACH_BY_RULE, 0));
        assert_eq!(h.calls, [detached(hs[1], 1, false, false)]);
        assert_eq!(c.detached_list, [hs[0], hs[1]]);
    }

    #[test]
    fn detach_leaved_owner() {
        let (mut c, mut h, hs) = full();
        c.leaved = true;
        h.so_lifecycle = true;
        assert!(!c.detach(&mut h, hs[0], detach_reason::DETACH_BY_RULE, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
        // By system with the ignore option goes through.
        h.calls.clear();
        assert!(c.detach(
            &mut h,
            hs[0],
            detach_reason::DETACH_BY_SYSTEM,
            detach_option::IGNORE_DETACH_EFFECT
        ));
        assert!(matches!(
            h.calls[0],
            EffectContainerCall::Detached {
                reason: 7,
                ignore_detach_effect: true,
                ..
            }
        ));
    }

    #[test]
    fn detach_guard_by_rule_dispel() {
        let (mut c, mut h, _) = full();
        let data = EffectRecordView {
            do_not_detach_by_rule_dispel: true,
            ..record(7, 100)
        };
        // Rule and dispelled reasons give false, with no call.
        let g = refill(&mut c, 0, 1, entry(0, Some(data)));
        assert!(!c.detach(&mut h, g, detach_reason::DETACH_BY_RULE, 1));
        assert!(!c.detach(&mut h, g, detach_reason::DISPELED, 1));
        assert!(h.calls.is_empty());
        assert!(c.effect(g).is_some());
        // The ignore option goes through.
        assert!(c.detach(&mut h, g, detach_reason::DETACH_BY_RULE, 1 | 4));
        assert!(c.effect(g).is_none());
        // Another reason goes through.
        let g = refill(&mut c, 0, 1, entry(0, Some(data)));
        assert!(c.detach(&mut h, g, detach_reason::DETACH_BY_SOURCE, 1));
        // A null record has no guard. A released or unknown effect gives false.
        let g = refill(&mut c, 0, 1, entry(0, None));
        assert!(c.detach(&mut h, g, detach_reason::DETACH_BY_RULE, 1));
        assert!(!c.detach(&mut h, g, 1, 0));
        assert!(!c.detach(&mut h, EffectHandle(99), 1, 0));
    }

    #[test]
    fn detach_invalid_slot_and_index() {
        let (mut c, mut h, _) = full();
        // A slot that the owner does not have.
        c.effects.push(Some(PassiveEffectEntry {
            effect_slot: 77,
            slot_index: 0,
            ..entry(77, Some(record(1, 1)))
        }));
        let bad = EffectHandle(c.effects.len() - 1);
        assert!(!c.detach(&mut h, bad, 1, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
        // A slot index out of the list, then negative.
        let g = refill(&mut c, 0, 1, entry(0, Some(record(1, 1))));
        c.effects[g.0].as_mut().unwrap().slot_index = 4;
        assert!(!c.detach(&mut h, g, 1, 0));
        c.effects[g.0].as_mut().unwrap().slot_index = -1;
        assert!(!c.detach(&mut h, g, 1, 0));
        assert_eq!(
            h.calls,
            [
                EffectContainerCall::Alert,
                EffectContainerCall::Alert,
                EffectContainerCall::Alert
            ]
        );
        // A slot index that holds a different effect.
        c.effects[g.0].as_mut().unwrap().slot_index = 0;
        assert!(!c.detach(&mut h, g, 1, 0));
        assert_eq!(h.calls.len(), 3);
    }

    #[test]
    fn detach_event_nodes_and_leave_zone_count() {
        let (mut c, mut h, hs) = full();
        h.event_type = 3;
        let g = refill(
            &mut c,
            0,
            1,
            entry(
                0,
                Some(EffectRecordView {
                    detach_slot: [1, 1, 1, 1],
                    leave_zone_detach: true,
                    ..record(7, 100)
                }),
            ),
        );
        c.event_list[3] = vec![
            EffectEventNode {
                effect_data: Some(hs[1]),
                delete_reserved: false,
            },
            EffectEventNode {
                effect_data: Some(g),
                delete_reserved: false,
            },
            EffectEventNode {
                effect_data: Some(g),
                delete_reserved: false,
            },
            EffectEventNode {
                effect_data: Some(hs[1]),
                delete_reserved: false,
            },
        ];
        c.leave_zone_detach_cnt = 2;
        assert!(c.detach(&mut h, g, 1, 0));
        // The 4 detach slots give 4 looks. Each look reserves the first node that still has the effect.
        // The two nodes of the other effect do not change.
        assert_eq!(
            c.event_list[3],
            vec![
                EffectEventNode {
                    effect_data: Some(hs[1]),
                    delete_reserved: false
                },
                EffectEventNode {
                    effect_data: None,
                    delete_reserved: true
                },
                EffectEventNode {
                    effect_data: None,
                    delete_reserved: true
                },
                EffectEventNode {
                    effect_data: Some(hs[1]),
                    delete_reserved: false
                },
            ]
        );
        assert_eq!(c.leave_zone_detach_cnt, 1);
        // A different slot does not count down.
        let geo = refill(
            &mut c,
            3,
            1,
            entry(
                3,
                Some(EffectRecordView {
                    leave_zone_detach: true,
                    ..record(9, 300)
                }),
            ),
        );
        assert!(c.detach(&mut h, geo, 1, 0));
        assert_eq!(c.leave_zone_detach_cnt, 1);
        // The count does not go below 0.
        c.leave_zone_detach_cnt = 0;
        let e0 = refill(
            &mut c,
            0,
            0,
            entry(
                0,
                Some(EffectRecordView {
                    leave_zone_detach: true,
                    ..record(7, 100)
                }),
            ),
        );
        assert!(c.detach(&mut h, e0, 1, 0));
        assert_eq!(c.leave_zone_detach_cnt, 0);
        // "No event" (20) reserves nothing.
        h.event_type = EFFECT_EVENT_TYPE_NONE;
        let e1 = refill(
            &mut c,
            1,
            0,
            entry(
                1,
                Some(EffectRecordView {
                    detach_slot: [2, 0, 0, 0],
                    ..record(8, 200)
                }),
            ),
        );
        c.event_list[2] = vec![EffectEventNode {
            effect_data: Some(e1),
            delete_reserved: false,
        }];
        assert!(c.detach(&mut h, e1, 1, 0));
        assert!(!c.event_list[2][0].delete_reserved);
        // An event type out of range is safe.
        h.event_type = 500;
        let e2 = refill(&mut c, 1, 0, entry(1, Some(record(8, 200))));
        assert!(c.detach(&mut h, e2, 1, 0));
    }

    #[test]
    fn detach_by_group_id_and_data_id() {
        let (mut c, mut h, hs) = full();
        c.effects[hs[1].0].as_mut().unwrap().group_id = 42;
        // The detach reason of the call is ignored: reason 2, option 3.
        assert!(c.detach_by_group_id(&mut h, 1, 42, detach_reason::DETACH_BY_SYSTEM));
        assert_eq!(h.calls[0], EffectContainerCall::DeleteCache { effect: hs[1] });
        assert_eq!(
            h.calls[1],
            detached(hs[1], detach_reason::DETACH_BY_SOURCE, true, false)
        );
        h.calls.clear();
        assert!(!c.detach_by_group_id(&mut h, 1, 42, 0));
        assert!(!c.detach_by_group_id(&mut h, 0, 42, 0));
        assert!(h.calls.is_empty());
        c.leaved = true;
        h.so_lifecycle = true;
        assert!(!c.detach_by_group_id(&mut h, 0, 42, 0));
        assert!(!c.detach_by_data_id(&mut h, 0, 7, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert, EffectContainerCall::Alert]);
        c.leaved = false;
        h.calls.clear();
        assert!(!c.detach_by_data_id(&mut h, 30, 7, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
        h.calls.clear();
        c.effects[hs[0].0].as_mut().unwrap().prop_default.data_id = 7;
        assert!(c.detach_by_data_id(&mut h, 0, 7, detach_reason::DISPELED));
        assert_eq!(h.calls[0], EffectContainerCall::DeleteCache { effect: hs[0] });
        assert_eq!(h.calls[1], detached(hs[0], detach_reason::DISPELED, true, false));
    }

    #[test]
    fn detach_by_attribute_value_test() {
        let (mut c, mut h, hs) = full();
        c.effects[hs[0].0].as_mut().unwrap().data = Some(EffectRecordView {
            attribute_value: 0b100,
            ..record(7, 100)
        });
        c.effects[hs[1].0].as_mut().unwrap().data = Some(EffectRecordView {
            attribute_value_3: 0b10,
            ..record(8, 200)
        });
        assert!(c.detach_by_attribute_value(&mut h, 0, 0b100, 0, 0b10, 0, false));
        assert_eq!(h.calls.len(), 6);
        assert_eq!(h.calls[1], detached(hs[0], 3, false, false));
        assert_eq!(h.calls[4], detached(hs[1], 3, false, false));
        // Nothing matches.
        let (mut c, mut h, _) = full();
        assert!(!c.detach_by_attribute_value(&mut h, 0, 1, 1, 1, 0, false));
        assert!(h.calls.is_empty());
        // The dispel count stops after one effect. The ignore option is bit 4.
        let (mut c, mut h, hs) = full();
        for e in c.effects.iter_mut().flatten() {
            e.data = Some(EffectRecordView {
                attribute_value_2: 1,
                ..record(7, 100)
            });
        }
        assert!(c.detach_by_attribute_value(&mut h, 0, 0, 1, 0, 1, true));
        assert_eq!(h.calls.len(), 3);
        assert!(c.effect(hs[1]).is_some());
        // A leaved owner.
        c.leaved = true;
        h.so_lifecycle = true;
        h.calls.clear();
        assert!(!c.detach_by_attribute_value(&mut h, 0, 0, 1, 0, 0, false));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
    }

    #[test]
    fn detach_by_type_test() {
        let (mut c, mut h, hs) = full();
        assert!(!c.detach_by_type(&mut h, EFFECT_RECORD_SUB_NONE, 1, 0, 0, false));
        // Found in the buff slot. dispelLevel <= 0 detaches.
        assert!(c.detach_by_type(&mut h, 7, detach_reason::DETACH_BY_RULE, 0, 0, false));
        assert_eq!(h.calls[0], EffectContainerCall::DeleteCache { effect: hs[0] });
        // Found in the debuff slot. The level test fails.
        c.effects[hs[1].0].as_mut().unwrap().data = Some(EffectRecordView {
            level: 5,
            ..record(8, 200)
        });
        assert!(!c.detach_by_type(&mut h, 8, 1, 4, 0, false));
        assert!(c.detach_by_type(&mut h, 8, 1, 5, 0, false));
        // The key test.
        refill(
            &mut c,
            1,
            0,
            entry(
                1,
                Some(EffectRecordView {
                    level: 9,
                    key: 0x1_0000_0002,
                    ..record(8, 200)
                }),
            ),
        );
        assert!(!c.detach_by_type(&mut h, 8, 1, 0, 2, false));
        assert!(c.detach_by_type(&mut h, 8, 1, 0, 0x1_0000_0002, true));
        assert_eq!(c.slot_list_ref(1).unwrap().count, 0);
        assert!(!c.detach_by_type(&mut h, 8, 1, 0, 0, false));
        c.leaved = true;
        h.so_lifecycle = true;
        h.calls.clear();
        assert!(!c.detach_by_type(&mut h, 9, 1, 0, 0, false));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
    }

    #[test]
    fn detach_all_test() {
        let (mut c, mut h, hs) = full();
        let other = c.attach(entry(0, Some(record(1, 1)))).unwrap();
        assert!(c.detach_all(&mut h, 0, detach_reason::DETACH_BY_SYSTEM, 2));
        assert_eq!(
            h.calls,
            [
                detached(hs[0], 7, true, false),
                EffectContainerCall::Release { effect: hs[0] },
                detached(other, 7, true, false),
                EffectContainerCall::Release { effect: other },
            ]
        );
        h.calls.clear();
        assert!(!c.detach_all(&mut h, 0, 7, 0));
        assert!(h.calls.is_empty());
        assert!(!c.detach_all(&mut h, 50, 7, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
        c.leaved = true;
        h.so_lifecycle = true;
        h.calls.clear();
        assert!(!c.detach_all(&mut h, 0, 7, 0));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
    }

    #[test]
    fn detach_binding_skill_step_test() {
        let mut c = EffectContainer::new(
            1 << 48 | 5,
            (0..SLOT_COUNT).map(|_| Some(EffectSlotList::new(4))).collect(),
        );
        let mut h = Recorder::default();
        let stay = c
            .attach(entry(
                10,
                Some(EffectRecordView {
                    binding_skill_step_type: 1,
                    ..record(1, 1)
                }),
            ))
            .unwrap();
        let go = c
            .attach(entry(
                10,
                Some(EffectRecordView {
                    binding_skill_step_type: 0,
                    ..record(1, 2)
                }),
            ))
            .unwrap();
        assert!(c.detach_binding_skill_step(&mut h, false));
        assert_eq!(
            h.calls,
            [
                EffectContainerCall::DeleteCache { effect: go },
                detached(go, 1, false, false),
                EffectContainerCall::Release { effect: go }
            ]
        );
        assert!(c.effect(stay).is_some());
        h.calls.clear();
        assert!(c.detach_binding_skill_step(&mut h, true));
        assert_eq!(h.calls[1], detached(stay, 1, false, false));
        h.calls.clear();
        assert!(!c.detach_binding_skill_step(&mut h, false));
        assert!(h.calls.is_empty());
        let npc = EffectContainer::new(4 << 48 | 5, vec![]);
        let mut c = npc;
        assert!(!c.detach_binding_skill_step(&mut h, false));
        assert_eq!(h.calls, [EffectContainerCall::Alert]);
    }

    #[test]
    fn detach_faction_score_test() {
        let mut c = EffectContainer::new(
            1 << 48 | 5,
            (0..SLOT_COUNT).map(|_| Some(EffectSlotList::new(4))).collect(),
        );
        let mut h = Recorder::default();
        let a = c
            .attach(entry(
                13,
                Some(EffectRecordView {
                    faction_score_min: 10,
                    faction_score_max: 20,
                    ..record(1, 1)
                }),
            ))
            .unwrap();
        let b = c
            .attach(entry(
                13,
                Some(EffectRecordView {
                    faction_score_min: 0,
                    faction_score_max: 100,
                    ..record(1, 2)
                }),
            ))
            .unwrap();
        assert!(!c.detach_faction_score(&mut h, 15));
        assert!(h.calls.is_empty());
        assert!(c.detach_faction_score(&mut h, 25));
        assert_eq!(h.calls.len(), 3);
        assert!(c.effect(a).is_none());
        assert!(c.effect(b).is_some());
        refill(
            &mut c,
            13,
            0,
            entry(
                13,
                Some(EffectRecordView {
                    faction_score_min: 0,
                    faction_score_max: 100,
                    ..record(1, 2)
                }),
            ),
        );
        assert!(c.detach_faction_score(&mut h, -1));
        let no_slot = EffectContainer::new(4 << 48 | 5, vec![]);
        let mut no_slot = no_slot;
        assert!(!no_slot.detach_faction_score(&mut h, 0));
        assert_eq!(h.calls.last(), Some(&EffectContainerCall::Alert));
    }

    #[test]
    fn find_slots() {
        let (mut c, mut h, _) = full();
        assert_eq!(c.find(&mut h, 7), Some(EffectHandle(0)));
        assert_eq!(c.find(&mut h, 8), Some(EffectHandle(1)));
        // The geo slot is not in the search.
        assert_eq!(c.find(&mut h, 9), None);
        // The static count slot and the soul mask slot are in the search for a pc.
        let sc = c.attach(entry(18, Some(record(11, 11)))).unwrap();
        assert_eq!(c.find(&mut h, 11), Some(sc));
        let sm = c.attach(entry(14, Some(record(12, 12)))).unwrap();
        assert_eq!(c.find(&mut h, 12), Some(sm));
        assert!(h.calls.is_empty());
        // An npc does not search the soul mask slot.
        c.owner_id = 4 << 48 | 5;
        assert_eq!(c.find(&mut h, 12), None);
        for ty in [1u16, 2, 3, 240] {
            c.owner_id = u64::from(ty) << 48 | 5;
            assert_eq!(c.find(&mut h, 12), Some(sm), "type {ty}");
        }
        assert_eq!(c.find_in_slot(&mut h, 3, 9), Some(EffectHandle(2)));
        assert!(h.calls.is_empty());
        // A slot out of range (also SLOT_NONE) is an invalid slot: it alerts and gives none.
        assert_eq!(c.find_in_slot(&mut h, effect_slot::SLOT_NONE, 9), None);
        assert_eq!(c.find_in_slot(&mut h, 30, 9), None);
        assert_eq!(h.calls, [EffectContainerCall::Alert, EffectContainerCall::Alert]);
        // A leaved owner gives none.
        c.leaved = true;
        h.so_lifecycle = true;
        assert_eq!(c.find(&mut h, 7), None);
        assert_eq!(c.find_in_slot(&mut h, 0, 7), None);
    }

    #[test]
    fn clear_geo_effects_test() {
        let (mut c, mut h, _) = full();
        c.clear_geo_effects(&mut h);
        assert_eq!(
            h.calls,
            [
                detached(EffectHandle(2), 1, true, false),
                EffectContainerCall::Release {
                    effect: EffectHandle(2)
                }
            ]
        );
        let npc = EffectContainer::new(4 << 48 | 5, vec![]);
        let mut c = npc;
        c.clear_geo_effects(&mut h);
        assert_eq!(h.calls.last(), Some(&EffectContainerCall::Alert));
    }

    #[test]
    fn clear_effects_by_leave_zone_test() {
        let (mut c, mut h, hs) = full();
        c.clear_effects_by_leave_zone(&mut h);
        assert!(h.calls.is_empty());
        c.leave_zone_detach_cnt = 1;
        c.effects[hs[1].0].as_mut().unwrap().data = Some(EffectRecordView {
            leave_zone_detach: true,
            ..record(8, 200)
        });
        c.clear_effects_by_leave_zone(&mut h);
        assert_eq!(h.calls.len(), 3);
        assert!(matches!(
            h.calls[1],
            EffectContainerCall::Detached {
                reason: 1,
                ignore_detach_effect: true,
                by_except_explode: true,
                ..
            }
        ));
        assert!(c.effect(hs[0]).is_some());
        // The count is now 0.
        h.calls.clear();
        c.clear_effects_by_leave_zone(&mut h);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn clear_effects_test() {
        let (mut c, mut h, hs) = full();
        c.clear_effects(&mut h);
        assert_eq!(h.calls.len(), 6);
        assert_eq!(h.calls[0], detached(hs[0], 7, true, false));
        assert!(c.effects.iter().all(Option::is_none));
        // A leaved owner logs, and still clears.
        let (mut c, mut h, _) = full();
        c.leaved = true;
        h.so_lifecycle = true;
        c.clear_effects(&mut h);
        assert_eq!(h.calls.len(), 6);
        // The broadcast flag is cleared before the detach.
        let (mut c, mut h, hs) = full();
        h.release_type = 2;
        c.clear_effects(&mut h);
        assert!(!c.effects[hs[0].0].as_ref().unwrap().broadcast_enable);
    }

    #[test]
    fn detach_all_buff_debuff_test() {
        let (mut c, mut h, hs) = full();
        let dyn_ = c.attach(entry(2, Some(record(1, 1)))).unwrap();
        c.effects[hs[1].0].as_mut().unwrap().data = Some(EffectRecordView {
            not_dead_to_exhaustion_detach: true,
            ..record(8, 200)
        });
        // Not dead to exhaustion: only the marked effects detach. The geo slot is not in the search.
        c.detach_all_buff_debuff(&mut h, true, false);
        assert_eq!(
            h.calls,
            [
                EffectContainerCall::DeleteCache { effect: hs[1] },
                detached(hs[1], 1, true, true),
                EffectContainerCall::Release { effect: hs[1] }
            ]
        );
        assert!(c.effect(hs[0]).is_some());
        h.calls.clear();
        c.detach_all_buff_debuff(&mut h, false, false);
        // buff, dynamic. Geo (slot 3) stays.
        assert_eq!(h.calls.len(), 6);
        assert!(c.effect(dyn_).is_none());
        assert!(c.effect(hs[2]).is_some());
        // A leaved owner does nothing.
        let (mut c, mut h, _) = full();
        c.leaved = true;
        h.so_lifecycle = true;
        c.detach_all_buff_debuff(&mut h, false, false);
        assert!(h.calls.is_empty());
    }
}
