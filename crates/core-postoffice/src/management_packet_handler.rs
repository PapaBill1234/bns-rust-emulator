//! The management port. C++ source: `ManagementSessionHandler.cpp`,
//! `ManagementPacketHandler.cpp`, `PostOfficeManagementPacketHandlerList.cpp`.
//!
//! The packets are text packets (see `economy::text_packet`). The reply is
//! the command name, a space and a text.

use std::fmt::Write as _;

use contract::{Address, SessionId, ShardId};
use economy::text_packet::{compose_text, decompose_text, parse_i64, text_units, tokens};
use tracing::{debug, error, info};

use crate::error::HandlerError;
use crate::post_context::PostInfo;
use crate::post_office_daemon::{
    ManagementCommand, ManagementRequest, Msg, PoCx, PostOfficeDaemon, log_send,
};
use crate::post_office_db::{DbRetValue, Job};

const HELLO: &str = "Hello";
const RESET_POST_STATUS: &str = "ResetPostStatus";
const LOAD_RETRY_READY_SINGLE_POST: &str = "LoadRetryReadySinglePost";
const RESET_ALL_POST_STATUS: &str = "ResetAllPostStatus";
const LOAD_RETRY_READY_POST_LIST: &str = "LoadRetryReadyPostList";

impl ManagementCommand {
    const fn name(self) -> &'static str {
        match self {
            Self::ResetPostStatus => RESET_POST_STATUS,
            Self::LoadRetryReadySinglePost => LOAD_RETRY_READY_SINGLE_POST,
        }
    }

    /// The text of the notice log after the reply. `ok` = the success reply.
    const fn ack_text(self, ok: bool) -> &'static str {
        match (self, ok) {
            (Self::ResetPostStatus, true) => "sent post status update success ack [retry ready status]",
            (Self::ResetPostStatus, false) => "sent post status update failure ack [retry ready status]",
            (Self::LoadRetryReadySinglePost, true) => "sent retry ready single post load success ack",
            (Self::LoadRetryReadySinglePost, false) => "sent retry ready single post load failure ack",
        }
    }

    /// The C++ handler name.
    const fn handler(self) -> &'static str {
        match self {
            Self::ResetPostStatus => "HandlePostOfficeManagementResetPostStatusReq",
            Self::LoadRetryReadySinglePost => "HandlePostOfficeManagementLoadRetryReadySinglePostReq",
        }
    }
}

impl PostOfficeDaemon {
    /// Sends `"<command> <text>"`. PDB: `TextPacket::ComposeText("ss", ...)`.
    ///
    // PARITY: the C++ sends back the command token of the request. The port sends the
    // name from the command list, so the letter case can differ.
    fn reply_text(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        command: &str,
        args: std::fmt::Arguments<'_>,
    ) {
        let mut text = std::mem::take(&mut self.text);
        text.clear();
        let _ = if command.is_empty() {
            write!(text, "{args}")
        } else {
            write!(text, "{command} {args}")
        };
        let trimmed = text.trim_end_matches(' ');
        if let Some(units) = text_units(trimmed) {
            if session.shard() == cx.shard.id {
                log_send(cx.out.send_with(session, units, |w| compose_text(w, trimmed)));
            } else {
                let body = trimmed.encode_utf16().flat_map(u16::to_le_bytes).collect();
                cx.post(
                    Address::SessionOwner(session),
                    Msg::Forward {
                        session,
                        cmd: units,
                        body,
                    },
                );
            }
        }
        self.text = text;
    }

    /// PDB: `ManagementSessionHandler::PacketHandler` (PostOfficeDaemon 0x10d00). A text that does
    /// not decompose and an unknown command get a reply, then the session closes (`return false`).
    pub(crate) fn management_packet_handler(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        units: u16,
        body: &[u8],
    ) -> Result<(), HandlerError> {
        let mut text = String::new();
        let decomposed = decompose_text(units, body, &mut text);
        let mut args = tokens(&text);
        let Some(command) = args.next().filter(|_| decomposed) else {
            error!("[management-session], failed to decompose command, session:{session}");
            self.reply_text(cx, session, "", format_args!("failed to decompose command"));
            return Err(HandlerError::Text);
        };
        let is = |name: &str| command.eq_ignore_ascii_case(name);
        if is(HELLO) {
            // PDB: `HandlePostOfficeManagementHelloReq` (PostOfficeDaemon 0x97d0).
            debug!("[management-packet], HandlePostOfficeManagementHelloReq; <BEGIN PACKET HANDLER>");
            self.reply_text(cx, session, "Hello,", format_args!("How are you?"));
            info!("[management-packet], sent hello success ask");
            debug!("[management-packet], HandlePostOfficeManagementHelloReq; <END PACKET HANDLER>");
        } else if is(RESET_POST_STATUS) {
            self.handle_post_command(cx, session, ManagementCommand::ResetPostStatus, args);
        } else if is(LOAD_RETRY_READY_SINGLE_POST) {
            self.handle_post_command(cx, session, ManagementCommand::LoadRetryReadySinglePost, args);
        } else if is(RESET_ALL_POST_STATUS) {
            // PDB: `HandlePostOfficeManagementResetAllPostStatusReq` (PostOfficeDaemon 0xa3d0).
            debug!("[management-packet], HandlePostOfficeManagementResetAllPostStatusReq; decomposed packet");
            cx.job(Job::ResetAllDeliveryFailurePost { session });
        } else if is(LOAD_RETRY_READY_POST_LIST) {
            // PDB: `HandlePostOfficeManagementLoadRetryReadyPostListReq` (PostOfficeDaemon 0xa750).
            debug!(
                "[management-packet], HandlePostOfficeManagementLoadRetryReadyPostListReq; decomposed packet"
            );
            cx.job(Job::LoadRetryReadyPostList { session });
        } else {
            // The Ok and Fail names of the list have no handler either.
            error!(
                "[management-session], invalid packet command of management session, command:{command}, session:{session}"
            );
            let command = command.to_owned();
            self.reply_text(cx, session, &command, format_args!("invalid packet command"));
            return Err(HandlerError::InvalidCommand(units));
        }
        Ok(())
    }

    /// PDB: `HandlePostOfficeManagementResetPostStatusReq` (PostOfficeDaemon 0x9950).
    /// PDB: `HandlePostOfficeManagementLoadRetryReadySinglePostReq` (PostOfficeDaemon 0x9e90).
    /// The format is `"sqqq"`.
    fn handle_post_command<'a>(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        command: ManagementCommand,
        mut args: impl Iterator<Item = &'a str>,
    ) {
        let handler = command.handler();
        debug!("[management-packet], {handler}; <BEGIN PACKET HANDLER>");
        let mut next = || args.next().and_then(parse_i64);
        let (Some(post_id), Some(invoice_id), Some(recipient_pc_id)) = (next(), next(), next()) else {
            error!("[management-packet], {handler}; failed to decompose packet");
            self.reply_text(
                cx,
                session,
                command.name(),
                format_args!("failed to decompose packet"),
            );
            info!("[management-packet], {}", command.ack_text(false));
            debug!("[management-packet], {handler}; <END PACKET HANDLER>");
            return;
        };
        debug!(
            "[management-packet], {handler}; decomposed packet, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
        );
        if post_id <= 0 || recipient_pc_id <= 0 {
            error!(
                "[management-packet], {handler}; invalid parameter, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
            );
            self.reply_text(
                cx,
                session,
                command.name(),
                format_args!(
                    "invalid parameter, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
                ),
            );
            info!("[management-packet], {}", command.ack_text(false));
            debug!("[management-packet], {handler}; <END PACKET HANDLER>");
            return;
        }
        // LIFT: the database call is a job. The END log comes when the job starts.
        debug!("[management-packet], {handler}; <END PACKET HANDLER>");
        let request = ManagementRequest {
            session,
            command,
            post_id,
            invoice_id,
            recipient_pc_id,
        };
        self.route(cx, ShardId(0), Msg::ManagementCheck(request));
    }

    /// Looks for the post context on this shard, then gives the request to the next shard.
    /// The last shard starts the database job.
    ///
    // LIFT: the C++ reads one global `PostContextManager`. The port asks each shard in turn.
    pub(crate) fn management_check(&mut self, cx: &mut PoCx<'_>, request: ManagementRequest) {
        let post_id = request.post_id;
        if self.posts.contains(post_id) {
            error!(
                "[management-packet], {}; post context is exists on memory, postId:0x{post_id:X}",
                request.command.handler()
            );
            self.reply_text(
                cx,
                request.session,
                request.command.name(),
                format_args!("post context is exists on memory, postId:0x{post_id:X}"),
            );
            info!("[management-packet], {}", request.command.ack_text(false));
            return;
        }
        let next = cx.shard.id.0 + 1;
        if next < cx.shard.count {
            cx.post(Address::Shard(ShardId(next)), Msg::ManagementCheck(request));
            return;
        }
        match request.command {
            ManagementCommand::ResetPostStatus => cx.job(Job::UpdateStatusToRetryReady { request }),
            ManagementCommand::LoadRetryReadySinglePost => cx.job(Job::LoadRetryReadySinglePost { request }),
        }
    }

    /// The tail of `ResetPostStatus` after `UpdateStatusToRetryReady`.
    pub(crate) fn retry_ready_updated(
        &mut self,
        cx: &mut PoCx<'_>,
        request: ManagementRequest,
        result: Result<(), DbRetValue>,
    ) {
        let ManagementRequest {
            session,
            post_id,
            invoice_id,
            recipient_pc_id,
            ..
        } = request;
        match result {
            Ok(()) => self.reply_text(
                cx,
                session,
                RESET_POST_STATUS,
                format_args!("succeeded to update post status [retry ready status], postId:0x{post_id:X}"),
            ),
            Err(v) => {
                error!(
                    "[management-packet], failed to update post status [retry ready status], dbRetValue:{v}, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
                );
                self.reply_text(
                    cx,
                    session,
                    RESET_POST_STATUS,
                    format_args!(
                        "failed to update post status [retry ready status], dbRetValue:{v}, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
                    ),
                );
            }
        }
        info!(
            "[management-packet], {}",
            ManagementCommand::ResetPostStatus.ack_text(result.is_ok())
        );
    }

    /// The tail of `LoadRetryReadySinglePost` after the database call.
    pub(crate) fn retry_ready_single_post_loaded(
        &mut self,
        cx: &mut PoCx<'_>,
        request: ManagementRequest,
        result: Result<Box<PostInfo>, DbRetValue>,
    ) {
        let ManagementRequest {
            session,
            post_id,
            invoice_id,
            recipient_pc_id,
            ..
        } = request;
        // The C++ call fails when the world has no unsent list. The list is there for each world of the config.
        let result = result.and_then(|post| {
            if self.world_configs.contains(post.recipient_wid) {
                Ok(post)
            } else {
                Err(0)
            }
        });
        let ok = result.is_ok();
        match result {
            Ok(post) => {
                let owner = Self::owner_of(cx, post.recipient_wid);
                self.route(cx, owner, Msg::AddLoadedPost { post });
                self.reply_text(
                    cx,
                    session,
                    LOAD_RETRY_READY_SINGLE_POST,
                    format_args!("succeeded to load retry ready single post, postId:0x{post_id:X}"),
                );
            }
            Err(v) => {
                error!(
                    "[management-packet], failed to load retry ready single post, dbRetValue:{v}, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
                );
                self.reply_text(
                    cx,
                    session,
                    LOAD_RETRY_READY_SINGLE_POST,
                    format_args!(
                        "failed to load retry ready single post, dbRetValue:{v}, postId:0x{post_id:X}, invoiceId:0x{invoice_id:X}, recipientPcId:0x{recipient_pc_id:X}"
                    ),
                );
            }
        }
        info!(
            "[management-packet], {}",
            ManagementCommand::LoadRetryReadySinglePost.ack_text(ok)
        );
    }

    /// The tail of `HandlePostOfficeManagementLoadRetryReadyPostListReq` after the database call.
    pub(crate) fn retry_ready_post_list_loaded(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        result: Result<Vec<PostInfo>, DbRetValue>,
    ) {
        match result {
            Ok(posts) => {
                for post in posts {
                    let owner = Self::owner_of(cx, post.recipient_wid);
                    self.route(cx, owner, Msg::AddLoadedPost { post: Box::new(post) });
                }
                self.reply_text(
                    cx,
                    session,
                    LOAD_RETRY_READY_POST_LIST,
                    format_args!("succeeded to load retry ready post list"),
                );
            }
            Err(v) => {
                error!("[management-packet], failed to load retry ready post list, dbRetValue:{v}");
                self.reply_text(
                    cx,
                    session,
                    LOAD_RETRY_READY_POST_LIST,
                    format_args!("failed to load retry ready post list, dbRetValue:{v}"),
                );
                info!("[management-packet], sent retry ready post list load failure ack");
                return;
            }
        }
        info!("[management-packet], sent retry ready post list load success ack");
    }

    /// The tail of `HandlePostOfficeManagementResetAllPostStatusReq` after `ResetAllDeliveryFailurePost`.
    pub(crate) fn all_delivery_failure_reset(
        &mut self,
        cx: &mut PoCx<'_>,
        session: SessionId,
        result: Result<(), DbRetValue>,
    ) {
        match result {
            Ok(()) => self.reply_text(
                cx,
                session,
                RESET_ALL_POST_STATUS,
                format_args!("succeeded to reset all delivery failure post [retry ready status]"),
            ),
            Err(v) => {
                error!(
                    "[management-packet], failed to reset all delivery failure post [retry ready status], dbRetValue:{v}"
                );
                self.reply_text(
                    cx,
                    session,
                    RESET_ALL_POST_STATUS,
                    format_args!(
                        "failed to reset all delivery failure post [retry ready status], dbRetValue:{v}"
                    ),
                );
                info!(
                    "[management-packet], sent all delivery failure post reset failure ack [retry ready status]"
                );
                return;
            }
        }
        info!("[management-packet], sent all delivery failure post reset success ack [retry ready status]");
    }
}
