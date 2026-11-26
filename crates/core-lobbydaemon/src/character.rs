//! One character of a game account. C++ file: `Character.cpp`.

use contract::WStr;
use proto::lobby_lobby_gate::LobbyLobbyGateGetCharacterInfoListOkItem;

use crate::{Env, Job};
use bloodlib::string_util::Id128;

/// PDB: `Character::State` (the value of `Character::DB::state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterState(pub i32);

impl CharacterState {
    /// PDB: `IN_INVALID`.
    pub const IN_INVALID: Self = Self(0);
    /// PDB: `IN_TRY_CREATE`.
    pub const IN_TRY_CREATE: Self = Self(1);
    /// PDB: `IN_NORMAL`.
    pub const IN_NORMAL: Self = Self(2);
    /// PDB: `IN_TRY_DELETE`.
    pub const IN_TRY_DELETE: Self = Self(3);
    /// PDB: `IN_WAIT_DELETE`.
    pub const IN_WAIT_DELETE: Self = Self(4);
    /// PDB: `IN_TRY_RESTORE`.
    pub const IN_TRY_RESTORE: Self = Self(5);
    /// PDB: `IN_DELETED`.
    pub const IN_DELETED: Self = Self(6);
}

/// PDB: `Character::ClientState`. The client sees this value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientState(pub i32);

impl ClientState {
    /// PDB: `CLIENTSTATE_UNKNOWN`.
    pub const CLIENTSTATE_UNKNOWN: Self = Self(0);
    /// PDB: `CLIENTSTATE_IN_USUAL`.
    pub const CLIENTSTATE_IN_USUAL: Self = Self(1);
    /// PDB: `CLIENTSTATE_IN_WAIT_DELETION`.
    pub const CLIENTSTATE_IN_WAIT_DELETION: Self = Self(2);
    /// PDB: `CLIENTSTATE_IN_STUCK`.
    pub const CLIENTSTATE_IN_STUCK: Self = Self(3);
}

/// PDB: `Character::DB`. The row of one character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterDb {
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `slotid`.
    pub slotid: Id128,
    /// PDB: `belongingWorld`.
    pub belonging_world: i16,
    /// PDB: `job`.
    pub job: i16,
    /// PDB: `level`.
    pub level: i16,
    /// PDB: `name` (`wchar_t[33]`), without the end zero.
    ///
    /// LIFT: the wire form (UTF-16LE bytes). The packet borrows it; see [`CharacterDb::name_units`].
    pub name: Vec<u8>,
    /// PDB: `deletionDelayTime`, in Unix seconds.
    pub deletion_delay_time: i64,
    /// PDB: `lastPlayEndTime`, in Unix seconds.
    pub last_play_end_time: i64,
    /// PDB: `jumpingCharacterState`.
    pub jumping_character_state: i8,
    /// PDB: `showcase` and `showcaseSize`.
    pub showcase: Vec<u8>,
    /// PDB: `state`.
    pub state: CharacterState,
    /// PDB: `block`.
    pub block: bool,
}

impl CharacterDb {
    /// LIFT: makes the stored form of `name` from UTF-16 units.
    #[must_use]
    pub fn name_units(units: impl IntoIterator<Item = u16>) -> Vec<u8> {
        units.into_iter().flat_map(u16::to_le_bytes).collect()
    }
}

/// PDB: `Character::Status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// PDB: `in_playing`.
    pub in_playing: bool,
    /// PDB: `in_service`.
    pub in_service: bool,
}

/// PDB: `Character`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Character {
    /// PDB: `Character::_db`.
    pub db: CharacterDb,
    /// PDB: `Character::_status`.
    pub status: Status,
}

impl Character {
    /// PDB: `Character::GetClientState` (LobbyDaemon 0x31090).
    #[must_use]
    pub fn get_client_state(&self) -> ClientState {
        match self.db.state {
            CharacterState::IN_NORMAL => ClientState::CLIENTSTATE_IN_USUAL,
            CharacterState::IN_TRY_DELETE | CharacterState::IN_TRY_RESTORE => {
                ClientState::CLIENTSTATE_IN_STUCK
            }
            CharacterState::IN_WAIT_DELETE => ClientState::CLIENTSTATE_IN_WAIT_DELETION,
            _ => ClientState::CLIENTSTATE_UNKNOWN,
        }
    }

    /// PDB: `Character::EndGameWorldPlay` (LobbyDaemon 0x32800).
    ///
    /// LIFT: `LobbyDB::UpdateLastPlayEnd` is a job. The C++ only logs a database failure; the job runner does
    /// the same.
    pub fn end_game_world_play(&mut self, env: &mut Env<'_, '_>) -> bool {
        if !self.status.in_playing {
            tracing::error!(pcid = self.db.pcid, "[pc], end game-world play fail; not started");
            return false;
        }
        env.cx.job(Job::UpdateLastPlayEnd { pcid: self.db.pcid });
        self.db.last_play_end_time = env.unix_now();
        self.status.in_playing = false;
        tracing::debug!(pcid = self.db.pcid, "[pc], end game-world play ok");
        true
    }

    /// PDB: `Character::FetchCharacterInfo` (LobbyDaemon 0x310c0 and 0x31380). `now` is in Unix seconds.
    ///
    /// LIFT: the C++ functions write to a packet. This function gives the wire fields; the packet type writes them.
    /// The result is `None` if `name` has an odd byte count: the caller handles it as a compose failure.
    #[must_use]
    pub fn fetch_character_info(&self, now: i64) -> Option<LobbyLobbyGateGetCharacterInfoListOkItem<'_>> {
        let (client_state, deletion_remain) = match self.get_client_state() {
            ClientState::CLIENTSTATE_IN_USUAL => (1, 0),
            ClientState::CLIENTSTATE_IN_WAIT_DELETION => {
                let remain = self
                    .db
                    .deletion_delay_time
                    .saturating_sub(now)
                    .clamp(0, i64::from(i32::MAX));
                (2, i32::try_from(remain).unwrap_or(i32::MAX))
            }
            ClientState::CLIENTSTATE_IN_STUCK => (3, 0),
            state => {
                tracing::error!(
                    state = state.0,
                    pcid = self.db.pcid,
                    "[pc], fetch info exception; unknown client-state"
                );
                (0, 0)
            }
        };
        Some(LobbyLobbyGateGetCharacterInfoListOkItem {
            pcid: self.db.pcid,
            slotid: self.db.slotid.0,
            belonging_world: self.db.belonging_world,
            name: WStr::from_bytes(&self.db.name)?,
            showcase: &self.db.showcase,
            last_play_end_time: self.db.last_play_end_time,
            state: client_state,
            jumping_character_state: self.db.jumping_character_state.cast_unsigned(),
            delete_remain_time: deletion_remain,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn character(pcid: u64, state: CharacterState) -> Character {
        Character {
            db: CharacterDb {
                pcid,
                slotid: Id128::from_halves(pcid, 0x51),
                belonging_world: 1101,
                job: 1,
                level: 45,
                name: CharacterDb::name_units("Jin".encode_utf16()),
                deletion_delay_time: 1_000,
                last_play_end_time: 500,
                jumping_character_state: 0,
                showcase: vec![1, 2, 3],
                state,
                block: false,
            },
            status: Status::default(),
        }
    }

    #[test]
    fn get_client_state_maps_each_db_state() {
        let map = [
            (CharacterState::IN_INVALID, ClientState::CLIENTSTATE_UNKNOWN),
            (CharacterState::IN_TRY_CREATE, ClientState::CLIENTSTATE_UNKNOWN),
            (CharacterState::IN_NORMAL, ClientState::CLIENTSTATE_IN_USUAL),
            (CharacterState::IN_TRY_DELETE, ClientState::CLIENTSTATE_IN_STUCK),
            (
                CharacterState::IN_WAIT_DELETE,
                ClientState::CLIENTSTATE_IN_WAIT_DELETION,
            ),
            (CharacterState::IN_TRY_RESTORE, ClientState::CLIENTSTATE_IN_STUCK),
            (CharacterState::IN_DELETED, ClientState::CLIENTSTATE_UNKNOWN),
        ];
        for (db, client) in map {
            assert_eq!(character(1, db).get_client_state(), client);
        }
    }

    #[test]
    fn fetch_character_info_usual_has_no_remain() {
        let c = character(7, CharacterState::IN_NORMAL);
        let info = c.fetch_character_info(900).unwrap();
        assert_eq!((info.state, info.delete_remain_time), (1, 0));
        assert_eq!(info.pcid, 7);
    }

    #[test]
    fn fetch_character_info_wait_deletion_gives_remain() {
        let c = character(7, CharacterState::IN_WAIT_DELETE);
        assert_eq!(c.fetch_character_info(900).unwrap().delete_remain_time, 100);
        assert_eq!(c.fetch_character_info(900).unwrap().state, 2);
    }

    #[test]
    fn fetch_character_info_wait_deletion_past_time_gives_zero() {
        let c = character(7, CharacterState::IN_WAIT_DELETE);
        assert_eq!(c.fetch_character_info(2_000).unwrap().delete_remain_time, 0);
    }

    #[test]
    fn fetch_character_info_unknown_state_gives_zero() {
        let c = character(7, CharacterState::IN_DELETED);
        assert_eq!(c.fetch_character_info(0).unwrap().state, 0);
    }
}
