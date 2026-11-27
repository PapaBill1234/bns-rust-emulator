//! More functions of `CliSession` and `Presence` (card ld-session). C++ file: `CliSession.cpp`.
//!
//! LIFT: the functions are in a second module, so that parallel work on `cli_session.rs` has no conflicts.

use crate::cli_session::Presence;

impl Presence {
    /// PDB: `AnonymousLobbyGatePresence::IsEqual` (LobbyDaemon 0x3a4a0), `LobbyGatePresence::IsEqual` (0x3a760)
    /// and `GameWorldPresence::IsEqual`. `None` is the C++ null pointer.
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
}
