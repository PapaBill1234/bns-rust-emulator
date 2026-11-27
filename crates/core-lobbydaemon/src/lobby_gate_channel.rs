//! The LobbyGate side. C++ file: `LobbyGateChannel.cpp`.
//!
//! The packet dispatch (`LobbyGateChannelManager::PacketHandler`) is in `lobby_lobby_gate_packet_handler`.

use contract::wire::MAX_BODY;
use contract::{Address, Command, Cx, Encode, EncodeError, SessionId, Writer};
use proto::FragmentPacket;
use proto::lobby_lobby_gate::{
    LobbyLobbyGateAccountExpInfo, LobbyLobbyGateCloseAnonymousSessionNotify,
    LobbyLobbyGateCloseSessionNotify, LobbyLobbyGateFailReason, LobbyLobbyGateGetCharacterInfoFail,
    LobbyLobbyGateGetCharacterInfoListFail, LobbyLobbyGateGetServiceEntryListFail,
    LobbyLobbyGateInitSessionWithLobbyTokenFail, LobbyLobbyGateInitSessionWithLobbyTokenOk,
    LobbyLobbyGateKickNotify, LobbyLobbyGateStartSessionWithLobbyTokenFail,
    LobbyLobbyGateStartSessionWithLobbyTokenOk, LobbyLobbyGateStartSessionWithLobbyTokenOkQuota,
};

use crate::{Job, Msg};
use bloodlib::string_util::Id128;

/// PDB: `LobbyGateChannel`. One registered LobbyGate.
///
/// LIFT: the Rust channel is plain data (the session id and the wid). Each shard has a copy, so each shard can
/// send to the gate. See [`LobbyGateChannel::send`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyGateChannel {
    /// The session of the gate. One shard owns it.
    pub session: SessionId,
    /// PDB: `LobbyGateChannel::_wid`.
    pub wid: i16,
}

impl LobbyGateChannel {
    /// PDB: `LobbyGateChannel::GetWid`.
    #[must_use]
    pub const fn get_wid(&self) -> i16 {
        self.wid
    }

    /// PDB: `SharedChannel::Send`. Returns false if the packet is not sent.
    ///
    /// LIFT: the shard that owns the gate session writes into its outbox. Each other shard encodes the frame and
    /// posts it to the owner ([`Msg::GateFrame`]). That path allocates one `Vec`.
    pub fn send<P: Command + Encode>(&self, cx: &mut Cx<'_, Msg, Job>, packet: &P) -> bool {
        let res = if self.session.shard() == cx.shard.id {
            cx.send(self.session, packet)
        } else {
            let mut frame = Vec::with_capacity(64);
            frame.extend_from_slice(&P::CMD.to_le_bytes());
            let res = packet.encode(&mut Writer::new(&mut frame, MAX_BODY));
            if res.is_ok() {
                cx.post(
                    Address::SessionOwner(self.session),
                    Msg::GateFrame {
                        session: self.session,
                        frame,
                    },
                );
            }
            res
        };
        if let Err(error) = res {
            tracing::error!(cmd = P::CMD, name = P::NAME, gate_wid = self.wid, %error, "[lobby-gate], send fail");
            return false;
        }
        true
    }

    /// PDB: `SharedChannel::Send` for a `FragmentPacket` (`fp.Finalize()`, then one `Send` for each packet of
    /// `fp.Packets()`). Returns false if the packet is not sent.
    ///
    /// LIFT: `compose` writes the fields into `fp`. The shard that owns the gate session writes the frames into
    /// its outbox. Each other shard posts one [`Msg::GateFrame`] for each frame; the order of the posts is the
    /// order of the frames.
    pub fn send_fragment(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        cmd: u16,
        name: &'static str,
        compose: impl FnOnce(&mut FragmentPacket) -> Result<(), EncodeError>,
    ) -> bool {
        let mut fp = FragmentPacket::new(cmd);
        let res = compose(&mut fp).and_then(|()| {
            if self.session.shard() == cx.shard.id {
                return fp.send(cx.out, self.session);
            }
            for frame in fp.frames()? {
                cx.post(
                    Address::SessionOwner(self.session),
                    Msg::GateFrame {
                        session: self.session,
                        frame: frame.to_vec(),
                    },
                );
            }
            Ok(())
        });
        if let Err(error) = res {
            tracing::error!(cmd, name, gate_wid = self.wid, %error, "[lobby-gate], send fail");
            return false;
        }
        true
    }

    /// LIFT: `SharedChannel::Send` for each packet of a finalized `FragmentPacket` (the frames of a
    /// `GameWorldReport`). No PDB name: the C++ loop is in the folded `InfoGateChannelManager::Broadcast`
    /// (LobbyDaemon 0x2ef40). Returns false if a frame is not sent.
    pub fn send_frames(&self, cx: &mut Cx<'_, Msg, Job>, frames: &[Vec<u8>]) -> bool {
        for frame in frames {
            if self.session.shard() == cx.shard.id {
                if let Err(error) = cx.out.send_frame(self.session, frame) {
                    tracing::error!(gate_wid = self.wid, %error, "[lobby-gate], send fail");
                    return false;
                }
            } else {
                cx.post(
                    Address::SessionOwner(self.session),
                    Msg::GateFrame {
                        session: self.session,
                        frame: frame.clone(),
                    },
                );
            }
        }
        true
    }

    /// PDB: `LobbyGateChannel::SendInitSessionWithLobbyTokenOk` (LobbyDaemon 0xbc080).
    pub fn send_init_session_with_lobby_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        gatekey: u64,
        clikey: u64,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateInitSessionWithLobbyTokenOk {
                gate_key: gatekey,
                cli_key: clikey,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendInitSessionWithLobbyTokenFail` (LobbyDaemon 0xbc150).
    pub fn send_init_session_with_lobby_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        gatekey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateInitSessionWithLobbyTokenFail {
                gate_key: gatekey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendStartSessionWithLobbyTokenOk` (LobbyDaemon 0xbc610).
    /// C++: `LobbyDaemon/LobbyGateChannel.cpp:221`. Fragment format `"hiqCiiiii;CiiQiqq;iqiq"`.
    ///
    /// LIFT: `GradeService` is not ported. The two grade lists are empty; this is the C++ form for
    /// `enableGrade == false`.
    pub fn send_start_session_with_lobby_token_ok(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        remain_jumping_character_creation_quota: i32,
        account_exp_info: &LobbyLobbyGateAccountExpInfo,
    ) -> bool {
        self.send_fragment(
            cx,
            LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD,
            LobbyLobbyGateStartSessionWithLobbyTokenOk::NAME,
            |fp| {
                fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOk { cli_key: clikey })?;
                // The grade level list.
                fp.start_repeat()?;
                fp.pop_repeat_count()?;
                // The grade list.
                fp.start_repeat()?;
                fp.pop_repeat_count()?;
                fp.compose(&LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
                    remain_jumping_character_creation_quota,
                })?;
                fp.compose(account_exp_info)
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendStartSessionWithLobbyTokenFail` (LobbyDaemon 0xbc8f0).
    pub fn send_start_session_with_lobby_token_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateStartSessionWithLobbyTokenFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendCloseAnonymousSessionNotify` (LobbyDaemon 0xbc9c0).
    pub fn send_close_anonymous_session_notify(&self, cx: &mut Cx<'_, Msg, Job>, gatekey: u64) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateCloseAnonymousSessionNotify { gate_key: gatekey },
        )
    }

    /// PDB: `LobbyGateChannel::SendCloseSessionNotify` (LobbyDaemon 0xbca80).
    pub fn send_close_session_notify(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64) -> bool {
        self.send(cx, &LobbyLobbyGateCloseSessionNotify { cli_key: clikey })
    }

    /// PDB: `LobbyGateChannel::SendKickNotify` (LobbyDaemon 0xbcb40).
    pub fn send_kick_notify(&self, cx: &mut Cx<'_, Msg, Job>, clikey: u64, reason: i8) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateKickNotify {
                cli_key: clikey,
                reason: reason.cast_unsigned(),
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetCharacterInfoListFail` (LobbyDaemon 0xbcc10).
    pub fn send_get_character_info_list_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetCharacterInfoListFail {
                cli_key: clikey,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetCharacterInfoFail` (LobbyDaemon 0xbcce0).
    pub fn send_get_character_info_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        slotid: Id128,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetCharacterInfoFail {
                cli_key: clikey,
                slot: slotid.0,
                reason,
            },
        )
    }

    /// PDB: `LobbyGateChannel::SendGetServiceEntryListFail` (LobbyDaemon 0xbf3c0).
    pub fn send_get_service_entry_list_fail(
        &self,
        cx: &mut Cx<'_, Msg, Job>,
        clikey: u64,
        reason: LobbyLobbyGateFailReason,
    ) -> bool {
        self.send(
            cx,
            &LobbyLobbyGateGetServiceEntryListFail {
                cli_key: clikey,
                reason,
            },
        )
    }
}

/// PDB: `LobbyGateChannelManager`. The directory of the registered gates.
///
/// LIFT: each shard has a copy of the directory. The shard that takes a `HelloReq` adds the gate and posts
/// [`Msg::LobbyGateUp`] to all shards. The number of gates is small, so the directory is a `Vec` in wid order.
#[derive(Debug, Default)]
pub struct LobbyGateChannelManager {
    /// PDB: `LobbyGateChannelManager::_channels`.
    channels: Vec<LobbyGateChannel>,
}

impl LobbyGateChannelManager {
    /// PDB: `LobbyGateChannelManager::Add` (LobbyDaemon 0xc0b80). Fails on wid 0 and on a duplicate wid.
    pub fn add(&mut self, channel: LobbyGateChannel) -> bool {
        if channel.wid == 0 {
            return false;
        }
        match self.channels.binary_search_by_key(&channel.wid, |c| c.wid) {
            Ok(_) => false,
            Err(at) => {
                self.channels.insert(at, channel);
                true
            }
        }
    }

    /// PDB: `LobbyGateChannelManager::Remove`.
    pub fn remove(&mut self, wid: i16) -> Option<LobbyGateChannel> {
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        Some(self.channels.remove(at))
    }

    /// PDB: `LobbyGateChannelManager::Acquire`. Finds a gate by its wid.
    #[must_use]
    pub fn acquire(&self, wid: i16) -> Option<LobbyGateChannel> {
        let at = self.channels.binary_search_by_key(&wid, |c| c.wid).ok()?;
        self.channels.get(at).copied()
    }

    /// LIFT: finds the gate of a session. PDB: `Session::GetChannel` and `RawChannel::_owner` in
    /// `LobbyGateChannelManager::PacketHandler` (0xc11d0).
    #[must_use]
    pub fn by_session(&self, session: SessionId) -> Option<LobbyGateChannel> {
        self.channels.iter().find(|c| c.session == session).copied()
    }

    /// LIFT: the gates in wid order. PDB: the loop over `_channels` in the folded
    /// `InfoGateChannelManager::Broadcast` (LobbyDaemon 0x2ef40).
    pub fn iter(&self) -> impl Iterator<Item = &LobbyGateChannel> {
        self.channels.iter()
    }
}

#[cfg(test)]
mod tests {
    use contract::testing::session;

    use super::*;

    #[test]
    fn add_rejects_zero_wid_and_duplicate() {
        let mut m = LobbyGateChannelManager::default();
        assert!(!m.add(LobbyGateChannel {
            session: session(1),
            wid: 0
        }));
        assert!(m.add(LobbyGateChannel {
            session: session(1),
            wid: 11
        }));
        assert!(m.add(LobbyGateChannel {
            session: session(2),
            wid: 10
        }));
        assert!(!m.add(LobbyGateChannel {
            session: session(3),
            wid: 11
        }));
        assert_eq!(m.acquire(11).map(|c| c.session), Some(session(1)));
        assert_eq!(m.by_session(session(2)).map(|c| c.get_wid()), Some(10));
        assert_eq!(m.remove(11).map(|c| c.session), Some(session(1)));
        assert_eq!(m.acquire(11), None);
        assert_eq!(m.remove(11), None);
    }
}
