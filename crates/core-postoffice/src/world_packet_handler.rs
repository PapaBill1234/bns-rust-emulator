//! The world port. C++ source: `WorldChannel.cpp`, `WorldPacketHandler.cpp`,
//! `PostOfficeServicePacketServerSideHandlerList.cpp`.
//!
//! The register handler of the agent port has the same body, so it is here too.

use contract::{Command, Decode, Reader, SessionId};
use economy::{Pumped, tfpp_pump_packet};
use tracing::{error, info};

use crate::error::HandlerError;
use crate::packets::{
    ECONOMY_COMMON_PACKET_VERSION, POSTOFFICE_SERVICE_PACKET_VERSION, PostOfficeFailReason as AgentReason,
    PostOfficeRegisterPostFail, PostOfficeRegisterPostOk, PostOfficeServiceCheckPostCapacityFail,
    PostOfficeServiceCheckPostCapacityReq, PostOfficeServiceFailReason as Reason, PostOfficeServiceHelloFail,
    PostOfficeServiceHelloOk, PostOfficeServiceHelloReq, PostOfficeServiceRegisterPostFail,
    PostOfficeServiceRegisterPostOk, PostOfficeServiceRetrieveCharacterInfoFail,
    PostOfficeServiceRetrieveCharacterInfoReq, cmd,
};
use crate::post_context::{PostInfo, RegisterPostError, decompose_register_post};
use crate::post_office_daemon::{Msg, PoCx, PostOfficeDaemon, PostOrigin, PostSource, SessionKind};
use crate::post_office_db::{DB_RET_DUPLICATED_INVOICE_ID, DbRetValue, Job};
use crate::relay_context::{CharacterName, RelayRequest, RelayRequestKind};
use crate::world_config_manager::check_world_config;

impl PostOfficeDaemon {
    /// PDB: `WorldSessionHandler::PacketHandler` (0x1f270).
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
            cmd::POSTOFFICE_SERVICE_REGISTER_POST_REQ => {
                let Some(state) = self.sessions.get_mut(&session) else {
                    return Ok(());
                };
                if tfpp_pump_packet(&mut state.fpc, true, command, body) == Pumped::Fragment {
                    let (tid, parsed) = decompose_register_post(state.fpc.payload());
                    state.fpc.clear();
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

    /// PDB: `HandlePostOfficeService_HelloReq` (0x1f890).
    fn handle_post_office_service_hello_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let (reason, wid) = match PostOfficeServiceHelloReq::decode(&mut Reader::new(body)) {
            Err(_) => {
                error!("[world-packet], failed to decompose packet");
                (Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR, 0)
            }
            Ok(req) => {
                let reason = if req.postoffice_service_packet_version <= 0
                    || req.economy_common_packet_version <= 0
                    || req.wid == 0
                    || req.ip_address == 0
                    || req.port_no == 0
                {
                    Reason::POSTOFFICE_SERVICE_HELLOFAIL_INVALID_PARAMETER
                } else if req.postoffice_service_packet_version != POSTOFFICE_SERVICE_PACKET_VERSION {
                    Reason::POSTOFFICE_SERVICE_HELLOFAIL_POSTOFFICE_SERVICE_PACKET_VERSION_MISMATCH
                } else if req.economy_common_packet_version != ECONOMY_COMMON_PACKET_VERSION {
                    Reason::POSTOFFICE_SERVICE_HELLOFAIL_ECONOMY_COMMON_PACKET_VERSION_MISMATCH
                } else if !check_world_config(&self.cfg.worlds, req.wid, req.ip_address, req.port_no) {
                    Reason::POSTOFFICE_SERVICE_HELLOFAIL_WORLD_CONFIG_MISMATCH
                } else {
                    Reason::POSTOFFICE_SERVICE_NO_ERROR
                };
                (reason, req.wid)
            }
        };
        if reason != Reason::POSTOFFICE_SERVICE_NO_ERROR {
            error!(
                "[world-packet], hello failure, wid:{wid}, failReason:{}",
                reason.0
            );
            cx.send(
                session,
                &PostOfficeServiceHelloFail {
                    fail_reason: reason.0,
                },
            )?;
            return Err(HandlerError::Refused(reason.0));
        }
        let owner = Self::owner_of(cx, wid);
        self.route(cx, owner, Msg::AddWorldChannel { wid, session });
        Ok(())
    }

    /// PDB: `WorldChannelManager::AddWorldChannel`, on `owner_of(wid)`.
    pub(crate) fn add_world_channel(&mut self, cx: &mut PoCx<'_>, wid: u16, session: SessionId) {
        let fail_reason = match self.world_channels.get(&wid).copied() {
            Some(old) if old == session => Reason::POSTOFFICE_SERVICE_NO_ERROR,
            Some(old) => {
                error!("[world-packet], world channel duplication; kick old world channel, wid:{wid}");
                self.world_channels.remove(&wid);
                self.close_session(cx, old);
                Reason::POSTOFFICE_SERVICE_HELLOFAIL_DUPLICATED_CONNECTION
            }
            None => {
                self.world_channels.insert(wid, session);
                Reason::POSTOFFICE_SERVICE_NO_ERROR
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
            info!("[world-packet], hello success, wid:{wid}");
            self.send_to(cx, session, &PostOfficeServiceHelloOk {});
        } else {
            error!("[world-packet], hello failure, wid:{wid}, failReason:{fail_reason}");
            self.send_to(cx, session, &PostOfficeServiceHelloFail { fail_reason });
            cx.close(session, contract::CloseMode::Graceful);
        }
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

    /// PDB: `HandlePostOfficeService_RetrieveCharacterInfoReq` (0x1fdd0).
    fn handle_post_office_service_retrieve_character_info_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        request_wid: u16,
        body: &[u8],
    ) {
        let (game_tid, reason) =
            match PostOfficeServiceRetrieveCharacterInfoReq::decode(&mut Reader::new(body)) {
                Err(_) => {
                    error!("[world-packet], failed to decompose packet");
                    (0, Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR)
                }
                Ok(req)
                    if req.game_tid == 0 || req.target_wid == 0 || req.target_character_name.is_empty() =>
                {
                    (
                        req.game_tid,
                        Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER,
                    )
                }
                Ok(req) if request_wid == req.target_wid => (
                    req.game_tid,
                    Reason::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_SAME_WORLD,
                ),
                Ok(req) => {
                    let request = RelayRequest {
                        session,
                        request_wid,
                        game_tid: req.game_tid,
                        target_wid: req.target_wid,
                        kind: RelayRequestKind::RetrieveCharacterInfo {
                            target_character_name: CharacterName::new(req.target_character_name.units()),
                        },
                    };
                    let owner = Self::owner_of(cx, req.target_wid);
                    self.route(cx, owner, Msg::RelayRequest(request));
                    return;
                }
            };
        error!(
            "[world-packet], retrieve character info failure, gameTid:0x{game_tid:X}, failReason:{}",
            reason.0
        );
        self.send_to(
            cx,
            session,
            &PostOfficeServiceRetrieveCharacterInfoFail {
                game_tid,
                fail_reason: reason.0,
            },
        );
    }

    /// PDB: `HandlePostOfficeService_CheckPostCapacityReq` (0x20250).
    fn handle_post_office_service_check_post_capacity_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        request_wid: u16,
        body: &[u8],
    ) {
        let (game_tid, reason) = match PostOfficeServiceCheckPostCapacityReq::decode(&mut Reader::new(body)) {
            Err(_) => {
                error!("[world-packet], failed to decompose packet");
                (0, Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR)
            }
            Ok(req) if req.game_tid == 0 || req.target_wid == 0 || req.target_pc_id == 0 => (
                req.game_tid,
                Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER,
            ),
            Ok(req) if request_wid == req.target_wid => (
                req.game_tid,
                Reason::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_SAME_WORLD,
            ),
            Ok(req) => {
                let request = RelayRequest {
                    session,
                    request_wid,
                    game_tid: req.game_tid,
                    target_wid: req.target_wid,
                    kind: RelayRequestKind::CheckPostCapacity {
                        target_pc_id: req.target_pc_id,
                    },
                };
                let owner = Self::owner_of(cx, req.target_wid);
                self.route(cx, owner, Msg::RelayRequest(request));
                return;
            }
        };
        error!(
            "[world-packet], check post capacity failure, gameTid:0x{game_tid:X}, failReason:{}",
            reason.0
        );
        self.send_to(
            cx,
            session,
            &PostOfficeServiceCheckPostCapacityFail {
                game_tid,
                fail_reason: reason.0,
            },
        );
    }

    /// The register handler of both ports, after the fragments are joined.
    ///
    /// PDB: `HandlePostOfficeService_RegisterPostReq` (0x20720), `HandlePostOffice_RegisterPostReq`.
    pub(crate) fn handle_register_post_req(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        source: PostSource,
        tid: u64,
        parsed: Result<Box<PostInfo>, RegisterPostError>,
    ) {
        let origin = PostOrigin { session, source, tid };
        match parsed {
            // The C++ calls `usp_RegisterPost` here and waits. The reply goes out in `register_post_done`.
            Ok(post) => cx.job(Job::RegisterPost { origin, post }),
            Err(e) => {
                error!("[register-post], register post failure, tid:0x{tid:X}, error:{e:?}");
                self.send_register_post_fail(cx, origin, register_post_fail_reason(source, e));
            }
        }
    }

    fn send_register_post_fail(&self, cx: &mut PoCx<'_>, origin: PostOrigin, fail_reason: u16) {
        let PostOrigin { session, source, tid } = origin;
        match source {
            PostSource::Agent => {
                self.send_to(
                    cx,
                    session,
                    &PostOfficeRegisterPostFail {
                        tid,
                        post_id: 0,
                        fail_reason,
                    },
                );
            }
            PostSource::World => self.send_to(
                cx,
                session,
                &PostOfficeServiceRegisterPostFail { tid, fail_reason },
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
        let post_id = match result {
            Ok(post_id) => post_id,
            Err(db_ret_value) => {
                error!("[register-post], failed to register post, dbRetValue:{db_ret_value}, tid:0x{tid:X}");
                let duplicated = db_ret_value == DB_RET_DUPLICATED_INVOICE_ID;
                let reason = match (source, duplicated) {
                    (PostSource::Agent, true) => {
                        AgentReason::POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID.0
                    }
                    (PostSource::Agent, false) => AgentReason::POSTOFFICE_DB_ERROR.0,
                    (PostSource::World, true) => {
                        Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_DUPLICATED_INVOICE_ID.0
                    }
                    (PostSource::World, false) => Reason::POSTOFFICE_SERVICE_DB_ERROR.0,
                };
                self.send_register_post_fail(cx, origin, reason);
                return;
            }
        };
        post.post_id = post_id;
        match source {
            PostSource::Agent => self.send_to(cx, session, &PostOfficeRegisterPostOk { tid, post_id }),
            PostSource::World => self.send_to(cx, session, &PostOfficeServiceRegisterPostOk { tid, post_id }),
        }
        let owner = Self::owner_of(cx, post.recipient_wid);
        self.route(cx, owner, Msg::DeliverNewPost { post });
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
                E::Decompose => Reason::POSTOFFICE_SERVICE_SYSTEM_ERROR,
                E::PostData => Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_POST_DATA,
                E::ItemCount | E::Item(1) => {
                    Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_ITEM_DATA
                }
                E::Item(2) => Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_MONEY_ITEM_DATA,
                E::Item(3) => Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_DEFAULT_ITEM_DATA,
                E::Item(4) => Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_CUSTOM_ITEM_DATA,
                E::Item(5) => Reason::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_NO_SUCH_ITEM_TYPE,
                E::Item(_) => Reason::POSTOFFICE_SERVICE_UNKNOWN_ERROR,
            }
            .0
        }
    }
}
