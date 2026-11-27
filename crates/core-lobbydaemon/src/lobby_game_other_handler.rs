//! PDB: the `HandleLobbyGame_*` handlers of `LobbyGamePacketHandler.cpp` that end after `Select_index_pcid` with
//! an NP request, a log or a job that has no Rust body: the NP presence kick request, the set app data notify, the
//! friend message notify and the two jumping character state requests.
//!
//! LIFT: the decode runs on the shard of the gamed session. The step after `Select_index_pcid` runs on the shard of
//! the pc-id ([`LobbyDaemon::other_pcid_run`]).

use bloodlib::string_util::{Id128, unicode_to_multibyte};
use contract::{Cx, Reader};
use proto::fragment::repeat_count;
use proto::lobby_game::{LobbyGameFailReason as R, LobbyGameNpPresenceKickNotify};

use crate::cli_session::{CliSession, LobbyError};
use crate::gamed_channel::GamedChannel;
use crate::lobby_db_call::DbOutcome;
use crate::lobby_game_account_data_handler::AccountDataReq;
use crate::lobby_game_data_handler::GamedDbReply;
use crate::lobby_game_job_handler::Fields;
use crate::logout_in_game_world_job::hex;
use crate::np_service_channel::{FriendMessageField, NpLink, NpRequestBody, NpSend, SRV_PRES_SET_APP_DATA};
use crate::{Job, LobbyDaemon, Msg};

/// LIFT: the work of the handlers of this module after `Select_index_pcid`, as an owned value. It can go to another
/// shard. No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OtherPcidReq {
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_NPPresenceKickReq` (0x88f30).
    NpPresenceKick {
        /// The gamed. The notify goes to it.
        channel: GamedChannel,
        /// PDB: `targetApp`.
        target_app: i8,
        /// PDB: `force`.
        force: i8,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_SetAppDataNotify` (0x907e0).
    SetAppData {
        /// PDB: `fields`, `fieldCount`.
        fields: Vec<FriendMessageField>,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_FriendMessageNotify` (0x90f70).
    FriendMessage {
        /// PDB: `messageName`.
        message_name: String,
        /// PDB: `contents`.
        contents: Vec<FriendMessageField>,
    },
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_UpgradeJumpingCharacterStateWithCreationQuotaReq`
    /// (0x8ffc0) and `HandleLobbyGame_UpdateJumpingCharacterStateReq` (0x903d0).
    Jumping(JumpingReq),
    /// PDB: the step after `Select_index_pcid` in `HandleLobbyGame_UpdateAccountDataReq` (0x8c660). See
    /// `lobby_game_account_data_handler`.
    AccountData(Box<AccountDataReq>),
}

impl OtherPcidReq {
    /// LIFT: the "no such cli-session" branch of each handler. No PDB name.
    pub(crate) fn no_session(&self, cx: &mut Cx<'_, Msg, Job>, wid: i16, pcid: u64) {
        match self {
            Self::NpPresenceKick { .. } => tracing::error!(
                pcdbid = hex(pcid),
                "[gamed], handle np presence kick req fail; cli-session not found"
            ),
            Self::SetAppData { .. } => tracing::error!(
                channel_id = wid,
                pcid = hex(pcid),
                "[gamed], handle set-app-data notify fail; cli-session not found"
            ),
            Self::FriendMessage { message_name, .. } => tracing::error!(
                channel_id = wid,
                pcid = hex(pcid),
                message_name,
                "[gamed], handle friend-message notify fail; cli-session not found"
            ),
            Self::Jumping(req) => req.no_session(cx),
            Self::AccountData(req) => req.no_session(cx),
        }
    }
}

/// PDB: `UpgradeJumpingCharacterStateReqParam` with the cli key of the two jumping handlers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpingReq {
    /// PDB: `gamed`. The reply goes to it.
    pub channel: GamedChannel,
    /// PDB: `gamedTid`.
    pub gamed_tid: u64,
    /// PDB: `pcId`.
    pub pcid: u64,
    /// PDB: `clikey` (a local of the handler).
    pub clikey: u64,
    /// PDB: `consumeCreationQuota`. True for the upgrade handler (0x8ffc0), false for the update handler (0x903d0).
    pub consume_creation_quota: bool,
}

impl JumpingReq {
    /// LIFT: the log text of the handler. No PDB name.
    const fn text(&self, upgrade: &'static str, update: &'static str) -> &'static str {
        if self.consume_creation_quota {
            upgrade
        } else {
            update
        }
    }

    /// LIFT: the log of the branches that have only the request fields. No PDB name.
    fn log_error(&self, msg: &'static str) {
        tracing::error!(
            wid = self.channel.wid,
            game_tid = hex(self.gamed_tid),
            pcid = hex(self.pcid),
            "{msg}"
        );
    }

    /// PDB: `GamedChannel::SendUpgradeJumpingCharacterStateWithCreationQuotaFail` or
    /// `GamedChannel::SendUpdateJumpingCharacterStateFail`, as the handler gives.
    fn send_fail(&self, cx: &mut Cx<'_, Msg, Job>, reason: R) {
        if self.consume_creation_quota {
            self.channel
                .send_upgrade_jumping_character_state_with_creation_quota_fail(cx, self.gamed_tid, reason);
        } else {
            self.channel
                .send_update_jumping_character_state_fail(cx, self.gamed_tid, reason);
        }
    }

    /// PDB: the "no such cli-session" branch of the two jumping handlers.
    fn no_session(&self, cx: &mut Cx<'_, Msg, Job>) {
        self.log_error(self.text(
            "[gamed], handle upgrade-jumping-character-state req fail; no such cli-session",
            "[gamed], handle update-jumping-character-state req fail; no such cli-session",
        ));
        self.send_fail(cx, R::LOBBYGAME_NO_SUCH_SESSION);
    }

    /// PDB: the part of the two jumping handlers after `Select_index_pcid`.
    ///
    /// LIFT: the C++ branch "start job fail" (reason 2) runs when `LobbyJobManager::Register` gets a null job (the
    /// job pool is empty). Rust has no job pool, so the branch has no Rust form.
    ///
    /// ❓ `UpgradeJumpingCharacterStateJob` (init 0x2d580, work 0x2d550, `upgradeJumpingCharacterState` 0x2d9c0) is
    /// `LIFT_STUB` in the lift. Only IDA can give the body. So the Rust code writes the "ok" log and starts no job.
    /// The gamed gets no reply.
    fn run(&self, cx: &mut Cx<'_, Msg, Job>, cs: &CliSession) {
        if cs.clikey != self.clikey {
            tracing::error!(
                found_cli_key = hex(cs.clikey),
                wid = self.channel.wid,
                game_tid = hex(self.gamed_tid),
                pcid = hex(self.pcid),
                "{}",
                self.text(
                    "[gamed], handle upgrade-jumping-character-state req fail; cli-key mismatch",
                    "[gamed], handle update-jumping-character-state req fail; cli-key mismatch",
                )
            );
            self.send_fail(cx, R::LOBBYGAME_NO_SUCH_SESSION);
            return;
        }
        tracing::debug!(
            wid = self.channel.wid,
            game_tid = hex(self.gamed_tid),
            pcid = hex(self.pcid),
            "{}",
            self.text(
                "[gamed], handle upgrade-jumping-character-state req ok",
                "[gamed], handle update-jumping-character-state req ok",
            )
        );
    }
}

/// LIFT: the step of the friend message notify after `LobbyDB::UpdateCharacterLevel`. The fields are the log
/// fields. No PDB name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateLevelReq {
    /// PDB: `wid` (the channel id).
    pub channel_id: i16,
    /// PDB: `pcid`.
    pub pcid: u64,
    /// PDB: `level`.
    pub level: i16,
    /// PDB: `value`.
    pub value: String,
    /// PDB: `name`.
    pub message_name: String,
}

impl UpdateLevelReq {
    /// PDB: the "failed to update level" log of `HandleLobbyGame_FriendMessageNotify` (0x90f70).
    ///
    /// ❓ The port has no `LobbyErrorDesc` table. The log gives the number.
    fn log_fail(&self, error: LobbyError) {
        tracing::error!(
            error = error.0,
            value = self.value,
            channel_id = self.channel_id,
            pcid = hex(self.pcid),
            message_name = self.message_name,
            "[gamed], handle friend-message notify exception; update character level fail; failed to update level"
        );
    }
}

/// LIFT: `RepeatPacketDecomposer::PushRepeatCount`. The handlers keep the count in a 16-bit value.
// ❓ The C++ result when the read of the count fails is not known. The port uses 0, as in
// `account_inventory_lobby_packet_handler`.
pub(crate) fn push_repeat_count(r: &mut Reader<'_>) -> i16 {
    repeat_count(r).map_or(0, u16::cast_signed)
}

/// PDB: `Packet::Decompose(PacketDecomposer*, Packet::VarStr*)` (LobbyDaemon 0xde970). Gives the length field and
/// the text units. `None` is the result 0.
///
/// LIFT: the C++ keeps the byte size (2 * length) in a 16-bit value and refuses a negative size. So a length of
/// -32768 to -16385 can pass with a size of 0 to 32766 bytes.
pub fn var_str(r: &mut Reader<'_>) -> Option<(i16, Vec<u16>)> {
    let len = r.i16().ok()?;
    let size = usize::try_from(len.wrapping_mul(2)).ok()?;
    let bytes = r.take(size).ok()?;
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    Some((len, units))
}

/// PDB: `wcsncpy(dst, str, len)`: the text up to the first zero.
fn wide_text(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// PDB: `String::UnicodeToMultibyte(key, len + 1, str)`: the key with each character that is not ASCII as `?`.
fn key_text(units: &[u16]) -> String {
    let mut dst = vec![0; units.len() + 1];
    let n = unicode_to_multibyte(&mut dst, units);
    String::from_utf8_lossy(&dst[..n.saturating_sub(1)]).into_owned()
}

/// PDB: `_wtoi`: optional white space, an optional sign, then decimal digits.
///
/// ❓ The CRT result for a value out of the `int` range is not known from the lift. The port saturates.
#[must_use]
pub fn wtoi(text: &str) -> i32 {
    let t = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let (negative, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let mut v: i64 = 0;
    for d in digits.bytes().take_while(u8::is_ascii_digit) {
        v = (v * 10 + i64::from(d - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let v = if negative { -v } else { v };
    i32::try_from(v.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or_default()
}

/// PDB: `static_cast<short>(int)`: the low 16 bits.
const fn low_short(v: i32) -> i16 {
    let b = v.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// LIFT: the result of the field loop of the set app data and friend message handlers. No PDB name.
enum FieldsFail {
    /// PDB: "decompose key fail" or "decompose app-data-key fail".
    Key(i32),
    /// PDB: "decompose value fail" or "decompose app-data-value fail".
    Value(i32),
    /// PDB: "invalid key length".
    KeyLength(i32, i16),
    /// PDB: "invalid value length".
    ValueLength(i32, i16),
}

/// PDB: the field loop of `HandleLobbyGame_SetAppDataNotify` (0x907e0) and `HandleLobbyGame_FriendMessageNotify`
/// (0x90f70): `count` pairs of a key and a value.
fn decode_fields(r: &mut Reader<'_>, count: i16) -> Result<Vec<FriendMessageField>, FieldsFail> {
    let mut fields = Vec::new();
    for i in 0..i32::from(count) {
        let Some((key_len, key)) = var_str(r) else {
            return Err(FieldsFail::Key(i));
        };
        let Some((value_len, value)) = var_str(r) else {
            return Err(FieldsFail::Value(i));
        };
        if key_len <= 0 {
            return Err(FieldsFail::KeyLength(i, key_len));
        }
        if value_len < 0 {
            return Err(FieldsFail::ValueLength(i, value_len));
        }
        fields.push(FriendMessageField {
            key: key_text(&key),
            value: wide_text(&value),
        });
    }
    Ok(fields)
}

impl LobbyDaemon {
    /// PDB: `HandleLobbyGame_NPPresenceKickReq` (LobbyDaemon 0x88f30). The result is always true.
    pub(crate) fn handle_lobby_game_np_presence_kick_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let mut f = Fields::new(body);
        let pcdbid = f.q();
        let target_app = f.get(Reader::i8);
        let force = f.get(Reader::i8);
        if !f.ok {
            tracing::error!("[gamed], handle np presence kick req fail; decompose fail");
            return true;
        }
        let req = OtherPcidReq::NpPresenceKick {
            channel: ch,
            target_app,
            force,
        };
        self.gamed_pcid_route(cx, ch.wid, pcdbid, 1, req.into());
        true
    }

    /// PDB: `HandleLobbyGame_UpgradeJumpingCharacterStateWithCreationQuotaReq` (LobbyDaemon 0x8ffc0). The result
    /// is always true.
    pub(crate) fn handle_lobby_game_upgrade_jumping_character_state_with_creation_quota_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.jumping_req(cx, ch, body, true)
    }

    /// PDB: `HandleLobbyGame_UpdateJumpingCharacterStateReq` (LobbyDaemon 0x903d0). The result is always true.
    pub(crate) fn handle_lobby_game_update_jumping_character_state_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        self.jumping_req(cx, ch, body, false)
    }

    /// LIFT: the shared body of the two jumping handlers. The two C++ bodies are the same except for the log text,
    /// the fail send and `consumeCreationQuota`. No PDB name.
    fn jumping_req(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
        consume: bool,
    ) -> bool {
        let mut f = Fields::new(body);
        let req = JumpingReq {
            channel: ch,
            gamed_tid: f.q(),
            pcid: f.q(),
            clikey: f.q(),
            consume_creation_quota: consume,
        };
        if !f.ok {
            req.log_error(req.text(
                "[gamed], handle upgrade-jumping-character-state req fail; decompose fail",
                "[gamed], handle update-jumping-character-state req fail; decompose fail",
            ));
            return true;
        }
        let (wid, pcid) = (ch.wid, req.pcid);
        self.gamed_pcid_route(cx, wid, pcid, 1, OtherPcidReq::Jumping(req).into());
        true
    }

    /// PDB: `HandleLobbyGame_SetAppDataNotify` (LobbyDaemon 0x907e0). The result is always true.
    pub(crate) fn handle_lobby_game_set_app_data_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let channel_id = ch.wid;
        let mut r = Reader::new(body);
        let Ok(pcid) = r.u64() else {
            tracing::error!(
                channel_id,
                pcid = hex(0),
                "[gamed], handle set-app-data notify fail; decompose pc-id fail"
            );
            return true;
        };
        if !self.gamed_seam.enable_friend_message_notification {
            tracing::error!(
                channel_id,
                pcid = hex(pcid),
                "[gamed], handle set-app-data-notify fail; configuration disabled"
            );
            return true;
        }
        let count = push_repeat_count(&mut r);
        let fields = match decode_fields(&mut r, count) {
            Ok(fields) => fields,
            Err(fail) => {
                let pcid = hex(pcid);
                match fail {
                    FieldsFail::Key(key_index) => tracing::error!(
                        key_index,
                        channel_id,
                        pcid,
                        "[gamed], handle set-app-data notify fail; decompose app-data-key fail"
                    ),
                    FieldsFail::Value(value_index) => tracing::error!(
                        value_index,
                        channel_id,
                        pcid,
                        "[gamed], handle set-app-data notify fail; decompose app-data-value fail"
                    ),
                    FieldsFail::KeyLength(key_index, key_length) => tracing::error!(
                        key_index,
                        key_length,
                        channel_id,
                        pcid,
                        "[gamed], handle set-app-data notify fail; invalid key length"
                    ),
                    FieldsFail::ValueLength(value_index, value_length) => tracing::error!(
                        value_index,
                        value_length,
                        channel_id,
                        pcid,
                        "[gamed], handle set-app-data notify fail; invalid value length"
                    ),
                }
                return true;
            }
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, OtherPcidReq::SetAppData { fields }.into());
        true
    }

    /// PDB: `HandleLobbyGame_FriendMessageNotify` (LobbyDaemon 0x90f70). The result is always true.
    ///
    /// PARITY: a negative repeat count gives no field. The C++ gives the negative count to the NP message.
    pub(crate) fn handle_lobby_game_friend_message_notify(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        ch: GamedChannel,
        body: &[u8],
    ) -> bool {
        let channel_id = ch.wid;
        let mut r = Reader::new(body);
        let Ok(pcid) = r.u64() else {
            tracing::error!(
                channel_id,
                pcid = hex(0),
                message_name = "N/A",
                "[gamed], handle friend-message notify fail; decompose pc-id fail"
            );
            return true;
        };
        let pcid_x = hex(pcid);
        if !self.gamed_seam.enable_friend_message_notification {
            tracing::error!(
                channel_id,
                pcid = pcid_x,
                message_name = "N/A",
                "[gamed], handle friend-message notify fail; configuration disabled"
            );
            return true;
        }
        let Some((name_len, name)) = var_str(&mut r) else {
            tracing::error!(
                channel_id,
                pcid = pcid_x,
                message_name = "N/A",
                "[gamed], handle friend-message notify fail; decompose message-name fail"
            );
            return true;
        };
        if name_len <= 0 {
            tracing::error!(
                length = name_len,
                channel_id,
                pcid = pcid_x,
                message_name = "N/A",
                "[gamed], handle friend-message notify fail; invalid message-name length"
            );
            return true;
        }
        let message_name = wide_text(&name);
        let count = push_repeat_count(&mut r);
        let contents = match decode_fields(&mut r, count) {
            Ok(contents) => contents,
            Err(fail) => {
                let name = message_name.as_str();
                match fail {
                    FieldsFail::Key(key_index) => tracing::error!(
                        key_index,
                        channel_id,
                        pcid = pcid_x,
                        message_name = name,
                        "[gamed], handle friend-message notify fail; decompose key fail"
                    ),
                    FieldsFail::Value(value_index) => tracing::error!(
                        value_index,
                        channel_id,
                        pcid = pcid_x,
                        message_name = name,
                        "[gamed], handle friend-message notify fail; decompose value fail"
                    ),
                    FieldsFail::KeyLength(key_index, key_length) => tracing::error!(
                        key_index,
                        key_length,
                        channel_id,
                        pcid = pcid_x,
                        message_name = name,
                        "[gamed], handle friend-message notify fail; invalid key length"
                    ),
                    FieldsFail::ValueLength(value_index, value_length) => tracing::error!(
                        value_index,
                        value_length,
                        channel_id,
                        pcid = pcid_x,
                        message_name = name,
                        "[gamed], handle friend-message notify fail; invalid value length"
                    ),
                }
                return true;
            }
        };
        let req = OtherPcidReq::FriendMessage {
            message_name,
            contents,
        };
        self.gamed_pcid_route(cx, ch.wid, pcid, 1, req.into());
        true
    }

    /// LIFT: the step after `Select_index_pcid` for [`OtherPcidReq`]. `found` is the cli key of the index. No PDB
    /// name.
    pub(crate) fn other_pcid_run(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        found: u64,
        wid: i16,
        pcid: u64,
        req: OtherPcidReq,
    ) {
        let Some(cs) = self.clisessions.select(found) else {
            req.no_session(cx, wid, pcid);
            return;
        };
        let (clikey, user_id) = (cs.clikey, cs.acb.id);
        match req {
            OtherPcidReq::Jumping(req) => req.run(cx, cs),
            OtherPcidReq::AccountData(req) => self.account_data_run(cx, found, *req),
            OtherPcidReq::NpPresenceKick {
                channel,
                target_app,
                force,
            } => self.np_presence_kick(cx, channel, pcid, clikey, user_id, target_app, force),
            OtherPcidReq::SetAppData { fields } => {
                let mut np = NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id);
                if !np.is_available() {
                    tracing::error!(
                        channel_id = wid,
                        pcid = hex(pcid),
                        "[gamed], handle set-app-data notify fail; np N/A"
                    );
                    return;
                }
                let body = NpRequestBody::PresenceSetAppData {
                    user_id,
                    app_id: self.gamed_seam.np_app_id,
                    fields,
                };
                if np.send(cx, NpSend::request(SRV_PRES_SET_APP_DATA, body, None)).0 {
                    tracing::debug!(
                        cli_key = hex(clikey),
                        channel_id = wid,
                        pcid = hex(pcid),
                        "[gamed], handle set-app-data notify ok"
                    );
                } else {
                    tracing::error!(
                        cli_key = hex(clikey),
                        channel_id = wid,
                        pcid = hex(pcid),
                        "[gamed], handle set-app-data notify fail; send to np fail"
                    );
                }
            }
            OtherPcidReq::FriendMessage {
                message_name,
                contents,
            } => self.friend_message(cx, found, wid, pcid, &message_name, &contents),
        }
    }

    /// PDB: the part of `HandleLobbyGame_NPPresenceKickReq` (0x88f30) after `Select_index_pcid`.
    ///
    /// LIFT: the C++ "compose fail" log of the notify is in [`GamedChannel::send`] form here: the send gives the
    /// encode error.
    #[expect(clippy::too_many_arguments, reason = "the locals of the C++ handler")]
    fn np_presence_kick(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        channel: GamedChannel,
        pcdbid: u64,
        clikey: u64,
        user_id: Id128,
        target_app: i8,
        force: i8,
    ) {
        let mut np = NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id);
        if !np.is_available() {
            tracing::error!(
                pcdbid = hex(pcdbid),
                "[gamed], handle np presence kick req fail; np is not available"
            );
            return;
        }
        let app_id = match target_app {
            0 => self.gamed_seam.np_client_app_id,
            1 => self.gamed_seam.np_app_id,
            _ => {
                tracing::error!(
                    pcdbid = hex(pcdbid),
                    target_app,
                    force,
                    "[gamed], handle np presence kick req fail; unknown target app"
                );
                return;
            }
        };
        if !np.send_request_presence_kick(cx, user_id, app_id, force == 1) {
            tracing::error!(
                pcdbid = hex(pcdbid),
                target_app,
                force,
                "[gamed], handle np presence kick req fail; send to np fail"
            );
            return;
        }
        tracing::debug!(
            pcdbid = hex(pcdbid),
            cli_key = hex(clikey),
            target_app,
            force,
            "[gamed], handle np presence kick req ok"
        );
        let p = LobbyGameNpPresenceKickNotify {
            pcdbid,
            target_app,
            force,
        };
        if let Err(error) = channel.send(cx, &p) {
            tracing::error!(
                pcid = hex(pcdbid),
                target_app,
                force,
                %error,
                "[gamed], send np presence kick notify fail; compose fail"
            );
        }
    }

    /// PDB: the part of `HandleLobbyGame_FriendMessageNotify` (0x90f70) after `Select_index_pcid`.
    ///
    /// LIFT: `CliSession::UpdateCharacterLevel` calls `LobbyDB` on the handler thread. The port gives the call to the
    /// job pool ([`GamedDbReply::UpdateCharacterLevel`]).
    ///
    /// PARITY: the NP request goes before the level update ends. The "failed to update level" log of a DB fail
    /// comes after the "ok" log.
    fn friend_message(
        &mut self,
        cx: &mut Cx<'_, Msg, Job>,
        found: u64,
        wid: i16,
        pcid: u64,
        message_name: &str,
        contents: &[FriendMessageField],
    ) {
        let Some(cs) = self.clisessions.select(found) else {
            return;
        };
        let (clikey, user_id) = (cs.clikey, cs.acb.id);
        if message_name == "levelup" {
            for field in contents.iter().filter(|c| c.key == "level") {
                let value = field.value.as_str();
                let length = value.encode_utf16().count();
                if length < 3 {
                    tracing::error!(
                        value,
                        channel_id = wid,
                        pcid = hex(pcid),
                        message_name,
                        "[gamed], handle friend-message notify exception; update character level fail; invalid value length"
                    );
                    continue;
                }
                let segment = value.rfind('.').map(|dot| &value[dot + 1..]);
                let Some(segment) = segment.filter(|s| !s.is_empty()) else {
                    tracing::error!(
                        value,
                        channel_id = wid,
                        pcid = hex(pcid),
                        message_name,
                        "[gamed], handle friend-message notify exception; update character level fail; failed to find level segment"
                    );
                    continue;
                };
                let req = UpdateLevelReq {
                    channel_id: wid,
                    pcid,
                    level: low_short(wtoi(segment)),
                    value: value.to_owned(),
                    message_name: message_name.to_owned(),
                };
                match cs.update_character_level(pcid, req.level) {
                    Err(error) => req.log_fail(error),
                    Ok(call) => cx.job(Job::GamedDbReply {
                        call,
                        reply: Box::new(GamedDbReply::UpdateCharacterLevel { found, req }),
                    }),
                }
            }
        }
        let mut np = NpLink::new(&mut self.npservchmgr, self.config.np.is_some(), self.shard.id);
        if !np.is_available() {
            tracing::error!(
                channel_id = wid,
                pcid = hex(pcid),
                message_name,
                "[gamed], handle friend-message notify fail; np N/A"
            );
            return;
        }
        // LIFT: LTCG removed the parameters t, scope and scopeId in the original. The callee uses no transaction,
        // the scope "all" and no scope id.
        let sent = np.send_request_friend_send_message(
            cx,
            None,
            user_id,
            &self.gamed_seam.friend_message_recipient_app_ids,
            Some("all"),
            None,
            Some(message_name),
            contents,
        );
        if sent {
            tracing::debug!(
                cli_key = hex(clikey),
                channel_id = wid,
                pcid = hex(pcid),
                message_name,
                "[gamed], handle friend-message notify ok"
            );
        } else {
            tracing::error!(
                cli_key = hex(clikey),
                channel_id = wid,
                pcid = hex(pcid),
                message_name,
                "[gamed], handle friend-message notify fail; send to np fail"
            );
        }
    }

    /// LIFT: the step of the friend message notify after `LobbyDB::UpdateCharacterLevel`
    /// (`CliSession::UpdateCharacterLevel` 0x38380, second half). No PDB name.
    ///
    /// LIFT: the session can go during the call. Then the log gives `LOBERR_NO_SUCH_CHARACTER`.
    pub(crate) fn update_character_level_done(
        &mut self,
        found: u64,
        req: &UpdateLevelReq,
        outcome: DbOutcome,
    ) {
        let result = match self.clisessions.sessions.get_mut(&found) {
            Some(cs) => cs.update_character_level_done(req.pcid, req.level, outcome),
            None => Err(LobbyError::LOBERR_NO_SUCH_CHARACTER),
        };
        if let Err(error) = result {
            req.log_fail(error);
        }
    }
}
