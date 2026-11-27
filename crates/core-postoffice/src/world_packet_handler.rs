//! The world port. C++ source: `WorldChannel.cpp`, `WorldPacketHandler.cpp`,
//! `PostOfficeServicePacketServerSideHandlerList.cpp`.
//!
//! The register handler of the agent port has the same body, so it is here too.

use contract::{Command, Decode, Reader, SessionId};
use economy::{Pumped, tfpp_pump_packet};
use proto::post_office::{
    PostOfficeFailReason as AgentReason, PostOfficeRegisterPostFail, PostOfficeRegisterPostOk,
};
use proto::post_office_service::{
    PostOfficeServiceCheckPostCapacityFail, PostOfficeServiceCheckPostCapacityReq,
    PostOfficeServiceFailReason as Reason, PostOfficeServiceHelloFail, PostOfficeServiceHelloOk,
    PostOfficeServiceHelloReq, PostOfficeServiceRegisterPostFail, PostOfficeServiceRegisterPostOk,
    PostOfficeServiceRegisterPostReq, PostOfficeServiceRetrieveCharacterInfoFail,
    PostOfficeServiceRetrieveCharacterInfoReq,
};
use tracing::{debug, error, info};

use crate::error::HandlerError;
use crate::post_context::{PostInfo, RegisterPostError, decompose_register_post};
use crate::post_office_daemon::{
    ECONOMY_COMMON_PACKET_VERSION, Msg, POSTOFFICE_SERVICE_PACKET_VERSION, PoCx, PostOfficeDaemon,
    PostOrigin, PostSource, SessionKind,
};
use crate::post_office_db::{DB_RET_DUPLICATED_INVOICE_ID, DbRetValue, Job};
use crate::relay_context::{CharacterName, RelayRequest, RelayRequestKind};

impl PostOfficeDaemon {
    /// PDB: `WorldSessionHandler::PacketHandler` (PostOfficeDaemon 0x1f270).
    pub(crate) fn world_packet_handler(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        wid: Option<u16>,
        command: u16,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let Some(request_wid) = wid else {
            if command != PostOfficeServiceHelloReq::CMD {
                error!(
                    "[world-channel], invalid packet command of not authorized world session, command:{command}"
                );
                return Err(HandlerError::InvalidCommand(command));
            }
            return self.handle_post_office_service_hello_req(cx, session, body);
        };
        match command {
            PostOfficeServiceHelloReq::CMD => self.handle_post_office_service_hello_req(cx, session, body),
            PostOfficeServiceRetrieveCharacterInfoReq::CMD => {
                self.handle_post_office_service_retrieve_character_info_req(cx, session, request_wid, body);
                Ok(())
            }
            PostOfficeServiceCheckPostCapacityReq::CMD => {
                self.handle_post_office_service_check_post_capacity_req(cx, session, request_wid, body);
                Ok(())
            }
            PostOfficeServiceRegisterPostReq::CMD => {
                let Some(state) = self.sessions.get_mut(&session) else {
                    return Ok(());
                };
                let pumped = tfpp_pump_packet(&mut state.fpc, true, command, body, |payload| {
                    decompose_register_post(PostSource::World, payload)
                });
                if let Pumped::Fragment((tid, parsed)) = pumped {
                    self.handle_register_post_req(cx, session, PostSource::World, tid, parsed);
                }
                Ok(())
            }
            _ => {
                error!("[world-channel], invalid packet command of world session, command:{command}");
                Err(HandlerError::InvalidCommand(command))
            }
        }
    }

    /// PDB: `HandlePostOfficeServiceHelloReq` (PostOfficeDaemon 0x1f890).
    fn handle_post_office_service_hello_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        debug!("[world-packet], HandlePostOfficeServiceHelloReq; <BEGIN PACKET HANDLER>");
        let (reason, wid) = match PostOfficeServiceHelloReq::decode(&mut Reader::new(body)) {
            Err(_) => {
                error!("[world-packet], failed to decompose packet");
                (Reason::POSTOFFICESERVICE_SYSTEM_ERROR, 0)
            }
            Ok(req) => {
                // PDB: `_wid` is `unsigned short`, `_ipAddress` is `unsigned int`, `_portNo` is `unsigned short`.
                let (wid, ip_address, port_no) = (
                    req.wid.cast_unsigned(),
                    req.ip_address.cast_unsigned(),
                    req.port_no.cast_unsigned(),
                );
                let (service_version, economy_version) = (
                    req.postoffice_service_packet_version,
                    req.economy_common_packet_version,
                );
                let address = std::net::Ipv4Addr::from(ip_address.to_le_bytes());
                debug!(
                    "[world-packet], decomposed packet, postoffice-service-packet-version:{service_version}, economy-common-packet-version:{economy_version}, wid:{wid}, ipAddress:{address}, portNo:{port_no}"
                );
                let reason = if service_version <= 0
                    || economy_version <= 0
                    || wid == 0
                    || ip_address == 0
                    || port_no == 0
                {
                    error!(
                        "[world-packet], invalid parameter, postoffice-service-packet-version:{service_version}, economy-common-packet-version:{economy_version}, wid:{wid}, ipAddress:{}, portNo:{port_no}",
                        ip_address.cast_signed()
                    );
                    Reason::POSTOFFICESERVICE_HELLOFAIL_INVALID_PARAMETER
                } else if service_version != POSTOFFICE_SERVICE_PACKET_VERSION {
                    error!(
                        "[world-packet], postoffice service packet version is not same, request version:{service_version}, my version:{POSTOFFICE_SERVICE_PACKET_VERSION}"
                    );
                    Reason::POSTOFFICESERVICE_HELLOFAIL_POSTOFFICE_SERVICE_PACKET_VERSION_MISMATCH
                } else if economy_version != ECONOMY_COMMON_PACKET_VERSION {
                    error!(
                        "[world-packet], economy common packet version is not same, request version:{economy_version}, my version:{ECONOMY_COMMON_PACKET_VERSION}"
                    );
                    Reason::POSTOFFICESERVICE_HELLOFAIL_ECONOMY_COMMON_PACKET_VERSION_MISMATCH
                } else if !self.world_configs.check_world_config(wid, ip_address, port_no) {
                    error!(
                        "[world-packet], world config mismatch, wid:{wid}, ipAddress:{address}, port:{port_no}"
                    );
                    Reason::POSTOFFICESERVICE_HELLOFAIL_WORLD_CONFIG_MISMATCH
                } else {
                    Reason::POSTOFFICESERVICE_NO_ERROR
                };
                (reason, wid)
            }
        };
        if reason != Reason::POSTOFFICESERVICE_NO_ERROR {
            cx.send(session, &PostOfficeServiceHelloFail { fail_reason: reason })?;
            info!(
                "[world-packet], sent hello failure ack, wid:{wid}, failReason:{}",
                reason.0
            );
            debug!("[world-packet], HandlePostOfficeServiceHelloReq; <END PACKET HANDLER>");
            return Err(HandlerError::Refused(reason.0));
        }
        let owner = Self::owner_of(cx, wid);
        self.route(cx, owner, Msg::AddWorldChannel { wid, session });
        Ok(())
    }

    /// PDB: `WorldChannelManager::AddWorldChannel`, on `owner_of(wid)`. A second hello on the
    /// same session also finds the old channel: the C++ closes that channel, so the session closes.
    pub(crate) fn add_world_channel(&mut self, cx: &mut PoCx<'_>, wid: u16, session: SessionId) {
        let fail_reason = match self.world_channels.get(&wid).copied() {
            Some(old) => {
                error!("[world-packet], world channel duplication; kick old world channel, wid:{wid}");
                self.world_channels.remove(&wid);
                self.close_session(cx, old);
                Reason::POSTOFFICESERVICE_HELLOFAIL_DUPLICATED_CONNECTION
            }
            None => {
                self.world_channels.insert(wid, session);
                Reason::POSTOFFICESERVICE_NO_ERROR
            }
        };
        let msg = Msg::WorldHelloResult {
            session,
            wid,
            fail_reason: fail_reason.0,
        };
        self.route(cx, session.shard(), msg);
    }

    /// The tail of the hello handler, on the shard of the session.
    pub(crate) fn world_hello_result(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        wid: u16,
        fail_reason: u16,
    ) {
        let Some(state) = self.sessions.get_mut(&session) else {
            // The session closed while the owner worked.
            if fail_reason == 0 {
                let owner = Self::owner_of(cx, wid);
                self.route(cx, owner, Msg::RemoveWorldChannel { wid, session });
            }
            return;
        };
        if fail_reason == 0 {
            state.kind = SessionKind::World { wid: Some(wid) };
            self.send_to(cx, session, &PostOfficeServiceHelloOk {});
            info!("[world-packet], sent hello success ack, wid:{wid}");
        } else {
            self.send_to(
                cx,
                session,
                &PostOfficeServiceHelloFail {
                    fail_reason: Reason(fail_reason),
                },
            );
            info!("[world-packet], sent hello failure ack, wid:{wid}, failReason:{fail_reason}");
            cx.close(session, contract::CloseMode::Graceful);
        }
        debug!("[world-packet], HandlePostOfficeServiceHelloReq; <END PACKET HANDLER>");
    }

    /// PDB: `WorldSessionHandler::OnClose`.
    pub(crate) fn world_on_close(&mut self, cx: &mut PoCx<'_>, session: SessionId, wid: Option<u16>) {
        let Some(wid) = wid else {
            info!("[world-channel], closed connection with unknown world session");
            return;
        };
        info!("[world-channel], closed connection with world session, wid:{wid}");
        let owner = Self::owner_of(cx, wid);
        self.route(cx, owner, Msg::RemoveWorldChannel { wid, session });
    }

    /// PDB: `WorldChannelManager::RemoveWorldChannel`.
    // LIFT: the entry goes only when it is the entry of the closed session. A late close of a
    // kicked session must not remove the channel of the new session.
    pub(crate) fn remove_world_channel(&mut self, wid: u16, session: SessionId) {
        if self.world_channels.get(&wid) == Some(&session) {
            self.world_channels.remove(&wid);
        }
    }

    /// PDB: `HandlePostOfficeServiceRetrieveCharacterInfoReq` (PostOfficeDaemon 0x1fdd0). The
    /// caller gives `request_wid` (`WorldChannel::GetWid`); a session with no wid gets no call.
    fn handle_post_office_service_retrieve_character_info_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        request_wid: u16,
        body: &[u8],
    ) {
        debug!("[world-packet], HandlePostOfficeServiceRetrieveCharacterInfoReq; <BEGIN PACKET HANDLER>");
        let decoded = PostOfficeServiceRetrieveCharacterInfoReq::decode(&mut Reader::new(body));
        if let Ok(req) = &decoded {
            debug!(
                "[world-packet], decomposed packet, requestWid:{request_wid}, gameTid:0x{:X}, targetWid:{}, targetCharacterName:{}",
                req.game_tid,
                req.target_wid,
                req.target_character_name.to_string_lossy()
            );
        }
        let (game_tid, reason) = match decoded {
            Err(_) => {
                error!("[world-packet], failed to decompose packet");
                (0, Reason::POSTOFFICESERVICE_SYSTEM_ERROR)
            }
            Ok(req) if req.game_tid == 0 || req.target_wid == 0 || req.target_character_name.is_empty() => {
                error!(
                    "[world-packet], invalid parameter, requestWid:{request_wid}, gameTid:0x{:X}, targetWid:{}, targetCharacterName:{}",
                    req.game_tid,
                    req.target_wid,
                    req.target_character_name.to_string_lossy()
                );
                (
                    req.game_tid.cast_unsigned(),
                    Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER,
                )
            }
            Ok(req) if request_wid == req.target_wid.cast_unsigned() => {
                error!(
                    "[world-packet], from-wid and to-wid are same, gameTid:0x{:X}, fromWid:{request_wid}, toWid:{}",
                    req.game_tid, req.target_wid
                );
                (
                    req.game_tid.cast_unsigned(),
                    Reason::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_SAME_WORLD,
                )
            }
            Ok(req) => {
                let target_wid = req.target_wid.cast_unsigned();
                let request = RelayRequest {
                    session,
                    request_wid,
                    game_tid: req.game_tid.cast_unsigned(),
                    target_wid,
                    kind: RelayRequestKind::RetrieveCharacterInfo {
                        target_character_name: CharacterName::new(req.target_character_name),
                    },
                };
                let owner = Self::owner_of(cx, target_wid);
                self.route(cx, owner, Msg::RelayRequest(request));
                return;
            }
        };
        self.send_to(
            cx,
            session,
            &PostOfficeServiceRetrieveCharacterInfoFail {
                game_tid: game_tid.cast_signed(),
                fail_reason: reason,
            },
        );
        info!(
            "[world-packet], sent retrieve character info failure ack, requestWid:{request_wid}, gameTid:0x{game_tid:X}, failReason:{}",
            reason.0
        );
        debug!("[world-packet], HandlePostOfficeServiceRetrieveCharacterInfoReq; <END PACKET HANDLER>");
    }

    /// PDB: `HandlePostOfficeServiceCheckPostCapacityReq` (PostOfficeDaemon 0x20250). The caller
    /// gives `request_wid` (`WorldChannel::GetWid`); a session with no wid gets no call.
    fn handle_post_office_service_check_post_capacity_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        request_wid: u16,
        body: &[u8],
    ) {
        debug!("[world-packet], HandlePostOfficeServiceCheckPostCapacityReq; <BEGIN PACKET HANDLER>");
        let decoded = PostOfficeServiceCheckPostCapacityReq::decode(&mut Reader::new(body));
        if let Ok(req) = &decoded {
            debug!(
                "[world-packet], decomposed packet, requestWid:{request_wid}, gameTid:0x{:X}, targetWid:{}, targetPcId:0x{:X}",
                req.game_tid, req.target_wid, req.target_pc_id
            );
        }
        let (game_tid, reason) = match decoded {
            Err(_) => {
                error!("[world-packet], failed to decompose packet");
                (0, Reason::POSTOFFICESERVICE_SYSTEM_ERROR)
            }
            Ok(req) if req.game_tid == 0 || req.target_wid == 0 || req.target_pc_id == 0 => {
                error!(
                    "[world-packet], invalid parameter, requestWid:{request_wid}, gameTid:0x{:X}, targetWid:{}, targetPcId:0x{:X}",
                    req.game_tid, req.target_wid, req.target_pc_id
                );
                (
                    req.game_tid.cast_unsigned(),
                    Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER,
                )
            }
            Ok(req) if request_wid == req.target_wid.cast_unsigned() => {
                error!(
                    "[world-packet], from-wid and to-wid are same, gameTid:0x{:X}, fromWid:{request_wid}, toWid:{}",
                    req.game_tid, req.target_wid
                );
                (
                    req.game_tid.cast_unsigned(),
                    Reason::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_SAME_WORLD,
                )
            }
            Ok(req) => {
                let target_wid = req.target_wid.cast_unsigned();
                let request = RelayRequest {
                    session,
                    request_wid,
                    game_tid: req.game_tid.cast_unsigned(),
                    target_wid,
                    kind: RelayRequestKind::CheckPostCapacity {
                        target_pc_id: req.target_pc_id,
                    },
                };
                let owner = Self::owner_of(cx, target_wid);
                self.route(cx, owner, Msg::RelayRequest(request));
                return;
            }
        };
        self.send_to(
            cx,
            session,
            &PostOfficeServiceCheckPostCapacityFail {
                game_tid: game_tid.cast_signed(),
                fail_reason: reason,
            },
        );
        info!(
            "[world-packet], sent check post capacity failure ack, requestWid:{request_wid}, gameTid:0x{game_tid:X}, failReason:{}",
            reason.0
        );
        debug!("[world-packet], HandlePostOfficeServiceCheckPostCapacityReq; <END PACKET HANDLER>");
    }

    /// The register handler of both ports, after the fragments are joined. The two C++ bodies
    /// differ only in the packets and the fail reason values.
    ///
    /// PDB: `HandlePostOfficeServiceRegisterPostReq` (PostOfficeDaemon 0x20720).
    /// PDB: `HandlePostOfficeRegisterPostReq` (PostOfficeDaemon 0x1aaa0).
    pub(crate) fn handle_register_post_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        source: PostSource,
        tid: u64,
        parsed: Result<Box<PostInfo>, RegisterPostError>,
    ) {
        let (tag, name) = register_post_log_names(source);
        debug!("[{tag}], {name}; <BEGIN PACKET HANDLER>");
        let origin = PostOrigin { session, source, tid };
        match parsed {
            Ok(post) => {
                debug!(
                    "[{tag}], decomposed post data packet, tid:0x{tid:X}, invoiceId:0x{:X}, postType:{}, recipientWid:{}, recipientPcId:0x{:X}, attachedItemCount:{}",
                    post.invoice_id,
                    post.post_type,
                    post.recipient_wid,
                    post.recipient_pc_id,
                    post.items.len()
                );
                // The C++ calls `usp_RegisterPost` here and waits. The reply goes out in `register_post_done`.
                cx.job(Job::RegisterPost { origin, post });
            }
            Err(e) => {
                let text = match e {
                    RegisterPostError::Decompose => "failed to decompose packet",
                    RegisterPostError::PostData => "invalid post data",
                    RegisterPostError::ItemCount => "invalid attached item count",
                    RegisterPostError::Item(1) => "invalid item data",
                    RegisterPostError::Item(2) => "invalid money item data",
                    RegisterPostError::Item(3) => "invalid default item data",
                    RegisterPostError::Item(4) => "invalid custom item data",
                    RegisterPostError::Item(5) => "unknown item type",
                    RegisterPostError::Item(_) => "unknown error",
                };
                error!("[{tag}], {name}; {text}, tid:0x{tid:X}");
                self.send_register_post_fail(cx, origin, register_post_fail_reason(source, e));
            }
        }
    }

    /// Sends the fail reply. The `$_ERROR` tail of the two C++ handlers.
    fn send_register_post_fail(&self, cx: &mut PoCx<'_>, origin: PostOrigin, fail_reason: u16) {
        let PostOrigin { session, source, tid } = origin;
        let (tag, name) = register_post_log_names(source);
        // The C++ sends `postInfo._postId`. It is 0 on each fail path.
        info!(
            "[{tag}], {name}; sent post registration failure ack, tid:0x{tid:X}, postId:0x0, failReason:{fail_reason}"
        );
        debug!("[{tag}], {name}; <END PACKET HANDLER>");
        match source {
            PostSource::Agent => {
                self.send_to(
                    cx,
                    session,
                    &PostOfficeRegisterPostFail {
                        tid: tid.cast_signed(),
                        post_id: 0,
                        fail_reason: AgentReason(fail_reason),
                    },
                );
            }
            PostSource::World => self.send_to(
                cx,
                session,
                &PostOfficeServiceRegisterPostFail {
                    tid: tid.cast_signed(),
                    fail_reason: Reason(fail_reason),
                },
            ),
        }
    }

    /// The handler tail after `PostOfficeDB::RegisterPost`.
    pub(crate) fn register_post_done(
        &mut self,
        cx: &mut PoCx<'_>,
        origin: PostOrigin,
        mut post: Box<PostInfo>,
        result: Result<i64, DbRetValue>,
    ) {
        let PostOrigin { session, source, tid } = origin;
        let (tag, name) = register_post_log_names(source);
        let post_id = match result {
            Ok(post_id) => post_id,
            Err(db_ret_value) => {
                error!(
                    "[{tag}], {name}; failed to register post, dbRetValue:{db_ret_value}, tid:0x{tid:X}, invoiceId:0x{:X}",
                    post.invoice_id
                );
                let duplicated = db_ret_value == DB_RET_DUPLICATED_INVOICE_ID;
                let reason = match (source, duplicated) {
                    (PostSource::Agent, true) => {
                        AgentReason::POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID.0
                    }
                    (PostSource::Agent, false) => AgentReason::POSTOFFICE_DB_ERROR.0,
                    (PostSource::World, true) => {
                        Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_DUPLICATED_INVOICE_ID.0
                    }
                    (PostSource::World, false) => Reason::POSTOFFICESERVICE_DB_ERROR.0,
                };
                self.send_register_post_fail(cx, origin, reason);
                return;
            }
        };
        post.post_id = post_id;
        match source {
            PostSource::Agent => self.send_to(
                cx,
                session,
                &PostOfficeRegisterPostOk {
                    tid: tid.cast_signed(),
                    post_id,
                },
            ),
            PostSource::World => self.send_to(
                cx,
                session,
                &PostOfficeServiceRegisterPostOk {
                    tid: tid.cast_signed(),
                    post_id,
                },
            ),
        }
        info!(
            "[{tag}], {name}; sent post registration success ack, tid:0x{tid:X}, invoiceId:0x{:X}, postId:0x{post_id:X}",
            post.invoice_id
        );
        // LIFT: the C++ delivers the post in the handler. The port routes it to the shard that owns
        // the recipient world (`deliver_new_post`).
        let owner = Self::owner_of(cx, post.recipient_wid);
        self.route(cx, owner, Msg::DeliverNewPost { post });
        debug!("[{tag}], {name}; <END PACKET HANDLER>");
    }
}

/// The log tag and the handler name of each port.
fn register_post_log_names(source: PostSource) -> (&'static str, &'static str) {
    match source {
        PostSource::Agent => ("agent-packet", "HandlePostOfficeRegisterPostReq"),
        PostSource::World => ("world-packet", "HandlePostOfficeServiceRegisterPostReq"),
    }
}

/// The fail reason of each port for a refused register request.
fn register_post_fail_reason(source: PostSource, error: RegisterPostError) -> u16 {
    use RegisterPostError as E;
    match source {
        PostSource::Agent => {
            match error {
                E::Decompose => AgentReason::POSTOFFICE_SYSTEM_ERROR,
                E::PostData => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_INVALID_POST_DATA,
                E::ItemCount | E::Item(1) => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_INVALID_ITEM_DATA,
                E::Item(2) => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_INVALID_MONEY_ITEM_DATA,
                E::Item(3) => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_INVALID_DEFAULT_ITEM_DATA,
                E::Item(4) => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_INVALID_CUSTOM_ITEM_DATA,
                E::Item(5) => AgentReason::POSTOFFICE_REGISTERPOSTFAIL_NO_SUCH_ITEM_TYPE,
                E::Item(_) => AgentReason::POSTOFFICE_UNKNOWN_ERROR,
            }
            .0
        }
        PostSource::World => {
            match error {
                E::Decompose => Reason::POSTOFFICESERVICE_SYSTEM_ERROR,
                E::PostData => Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_POST_DATA,
                E::ItemCount | E::Item(1) => {
                    Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_ITEM_DATA
                }
                E::Item(2) => Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_MONEY_ITEM_DATA,
                E::Item(3) => Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_DEFAULT_ITEM_DATA,
                E::Item(4) => Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_CUSTOM_ITEM_DATA,
                E::Item(5) => Reason::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_NO_SUCH_ITEM_TYPE,
                E::Item(_) => Reason::POSTOFFICESERVICE_UNKNOWN_ERROR,
            }
            .0
        }
    }
}
