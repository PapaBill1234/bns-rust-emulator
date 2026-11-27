//! `CacheDChannel.cpp`: the session handler of the CacheD links (port 2).

use crate::cache_d::{CACHED_STATUS_CLOSED, CACHED_STATUS_HELLO_OK};
use crate::cache_gate::{
    CACHE_ECONOMY_PACKET_VERSION, CACHEGATE_PACKET_VERSION, CacheGate, CgCx, Msg, SessionState,
};
use contract::{CloseMode, LinkId, SessionId};
use proto::cache_gate::CacheGateHello;

impl CacheGate {
    /// PDB: `DaemonChannel::OnConnect` (CacheGate 0x108e0) and
    /// `CacheDChannel::onConnect` (CacheGate 0x3c80). `first` is the C++
    /// `firstConnected`.
    ///
    /// `LinkId(wid)` is the bind of the session to its `CacheD`
    /// (`Session::_channel`).
    pub(crate) fn on_connect(&mut self, cx: &mut CgCx<'_>, session: SessionId, link: LinkId, first: bool) {
        if first {
            tracing::debug!(%session, "Cached channel connected");
        } else {
            tracing::debug!(%session, "Cached channel reconnected");
        }
        let wid = link.0;
        let Some(cached) = self.cached_list.find_mut(wid) else {
            tracing::debug!("[cg], cached channel bind fail");
            cx.close(session, CloseMode::Abort);
            return;
        };
        // A reconnect gives a new session id. The close of the old session
        // cleared the field, so `verify` binds the new one.
        let ret = cached.verify(session);
        debug_assert_eq!(ret, 0);
        cached.session = Some(session);
        cached.invalid = false;
        let (status, hello) = (
            cached.status,
            CacheGateHello {
                packet_version: CACHEGATE_PACKET_VERSION,
                economy_packet_version: CACHE_ECONOMY_PACKET_VERSION,
                wid: wid.cast_signed(),
            },
        );
        self.sessions.insert(
            session,
            SessionState {
                channel: Some(wid),
                ..SessionState::default()
            },
        );
        match cx.send(session, &hello) {
            Ok(()) => tracing::debug!(wid, "[cg], cached connect, hello send"),
            Err(error) => tracing::error!(wid, %error, "[cg], cached connect, hello send fail"),
        }
        Self::broadcast(
            cx,
            Msg::CacheDStatus {
                wid,
                status,
                session: Some(session),
            },
        );
    }

    /// PDB: `CacheDChannel::onClose` (CacheGate 0x3e40).
    ///
    /// The host reconnects a link by its config; the core gets a new
    /// `Event::Connected` then. Thus `tryReconnect` is true here. The
    /// `tryReconnect` false path (`closed`, `closed(All)`) is in
    /// `CacheGate::remove_session_all`.
    pub(crate) fn cache_d_channel_on_close(&mut self, cx: &mut CgCx<'_>, session: SessionId, wid: u16) {
        let Some(cached) = self.cached_list.find_mut(wid) else {
            tracing::debug!(%session, "Cached channel closed, GetChannel fail");
            return;
        };
        if cached.session != Some(session) {
            return;
        }
        cached.invalid = true;
        if cached.status == CACHED_STATUS_HELLO_OK {
            cached.status = CACHED_STATUS_CLOSED;
        }
        cached.session = None;
        tracing::debug!(%session, channel = cached.get_id(), "Cached channel trying to reconnect");
        Self::broadcast(
            cx,
            Msg::CacheDStatus {
                wid,
                status: CACHED_STATUS_CLOSED,
                session: None,
            },
        );
    }
}
