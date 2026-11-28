//! Id managers and transaction id seeds (C++ `world.cpp`, `guild.cpp`, `gameobject.cpp`,
//! `campfire.cpp`, `fielditem.cpp`, `gamedaemon.cpp`, `smartcoupondchannel.cpp`).
//!
//! The C++ id lists are linked lists under a critical section. Here a list is a `VecDeque` that the
//! shard owns (R4: no lock).

use std::collections::VecDeque;

/// PDB `IdManager<__int64>` (and the same form `GuildIdManager`): a FIFO list of free ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdManager<T> {
    /// LIFT: the nodes between `_head` and `_tail`.
    ids: VecDeque<T>,
}

impl<T: Copy + Default> IdManager<T> {
    /// PDB: `IdManager<__int64>::Initialize` (GameDaemon 0x42ef80).
    ///
    /// The C++ makes the empty head and tail nodes.
    pub fn initialize(&mut self) {
        self.ids.clear();
    }

    /// PDB: `IdManager<__int64>::PushId` (GameDaemon 0x42f000).
    ///
    /// Adds the id at the tail. PARITY: the C++ gives `false` when the node allocation fails. The
    /// Rust allocator does not fail, so the result is always `true`.
    pub fn push_id(&mut self, id: T) -> bool {
        self.ids.push_back(id);
        true
    }

    /// PDB: `IdManager<__int64>::PopId` (GameDaemon 0x42f0a0).
    ///
    /// Takes the id at the head. An empty list gives 0.
    pub fn pop_id(&mut self) -> T {
        self.ids.pop_front().unwrap_or_default()
    }
}

/// PDB `GuildIdManager`: the free guild id list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuildIdManager {
    ids: IdManager<u64>,
}

impl GuildIdManager {
    /// PDB: `GuildIdManager::Initialize` (GameDaemon 0x104f10).
    pub fn initialize(&mut self) {
        self.ids.initialize();
    }

    /// PDB: `GuildIdManager::PushGuildId` (GameDaemon 0x104f90).
    ///
    /// PARITY: always `true` (see [`IdManager::push_id`]).
    pub fn push_guild_id(&mut self, guild_id: u64) -> bool {
        self.ids.push_id(guild_id)
    }

    /// PDB: `GuildIdManager::PopGuildId` (GameDaemon 0x105030).
    pub fn pop_guild_id(&mut self) -> u64 {
        self.ids.pop_id()
    }
}

/// The seam for the virtual `GameObjectIdManager::IsExist`: a zone object list.
pub trait GameObjectList {
    /// PDB `CampfireList::Get` / `FieldItemList::Get` is not null.
    fn contains(&self, id: u64) -> bool;
}

/// PDB `GameObjectIdManager` (size 0x38).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameObjectIdManager {
    /// PDB `Index`.
    pub index: u32,
    /// PDB `Type`. It goes into the top 16 bits of the id.
    pub object_type: u64,
    /// PDB `Mask`.
    pub mask: [u64; 2],
    /// PDB `Bit`.
    pub bit: [u32; 2],
    /// PDB `MaxIndex`.
    pub max_index: u32,
}

impl GameObjectIdManager {
    /// PDB: `GameObjectIdManager::Make` (GameDaemon 0x1d090).
    ///
    /// Gives the next free id, or 0 after `MaxIndex + 1` tries. `list` is the `IsExist` seam.
    /// PARITY: a `MaxIndex` of 0 is a C++ divide by zero. Here it gives 0.
    pub fn make<L: GameObjectList + ?Sized>(&mut self, list: &L, sub_index: u64) -> u64 {
        let mut try_count: u32 = 0;
        loop {
            let Some(index) = self.index.wrapping_add(1).checked_rem(self.max_index) else {
                return 0;
            };
            self.index = index;
            if index != 0 {
                let id = (self.object_type << 48)
                    .wrapping_add(self.mask[1] & sub_index.wrapping_shl(self.bit[1]))
                    .wrapping_add(self.mask[0] & u64::from(index).wrapping_shl(self.bit[0]));
                if !list.contains(id) {
                    return id;
                }
            }
            try_count += 1;
            if try_count > self.max_index {
                return 0;
            }
        }
    }
}

/// PDB: `CampfireIdManager::IsExist` (GameDaemon 0x63fe0).
///
/// `campfires` is `Zone::campfireList`.
pub fn campfire_id_manager_is_exist<L: GameObjectList + ?Sized>(campfires: &L, id: u64) -> bool {
    campfires.contains(id)
}

/// PDB: `FieldItemIdManager::IsExist` (GameDaemon 0x5a06b0).
///
/// `field_items` is `Zone::fieldItemList`.
pub fn field_item_id_manager_is_exist<L: GameObjectList + ?Sized>(field_items: &L, id: u64) -> bool {
    field_items.contains(id)
}

/// LIFT: the process static counter of `GenerateTid` (no PDB symbol, data 0x101e138) or
/// `__gameEventSeed__` of `GenerateGameEventTid`. The shard owns it (R4: no interlocked add).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TidSeed {
    /// The last value.
    pub seed: u64,
}

impl TidSeed {
    /// The shared form of the 2 generators. A wrap to 0 skips 0 and logs `line`.
    fn next(&mut self, line: &str) -> u64 {
        self.seed = self.seed.wrapping_add(1);
        if self.seed == 0 {
            let value = self.seed;
            self.seed = self.seed.wrapping_add(1);
            tracing::error!("{}", line);
            return value.wrapping_add(1);
        }
        self.seed
    }

    /// PDB: `GenerateTid` (GameDaemon 0x339ee0).
    pub fn generate_tid(&mut self) -> u64 {
        self.next("[game-tran], tid overflow")
    }

    /// PDB: `GenerateGameEventTid` (GameDaemon 0x27fe0).
    pub fn generate_game_event_tid(&mut self) -> u64 {
        self.next("[gameevent], tid overflow")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl GameObjectList for [u64] {
        fn contains(&self, id: u64) -> bool {
            <[u64]>::contains(self, &id)
        }
    }

    #[test]
    fn id_manager_is_fifo_and_empty_gives_zero() {
        let mut m = IdManager::<i64>::default();
        m.initialize();
        assert!(m.push_id(5));
        assert!(m.push_id(6));
        assert_eq!(m.pop_id(), 5);
        assert_eq!(m.pop_id(), 6);
        assert_eq!(m.pop_id(), 0);
    }

    #[test]
    fn id_manager_initialize_clears() {
        let mut m = IdManager::<i64>::default();
        m.push_id(1);
        m.initialize();
        assert_eq!(m.pop_id(), 0);
    }

    #[test]
    fn guild_id_manager_is_fifo() {
        let mut m = GuildIdManager::default();
        m.initialize();
        assert!(m.push_guild_id(9));
        assert_eq!(m.pop_guild_id(), 9);
        assert_eq!(m.pop_guild_id(), 0);
    }

    fn manager() -> GameObjectIdManager {
        GameObjectIdManager {
            index: 0,
            object_type: 3,
            mask: [0xFFFF, 0xFF_0000],
            bit: [0, 16],
            max_index: 3,
        }
    }

    #[test]
    fn make_gives_first_free_id() {
        let mut m = manager();
        let id = m.make(&[][..], 2);
        assert_eq!(id, (3 << 48) + (2 << 16) + 1);
        assert_eq!(m.index, 1);
    }

    #[test]
    fn make_skips_index_zero_and_used_ids() {
        // Index 2 is used, index 0 is skipped, index 1 is free.
        let used = [(3 << 48) + 2];
        let mut m = manager();
        m.index = 1;
        assert_eq!(m.make(&used[..], 0), (3 << 48) + 1);
        assert_eq!(m.index, 1);
    }

    #[test]
    fn make_gives_zero_when_all_ids_are_used() {
        let mut m = manager();
        let used = [(3 << 48) + 1, (3 << 48) + 2];
        assert_eq!(m.make(&used[..], 0), 0);
    }

    #[test]
    fn make_with_zero_max_index_gives_zero() {
        let mut m = GameObjectIdManager::default();
        assert_eq!(m.make(&[][..], 0), 0);
    }

    #[test]
    fn is_exist_reads_the_list() {
        let list = [7_u64];
        assert!(campfire_id_manager_is_exist(&list[..], 7));
        assert!(!campfire_id_manager_is_exist(&list[..], 8));
        assert!(field_item_id_manager_is_exist(&list[..], 7));
        assert!(!field_item_id_manager_is_exist(&list[..], 8));
    }

    #[test]
    fn tid_counts_up_and_skips_zero() {
        let mut s = TidSeed::default();
        assert_eq!(s.generate_tid(), 1);
        assert_eq!(s.generate_game_event_tid(), 2);
        s.seed = u64::MAX;
        assert_eq!(s.generate_tid(), 1);
        assert_eq!(s.seed, 1);
        s.seed = u64::MAX;
        assert_eq!(s.generate_game_event_tid(), 1);
    }
}
