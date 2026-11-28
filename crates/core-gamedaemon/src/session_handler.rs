//! The session handler callbacks of the GameDaemon ports and the hello of 2 peer channels (C++
//! `*channel*.cpp`, `gamedaemon.cpp`, `clientsessionhandler.cpp`).
//!
//! A refusing callback logs a "== CRASH ==" line and gives `false`. The C++ dispatcher then closes
//! the session (`CloseMode::Abort` in the Rust host). `AlertSender::Write` maps to the same
//! `tracing` line (rules.tsv).

use contract::wire::{EncodeError, Writer};

/// Logs one refusal line and gives `false`.
fn refuse(line: &str) -> bool {
    tracing::error!("{}", line);
    false
}

/// PDB: `ArenaGameSessionHandler::OnAccept` (GameDaemon 0x36480).
pub fn arena_game_session_handler_on_accept() -> bool {
    refuse("== CRASH == [arena-game], cannot accept from game (arena connect to game)")
}

/// PDB: `GameSideArenaLobbySessionHandler::OnAccept` (GameDaemon 0xd26d0).
pub fn game_side_arena_lobby_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-arenalobby], cannot accept from arena lobby (game connect to arenalobby)")
}

/// PDB: `LobbyDaemonSessionHandler::OnAccept` (GameDaemon 0x13e280).
pub fn lobby_daemon_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-lobbyd], cannot accept from lobbyd (game connect to lobbyd)")
}

/// PDB: `MarketDealerAgentSessionHandler::OnAccept` (GameDaemon 0x15af30).
pub fn market_dealer_agent_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-marketD], cannot accept from marketD (game connect to marketD)")
}

/// PDB: `MarketReaderAgentSessionHandler::OnAccept` (GameDaemon 0x1618f0).
pub fn market_reader_agent_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-marketR], cannot accept from marketR (game connect to marketR)")
}

/// PDB: `PetitionSessionHandler::OnAccept` (GameDaemon 0x18c8a0).
pub fn petition_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-petition], cannot accept from petitiond (game connect to petitiond)")
}

/// PDB: `PostOfficeAgentSessionHandler::OnAccept` (GameDaemon 0x1961b0).
pub fn post_office_agent_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-post], cannot accept from posta (game connect to posta)")
}

/// PDB: `SmartCouponSessionHandler::OnAccept` (GameDaemon 0x28030).
pub fn smart_coupon_session_handler_on_accept() -> bool {
    refuse("== CRASH == [game-smart], cannot accept from smart (game connect to smart)")
}

/// PDB: `BuilderSessionHandler::OnConnect` (GameDaemon 0x33ab30).
pub fn builder_session_handler_on_connect() -> bool {
    refuse("== CRASH == [builder session handler], OnConnect; called ... wrong")
}

/// PDB: `ClientSessionHandler::OnConnect` (GameDaemon 0x7d810).
pub fn client_session_handler_on_connect() -> bool {
    refuse("== CRASH == [client session handler], OnConnect; called ... wrong")
}

/// PDB: `GameArenaSessionHandler::OnConnect` (GameDaemon 0xbdb70).
pub fn game_arena_session_handler_on_connect() -> bool {
    refuse("== CRASH == [game-arena], cannot connect game to arena (arena connect to game)")
}

/// PDB: `ManageSessionHandler::OnConnect` (GameDaemon 0x33a250).
pub fn manage_session_handler_on_connect() -> bool {
    refuse("== CRASH == [manage session handler], OnConnect; called ... wrong")
}

/// PDB: `BuilderSessionHandler::OnAccept` (GameDaemon 0x33aaf0).
pub fn builder_session_handler_on_accept(session_id: u64) -> bool {
    tracing::debug!("Builder Session({:X}), Accepted", session_id);
    true
}

/// PDB: `GameArenaSessionHandler::OnAccept` (GameDaemon 0xbdb30).
pub fn game_arena_session_handler_on_accept(session_id: u64) -> bool {
    tracing::debug!("[game-arena], accepted, session:{:#x}", session_id);
    true
}

/// PDB: `ManagementdChannel::onCloseAll` (GameDaemon 0x156be0).
pub fn managementd_channel_on_close_all() -> bool {
    tracing::error!("[managementd channel], all gamed session closed");
    true
}

/// The hello command of the achievement and ranking links.
// LIFT: the C++ sends the literal 1 (0x32f90, 0x1af180). No PDB enum name is known.
pub const PEER_HELLO_CMD: u16 = 1;

/// LIFT: the ping counters and the cluster id of a peer channel (`AchievementDaemonChannel`,
/// `RankingChannel`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeerChannel {
    /// PDB `_pingSent`.
    pub ping_sent: i32,
    /// PDB `_pingReceived`.
    pub ping_received: i32,
    /// PDB `_clusterId`.
    pub cluster_id: i16,
}

impl PeerChannel {
    fn log_connect(tag: &str, session_id: u64, first_connected: bool) {
        if first_connected {
            tracing::debug!("[{}], connected, session-id:{:#x}", tag, session_id);
        } else {
            tracing::debug!("[{}], reconnected, session-id:{:#x}", tag, session_id);
        }
    }

    /// PDB: `AchievementDaemonChannel::onConnect` (GameDaemon 0x32f90).
    ///
    /// Clears the ping counters and writes the hello body (format `"hiih"` after the command):
    /// 10, 33, cluster id. The caller sends it with command [`PEER_HELLO_CMD`].
    // ❓ the meaning of 10 and 33 is not known (literals in the C++).
    pub fn achievement_on_connect(
        &mut self,
        session_id: u64,
        first_connected: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        Self::log_connect("achievement-channel", session_id, first_connected);
        self.ping_sent = 0;
        self.ping_received = 0;
        Writer::new(out, 4000).i32(10)?.i32(33)?.i16(self.cluster_id)?;
        Ok(())
    }

    /// PDB: `RankingChannel::onConnect` (GameDaemon 0x1af180).
    ///
    /// Clears the ping counters and writes the hello body (format `"hhh"` after the command): 10,
    /// cluster id. The caller sends it with command [`PEER_HELLO_CMD`].
    pub fn ranking_on_connect(
        &mut self,
        session_id: u64,
        first_connected: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        Self::log_connect("ranking-channel", session_id, first_connected);
        self.ping_sent = 0;
        self.ping_received = 0;
        Writer::new(out, 4000).i16(10)?.i16(self.cluster_id)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusing_callbacks_give_false() {
        let results = [
            arena_game_session_handler_on_accept(),
            game_side_arena_lobby_session_handler_on_accept(),
            lobby_daemon_session_handler_on_accept(),
            market_dealer_agent_session_handler_on_accept(),
            market_reader_agent_session_handler_on_accept(),
            petition_session_handler_on_accept(),
            post_office_agent_session_handler_on_accept(),
            smart_coupon_session_handler_on_accept(),
            builder_session_handler_on_connect(),
            client_session_handler_on_connect(),
            game_arena_session_handler_on_connect(),
            manage_session_handler_on_connect(),
        ];
        assert!(results.iter().all(|ok| !*ok));
    }

    #[test]
    fn accepting_callbacks_give_true() {
        assert!(builder_session_handler_on_accept(1));
        assert!(game_arena_session_handler_on_accept(1));
        assert!(managementd_channel_on_close_all());
    }

    fn channel() -> PeerChannel {
        PeerChannel {
            ping_sent: 3,
            ping_received: 2,
            cluster_id: 0x0102,
        }
    }

    #[test]
    fn achievement_hello_clears_pings_and_writes_body() {
        for first in [true, false] {
            let mut c = channel();
            let mut out = Vec::new();
            c.achievement_on_connect(1, first, &mut out).unwrap();
            assert_eq!((c.ping_sent, c.ping_received), (0, 0));
            assert_eq!(out, [10, 0, 0, 0, 33, 0, 0, 0, 2, 1]);
        }
    }

    #[test]
    fn ranking_hello_clears_pings_and_writes_body() {
        for first in [true, false] {
            let mut c = channel();
            let mut out = Vec::new();
            c.ranking_on_connect(1, first, &mut out).unwrap();
            assert_eq!((c.ping_sent, c.ping_received), (0, 0));
            assert_eq!(out, [10, 0, 2, 1]);
        }
    }
}
