//! More functions of `CliSession` and `Presence` (card ld-session). C++ file: `CliSession.cpp`.
//!
//! LIFT: the functions are in a second module, so that parallel work on `cli_session.rs` has no conflicts.

use crate::cli_session::{CliSession, Presence};

impl Presence {
    /// PDB: `AnonymousLobbyGatePresence::IsEqual` (LobbyDaemon 0x3a4a0), `LobbyGatePresence::IsEqual` (0x3a760).
    /// PDB: `GameWorldPresence::IsEqual` (LobbyDaemon 0x3adf0). `None` is the C++ null pointer.
    ///
    /// - An anonymous gate presence compares the gate and the gate key.
    /// - A gate presence compares only the gate wid.
    /// - A game world presence compares the wid and the game key, and both pc ids must not be 0.
    #[must_use]
    pub fn is_equal(&self, other: Option<&Self>) -> bool {
        let Some(other) = other else {
            return false;
        };
        match (self, other) {
            (
                Self::AnonymousLobbyGate { lgate, gatekey },
                Self::AnonymousLobbyGate {
                    lgate: other_lgate,
                    gatekey: other_gatekey,
                },
            ) => lgate == other_lgate && gatekey == other_gatekey,
            (
                Self::LobbyGate { gatewid, .. },
                Self::LobbyGate {
                    gatewid: other_gatewid,
                    ..
                },
            ) => gatewid == other_gatewid,
            (
                Self::GameWorld { wid, pcid, gamekey },
                Self::GameWorld {
                    wid: other_wid,
                    pcid: other_pcid,
                    gamekey: other_gamekey,
                },
            ) => wid == other_wid && *pcid != 0 && *other_pcid != 0 && gamekey == other_gamekey,
            _ => false,
        }
    }
}

/// PDB: `Role`. One bit for each role value 1..7.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Role {
    /// PDB: `Role::_roles`.
    pub roles: u8,
}

impl Role {
    /// PDB: `Role::ROLE_ADMIN`.
    pub const ROLE_ADMIN: u32 = 1;
    /// PDB: `Role::ROLE_CBT`.
    pub const ROLE_CBT: u32 = 2;
    /// PDB: `Role::ROLE_VIP`.
    pub const ROLE_VIP: u32 = 3;
    /// PDB: `Role::ROLE_IN_COMPANY`.
    pub const ROLE_IN_COMPANY: u32 = 4;
    /// PDB: `Role::ROLE_CBT_PC_CAFE`.
    pub const ROLE_CBT_PC_CAFE: u32 = 5;
    /// PDB: `Role::ROLE_FULL_CBT`.
    pub const ROLE_FULL_CBT: u32 = 6;
    /// PDB: `Role::ROLE_QA`.
    pub const ROLE_QA: u32 = 7;
    /// PDB: `Role::ROLE_COUNT`.
    pub const ROLE_COUNT: u32 = 8;

    /// PDB: `Role::Set`. Inline (no RVA); `CliSession::setRole` (LobbyDaemon 0x39f70) holds the body.
    /// A value out of 1..7 sets no bit and gives false.
    pub const fn set(&mut self, role: u32) -> bool {
        if role < Self::ROLE_ADMIN || role >= Self::ROLE_COUNT {
            return false;
        }
        self.roles |= 1 << (role - 1);
        true
    }

    /// PDB: `Role::Reset`. Inline (no RVA); `CliSession::setRole` (LobbyDaemon 0x39f70) holds the body.
    pub const fn reset(&mut self) {
        self.roles = 0;
    }
}

/// PDB: `Authority::Operation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum AuthorityOperation {
    /// PDB: `OP_MANAGE_CHARACTER_ON_NOT_ALLOWED`.
    ManageCharacterOnNotAllowed = 0,
    /// PDB: `OP_CREATE_CHARACTER_ON_NEW_ACCOUNT_CREATION_NOT_ALLOWED`.
    CreateCharacterOnNewAccountCreationNotAllowed = 1,
    /// PDB: `OP_ENTER_GAMEWORLD_ON_ENTRANCE_NOT_ALLOWED`.
    EnterGameworldOnEntranceNotAllowed = 2,
    /// PDB: `OP_ENTER_GAMEWORLD_ON_FULL`.
    EnterGameworldOnFull = 3,
}

/// PDB: `Authority::Table`. One flag for each [`AuthorityOperation`].
pub type AuthorityTable = [bool; 4];

/// PDB: `GRoleAuthorityTable` (LobbyDaemon .data 0x201d70). The index is the role value.
pub const G_ROLE_AUTHORITY_TABLE: [AuthorityTable; Role::ROLE_COUNT as usize] = [
    [false, false, false, false],
    [true, true, true, true],
    [false, false, false, false],
    [false, false, false, true],
    [false, false, false, false],
    [false, false, false, false],
    [false, false, false, false],
    [true, true, true, true],
];

/// PDB: `Authority`. The operations that the roles of the session allow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Authority {
    /// PDB: `Authority::_table`.
    pub table: AuthorityTable,
}

impl Authority {
    /// PDB: `Authority::Merge`. Inline (no RVA); `CliSession::setRole` (LobbyDaemon 0x39f70) holds the body.
    pub fn merge(&mut self, table: &AuthorityTable) {
        for (field, add) in self.table.iter_mut().zip(table) {
            *field |= *add;
        }
    }

    /// PDB: `Authority::Authorize`. Inline (no RVA); `ChangeCharacterRaceJob::init` (LobbyDaemon 0x1ed90) reads
    /// the field.
    #[must_use]
    pub const fn authorize(&self, op: AuthorityOperation) -> bool {
        self.table[op as usize]
    }
}

impl CliSession {
    /// PDB: `CliSession::removeCharacter` (LobbyDaemon 0x35d30).
    ///
    /// A pcid of 0 does nothing. Only the first character with the pcid goes.
    pub fn remove_character(&mut self, pcid: u64) {
        if pcid == 0 {
            return;
        }
        if let Some(i) = self.characters.iter().position(|c| c.db.pcid == pcid) {
            self.characters.remove(i);
        }
    }

    /// PDB: `CliSession::setRole` (LobbyDaemon 0x39f70).
    ///
    /// The C++ resets `_acb._roles` but does not reset `_auth`: each call adds to the old authority. A role value
    /// out of 1..7 sets no bit. A value below `ROLE_COUNT` merges its table row (row 0 is empty). The result is
    /// always true.
    pub fn set_role(&mut self, roles: &[u32]) -> bool {
        self.acb.roles.reset();
        for &role in roles {
            self.acb.roles.set(role);
            if role < Role::ROLE_COUNT {
                self.auth.merge(&G_ROLE_AUTHORITY_TABLE[role as usize]);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli_session::PresenceKind;
    use crate::tests::lgate;

    #[test]
    fn is_equal_null_and_other_kind_are_false() {
        let gate = Presence::LobbyGate {
            gatewid: 11,
            node: false,
        };
        assert!(!gate.is_equal(None));
        let anon = Presence::AnonymousLobbyGate {
            lgate: lgate(),
            gatekey: 5,
        };
        assert!(!gate.is_equal(Some(&anon)));
        assert!(!anon.is_equal(Some(&gate)));
    }

    #[test]
    fn is_equal_anonymous_compares_gate_and_gatekey() {
        let anon = Presence::AnonymousLobbyGate {
            lgate: lgate(),
            gatekey: 5,
        };
        assert_eq!(anon.get_kind(), PresenceKind::ANONYMOUS_LOBBY_GATE);
        assert!(anon.is_equal(Some(&anon)));
        let other_key = Presence::AnonymousLobbyGate {
            lgate: lgate(),
            gatekey: 6,
        };
        assert!(!anon.is_equal(Some(&other_key)));
        let mut other_gate = lgate();
        other_gate.wid += 1;
        let other_gate = Presence::AnonymousLobbyGate {
            lgate: other_gate,
            gatekey: 5,
        };
        assert!(!anon.is_equal(Some(&other_gate)));
    }

    #[test]
    fn is_equal_gate_compares_only_gatewid() {
        let a = Presence::LobbyGate {
            gatewid: 11,
            node: false,
        };
        let b = Presence::LobbyGate {
            gatewid: 11,
            node: true,
        };
        let c = Presence::LobbyGate {
            gatewid: 12,
            node: false,
        };
        assert!(a.is_equal(Some(&b)));
        assert!(!a.is_equal(Some(&c)));
    }

    #[test]
    fn is_equal_game_world_needs_pcids() {
        let world = |pcid, gamekey| Presence::GameWorld {
            wid: 1101,
            pcid,
            gamekey,
        };
        assert!(world(1, 9).is_equal(Some(&world(2, 9))));
        assert!(!world(1, 9).is_equal(Some(&world(1, 8))));
        assert!(!world(0, 9).is_equal(Some(&world(1, 9))));
        assert!(!world(1, 9).is_equal(Some(&world(0, 9))));
    }

    #[test]
    fn remove_character_removes_first_match_only() {
        use crate::character::CharacterState;
        use crate::character::tests::character;
        let mut cs = CliSession::new(1);
        cs.characters = vec![
            character(7, CharacterState::IN_NORMAL),
            character(8, CharacterState::IN_NORMAL),
            character(7, CharacterState::IN_WAIT_DELETE),
        ];
        cs.remove_character(0);
        assert_eq!(cs.characters.len(), 3);
        cs.remove_character(9);
        assert_eq!(cs.characters.len(), 3);
        cs.remove_character(7);
        let left: Vec<_> = cs.characters.iter().map(|c| (c.db.pcid, c.db.state)).collect();
        assert_eq!(
            left,
            [
                (8, CharacterState::IN_NORMAL),
                (7, CharacterState::IN_WAIT_DELETE)
            ]
        );
    }

    #[test]
    fn set_role_resets_roles_and_merges_authority() {
        let mut cs = CliSession::new(1);
        cs.acb.roles.roles = 0xff;
        assert!(cs.set_role(&[Role::ROLE_VIP, Role::ROLE_CBT]));
        assert_eq!(cs.acb.roles.roles, 0b110);
        assert!(cs.auth.authorize(AuthorityOperation::EnterGameworldOnFull));
        assert!(!cs.auth.authorize(AuthorityOperation::ManageCharacterOnNotAllowed));
        // The C++ does not reset `_auth`: the old flags stay.
        assert!(cs.set_role(&[Role::ROLE_QA]));
        assert_eq!(cs.acb.roles.roles, 0b100_0000);
        assert_eq!(cs.auth.table, [true; 4]);
        assert!(cs.set_role(&[]));
        assert_eq!(cs.acb.roles.roles, 0);
        assert_eq!(cs.auth.table, [true; 4]);
    }

    #[test]
    fn set_role_out_of_range_values() {
        let mut cs = CliSession::new(1);
        // 0 sets no bit and merges the empty row. 8 and above set no bit and merge nothing.
        assert!(cs.set_role(&[0, Role::ROLE_COUNT, 200]));
        assert_eq!(cs.acb.roles.roles, 0);
        assert_eq!(cs.auth, Authority::default());
        assert!(cs.set_role(&[Role::ROLE_ADMIN]));
        assert_eq!(cs.acb.roles.roles, 1);
        for op in [
            AuthorityOperation::ManageCharacterOnNotAllowed,
            AuthorityOperation::CreateCharacterOnNewAccountCreationNotAllowed,
            AuthorityOperation::EnterGameworldOnEntranceNotAllowed,
            AuthorityOperation::EnterGameworldOnFull,
        ] {
            assert!(cs.auth.authorize(op));
        }
    }

    #[test]
    fn role_set_bounds() {
        let mut r = Role::default();
        assert!(!r.set(0));
        assert!(!r.set(Role::ROLE_COUNT));
        assert!(r.set(Role::ROLE_ADMIN));
        assert!(r.set(Role::ROLE_QA));
        assert_eq!(r.roles, 0b100_0001);
        r.reset();
        assert_eq!(r.roles, 0);
    }
}
