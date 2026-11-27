//! The manage side: the sessions of a manage tool on the `manage-port`. C++ files: `ManageChannel.cpp` and
//! `LobbyManagePacketHandler.cpp`.
//!
//! A manage session lives on the shard that accepted it. The cleanup of the account index runs on the shard
//! that owns the account. The cleanup of the pc-id index visits the shards one by one, because each shard has
//! only the pc-ids of its own sessions. The reply goes back to the manage session from the shard that did the
//! work.

use std::collections::HashMap;

use contract::service::Frame;
use contract::wire::MAX_BODY;
use contract::{Address, Command, Cx, Encode, EncodeError, SessionId, ShardId, Writer};
use proto::lobby_manage::{
    LobbyManageCleanupGameAccountIdIndexFail, LobbyManageCleanupGameAccountIdIndexOk,
    LobbyManageCleanupGameAccountIdIndexReq, LobbyManageCleanupPcidIndexFail, LobbyManageCleanupPcidIndexOk,
    LobbyManageCleanupPcidIndexReq, LobbyManageFailReason, LobbyManageHelloFail, LobbyManageHelloOk,
    LobbyManageHelloReq, LobbyManageMainPacketCommand,
};

use crate::{Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// PDB: the `packetVersion` that `HandleLobbyManage_HelloReq` (0x587d0) requires.
pub const LOBBYMANAGE_PACKET_VERSION: i16 = 7;

/// PDB: `LOBBYMANAGE_CMD_MIN`, the first valid command.
const CMD_MIN: u16 = LobbyManageMainPacketCommand::LOBBYMANAGE_CMD_MIN.0;
/// PDB: `LOBBYMANAGE_CMD_MAX`, one after the last valid command.
const CMD_MAX: u16 = LobbyManageMainPacketCommand::LOBBYMANAGE_CMD_MAX.0;

/// PDB: `LobbyManagePacketLobbySideHandlerList` (17 entries). Gives `auth` for each command that has a
/// handler, and `None` for a command with no handler. No entry is a fragment handler.
const fn handler_auth(cmd: u16) -> Option<bool> {
    match cmd {
        1 => Some(false),
        4 | 5 | 8 | 11 | 14 => Some(true),
        _ => None,
    }
}

/// PDB: `ManageChannel`. The channel of a manage session after its hello.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManageChannel {
    /// PDB: `_manageWid`.
    pub manage_wid: u16,
}

impl ManageChannel {
    /// PDB: `ManageChannel::GetId` (LobbyDaemon 0x58770).
    #[must_use]
    pub fn get_id(&self) -> u64 {
        u64::from(self.manage_wid)
    }
}

/// LIFT: the manage sessions of one shard. The C++ keeps the channel in the session (`Session::GetChannel`).
/// `None` is a session with no hello.
#[derive(Debug, Default)]
pub struct ManageSessions {
    sessions: HashMap<SessionId, Option<ManageChannel>>,
}

impl ManageSessions {
    /// True if the session is a manage session of this shard.
    #[must_use]
    pub fn contains(&self, session: SessionId) -> bool {
        self.sessions.contains_key(&session)
    }

    /// The channel of a manage session that did its hello.
    #[must_use]
    pub fn channel(&self, session: SessionId) -> Option<ManageChannel> {
        self.sessions.get(&session).copied().flatten()
    }
}

/// LIFT: the manage work that runs on another shard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManageMsg {
    /// The cleanup of one account index. It goes to the shard that owns the account.
    CleanupGameAccountIdIndex {
        /// The manage session.
        session: SessionId,
        /// C++: `tid`.
        tid: u64,
        /// C++: `account`.
        account: Id128,
    },
    /// The cleanup of one pc-id index. It goes from shard to shard until one shard has the index.
    CleanupPcidIndex {
        /// The manage session.
        session: SessionId,
        /// C++: `tid`.
        tid: u64,
        /// C++: `pcid`.
        pcid: u64,
        /// C++: `wid`.
        wid: i16,
        /// The number of shards that did the search, with the receiver shard.
        hops: u16,
    },
    /// A frame `[cmd][body]` for a manage session of the receiver shard.
    Frame {
        /// The manage session.
        session: SessionId,
        /// The frame.
        frame: Vec<u8>,
    },
}

/// LIFT: `Session::Send` from any shard. The shard that owns the session writes into its outbox. Each other
/// shard posts a [`ManageMsg::Frame`].
fn send_to_session<P: Command + Encode>(
    cx: &mut Cx<'_, Msg, Job>,
    s: SessionId,
    packet: &P,
) -> Result<(), EncodeError> {
    if s.shard() == cx.shard.id {
        return cx.send(s, packet);
    }
    let mut frame = Vec::with_capacity(16);
    frame.extend_from_slice(&P::CMD.to_le_bytes());
    packet.encode(&mut Writer::new(&mut frame, MAX_BODY))?;
    cx.post(
        Address::SessionOwner(s),
        Msg::Manage(ManageMsg::Frame { session: s, frame }),
    );
    Ok(())
}

/// PDB: `ManageChannel::SendCleanupGameAccountIdIndexOk` (LobbyDaemon 0x5b8a0).
pub fn send_cleanup_game_account_id_index_ok(cx: &mut Cx<'_, Msg, Job>, s: SessionId, tid: u64) {
    if let Err(error) = send_to_session(cx, s, &LobbyManageCleanupGameAccountIdIndexOk { tid }) {
        tracing::error!(
            tid,
            session_id = s.raw(),
            %error,
            "[manage], send cleanup game-account-id index ok fail; compose fail"
        );
    }
}

/// PDB: `ManageChannel::SendCleanupGameAccountIdIndexFail` (LobbyDaemon 0x5b9d0).
pub fn send_cleanup_game_account_id_index_fail(
    cx: &mut Cx<'_, Msg, Job>,
    s: SessionId,
    tid: u64,
    reason: LobbyManageFailReason,
) {
    let packet = LobbyManageCleanupGameAccountIdIndexFail {
        tid,
        fail_reason: reason,
    };
    if let Err(error) = send_to_session(cx, s, &packet) {
        tracing::error!(
            tid,
            reason = reason.0,
            session_id = s.raw(),
            %error,
            "[manage], send game-account-id index fail fail; compose fail"
        );
    }
}

/// PDB: `ManageChannel::SendCleanupPcidIndexOk` (LobbyDaemon 0x5bb10).
pub fn send_cleanup_pcid_index_ok(cx: &mut Cx<'_, Msg, Job>, s: SessionId, tid: u64) {
    if let Err(error) = send_to_session(cx, s, &LobbyManageCleanupPcidIndexOk { tid }) {
        tracing::error!(
            tid,
            session_id = s.raw(),
            %error,
            "[manage], send cleanup pc-id index ok fail; compose fail"
        );
    }
}

/// PDB: `ManageChannel::SendCleanupPcidIndexFail` (LobbyDaemon 0x5bc40).
pub fn send_cleanup_pcid_index_fail(
    cx: &mut Cx<'_, Msg, Job>,
    s: SessionId,
    tid: u64,
    reason: LobbyManageFailReason,
) {
    let packet = LobbyManageCleanupPcidIndexFail {
        tid,
        fail_reason: reason,
    };
    if let Err(error) = send_to_session(cx, s, &packet) {
        tracing::error!(
            tid,
            reason = reason.0,
            session_id = s.raw(),
            %error,
            "[manage], send cleanup pc-id index fail fail; compose fail"
        );
    }
}

impl LobbyDaemon {
    /// PDB: `ManageSessionHandler::OnAccept` (LobbyDaemon 0x5b140).
    pub(crate) fn manage_session_handler_on_accept(&mut self, session: SessionId) {
        tracing::info!(session_id = session.raw(), "[manage], accepted manager session");
        self.manage.sessions.insert(session, None);
    }

    /// PDB: `ManageSessionHandler::OnClose` (LobbyDaemon 0x5b1c0). Returns false if the session is not a manage
    /// session.
    pub(crate) fn manage_session_handler_on_close(&mut self, session: SessionId) -> bool {
        match self.manage.sessions.remove(&session) {
            None => false,
            Some(Some(channel)) => {
                tracing::error!(
                    mgt_wid = channel.manage_wid,
                    session_id = session.raw(),
                    "[manage], closed"
                );
                true
            }
            Some(None) => {
                tracing::error!(session_id = session.raw(), "[manage], not authed session closed");
                true
            }
        }
    }

    /// PDB: `ManageSessionHandler::PacketHandler` (LobbyDaemon 0x5b2a0). A `false` result closes the session.
    ///
    /// LIFT: the C++ test "packet size below 2" is in the framing of the host (`Frame::parse`). The C++ test
    /// of a null session or packet has no Rust form.
    pub(crate) fn manage_session_handler_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let cmd = frame.cmd;
        let session_id = session.raw();
        if !(CMD_MIN..CMD_MAX).contains(&cmd) {
            tracing::error!(
                cmd,
                session_id,
                "[manage], handle packet failed; packet command out of range"
            );
            return false;
        }
        let Some(auth) = handler_auth(cmd) else {
            tracing::error!(
                cmd,
                session_id,
                "[manage], handle packet failed; handler not exists"
            );
            return false;
        };
        if !auth {
            tracing::debug!(cmd, session_id, "[manage], handle begin");
            let result = self.handle_lobby_manage_hello_req(cx, session, frame);
            tracing::debug!(cmd, session_id, "[manage], handle end");
            return result;
        }
        let Some(channel) = self.manage.channel(session) else {
            tracing::error!(
                cmd,
                session_id,
                "[manage], handle packet fail; unknown handler type"
            );
            return false;
        };
        let mgt_wid = channel.manage_wid;
        tracing::debug!(cmd, session_id, mgt_wid, "[manage], handle begin");
        // PARITY: the C++ ignores the result of an `auth` handler. The session stays open.
        match cmd {
            LobbyManageCleanupGameAccountIdIndexReq::CMD => {
                self.handle_lobby_manage_cleanup_game_account_id_index_req(cx, session, frame);
            }
            LobbyManageCleanupPcidIndexReq::CMD => {
                self.handle_lobby_manage_cleanup_pcid_index_req(cx, session, frame);
            }
            _ => {
                // ❓ `HandleLobbyManage_AnnounceNotify` (0x589b0), `HandleLobbyManage_KickReq` (0x58b00) and
                // `HandleLobbyManage_RetryMileageDepositReq` (0x59820) are `LIFT_STUB` in the lift. The core
                // does nothing for them.
                tracing::error!(cmd, session_id, mgt_wid, "[manage], handler not lifted");
            }
        }
        tracing::debug!(cmd, session_id, mgt_wid, "[manage], handle end");
        true
    }

    /// PDB: `HandleLobbyManage_HelloReq` (LobbyDaemon 0x587d0).
    fn handle_lobby_manage_hello_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        let req = match frame.decode::<LobbyManageHelloReq>() {
            Ok(req) => req,
            Err(error) => {
                tracing::error!(session_id, %error, "[manage], handle hello fail; decompose fail");
                let fail = LobbyManageHelloFail {
                    fail_reason: LobbyManageFailReason::LOBBYMANAGE_UNKNOWN_ERROR,
                };
                let _ = cx.send(session, &fail);
                return false;
            }
        };
        if req.packet_version != LOBBYMANAGE_PACKET_VERSION {
            tracing::error!(
                require_packet_version = LOBBYMANAGE_PACKET_VERSION,
                session_id,
                mgt_wid = req.manage_wid,
                packet_version = req.packet_version,
                "[manage], handle hello fail; packet version mismatch"
            );
            let fail = LobbyManageHelloFail {
                fail_reason: LobbyManageFailReason::LOBBYMANAGE_HELLOFAILREASON_INVALID_PACKET_VERSION,
            };
            let _ = cx.send(session, &fail);
            return false;
        }
        // BUG(fixed): 0x587d0: the C++ does not check the new channel for null before `SetSession`. Fix: the
        // insert cannot fail. Client sees: same.
        let channel = ManageChannel {
            manage_wid: req.manage_wid.cast_unsigned(),
        };
        // PARITY: a second hello replaces the channel, as `SetSession` with a new channel does.
        self.manage.sessions.insert(session, Some(channel));
        let _ = cx.send(session, &LobbyManageHelloOk {});
        tracing::info!(
            session_id,
            mgt_wid = req.manage_wid,
            packet_version = req.packet_version,
            "[manage], handle hello ok"
        );
        true
    }

    /// PDB: `HandleLobbyManage_CleanupGameAccountIdIndexReq` (LobbyDaemon 0x590a0). Step 1: decodes the packet
    /// and routes the work to the shard that owns the account.
    fn handle_lobby_manage_cleanup_game_account_id_index_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let req = match frame.decode::<LobbyManageCleanupGameAccountIdIndexReq>() {
            Ok(req) => req,
            Err(error) => {
                tracing::error!(
                    session_id = session.raw(),
                    %error,
                    "[manage], handle cleanup game-account-id index req fail; decompose fail"
                );
                return true;
            }
        };
        // LIFT: the C++ branch "cli-session manager unavailable" (fail reason 2) cannot occur: each shard has
        // its session table from the start.
        let account = Id128(req.account);
        let owner = Self::owner_shard(self.shard, &account);
        if owner == self.shard.id {
            self.cleanup_game_account_id_index(cx, session, req.tid, account);
        } else {
            cx.post(
                Address::Shard(owner),
                Msg::Manage(ManageMsg::CleanupGameAccountIdIndex {
                    session,
                    tid: req.tid,
                    account,
                }),
            );
        }
        true
    }

    /// PDB: `HandleLobbyManage_CleanupGameAccountIdIndexReq` (LobbyDaemon 0x590a0). Step 2: runs on the shard
    /// that owns the account.
    fn cleanup_game_account_id_index(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        tid: u64,
        account: Id128,
    ) {
        let Some(clikey) = self.clisessions.index.select_index_account(&account) else {
            tracing::error!(
                session_id = session.raw(),
                tid,
                game_account_id = %account,
                "[manage], handle cleanup game-account-id index req fail; no such game-account-id index"
            );
            send_cleanup_game_account_id_index_fail(
                cx,
                session,
                tid,
                LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION,
            );
            return;
        };
        self.clisessions.index.delete_index_account(&account);
        send_cleanup_game_account_id_index_ok(cx, session, tid);
        let cli_state = self.cli_state_text(clikey);
        tracing::debug!(
            cli_key = clikey,
            cli_state = %cli_state,
            session_id = session.raw(),
            tid,
            game_account_id = %account,
            "[manage], handle cleanup game-account-id index req ok"
        );
    }

    /// PDB: `HandleLobbyManage_CleanupPcidIndexReq` (LobbyDaemon 0x59470). Step 1: decodes the packet and starts
    /// the search on this shard.
    fn handle_lobby_manage_cleanup_pcid_index_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let req = match frame.decode::<LobbyManageCleanupPcidIndexReq>() {
            Ok(req) => req,
            Err(error) => {
                tracing::error!(
                    session_id = session.raw(),
                    %error,
                    "[manage], handle cleanup pc-id index fail; decompose fail"
                );
                return false;
            }
        };
        // LIFT: the C++ branch "cli-session manager not available" (fail reason 2) cannot occur. See the account
        // cleanup.
        self.cleanup_pcid_index(cx, session, req.tid, req.pcid, req.wid, 1);
        true
    }

    /// PDB: `HandleLobbyManage_CleanupPcidIndexReq` (LobbyDaemon 0x59470). Step 2: looks in the index of this
    /// shard. If the index does not have the pc-id, the next shard looks. The last shard sends the fail.
    ///
    /// PARITY: the C++ has one index for the process. The search visits the shards in order, so the reply can
    /// come later than a reply to a later request. The manage tool matches a reply by its `tid`.
    fn cleanup_pcid_index(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        tid: u64,
        pcid: u64,
        wid: i16,
        hops: u16,
    ) {
        if let Some(clikey) = self.clisessions.index.select_index_pcid(wid, pcid) {
            self.clisessions.index.delete_index_pcid(wid, pcid);
            send_cleanup_pcid_index_ok(cx, session, tid);
            let cli_state = self.cli_state_text(clikey);
            tracing::debug!(
                cli_key = clikey,
                cli_state = %cli_state,
                session_id = session.raw(),
                tid,
                pcid,
                wid,
                "[manage], handle cleanup pc-id index ok"
            );
            return;
        }
        if hops < self.shard.count {
            let next = ShardId((self.shard.id.0 + 1) % self.shard.count);
            cx.post(
                Address::Shard(next),
                Msg::Manage(ManageMsg::CleanupPcidIndex {
                    session,
                    tid,
                    pcid,
                    wid,
                    hops: hops + 1,
                }),
            );
            return;
        }
        tracing::error!(
            session_id = session.raw(),
            tid,
            pcid,
            wid,
            "[manage], handle cleanup pc-id index fail; no such pc-id index"
        );
        send_cleanup_pcid_index_fail(
            cx,
            session,
            tid,
            LobbyManageFailReason::LOBBYMANAGE_NO_SUCH_SESSION,
        );
    }

    // LIFT: the `cli-state:%d.%d` text of the logs. An empty text if the index has a cli-key with no session.
    fn cli_state_text(&self, clikey: u64) -> String {
        self.clisessions
            .select(clikey)
            .map_or_else(String::new, |s| s.state.to_string())
    }

    /// LIFT: the manage work of another shard. See [`ManageMsg`].
    pub(crate) fn on_manage_message(&mut self, cx: &mut Cx<'_, Msg, Job>, msg: ManageMsg) {
        match msg {
            ManageMsg::CleanupGameAccountIdIndex {
                session,
                tid,
                account,
            } => {
                self.cleanup_game_account_id_index(cx, session, tid, account);
            }
            ManageMsg::CleanupPcidIndex {
                session,
                tid,
                pcid,
                wid,
                hops,
            } => self.cleanup_pcid_index(cx, session, tid, pcid, wid, hops),
            ManageMsg::Frame { session, frame } => {
                if let Err(error) = cx.out.send_frame(session, &frame) {
                    tracing::error!(session_id = session.raw(), %error, "[manage], send fail");
                }
            }
        }
    }
}
