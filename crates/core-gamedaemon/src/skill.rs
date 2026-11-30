//! `Skill.cpp` (lift file `skill.cpp`): the skill lookups and the skill page getters of `SkillContainer`. The
//! functions of card gd-12 are in `skill_container.rs`.

use std::collections::BTreeMap;

/// LIFT: the length of `SkillContainer::candidateSkillList` (skill.h, `SkillList [5]`).
pub const SKILL_PAGE_COUNT: usize = 5;

/// PDB: `SkillContainer::SkillList`. The C++ map has `unsigned int` keys (the skill id).
///
/// LIFT: `E` is the skill entry handle (the C++ `SkillEntry *`).
pub type SkillList<E> = BTreeMap<u32, E>;

/// PDB: `SkillPage::__default__`. Only the fields that the ported getters read.
///
/// LIFT: the lift reads `SkillContainer::skillPageProperty.Default` through a view (skill.h,
/// `SkillPageDefaultView`). The C++ `skill_page_enableN` fields are 1-bit fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillPageDefault {
    /// PDB: `SkillPage::__default__::current_skill_page` (+0x4).
    pub current_skill_page: i8,
    /// PDB: `SkillPage::__default__::skill_page_enable1` .. `skill_page_enable5` (+0x5, +0x48, +0x8C, +0xD0,
    /// +0x114).
    pub skill_page_enable: [bool; SKILL_PAGE_COUNT],
    /// PDB: `SkillPage::__default__::skill_page_job_style1` .. `skill_page_job_style5` (+0x163 to +0x167).
    pub skill_page_job_style: [i8; SKILL_PAGE_COUNT],
    /// PDB: `SkillPage::__default__::skill_statpoint_selection_1` .. `_5` (+0x15E to +0x162).
    pub skill_statpoint_selection: [i8; SKILL_PAGE_COUNT],
}

/// PDB: `SkillContainer`.
///
/// LIFT: only the fields that the ported functions read. The other fields come with later cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillContainer<E> {
    /// PDB: `SkillContainer::acquiredSkillList` (+0x8). One list for each skill page. The key is the skill id.
    pub acquired_skill_list: [SkillList<E>; SKILL_PAGE_COUNT],
    /// PDB: `SkillContainer::candidateSkillList` (+0xA8). One list for each skill page.
    pub candidate_skill_list: [SkillList<E>; SKILL_PAGE_COUNT],
    /// PDB: `SkillContainer::passiveSkillList` (+0x148).
    pub passive_skill_list: SkillList<E>,
    /// PDB: `SkillContainer::skillPageProperty` (+0x168, `SkillPage`). Only the `Default` part.
    pub skill_page_property: SkillPageDefault,
}

impl<E> Default for SkillContainer<E> {
    fn default() -> Self {
        Self {
            acquired_skill_list: std::array::from_fn(|_| SkillList::new()),
            candidate_skill_list: std::array::from_fn(|_| SkillList::new()),
            passive_skill_list: SkillList::new(),
            skill_page_property: SkillPageDefault::default(),
        }
    }
}

impl<E> SkillContainer<E> {
    /// PDB: `SkillContainer::FindInPassiveSkills` (GameDaemon 0x58e8f0). True when the passive list has the
    /// skill.
    // PARITY: the C++ converts the `int` id to the `unsigned int` key (same bits).
    pub fn find_in_passive_skills(&self, skill_id: i32) -> bool {
        self.passive_skill_list.contains_key(&skill_id.cast_unsigned())
    }

    /// PDB: `SkillContainer::GetSkillPageEnable` (GameDaemon 0x58ebe0).
    ///
    /// The pages 0 to 4 give their enable flag. Any other page gives false.
    pub fn get_skill_page_enable(&self, page: i8) -> bool {
        // This getter counts the pages from 0. `GetCurrentSkillPageJobStyle` counts them from 1 (C++ as is).
        match usize::try_from(page) {
            Ok(i) if i < SKILL_PAGE_COUNT => self.skill_page_property.skill_page_enable[i],
            _ => false,
        }
    }

    /// PDB: `SkillContainer::GetCurrentSkillPageJobStyle` (GameDaemon 0x58fc70).
    ///
    /// The current pages 1 to 5 give the job style of that page. Any other page gives 0.
    // ❓ The 2019 body can be an inlined `GetSkillPageJobStyle(current_skill_page)` (lift comment).
    pub fn get_current_skill_page_job_style(&self) -> i8 {
        let page = self.skill_page_property.current_skill_page;
        match usize::try_from(page) {
            Ok(i) if (1..=SKILL_PAGE_COUNT).contains(&i) => {
                self.skill_page_property.skill_page_job_style[i - 1]
            }
            _ => 0,
        }
    }

    /// PDB: `SkillContainer::isCandidateSkill` (GameDaemon 0x595430). True when the candidate list of the page
    /// has the skill.
    // LIFT: the C++ does not test the page bounds (undefined behaviour for a page out of 0 to 4). The port gives
    // false for such a page (R3).
    pub fn is_candidate_skill(&self, page: i8, skill_id: i32) -> bool {
        usize::try_from(page)
            .ok()
            .and_then(|i| self.candidate_skill_list.get(i))
            .is_some_and(|list| list.contains_key(&skill_id.cast_unsigned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_in_passive_skills_hit_and_miss() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.passive_skill_list.insert(100, 1);
        c.passive_skill_list.insert(u32::MAX, 2);
        assert!(c.find_in_passive_skills(100));
        assert!(c.find_in_passive_skills(-1));
        assert!(!c.find_in_passive_skills(101));
    }

    #[test]
    fn get_skill_page_enable_pages() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.skill_page_property.skill_page_enable = [true, false, true, false, true];
        assert!(c.get_skill_page_enable(0));
        assert!(!c.get_skill_page_enable(1));
        assert!(c.get_skill_page_enable(2));
        assert!(!c.get_skill_page_enable(3));
        assert!(c.get_skill_page_enable(4));
    }

    #[test]
    fn get_skill_page_enable_other() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.skill_page_property.skill_page_enable = [true; SKILL_PAGE_COUNT];
        assert!(!c.get_skill_page_enable(5));
        assert!(!c.get_skill_page_enable(-1));
    }

    #[test]
    fn get_current_skill_page_job_style_pages() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.skill_page_property.skill_page_job_style = [11, 12, 13, 14, 15];
        for (page, style) in [(1, 11), (2, 12), (3, 13), (4, 14), (5, 15)] {
            c.skill_page_property.current_skill_page = page;
            assert_eq!(c.get_current_skill_page_job_style(), style);
        }
    }

    #[test]
    fn get_current_skill_page_job_style_other() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.skill_page_property.skill_page_job_style = [11, 12, 13, 14, 15];
        for page in [0, 6, -1] {
            c.skill_page_property.current_skill_page = page;
            assert_eq!(c.get_current_skill_page_job_style(), 0);
        }
    }

    #[test]
    fn is_candidate_skill_pages() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.candidate_skill_list[2].insert(500, 1);
        assert!(c.is_candidate_skill(2, 500));
        assert!(!c.is_candidate_skill(1, 500));
        assert!(!c.is_candidate_skill(2, 501));
    }

    #[test]
    fn is_candidate_skill_page_out_of_range() {
        let mut c: SkillContainer<u8> = SkillContainer::default();
        c.candidate_skill_list[4].insert(500, 1);
        assert!(c.is_candidate_skill(4, 500));
        assert!(!c.is_candidate_skill(5, 500));
        assert!(!c.is_candidate_skill(-1, 500));
    }
}
