//! `Skill.cpp` (lift file `skill.cpp`): the skill entry, the page list compose, the passive skill list and the
//! skill update of `SkillContainer`.
//!
//! LIFT: the container composes into `Packet` / `FragmentPacket`, calls `CachedChannel::SendUpdateAcquiredSkill`,
//! `SummonedManager::SetSummonedJob`, `SkillEntry::InvokePassiveEffects`, `ModifySkillPage2` and reads table 188
//! (`Data::Skill3Record`). Those are not ported. [`SkillContainerHost`] is the seam. A test host records each
//! call.
//!
//! LIFT: the C++ `SkillList` values are `SkillEntry *` and can be null. The port owns the entries in the map.
//! A null entry is a removed entry.

use crate::skill::{SKILL_PAGE_COUNT, SkillContainer, SkillList};

/// LIFT: the packet body size of a frame (`4000 - header->size` in `FragmentPacket::StartRepeat`).
const FRAME_BODY_SIZE: i32 = 4000;

/// PDB: `SkillEntry`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillEntry {
    /// PDB: `SkillEntry::dataId` (+0x38).
    pub data_id: i32,
    /// LIFT: `SkillEntry::prop.Default.variation_id` (property field 1 of `updateSkill`).
    pub variation_id: i8,
    /// LIFT: `SkillEntry::prop.Default.level` (property field 2 of `updateSkill`, the build-up level).
    pub level: i8,
    /// PDB: `SkillEntry::confirmed` (+0x48).
    pub confirmed: bool,
    /// PDB: `SkillEntry::needConfirmNotify` (+0x49).
    pub need_confirm_notify: bool,
    /// PDB: `SkillEntry::use` (+0x4A).
    pub use_: bool,
    /// PDB: `SkillEntry::buildUpLevelByItem` (+0x4B).
    pub build_up_level_by_item: i8,
    /// PDB: `SkillEntry::owner` (the `GameObject::Id` of the owner pc). `None` is a null pointer.
    pub owner_id: Option<u64>,
}

impl SkillEntry {
    /// PDB: `SkillEntry::SkillEntry` (GameDaemon 0x58d640). The owner is null, the notify is on, the skill is
    /// not in use, the skill is confirmed and the build-up level by item is 0.
    pub fn new() -> Self {
        Self {
            need_confirm_notify: true,
            confirmed: true,
            ..Default::default()
        }
    }

    /// PDB: `SkillEntry::HandleBuildUpLevelByItem` (GameDaemon 0x58d640 address in the lift: 0x58d6a0). Adds
    /// `diff` and clamps the value at 0. A value below 0 gives the error line and the alert.
    pub fn handle_build_up_level_by_item(&mut self, host: &mut impl SkillContainerHost, diff: i8) {
        // PARITY: `buildUpLevelByItem += diff` is a char add in the C++.
        self.build_up_level_by_item = self.build_up_level_by_item.wrapping_add(diff);
        if self.build_up_level_by_item < 0 {
            self.build_up_level_by_item = 0;
            tracing::error!("[skill], Invalid buildUpLevelByItem value");
            host.alert(SkillAlert::InvalidBuildUp(self.data_id, diff));
        }
    }
}

/// The fields of `Data::Skill3Record` (table 188) that the container reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skill3RecordView {
    /// PDB: `DrEl::subtype` (+0x02).
    pub subtype: i16,
    /// LIFT: the field at +0x104 (the toggle type test `== 1`). ❓ PDB field name not looked up.
    pub field_104: i8,
    /// LIFT: the field at +0x110 (the summoned job of the skill). ❓ PDB field name not looked up.
    pub field_110: i8,
}

/// PDB: `SkillPage::__default__::skill_page_name1` .. `_5` (33 units each). The names of the five pages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillPageNames(pub [Vec<u16>; SKILL_PAGE_COUNT]);

/// The result of `GetSkillPage2` for one page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillPage2<'a> {
    /// The enable flag of the page.
    pub enable: bool,
    /// The name of the page.
    pub name: &'a [u16],
    /// The job style of the page.
    pub job_style: i8,
}

/// The alerts of the container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillAlert {
    /// "responseAcquire; owner is null".
    OwnerNull,
    /// "GetSkillStatPointSelection; invalid slotNo".
    InvalidSlot(i8),
    /// "Invalid buildUpLevelByItem value" (data id, diff).
    InvalidBuildUp(i32, i8),
}

/// The seam of the container.
pub trait SkillContainerHost {
    /// `SkillContainer::owner`: the `GameObject::Id`. `None` is a null pointer.
    fn owner_id(&self) -> Option<u64>;
    /// `Prop.Appearance.job` of the owner.
    fn owner_job(&self) -> i8;
    /// Table 188 (`Data::Skill3Record`) record of the key.
    fn skill3_record(&self, key: u64) -> Option<Skill3RecordView>;
    /// `SummonedManager::SetSummonedJob`.
    fn set_summoned_job(&mut self, job: i8);
    /// `SkillEntry::InvokePassiveEffects`.
    fn invoke_passive_effects(&mut self, data_id: i32);
    /// `SkillEntry::CollapsePassiveEffects`.
    fn collapse_passive_effects(&mut self, data_id: i32);
    /// `CachedChannel::SendUpdateAcquiredSkill(pc, page, entry)`.
    fn send_update_acquired_skill(&mut self, page: i8, entry: &SkillEntry);
    /// `ModifySkillPage2(page, enable, name)`.
    fn modify_skill_page2(&mut self, page: i8, enable: bool, name: &[u16]);
    /// `AlertSender::Write`.
    fn alert(&mut self, alert: SkillAlert);
    /// `Packet::Compose(2, pageNo, jobStyle)`.
    fn compose_page(&mut self, page_no: i8, job_style: i8);
    /// `Packet::Compose(3, dataId, variationId, level)`.
    fn compose_skill(&mut self, data_id: i32, variation_id: i8, level: i8);
    /// `RepeatPacketComposer::PushRepeatCount` / `PopRepeatCount`.
    fn push_repeat_count(&mut self);
    /// `RepeatPacketComposer::PopRepeatCount`.
    fn pop_repeat_count(&mut self);
    /// `IncRepeatCount` (`skillIncRepeatCount` in the lift, an inline helper with no PDB name).
    fn inc_repeat_count(&mut self);
    /// The free body size of the current packet header (`4000 - header->size`). `None` is no header.
    fn packet_free_size(&self) -> Option<i32>;
    /// `Packet::Allocate` of `FragmentPacket::StartRepeat`.
    fn allocate(&mut self);
}

/// The inline `FragmentPacket::StartRepeat` of the lift: when the free size is below 2, the packet gets a new
/// part.
fn start_repeat(host: &mut impl SkillContainerHost) {
    let free = host
        .packet_free_size()
        .map_or(0, |size| FRAME_BODY_SIZE.wrapping_sub(size));
    // PARITY: the C++ cuts the free size to an unsigned short for the test.
    if u16::try_from(free).unwrap_or(0) < 2 {
        host.allocate();
    }
}

/// The page list loop of `FetchAllPageList`. `fragment` selects the `FragmentPacket` form.
fn fetch_all_page_list(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    fragment: bool,
) -> bool {
    if fragment {
        start_repeat(host);
    }
    host.push_repeat_count();
    for page in 0..SKILL_PAGE_COUNT {
        if container.get_skill_page_enable(i8::try_from(page).unwrap_or(i8::MAX))
            && !container.acquired_skill_list[page].is_empty()
        {
            fetch_skill_page_list2(container, host, i8::try_from(page).unwrap_or(i8::MAX), !fragment);
            host.inc_repeat_count();
        }
    }
    host.pop_repeat_count();
    true
}

/// PDB: `SkillContainer::FetchAllPageList(Packet*, RepeatPacketComposer*)` (GameDaemon 0x58ded0).
pub fn fetch_all_page_list_rpc(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
) -> bool {
    fetch_all_page_list(container, host, false)
}

/// PDB: `SkillContainer::FetchAllPageList(FragmentPacket*)` (GameDaemon 0x58dfe0).
pub fn fetch_all_page_list_fragment(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
) -> bool {
    fetch_all_page_list(container, host, true)
}

/// The job style of a page (0 to 4) for the compose. The other pages give 0.
fn page_job_style(container: &SkillContainer<SkillEntry>, page: i8) -> i8 {
    match usize::try_from(page) {
        Ok(i) if i < SKILL_PAGE_COUNT => container.skill_page_property.skill_page_job_style[i],
        _ => 0,
    }
}

/// PDB: `SkillContainer::FetchSkillPageList2(char, Packet*, RepeatPacketComposer*)` (GameDaemon 0x58e0e0)
/// and `FetchSkillPageList2(char, FragmentPacket*)` (GameDaemon 0x58e1a0). The page head is 2, the page
/// number (page + 1) and the job style. Then the skill list of the page.
pub fn fetch_skill_page_list2(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    rpc: bool,
) -> bool {
    let page_no = page.wrapping_add(1);
    host.compose_page(page_no, page_job_style(container, page));
    fetch_skill_list(container, host, page, rpc);
    true
}

/// PDB: `SkillContainer::FetchSkillPageList2ForDuelBot` (GameDaemon 0x58e240). The current page, when it is
/// enabled and has skills.
pub fn fetch_skill_page_list2_for_duel_bot(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
) -> bool {
    let page = container.skill_page_property.current_skill_page.wrapping_sub(1);
    if container.get_skill_page_enable(page) && page_list(container, page).is_some_and(|l| !l.is_empty()) {
        fetch_skill_page_list2(container, host, page, false);
        return true;
    }
    false
}

fn page_list_mut(container: &mut SkillContainer<SkillEntry>, page: i8) -> Option<&mut SkillList<SkillEntry>> {
    usize::try_from(page)
        .ok()
        .and_then(|i| container.acquired_skill_list.get_mut(i))
}

fn page_list(container: &SkillContainer<SkillEntry>, page: i8) -> Option<&SkillList<SkillEntry>> {
    usize::try_from(page)
        .ok()
        .and_then(|i| container.acquired_skill_list.get(i))
}

/// PDB: `SkillContainer::FetchSkillList(char, Packet*, RepeatPacketComposer*)` (GameDaemon 0x58e2d0) and
/// `FetchSkillList(char, FragmentPacket*)` (GameDaemon 0x58e400). Each skill in use composes 3, the data id,
/// the variation id and the level, and counts one repeat.
pub fn fetch_skill_list(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    rpc: bool,
) -> bool {
    if !rpc {
        start_repeat(host);
    }
    host.push_repeat_count();
    // LIFT: the C++ reads `acquiredSkillList[page]` with no bounds test. A page out of 0 to 4 is an empty list
    // in the port (R3).
    if let Some(list) = page_list(container, page) {
        for entry in list.values() {
            if entry.use_ {
                host.compose_skill(entry.data_id, entry.variation_id, entry.level);
                host.inc_repeat_count();
            }
        }
    }
    host.pop_repeat_count();
    true
}

/// PDB: `SkillContainer::HandleBuildUpLevelByItem` (GameDaemon 0x58ea30). Each page that has the skill
/// changes the build-up level of its entry.
pub fn handle_build_up_level_by_item(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    skill_id: i32,
    diff: i8,
) {
    for page in 0..SKILL_PAGE_COUNT {
        let page = i8::try_from(page).unwrap_or(i8::MAX);
        if let Some(entry) = find_entry(container, page, skill_id) {
            entry.handle_build_up_level_by_item(host, diff);
        }
    }
}

/// PDB: `SkillContainer::GetSkillPage2` (GameDaemon 0x58eaf0). The pages 0 to 4 give the name, the enable
/// flag and the job style. The other pages give `None` (false in the C++).
pub fn get_skill_page2<'a>(
    container: &'a SkillContainer<SkillEntry>,
    names: &'a SkillPageNames,
    skill_page: i8,
) -> Option<SkillPage2<'a>> {
    let i = usize::try_from(skill_page)
        .ok()
        .filter(|&i| i < SKILL_PAGE_COUNT)?;
    Some(SkillPage2 {
        enable: container.skill_page_property.skill_page_enable[i],
        name: names.0.get(i).map_or(&[][..], Vec::as_slice),
        job_style: container.skill_page_property.skill_page_job_style[i],
    })
}

/// PDB: `SkillContainer::GetSkillStatPointSelection` (GameDaemon 0x58f0b0). The slots 0 to 4 give the selected
/// tier. The other slots give 0, the error line and the alert.
pub fn get_skill_stat_point_selection(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    slot: i8,
) -> Option<i8> {
    match usize::try_from(slot) {
        Ok(i) if i < SKILL_PAGE_COUNT => Some(container.skill_page_property.skill_statpoint_selection[i]),
        _ => {
            tracing::error!("== CRASH == [skill-container], GetSkillStatPointSelection; invalid slotNo");
            host.alert(SkillAlert::InvalidSlot(slot));
            None
        }
    }
}

/// The current page as a `char` (`current_skill_page - 1`).
fn current_page(container: &SkillContainer<SkillEntry>) -> i8 {
    container.skill_page_property.current_skill_page.wrapping_sub(1)
}

/// PDB: `SkillContainer::RenameSkillPage2` (GameDaemon 0x592c70).
///
/// The owner must be a pc and the page 0 to 4. A page that is not enabled gives the debug line and false.
/// Else `ModifySkillPage2` opens the page with the name.
// PARITY: the debug line "already opened page" is for a page that is *not* enabled (C++ as is).
pub fn rename_skill_page2(
    container: &SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    page_name: &[u16],
) -> bool {
    let owner_is_pc = host
        .owner_id()
        .is_some_and(|id| u16::try_from(id >> 48).unwrap_or(u16::MAX) == 1);
    if !owner_is_pc || !(0..i8::try_from(SKILL_PAGE_COUNT).unwrap_or(i8::MAX)).contains(&page) {
        return false;
    }
    if !container.get_skill_page_enable(page) {
        tracing::debug!("[skill], failed to RenameSkillPage, already opened page");
        return false;
    }
    host.modify_skill_page2(page, true, page_name);
    tracing::debug!("[skill], rename skill page");
    true
}

/// The record test of the two toggle functions: subtype 0 and field 0x104 == 1.
fn is_toggle_record(record: Option<Skill3RecordView>) -> bool {
    record.is_some_and(|r| r.subtype == 0 && r.field_104 == 1)
}

/// PDB: `SkillContainer::SwitchOnToggleSkill` (GameDaemon 0x592d40).
pub fn switch_on_toggle_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    skill_key: u64,
) -> bool {
    let skill_id = low_i32(skill_key);
    let Some(entry) = find_entry(container, current_page(container), skill_id) else {
        return false;
    };
    if !entry.confirmed || !entry.use_ {
        return false;
    }
    if !is_toggle_record(host.skill3_record(skill_key)) {
        return false;
    }
    if container
        .passive_skill_list
        .contains_key(&skill_id.cast_unsigned())
    {
        return false;
    }
    let entry = find_entry(container, current_page(container), skill_id)
        .map(|e| *e)
        .unwrap_or_default();
    add_passive_skill(container, host, skill_id, &entry);
    true
}

/// PDB: `SkillContainer::SwitchOffToggleSkill` (GameDaemon 0x592e50).
pub fn switch_off_toggle_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    skill_key: u64,
) -> bool {
    let skill_id = low_i32(skill_key);
    if !is_toggle_record(host.skill3_record(skill_key)) {
        return false;
    }
    if !container
        .passive_skill_list
        .contains_key(&skill_id.cast_unsigned())
    {
        return false;
    }
    collapse_passive_skill(container, host, current_page(container), skill_id)
}

/// PDB: `SkillContainer::findEntry` (GameDaemon 0x592f20). The entry of the skill in the page, or `None`.
pub fn find_entry(
    container: &mut SkillContainer<SkillEntry>,
    page: i8,
    skill_id: i32,
) -> Option<&mut SkillEntry> {
    page_list_mut(container, page)?.get_mut(&skill_id.cast_unsigned())
}

/// LIFT: no PDB name. `static_cast<int>(skillKey)` of the C++: the low 32 bits.
fn low_i32(skill_key: u64) -> i32 {
    u32::try_from(skill_key & 0xFFFF_FFFF).unwrap_or(0).cast_signed()
}

/// The key of `addPassiveSkill`: `Skill3Record::Key(id, variation_id)`.
fn passive_key(data_id: i32, variation_id: i8) -> u64 {
    let id = data_id.cast_unsigned();
    let variation = u32::from(variation_id.cast_unsigned());
    u64::from(id) | u64::from(variation) << 32
}

/// PDB: `SkillContainer::addPassiveSkill` (GameDaemon 0x593240).
///
/// The skill must be a passive skill (subtype 1). The entry invokes its passive effects. For a summoner job
/// (6 or 9) a summoned job in the record sets the summoned job. Then the skill goes into the passive list.
// LIFT: `skillId` is not read in the C++ (the /LTCG link removes the dead argument).
pub fn add_passive_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    _skill_id: i32,
    skill: &SkillEntry,
) -> bool {
    let key = passive_key(skill.data_id, skill.variation_id);
    let Some(record) = host.skill3_record(key).filter(|r| r.subtype == 1) else {
        return false;
    };
    host.invoke_passive_effects(skill.data_id);
    if matches!(host.owner_job(), 6 | 9) && record.field_110 != 0 {
        host.set_summoned_job(record.field_110);
    }
    container
        .passive_skill_list
        .insert(skill.data_id.cast_unsigned(), *skill);
    true
}

/// PDB: `SkillContainer::addSkill` (GameDaemon 0x593090). Puts the entry in the page. When the page is the
/// current page, the skill also goes into the passive list.
pub fn add_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    skill_id: i32,
    skill: SkillEntry,
) {
    let data_id = skill.data_id;
    let Some(list) = page_list_mut(container, page) else {
        return;
    };
    list.insert(data_id.cast_unsigned(), skill);
    // LIFT: the C++ inserts `skill` (the pointer), then reads it again for `addPassiveSkill`.
    let copy = *list.get(&data_id.cast_unsigned()).unwrap_or(&skill);
    if current_page(container) == page {
        add_passive_skill(container, host, skill_id, &copy);
    }
}

/// PDB: `SkillContainer::collapsePassiveSkill` (GameDaemon 0x593120).
///
/// Only the current page collapses the skill. The entry collapses its passive effects. A passive record with
/// variation 1 and a summoned job sets the summoned job 16 for a summoner job.
pub fn collapse_passive_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    skill_id: i32,
) -> bool {
    if page != current_page(container) {
        return false;
    }
    let Some(skill) = container.passive_skill_list.remove(&skill_id.cast_unsigned()) else {
        return false;
    };
    host.collapse_passive_effects(skill.data_id);
    // LIFT: `Skill3Record::Key(dataId, variation_id 1)`.
    let record = host.skill3_record(u64::from(skill.data_id.cast_unsigned()) | 0x1_0000_0000);
    if let Some(r) = record.filter(|r| r.subtype == 1)
        && matches!(host.owner_job(), 6 | 9)
        && r.field_110 != 0
    {
        host.set_summoned_job(16);
    }
    true
}

/// PDB: `SkillContainer::updateSkill` (GameDaemon 0x592570).
///
/// Collapses the passive skill, sets the variation id and the level of the entry, sets the use flag, adds the
/// passive skill when in use, and tells the cache daemon.
pub fn update_skill(
    container: &mut SkillContainer<SkillEntry>,
    host: &mut impl SkillContainerHost,
    page: i8,
    skill_id: i32,
    variation_id: i8,
    build_up_level: i8,
    use_: bool,
) -> bool {
    collapse_passive_skill(container, host, page, skill_id);
    let Some(entry) = find_entry(container, page, skill_id) else {
        return false;
    };
    entry.variation_id = variation_id;
    entry.level = build_up_level;
    entry.use_ = use_;
    let copy = *entry;
    if use_ {
        add_passive_skill(container, host, skill_id, &copy);
    }
    host.send_update_acquired_skill(page, &copy);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        owner: Option<u64>,
        job: i8,
        records: Vec<(u64, Skill3RecordView)>,
        free_size: Option<i32>,
        calls: Vec<String>,
    }

    impl SkillContainerHost for Recorder {
        fn owner_id(&self) -> Option<u64> {
            self.owner
        }
        fn owner_job(&self) -> i8 {
            self.job
        }
        fn skill3_record(&self, key: u64) -> Option<Skill3RecordView> {
            self.records.iter().find(|(k, _)| *k == key).map(|(_, r)| *r)
        }
        fn set_summoned_job(&mut self, job: i8) {
            self.calls.push(format!("summoned_job {job}"));
        }
        fn invoke_passive_effects(&mut self, data_id: i32) {
            self.calls.push(format!("invoke {data_id}"));
        }
        fn collapse_passive_effects(&mut self, data_id: i32) {
            self.calls.push(format!("collapse {data_id}"));
        }
        fn send_update_acquired_skill(&mut self, page: i8, entry: &SkillEntry) {
            self.calls.push(format!(
                "update {page} {} {} {} {}",
                entry.data_id, entry.variation_id, entry.level, entry.use_
            ));
        }
        fn modify_skill_page2(&mut self, page: i8, enable: bool, name: &[u16]) {
            self.calls.push(format!("modify {page} {enable} {}", name.len()));
        }
        fn alert(&mut self, alert: SkillAlert) {
            self.calls.push(format!("alert {alert:?}"));
        }
        fn compose_page(&mut self, page_no: i8, job_style: i8) {
            self.calls.push(format!("page {page_no} {job_style}"));
        }
        fn compose_skill(&mut self, data_id: i32, variation_id: i8, level: i8) {
            self.calls.push(format!("skill {data_id} {variation_id} {level}"));
        }
        fn push_repeat_count(&mut self) {
            self.calls.push("push".to_owned());
        }
        fn pop_repeat_count(&mut self) {
            self.calls.push("pop".to_owned());
        }
        fn inc_repeat_count(&mut self) {
            self.calls.push("inc".to_owned());
        }
        fn packet_free_size(&self) -> Option<i32> {
            self.free_size
        }
        fn allocate(&mut self) {
            self.calls.push("allocate".to_owned());
        }
    }

    const PC: u64 = 1 << 48 | 1;

    fn entry(data_id: i32, use_: bool) -> SkillEntry {
        SkillEntry {
            data_id,
            use_,
            variation_id: 2,
            level: 3,
            ..SkillEntry::new()
        }
    }

    fn container() -> SkillContainer<SkillEntry> {
        let mut c = SkillContainer::default();
        c.skill_page_property.skill_page_enable = [true, false, true, true, true];
        c.skill_page_property.skill_page_job_style = [11, 12, 13, 14, 15];
        c.skill_page_property.current_skill_page = 1;
        c.acquired_skill_list[0].insert(100, entry(100, true));
        c.acquired_skill_list[0].insert(101, entry(101, false));
        c.acquired_skill_list[2].insert(200, entry(200, true));
        c
    }

    fn host() -> Recorder {
        Recorder {
            owner: Some(PC),
            free_size: Some(0),
            ..Default::default()
        }
    }

    #[test]
    fn skill_entry_new_and_build_up() {
        assert_eq!(
            SkillEntry::new(),
            SkillEntry {
                need_confirm_notify: true,
                confirmed: true,
                ..Default::default()
            }
        );
        let mut h = Recorder::default();
        let mut e = entry(7, true);
        e.handle_build_up_level_by_item(&mut h, 2);
        assert_eq!(e.build_up_level_by_item, 2);
        e.handle_build_up_level_by_item(&mut h, -1);
        assert_eq!(e.build_up_level_by_item, 1);
        assert!(h.calls.is_empty());
        e.handle_build_up_level_by_item(&mut h, -5);
        assert_eq!(e.build_up_level_by_item, 0);
        assert_eq!(h.calls, ["alert InvalidBuildUp(7, -5)"]);
        e.handle_build_up_level_by_item(&mut h, -1);
        assert_eq!(e.build_up_level_by_item, 0);
        assert_eq!(h.calls.len(), 2);
    }

    #[test]
    fn fetch_all_page_list_forms() {
        let c = container();
        // The packet form with a repeat composer. An empty packet needs no new part.
        let mut h = host();
        assert!(fetch_all_page_list_rpc(&c, &mut h));
        assert_eq!(
            h.calls,
            [
                "push",
                "page 1 11",
                "push",
                "skill 100 2 3",
                "inc",
                "pop",
                "inc",
                "page 3 13",
                "push",
                "skill 200 2 3",
                "inc",
                "pop",
                "inc",
                "pop"
            ]
        );
        // The fragment form starts a repeat in each part: one for the page list and one for each skill list.
        // No header (free size 0) allocates a part at each start.
        let mut h = host();
        h.free_size = None;
        assert!(fetch_all_page_list_fragment(&c, &mut h));
        assert_eq!(h.calls[0], "allocate");
        assert_eq!(h.calls[1], "push");
        assert_eq!(h.calls.iter().filter(|c| *c == "allocate").count(), 3);
        // The free size test of StartRepeat: 2 free units are enough, 1 is not.
        let free = |free_size: i32| {
            let mut h = host();
            h.free_size = Some(free_size);
            fetch_skill_list(&c, &mut h, 0, false);
            h.calls[0].clone()
        };
        assert_eq!(free(3998), "push");
        assert_eq!(free(3999), "allocate");
        assert_eq!(free(0), "push");
        // No page enabled with skills.
        let mut c = container();
        c.skill_page_property.skill_page_enable = [false; 5];
        let mut h = host();
        fetch_all_page_list_rpc(&c, &mut h);
        assert_eq!(h.calls, ["push", "pop"]);
    }

    #[test]
    fn fetch_skill_page_list2_and_duel_bot() {
        let c = container();
        for page in 0..5 {
            let mut h = host();
            assert!(fetch_skill_page_list2(&c, &mut h, page, true));
            assert_eq!(h.calls[0], format!("page {} {}", page + 1, 11 + page));
        }
        let mut h = host();
        fetch_skill_page_list2(&c, &mut h, 7, true);
        assert_eq!(h.calls[0], "page 8 0");
        let mut h = host();
        fetch_skill_page_list2(&c, &mut h, -1, false);
        assert_eq!(h.calls, ["page 0 0", "push", "pop"]);
        // The duel bot form: the current page (1 - 1 = 0) has skills. The page list itself starts no repeat.
        let mut h = host();
        h.free_size = None;
        assert!(fetch_skill_page_list2_for_duel_bot(&c, &mut h));
        assert_eq!(
            h.calls,
            ["page 1 11", "allocate", "push", "skill 100 2 3", "inc", "pop"]
        );
        // A disabled current page gives false.
        let mut c2 = container();
        c2.skill_page_property.current_skill_page = 2;
        let mut h = host();
        assert!(!fetch_skill_page_list2_for_duel_bot(&c2, &mut h));
        // An empty current page gives false.
        c2.skill_page_property.skill_page_enable[1] = true;
        assert!(!fetch_skill_page_list2_for_duel_bot(&c2, &mut h));
        assert!(h.calls.is_empty());
    }

    #[test]
    fn fetch_skill_list_page_out_of_range() {
        let c = container();
        let mut h = host();
        assert!(fetch_skill_list(&c, &mut h, 9, true));
        assert_eq!(h.calls, ["push", "pop"]);
    }

    #[test]
    fn handle_build_up_level_by_item_all_pages() {
        let mut c = container();
        c.acquired_skill_list[3].insert(100, entry(100, true));
        let mut h = host();
        handle_build_up_level_by_item(&mut c, &mut h, 100, 4);
        assert_eq!(
            c.acquired_skill_list[0].get(&100).unwrap().build_up_level_by_item,
            4
        );
        assert_eq!(
            c.acquired_skill_list[3].get(&100).unwrap().build_up_level_by_item,
            4
        );
        assert_eq!(
            c.acquired_skill_list[2].get(&200).unwrap().build_up_level_by_item,
            0
        );
        assert!(h.calls.is_empty());
    }

    #[test]
    fn get_skill_page2_pages() {
        let c = container();
        let names = SkillPageNames(std::array::from_fn(|i| vec![u16::try_from(i).unwrap() + 65; 3]));
        let p = get_skill_page2(&c, &names, 2).unwrap();
        assert_eq!(
            p,
            SkillPage2 {
                enable: true,
                name: &[67, 67, 67],
                job_style: 13
            }
        );
        assert!(!get_skill_page2(&c, &names, 1).unwrap().enable);
        assert!(get_skill_page2(&c, &names, 5).is_none());
        assert!(get_skill_page2(&c, &names, -1).is_none());
    }

    #[test]
    fn get_skill_stat_point_selection_slots() {
        let mut c = container();
        c.skill_page_property.skill_statpoint_selection = [1, 2, 3, 4, 5];
        let mut h = host();
        for slot in 0..5i8 {
            assert_eq!(get_skill_stat_point_selection(&c, &mut h, slot), Some(slot + 1));
        }
        assert_eq!(get_skill_stat_point_selection(&c, &mut h, 5), None);
        assert_eq!(get_skill_stat_point_selection(&c, &mut h, -1), None);
        assert_eq!(h.calls, ["alert InvalidSlot(5)", "alert InvalidSlot(-1)"]);
    }

    #[test]
    fn rename_skill_page2_branches() {
        let c = container();
        let name = [1u16, 2];
        let mut h = host();
        assert!(rename_skill_page2(&c, &mut h, 0, &name));
        assert_eq!(h.calls, ["modify 0 true 2"]);
        // Page 1 is not enabled: false and no modify.
        let mut h = host();
        assert!(!rename_skill_page2(&c, &mut h, 1, &name));
        assert!(h.calls.is_empty());
        // A page out of range, or an owner that is not a pc.
        let mut h = host();
        assert!(!rename_skill_page2(&c, &mut h, 5, &name));
        assert!(!rename_skill_page2(&c, &mut h, -1, &name));
        h.owner = Some(4 << 48 | 1);
        assert!(!rename_skill_page2(&c, &mut h, 0, &name));
        h.owner = None;
        assert!(!rename_skill_page2(&c, &mut h, 0, &name));
        assert!(h.calls.is_empty());
    }

    fn toggle_record() -> Skill3RecordView {
        Skill3RecordView {
            subtype: 0,
            field_104: 1,
            field_110: 0,
        }
    }

    #[test]
    fn switch_on_toggle_skill_branches() {
        // The record of key 100 is a toggle record and the passive record of (100, 2) is passive.
        let mut c = container();
        let mut h = host();
        h.records = vec![
            (100, toggle_record()),
            (
                passive_key(100, 2),
                Skill3RecordView {
                    subtype: 1,
                    field_104: 0,
                    field_110: 16,
                },
            ),
        ];
        h.job = 9;
        assert!(switch_on_toggle_skill(&mut c, &mut h, 100));
        assert!(c.passive_skill_list.contains_key(&100));
        assert_eq!(h.calls, ["invoke 100", "summoned_job 16"]);
        // A second switch on gives false: the passive list has the skill.
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        // No record: false.
        let mut c = container();
        let mut h = host();
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        // Not confirmed, not in use, unknown skill.
        let mut h = host();
        h.records = vec![(100, toggle_record())];
        c.acquired_skill_list[0].get_mut(&100).unwrap().confirmed = false;
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        c.acquired_skill_list[0].get_mut(&100).unwrap().confirmed = true;
        c.acquired_skill_list[0].get_mut(&100).unwrap().use_ = false;
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 999));
        // The record is not a toggle record.
        c.acquired_skill_list[0].get_mut(&100).unwrap().use_ = true;
        h.records = vec![(
            100,
            Skill3RecordView {
                subtype: 1,
                field_104: 1,
                field_110: 0,
            },
        )];
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        h.records = vec![(
            100,
            Skill3RecordView {
                subtype: 0,
                field_104: 2,
                field_110: 0,
            },
        )];
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
        // The current page is not the page of the skill.
        c.skill_page_property.current_skill_page = 2;
        h.records = vec![(100, toggle_record())];
        assert!(!switch_on_toggle_skill(&mut c, &mut h, 100));
    }

    #[test]
    fn switch_off_toggle_skill_branches() {
        let mut c = container();
        c.passive_skill_list.insert(100, entry(100, true));
        let mut h = host();
        h.records = vec![(100, toggle_record())];
        assert!(switch_off_toggle_skill(&mut c, &mut h, 100));
        assert!(!c.passive_skill_list.contains_key(&100));
        assert_eq!(h.calls, ["collapse 100"]);
        // The passive list has no skill: false.
        assert!(!switch_off_toggle_skill(&mut c, &mut h, 100));
        // Not a toggle record.
        c.passive_skill_list.insert(100, entry(100, true));
        h.records = vec![(
            100,
            Skill3RecordView {
                subtype: 1,
                field_104: 1,
                field_110: 0,
            },
        )];
        assert!(!switch_off_toggle_skill(&mut c, &mut h, 100));
        // No record.
        h.records.clear();
        assert!(!switch_off_toggle_skill(&mut c, &mut h, 100));
        // The collapse always gets the current page from SwitchOff: the skill goes out from any current page.
        c.skill_page_property.current_skill_page = 3;
        h.records = vec![(100, toggle_record())];
        assert!(switch_off_toggle_skill(&mut c, &mut h, 100));
        assert!(!c.passive_skill_list.contains_key(&100));
    }

    #[test]
    fn add_passive_skill_branches() {
        let mut c = container();
        let e = *c.acquired_skill_list[0].get(&100).unwrap();
        // No record: false.
        let mut h = host();
        assert!(!add_passive_skill(&mut c, &mut h, 100, &e));
        assert!(h.calls.is_empty());
        // Not a passive record.
        let mut h = host();
        h.records = vec![(passive_key(100, 2), toggle_record())];
        assert!(!add_passive_skill(&mut c, &mut h, 100, &e));
        // A passive record: invoke and insert.
        let passive = Skill3RecordView {
            subtype: 1,
            field_104: 0,
            field_110: 16,
        };
        let mut h = host();
        h.records = vec![(passive_key(100, 2), passive)];
        assert!(add_passive_skill(&mut c, &mut h, 100, &e));
        assert!(c.passive_skill_list.contains_key(&100));
        assert_eq!(h.calls, ["invoke 100"]);
        // A summoner job sets the summoned job.
        for job in [6, 9] {
            let mut h = host();
            h.job = job;
            h.records = vec![(passive_key(100, 2), passive)];
            assert!(add_passive_skill(&mut c, &mut h, 100, &e));
            assert_eq!(h.calls, ["invoke 100", "summoned_job 16"]);
        }
        // A zero summoned job sets nothing.
        let mut h = host();
        h.job = 6;
        h.records = vec![(
            passive_key(100, 2),
            Skill3RecordView {
                subtype: 1,
                field_104: 0,
                field_110: 0,
            },
        )];
        assert!(add_passive_skill(&mut c, &mut h, 100, &e));
        assert_eq!(h.calls, ["invoke 100"]);
        // Another job sets nothing.
        let mut h = host();
        h.job = 1;
        h.records = vec![(passive_key(100, 2), passive)];
        assert!(add_passive_skill(&mut c, &mut h, 100, &e));
        assert_eq!(h.calls, ["invoke 100"]);
    }

    #[test]
    fn add_skill_pages() {
        let mut c = container();
        let mut h = host();
        add_skill(&mut c, &mut h, 5, 300, entry(300, true));
        assert!(h.calls.is_empty());
        // Page 0 is the current page: addPassiveSkill runs. With a passive record it invokes.
        h.records = vec![(
            passive_key(300, 2),
            Skill3RecordView {
                subtype: 1,
                field_104: 0,
                field_110: 0,
            },
        )];
        add_skill(&mut c, &mut h, 0, 300, entry(300, true));
        assert!(c.acquired_skill_list[0].contains_key(&300));
        assert_eq!(h.calls, ["invoke 300"]);
        // A skill id that is not the data id: the key of the list is the data id.
        add_skill(&mut c, &mut h, 1, 7, entry(301, true));
        assert!(c.acquired_skill_list[1].contains_key(&301));
        // Page 1 is not the current page: no passive add.
        assert_eq!(h.calls, ["invoke 300"]);
    }

    #[test]
    fn collapse_passive_skill_branches() {
        let mut c = container();
        c.passive_skill_list.insert(100, entry(100, true));
        // Another page: false.
        let mut h = host();
        assert!(!collapse_passive_skill(&mut c, &mut h, 1, 100));
        assert!(c.passive_skill_list.contains_key(&100));
        // The current page: collapse, no record.
        assert!(collapse_passive_skill(&mut c, &mut h, 0, 100));
        assert!(!c.passive_skill_list.contains_key(&100));
        assert_eq!(h.calls, ["collapse 100"]);
        // The skill is gone: false.
        assert!(!collapse_passive_skill(&mut c, &mut h, 0, 100));
        // A passive record with a summoned job, for a summoner job.
        c.passive_skill_list.insert(100, entry(100, true));
        h.records = vec![(
            0x1_0000_0064,
            Skill3RecordView {
                subtype: 1,
                field_104: 0,
                field_110: 16,
            },
        )];
        h.job = 9;
        assert!(collapse_passive_skill(&mut c, &mut h, 0, 100));
        assert_eq!(h.calls, ["collapse 100", "collapse 100", "summoned_job 16"]);
        // A record that is not passive, or another job.
        c.passive_skill_list.insert(100, entry(100, true));
        h.records = vec![(0x1_0000_0064, toggle_record())];
        assert!(collapse_passive_skill(&mut c, &mut h, 0, 100));
        assert_eq!(h.calls.len(), 4);
        c.passive_skill_list.insert(100, entry(100, true));
        h.records = vec![(
            0x1_0000_0064,
            Skill3RecordView {
                subtype: 1,
                field_104: 0,
                field_110: 16,
            },
        )];
        h.job = 1;
        assert!(collapse_passive_skill(&mut c, &mut h, 0, 100));
        assert_eq!(h.calls.len(), 5);
    }

    #[test]
    fn update_skill_branches() {
        let mut c = container();
        c.passive_skill_list.insert(100, entry(100, true));
        let mut h = host();
        h.records = vec![(
            passive_key(100, 5),
            Skill3RecordView {
                subtype: 1,
                field_104: 0,
                field_110: 0,
            },
        )];
        assert!(update_skill(&mut c, &mut h, 0, 100, 5, 7, true));
        // The new variation 5 makes the passive key (100, 5): the record is passive and the skill goes in.
        assert!(c.passive_skill_list.contains_key(&100));
        let e = c.acquired_skill_list[0].get(&100).unwrap();
        assert_eq!((e.variation_id, e.level, e.use_), (5, 7, true));
        assert_eq!(h.calls, ["collapse 100", "invoke 100", "update 0 100 5 7 true"]);
        // Not in use: no passive add.
        let mut h = host();
        assert!(update_skill(&mut c, &mut h, 0, 101, 1, 2, false));
        assert_eq!(h.calls, ["update 0 101 1 2 false"]);
        // An unknown skill: false.
        let mut h = host();
        assert!(!update_skill(&mut c, &mut h, 0, 999, 1, 2, false));
        assert!(h.calls.is_empty());
    }

    #[test]
    fn passive_key_layout() {
        assert_eq!(passive_key(0x64, 1), 0x1_0000_0064);
        assert_eq!(passive_key(100, 2), 0x2_0000_0064);
    }
}
