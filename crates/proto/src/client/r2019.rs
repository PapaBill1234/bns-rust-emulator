//! The `r2019` dialect: the client wire of the 2019 server lift.
//!
//! The packets are the types of [`crate::lobby_gate`]. The code came from the
//! LobbyGate core (`client.rs`, `relay.rs`, `lobby_d_channel.rs`,
//! `world_list_manager.rs`, `pc_cafe_mileage_fever_time_schedule_list.rs` and
//! `contents_rule_config_definition.rs`). Each PDB note stays with its code.
//!
//! The record copies: the C++ handlers read each record with `Decompose` into
//! a local object and write it to the client packet with `Compose`. The port
//! reads the `proto::lobby_lobby_gate` record and writes the
//! `proto::lobby_gate` record.

use core::fmt::Write as _;

use contract::wire::DecodeErrorKind;
use contract::{Command, Decode, Frame, Reader};

use super::{
    ClientCaps, ClientDialect, ClientMsg, ClientMsgKind, ContentsRuleOption, ContentsRuleValue, DecodeError,
    DialectId, EncodeError, EncodeScratch, ServerMsg,
};
use crate::fragment::{push_bypass_frame, push_fragment_packet, push_frame};
use crate::lobby_gate::{
    LobbyGateAccountExpInfo, LobbyGateAnnounceNotify, LobbyGateBroadcastCryptKey,
    LobbyGateContentsRuleListFail, LobbyGateContentsRuleListOk, LobbyGateContentsRuleListOkItem,
    LobbyGateContentsRuleListReq, LobbyGateContentsRuleReloadNotify, LobbyGateGetCharacterInfoListOk,
    LobbyGateGetCharacterInfoListOkItem, LobbyGateGetEnterWorldTokenOk,
    LobbyGateGetPcCafeMileageFeverTimeScheduleListFail, LobbyGateGetPcCafeMileageFeverTimeScheduleListOk,
    LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem, LobbyGateGetPcCafeMileageFeverTimeScheduleListReq,
    LobbyGateGetServiceEntryListOk, LobbyGateGetServiceEntryListOkItem, LobbyGateGetWaitInfoFail,
    LobbyGateGetWorldInfoListOk, LobbyGateGetWorldInfoListOkItem, LobbyGateGetWorldInfoListReq,
    LobbyGateGradeInfo, LobbyGateGradeLevelInfo, LobbyGateHelloOk, LobbyGateHelloReq, LobbyGateKickNotify,
    LobbyGateListGoodsOk, LobbyGateListGoodsOkGoods, LobbyGateListGoodsOkGoodsItem,
    LobbyGateListLobbyServiceItemInfoOk, LobbyGateLobbyServiceItem, LobbyGateLoginWithLobbyTokenFail,
    LobbyGateLoginWithLobbyTokenOk, LobbyGateLoginWithLobbyTokenOkQuota, LobbyGateLoginWithLobbyTokenReq,
    LobbyGateLoginWithNPTokenFail, LobbyGateLoginWithNPTokenOk, LobbyGateLoginWithNPTokenOkTail,
    LobbyGateLoginWithNPTokenReq, LobbyGatePingReq, LobbyGateTakeGoodsOk,
};
use crate::lobby_lobby_gate::{
    LobbyLobbyGateAccountExpInfo, LobbyLobbyGateGetCharacterInfoListOk,
    LobbyLobbyGateGetCharacterInfoListOkItem, LobbyLobbyGateGetServiceEntryListOk,
    LobbyLobbyGateGetServiceEntryListOkItem, LobbyLobbyGateGradeInfo, LobbyLobbyGateGradeLevelInfo,
    LobbyLobbyGateHelloOkFeverTimeSchedule, LobbyLobbyGateHelloOkPcCafeMileage, LobbyLobbyGateListGoodsOk,
    LobbyLobbyGateListGoodsOkGoods, LobbyLobbyGateListGoodsOkGoodsItem,
    LobbyLobbyGateListLobbyServiceItemInfoOk, LobbyLobbyGateLobbyServiceItem,
    LobbyLobbyGateStartSessionWithLobbyTokenOk, LobbyLobbyGateStartSessionWithLobbyTokenOkQuota,
    LobbyLobbyGateStartSessionWithNPTokenOk, LobbyLobbyGateStartSessionWithNPTokenOkTail,
    LobbyLobbyGateTakeGoodsOk, LobbyLobbyGateWorldInfo,
};
use crate::{Fields, FragmentPacket};

// LIFT: no PDB name. The literal 58 is in HandleLobbyGate_HelloReq (LobbyGate 0x14470).
// `LobbyD::hello` (0x9d80) has the same literal: that is the server-to-server version (in the core).
const PACKET_VERSION: i16 = 58;

// LIFT: no PDB name. The literals 65 and 0 are in MakeListPacket (LobbyGate 0x88d9).
const MAJOR_VERSION: i16 = 65;
const MINOR_VERSION: i16 = 0;

/// The client wire of the 2019 server lift. It knows all content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct R2019;

impl ClientDialect for R2019 {
    fn id(&self) -> DialectId {
        DialectId::R2019
    }

    fn caps(&self) -> &ClientCaps {
        &ClientCaps::ALL
    }

    fn packet_version(&self) -> i16 {
        PACKET_VERSION
    }

    fn decode<'a>(&self, frame: Frame<'a>) -> Result<ClientMsg<'a>, DecodeError> {
        decode(frame)
    }

    fn encode_with(
        &self,
        msg: &ServerMsg<'_>,
        scratch: &mut EncodeScratch,
        list: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        encode(msg, scratch, list)
    }
}

/// PDB: the three lists of `ClientSessionHandler::PacketHandler` (LobbyGate 0x6b70),
/// for the command id only. The core tests the session state.
///
/// The `kr167` dialect uses this decode too.
pub(super) fn decode<'a>(frame: Frame<'a>) -> Result<ClientMsg<'a>, DecodeError> {
    let fail = |kind| move |error| DecodeError { kind, error };
    Ok(match frame.cmd {
        LobbyGateHelloReq::CMD => {
            let req: LobbyGateHelloReq<'a> = frame.decode().map_err(fail(ClientMsgKind::Hello))?;
            ClientMsg::Hello {
                packet_version: req.packet_version,
                handshake_data: req.handshake_data,
            }
        }
        LobbyGateLoginWithNPTokenReq::CMD => {
            let req: LobbyGateLoginWithNPTokenReq =
                frame.decode().map_err(fail(ClientMsgKind::LoginWithNPToken))?;
            ClientMsg::LoginWithNPToken {
                np_game_token: req.np_game_token,
                portal_account_id: req.portal_account_id,
            }
        }
        LobbyGateLoginWithLobbyTokenReq::CMD => {
            let req: LobbyGateLoginWithLobbyTokenReq =
                frame.decode().map_err(fail(ClientMsgKind::LoginWithLobbyToken))?;
            ClientMsg::LoginWithLobbyToken {
                cli_key: req.cli_key,
                lobby_token: req.lobby_token,
            }
        }
        // The C++ handlers of these four do not read the body.
        LobbyGatePingReq::CMD => ClientMsg::Ping,
        LobbyGateContentsRuleListReq::CMD => ClientMsg::ContentsRuleList,
        LobbyGateGetWorldInfoListReq::CMD => ClientMsg::WorldInfoList,
        LobbyGateGetPcCafeMileageFeverTimeScheduleListReq::CMD => {
            ClientMsg::PcCafeMileageFeverTimeScheduleList
        }
        cmd if is_authed_bypass_cmd(cmd) => ClientMsg::Bypass {
            lobby_d_cmd: switch_cmd_lobby_gate_to_lobby_daemon(cmd),
            body: frame.body,
        },
        cmd => ClientMsg::Unknown { cmd },
    })
}

/// Appends the frames of `msg` in the 2019 form. The `kr167` dialect uses it for
/// each message that has the same form in both dialects.
pub(super) fn encode(
    msg: &ServerMsg<'_>,
    scratch: &mut EncodeScratch,
    list: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let fp = &mut scratch.fragment_packet;
    match *msg {
        ServerMsg::HelloOk { handshake_data } => push_frame(list, &LobbyGateHelloOk { handshake_data })?,
        ServerMsg::ContentsRuleListOk {
            config_reload_count,
            options,
        } => {
            make_list_packet(fp, config_reload_count, options, MAJOR_VERSION, MINOR_VERSION)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::ContentsRuleListFail { reason } => {
            push_frame(list, &LobbyGateContentsRuleListFail { reason })?
        }
        ServerMsg::ContentsRuleReloadNotify { config_reload_count } => {
            push_frame(list, &LobbyGateContentsRuleReloadNotify { config_reload_count })?;
        }
        ServerMsg::LoginWithNPTokenOk {
            lobby_d,
            broadcast_key,
        } => {
            login_with_np_token_ok(&mut Reader::new(lobby_d), fp, broadcast_key, ExpInfo::Send)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::LoginWithNPTokenFail { reason } => {
            push_frame(list, &LobbyGateLoginWithNPTokenFail { reason })?
        }
        ServerMsg::LoginWithLobbyTokenOk {
            lobby_d,
            broadcast_key,
        } => {
            login_with_lobby_token_ok(&mut Reader::new(lobby_d), fp, broadcast_key, ExpInfo::Send)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::LoginWithLobbyTokenFail { reason } => {
            push_frame(list, &LobbyGateLoginWithLobbyTokenFail { reason })?;
        }
        ServerMsg::GetWorldInfoListOk { lobby_d } => {
            world_list_set(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        // PARITY: the C++ sends `LobbyGate_GetWaitInfoFailCmd` (0x14fe3), not a world list
        // fail command. The port keeps it.
        ServerMsg::GetWorldInfoListFail { reason } => push_frame(list, &LobbyGateGetWaitInfoFail { reason })?,
        ServerMsg::GetPcCafeMileageFeverTimeScheduleListOk { lobby_d } => {
            pc_cafe_mileage_fever_time_schedule_list_set(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::GetPcCafeMileageFeverTimeScheduleListFail { reason } => {
            push_frame(
                list,
                &LobbyGateGetPcCafeMileageFeverTimeScheduleListFail { reason },
            )?;
        }
        ServerMsg::GetCharacterInfoListOk { lobby_d } => {
            get_character_info_list_ok(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::ListGoodsOk { lobby_d } => {
            list_goods_ok(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::TakeGoodsOk { lobby_d } => {
            take_goods_ok(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::ListLobbyServiceItemInfoOk { lobby_d } => {
            list_lobby_service_item_info_ok(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::GetServiceEntryListOk { lobby_d } => {
            get_service_entry_list_ok(&mut Reader::new(lobby_d), fp)?;
            push_fragment_packet(list, fp)?;
        }
        ServerMsg::KickNotify { reason } => push_frame(list, &LobbyGateKickNotify { reason })?,
        ServerMsg::AnnounceNotify { message } => push_frame(list, &LobbyGateAnnounceNotify { message })?,
        ServerMsg::GetEnterWorldTokenOk { lobby_token } => {
            push_frame(list, &LobbyGateGetEnterWorldTokenOk { lobby_token })?;
        }
        // PDB: `HandleLobbyLobbyGate_BypassPacket` (LobbyGate 0x121d0): the client gets
        // the body with the client command.
        ServerMsg::Bypass { lobby_d_cmd, body } => {
            push_bypass_frame(list, switch_cmd_lobby_daemon_to_lobby_gate(lobby_d_cmd), body)?;
        }
    }
    Ok(())
}

/// PDB: `ClientSessionHandler::SwitchCmdLobbyGateToLobbyDaemon` (LobbyGate 0x6f10).
///
/// Gives the LobbyD command for a client command. 0 = no command.
// PARITY: the C++ table has no case for 33 (`CheckCharacterNameReq`) and has `41 => 41`.
// 41 is not a client request. The table is the C++ text (`LobbyGate/Client.cpp:831`), not changed.
fn switch_cmd_lobby_gate_to_lobby_daemon(lobby_gate_cmd: u16) -> u16 {
    match lobby_gate_cmd {
        12 => 23,
        13 => 24,
        17 => 28,
        20 => 31,
        27 => 35,
        30 => 38,
        36 => 44,
        39 => 47,
        41 => 41,
        43 => 51,
        46 => 54,
        49 => 57,
        52 => 60,
        56 => 64,
        59 => 67,
        62 => 70,
        65 => 73,
        68 => 76,
        71 => 79,
        74 => 82,
        77 => 85,
        80 => 88,
        83 => 91,
        86 => 94,
        89 => 97,
        92 => 100,
        95 => 103,
        98 => 106,
        _ => 0,
    }
}

/// PDB: `AuthedLobbyGatePacketHandlerList` (LobbyGate 0x921e0): the entries
/// that go to `HandleLobbyGate_BypassPacket`.
fn is_authed_bypass_cmd(cmd: u16) -> bool {
    matches!(
        cmd,
        12 | 13
            | 17
            | 20
            | 27
            | 30
            | 33
            | 36
            | 39
            | 43
            | 46
            | 49
            | 52
            | 56
            | 59
            | 62
            | 65
            | 68
            | 71
            | 74
            | 77
            | 80
            | 83
            | 86
            | 89
            | 92
            | 95
            | 98
    )
}

/// PDB: `LobbyDSessionHandler::SwitchCmdLobbyDaemonToLobbyGate` (LobbyGate 0x98a0).
///
/// Gives the client command for a LobbyD command. 0 = no command.
// PARITY: the C++ table has no case for 42 and 43 (`CheckCharacterNameOk`, `Fail`), but
// `isBypassPacket` has them. The client then gets command 0. The table is the
// C++ text (`LobbyGate/LobbyDChannel.cpp:247`), not changed.
pub(super) fn switch_cmd_lobby_daemon_to_lobby_gate(cmd: u16) -> u16 {
    match cmd {
        26 => 15,
        27 => 16,
        29 => 18,
        30 => 19,
        32 => 21,
        33 => 22,
        34 => 23,
        37 => 29,
        39 => 31,
        40 => 32,
        45 => 37,
        46 => 38,
        48 => 40,
        49 => 41,
        50 => 42,
        52 => 44,
        53 => 45,
        55 => 47,
        56 => 48,
        58 => 50,
        59 => 51,
        61 => 53,
        62 => 54,
        63 => 55,
        65 => 57,
        66 => 58,
        69 => 61,
        72 => 64,
        75 => 67,
        77 => 69,
        78 => 70,
        81 => 73,
        83 => 75,
        84 => 76,
        86 => 78,
        87 => 79,
        89 => 81,
        90 => 82,
        92 => 84,
        93 => 85,
        95 => 87,
        96 => 88,
        98 => 90,
        99 => 91,
        101 => 93,
        102 => 94,
        104 => 96,
        105 => 97,
        107 => 99,
        108 => 100,
        109 => 101,
        110 => 102,
        _ => 0,
    }
}

/// PDB: `ContentsRuleConfig::MakeListPacket` (LobbyGate 0x8800). C++ format: `"hihhiCb;"`.
///
/// Makes `LobbyGate_ContentsRuleListOkCmd` in `fp`: the version, the reload
/// count and the config as XML text in UTF-8 blobs.
/// `major` and `minor` go in the packet head and in the XML `config` element.
/// The `kr167` dialect calls it with other values.
pub(super) fn make_list_packet(
    fp: &mut FragmentPacket,
    config_reload_count: i32,
    options: &[ContentsRuleOption<'_>],
    major: i16,
    minor: i16,
) -> Result<(), EncodeError> {
    fp.reset(LobbyGateContentsRuleListOk::CMD);
    fp.compose(&LobbyGateContentsRuleListOk {
        unknown_65: major,
        unknown_0: minor,
        config_reload_count,
    })?;
    fp.start_repeat()?;
    let element = |fp: &mut FragmentPacket, text: &str| {
        fp.compose(&LobbyGateContentsRuleListOkItem {
            element_str: text.as_bytes(),
        })?;
        fp.inc_repeat_count()
    };
    let mut text = String::new();
    let _ = write!(
        text,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><config major-version=\"{major}\" \
         minor-version=\"{minor}\" module=\"contents-rule-config\" release-module=\"LocalizationData\" \
         release-side=\"client\">"
    );
    element(fp, &text)?;
    for option in options {
        text.clear();
        // PDB: `ContentsRuleConfig::ConvPacketElement` (LobbyGate 0x8c20).
        let _ = match option.value {
            ContentsRuleValue::Int(value) => write!(text, "<option name='{}' value='{value}'/>", option.name),
            ContentsRuleValue::Bool(value) => write!(
                text,
                "<option name='{}' value='{}'/>",
                option.name,
                if value { "yes" } else { "no" }
            ),
        };
        element(fp, &text)?;
    }
    element(fp, "</config>")?;
    fp.pop_repeat_count()?;
    Ok(())
}

/// Reads a repeat count of LobbyD (format `C`). A count less than 0 is an error.
// LIFT: no PDB name. The C++ reads a `short` and the loop does not run for a
// count less than 1. The port refuses a negative count (the LobbyGate core has the same rule).
fn repeat_count(r: &mut Reader<'_>) -> Result<usize, contract::DecodeError> {
    let count = r.i16()?;
    usize::try_from(count).map_err(|_| r.error(DecodeErrorKind::BadLength))
}

/// Copies a repeat of records (`C...;`) from LobbyD to the client packet.
// LIFT: no PDB name. The C++ loop is inline in each handler of `LobbyDPacketHandler.cpp`.
pub(super) fn copy_repeat<'a, I: Decode<'a>, O: Fields>(
    r: &mut Reader<'a>,
    fp: &mut FragmentPacket,
    map: impl Fn(I) -> O,
) -> Result<usize, EncodeError> {
    fp.start_repeat()?;
    let count = repeat_count(r)?;
    for _ in 0..count {
        fp.compose(&map(I::decode(r)?))?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    Ok(count)
}

/// PDB: `WorldList::Set` (LobbyGate 0x16280), with the decode loop of
/// `HandleLobbyLobbyGate_HelloOk` (0xaf20) and `_UpdateWorldInfoListNotify` (0xb890).
///
/// Reads the world records of LobbyD (C++ format `"ChhsQQiihhiQQQQQQQ;"`) and
/// makes `LobbyGate_GetWorldInfoListOkCmd` (C++ format `"hiChhsQQihiQQQQQQQ;"`).
/// The internal address and the mobile port do not go to the client.
///
/// The name limit is 16 units: the C++ buffer is `wchar_t worldName[17]` and
/// `Decompose` refuses a string when `destSize < len + 1`
/// (`BloodLib/source/PacketBuffer.cpp`, case `'s'`). The reserve of 0x3D bytes
/// for each record is in `LobbyGateGetWorldInfoListOkItem`.
fn world_list_set(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    fp.reset(LobbyGateGetWorldInfoListOk::CMD);
    copy_repeat(r, fp, |w: LobbyLobbyGateWorldInfo<'_>| {
        LobbyGateGetWorldInfoListOkItem {
            world_id: w.world_id,
            world_cluster_id: w.world_cluster_id,
            world_name: w.world_name,
            world_type: w.world_type,
            play_type: w.play_type,
            public_address: w.public_address,
            public_port: w.public_port,
            world_score: w.world_score,
            world_live: w.world_live,
            entrance: w.entrance,
            character_creation: w.character_creation,
            character_creation_limited_on_new_account: w.character_creation_limited_on_new_account,
            recommend: w.recommend,
            brandnew: w.brandnew,
            crowdness: w.crowdness,
        }
    })?;
    Ok(())
}

/// PDB: `PcCafeMileageFeverTimeScheduleList::Set` (LobbyGate 0x15e80), with the
/// decode loop of `HandleLobbyLobbyGate_HelloOk` (0xaf20).
///
/// Reads `"QQqCqqiQiic;"` of LobbyD and makes
/// `LobbyGate_GetPcCafeMileageFeverTimeScheduleListOkCmd`. The client packet
/// has the same fields.
fn pc_cafe_mileage_fever_time_schedule_list_set(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(), EncodeError> {
    fp.reset(LobbyGateGetPcCafeMileageFeverTimeScheduleListOk::CMD);
    let head = LobbyLobbyGateHelloOkPcCafeMileage::decode(r)?;
    fp.compose(&LobbyGateGetPcCafeMileageFeverTimeScheduleListOk {
        enable_pc_cafe_mileage: head.enable_pc_cafe_mileage,
        enable_pc_cafe_mileage_deposit: head.enable_pc_cafe_mileage_deposit,
        season_expire_time: head.pc_cafe_mileage_season_expire_time,
    })?;
    copy_repeat(r, fp, |s: LobbyLobbyGateHelloOkFeverTimeSchedule| {
        LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem {
            start_time: s.start_time,
            end_time: s.end_time,
            fever_points: s.fever_points,
            repeat_type: s.repeat_type,
            repeat_start_time: s.repeat_start_time,
            repeat_duration: s.repeat_duration,
            days_of_week: s.days_of_week,
        }
    })?;
    Ok(())
}

/// PDB: `GradeLevelInfo` (`"iiiii"`).
fn grade_level_info(v: LobbyLobbyGateGradeLevelInfo) -> LobbyGateGradeLevelInfo {
    LobbyGateGradeLevelInfo {
        level: v.level,
        score: v.score,
        min_level_score: v.min_level_score,
        max_level_score: v.max_level_score,
        max_grade_score: v.max_grade_score,
    }
}

/// PDB: `GradeInfo` (`"iiQiqq"`).
fn grade_info(v: LobbyLobbyGateGradeInfo) -> LobbyGateGradeInfo {
    LobbyGateGradeInfo {
        game_grade_key: v.game_grade_key,
        grade_id: v.grade_id,
        activation: v.activation,
        grade_count: v.grade_count,
        total_effective_from: v.effective_from,
        total_effective_to: v.effective_to,
    }
}

/// The exp info (`LobbyGate_AccountExpInfo`) in a login OK packet: the 2019
/// client gets it, the 2016 client does not.
// LIFT: no PDB name. The C++ server has one client build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExpInfo {
    /// The client packet has the exp info (2019).
    Send,
    /// The port reads the exp info of LobbyD and does not send it (2016).
    Drop,
}

impl ExpInfo {
    /// Reads the exp info of LobbyD (`"qiq"`). Writes it to `fp` for [`ExpInfo::Send`] only.
    fn compose(self, r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
        let v = LobbyLobbyGateAccountExpInfo::decode(r)?;
        if self == Self::Send {
            fp.compose(&account_exp_info(v))?;
        }
        Ok(())
    }
}

/// PDB: `AccountExpInfo` (`"qiq"`).
fn account_exp_info(v: LobbyLobbyGateAccountExpInfo) -> LobbyGateAccountExpInfo {
    LobbyGateAccountExpInfo {
        exp: v.exp,
        exp_quota_per_day: v.exp_quota_per_day,
        last_update_time: v.last_update_time,
    }
}

/// PDB: `LobbyServiceItem` (`"qqqiQ"`).
fn lobby_service_item(v: LobbyLobbyGateLobbyServiceItem) -> LobbyGateLobbyServiceItem {
    LobbyGateLobbyServiceItem {
        owner_pc_id: v.owner_pc_id,
        instance_id: v.instance_id,
        label_id: v.label_id,
        data_id: v.data_id,
        state: v.state,
    }
}

/// PDB: `HandleLobbyLobbyGate_StartSessionWithNPTokenOk` (LobbyGate 0xcd00): the
/// decode of `"qQoihCiiiii;CiiQiqq;Qqiqiq"` and the compose of
/// `LobbyGate_LoginWithNPTokenOkCmd` (the same fields, then format `K`).
///
/// Gives the packet in `fp`, not finalized. `exp_info` tells if the client gets the exp info.
pub(super) fn login_with_np_token_ok(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
    broadcast_key: &[u8],
    exp_info: ExpInfo,
) -> Result<(), EncodeError> {
    let head = LobbyLobbyGateStartSessionWithNPTokenOk::decode(r)?;
    fp.reset(LobbyGateLoginWithNPTokenOk::CMD);
    fp.compose(&LobbyGateLoginWithNPTokenOk {
        cli_key: head.cli_key,
        create_initial_user_name: head.create_initial_user_name,
        info_gate_token: head.info_gate_token,
        info_gate_pub_addr: head.info_gate_pub_addr,
        info_gate_pub_port: head.info_gate_pub_port,
    })?;
    // ❓ The lift has no `IncRepeatCount` call in the 2 loops of this function and of
    // 0xf230. The port writes the counts that LobbyD sent.
    copy_repeat(r, fp, grade_level_info)?;
    copy_repeat(r, fp, grade_info)?;
    let tail = LobbyLobbyGateStartSessionWithNPTokenOkTail::decode(r)?;
    fp.compose(&LobbyGateLoginWithNPTokenOkTail {
        teen: tail.teen,
        closest_end_time: tail.closest_end_time,
        remain_jumping_character_creation_quota: tail.remain_jumping_character_creation_quota,
    })?;
    exp_info.compose(r, fp)?;
    fp.compose(&LobbyGateBroadcastCryptKey { key: broadcast_key })?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_StartSessionWithLobbyTokenOk` (LobbyGate 0xf230): the
/// decode of `"qCiiiii;CiiQiqq;iqiq"` and the compose of
/// `LobbyGate_LoginWithLobbyTokenOkCmd` (the same fields, then format `K`).
/// `exp_info` tells if the client gets the exp info.
pub(super) fn login_with_lobby_token_ok(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
    broadcast_key: &[u8],
    exp_info: ExpInfo,
) -> Result<(), EncodeError> {
    let head = LobbyLobbyGateStartSessionWithLobbyTokenOk::decode(r)?;
    fp.reset(LobbyGateLoginWithLobbyTokenOk::CMD);
    fp.compose(&LobbyGateLoginWithLobbyTokenOk {
        cli_key: head.cli_key,
    })?;
    copy_repeat(r, fp, grade_level_info)?;
    copy_repeat(r, fp, grade_info)?;
    let quota = LobbyLobbyGateStartSessionWithLobbyTokenOkQuota::decode(r)?;
    fp.compose(&LobbyGateLoginWithLobbyTokenOkQuota {
        remain_jumping_character_creation_quota: quota.remain_jumping_character_creation_quota,
    })?;
    exp_info.compose(r, fp)?;
    fp.compose(&LobbyGateBroadcastCryptKey { key: broadcast_key })?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_GetCharacterInfoListOk` (LobbyGate 0x10ab0) and
/// `Client::SendGetCharacterInfoListOk` (0x4520).
///
/// LobbyD format `"qqhCqohsbqQQi;"`, client format `"qhCqohsbqQQi;"`.
/// The string limits are the C++ buffers `characterName[33]` and
/// `characterData[1024]` (`LobbyGate/LobbyDPacketHandler.cpp`, lines 1150 to 1153).
fn get_character_info_list_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let head = LobbyLobbyGateGetCharacterInfoListOk::decode(r)?;
    fp.reset(LobbyGateGetCharacterInfoListOk::CMD);
    fp.compose(&LobbyGateGetCharacterInfoListOk {
        now: head.now,
        time_zone_bias: head.time_zone_bias,
    })?;
    copy_repeat(r, fp, |c: LobbyLobbyGateGetCharacterInfoListOkItem<'_>| {
        LobbyGateGetCharacterInfoListOkItem {
            pc_id: c.pcid,
            slot_id: c.slotid,
            world_id: c.belonging_world,
            character_name: c.name,
            character_data: c.showcase,
            last_play_end_date: c.last_play_end_time,
            state: c.state,
            jumping_character_state: c.jumping_character_state,
            delete_remain_time: c.delete_remain_time,
        }
    })?;
    Ok(())
}

/// PDB: `GoodsItem::Setup` (LobbyGate 0x152a0) and `GoodsItem::Fetch` (0x153c0).
fn goods_item(v: LobbyLobbyGateListGoodsOkGoodsItem<'_>) -> LobbyGateListGoodsOkGoodsItem<'_> {
    LobbyGateListGoodsOkGoodsItem {
        item_number: v.item_number,
        item_amount: v.item_amount,
        item_data_id: v.item_data_id,
        customized_item_attribute_1: v.customized_item_attribute_1,
        customized_item_attribute_2: v.customized_item_attribute_2,
    }
}

/// PDB: `Goods::Setup` (LobbyGate 0x15520) and `Goods::Fetch` (0x15810).
/// C++ format: `"qiQQqqssissbbCiiibb;"`. The string limits are the C++ buffers
/// `senderDesc[51]`, `senderMessage[81]`, `goodsName[81]` and `goodsDesc[201]`
/// (`LobbyGate/LobbyGatePredefine.h`), less the end 0.
fn goods(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let v = LobbyLobbyGateListGoodsOkGoods::decode(r)?;
    fp.compose(&LobbyGateListGoodsOkGoods {
        goods_id: v.goods_id,
        goods_number: v.goods_number,
        is_refundable: v.is_refundable,
        use_refund_expiration_date: v.use_refund_expiration_date,
        refund_expiration_date: v.refund_expiration_date,
        delivery_date: v.delivery_date,
        sender_desc: v.sender_desc,
        sender_message: v.sender_message,
        goods_icon_id: v.goods_icon_id,
        goods_name: v.goods_name,
        goods_desc: v.goods_desc,
        goods_restriction_condition: v.goods_restriction_condition,
        customized_goods_attribute: v.customized_goods_attribute,
    })?;
    copy_repeat(r, fp, goods_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_ListGoodsOk` (LobbyGate 0x11060) and `Client::SendListGoodsOk` (0x4990).
fn list_goods_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let _head = LobbyLobbyGateListGoodsOk::decode(r)?;
    fp.reset(LobbyGateListGoodsOk::CMD);
    fp.start_repeat()?;
    for _ in 0..repeat_count(r)? {
        goods(r, fp)?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_TakeGoodsOk` (LobbyGate 0x113e0) and `Client::SendTakeGoodsOk` (0x4b40).
fn take_goods_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let head = LobbyLobbyGateTakeGoodsOk::decode(r)?;
    fp.reset(LobbyGateTakeGoodsOk::CMD);
    fp.compose(&LobbyGateTakeGoodsOk {
        goods_id: head.goods_id,
    })?;
    copy_repeat(r, fp, lobby_service_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_ListLobbyServiceItemInfoOk` (LobbyGate 0x117a0) and
/// `Client::SendListLobbyServiceItemInfoOk` (0x4d60).
fn list_lobby_service_item_info_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let head = LobbyLobbyGateListLobbyServiceItemInfoOk::decode(r)?;
    fp.reset(LobbyGateListLobbyServiceItemInfoOk::CMD);
    fp.compose(&LobbyGateListLobbyServiceItemInfoOk {
        search_type: head.search_type,
        search_count: head.search_count,
    })?;
    copy_repeat(r, fp, lobby_service_item)?;
    Ok(())
}

/// PDB: `HandleLobbyLobbyGate_GetServiceEntryListOk` (LobbyGate 0x11b60) and
/// `Client::SendGetServiceEntryListOk` (0x4f90).
fn get_service_entry_list_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let _head = LobbyLobbyGateGetServiceEntryListOk::decode(r)?;
    fp.reset(LobbyGateGetServiceEntryListOk::CMD);
    copy_repeat(r, fp, |e: LobbyLobbyGateGetServiceEntryListOkItem| {
        LobbyGateGetServiceEntryListOkItem {
            service_id: e.service_id,
            service_kind: e.service_type,
            item_instance_id: e.item_instance_id,
            target_slot_id: e.target_slot_id,
            target_world_id: e.target_world_id,
            hint1: e.hint1,
        }
    })?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
mod tests;
