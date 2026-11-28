//! `GameDaemon_h.cpp` (lift file `gamedaemon_h.cpp`): the small `GameDaemon` getters and the arena checks.
//!
//! The C++ reads the global `GamedInstance`. The core has no global: the caller gives the config view.

/// PDB: `GameDaemon`. The parts of the daemon state that the getters of this module read.
// LIFT: the PDB class is large. This view keeps only the fields that the ported getters read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameDaemon {
    /// PDB: `GameDaemonConfig::_arenaEnabled` (through `GameDaemon::config`).
    pub arena_enabled: bool,
    /// PDB: `GameDaemonConfig::_arenaId` (through `GameDaemon::config`). The PDB type is `int`.
    pub arena_id: i32,
    /// PDB: `GameDaemon::arenaAttraction`. 2 is the arena dungeon (see `ArenaDungeonRoom::GetArenaAttraction`).
    pub arena_attraction: i8,
}

/// PDB: `GameDaemon::replyCacheHelloEvent`. The seam for the Win32 event object.
pub trait ReplyCacheHelloEvent {
    /// PDB: `SetEvent` (Win32). It gives `true` when the call succeeds.
    fn set_event(&mut self) -> bool;
}

impl GameDaemon {
    /// PDB: `GameDaemon::ShortName` (GameDaemon 0x1ee6f0).
    pub const SHORT_NAME: &'static str = "gamed";
    /// PDB: `GameDaemon::Name` (GameDaemon 0x1ee700).
    pub const NAME: &'static str = "GameDaemon";
    /// PDB: `GameDaemon::GetTimerInterval` (GameDaemon 0x1ee710). The value is in milliseconds.
    pub const TIMER_INTERVAL: u32 = 100;

    /// PDB: `GameDaemon::ShortName` (GameDaemon 0x1ee6f0).
    pub fn short_name(&self) -> &'static str {
        Self::SHORT_NAME
    }

    /// PDB: `GameDaemon::Name` (GameDaemon 0x1ee700).
    pub fn name(&self) -> &'static str {
        Self::NAME
    }

    /// PDB: `GameDaemon::GetTimerInterval` (GameDaemon 0x1ee710).
    pub fn get_timer_interval(&self) -> u32 {
        Self::TIMER_INTERVAL
    }

    /// PDB: `GameDaemon::IsArenaDaemon` (GameDaemon 0x27f80).
    // PARITY: the exe compares `_arenaId > 0` unsigned (jbe). Thus a negative id also gives `true`.
    pub fn is_arena_daemon(&self) -> bool {
        self.arena_enabled && self.arena_id != 0
    }

    /// PDB: `GameDaemon::IsArenaDungeonDaemon` (GameDaemon 0x27fb0).
    // PARITY: the same unsigned compare as `is_arena_daemon`.
    pub fn is_arena_dungeon_daemon(&self) -> bool {
        self.arena_enabled && self.arena_id != 0 && self.arena_attraction == 2
    }

    /// PDB: `GameDaemon::IsArenaEnabledGameDaemon` (GameDaemon 0x1107f0).
    pub fn is_arena_enabled_game_daemon(&self) -> bool {
        self.arena_enabled && self.arena_id == 0
    }

    /// PDB: `GameDaemon::SetEventReplyCacheHello` (GameDaemon 0x180e10).
    ///
    /// `None` is the null `replyCacheHelloEvent.Event`.
    pub fn set_event_reply_cache_hello(&self, event: Option<&mut dyn ReplyCacheHelloEvent>) -> bool {
        match event {
            None => false,
            Some(event) => event.set_event(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn daemon(arena_enabled: bool, arena_id: i32, arena_attraction: i8) -> GameDaemon {
        GameDaemon {
            arena_enabled,
            arena_id,
            arena_attraction,
        }
    }

    struct Event(bool, u32);

    impl ReplyCacheHelloEvent for Event {
        fn set_event(&mut self) -> bool {
            self.1 += 1;
            self.0
        }
    }

    #[test]
    fn names_and_timer_interval() {
        let d = GameDaemon::default();
        assert_eq!(d.short_name(), "gamed");
        assert_eq!(d.name(), "GameDaemon");
        assert_eq!(d.get_timer_interval(), 100);
    }

    #[test]
    fn is_arena_daemon_cases() {
        assert!(!daemon(false, 3, 0).is_arena_daemon());
        assert!(!daemon(true, 0, 0).is_arena_daemon());
        assert!(daemon(true, 3, 0).is_arena_daemon());
        assert!(daemon(true, -1, 0).is_arena_daemon(), "unsigned compare");
    }

    #[test]
    fn is_arena_dungeon_daemon_cases() {
        assert!(daemon(true, 3, 2).is_arena_dungeon_daemon());
        assert!(!daemon(true, 3, 1).is_arena_dungeon_daemon());
        assert!(!daemon(true, 0, 2).is_arena_dungeon_daemon());
        assert!(!daemon(false, 3, 2).is_arena_dungeon_daemon());
    }

    #[test]
    fn is_arena_enabled_game_daemon_cases() {
        assert!(daemon(true, 0, 0).is_arena_enabled_game_daemon());
        assert!(!daemon(true, 1, 0).is_arena_enabled_game_daemon());
        assert!(!daemon(false, 0, 0).is_arena_enabled_game_daemon());
    }

    #[test]
    fn set_event_reply_cache_hello_cases() {
        let d = GameDaemon::default();
        assert!(!d.set_event_reply_cache_hello(None));
        let mut ok = Event(true, 0);
        assert!(d.set_event_reply_cache_hello(Some(&mut ok)));
        assert_eq!(ok.1, 1);
        let mut fail = Event(false, 0);
        assert!(!d.set_event_reply_cache_hello(Some(&mut fail)));
    }
}
