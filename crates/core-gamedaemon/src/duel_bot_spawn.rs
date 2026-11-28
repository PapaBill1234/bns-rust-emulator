//! `DuelBotSpawn.cpp` (lift file `duelbotspawn.cpp`): the start of the duel bot spawn table of a zone.

/// LIFT: the slot count that `DuelBotSpawn::Init` sets (duelbotspawn.cpp 0xaa700, the constant 5).
pub const DUEL_BOT_SPAWN_MAX: i32 = 5;

/// PDB: `DuelBotSpawn`.
///
/// LIFT: `Z` is the zone handle (the C++ `Zone *`). A duel bot is its `GameObject::Id`. `T` is the spawn task
/// handle (the C++ `DuelBotSpawnTask *`). A null pointer is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelBotSpawn<Z, T> {
    /// PDB: `DuelBotSpawn::_zone` (+0).
    pub zone: Option<Z>,
    /// PDB: `DuelBotSpawn::_duelBot` (+8). One slot for each duel bot.
    pub duel_bot: Vec<Option<u64>>,
    /// PDB: `DuelBotSpawn::_spawnTask` (+16). One slot for each spawn task.
    pub spawn_task: Vec<Option<T>>,
    /// PDB: `DuelBotSpawn::_maxDuelBot` (+24).
    pub max_duel_bot: i32,
}

impl<Z, T> Default for DuelBotSpawn<Z, T> {
    fn default() -> Self {
        Self {
            zone: None,
            duel_bot: Vec::new(),
            spawn_task: Vec::new(),
            max_duel_bot: 0,
        }
    }
}

impl<Z, T> DuelBotSpawn<Z, T> {
    /// PDB: `DuelBotSpawn::Init` (GameDaemon 0xaa700).
    ///
    /// A null zone gives false and changes nothing. Else the function sets 5 slots and makes the two slot arrays
    /// with all slots null. It gives true.
    // LIFT: the C++ gives false when `AllocZero` gives null. The Rust allocator stops the process on an
    // out-of-memory error, thus this branch has no Rust form. A second call drops the old arrays (the C++ leaks
    // them).
    pub fn init(&mut self) -> bool {
        if self.zone.is_none() {
            return false;
        }
        self.max_duel_bot = DUEL_BOT_SPAWN_MAX;
        let n = usize::try_from(self.max_duel_bot).unwrap_or(0);
        self.duel_bot = vec![None; n];
        self.spawn_task = std::iter::repeat_with(|| None).take(n).collect();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_null_zone() {
        let mut s: DuelBotSpawn<u32, u32> = DuelBotSpawn::default();
        assert!(!s.init());
        assert_eq!(s.max_duel_bot, 0);
        assert!(s.duel_bot.is_empty());
        assert!(s.spawn_task.is_empty());
    }

    #[test]
    fn init_sets_slots() {
        let mut s: DuelBotSpawn<u32, u32> = DuelBotSpawn {
            zone: Some(7),
            duel_bot: vec![Some(1)],
            spawn_task: vec![Some(2)],
            max_duel_bot: 1,
        };
        assert!(s.init());
        assert_eq!(s.max_duel_bot, 5);
        assert_eq!(s.duel_bot, vec![None; 5]);
        assert_eq!(s.spawn_task, vec![None; 5]);
    }
}
