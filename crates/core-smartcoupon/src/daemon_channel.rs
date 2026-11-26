//! The channels to the game daemons. C++ files: `DaemonChannel.h`, `DaemonChannel.cpp`.

use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use bloodlib::xml_reader::XmlDoc;
use contract::{CloseMode, Command, Frame, SessionId};
use shared::ConfigError;
use shared::coupon_game_event_config::SmartCouponDaemonType;
use shared::string_util::{wcsieq, wtoi};

use crate::Cx;
use crate::smart_coupon_daemon::SmartCouponDaemon;
use proto::smart_coupon::{
    SmartCouponGameEventByAccountReq, SmartCouponGameEventByCharacterReq, SmartCouponHelloReq,
};

/// The name of the game daemon list file.
/// PDB: the string in `SmartCouponDaemon::initNetwork` (SmartCouponDaemon 0x155F0).
pub const GAMED_LIST_CONFIG_FILE: &str = "gamed-list.config.xml";

/// The text of a new, empty game daemon list file.
///
/// PDB: `DChannelMgr::CreateDaemonListXml` (SmartCouponDaemon 0xD5C0). The
/// file write is host work and is not here.
pub const DAEMON_LIST_XML_TEMPLATE: &str = "<?xml version='1.0' encoding='UTF-8'?>\r\n<gamed-list>\r\n    <!-- <gamed wid='[world-id]' ip-address='[internal-IP]' internal-port='[internal-port]'/> -->\r\n</gamed-list>\r\n";

/// PDB: `GameEventDaemonId`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameEventDaemonId {
    /// PDB: `_type`. A `SmartCouponDaemonType` value from the peer.
    pub daemon_type: u8,
    /// PDB: `_wid`.
    pub wid: u16,
    /// PDB: `_reserved`.
    pub reserved: u8,
}

impl GameEventDaemonId {
    /// The id as one number: type in bits 31..24, wid in bits 23..8, reserved in bits 7..0.
    ///
    /// PDB: `DChannel::GetId` (SmartCouponDaemon 0x7D30), `GameEventDaemonId::operator<`.
    #[must_use]
    pub const fn key(self) -> u32 {
        ((self.daemon_type as u32) << 24) | ((self.wid as u32) << 8) | self.reserved as u32
    }
}

/// One game daemon that can connect. PDB: `DChannel` (base `Channel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DChannel {
    /// PDB: `_daemonId`.
    pub daemon_id: GameEventDaemonId,
    /// PDB: `_addr`. The peer address that the hello must come from.
    pub addr: Ipv4Addr,
    /// PDB: `_port`.
    pub port: u16,
    /// PDB: `Channel::_session`.
    pub session: Option<SessionId>,
}

/// One row of the game daemon list. PDB: `DaemonInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaemonInfo {
    /// PDB: `daemonId`.
    pub daemon_id: GameEventDaemonId,
    /// PDB: `ipaddr`.
    pub ipaddr: Ipv4Addr,
    /// PDB: `port`.
    pub port: u16,
}

/// PDB: `DChannelMgr::ErrCode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrCode {
    /// PDB: `ERR_SUCCESS`.
    Success = 0,
    /// PDB: `ERR_INVALID_PARAM`.
    InvalidParam = 1,
    /// PDB: `ERR_ADDWORLD_NOT_CAPABLE`.
    AddWorldNotCapable = 2,
    /// PDB: `ERR_ADDWORLD_ALREADY_REGISTERED`.
    AddWorldAlreadyRegistered = 3,
}

/// The state of one session of the daemon listener.
// LIFT: the C++ keeps the channel pointer and the peer address in the `Session` object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DaemonSession {
    /// The peer address. PDB: `Session::_ip`.
    pub(crate) peer: IpAddr,
    /// The key of the channel. PDB: `Session::GetChannel`.
    pub(crate) channel: Option<u32>,
}

/// PDB: `DChannelMgr`.
// LIFT: the C++ member `_lock` is not here. One shard owns the manager.
#[derive(Debug, Default)]
pub struct DChannelMgr {
    /// PDB: `_list`. The key is [`GameEventDaemonId::key`].
    list: BTreeMap<u32, DChannel>,
    /// The sessions of the daemon listener.
    pub(crate) sessions: HashMap<SessionId, DaemonSession>,
}

/// Reads an address as `inet_addr` does for dotted text.
// PARITY: `inet_addr` accepts short forms ("1.2", hex parts). This reader accepts only
// four decimal parts. Other text gives 255.255.255.255 (`INADDR_NONE`), as a failed `inet_addr`.
fn inet_addr(text: &str) -> Ipv4Addr {
    text.trim().parse().unwrap_or(Ipv4Addr::BROADCAST)
}

/// Reads the game daemon list.
///
/// PDB: `DChannelMgr::SetupDaemonListFromXml` (SmartCouponDaemon 0xCAC0), the read part.
///
/// | Input | Result |
/// | --- | --- |
/// | empty text | `Err(Empty)` |
/// | XML error | `Err` |
/// | `gamed` with an empty or missing attribute | log, skip |
/// | other element | log, skip |
pub fn parse_daemon_list_xml(text: &str) -> Result<Vec<DaemonInfo>, ConfigError> {
    if text.is_empty() {
        tracing::error!("[ch-mgr], setup daemon list fail, invalid xmlfile");
        return Err(ConfigError::Empty);
    }
    let doc = XmlDoc::read(text)
        .inspect_err(|_| {
            tracing::error!("[daemon-mgr], setup daemon list fail, read xml file fail");
        })
        .map_err(ConfigError::BloodLib)?;
    let mut list = Vec::new();
    for node in doc.root().into_iter().flat_map(|root| root.child_elements()) {
        if !wcsieq(node.name(), SmartCouponDaemonType::Game.desc()) {
            tracing::error!(
                element = node.name(),
                line = node.line_number(),
                "[daemon-mgr], setup daemon list exception, unknown element"
            );
            continue;
        }
        let (Some(wid), Some(ip), Some(port)) = (
            node.attribute_non_empty("wid"),
            node.attribute_non_empty("ip-address"),
            node.attribute_non_empty("internal-port"),
        ) else {
            tracing::error!(
                line = node.line_number(),
                "[daemon-mgr], setup daemon list exception, invalid attribute value"
            );
            continue;
        };
        // The C++ casts the `_wtoi` result to 16 bits.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "C++ cast")]
        list.push(DaemonInfo {
            daemon_id: GameEventDaemonId {
                daemon_type: SmartCouponDaemonType::Game as u8,
                wid: wtoi(wid) as u16,
                reserved: 0,
            },
            ipaddr: inet_addr(ip),
            port: wtoi(port) as u16,
        });
    }
    Ok(list)
}

impl DChannelMgr {
    /// PDB: `DChannelMgr::Finalize` (SmartCouponDaemon 0xCA00).
    // BUG(fixed): 0xCA00: the C++ does not clear `_list`, so the channels leak at
    // shutdown. Fix: clear the list. Client sees: same.
    pub fn finalize(&mut self) {
        self.list.clear();
        tracing::debug!("[ch-mgr], daemon session manager finalized");
    }

    /// PDB: `DChannelMgr::SetupDaemonListFromXml` (SmartCouponDaemon 0xCAC0).
    pub fn setup_daemon_list_from_xml(&mut self, text: &str) -> bool {
        let Ok(list) = parse_daemon_list_xml(text) else {
            return false;
        };
        if list.is_empty() || self.setup_daemon_list(&list) {
            tracing::info!("[daemon-mgr], setup daemon list with xml complete");
            return true;
        }
        false
    }

    /// Adds new daemons and changes the address of daemons with no session.
    ///
    /// PDB: `DChannelMgr::SetupDaemonList` (SmartCouponDaemon 0xD270).
    pub fn setup_daemon_list(&mut self, list: &[DaemonInfo]) -> bool {
        for info in list {
            let wid = info.daemon_id.wid;
            match self.list.get_mut(&info.daemon_id.key()) {
                Some(DChannel {
                    session: Some(session),
                    ..
                }) => tracing::error!(
                    daemon = wid,
                    session = session.raw(),
                    "[daemon-mgr], setup daemon list exception, change daemon's ip/port fail, already bound with session"
                ),
                Some(channel) => {
                    channel.addr = info.ipaddr;
                    channel.port = info.port;
                    tracing::info!(daemon = wid, ip = %info.ipaddr, port = info.port, "[daemon-mgr], daemon's ip/port changed");
                }
                None => {
                    let _ = self.add_daemon(info.daemon_id, info.ipaddr, info.port);
                    tracing::info!(daemon = wid, ip = %info.ipaddr, port = info.port, "[daemon-mgr], daemon added");
                }
            }
        }
        tracing::info!(
            daemon_count = list.len(),
            "[daemon-mgr], setup daemon list complete"
        );
        true
    }

    /// PDB: `DChannelMgr::AddDaemon` (SmartCouponDaemon 0xDAB0).
    pub fn add_daemon(&mut self, daemon_id: GameEventDaemonId, addr: Ipv4Addr, port: u16) -> ErrCode {
        let key = daemon_id.key();
        if self.list.contains_key(&key) {
            tracing::error!(
                req_id = key,
                req_wid = daemon_id.wid,
                req_type = daemon_id.daemon_type,
                req_ip = %addr,
                req_port = port,
                "[daemon-mgr], register daemon fail; already exists"
            );
            return ErrCode::AddWorldAlreadyRegistered;
        }
        self.list.insert(
            key,
            DChannel {
                daemon_id,
                addr,
                port,
                session: None,
            },
        );
        tracing::debug!(
            id = key,
            wid = daemon_id.wid,
            r#type = daemon_id.daemon_type,
            ip = %addr,
            port,
            "[daemon-mgr], daemon registered"
        );
        ErrCode::Success
    }

    /// PDB: `DChannelMgr::FindDaemon` (SmartCouponDaemon 0xDC50).
    #[must_use]
    pub fn find_daemon(&self, daemon_id: GameEventDaemonId) -> Option<&DChannel> {
        self.list.get(&daemon_id.key())
    }

    /// PDB: `DChannelMgr::FindDaemon` (SmartCouponDaemon 0xDC50), for a change.
    pub(crate) fn find_daemon_mut(&mut self, daemon_id: GameEventDaemonId) -> Option<&mut DChannel> {
        self.list.get_mut(&daemon_id.key())
    }

    /// Puts a new channel with no session in the place of the old one.
    /// Returns the session of the old channel.
    ///
    /// PDB: `DChannelMgr::ReplaceDaemon` (SmartCouponDaemon 0xDCD0).
    pub fn replace_daemon(&mut self, daemon_id: GameEventDaemonId) -> Option<SessionId> {
        self.list
            .get_mut(&daemon_id.key())
            .and_then(|channel| channel.session.take())
    }

    /// The number of daemons in the list.
    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// True when the list has no daemon.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The channel of a session. PDB: `Session::GetChannel`.
    #[must_use]
    pub fn channel_of(&self, session: SessionId) -> Option<&DChannel> {
        let key = self.sessions.get(&session)?.channel?;
        self.list.get(&key)
    }

    /// True when `session` came from the daemon listener.
    #[must_use]
    pub fn has_session(&self, session: SessionId) -> bool {
        self.sessions.contains_key(&session)
    }
}

impl SmartCouponDaemon {
    /// PDB: `DChannelMgr::OnAccept` (SmartCouponDaemon 0xDE10).
    pub(crate) fn d_channel_mgr_on_accept(&mut self, session: SessionId, peer: SocketAddr) -> bool {
        tracing::info!(session = session.raw(), "[daemon-ch], accept");
        let peer = peer.ip().to_canonical();
        self.daemon_channel_mgr
            .sessions
            .insert(session, DaemonSession { peer, channel: None });
        true
    }

    /// PDB: `DChannelMgr::OnClose` (SmartCouponDaemon 0xDEE0), `Channel::RemoveSession`.
    pub(crate) fn d_channel_mgr_on_close(&mut self, session: SessionId) {
        let mgr = &mut self.daemon_channel_mgr;
        match mgr.sessions.remove(&session).and_then(|s| s.channel) {
            Some(key) => {
                tracing::info!(session = session.raw(), "[daemon-ch], close");
                // A replaced channel does not have this session.
                if let Some(channel) = mgr.list.get_mut(&key)
                    && channel.session == Some(session)
                {
                    channel.session = None;
                }
            }
            None => tracing::info!(session = session.raw(), "[daemon-ch], close without channel"),
        }
    }

    /// Returns false when the host must close the session.
    ///
    /// PDB: `DChannelMgr::PacketHandler` (SmartCouponDaemon 0xDFE0). The
    /// handler table (0x83660) has the commands 1, 4 and 7.
    // BUG(fixed): 0xDFE0: the C++ checks `cmd < 0` and a null table entry but not
    // `cmd < 10`. A command of 10 or more reads past the table. Fix: a `match`
    // on the command. Client sees: "no such cmd" and a close for each unknown command.
    pub(crate) fn d_channel_mgr_packet_handler(
        &mut self,
        cx: &mut Cx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> bool {
        let sid = session.raw();
        let known = matches!(
            frame.cmd,
            SmartCouponHelloReq::CMD
                | SmartCouponGameEventByCharacterReq::CMD
                | SmartCouponGameEventByAccountReq::CMD
        );
        if !known {
            tracing::error!(
                session = sid,
                cmd = frame.cmd,
                "[daemon-ch], handle fail, no such cmd"
            );
            return false;
        }
        if self.daemon_channel_mgr.channel_of(session).is_none() && frame.cmd != SmartCouponHelloReq::CMD {
            tracing::error!(
                command = frame.cmd,
                session_id = sid,
                "[gamedmgr], invalid packet command of not authorized session"
            );
            return false;
        }
        tracing::debug!(session = sid, cmd = frame.cmd, "[daemon-ch], handle start");
        let result = match frame.cmd {
            SmartCouponHelloReq::CMD => self.handle_smart_coupon_hello_req(cx, session, frame),
            SmartCouponGameEventByCharacterReq::CMD => {
                self.handle_smart_coupon_game_event_by_character_req(cx, session, frame)
            }
            _ => self.handle_smart_coupon_game_event_by_account_req(cx, session, frame),
        };
        tracing::debug!(session = sid, cmd = frame.cmd, "[daemon-ch], handle end");
        result
    }

    /// Closes the session of a channel. PDB: `Channel::Close`.
    pub(crate) fn d_channel_close(cx: &mut Cx<'_>, session: SessionId) {
        cx.close(session, CloseMode::Graceful);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::testing::session;

    const fn id(wid: u16) -> GameEventDaemonId {
        GameEventDaemonId {
            daemon_type: 1,
            wid,
            reserved: 0,
        }
    }

    #[test]
    fn get_id_packs_type_wid_reserved() {
        let id = GameEventDaemonId {
            daemon_type: 1,
            wid: 0x0203,
            reserved: 4,
        };
        assert_eq!(id.key(), 0x0102_0304);
    }

    #[test]
    fn setup_daemon_list_from_xml_empty_text() {
        assert!(!DChannelMgr::default().setup_daemon_list_from_xml(""));
    }

    #[test]
    fn setup_daemon_list_from_xml_read_fail() {
        assert!(!DChannelMgr::default().setup_daemon_list_from_xml("<gamed-list>"));
    }

    #[test]
    fn setup_daemon_list_from_xml_template_has_no_daemon() {
        let mut mgr = DChannelMgr::default();
        assert!(mgr.setup_daemon_list_from_xml(DAEMON_LIST_XML_TEMPLATE));
        assert!(mgr.is_empty());
    }

    #[test]
    fn setup_daemon_list_from_xml_skips_bad_rows() {
        let xml = "<gamed-list>\n\
            <GAMED wid='7' ip-address='10.0.0.7' internal-port='5000'/>\n\
            <gamed wid='' ip-address='10.0.0.8' internal-port='5000'/>\n\
            <gamed wid='9' internal-port='5000'/>\n\
            <lobbyd wid='3' ip-address='10.0.0.3' internal-port='1'/>\n\
            <gamed wid='8' ip-address='bad' internal-port='x'/>\n\
            </gamed-list>";
        let list = parse_daemon_list_xml(xml).unwrap();
        assert_eq!(
            list,
            [
                DaemonInfo {
                    daemon_id: id(7),
                    ipaddr: Ipv4Addr::new(10, 0, 0, 7),
                    port: 5000
                },
                DaemonInfo {
                    daemon_id: id(8),
                    ipaddr: Ipv4Addr::BROADCAST,
                    port: 0
                },
            ]
        );
    }

    #[test]
    fn setup_daemon_list_changes_address_only_with_no_session() {
        let mut mgr = DChannelMgr::default();
        let a = Ipv4Addr::new(10, 0, 0, 1);
        let b = Ipv4Addr::new(10, 0, 0, 2);
        assert!(mgr.setup_daemon_list(&[DaemonInfo {
            daemon_id: id(1),
            ipaddr: a,
            port: 1
        }]));
        assert!(mgr.setup_daemon_list(&[DaemonInfo {
            daemon_id: id(1),
            ipaddr: b,
            port: 2
        }]));
        assert_eq!(mgr.find_daemon(id(1)).map(|c| (c.addr, c.port)), Some((b, 2)));
        mgr.find_daemon_mut(id(1)).unwrap().session = Some(session(1));
        assert!(mgr.setup_daemon_list(&[DaemonInfo {
            daemon_id: id(1),
            ipaddr: a,
            port: 1
        }]));
        assert_eq!(mgr.find_daemon(id(1)).map(|c| (c.addr, c.port)), Some((b, 2)));
    }

    #[test]
    fn add_daemon_already_registered() {
        let mut mgr = DChannelMgr::default();
        assert_eq!(mgr.add_daemon(id(1), Ipv4Addr::LOCALHOST, 1), ErrCode::Success);
        assert_eq!(
            mgr.add_daemon(id(1), Ipv4Addr::LOCALHOST, 1),
            ErrCode::AddWorldAlreadyRegistered
        );
        assert_eq!(mgr.len(), 1);
    }

    #[test]
    fn replace_daemon_gives_old_session() {
        let mut mgr = DChannelMgr::default();
        mgr.add_daemon(id(1), Ipv4Addr::LOCALHOST, 1);
        mgr.find_daemon_mut(id(1)).unwrap().session = Some(session(4));
        assert_eq!(mgr.replace_daemon(id(1)), Some(session(4)));
        assert_eq!(mgr.find_daemon(id(1)).unwrap().session, None);
        assert_eq!(mgr.replace_daemon(id(2)), None);
    }

    #[test]
    fn finalize_clears_list() {
        let mut mgr = DChannelMgr::default();
        mgr.add_daemon(id(1), Ipv4Addr::LOCALHOST, 1);
        mgr.finalize();
        assert!(mgr.is_empty());
    }
}
