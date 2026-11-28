//! Small GameDaemon functions of card gd-4 from many C++ files: `CombatSequence.cpp`, `MysteriousStore.cpp`,
//! `PartyAuction.cpp`, `ChallengeParty.cpp`, `Inventory.cpp`, `GameTran.h`, `Property.cpp`, `GeoWorld.h`,
//! `LeadTheBallManager.cpp` and `OccupationWarManager.cpp`.
//!
//! LIFT: each function is one to ten lines. One module keeps them together; each class has its own type.

use std::collections::BTreeMap;

/// PDB: `ActionClass::ACTION_SKILL` (the value 6).
pub const ACTION_SKILL: i32 = 6;

/// PDB: `CombatSequence` (only the fields that `registerLastAction` writes). `A` is the action id and `S` the
/// combat sequence action id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CombatSequence<A, S> {
    /// PDB: `CombatSequence::_skillCooldownDuration`.
    pub skill_cooldown_duration: i32,
    /// PDB: `CombatSequence::_skillCooldownStart`.
    pub skill_cooldown_start: i64,
    /// PDB: `CombatSequence::_lastActionSeq`. `None` is a null pointer.
    pub last_action_seq: Option<S>,
    /// PDB: `CombatSequence::_lastAction`. `None` is a null pointer.
    pub last_action: Option<A>,
    /// PDB: `CombatSequence::_inComboSequence`.
    pub in_combo_sequence: bool,
}

impl<A: Copy, S: Copy> CombatSequence<A, S> {
    /// PDB: `CombatSequence::registerLastAction` (GameDaemon 0x408970).
    ///
    /// `action` is the action and its `Action::_actionClass`. `action_seq` is the sequence action and its
    /// `combo_skip_count`. The first action stays the last action. An action that is not a skill clears the skill
    /// cool down. The result is the action.
    pub fn register_last_action(
        &mut self,
        action: Option<(A, i32)>,
        action_seq: S,
        combo_skip_count: i8,
    ) -> Option<A> {
        let (id, action_class) = action?;
        if self.last_action_seq.is_none() {
            self.last_action_seq = Some(action_seq);
            self.last_action = Some(id);
        }
        if action_class != ACTION_SKILL {
            self.skill_cooldown_duration = 0;
            self.skill_cooldown_start = 0;
        }
        self.in_combo_sequence = combo_skip_count > 0;
        Some(id)
    }
}

/// PDB: `MysteriousStore` (only `_authorizedPcdbid`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MysteriousStore {
    /// PDB: `MysteriousStore::_authorizedPcdbid`.
    pub authorized_pcdbid: [u64; 24],
}

impl MysteriousStore {
    /// PDB: `MysteriousStore::IsAuthorizedMember` (GameDaemon 0x16d9c0).
    pub fn is_authorized_member(&self, pcdbid: u64) -> bool {
        if self.authorized_pcdbid.contains(&pcdbid) {
            return true;
        }
        tracing::error!(
            "[mysterious store], cannot find pc in authorized member, pcdbid:0x{:X}",
            pcdbid
        );
        false
    }
}

/// PDB: `PartyAuction::AuctionItem` (only `page`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuctionItem {
    /// PDB: `AuctionItem::page`.
    pub page: i8,
}

/// PDB: `PartyAuction::AuctionMember`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuctionMember {
    /// PDB: `AuctionMember::pc`. The pc id. `None` is a null pointer.
    pub pc: Option<u64>,
    /// PDB: `AuctionMember::pass`.
    pub pass: bool,
    /// PDB: `AuctionMember::page`.
    pub page: i8,
}

/// PDB: `PartyAuction` (only the fields that `checkAuth` reads).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartyAuction {
    /// PDB: `PartyAuction::_auctionItems`.
    pub auction_items: [AuctionItem; 16],
    /// PDB: `PartyAuction::_currentAuctionIndex`.
    pub current_auction_index: i8,
    /// PDB: `PartyAuction::_members`.
    pub members: [AuctionMember; 6],
    /// PDB: `PartyAuction::_memberCount`.
    pub member_count: i8,
}

impl PartyAuction {
    /// PDB: `PartyAuction::checkAuth` (GameDaemon 0x1736c0).
    ///
    /// A member in range with a pc may bid when the page of the current item is not below the page of the member.
    // LIFT: the C++ does not check the current auction index. An index out of range gives false.
    pub fn check_auth(&self, member_index: i32) -> bool {
        if member_index < 0 || member_index >= i32::from(self.member_count) {
            return false;
        }
        let Some(member) = usize::try_from(member_index)
            .ok()
            .and_then(|i| self.members.get(i))
        else {
            return false;
        };
        if member.pc.is_none() {
            return false;
        }
        usize::try_from(self.current_auction_index)
            .ok()
            .and_then(|i| self.auction_items.get(i))
            .is_some_and(|item| item.page >= member.page)
    }
}

/// PDB: `ChallengePartyManager`. `P` is the challenge party.
// LIFT: `_challengePartyMgrCS` is a no-op. The caller holds `&mut self`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChallengePartyManager<P> {
    /// PDB: `ChallengePartyManager::_lastRankingLogId`.
    pub last_ranking_log_id: i64,
    /// PDB: `ChallengePartyManager::_challengePartyList`.
    pub challenge_party_list: BTreeMap<i64, P>,
}

impl<P> ChallengePartyManager<P> {
    /// PDB: `ChallengePartyManager::Initialize` (GameDaemon 0x6aed0). It clears the list and is always a success.
    pub fn initialize(&mut self) -> bool {
        self.challenge_party_list.clear();
        tracing::debug!("[{}], {}", "challenge-party", "ChallengePartyManager::Initialize");
        true
    }
}

/// PDB: `InventoryCacheUpdate`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventoryCacheUpdate;

impl InventoryCacheUpdate {
    /// PDB: `InventoryCacheUpdate::AddChange` (GameDaemon 0x4bea20). The 2019 build has an empty body.
    pub fn add_change<I>(&mut self, _item: Option<&I>) {}
}

/// PDB: `GameTran` (the `work` slot and `run`).
///
/// LIFT: a second trait next to `game_tran::GameTran`. The param is a `void *` in the C++.
pub trait GameTranWork {
    /// The param type of `work`.
    type Param;

    /// PDB: `GameTran::work` (pure virtual).
    fn work(&mut self, op: i32, param: &mut Self::Param) -> bool;

    /// PDB: `GameTran::run` (GameDaemon 0x27e50). A plain forward to `work`.
    fn run(&mut self, op: i32, param: &mut Self::Param) -> bool {
        self.work(op, param)
    }
}

/// PDB: `SyncDef` (only `id`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncDef {
    /// PDB: `SyncDef::id` (+0).
    pub id: u8,
}

/// PDB: `Property::findMaxId` (GameDaemon 0x68ba10, the `SyncDef` overload).
///
/// The result is the highest id plus 1 (as a byte).
// PARITY: an id of 4 or more logs "== CRASH == ASSERT CRASH" and the C++ stops the daemon (`MakeCrash`). The
// port logs the line and gives `None`.
pub fn property_find_max_id(sdef: &[SyncDef]) -> Option<u8> {
    let mut id = 0u8;
    for def in sdef {
        if def.id >= 4 {
            tracing::error!("== CRASH == ASSERT CRASH");
            return None;
        }
        id = id.max(def.id);
    }
    Some(id.wrapping_add(1))
}

/// PDB: `ObjIndex16List`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjIndex16List {
    /// PDB: `ObjIndex16List::count`.
    pub count: i16,
    /// PDB: `ObjIndex16List::list`. Empty is a null pointer.
    pub list: Vec<u16>,
}

/// PDB: `ObjIndexList`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjIndexList {
    /// PDB: `ObjIndexList::count`.
    pub count: i8,
    /// PDB: `ObjIndexList::list`. Empty is a null pointer.
    pub list: Vec<u32>,
}

/// PDB: `GeoCube`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoCube {
    /// PDB: `GeoCube::index`.
    pub index: i32,
    /// PDB: `GeoCube::nearbyCount`.
    pub nearby_count: i32,
    /// PDB: `GeoCube::nearby`.
    pub nearby: [i32; 9],
    /// PDB: `GeoCube::checkEnvObjs`.
    pub check_env_objs: ObjIndex16List,
    /// PDB: `GeoCube::visibleEnvObjs`.
    pub visible_env_objs: ObjIndex16List,
    /// PDB: `GeoCube::gatherSources`.
    pub gather_sources: ObjIndexList,
}

impl GeoCube {
    /// PDB: `GeoCube::GeoCube` (GameDaemon 0xdb0d0). All counts 0 and empty lists.
    pub fn new() -> Self {
        Self::default()
    }
}

/// PDB: `Env::ChangeState` (virtual). The env that a cancel puts back.
pub trait EnvChangeState {
    /// PDB: `Env::ChangeState`.
    fn change_state(&mut self, state: i8);
}

/// PDB: `LeadTheBallManager::OnCanceledEnvManipulation` (GameDaemon 0x138720).
///
/// `step` is `PartyBattleManager::_step`. `record_subtype` is the subtype of the env record (`None` is a null
/// record). In step 2, an env of subtype 6 in state 8 or 9 goes back to the old state.
// ❓ The PDB names of step 2, subtype 6 and the states 8 and 9 are not known.
pub fn lead_the_ball_manager_on_canceled_env_manipulation(
    step: i8,
    env: Option<&mut dyn EnvChangeState>,
    record_subtype: Option<i16>,
    pre_state: i8,
    state: i8,
) {
    if let Some(env) = env.filter(|_| record_subtype == Some(6) && step == 2 && (8..=9).contains(&state)) {
        env.change_state(pre_state);
    }
}

/// PDB: `OccupationWarManager::OnCanceledEnvManipulation` (GameDaemon 0x171500).
///
/// `has_record` is false for a null env record. An env in state 5 to 8 goes back to the old state.
// ❓ The PDB names of the states 5 to 8 are not known.
pub fn occupation_war_manager_on_canceled_env_manipulation(
    env: Option<&mut dyn EnvChangeState>,
    has_record: bool,
    pre_state: i8,
    state: i8,
) {
    if let Some(env) = env.filter(|_| has_record && (5..=8).contains(&state)) {
        env.change_state(pre_state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_last_action_branches() {
        let mut c: CombatSequence<u32, u32> = CombatSequence {
            skill_cooldown_duration: 5,
            skill_cooldown_start: 6,
            ..Default::default()
        };
        assert_eq!(c.register_last_action(None, 1, 1), None);
        assert_eq!(c.skill_cooldown_duration, 5);
        assert_eq!(c.register_last_action(Some((10, ACTION_SKILL)), 1, 1), Some(10));
        assert_eq!(
            (c.last_action, c.last_action_seq, c.skill_cooldown_duration),
            (Some(10), Some(1), 5)
        );
        assert!(c.in_combo_sequence);
        assert_eq!(c.register_last_action(Some((11, 2)), 2, 0), Some(11));
        assert_eq!((c.last_action, c.last_action_seq), (Some(10), Some(1)));
        assert_eq!((c.skill_cooldown_duration, c.skill_cooldown_start), (0, 0));
        assert!(!c.in_combo_sequence);
    }

    #[test]
    fn authorized_member() {
        let mut s = MysteriousStore::default();
        s.authorized_pcdbid[23] = 9;
        assert!(s.is_authorized_member(9));
        assert!(!s.is_authorized_member(8));
    }

    #[test]
    fn check_auth_branches() {
        let mut a = PartyAuction {
            member_count: 2,
            current_auction_index: 1,
            ..Default::default()
        };
        a.members[0] = AuctionMember {
            pc: Some(1),
            pass: false,
            page: 2,
        };
        a.auction_items[1].page = 2;
        assert!(!a.check_auth(-1));
        assert!(!a.check_auth(2));
        assert!(!a.check_auth(1));
        assert!(a.check_auth(0));
        a.auction_items[1].page = 1;
        assert!(!a.check_auth(0));
        a.current_auction_index = 16;
        assert!(!a.check_auth(0));
    }

    #[test]
    fn challenge_party_initialize_clears() {
        let mut m = ChallengePartyManager::default();
        m.challenge_party_list.insert(1, 'p');
        assert!(m.initialize());
        assert!(m.challenge_party_list.is_empty());
    }

    #[test]
    fn add_change_is_empty() {
        let mut u = InventoryCacheUpdate;
        u.add_change(Some(&1u8));
        assert_eq!(u, InventoryCacheUpdate);
    }

    struct Tran(i32);

    impl GameTranWork for Tran {
        type Param = i32;
        fn work(&mut self, op: i32, param: &mut i32) -> bool {
            self.0 = op;
            *param += 1;
            op > 0
        }
    }

    #[test]
    fn run_forwards_to_work() {
        let mut t = Tran(0);
        let mut p = 0;
        assert!(t.run(3, &mut p));
        assert_eq!((t.0, p), (3, 1));
        assert!(!t.run(0, &mut p));
    }

    #[test]
    fn find_max_id_branches() {
        assert_eq!(property_find_max_id(&[]), Some(1));
        assert_eq!(
            property_find_max_id(&[SyncDef { id: 2 }, SyncDef { id: 1 }]),
            Some(3)
        );
        assert_eq!(property_find_max_id(&[SyncDef { id: 4 }]), None);
    }

    #[test]
    fn geo_cube_constructor() {
        let g = GeoCube::new();
        assert_eq!((g.index, g.nearby_count, g.nearby), (0, 0, [0; 9]));
        assert!(g.check_env_objs.list.is_empty() && g.visible_env_objs.list.is_empty());
        assert_eq!((g.check_env_objs.count, g.gather_sources.count), (0, 0));
    }

    struct E(Option<i8>);

    impl EnvChangeState for E {
        fn change_state(&mut self, state: i8) {
            self.0 = Some(state);
        }
    }

    #[test]
    fn lead_the_ball_cancel_branches() {
        let mut e = E(None);
        lead_the_ball_manager_on_canceled_env_manipulation(2, None, Some(6), 1, 8);
        lead_the_ball_manager_on_canceled_env_manipulation(2, Some(&mut e), None, 1, 8);
        lead_the_ball_manager_on_canceled_env_manipulation(1, Some(&mut e), Some(6), 1, 8);
        lead_the_ball_manager_on_canceled_env_manipulation(2, Some(&mut e), Some(5), 1, 8);
        lead_the_ball_manager_on_canceled_env_manipulation(2, Some(&mut e), Some(6), 1, 10);
        assert_eq!(e.0, None);
        lead_the_ball_manager_on_canceled_env_manipulation(2, Some(&mut e), Some(6), 1, 9);
        assert_eq!(e.0, Some(1));
    }

    #[test]
    fn occupation_war_cancel_branches() {
        let mut e = E(None);
        occupation_war_manager_on_canceled_env_manipulation(None, true, 1, 5);
        occupation_war_manager_on_canceled_env_manipulation(Some(&mut e), false, 1, 5);
        occupation_war_manager_on_canceled_env_manipulation(Some(&mut e), true, 1, 4);
        occupation_war_manager_on_canceled_env_manipulation(Some(&mut e), true, 1, 9);
        assert_eq!(e.0, None);
        occupation_war_manager_on_canceled_env_manipulation(Some(&mut e), true, 2, 8);
        assert_eq!(e.0, Some(2));
    }
}
