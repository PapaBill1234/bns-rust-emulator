//! The info gate side. C++ files: `InfoGateChannel.cpp`, `LobbyInfoGatePacketHandler.cpp` and
//! `LobbyInfoGatePacketLobbySideHandlerList.cpp`.
//!
//! An info gate connects to the lobby. Its `HelloReq` registers one [`InfoGateChannel`]. The gate then asks for
//! the world list and checks the info gate tokens of the clients.

use std::net::{IpAddr, SocketAddr};

use contract::service::Origin;
use contract::wire::MAX_BODY;
use contract::{Address, CloseMode, Command, Cx, Encode, EncodeError, Frame, SessionId, WStr, Writer};
use proto::FragmentPacket;
use proto::lobby_info_gate::{
    LobbyInfoGateAuthTokenFail, LobbyInfoGateAuthTokenOk, LobbyInfoGateAuthTokenReq,
    LobbyInfoGateBoastEventInWorldNotify, LobbyInfoGateFailReason, LobbyInfoGateGetWorldInfoListFail,
    LobbyInfoGateGetWorldInfoListOk, LobbyInfoGateGetWorldInfoListReq, LobbyInfoGateHelloFail,
    LobbyInfoGateHelloOk, LobbyInfoGateHelloReq,
};

use crate::bl_daemon_info::{BLDaemonId, bl_daemon_kind};
use crate::lobby_job::shard_of_key;
use crate::{Job, LobbyDaemon, Msg};
use bloodlib::string_util::Id128;

/// PDB: the packet version that `HandleLobbyInfoGate_HelloReq` (LobbyDaemon 0x56d40) requires.
pub const LOBBYINFOGATE_PACKET_VERSION: i16 = 3;

/// PDB: `InfoGateChannel`. One registered info gate.
///
/// LIFT: the Rust channel is plain data, as `LobbyGateChannel`. Each shard has a copy, so each shard can send to
/// the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfoGateChannel {
    /// The session of the gate. One shard owns it.
    pub session: SessionId,
    /// PDB: `InfoGateChannel::_rawChannel->GetId()`. The wid of the gate.
    pub wid: i16,
    /// PDB: `InfoGateChannel::_broadcastable`. `InfoGateChannel::StartBroadcast` (inline) sets it.
    pub broadcastable: bool,
}

impl InfoGateChannel {
    /// PDB: `InfoGateChannel::GetWid` (inline).
    #[must_use]
    pub const fn get_wid(&self) -> i16 {
        self.wid
    }

    /// PDB: `SharedChannel::Send`.
    ///
    /// LIFT: the shard that owns the gate session writes into its outbox. Each other shard encodes the frame and
    /// posts it to the owner ([`Msg::GateFrame`]).
    fn send<P: Command + Encode>(&self, cx: &mut Cx<'_, Msg, Job>, packet: &P) -> Result<(), EncodeError> {
        if self.session.shard() == cx.shard.id {
            return cx.send(self.session, packet);
        }
        let frame = encode_frame(packet)?;
        cx.post(
            Address::SessionOwner(self.session),
            Msg::GateFrame {
                session: self.session,
                frame,
            },
        );
        Ok(())
    }

    /// PDB: `InfoGateChannel::SendAuthTokenOk` (LobbyDaemon 0x2e6d0).
    pub fn send_auth_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        clikey: u64,
        info_gate_token: &Id128,
    ) {
        let packet = LobbyInfoGateAuthTokenOk {
            tid,
            clikey,
            info_gate_token: info_gate_token.0,
        };
        if let Err(error) = self.send(cx, &packet) {
            tracing::error!(
                tid,
                cli_key = clikey,
                infogate_token = %info_gate_token,
                %error,
                "[infogate], send auth token ok fail; compose fail"
            );
        }
    }

    /// PDB: `InfoGateChannel::SendAuthTokenFail` (LobbyDaemon 0x2e870).
    pub fn send_auth_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        tid: u64,
        clikey: u64,
        reason: LobbyInfoGateFailReason,
    ) {
        let packet = LobbyInfoGateAuthTokenFail { tid, clikey, reason };
        if let Err(error) = self.send(cx, &packet) {
            tracing::error!(tid, cli_key = clikey, reason = reason.0, %error, "[infogate], send auth token fail fail; compose fail");
        }
    }

    /// PDB: `InfoGateChannel::SendGetWorldInfoListFail` (LobbyDaemon 0x2e980).
    ///
    /// PARITY: the C++ does not use `reason`. It sends the constant 2 (`LOBBYINFOGATE_SYSTEM_ERROR`).
    pub fn send_get_world_info_list_fail(&self, cx: &mut Cx<'_, Msg, Job>, _reason: LobbyInfoGateFailReason) {
        let packet = LobbyInfoGateGetWorldInfoListFail {
            reason: LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR,
        };
        if let Err(error) = self.send(cx, &packet) {
            // PARITY: the C++ text says "send auth token fail fail".
            tracing::error!(reason = 2, %error, "[infogate], send auth token fail fail; compose fail");
        }
    }
}

/// LIFT: no PDB name. Encodes one frame `[cmd][body]`.
fn encode_frame<P: Command + Encode>(packet: &P) -> Result<Vec<u8>, EncodeError> {
    let mut frame = Vec::with_capacity(64);
    frame.extend_from_slice(&P::CMD.to_le_bytes());
    packet.encode(&mut Writer::new(&mut frame, MAX_BODY))?;
    Ok(frame)
}

/// LIFT: no PDB name. The `inet_addr` value of a peer address (`Connection::_ip`). An IPv6 peer gives `None`.
#[must_use]
pub fn peer_ipv4(peer: &SocketAddr) -> Option<u32> {
    match peer.ip() {
        IpAddr::V4(a) => Some(u32::from_le_bytes(a.octets())),
        IpAddr::V6(_) => None,
    }
}

/// PDB: `InfoGateChannelManager`. The directory of the registered info gates, one slot for each wid.
///
/// LIFT: each shard has a copy of the directory. The shard that takes a `HelloReq` adds the channel and posts
/// [`Msg::InfoGateUp`] to all shards. The number of gates is small, so the directory is a `Vec` in wid order. The
/// id range is the range of `SharedChannelList`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfoGateChannelManager {
    /// PDB: `SharedChannelList::_idmin` of `InfoGateChannelManager::_channels`.
    idmin: i16,
    /// The last id of `SharedChannelList`. `idmax < idmin` = not initialized.
    idmax: i16,
    /// PDB: `InfoGateChannelManager::_channels`.
    channels: Vec<InfoGateChannel>,
    /// LIFT: the accepted sessions of this shard and their peer addresses. PDB: `Session::_connection`.
    peers: Vec<(SessionId, SocketAddr)>,
}

impl Default for InfoGateChannelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl InfoGateChannelManager {
    /// An empty directory with no id range. Call [`Self::initialize`] before use.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            idmin: 0,
            idmax: -1,
            channels: Vec::new(),
            peers: Vec::new(),
        }
    }

    /// PDB: `InfoGateChannelManager::Initialize` (inline in `LobbyDaemon::initNetwork`, 0x9d520).
    ///
    /// LIFT: `SharedChannelList::Initialize` fails on `idmax == 0`, on `idmin > idmax` and on a second call.
    pub fn initialize(&mut self, idmin: i16, idmax: i16) -> bool {
        if idmax == 0 || idmin > idmax || self.idmax >= self.idmin {
            tracing::error!("[infogate], initialize fail; init channel list fail");
            return false;
        }
        self.idmin = idmin;
        self.idmax = idmax;
        true
    }

    const fn in_range(&self, wid: i16) -> bool {
        wid >= self.idmin && wid <= self.idmax
    }

    /// PDB: `InfoGateChannelManager::Add` (LobbyDaemon 0x2eb50). Fails on wid 0, on a wid out of the range and on
    /// a wid that is in use.
    pub fn add(&mut self, channel: InfoGateChannel) -> bool {
        if channel.wid == 0 {
            tracing::error!("[infogate], add fail; invalid parameter");
            return false;
        }
        // PDB: `SharedChannelList::Set`.
        if !self.in_range(channel.wid) {
            tracing::error!(
                id = channel.wid,
                "[shared-channel-list], add fail; id out of range"
            );
            return false;
        }
        match self.channels.binary_search_by_key(&channel.wid, |c| c.wid) {
            Ok(_) => {
                tracing::error!(
                    id = channel.wid,
                    "[shared-channel-list], add fail; already exists"
                );
                false
            }
            Err(at) => {
                self.channels.insert(at, channel);
                true
            }
        }
    }

    /// PDB: `InfoGateChannelManager::Remove` (LobbyDaemon 0x2ec10).
    pub fn remove(&mut self, wid: i16) -> Option<InfoGateChannel> {
        if wid == 0 {
            tracing::error!("[infogate], remove fail; invalid wid");
            return None;
        }
        if !self.in_range(wid) {
            // PARITY: the C++ text says "acquire" (the inline `SharedChannelList::Acquire`).
            tracing::error!(id = wid, "[shared-channel-list], acquire fail; id out of range");
            return None;
        }
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        Some(self.channels.remove(at))
    }

    /// PDB: `InfoGateChannelManager::Acquire` (LobbyDaemon 0x2ed20). Finds a gate by its wid.
    #[must_use]
    pub fn acquire(&self, wid: i16) -> Option<InfoGateChannel> {
        if wid == 0 {
            tracing::error!("[infogate], acquire fail; invalid wid");
            return None;
        }
        if !self.in_range(wid) {
            tracing::error!(id = wid, "[shared-channel-list], acquire fail; id out of range");
            return None;
        }
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        self.channels.get(at).copied()
    }

    /// LIFT: `InfoGateChannel::StartBroadcast` (inline) on the copy in the directory.
    pub fn start_broadcast(&mut self, wid: i16) -> Option<InfoGateChannel> {
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        let channel = self.channels.get_mut(at)?;
        channel.broadcastable = true;
        Some(*channel)
    }

    /// LIFT: finds the gate of a session. PDB: `Session::GetChannel` and `RawChannel::_owner` in
    /// `InfoGateChannelManager::PacketHandler` (0x2f300) and `InfoGateChannelManager::OnClose` (0x2f170).
    #[must_use]
    pub fn by_session(&self, session: SessionId) -> Option<InfoGateChannel> {
        self.channels.iter().find(|c| c.session == session).copied()
    }

    /// LIFT: the peer address of an accepted session of this shard. `None` = not an info gate session.
    #[must_use]
    pub fn peer(&self, session: SessionId) -> Option<SocketAddr> {
        self.peers.iter().find(|(s, _)| *s == session).map(|(_, p)| *p)
    }

    /// PDB: `InfoGateChannelManager::Broadcast` (LobbyDaemon 0x2ef40). Sends one packet to each gate that can
    /// take a broadcast. Returns true.
    ///
    /// LIFT: the frame is encoded one time. The shard that owns a gate session writes into its outbox. Each other
    /// shard posts the frame ([`Msg::GateFrame`]). The C++ test "session connected" is the test of the owner shard
    /// in [`Msg::GateFrame`].
    pub fn broadcast<P: Command + Encode>(&self, cx: &mut Cx<'_, Msg, Job>, packet: &P) -> bool {
        let Ok(frame) = encode_frame(packet) else {
            // LIFT: the C++ takes a composed packet. The caller logs a compose fail.
            return false;
        };
        for channel in self.channels.iter().filter(|c| c.broadcastable) {
            if channel.session.shard() == cx.shard.id {
                if let Err(error) = cx.out.send_frame(channel.session, &frame) {
                    tracing::error!(gate_wid = channel.wid, %error, "[infogate], send fail");
                }
            } else {
                cx.post(
                    Address::SessionOwner(channel.session),
                    Msg::GateFrame {
                        session: channel.session,
                        frame: frame.clone(),
                    },
                );
            }
        }
        true
    }

    /// PDB: `InfoGateChannelManager::BroadcastBoastEventInWorldNotify` (LobbyDaemon 0x2edf0).
    pub fn broadcast_boast_event_in_world_notify(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        world_cluster_id: i16,
        pc_name: WStr<'_>,
        boast_event_data_id: i16,
    ) {
        if world_cluster_id <= 0 || boast_event_data_id <= 0 {
            tracing::error!("[infogate], broadcast boast event in world notify fail; invalid parameter");
            return;
        }
        let packet = LobbyInfoGateBoastEventInWorldNotify {
            world_cluster_id,
            pc_name,
            boast_event_data_id,
        };
        if encode_frame(&packet).is_err() {
            tracing::error!(
                world_cluster_id,
                pc_name = ?pc_name,
                boast_event_data_id,
                "[infogate], broadcast boast event in world notify fail; compose fail"
            );
            return;
        }
        if !self.broadcast(cx, &packet) {
            tracing::error!("[infogate], broadcast boast event in world notify fail; broadcast fail");
        }
    }
}

/// LIFT: no PDB name. The command ids of `LobbyInfoGatePacketLobbySideHandlerList` with a handler.
const HANDLER_CMDS: [u16; 3] = [
    LobbyInfoGateHelloReq::CMD,
    LobbyInfoGateAuthTokenReq::CMD,
    LobbyInfoGateGetWorldInfoListReq::CMD,
];

impl LobbyDaemon {
    /// PDB: `InfoGateChannelManager::OnAccept` (LobbyDaemon 0x2f040).
    pub(crate) fn info_gate_on_accept(&mut self, session: SessionId, peer: SocketAddr) {
        tracing::debug!(
            session_id = session.raw(),
            ip_address = %peer.ip(),
            port = peer.port(),
            "[infogate], session accepted"
        );
        if let Some(mgr) = &mut self.infogatechmgr {
            mgr.peers.push((session, peer));
        }
    }

    /// PDB: `InfoGateChannelManager::OnClose` (LobbyDaemon 0x2f170). Returns false if the session is not an
    /// info gate session.
    pub(crate) fn info_gate_on_close(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId) -> bool {
        let Some(mgr) = &mut self.infogatechmgr else {
            return false;
        };
        let Some(at) = mgr.peers.iter().position(|(s, _)| *s == session) else {
            return false;
        };
        let (_, peer) = mgr.peers.swap_remove(at);
        if let Some(channel) = mgr.by_session(session) {
            tracing::error!(gate_wid = channel.wid, "[infogate], infogate channel closed");
            mgr.remove(channel.wid);
            cx.post(
                Address::AllShards,
                Msg::InfoGateDown {
                    wid: channel.wid,
                    session,
                },
            );
        }
        tracing::error!(
            session_id = session.raw(),
            ip_address = %peer.ip(),
            port = peer.port(),
            "[infogate], session closed"
        );
        true
    }

    /// LIFT: keeps the info gate directories of the shards the same. No PDB name. The rule is the rule of the
    /// lobby gates: the session with the smaller raw id stays.
    pub(crate) fn on_info_gate_up(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        from: Origin,
        channel: InfoGateChannel,
    ) {
        if from == Origin::Shard(self.shard.id) {
            return;
        }
        let Some(mgr) = &mut self.infogatechmgr else {
            return;
        };
        if let Some(mine) = mgr.by_wid(channel.wid) {
            if mine.session == channel.session || mine.session.raw() < channel.session.raw() {
                return;
            }
            mgr.remove(mine.wid);
            if mine.session.shard() == self.shard.id {
                tracing::error!(
                    gate_wid = mine.wid,
                    "[infogate], hello conflict; close the later gate"
                );
                cx.close(mine.session, CloseMode::Graceful);
            }
        }
        mgr.add(channel);
    }

    /// LIFT: the [`Msg::InfoGateDown`] of another shard.
    pub(crate) fn on_info_gate_down(&mut self, wid: i16, session: SessionId) {
        if let Some(mgr) = &mut self.infogatechmgr
            && mgr.by_wid(wid).is_some_and(|c| c.session == session)
        {
            mgr.remove(wid);
        }
    }

    /// PDB: `InfoGateChannelManager::PacketHandler` (LobbyDaemon 0x2f300). A `false` result closes the session.
    ///
    /// LIFT: the C++ test "packet size below 2" is in the framing of the host (`Frame::parse`). The C++ posts the
    /// handler of an auth command as an event and does not read its result. The Rust calls the handler at once.
    pub(crate) fn info_gate_packet_handler(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        if frame.cmd.wrapping_sub(1) > 9 {
            tracing::error!(
                cmd = frame.cmd,
                session_id,
                "[infogate], handle packet failed; invalid packet command"
            );
            return false;
        }
        if !HANDLER_CMDS.contains(&frame.cmd) {
            tracing::error!(
                cmd = frame.cmd,
                session_id,
                "[infogate], handle packet failed; handler not exists"
            );
            return false;
        }
        if frame.cmd == LobbyInfoGateHelloReq::CMD {
            tracing::debug!(cmd = frame.cmd, session_id, "[infogate], handle begin");
            let result = self.handle_lobby_info_gate_hello_req(cx, session, frame);
            tracing::debug!(cmd = frame.cmd, session_id, "[infogate], handle end");
            return result;
        }
        // PARITY: a packet from a gate with no hello gives `false` and no log.
        let Some(channel) = self.infogatechmgr.as_ref().and_then(|m| m.by_session(session)) else {
            return false;
        };
        if frame.cmd == LobbyInfoGateAuthTokenReq::CMD {
            self.handle_lobby_info_gate_auth_token_req_decompose(cx, channel, frame);
        } else {
            self.handle_lobby_info_gate_get_world_info_list_req(cx, channel, frame);
        }
        true
    }

    /// PDB: `HandleLobbyInfoGate_HelloReq` (LobbyDaemon 0x56d40). A `false` result closes the session.
    fn handle_lobby_info_gate_hello_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let session_id = session.raw();
        let peer = self.infogatechmgr.as_ref().and_then(|m| m.peer(session));
        let ip_address = peer.map(|p| p.ip());
        let p = match frame.decode::<LobbyInfoGateHelloReq>() {
            Ok(p) => p,
            Err(error) => {
                tracing::error!(session_id, ?ip_address, %error, "[infogate], handle hello-req fail; decompose fail");
                return false;
            }
        };
        let hello_fail = |cx: &mut Cx<'_, Msg, Job>, reason: LobbyInfoGateFailReason| {
            if let Err(error) = cx.send(session, &LobbyInfoGateHelloFail { reason }) {
                tracing::error!(session_id, %error, "[infogate], send fail");
            }
            false
        };
        if p.packet_version != LOBBYINFOGATE_PACKET_VERSION {
            tracing::error!(
                required_packet_version = LOBBYINFOGATE_PACKET_VERSION,
                session_id,
                gate_wid = p.gate_wid,
                packet_version = p.packet_version,
                ?ip_address,
                internal_port = p.internal_port,
                "[infogate], handle hello-req fail; packet version mismatch"
            );
            return hello_fail(
                cx,
                LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_INVALID_PACKET_VERSION,
            );
        }
        let id = BLDaemonId {
            kind: bl_daemon_kind::INFO_GATE,
            wid: p.gate_wid,
        };
        let Some(info) = self.config.daemon_info_table.find(&id).copied() else {
            tracing::error!(
                session_id,
                gate_wid = p.gate_wid,
                packet_version = p.packet_version,
                ?ip_address,
                internal_port = p.internal_port,
                "[infogate], handle hello fail; unknown info-gate"
            );
            return hello_fail(
                cx,
                LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_NO_SUCH_INFO_GATE,
            );
        };
        if peer.as_ref().and_then(peer_ipv4) != Some(info.internal_ipv4) {
            // PARITY: the C++ text says "[lobby-gate]".
            tracing::error!(
                expect = %std::net::Ipv4Addr::from(info.internal_ipv4.to_le_bytes()),
                session_id,
                gate_wid = p.gate_wid,
                packet_version = p.packet_version,
                ?ip_address,
                internal_port = p.internal_port,
                "[lobby-gate], handle hello fail; ip address mismatch"
            );
            return hello_fail(
                cx,
                LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_IP_ADDRESS_MISMATCH,
            );
        }
        let mut fp = FragmentPacket::new(LobbyInfoGateHelloOk::CMD);
        fp.allocate();
        if !self
            .game_world_registry
            .fetch_world_info_list_for_info_gate(&mut fp)
        {
            tracing::error!(
                session_id,
                gate_wid = p.gate_wid,
                "[infogate], handle hello fail; fetch world-info-list fail"
            );
            return hello_fail(cx, LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR);
        }
        // PDB: `SharedChannel::Accept` fails on id 0.
        if p.gate_wid == 0 {
            tracing::error!("== CRASH == [shared-channel], accept fail; invalid parameter");
            tracing::error!(
                session_id,
                gate_wid = p.gate_wid,
                "[infogate], handle hello fail; accept session fail"
            );
            return hello_fail(cx, LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR);
        }
        let channel = InfoGateChannel {
            session,
            wid: p.gate_wid,
            broadcastable: false,
        };
        let Some(mgr) = &mut self.infogatechmgr else {
            return false;
        };
        if mgr.add(channel) {
            if let Err(error) = fp.send(cx.out, session) {
                tracing::error!(session_id, %error, "[infogate], send fail");
            }
            if let Some(channel) = mgr.start_broadcast(p.gate_wid) {
                cx.post(Address::AllShards, Msg::InfoGateUp { channel });
            }
            tracing::info!(
                session_id,
                gate_wid = p.gate_wid,
                packet_version = p.packet_version,
                ?ip_address,
                internal_port = p.internal_port,
                "[infogate], handle hello ok"
            );
            return true;
        }
        tracing::error!(
            session_id,
            gate_wid = p.gate_wid,
            packet_version = p.packet_version,
            ?ip_address,
            internal_port = p.internal_port,
            "[infogate], handle hello fail; already exists; close both channel"
        );
        if let Some(existing) = mgr.acquire(p.gate_wid) {
            // PDB: `SharedChannel::Close`. LIFT: the shard that owns the session closes it.
            if existing.session.shard() == self.shard.id {
                cx.close(existing.session, CloseMode::Abort);
            } else {
                cx.post(
                    Address::SessionOwner(existing.session),
                    Msg::CloseSession {
                        session: existing.session,
                    },
                );
            }
        }
        hello_fail(
            cx,
            LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_ALREADY_EXISTS,
        )
    }

    /// PDB: the decompose step of `HandleLobbyInfoGate_AuthTokenReq` (LobbyDaemon 0x57350).
    ///
    /// LIFT: the cli-key holds the owner shard. The shard that owns the cli-session runs the rest
    /// ([`Self::handle_lobby_info_gate_auth_token_req`]).
    fn handle_lobby_info_gate_auth_token_req_decompose(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        channel: InfoGateChannel,
        frame: Frame<'_>,
    ) {
        let req = match frame.decode::<LobbyInfoGateAuthTokenReq>() {
            Ok(req) => req,
            Err(error) => {
                // PARITY: the C++ logs and sends the fields that it decoded before the fail. The Rust has 0.
                tracing::error!(gate_wid = channel.wid, %error, "[infogate], handle auth-token-req fail; decompose fail");
                channel.send_auth_token_fail(cx, 0, 0, LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR);
                return;
            }
        };
        let owner = shard_of_key(req.clikey);
        if owner != self.shard.id && owner.0 < self.shard.count {
            cx.post(Address::Shard(owner), Msg::InfoGateAuthToken { channel, req });
        } else {
            self.handle_lobby_info_gate_auth_token_req(cx, channel, req);
        }
    }

    /// PDB: `HandleLobbyInfoGate_AuthTokenReq` (LobbyDaemon 0x57350). Runs on the shard that owns the cli-session.
    pub(crate) fn handle_lobby_info_gate_auth_token_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        channel: InfoGateChannel,
        req: LobbyInfoGateAuthTokenReq,
    ) {
        let token = Id128(req.info_gate_token);
        let Some(cs) = self.clisessions.select(req.clikey) else {
            tracing::error!(
                gate_wid = channel.wid,
                tid = req.tid,
                cli_key = req.clikey,
                infogate_token = %token,
                "[infogate], handle auth-token-req fail; no such cli-session"
            );
            channel.send_auth_token_fail(
                cx,
                req.tid,
                req.clikey,
                LobbyInfoGateFailReason::LOBBYINFOGATE_NO_SUCH_SESSION,
            );
            return;
        };
        if token != cs.info_gate_token {
            // LIFT: the C++ logs the required token of the cli-session (a secret). The lift writes zero.
            tracing::error!(
                required_infogate_token = %Id128::ZERO,
                gate_wid = channel.wid,
                tid = req.tid,
                cli_key = req.clikey,
                infogate_token = %token,
                "[infogate], handle auth-token-req fail; token mismatch"
            );
            channel.send_auth_token_fail(
                cx,
                req.tid,
                req.clikey,
                LobbyInfoGateFailReason::LOBBYINFOGATE_AUTHTOKENFAILREASON_TOKEN_MISMATCH,
            );
            return;
        }
        let userid = cs.acb.userid;
        channel.send_auth_token_ok(cx, req.tid, req.clikey, &userid);
        // LIFT: the C++ logs the valid token (a secret). The lift writes zero.
        tracing::debug!(
            gate_wid = channel.wid,
            tid = req.tid,
            cli_key = req.clikey,
            infogate_token = %Id128::ZERO,
            "[infogate], handle auth-token-req ok"
        );
    }

    /// PDB: `HandleLobbyInfoGate_GetWorldInfoListReq` (LobbyDaemon 0x57880).
    fn handle_lobby_info_gate_get_world_info_list_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        channel: InfoGateChannel,
        frame: Frame<'_>,
    ) {
        if frame.decode::<LobbyInfoGateGetWorldInfoListReq>().is_err() {
            tracing::error!(
                gate_wid = channel.wid,
                "[infogate], handle get-world-info-list-req fail; decompose fail"
            );
            channel.send_get_world_info_list_fail(cx, LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR);
            return;
        }
        let mut fp = FragmentPacket::new(LobbyInfoGateGetWorldInfoListOk::CMD);
        fp.allocate();
        if self
            .game_world_registry
            .fetch_world_info_list_for_info_gate(&mut fp)
        {
            if let Err(error) = fp.send(cx.out, channel.session) {
                tracing::error!(gate_wid = channel.wid, %error, "[infogate], send fail");
            }
            tracing::debug!(
                gate_wid = channel.wid,
                "[infogate], handle get-world-info-list-req ok"
            );
        } else {
            tracing::error!(
                gate_wid = channel.wid,
                "[infogate], handle get-world-info-list-req fail; fetch world-info-list fail"
            );
            channel.send_get_world_info_list_fail(cx, LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR);
        }
    }
}

impl InfoGateChannelManager {
    /// LIFT: [`Self::acquire`] with no log. The directory sync uses it.
    fn by_wid(&self, wid: i16) -> Option<InfoGateChannel> {
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        self.channels.get(at).copied()
    }
}

impl LobbyDaemon {
    /// LIFT: the info gate part of `LobbyDaemon::initNetwork` (LobbyDaemon 0x9d520). Returns false on a fail;
    /// then the daemon stops at the start.
    pub(crate) fn setup_info_gate(&mut self) -> bool {
        if !self.config.use_info_gate {
            return true;
        }
        let mut mgr = InfoGateChannelManager::new();
        if !mgr.initialize(
            self.config.reserved_min_info_gate_wid_range,
            self.config.reserved_max_info_gate_wid_range,
        ) {
            tracing::error!("[lobby], setup info-gate port fail; init info-gate channel manager fail");
            return false;
        }
        self.infogatechmgr = Some(mgr);
        true
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::{Recorded, session};
    use contract::{Event, ListenerId, ShardId};

    use super::*;
    use crate::Config;
    use crate::bl_daemon_info::{BLDaemonInfo, BLDaemonInfoTable};
    use crate::cli_session::CliSession;
    use crate::tests::{H, Rec, config, feed_packet, fragment, send};

    const WID: i16 = 31;

    fn igate() -> SessionId {
        session(5)
    }

    fn peer() -> SocketAddr {
        "10.0.0.7:4100".parse().unwrap_or_else(|_| unreachable!())
    }

    fn channel() -> InfoGateChannel {
        InfoGateChannel {
            session: igate(),
            wid: WID,
            broadcastable: true,
        }
    }

    fn igconfig() -> Config {
        let mut c = config();
        let mut table = BLDaemonInfoTable::default();
        assert!(table.add(BLDaemonInfo {
            id: BLDaemonId {
                kind: bl_daemon_kind::INFO_GATE,
                wid: WID,
            },
            internal_ipv4: u32::from_le_bytes([10, 0, 0, 7]),
            internal_port: 4100,
        }));
        c.daemon_info_table = table;
        c
    }

    fn accept(h: &mut H, s: SessionId) -> Vec<Rec> {
        h.feed(Event::Accepted {
            session: s,
            listener: ListenerId(3),
            peer: peer(),
        })
    }

    fn hello_req(wid: i16, version: i16) -> LobbyInfoGateHelloReq {
        LobbyInfoGateHelloReq {
            gate_wid: wid,
            packet_version: version,
            internal_port: 4100,
        }
    }

    fn hello_fail(s: SessionId, reason: LobbyInfoGateFailReason) -> Rec {
        send(s, &LobbyInfoGateHelloFail { reason })
    }

    fn abort(s: SessionId) -> Rec {
        Recorded::Close {
            session: s,
            mode: CloseMode::Abort,
        }
    }

    fn empty_list(cmd: u16) -> Rec {
        let mut fp = FragmentPacket::new(cmd);
        fp.allocate();
        let _ = fp.start_repeat();
        let _ = fp.pop_repeat_count();
        fragment(igate(), &mut fp).remove(0)
    }

    /// A daemon with one info gate that did its hello.
    fn daemon() -> H {
        let mut h = H::new(&igconfig());
        assert_eq!(accept(&mut h, igate()), vec![]);
        assert_eq!(
            feed_packet(&mut h, igate(), &hello_req(WID, LOBBYINFOGATE_PACKET_VERSION)),
            vec![
                empty_list(LobbyInfoGateHelloOk::CMD),
                Recorded::Post {
                    to: Address::AllShards,
                    msg: Msg::InfoGateUp { channel: channel() },
                },
            ]
        );
        h
    }

    fn mgr(h: &H) -> &InfoGateChannelManager {
        h.service.infogatechmgr.as_ref().unwrap_or_else(|| unreachable!())
    }

    #[test]
    fn manager_add_remove_acquire() {
        let ch = |n, wid| InfoGateChannel {
            session: session(n),
            wid,
            broadcastable: false,
        };
        let mut m = InfoGateChannelManager::new();
        assert!(!m.add(ch(1, 31)));
        assert!(m.initialize(30, 39));
        assert!(!m.initialize(30, 39));
        assert!(!m.add(ch(1, 0)));
        assert!(!m.add(ch(1, 29)));
        assert!(!m.add(ch(1, 40)));
        assert!(m.add(ch(1, 32)));
        assert!(!m.add(ch(2, 32)));
        assert_eq!(m.acquire(32), Some(ch(1, 32)));
        assert_eq!(m.acquire(0), None);
        assert_eq!(m.acquire(40), None);
        assert_eq!(m.start_broadcast(32).map(|c| c.broadcastable), Some(true));
        assert_eq!(m.by_session(session(1)).map(|c| c.get_wid()), Some(32));
        assert_eq!(m.remove(0), None);
        assert_eq!(m.remove(40), None);
        assert_eq!(m.remove(32).map(|c| c.session), Some(session(1)));
        assert_eq!(m.remove(32), None);
    }

    #[test]
    fn setup_fails_on_bad_range() {
        let mut c = config();
        c.reserved_max_info_gate_wid_range = 0;
        assert!(!H::new(&c).service.init_ok);
        c.use_info_gate = false;
        let h = H::new(&c);
        assert!(h.service.init_ok);
        assert!(h.service.infogatechmgr.is_none());
    }

    #[test]
    fn listener_closes_when_info_gate_is_off() {
        let mut c = igconfig();
        c.use_info_gate = false;
        let mut h = H::new(&c);
        assert_eq!(
            accept(&mut h, igate()),
            vec![Recorded::Close {
                session: igate(),
                mode: CloseMode::Graceful
            }]
        );
    }

    #[test]
    fn hello_ok_adds_broadcastable_gate_with_worlds() {
        let mut c = igconfig();
        c.game_worlds = Some(crate::game_world::tests::rows());
        let mut h = H::new(&c);
        assert_eq!(accept(&mut h, igate()), vec![]);
        let rec = feed_packet(&mut h, igate(), &hello_req(WID, 3));
        assert_eq!(rec.len(), 2, "{rec:?}");
        let Some(Recorded::Send { cmd, body, .. }) = rec.first() else {
            unreachable!("{rec:?}")
        };
        assert_eq!(*cmd, LobbyInfoGateHelloOk::CMD);
        // `LobbyInfoGateWorldInfo` of world 1101: wid, cluster 1, use 1.
        let world = [0x4D, 0x04, 0x01, 0x00, 0x01];
        assert!(body.windows(world.len()).any(|w| w == &world[..]), "{body:?}");
        assert_eq!(mgr(&h).acquire(WID), Some(channel()));
    }

    #[test]
    fn hello_fails() {
        let mut h = H::new(&igconfig());
        assert_eq!(accept(&mut h, igate()), vec![]);
        let fails = [
            (
                2,
                WID,
                LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_INVALID_PACKET_VERSION,
            ),
            (
                3,
                WID + 1,
                LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_NO_SUCH_INFO_GATE,
            ),
        ];
        for (version, wid, reason) in fails {
            assert_eq!(
                feed_packet(&mut h, igate(), &hello_req(wid, version)),
                vec![hello_fail(igate(), reason), abort(igate())]
            );
        }
        // A bad hello gives `false`; the core closes the session.
        assert_eq!(
            h.packet(igate(), LobbyInfoGateHelloReq::CMD, &[1]),
            vec![abort(igate())]
        );
        assert_eq!(mgr(&h).acquire(WID), None);
    }

    #[test]
    fn hello_fails_on_ip_mismatch() {
        let mut h = H::new(&igconfig());
        let other = "10.0.0.8:4100".parse().unwrap_or_else(|_| unreachable!());
        h.feed(Event::Accepted {
            session: igate(),
            listener: ListenerId(3),
            peer: other,
        });
        assert_eq!(
            feed_packet(&mut h, igate(), &hello_req(WID, 3)),
            vec![
                hello_fail(
                    igate(),
                    LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_IP_ADDRESS_MISMATCH
                ),
                abort(igate())
            ]
        );
    }

    #[test]
    fn hello_twice_closes_both() {
        let mut h = daemon();
        let second = session(6);
        assert_eq!(accept(&mut h, second), vec![]);
        assert_eq!(
            feed_packet(&mut h, second, &hello_req(WID, 3)),
            vec![
                abort(igate()),
                hello_fail(
                    second,
                    LobbyInfoGateFailReason::LOBBYINFOGATE_HELLOFAIL_ALREADY_EXISTS
                ),
                abort(second),
            ]
        );
    }

    #[test]
    fn packet_handler_rejects_bad_commands() {
        let mut h = daemon();
        for cmd in [0, 2, 11, 0xFFFF] {
            assert_eq!(h.packet(igate(), cmd, &[]), vec![abort(igate())], "cmd {cmd}");
        }
        // A gate with no hello: no channel.
        let mut h = H::new(&igconfig());
        assert_eq!(accept(&mut h, igate()), vec![]);
        assert_eq!(
            feed_packet(&mut h, igate(), &LobbyInfoGateGetWorldInfoListReq {}),
            vec![abort(igate())]
        );
    }

    #[test]
    fn get_world_info_list_sends_list() {
        let mut h = daemon();
        assert_eq!(
            feed_packet(&mut h, igate(), &LobbyInfoGateGetWorldInfoListReq {}),
            vec![empty_list(LobbyInfoGateGetWorldInfoListOk::CMD)]
        );
    }

    #[test]
    fn auth_token_checks_session_and_token() {
        let mut h = daemon();
        let clikey = h.service.generate_clikey();
        let mut s = CliSession::new(clikey);
        s.acb.id = Id128::from_halves(1, 2);
        s.acb.userid = Id128::from_halves(7, 8);
        s.info_gate_token = Id128::from_halves(3, 4);
        h.service.clisessions.insert(s);
        let req = |clikey, token: Id128| LobbyInfoGateAuthTokenReq {
            tid: 9,
            clikey,
            info_gate_token: token.0,
        };
        let fail = |clikey, reason| {
            send(
                igate(),
                &LobbyInfoGateAuthTokenFail {
                    tid: 9,
                    clikey,
                    reason,
                },
            )
        };
        assert_eq!(
            feed_packet(&mut h, igate(), &req(clikey + 1, Id128::from_halves(3, 4))),
            vec![fail(
                clikey + 1,
                LobbyInfoGateFailReason::LOBBYINFOGATE_NO_SUCH_SESSION
            )]
        );
        assert_eq!(
            feed_packet(&mut h, igate(), &req(clikey, Id128::from_halves(3, 5))),
            vec![fail(
                clikey,
                LobbyInfoGateFailReason::LOBBYINFOGATE_AUTHTOKENFAILREASON_TOKEN_MISMATCH
            )]
        );
        assert_eq!(
            feed_packet(&mut h, igate(), &req(clikey, Id128::from_halves(3, 4))),
            vec![send(
                igate(),
                &LobbyInfoGateAuthTokenOk {
                    tid: 9,
                    clikey,
                    info_gate_token: Id128::from_halves(7, 8).0,
                }
            )]
        );
        // A decompose fail sends a fail with zero ids and keeps the session.
        assert_eq!(
            h.packet(igate(), LobbyInfoGateAuthTokenReq::CMD, &[1]),
            vec![send(
                igate(),
                &LobbyInfoGateAuthTokenFail {
                    tid: 0,
                    clikey: 0,
                    reason: LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR,
                }
            )]
        );
    }

    #[test]
    fn close_removes_gate_and_posts_down() {
        let mut h = daemon();
        assert_eq!(
            h.feed(Event::Closed {
                session: igate(),
                reason: contract::service::CloseReason::Remote,
            }),
            vec![Recorded::Post {
                to: Address::AllShards,
                msg: Msg::InfoGateDown {
                    wid: WID,
                    session: igate()
                },
            }]
        );
        assert_eq!(mgr(&h).acquire(WID), None);
        assert_eq!(mgr(&h).peer(igate()), None);
    }

    #[test]
    fn up_and_down_from_another_shard() {
        let mut h = H::new(&igconfig());
        let from = Origin::Shard(ShardId(1));
        h.feed(Event::Message {
            from,
            msg: Msg::InfoGateUp { channel: channel() },
        });
        assert_eq!(mgr(&h).acquire(WID), Some(channel()));
        // A later session with the same wid does not replace the gate.
        let later = InfoGateChannel {
            session: session(9),
            ..channel()
        };
        h.feed(Event::Message {
            from,
            msg: Msg::InfoGateUp { channel: later },
        });
        assert_eq!(mgr(&h).acquire(WID), Some(channel()));
        h.feed(Event::Message {
            from,
            msg: Msg::InfoGateDown {
                wid: WID,
                session: session(9),
            },
        });
        assert_eq!(mgr(&h).acquire(WID), Some(channel()));
        h.feed(Event::Message {
            from,
            msg: Msg::InfoGateDown {
                wid: WID,
                session: igate(),
            },
        });
        assert_eq!(mgr(&h).acquire(WID), None);
    }

    #[test]
    fn broadcast_boast_event_goes_to_broadcastable_gates() {
        let mut h = daemon();
        let name = WStr::from_bytes(b"N\0a\0").unwrap_or_else(|| unreachable!());
        let packet = LobbyInfoGateBoastEventInWorldNotify {
            world_cluster_id: 1,
            pc_name: name,
            boast_event_data_id: 5,
        };
        let ((), rec) = h.with_cx(|d, cx| {
            let m = d.infogatechmgr.as_ref().unwrap_or_else(|| unreachable!());
            m.broadcast_boast_event_in_world_notify(cx, 1, name, 5);
            m.broadcast_boast_event_in_world_notify(cx, 0, name, 5);
            m.broadcast_boast_event_in_world_notify(cx, 1, name, 0);
        });
        assert_eq!(rec, vec![send(igate(), &packet)]);
    }

    #[test]
    fn sends_auth_and_list_fail() {
        let mut h = daemon();
        let ((), rec) = h.with_cx(|_, cx| {
            channel().send_get_world_info_list_fail(cx, LobbyInfoGateFailReason::LOBBYINFOGATE_DB_ERROR);
        });
        assert_eq!(
            rec,
            vec![send(
                igate(),
                &LobbyInfoGateGetWorldInfoListFail {
                    reason: LobbyInfoGateFailReason::LOBBYINFOGATE_SYSTEM_ERROR
                }
            )]
        );
    }
}
