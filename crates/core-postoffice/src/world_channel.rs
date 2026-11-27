//! The world channel table and the relay response. C++ source: `WorldChannel.cpp`.

use contract::wire::MAX_BODY;
use contract::{Command, Encode, SessionId, Writer};
use tracing::error;

use crate::post_office_daemon::{Msg, PoCx, PostOfficeDaemon, log_send};

impl PostOfficeDaemon {
    /// The session of the world `wid`. Call it on `owner_of(wid)`.
    ///
    /// PDB: `WorldChannelManager::GetWorldChannel` (PostOfficeDaemon 0x1e8b0). The reference count
    /// and the bucket locks have no Rust equivalent.
    pub(crate) fn get_world_channel(&self, wid: u16) -> Option<SessionId> {
        if wid == 0 {
            error!("== CRASH == [world-channel], invalid parameter, wid:{wid}");
            return None;
        }
        self.world_channels.get(&wid).copied()
    }

    /// Sends the response packet of a relay to the world that asked. The packet goes to the
    /// current session of the world, not to the session of the request.
    ///
    /// PDB: `WorldChannel::SendRelayResponse` (PostOfficeDaemon 0x1e570). The C++ caller first
    /// gets the channel with `GetWorldChannel(GetRequestWid())`: see [`Self::relay_response`].
    pub(crate) fn send_relay_response<P: Command + Encode>(
        &mut self,
        cx: &mut PoCx<'_>,
        request_wid: u16,
        relay_tid: u64,
        packet: &P,
    ) {
        let mut body = Vec::new();
        if !log_send(packet.encode(&mut Writer::new(&mut body, MAX_BODY))) {
            return;
        }
        let owner = Self::owner_of(cx, request_wid);
        let msg = Msg::RelayResponse {
            request_wid,
            relay_tid,
            cmd: P::CMD,
            body,
        };
        self.route(cx, owner, msg);
    }

    /// The tail of [`Self::send_relay_response`], on `owner_of(request_wid)`.
    ///
    /// PDB: the head of `RetrieveCharacterInfoRelayContext::processRelayResponse` (PostOfficeDaemon
    /// 0x1df30) and `CheckPostCapacityRelayContext::processRelayResponse` (0x9280).
    pub(crate) fn relay_response(
        &mut self,
        cx: &mut PoCx<'_>,
        request_wid: u16,
        relay_tid: u64,
        cmd: u16,
        body: Vec<u8>,
    ) {
        let Some(session) = self.get_world_channel(request_wid) else {
            error!("[relay-context], world is not connecting; cannot send packet, relayTid:0x{relay_tid:X}");
            return;
        };
        self.route(cx, session.shard(), Msg::Forward { session, cmd, body });
    }
}
