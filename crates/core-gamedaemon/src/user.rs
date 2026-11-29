//! `User.h` and `User.cpp` (lift files `user_h.cpp`, `user_cpp.cpp`): the id, the bot state and the contents ban
//! of a user.

/// LIFT: the number of entries of `User::_botScoreState` (lift `user_cpp.cpp`, a loop of 8).
pub const BOT_SCORE_STATE_COUNT: usize = 8;

/// LIFT: the number of entries of `User::_contentsBanList` (PDB `ContentsBan [9]`).
pub const CONTENTS_BAN_COUNT: usize = 9;

/// PDB: `User::BotScoreState` (24 bytes).
// ❓ The PDB member names are not in the lift. The lift writes the members by offset (+0, +8, +0x10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotScoreState {
    /// LIFT: the member at +0 (an `__int64`).
    pub value: i64,
    /// LIFT: the member at +8 (a `__time64_t`).
    pub time: i64,
    /// LIFT: the member at +0x10 (a `bool`).
    pub extra: bool,
}

/// PDB: `ContentsBan`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentsBan {
    /// PDB: `ContentsBan::_effectiveFrom` (+0).
    pub effective_from: i64,
    /// PDB: `ContentsBan::_effectiveTo` (+8).
    pub effective_to: i64,
}

/// PDB: `User`.
///
/// LIFT: only the fields that the ported functions use. The other fields come with later cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct User {
    /// PDB: `User::PcDbId` (+0xD8).
    pub pc_db_id: u64,
    /// PDB: `User::_contentsBanList` (+0x368).
    pub contents_ban_list: [ContentsBan; CONTENTS_BAN_COUNT],
    /// PDB: `User::_existContentsBan`.
    pub exist_contents_ban: bool,
    /// PDB: `User::_botScoreState` (+0x430).
    pub bot_score_state: [BotScoreState; BOT_SCORE_STATE_COUNT],
}

impl User {
    /// PDB: `User::GetId` (GameDaemon 0x3502e0).
    pub fn get_id(&self) -> u64 {
        self.pc_db_id
    }

    /// PDB: `User::ClearBotState` (GameDaemon 0x3e8440).
    ///
    /// Each bot state gets the value 0, the flag false and the time `now` (`_time64(nullptr)`, R5). Then a
    /// debug log.
    // LIFT: the C++ gives the low 32 bits of the file pointer as the log line. `tracing` has no line argument.
    pub fn clear_bot_state(&mut self, now: i64) {
        for state in &mut self.bot_score_state {
            state.value = 0;
            state.extra = false;
            state.time = now;
        }
        tracing::debug!("[user], ClearBotState, pcDbId:{:#x}", self.pc_db_id);
    }

    /// PDB: `User::setExistContentsBan` (GameDaemon 0x3e5e60).
    ///
    /// When the config uses the contents ban (`GamedConfig::_useContentsBan`) and an entry has a time, the flag
    /// `_existContentsBan` is true. The flag does not go back to false.
    pub fn set_exist_contents_ban(&mut self, use_contents_ban: bool) {
        if !use_contents_ban {
            return;
        }
        if self
            .contents_ban_list
            .iter()
            .any(|ban| ban.effective_from != 0 || ban.effective_to != 0)
        {
            self.exist_contents_ban = true;
        }
    }

    /// PDB: `User::IsBannedContents` (GameDaemon 0x3e5eb0).
    ///
    /// True when the config uses the contents ban, the ban id is in 1..=8 and `now` (`_time64(nullptr)`, R5) is
    /// in the ban time (both ends in).
    pub fn is_banned_contents(&self, use_contents_ban: bool, ban_id: i8, now: i64) -> bool {
        if !use_contents_ban || !(1..=8).contains(&ban_id) {
            return false;
        }
        usize::try_from(ban_id)
            .ok()
            .and_then(|i| self.contents_ban_list.get(i))
            .is_some_and(|ban| ban.effective_from <= now && now <= ban.effective_to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_id_reads_pc_db_id() {
        assert_eq!(
            User {
                pc_db_id: 0xDEAD_BEEF_0001,
                ..User::default()
            }
            .get_id(),
            0xDEAD_BEEF_0001
        );
    }

    #[test]
    fn clear_bot_state_resets_each_entry() {
        let mut u = User::default();
        u.bot_score_state[7] = BotScoreState {
            value: 5,
            time: 1,
            extra: true,
        };
        u.clear_bot_state(99);
        assert!(u.bot_score_state.iter().all(|s| *s
            == BotScoreState {
                value: 0,
                time: 99,
                extra: false
            }));
    }

    #[test]
    fn set_exist_contents_ban_branches() {
        let mut u = User::default();
        u.contents_ban_list[8].effective_to = 5;
        u.set_exist_contents_ban(false);
        assert!(!u.exist_contents_ban, "config off");
        u.set_exist_contents_ban(true);
        assert!(u.exist_contents_ban, "entry 8 has a time");
        let mut e = User::default();
        e.set_exist_contents_ban(true);
        assert!(!e.exist_contents_ban, "no entry has a time");
    }

    #[test]
    fn is_banned_contents_branches() {
        let mut u = User::default();
        u.contents_ban_list[2] = ContentsBan {
            effective_from: 10,
            effective_to: 20,
        };
        assert!(!u.is_banned_contents(false, 2, 15), "config off");
        assert!(!u.is_banned_contents(true, 0, 15), "id 0");
        assert!(!u.is_banned_contents(true, 9, 15), "id 9");
        assert!(u.is_banned_contents(true, 2, 10), "from");
        assert!(u.is_banned_contents(true, 2, 20), "to");
        assert!(!u.is_banned_contents(true, 2, 21), "after");
        assert!(!u.is_banned_contents(true, 2, 9), "before");
    }
}
