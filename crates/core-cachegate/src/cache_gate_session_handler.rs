//! `CacheGateSessionHandler.cpp`: the packet dispatch and the handlers.
//!
//! The same handler list serves the public port (clients) and the CacheD
//! links (`CacheGatePacketServerSideHandlerList`, CacheGate 0x592d0).

use crate::cache_d::CACHED_STATUS_HELLO_OK;
use crate::cache_gate::{
    AddSessionResult, CACHE_ECONOMY_PACKET_VERSION, CACHEGATE_PACKET_VERSION, CacheGate, CgCx, Msg,
    hello_fail_reason,
};
use crate::error::HandlerError;
use crate::fragment_packet::{FRAGMENT_CMD, header, one_frame};
use contract::{Address, CloseMode, Command, Decode, Frame, Reader, SessionId};
use proto::cache_gate::{
    CacheGateFailReason, CacheGateFragmentRelay, CacheGateHello, CacheGateHelloFail, CacheGateHelloOk,
    CacheGatePacketCommand, CacheGateRelay, CacheGateRelayFail, OuterWorldDdataHeader,
};

/// LIFT: no PDB name. Where a relay goes.
enum Target<'a> {
    /// One relay packet: the body of the frame.
    Relay(&'a [u8]),
    /// The stored fragments of the sender session.
    Fragments,
}

impl CacheGate {
    /// PDB: `Session::handlePacket` (CacheGate 0xf750) with
    /// `CacheGatePacketServerSideHandlerList` (CacheGate 0x592d0).
    ///
    /// | Command | Handler |
    /// | --- | --- |
    /// | 0 | none (null slot) |
    /// | 1 `CacheGate_HelloCmd` | `handle_cache_gate_hello` |
    /// | 2 `CacheGate_HelloOkCmd` | `handle_cache_gate_hello_ok` |
    /// | 3 `CacheGate_HelloFailCmd` | `handle_cache_gate_hello_fail` |
    /// | 4 `CacheGate_RelayCmd` | `handle_cache_gate_relay` |
    /// | 5 `CacheGate_RelayFailCmd` | `handle_cache_gate_relay_fail` |
    /// | 6, 7, 8 | `HandleCacheGateTrue`: no work |
    /// | 9 `CacheGate_FragmentRelayCmd` | `handle_cache_gate_fragment_relay` |
    ///
    /// A handler error closes the session, as `false` does in the C++.
    ///
    /// BUG(fixed): 0xf750: the C++ indexes the list of 10 handlers with the
    /// command id of the peer and has no bound check and no null check.
    /// Fix: command 0 and each command from 10 close the session.
    /// Client sees: the connection closes (the C++ daemon crashes or runs
    /// unknown memory).
    ///
    /// PDB: `CacheDChannel::PacketHandler` (CacheGate 0x4150) is the same
    /// code for the link sessions (COMDAT folded with
    /// `CacheGateSessionHandler::PacketHandler`). It reads the same list and
    /// returns false for a null slot. The links use this function too.
    pub(crate) fn packet_handler(&mut self, cx: &mut CgCx<'_>, session: SessionId, frame: Frame<'_>) {
        let result = match CacheGatePacketCommand(frame.cmd) {
            CacheGatePacketCommand::CACHE_GATE_HELLO_CMD => self.handle_cache_gate_hello(cx, session, frame),
            CacheGatePacketCommand::CACHE_GATE_HELLO_OK_CMD => {
                self.handle_cache_gate_hello_ok(cx, session, frame)
            }
            CacheGatePacketCommand::CACHE_GATE_HELLO_FAIL_CMD => {
                Self::handle_cache_gate_hello_fail(session, frame)
            }
            CacheGatePacketCommand::CACHE_GATE_RELAY_CMD => self.handle_cache_gate_relay(cx, session, frame),
            CacheGatePacketCommand::CACHE_GATE_RELAY_FAIL_CMD => {
                Self::handle_cache_gate_relay_fail(session, frame)
            }
            CacheGatePacketCommand::CACHE_GATE_RELAY_INVALID_CMD
            | CacheGatePacketCommand::CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD
            | CacheGatePacketCommand::CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD => Ok(()),
            CacheGatePacketCommand::CACHE_GATE_FRAGMENT_RELAY_CMD => {
                self.handle_cache_gate_fragment_relay(cx, session, frame)
            }
            CacheGatePacketCommand(cmd) => Err(HandlerError::UnknownCommand(cmd)),
        };
        if let Err(error) = result {
            tracing::error!(%session, cmd = frame.cmd, %error, "[cg], packet handler fail, close session");
            cx.close(session, CloseMode::Graceful);
        }
    }

    /// PDB: `HandleCacheGateHello` (CacheGate 0x4c00). C++ format `"hhhh"`.
    ///
    /// | Guard | Result |
    /// | --- | --- |
    /// | decode fail | close |
    /// | `packetVersion != 4` | `HelloFail(5)`, close |
    /// | `economyPacketVersion != 10` | `HelloFail(5)`, close |
    /// | the wid has a session | close that session, `HelloFail(7)`, close |
    /// | the session has a wid already | `HelloFail(2)`, close |
    /// | else | `AddSession`, `HelloOk` |
    ///
    /// The wid table is on the owner shard of the wid, so the last three rows
    /// run in `CacheGate::add_session` and `CacheGate::add_session_result`.
    ///
    /// BUG(fixed): 0x4c00: three of the four `CacheGate_HelloFailCmd` sends
    /// have the format `"hE"` and no reason argument, so the reason on the
    /// wire is a stale register value. Fix: the send has a reason: 5
    /// (`INVALID_PACKET_VERSION`) for the packet version, 7
    /// (`DUPLICATE_SERVER_ID`) when the wid has a session, 2 (`SYSTEM_ERROR`)
    /// when `AddSession` fails. Client sees: a defined reason value. The
    /// 2019 clients only log the value.
    fn handle_cache_gate_hello(
        &mut self,
        cx: &mut CgCx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let hello: CacheGateHello = frame.decode().inspect_err(|_| {
            tracing::error!(%session, "[cg], hello recv, decompose fail");
        })?;
        // PDB: the packet member is `short`. `CacheGate::AddSession` takes `unsigned short`.
        let wid = hello.wid.cast_unsigned();
        let state = self
            .sessions
            .get_mut(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        if hello.packet_version != CACHEGATE_PACKET_VERSION
            || hello.economy_packet_version != CACHE_ECONOMY_PACKET_VERSION
        {
            tracing::error!(
                %session,
                wid,
                packet_version = hello.packet_version,
                economy_packet_version = hello.economy_packet_version,
                "[cg], hello recv, invalid packet version"
            );
            cx.send(
                session,
                &CacheGateHelloFail {
                    fail_reason: CacheGateFailReason::CACHEGATE_HELLOFAIL_INVALID_PACKET_VERSION,
                },
            )?;
            return Err(HandlerError::Rejected("invalid packet version"));
        }
        // The C++ lets a link session register as a client, but its close
        // does not release the wid. Here the `indexed` flag gives the
        // `AddSession` fail path to a link session, so there is no leak.
        let indexed = state.hello_wid.is_some() || state.hello_pending || !state.is_client;
        state.hello_pending = true;
        let owner = cx.shard.owner_of(u64::from(wid));
        self.route(
            cx,
            owner,
            Msg::AddSession {
                wid,
                session,
                indexed,
            },
        );
        Ok(())
    }

    /// The tail of `HandleCacheGateHello` (CacheGate 0x4c00). Runs on the
    /// home shard of the session.
    pub(crate) fn add_session_result(
        &mut self,
        cx: &mut CgCx<'_>,
        wid: u16,
        session: SessionId,
        result: AddSessionResult,
    ) {
        let Some(state) = self.sessions.get_mut(session) else {
            // The session closed while the message was on its way.
            if result == AddSessionResult::Ok {
                self.route(
                    cx,
                    cx.shard.owner_of(u64::from(wid)),
                    Msg::ReleaseSession { wid, session },
                );
            }
            return;
        };
        state.hello_pending = false;
        let sent = if result == AddSessionResult::Ok {
            state.hello_wid = Some(wid);
            tracing::debug!(%session, wid, "[cg], hello recv, hello ok send");
            cx.send(session, &CacheGateHelloOk {})
        } else {
            tracing::error!(%session, wid, ?result, "[cg], hello recv, add session fail");
            let fail = CacheGateHelloFail {
                fail_reason: hello_fail_reason(result),
            };
            let sent = cx.send(session, &fail);
            cx.close(session, CloseMode::Graceful);
            sent
        };
        if let Err(error) = sent {
            tracing::error!(%session, %error, "[cg], hello answer send fail");
        }
    }

    /// PDB: `HandleCacheGateHelloOk` (CacheGate 0x4f20). C++ format `"h"`.
    ///
    /// BUG(fixed): 0x4f20: the C++ does not release the channel reference
    /// when `Verify` fails. Fix: there is no reference count. Client sees:
    /// same.
    fn handle_cache_gate_hello_ok(
        &mut self,
        cx: &mut CgCx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let _: CacheGateHelloOk = frame.decode()?;
        let state = self
            .sessions
            .get(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        let Some(wid) = state.channel else {
            tracing::error!(%session, "[cg], unknow hello ok, wid:xx");
            return Err(HandlerError::Rejected("hello ok from a session with no channel"));
        };
        let Some(cached) = self.cached_list.find_mut(wid) else {
            return Err(HandlerError::Rejected("hello ok for a removed cached"));
        };
        if cached.verify(session) == 0 && cached.session == Some(session) {
            cached.status = CACHED_STATUS_HELLO_OK;
            tracing::debug!(wid, "[cg], hello ok, cached");
            Self::broadcast(
                cx,
                Msg::CacheDStatus {
                    wid,
                    status: CACHED_STATUS_HELLO_OK,
                    session: Some(session),
                },
            );
        }
        Ok(())
    }

    /// PDB: `HandleCacheGateHelloFail` (CacheGate 0x5040). C++ format `"hE"`.
    /// The handler logs the reason and returns `false`.
    fn handle_cache_gate_hello_fail(session: SessionId, frame: Frame<'_>) -> Result<(), HandlerError> {
        let fail: CacheGateHelloFail = frame.decode().inspect_err(|_| {
            tracing::error!(%session, "[cg], hello fail recv, decompose fail");
        })?;
        tracing::error!(%session, reason = fail.fail_reason.0, "[cg], hello fail recv");
        Err(HandlerError::Rejected("hello fail"))
    }

    /// PDB: `HandleCacheGateRelayFail` (CacheGate 0x57a0). The handler logs
    /// and returns `false`.
    fn handle_cache_gate_relay_fail(session: SessionId, _frame: Frame<'_>) -> Result<(), HandlerError> {
        tracing::error!(%session, "[cg], relay fail recv, invalid packet");
        Err(HandlerError::Rejected("relay fail"))
    }

    /// PDB: `HandleCacheGateRelay` (CacheGate 0x51c0). C++ format `"hhhqhq"`
    /// and the relay data.
    ///
    /// | Sender | Target |
    /// | --- | --- |
    /// | client (public port) | the `CacheD` of `toWid`, when its status is 1 |
    /// | CacheD link | the client session of `toWid` |
    ///
    /// No target: the sender gets `CacheGate_RelayFailCmd`. The session
    /// stays open.
    ///
    /// PARITY: the C++ has no hello guard here. A client that sent no hello
    /// can relay.
    fn handle_cache_gate_relay(
        &mut self,
        cx: &mut CgCx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        // The relay data stays in `frame.body`: the handler reads the header only.
        let header = OuterWorldDdataHeader::decode(&mut Reader::new(frame.body)).inspect_err(|_| {
            tracing::error!(%session, "[cg], relay recv, decompose fail");
        })?;
        self.relay(cx, session, &header, Target::Relay(frame.body))
    }

    /// PDB: `HandleCacheGateFragmentRelay` (CacheGate 0x5880). C++ format
    /// `"hi"` and the fragment data. See
    /// [`CacheGateFragmentRelay`] for the size mark.
    ///
    /// | Guard | Result |
    /// | --- | --- |
    /// | first fragment while fragments are stored | clear, close |
    /// | next fragment while no fragment is stored | clear, close |
    /// | stored bytes above the limit (LIFT) | clear, close |
    /// | header decode fail at the last fragment | clear, close |
    ///
    /// ❓ The C++ reads the header from the joined buffer. Here the header
    /// must be complete in the first fragment (22 bytes). The splitter
    /// (`FragmentPacketSplitter::AddBuffer`) fills each fragment to the frame
    /// limit, so a real peer never sends a shorter first fragment.
    fn handle_cache_gate_fragment_relay(
        &mut self,
        cx: &mut CgCx<'_>,
        session: SessionId,
        frame: Frame<'_>,
    ) -> Result<(), HandlerError> {
        let limit = self.max_fragment_packet_size;
        let state = self
            .sessions
            .get_mut(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        let concatenater = &mut state.concatenater;
        let fragment: CacheGateFragmentRelay<'_> = frame.decode().inspect_err(|_| {
            concatenater.clear();
        })?;
        let remain = fragment.remain;
        // PARITY: a mark below 0 other than -1 is a middle fragment too.
        let fail = if remain > 0 {
            !concatenater.is_empty()
        } else {
            concatenater.is_empty()
        };
        if fail
            || concatenater.len() + frame.body.len() + 4 > limit
            || !concatenater.concatenate(FRAGMENT_CMD, frame.body)
        {
            tracing::error!("[fragment packet], Send Fragment Packet conacatnating failed");
            tracing::error!(%session, "[cg], fragment relay recv, concatenate fail");
            concatenater.clear();
            return Err(HandlerError::Rejected("fragment concatenate fail"));
        }
        let last = if remain > 0 {
            usize::try_from(remain).is_ok_and(|total| total == fragment.data.0.len())
        } else {
            remain == 0
        };
        if !last {
            return Ok(());
        }
        let header = match header(concatenater) {
            Ok(header) => header,
            Err(error) => {
                tracing::error!(%session, "[cg], fragment relay recv, decompose fail");
                concatenater.clear();
                return Err(error.into());
            }
        };
        let result = self.relay(cx, session, &header, Target::Fragments);
        if let Some(state) = self.sessions.get_mut(session) {
            state.concatenater.clear();
        }
        result
    }

    /// LIFT: no PDB name. The shared tail of `HandleCacheGateRelay`
    /// (CacheGate 0x51c0) and `HandleCacheGateFragmentRelay` (0x5880): find
    /// the target, send, or answer `CacheGate_RelayFailCmd`.
    fn relay(
        &mut self,
        cx: &mut CgCx<'_>,
        session: SessionId,
        header: &OuterWorldDdataHeader,
        what: Target<'_>,
    ) -> Result<(), HandlerError> {
        let state = self
            .sessions
            .get(session)
            .ok_or(HandlerError::UnknownSession(session))?;
        let mut cached_found = false;
        let target = if state.is_client {
            let cached = self.cached_list.find(header.to_wid);
            cached_found = cached.is_some();
            cached
                .filter(|c| c.status == CACHED_STATUS_HELLO_OK)
                .and_then(|c| c.session)
        } else {
            self.client_manager.get_session(header.to_wid)
        };

        let Some(target) = target else {
            let reason = if cached_found {
                CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE
            } else {
                CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION
            };
            tracing::error!(
                %session,
                from_wid = header.from_wid,
                to_wid = header.to_wid,
                reason = reason.0,
                "[cg], relay recv, can not find destination"
            );
            cx.send(
                session,
                // PDB: the packet members are signed. `OuterWorldDdataHeader` is unsigned. The bits are the same.
                &CacheGateRelayFail {
                    from_wid: self.config.wid.cast_signed(),
                    to_wid: header.from_wid.cast_signed(),
                    relay_tid: header.tid.cast_signed(),
                    hint: header.hint.cast_signed(),
                    reserved: header.reserved.cast_signed(),
                    relay_fail_reason: reason,
                },
            )?;
            return Ok(());
        };

        if target.shard() == cx.shard.id {
            // The hot path: no allocation. The bytes go into the outbox.
            match what {
                Target::Relay(body) => cx
                    .out
                    .send_with(target, CacheGateRelay::CMD, |w| w.put(body).map(|_| ()))?,
                Target::Fragments => {
                    for fragment in proto::fragment::frame_list(state.concatenater.as_bytes()) {
                        cx.out.send_frame(target, fragment)?;
                    }
                }
            }
        } else {
            // One allocation for a relay to a session of another shard.
            let bytes = match what {
                Target::Relay(body) => one_frame(CacheGateRelay::CMD, body),
                Target::Fragments => Some(Box::from(state.concatenater.as_bytes())),
            };
            if let Some(bytes) = bytes {
                cx.post(
                    Address::SessionOwner(target),
                    Msg::Deliver {
                        session: target,
                        frames: bytes,
                    },
                );
            }
        }
        Ok(())
    }
}
