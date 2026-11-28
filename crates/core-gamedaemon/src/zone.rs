//! `Zone.cpp` (lift files `zone_cpp_1.cpp` and `zone_cpp_3.cpp`): the field item and campfire lookups, the
//! attraction state getters, the NPC spawn event hook and the waiting PC list of a zone.
//!
//! LIFT: a field item and a campfire go in as their `GameObject::Id` (a shard handle). A null pointer is `None`.

/// PDB: `Zone`.
///
/// LIFT: only the lists that the ported functions read. The other fields come with later cards. The C++ lists
/// (`FieldItemList`, `CampfireList`) have a count and a pointer array. The port keeps the ids in a `Vec` in the
/// same order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    /// PDB: `Zone::fieldItemList` (+0x3FE0). `FieldItemList::FieldItems`, the first `Count` entries.
    pub field_item_list: Vec<u64>,
    /// PDB: `Zone::campfireList` (+0x4008). `CampfireList::Campfires`, the first `Count` entries.
    pub campfire_list: Vec<u64>,
    /// PDB: `Zone::_npcSpawnEventManager` (+0x4278). `true` when the pointer is not null.
    pub has_npc_spawn_event_manager: bool,
    /// PDB: `Zone::_attractionState` (+0x4288). `None` is null.
    pub attraction_state: Option<ZoneAttractionState>,
}

/// PDB: `ATTRACTION_STATE_TYPE` (GameDaemonFwd.h). Only the values that the ported getters test.
pub mod attraction_state_type {
    /// PDB: `ATTRACTION_STATE_TYPE_DUEL`.
    pub const ATTRACTION_STATE_TYPE_DUEL: i32 = 5;
    /// PDB: `ATTRACTION_STATE_TYPE_PARTYBATTLE`.
    pub const ATTRACTION_STATE_TYPE_PARTYBATTLE: i32 = 6;
    /// PDB: `ATTRACTION_STATE_TYPE_PUBLIC_RAID`.
    pub const ATTRACTION_STATE_TYPE_PUBLIC_RAID: i32 = 8;
    /// PDB: `ATTRACTION_STATE_TYPE_BATTLEROYAL_FIELD`.
    pub const ATTRACTION_STATE_TYPE_BATTLEROYAL_FIELD: i32 = 10;
}

/// LIFT: the two virtual results of the zone `AttractionState` that the getters read. The C++ calls slot 1
/// (`GetType`) and slot 5 (`IsEnterPublicRaidAttractionState`). The getters give this handle back for a match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneAttractionState {
    /// PDB: `AttractionState::GetType` (vtable slot 1).
    pub state_type: i32,
    /// PDB: `AttractionState::IsEnterPublicRaidAttractionState` (vtable slot 5).
    pub enter_public_raid: bool,
}

/// PDB: `ZoneNpcSpawnEvent::SpawnEvent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpawnEvent(pub i32);

/// The seam of `ZoneNpcSpawnEventManager`. The class is not ported yet.
pub trait ZoneNpcSpawnEventManager {
    /// PDB: `ZoneNpcSpawnEventManager::HandleNpcSpawnEvent`. ❓ Not lifted yet.
    fn handle_npc_spawn_event(&mut self, zone: &Zone, e: SpawnEvent, data_key: u64);
}

/// LIFT: the inlined index search of the C++ (no PDB name, `Zone::GetFieldItem` 0x234380 and `Zone::GetCampfire`
/// 0x236630). It gives the first entry with the id.
fn find_by_id(list: &[u64], id: u64) -> Option<u64> {
    list.iter().copied().find(|e| *e == id)
}

impl Zone {
    /// PDB: `Zone::GetFieldItem` (GameDaemon 0x234380). It gives the field item with the id, or `None` (null).
    pub fn get_field_item(&self, id: u64) -> Option<u64> {
        find_by_id(&self.field_item_list, id)
    }

    /// PDB: `Zone::GetCampfire` (GameDaemon 0x236630). It gives the campfire with the id, or `None` (null).
    pub fn get_campfire(&self, id: u64) -> Option<u64> {
        find_by_id(&self.campfire_list, id)
    }

    /// LIFT: the shared body of the four type getters (each inlines it).
    fn attraction_of_type(&self, state_type: i32) -> Option<ZoneAttractionState> {
        self.attraction_state.filter(|a| a.state_type == state_type)
    }

    /// PDB: `Zone::GetDuelAttractionState` (GameDaemon 0x257ad0).
    pub fn get_duel_attraction_state(&self) -> Option<ZoneAttractionState> {
        self.attraction_of_type(attraction_state_type::ATTRACTION_STATE_TYPE_DUEL)
    }

    /// PDB: `Zone::GetPartyBattleFieldAttractionState` (GameDaemon 0x257b10).
    pub fn get_party_battle_field_attraction_state(&self) -> Option<ZoneAttractionState> {
        self.attraction_of_type(attraction_state_type::ATTRACTION_STATE_TYPE_PARTYBATTLE)
    }

    /// PDB: `Zone::GetPublicRaid` (GameDaemon 0x257b50).
    pub fn get_public_raid(&self) -> Option<ZoneAttractionState> {
        self.attraction_of_type(attraction_state_type::ATTRACTION_STATE_TYPE_PUBLIC_RAID)
    }

    /// PDB: `Zone::GetEnterPublicRaidAttractionState` (GameDaemon 0x257b90).
    pub fn get_enter_public_raid_attraction_state(&self) -> Option<ZoneAttractionState> {
        self.attraction_state.filter(|a| a.enter_public_raid)
    }

    /// PDB: `Zone::GetBattleRoyalFieldAttractionState` (GameDaemon 0x257bd0).
    pub fn get_battle_royal_field_attraction_state(&self) -> Option<ZoneAttractionState> {
        self.attraction_of_type(attraction_state_type::ATTRACTION_STATE_TYPE_BATTLEROYAL_FIELD)
    }

    /// PDB: `Zone::HandleNpcSpawnEvent` (GameDaemon 0x2567d0). It calls the manager when the zone has one.
    // LIFT: the caller gives the manager object. The zone keeps only the null test.
    pub fn handle_npc_spawn_event<M: ZoneNpcSpawnEventManager>(
        &self,
        manager: &mut M,
        e: SpawnEvent,
        data_key: u64,
    ) {
        if self.has_npc_spawn_event_manager {
            manager.handle_npc_spawn_event(self, e, data_key);
        }
    }
}

/// LIFT: the extra slots of each `ZoneWaitingPcList` array (`maxSize + 30`, `ZoneWaitingPcList::Initialize`).
pub const ZONE_WAITING_PC_LIST_EXTRA: usize = 30;

/// PDB: `ZoneWaitingPcList` (size 0x50).
///
/// LIFT: a PC is its `GameObject::Id`. The C++ `listLock` is not needed: one shard owns the list (R4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneWaitingPcList {
    /// PDB: `ZoneWaitingPcList::pcList` (+0x0). The PC of each slot (0 = empty).
    pub pc_list: Vec<u64>,
    /// PDB: `ZoneWaitingPcList::pcId` (+0x8).
    pub pc_id: Vec<u64>,
    /// PDB: `ZoneWaitingPcList::pcRegisterTime` (+0x10).
    pub pc_register_time: Vec<i64>,
    /// PDB: `ZoneWaitingPcList::maxSize` (+0x18).
    pub max_size: i32,
    /// PDB: `ZoneWaitingPcList::count` (+0x1C).
    pub count: i32,
    /// PDB: `ZoneWaitingPcList::gmCount` (+0x20).
    pub gm_count: i32,
}

impl ZoneWaitingPcList {
    /// PDB: `ZoneWaitingPcList::Initialize` (GameDaemon 0x2589c0). Three zeroed arrays of `maxSize + 30` slots.
    pub fn initialize(&mut self, max_size: i32) -> bool {
        self.max_size = max_size;
        self.count = 0;
        self.gm_count = 0;
        // LIFT: a negative size gives 30 slots. The C++ gives `AllocZero` a wrapped size (no check).
        let n = usize::try_from(max_size).unwrap_or(0) + ZONE_WAITING_PC_LIST_EXTRA;
        self.pc_list = vec![0; n];
        self.pc_id = vec![0; n];
        self.pc_register_time = vec![0; n];
        true
    }

    /// PDB: `ZoneWaitingPcList::Find` (GameDaemon 0x258f80). It looks in the first `count + gmCount` slots.
    pub fn find(&self, pc: u64) -> bool {
        let total = usize::try_from(self.count.wrapping_add(self.gm_count)).unwrap_or(0);
        self.pc_list.iter().take(total).any(|p| *p == pc)
    }

    /// PDB: `ZoneWaitingPcList::GetCount` (GameDaemon 0x259340). It gives `count` (not the GM count).
    pub fn get_count(&self) -> u32 {
        // PARITY: the C++ gives the `int` count as `unsigned int` (same bits).
        u32::from_le_bytes(self.count.to_le_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> Zone {
        Zone {
            field_item_list: vec![0x0005_0000_0000_0001, 0x0005_0000_0000_0002],
            campfire_list: vec![0x0007_0000_0000_0003],
            ..Default::default()
        }
    }

    #[test]
    fn get_field_item_hit_and_miss() {
        let z = zone();
        assert_eq!(
            z.get_field_item(0x0005_0000_0000_0002),
            Some(0x0005_0000_0000_0002)
        );
        assert_eq!(z.get_field_item(0x0007_0000_0000_0003), None);
        assert_eq!(Zone::default().get_field_item(1), None);
    }

    #[test]
    fn get_campfire_hit_and_miss() {
        let z = zone();
        assert_eq!(z.get_campfire(0x0007_0000_0000_0003), Some(0x0007_0000_0000_0003));
        assert_eq!(z.get_campfire(0x0005_0000_0000_0001), None);
        assert_eq!(Zone::default().get_campfire(1), None);
    }

    #[test]
    fn attraction_state_getters() {
        use attraction_state_type::*;
        let mut z = Zone::default();
        assert_eq!(z.get_duel_attraction_state(), None);
        assert_eq!(z.get_enter_public_raid_attraction_state(), None);
        for (t, get) in [
            (
                ATTRACTION_STATE_TYPE_DUEL,
                Zone::get_duel_attraction_state as fn(&Zone) -> _,
            ),
            (
                ATTRACTION_STATE_TYPE_PARTYBATTLE,
                Zone::get_party_battle_field_attraction_state,
            ),
            (ATTRACTION_STATE_TYPE_PUBLIC_RAID, Zone::get_public_raid),
            (
                ATTRACTION_STATE_TYPE_BATTLEROYAL_FIELD,
                Zone::get_battle_royal_field_attraction_state,
            ),
        ] {
            let a = ZoneAttractionState {
                state_type: t,
                enter_public_raid: false,
            };
            z.attraction_state = Some(a);
            assert_eq!(get(&z), Some(a));
            z.attraction_state = Some(ZoneAttractionState {
                state_type: 1,
                enter_public_raid: false,
            });
            assert_eq!(get(&z), None);
        }
        let a = ZoneAttractionState {
            state_type: 1,
            enter_public_raid: true,
        };
        z.attraction_state = Some(a);
        assert_eq!(z.get_enter_public_raid_attraction_state(), Some(a));
    }

    #[derive(Default)]
    struct Mgr(Vec<(SpawnEvent, u64)>);

    impl ZoneNpcSpawnEventManager for Mgr {
        fn handle_npc_spawn_event(&mut self, _zone: &Zone, e: SpawnEvent, data_key: u64) {
            self.0.push((e, data_key));
        }
    }

    #[test]
    fn handle_npc_spawn_event_needs_manager() {
        let mut m = Mgr::default();
        let mut z = Zone::default();
        z.handle_npc_spawn_event(&mut m, SpawnEvent(1), 5);
        assert!(m.0.is_empty());
        z.has_npc_spawn_event_manager = true;
        z.handle_npc_spawn_event(&mut m, SpawnEvent(1), 5);
        assert_eq!(m.0, [(SpawnEvent(1), 5)]);
    }

    #[test]
    fn zone_waiting_pc_list_initialize_find_get_count() {
        let mut l = ZoneWaitingPcList::default();
        assert!(l.initialize(2));
        assert_eq!(l.pc_list.len(), 32);
        assert!(!l.find(7));
        l.pc_list[0] = 9;
        l.pc_list[1] = 7;
        l.count = 1;
        assert!(!l.find(7), "slot 1 is out of count + gmCount");
        l.gm_count = 1;
        assert!(l.find(7));
        assert_eq!(l.get_count(), 1);
    }
}
