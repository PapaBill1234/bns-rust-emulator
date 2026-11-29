//! `QuestTableImpl.cpp` (lift file `questtableimpl_cpp.cpp`): the sub loaders of the quest table (filter set,
//! reaction set, case, mission step fail, completion, transit, reward arrays).
//!
//! LIFT: a record is the byte buffer of one data element (`DrEl *` in the C++). A record list keeps the
//! offsets into one buffer. The C++ allocates each buffer in the static data memory. Rust owns it in a `Vec`.

use crate::alias_impl::DrAliasMap;
use crate::el_reader_impl::{DrEl, DrTableDef};
use crate::quest_table_impl::QuestTableImpl;
use crate::wide::wcslen;

/// LIFT: PDB globals `anonymous namespace'::*_NAME of QuestTableImpl.obj.
mod names {
    pub(super) const FILTER_SET: &str = "filter-set";
    pub(super) const REACTION_SET: &str = "reaction-set";
    pub(super) const CASE: &str = "case";
    pub(super) const TUTORIAL_CASE: &str = "tutorial-case";
    pub(super) const NEXT_QUEST: &str = "next-quest";
    pub(super) const DESTINATION: &str = "destination";
    pub(super) const COMPLETE: &str = "complete";
    pub(super) const NOT_ACQUIRE: &str = "not-acquire";
    pub(super) const STEP: &str = "step";
    pub(super) const MISSION_STEP_ID: &str = "mission-step-id";
}

/// LIFT: `wcscmp(a, b) == 0` with `b` an ASCII name. The wide text stops at its first 0.
fn name_is(a: &[u16], b: &str) -> bool {
    a[..wcslen(a)].iter().copied().eq(b.encode_utf16())
}

/// PDB: `XmlElement`. The calls of the quest loaders.
pub trait QuestXmlElement: Sized {
    /// PDB: `XmlElement::Name`.
    fn name(&self) -> &[u16];
    /// PDB: `XmlNode::IsValid` (through `XmlElement::ToXmlNode`).
    fn is_valid(&self) -> bool;
    /// PDB: `XmlElement::FirstChildElement` and `XmlElement::NextElement`. The child elements in order.
    fn child_elements(&self) -> &[Self];
}

/// LIFT: the child loop of each loader. It stops at the first child that is not valid.
fn valid_children<E: QuestXmlElement>(element: &E) -> impl Iterator<Item = &E> {
    element.child_elements().iter().take_while(|e| e.is_valid())
}

/// PDB: `DrElReader`. The 2 slots that the quest loaders call.
pub trait QuestElReader<E> {
    /// PDB: `DrElReader::ReadHeader` (slot 2). It fills `header` and gives the element index of the table def.
    fn read_header(&self, element: &E, tabledef: &DrTableDef, header: &mut DrEl) -> i8;
    /// PDB: `DrElReader::ReadEl` (slot 3). It fills `buf` (the record) and gives the element index, or a negative
    /// value on an error.
    fn read_el(
        &self,
        element: &E,
        tabledef: &DrTableDef,
        buf: &mut [u8],
        aliasmap: &mut dyn DrAliasMap,
    ) -> i8;
}

/// PDB: `QuestTableImpl::LoaderContext`.
// LIFT: `_xmlreader` (+0) has no user in the ported loaders. `_loaderdef` (+16) gives only its table def.
pub struct LoaderContext<'a, R> {
    /// PDB: `QuestTableImpl::LoaderContext::_elreader` (+8).
    pub elreader: &'a R,
    /// PDB: `DrLoaderDef::tabledef` of `QuestTableImpl::LoaderContext::_loaderdef` (+16).
    pub tabledef: &'a DrTableDef,
    /// PDB: `QuestTableImpl::LoaderContext::_aliasmap` (+24).
    pub aliasmap: &'a mut dyn DrAliasMap,
}

/// PDB: `QuestFilterSet`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestFilterSet {
    /// PDB: `QuestFilterSet::_filterSetRecord` (+0).
    pub filter_set_record: Vec<u8>,
    /// PDB: `QuestFilterSet::_filterRecords` (+8). All filter records in one buffer.
    pub filter_records: Vec<u8>,
    /// PDB: `QuestFilterSet::_filters` (+16). The offset of each filter in `filter_records`. `None` is null.
    pub filters: Vec<Option<usize>>,
    /// PDB: `QuestFilterSet::_filterCount` (+24).
    pub filter_count: i32,
}

/// PDB: `QuestReactionSet`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestReactionSet {
    /// PDB: `QuestReactionSet::_reactionSetRecord` (+0).
    pub reaction_set_record: Vec<u8>,
    /// PDB: `QuestReactionSet::_reactionRecords` (+8). All reaction records in one buffer.
    pub reaction_records: Vec<u8>,
    /// PDB: `QuestReactionSet::_reactions` (+16). The offset of each reaction in `reaction_records`. `None` is
    /// null.
    pub reactions: Vec<Option<usize>>,
    /// PDB: `QuestReactionSet::_reactionCount` (+24).
    pub reaction_count: i32,
}

/// PDB: `QuestCase::Category`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum QuestCaseCategory {
    /// PDB: `QuestCase::CASE_NORMAL` (0).
    #[default]
    CaseNormal = 0,
    /// PDB: `QuestCase::CASE_TUTORIAL` (1).
    CaseTutorial = 1,
}

/// PDB: `QuestCase`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestCase {
    /// PDB: `QuestCase::_caseCategory` (+0).
    pub case_category: QuestCaseCategory,
    /// PDB: `QuestCase::_caseRecord` (+8).
    pub case_record: Vec<u8>,
    /// PDB: `QuestCase::_filterSetArray` (+16).
    pub filter_set_array: Vec<QuestFilterSet>,
    /// PDB: `QuestCase::_filterSetNum` (+24).
    pub filter_set_num: i32,
    /// PDB: `QuestCase::_reactionSetArray` (+32).
    pub reaction_set_array: Vec<QuestReactionSet>,
    /// PDB: `QuestCase::_reactionSetNum` (+40).
    pub reaction_set_num: i32,
}

/// PDB: `MissionStepFail`.
// LIFT: `_questDecision` (+24) has no user in the ported loaders. The C++ sets it to null.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MissionStepFail {
    /// PDB: `MissionStepFail::_failRecord` (+0).
    pub fail_record: Vec<u8>,
    /// PDB: `MissionStepFail::_caseArray` (+8).
    pub case_array: Vec<QuestCase>,
    /// PDB: `MissionStepFail::_caseNum` (+16).
    pub case_num: i32,
}

/// LIFT: the size of `Quest::_missionStepFailArray` (+464).
pub const MISSION_STEP_MAX: usize = 16;

/// PDB: `Completion`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Completion {
    /// PDB: `Completion::_nextQuestRecordArray` (+0). `None` is a null entry.
    pub next_quest_record_array: Vec<Option<Vec<u8>>>,
    /// PDB: `Completion::_nextQuestNum` (+8).
    pub next_quest_num: i32,
}

/// PDB: `Transit`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transit {
    /// PDB: `Transit::_transitRecord` (+0).
    pub transit_record: Option<Vec<u8>>,
    /// PDB: `Transit::_destination` (+8). Index `missionStepId - 1`.
    pub destination: [Option<Vec<u8>>; MISSION_STEP_MAX],
    /// PDB: `Transit::_complete` (+136).
    pub complete: Option<Vec<u8>>,
    /// PDB: `Transit::_notAcquire` (+144).
    pub not_acquire: Option<Vec<u8>>,
}

/// PDB: `QuestReward`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestReward {
    /// PDB: `QuestReward::_basicRecord` (+0).
    pub basic_record: Option<Vec<u8>>,
    /// PDB: `QuestReward::_fixedRewardRecordArray` (+8).
    pub fixed_reward_record_array: Vec<Option<Vec<u8>>>,
    /// PDB: `QuestReward::_fixedRewardNum` (+16).
    pub fixed_reward_num: i32,
    /// PDB: `QuestReward::_optionalRewardRecordArray` (+24).
    pub optional_reward_record_array: Vec<Option<Vec<u8>>>,
    /// PDB: `QuestReward::_optionalRewardNum` (+32).
    pub optional_reward_num: i32,
}

/// LIFT: the record set that `loadFilterSet` and `loadReactionSet` fill. The 2 C++ bodies are the same code.
#[derive(Default)]
struct RecordSet {
    set_record: Vec<u8>,
    records: Vec<u8>,
    list: Vec<Option<usize>>,
    count: i32,
}

/// LIFT: the count of an array that the C++ allocates for `n` entries.
fn array_len(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

impl<Q> QuestTableImpl<Q> {
    /// LIFT: the `ReadHeader` into `_el`, the zero record of `_el.size` and the `ReadEl` into it. Each loader
    /// has this inlined code. It gives the element index and the record.
    fn read_record<E, R: QuestElReader<E>>(
        &mut self,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> (i8, Vec<u8>) {
        let index = ctx.elreader.read_header(element, ctx.tabledef, &mut self.el);
        let mut record = vec![0u8; usize::from(self.el.size)];
        ctx.elreader
            .read_el(element, ctx.tabledef, &mut record, &mut *ctx.aliasmap);
        (index, record)
    }

    /// LIFT: the shared body of `loadFilterSet` and `loadReactionSet`.
    fn load_record_set<E, R>(
        &mut self,
        set: &mut RecordSet,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        let (_, record) = self.read_record(element, ctx);
        set.set_record = record;
        let mut count = 0i32;
        let mut total = 0i32;
        for e in valid_children(element) {
            let mut header = DrEl::default();
            ctx.elreader.read_header(e, ctx.tabledef, &mut header);
            if header.subtype < 0 {
                return false;
            }
            count += 1;
            total += i32::from(header.size);
        }
        set.records = vec![0u8; array_len(total)];
        set.count = count;
        set.list = vec![None; array_len(count)];
        let mut offset = 0usize;
        let mut index = 0usize;
        for e in valid_children(element) {
            // ❓ The C++ gives `total - offset` as the size with no check. The port gives an empty buffer past the
            // end.
            let len = set.records.len();
            let buf = set.records.get_mut(offset.min(len)..).unwrap_or_default();
            if ctx.elreader.read_el(e, ctx.tabledef, buf, &mut *ctx.aliasmap) >= 0 {
                let size = DrEl::size_of_record(buf);
                if let Some(slot) = set.list.get_mut(index) {
                    *slot = Some(offset);
                }
                index += 1;
                offset += usize::from(size);
            }
        }
        true
    }

    /// PDB: `QuestTableImpl::loadFilterSet` (GameDaemon 0x6f7440). It reads the set record and each filter record.
    /// A child with a negative subtype stops the load with `false`.
    pub fn load_filter_set<E, R>(
        &mut self,
        filter_set: &mut QuestFilterSet,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        let mut set = RecordSet::default();
        let result = self.load_record_set(&mut set, element, ctx);
        filter_set.filter_set_record = set.set_record;
        if result {
            filter_set.filter_records = set.records;
            filter_set.filters = set.list;
            filter_set.filter_count = set.count;
        }
        result
    }

    /// PDB: `QuestTableImpl::loadReactionSet` (GameDaemon 0x6f76b0). It reads the set record and each reaction
    /// record. A child with a negative subtype stops the load with `false`.
    pub fn load_reaction_set<E, R>(
        &mut self,
        reaction_set: &mut QuestReactionSet,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        let mut set = RecordSet::default();
        let result = self.load_record_set(&mut set, element, ctx);
        reaction_set.reaction_set_record = set.set_record;
        if result {
            reaction_set.reaction_records = set.records;
            reaction_set.reactions = set.list;
            reaction_set.reaction_count = set.count;
        }
        result
    }

    /// PDB: `QuestTableImpl::loadCase` (GameDaemon 0x6f7920). It reads the case record and loads each
    /// `filter-set` and `reaction-set` child. The result is always `true`.
    pub fn load_case<E, R>(
        &mut self,
        quest_case: &mut QuestCase,
        case_category: QuestCaseCategory,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        quest_case.case_category = case_category;
        let (_, record) = self.read_record(element, ctx);
        quest_case.case_record = record;
        let filter_set_count = valid_children(element)
            .filter(|e| name_is(e.name(), names::FILTER_SET))
            .count();
        let reaction_set_count = valid_children(element)
            .filter(|e| name_is(e.name(), names::REACTION_SET))
            .count();
        if filter_set_count > 0 {
            quest_case.filter_set_num = i32::try_from(filter_set_count).unwrap_or(i32::MAX);
            quest_case.filter_set_array = vec![QuestFilterSet::default(); filter_set_count];
        }
        if reaction_set_count > 0 {
            quest_case.reaction_set_num = i32::try_from(reaction_set_count).unwrap_or(i32::MAX);
            quest_case.reaction_set_array = vec![QuestReactionSet::default(); reaction_set_count];
        }
        let mut filter_set_index = 0usize;
        let mut reaction_set_index = 0usize;
        for e in valid_children(element) {
            if name_is(e.name(), names::FILTER_SET) {
                let mut set = std::mem::take(&mut quest_case.filter_set_array[filter_set_index]);
                self.load_filter_set(&mut set, e, ctx);
                quest_case.filter_set_array[filter_set_index] = set;
                filter_set_index += 1;
            } else if name_is(e.name(), names::REACTION_SET) {
                let mut set = std::mem::take(&mut quest_case.reaction_set_array[reaction_set_index]);
                self.load_reaction_set(&mut set, e, ctx);
                quest_case.reaction_set_array[reaction_set_index] = set;
                reaction_set_index += 1;
            }
        }
        true
    }

    /// PDB: `QuestTableImpl::loadMissionStepFail` (GameDaemon 0x6f7c00). It reads the fail record, writes the
    /// step id into its `step` attribute, loads each `case` and `tutorial-case` child and puts the result into
    /// `Quest::_missionStepFailArray[missionStepId - 1]` (`mission_step_fail_array`).
    pub fn load_mission_step_fail<E, R>(
        &mut self,
        mission_step_fail_array: &mut [Option<MissionStepFail>; MISSION_STEP_MAX],
        mission_step_id: i8,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        let mut fail = MissionStepFail::default();
        let (el_index, record) = self.read_record(element, ctx);
        fail.fail_record = record;
        // ❓ The C++ reads `tabledef->el[elIndex]` with no check. The port skips a missing element def.
        if let Some(eldef) = usize::try_from(el_index)
            .ok()
            .and_then(|i| ctx.tabledef.el.get(i))
        {
            let attrs = &eldef.body.attr;
            for attr in attrs
                .iter()
                .take(usize::try_from(eldef.body.attrcount).unwrap_or(0))
            {
                if name_is(&attr.name, names::STEP)
                    && let Some(b) = fail.fail_record.get_mut(usize::from(attr.offset))
                {
                    *b = mission_step_id.cast_unsigned();
                }
            }
        }
        let case_count = valid_children(element)
            .filter(|e| name_is(e.name(), names::CASE) || name_is(e.name(), names::TUTORIAL_CASE))
            .count();
        if case_count > 0 {
            fail.case_num = i32::try_from(case_count).unwrap_or(i32::MAX);
            fail.case_array = vec![QuestCase::default(); case_count];
        }
        let mut case_index = 0usize;
        for e in valid_children(element) {
            let category = if name_is(e.name(), names::CASE) {
                QuestCaseCategory::CaseNormal
            } else if name_is(e.name(), names::TUTORIAL_CASE) {
                QuestCaseCategory::CaseTutorial
            } else {
                continue;
            };
            let mut quest_case = std::mem::take(&mut fail.case_array[case_index]);
            self.load_case(&mut quest_case, category, e, ctx);
            fail.case_array[case_index] = quest_case;
            case_index += 1;
        }
        // ❓ The C++ writes `_missionStepFailArray[missionStepId - 1]` with no range check. The port drops a fail
        // with a step id out of 1..=16.
        let slot = usize::try_from(i32::from(mission_step_id) - 1)
            .ok()
            .and_then(|i| mission_step_fail_array.get_mut(i));
        if let Some(slot) = slot {
            *slot = Some(fail);
        }
        true
    }

    /// PDB: `QuestTableImpl::loadCompletion` (GameDaemon 0x6f7f20). It reads the record of each `next-quest`
    /// child. The result is always `true`.
    pub fn load_completion<E, R>(
        &mut self,
        completion: &mut Completion,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        let next_quest_count = valid_children(element)
            .filter(|e| name_is(e.name(), names::NEXT_QUEST))
            .count();
        if next_quest_count > 0 {
            completion.next_quest_num = i32::try_from(next_quest_count).unwrap_or(i32::MAX);
            completion.next_quest_record_array = vec![None; next_quest_count];
        }
        let mut index = 0usize;
        for e in valid_children(element) {
            if name_is(e.name(), names::NEXT_QUEST) {
                let (_, record) = self.read_record(e, ctx);
                if let Some(slot) = completion.next_quest_record_array.get_mut(index) {
                    *slot = Some(record);
                }
                index += 1;
            }
        }
        true
    }

    /// PDB: `QuestTableImpl::loadTransit` (GameDaemon 0x6f8130). It clears the destinations and reads each child:
    /// a `destination` with a `mission-step-id` in 1..=16, the first `complete` and the first `not-acquire`.
    /// It frees any other record. The result is always `true`.
    pub fn load_transit<E, R>(
        &mut self,
        transit: &mut Transit,
        element: &E,
        ctx: &mut LoaderContext<'_, R>,
    ) -> bool
    where
        E: QuestXmlElement,
        R: QuestElReader<E>,
    {
        transit.destination = Default::default();
        for e in valid_children(element) {
            let (el_index, record) = self.read_record(e, ctx);
            let name = e.name();
            if name_is(name, names::DESTINATION) {
                let mut step_id = 0i8;
                // ❓ The C++ reads `tabledef->el[elIndex]` with no check. The port uses step id 0 for a missing
                // element def.
                if let Some(eldef) = usize::try_from(el_index)
                    .ok()
                    .and_then(|i| ctx.tabledef.el.get(i))
                {
                    let count = usize::try_from(eldef.body.attrcount).unwrap_or(0);
                    for attr in eldef.body.attr.iter().take(count) {
                        if name_is(&attr.name, names::MISSION_STEP_ID) {
                            step_id = record
                                .get(usize::from(attr.offset))
                                .map_or(0, |b| b.cast_signed());
                        }
                    }
                }
                if step_id <= 0 || step_id.cast_unsigned() > 0x10 {
                    continue;
                }
                transit.destination[usize::from(step_id.cast_unsigned()) - 1] = Some(record);
            } else if name_is(name, names::COMPLETE) {
                if transit.complete.is_none() {
                    transit.complete = Some(record);
                }
            } else if name_is(name, names::NOT_ACQUIRE) && transit.not_acquire.is_none() {
                transit.not_acquire = Some(record);
            }
        }
        true
    }

    /// PDB: `QuestTableImpl::allocQuestRewardContents` (GameDaemon 0x6f83d0). It makes the null arrays of the
    /// fixed and the optional rewards. `None` as the reward is the null pointer.
    pub fn alloc_quest_reward_contents(
        &mut self,
        quest_reward: Option<&mut QuestReward>,
        basic_reward_num: i32,
        fixed_reward_num: i32,
        optional_reward_num: i32,
    ) -> bool {
        let Some(reward) = quest_reward else {
            return false;
        };
        if basic_reward_num > 0 {
            reward.basic_record = None;
        }
        if fixed_reward_num > 0 {
            reward.fixed_reward_num = fixed_reward_num;
            reward.fixed_reward_record_array = vec![None; array_len(fixed_reward_num)];
        }
        if optional_reward_num > 0 {
            reward.optional_reward_num = optional_reward_num;
            reward.optional_reward_record_array = vec![None; array_len(optional_reward_num)];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alias_impl::DrAliasMapImpl;
    use crate::el_reader_impl::{DrAttrDef, DrElBodyDef, DrElDef};
    use crate::wide::utf16;

    /// A test element: the name, the record header and the value byte at offset 6.
    struct Node {
        name: Vec<u16>,
        valid: bool,
        subtype: i16,
        size: u16,
        value: u8,
        children: Vec<Node>,
    }

    fn node(name: &str, size: u16, value: u8, children: Vec<Node>) -> Node {
        Node {
            name: utf16(name),
            valid: true,
            subtype: 0,
            size,
            value,
            children,
        }
    }

    impl QuestXmlElement for Node {
        fn name(&self) -> &[u16] {
            &self.name
        }
        fn is_valid(&self) -> bool {
            self.valid
        }
        fn child_elements(&self) -> &[Self] {
            &self.children
        }
    }

    struct Reader;

    impl QuestElReader<Node> for Reader {
        fn read_header(&self, element: &Node, _: &DrTableDef, header: &mut DrEl) -> i8 {
            *header = DrEl {
                r#type: 0,
                subtype: element.subtype,
                size: element.size,
            };
            0
        }
        fn read_el(&self, element: &Node, _: &DrTableDef, buf: &mut [u8], _: &mut dyn DrAliasMap) -> i8 {
            if buf.len() < usize::from(element.size) || element.size < 7 {
                return -1;
            }
            buf[4..6].copy_from_slice(&element.size.to_le_bytes());
            buf[6] = element.value;
            0
        }
    }

    fn tabledef(attr: &str) -> DrTableDef {
        DrTableDef {
            el: vec![DrElDef {
                body: DrElBodyDef {
                    attr: vec![DrAttrDef {
                        name: utf16(attr),
                        offset: 6,
                        ..DrAttrDef::default()
                    }],
                    attrcount: 1,
                    ..DrElBodyDef::default()
                },
                ..DrElDef::default()
            }],
            elcount: 1,
            ..DrTableDef::default()
        }
    }

    fn run<T>(
        attr: &str,
        f: impl FnOnce(&mut QuestTableImpl<u32>, &mut LoaderContext<'_, Reader>) -> T,
    ) -> T {
        let def = tabledef(attr);
        let mut alias = DrAliasMapImpl::new();
        let mut ctx = LoaderContext {
            elreader: &Reader,
            tabledef: &def,
            aliasmap: &mut alias,
        };
        let mut table = QuestTableImpl::new();
        f(&mut table, &mut ctx)
    }

    #[test]
    fn filter_set_packs_records() {
        let set_el = node(
            "filter-set",
            8,
            1,
            vec![node("filter", 8, 2, vec![]), node("filter", 10, 3, vec![]), {
                let mut n = node("filter", 8, 4, vec![]);
                n.valid = false;
                n
            }],
        );
        let mut set = QuestFilterSet::default();
        assert!(run("x", |t, ctx| t.load_filter_set(&mut set, &set_el, ctx)));
        assert_eq!(set.filter_set_record[6], 1);
        assert_eq!(set.filter_count, 2, "the invalid child stops the loop");
        assert_eq!(set.filter_records.len(), 18);
        assert_eq!(set.filters, vec![Some(0), Some(8)]);
        assert_eq!(set.filter_records[8 + 6], 3);
    }

    #[test]
    fn reaction_set_negative_subtype_fails() {
        let mut child = node("reaction", 8, 2, vec![]);
        child.subtype = -1;
        let el = node("reaction-set", 8, 1, vec![child]);
        let mut set = QuestReactionSet::default();
        assert!(!run("x", |t, ctx| t.load_reaction_set(&mut set, &el, ctx)));
        assert_eq!(set.reaction_set_record.len(), 8);
        assert_eq!(set.reaction_count, 0);
    }

    #[test]
    fn case_and_mission_step_fail() {
        let case = node(
            "case",
            8,
            0,
            vec![
                node("filter-set", 8, 1, vec![node("f", 8, 5, vec![])]),
                node("reaction-set", 8, 2, vec![]),
                node("other", 8, 0, vec![]),
            ],
        );
        let fail_el = node(
            "fail",
            8,
            0,
            vec![case, node("tutorial-case", 8, 0, vec![]), node("x", 8, 0, vec![])],
        );
        let mut fails: [Option<MissionStepFail>; MISSION_STEP_MAX] = Default::default();
        assert!(run("step", |t, ctx| t
            .load_mission_step_fail(&mut fails, 3, &fail_el, ctx)));
        let fail = fails[2].clone().unwrap_or_default();
        assert_eq!(fail.fail_record[6], 3, "the step attribute");
        assert_eq!(fail.case_num, 2);
        assert_eq!(fail.case_array[1].case_category, QuestCaseCategory::CaseTutorial);
        let first = &fail.case_array[0];
        assert_eq!((first.filter_set_num, first.reaction_set_num), (1, 1));
        assert_eq!(first.filter_set_array[0].filter_count, 1);
        assert!(run("step", |t, ctx| t
            .load_mission_step_fail(&mut fails, 17, &fail_el, ctx)));
        assert!(
            fails.iter().filter(|f| f.is_some()).count() == 1,
            "id 17 is out of the array"
        );
    }

    #[test]
    fn completion_reads_next_quests() {
        let el = node(
            "completion",
            0,
            0,
            vec![
                node("next-quest", 8, 7, vec![]),
                node("x", 8, 0, vec![]),
                node("next-quest", 8, 9, vec![]),
            ],
        );
        let mut c = Completion::default();
        assert!(run("x", |t, ctx| t.load_completion(&mut c, &el, ctx)));
        assert_eq!(c.next_quest_num, 2);
        let values: Vec<u8> = c.next_quest_record_array.iter().flatten().map(|r| r[6]).collect();
        assert_eq!(values, vec![7, 9]);
    }

    #[test]
    fn transit_slots() {
        let el = node(
            "transit",
            0,
            0,
            vec![
                node("destination", 8, 2, vec![]),
                node("destination", 8, 0, vec![]),
                node("destination", 8, 17, vec![]),
                node("complete", 8, 1, vec![]),
                node("complete", 8, 9, vec![]),
                node("not-acquire", 8, 4, vec![]),
                node("other", 8, 4, vec![]),
            ],
        );
        let mut transit = Transit::default();
        transit.destination[5] = Some(vec![1]);
        assert!(run("mission-step-id", |t, ctx| t.load_transit(
            &mut transit,
            &el,
            ctx
        )));
        assert_eq!(transit.destination.iter().filter(|d| d.is_some()).count(), 1);
        assert!(transit.destination[1].is_some());
        assert_eq!(
            transit.complete.as_ref().map(|r| r[6]),
            Some(1),
            "the first complete stays"
        );
        assert!(transit.not_acquire.is_some() && transit.transit_record.is_none());
    }

    #[test]
    fn reward_arrays() {
        let mut t = QuestTableImpl::<u32>::new();
        assert!(!t.alloc_quest_reward_contents(None, 1, 1, 1));
        let mut r = QuestReward {
            basic_record: Some(vec![1]),
            ..QuestReward::default()
        };
        assert!(t.alloc_quest_reward_contents(Some(&mut r), 1, 2, 0));
        assert_eq!(r.basic_record, None);
        assert_eq!((r.fixed_reward_num, r.fixed_reward_record_array.len()), (2, 2));
        assert_eq!(
            (r.optional_reward_num, r.optional_reward_record_array.len()),
            (0, 0)
        );
    }
}
