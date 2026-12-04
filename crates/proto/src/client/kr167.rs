//! The `kr167` dialect: the wire of the 2016 KR client 0.0.167.5864.
//!
//! Plan: `docs/plan/client-167-target.md` step 4. Field lists:
//! `bns-client-lift/Docs/Packets/lobby-commands.tsv` (commit a0b1bd9) and
//! `bns-client-lift/Docs/Packets/lobby-167.md` section 5. The differences:
//! `docs/plan/wire-167-vs-2019.md` sections 2 and 3.
//!
//! The decode is the `r2019` decode. The encode is the `r2019` encode, except
//! for the commands in the table. The dialect calls the `r2019` functions for
//! all other messages, thus a fix in `r2019` applies to both dialects.
//!
//! | Client cmd | 167 change | Source |
//! | --- | --- | --- |
//! | 1 | `packet_version` = 49, not 58. | `lobby-167.md` sections 3 and 4 (`Version` 0x6078c0). |
//! | 4 | No `LobbyGate_AccountExpInfo`. | TSV row 4, `lobby-167.md` section 5. |
//! | 7 | No `LobbyGate_AccountExpInfo`. | TSV row 7, `lobby-167.md` section 5. |
//! | 28 | No `now` and `time_zone_bias` head. No `jumping_character_state` in a record. | TSV row 28, `lobby-167.md` section 5. |
//! | 31 | Bypass rewrite: no `jumping_character_state`. | TSV row 31, `lobby-167.md` section 5. |
//! | 37 | Bypass rewrite: no `jumping_character_state`. The quota stays. | TSV row 37, `lobby-167.md` section 5. |
//! | 55 | Bypass rewrite: no `goods_item_ins_id_min`. | TSV row 55, `lobby-167.md` section 5. |
//! | 107 | XML `major-version` 10 (not 65). Only the option `dummy-data`. | Client 167 `0x5EA205` gives major 10 to `XmlReader_cl32.dll` `0x10002F90`, which needs an equal `major-version` (381 `0x10A3C05`: 74). The 167 schema `0xE2592C` has 1 entry (`dummy-data`). Live test 2026-12-04: with 65/0 the client exits after cmd 107 (`0x60D960` → `BUiLobby::ExitGameReq`). |
// ❓ W3 (`wire-167-vs-2019.md` section 4): the TSV gives the field offsets in the
// client packet object, not the wire order. This dialect takes the wire order = the field order.

use contract::{Command, Decode, Frame, Reader};

use super::r2019::{self, ExpInfo};
use super::{
    ClientCaps, ClientDialect, ClientMsg, ContentsRuleOption, DecodeError, DialectId, EncodeError, EncodeScratch, ServerMsg,
};
use crate::FragmentPacket;
use crate::fragment::{push_bypass_frame, push_fragment_packet, push_frame};
use crate::lobby_lobby_gate::{
    LobbyLobbyGateAccountInventoryNotify, LobbyLobbyGateCreateCharacterOk,
    LobbyLobbyGateGetCharacterInfoListOk, LobbyLobbyGateGetCharacterInfoListOkItem,
    LobbyLobbyGateGetCharacterInfoOk,
};

// `XmlReader_cl32.dll` `0x10002F90`: `major-version` must be equal to the
// value from the client (10; the 381 client gives 74). The minor version is not checked.
const CONTENTS_RULE_MAJOR: i16 = 10;
const CONTENTS_RULE_MINOR: i16 = 0;
/// The only option in the 167 contents rule schema (`0xE2592C`).
const CONTENTS_RULE_OPTIONS_167: [&str; 1] = ["dummy-data"];

// LIFT: no PDB name. Source: `lobby-167.md` section 3 (`LobbyGate_HelloReq`
// `packet_version`) and section 4 (`Version` 0x6078c0 = 49).
const PACKET_VERSION: i16 = 49;

/// The wire of the 2016 KR client 0.0.167.5864.
///
/// The caps are [`ClientCaps::ALL`] for now. The 2016 content limits come from
/// the datafile work (`client-167-target.md`, question Q3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kr167;

impl ClientDialect for Kr167 {
    fn id(&self) -> DialectId {
        DialectId::Kr167
    }

    fn caps(&self) -> &ClientCaps {
        &ClientCaps::ALL
    }

    fn packet_version(&self) -> i16 {
        PACKET_VERSION
    }

    /// The `r2019` decode. The 167 requests have the 2019 fields (`lobby-167.md` section 5).
    fn decode<'a>(&self, frame: Frame<'a>) -> Result<ClientMsg<'a>, DecodeError> {
        r2019::decode(frame)
    }

    fn encode_with(
        &self,
        msg: &ServerMsg<'_>,
        scratch: &mut EncodeScratch,
        list: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        match *msg {
            // TSV row 4: no exp info after the quota.
            ServerMsg::LoginWithNPTokenOk {
                lobby_d,
                broadcast_key,
            } => {
                let fp = &mut scratch.fragment_packet;
                r2019::login_with_np_token_ok(&mut Reader::new(lobby_d), fp, broadcast_key, ExpInfo::Drop)?;
                push_fragment_packet(list, fp)?;
            }
            // TSV row 7: no exp info after the quota.
            ServerMsg::LoginWithLobbyTokenOk {
                lobby_d,
                broadcast_key,
            } => {
                let fp = &mut scratch.fragment_packet;
                r2019::login_with_lobby_token_ok(
                    &mut Reader::new(lobby_d),
                    fp,
                    broadcast_key,
                    ExpInfo::Drop,
                )?;
                push_fragment_packet(list, fp)?;
            }
            ServerMsg::GetCharacterInfoListOk { lobby_d } => {
                let fp = &mut scratch.fragment_packet;
                get_character_info_list_ok(&mut Reader::new(lobby_d), fp)?;
                push_fragment_packet(list, fp)?;
            }
            ServerMsg::ContentsRuleListOk {
                config_reload_count,
                options,
            } => {
                let kept: Vec<ContentsRuleOption<'_>> = options
                    .iter()
                    .filter(|o| CONTENTS_RULE_OPTIONS_167.contains(&o.name))
                    .copied()
                    .collect();
                let fp = &mut scratch.fragment_packet;
                r2019::make_list_packet(fp, config_reload_count, &kept, CONTENTS_RULE_MAJOR, CONTENTS_RULE_MINOR)?;
                push_fragment_packet(list, fp)?;
            }
            ServerMsg::Bypass { lobby_d_cmd, body } => bypass(&mut scratch.lobby_d, list, lobby_d_cmd, body)?,
            _ => r2019::encode(msg, scratch, list)?,
        }
        Ok(())
    }
}

/// The 167 client packets that differ from the 2019 packets.
///
/// The names are the 2019 PDB names. The field names are the names of the 2019
/// record (`proto::lobby_gate`) or, for a field with no 2019 client record, the TSV name.
#[allow(unreachable_pub)] // The `packet!` and `record!` macros write `pub` items. These types are private.
mod wire {
    use contract::wire::WStr;

    use crate::lobby_gate::LobbyGateCommand;

    // LIFT: no PDB name. A group of fields of a fragment packet. TSV row 28 (`LD_CharacterInfo`).
    record! {
        /// One record of `LobbyGate_GetCharacterInfoListOkCmd` (167): the 2019 record
        /// without `jumping_character_state`.
        pub struct LobbyGateGetCharacterInfoListOkItem<'a>: "qohsbqQi" {
            /// TSV: `pc_id`.
            pub pc_id: u64,
            /// TSV: `slot_id`.
            pub slot_id: [u8; 16],
            /// TSV: `world_id`.
            pub world_id: i16,
            /// TSV: `character_name`. The reserve is the 2019 reserve (`proto::lobby_gate`).
            pub character_name: WStr<'a> [reserve 0x44],
            /// TSV: `showcase_data`.
            pub character_data: &'a [u8],
            /// TSV: `last_play_end_date`.
            pub last_play_end_date: i64,
            /// TSV: `state`.
            pub state: u8,
            /// TSV: `delete_remain_time`.
            pub delete_remain_time: i32,
        }
    }

    // LIFT: no PDB type. The 2019 server sends a bypass copy of LobbyD 39. TSV row 31.
    packet! {
        /// `LobbyGate_GetCharacterInfoOkCmd` (167): `LD_CharacterInfo`.
        pub struct LobbyGateGetCharacterInfoOk<'a>: "LobbyGate_GetCharacterInfoOkCmd"
            = LobbyGateCommand::LOBBY_GATE_GET_CHARACTER_INFO_OK_CMD, "hqohsbqQi" {
            /// TSV: `pc_id`.
            pub pc_id: u64,
            /// TSV: `slot_id`.
            pub slot_id: [u8; 16],
            /// TSV: `world_id`.
            pub world_id: i16,
            /// TSV: `character_name`.
            pub character_name: WStr<'a>,
            /// TSV: `showcase_data`.
            pub character_data: &'a [u8],
            /// TSV: `last_play_end_date`.
            pub last_play_end_date: i64,
            /// TSV: `state`.
            pub state: u8,
            /// TSV: `delete_remain_time`.
            pub delete_remain_time: i32,
        }
    }

    // LIFT: no PDB type. The 2019 server sends a bypass copy of LobbyD 45. TSV row 37.
    packet! {
        /// `LobbyGate_CreateCharacterOkCmd` (167): `LD_CharacterInfo`, then the quota.
        pub struct LobbyGateCreateCharacterOk<'a>: "LobbyGate_CreateCharacterOkCmd"
            = LobbyGateCommand::LOBBY_GATE_CREATE_CHARACTER_OK_CMD, "hqohsbqQii" {
            /// TSV: `pc_id`.
            pub pc_id: u64,
            /// TSV: `slot_id`.
            pub slot_id: [u8; 16],
            /// TSV: `world_id`.
            pub world_id: i16,
            /// TSV: `character_name`.
            pub character_name: WStr<'a>,
            /// TSV: `showcase_data`.
            pub character_data: &'a [u8],
            /// TSV: `last_play_end_date`.
            pub last_play_end_date: i64,
            /// TSV: `state`.
            pub state: u8,
            /// TSV: `delete_remain_time`.
            pub delete_remain_time: i32,
            /// TSV: `remain_jumping_character_creation_quota`.
            pub remain_jumping_character_creation_quota: i32,
        }
    }

    // LIFT: no PDB type. The 2019 server sends a bypass copy of LobbyD 63. TSV row 55.
    packet! {
        /// `LobbyGate_AccountInventoryNotifyCmd` (167): the type only.
        pub struct LobbyGateAccountInventoryNotify: "LobbyGate_AccountInventoryNotifyCmd"
            = LobbyGateCommand::LOBBY_GATE_ACCOUNT_INVENTORY_NOTIFY_CMD, "hQ" {
            /// TSV: `notification_type`.
            pub notification_type: u8,
        }
    }
}

/// `LobbyGate_GetCharacterInfoListOkCmd` in the 167 form (TSV row 28): the
/// records only. The 2019 form is `r2019::get_character_info_list_ok`.
///
/// The port reads the LobbyD head and does not send `now` and `time_zone_bias`.
fn get_character_info_list_ok(r: &mut Reader<'_>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let _head = LobbyLobbyGateGetCharacterInfoListOk::decode(r)?;
    fp.reset(crate::lobby_gate::LobbyGateGetCharacterInfoListOk::CMD);
    r2019::copy_repeat(r, fp, |c: LobbyLobbyGateGetCharacterInfoListOkItem<'_>| {
        wire::LobbyGateGetCharacterInfoListOkItem {
            pc_id: c.pcid,
            slot_id: c.slotid,
            world_id: c.belonging_world,
            character_name: c.name,
            character_data: c.showcase,
            last_play_end_date: c.last_play_end_time,
            state: c.state,
            delete_remain_time: c.delete_remain_time,
        }
    })?;
    Ok(())
}

/// Decodes a LobbyD bypass body with the typed `proto::lobby_lobby_gate` packet.
///
/// The core gives the body after `cli_key`, but each typed packet starts with
/// `cli_key`. The function puts 8 zero bytes in front, in the reused `buf`.
// LIFT: no PDB name. The C++ server has one client build and copies each bypass body.
// The value of the 8 bytes is not used.
fn decode_lobby_d<'s, P: Command + Decode<'s>>(buf: &'s mut Vec<u8>, body: &[u8]) -> Result<P, EncodeError> {
    buf.clear();
    buf.extend_from_slice(&[0; 8]);
    buf.extend_from_slice(body);
    let buf: &'s Vec<u8> = buf;
    Ok(Frame {
        cmd: P::CMD,
        body: buf,
    }
    .decode()?)
}

/// PDB: `HandleLobbyLobbyGate_BypassPacket` (LobbyGate 0x121d0), with the 167
/// rewrite of 3 commands (`wire-167-vs-2019.md` section 2.2). All other
/// commands are a plain copy, as in `r2019`.
///
/// A body that does not decode gives an error. The core then logs
/// `[lobbyd], failed to compose packet cmd` and sends nothing.
fn bypass(buf: &mut Vec<u8>, list: &mut Vec<u8>, lobby_d_cmd: u16, body: &[u8]) -> Result<(), EncodeError> {
    match lobby_d_cmd {
        // LobbyD 39 → client 31. No `jumping_character_state`.
        LobbyLobbyGateGetCharacterInfoOk::CMD => {
            let p: LobbyLobbyGateGetCharacterInfoOk<'_> = decode_lobby_d(buf, body)?;
            push_frame(
                list,
                &wire::LobbyGateGetCharacterInfoOk {
                    pc_id: p.pcid,
                    slot_id: p.slotid,
                    world_id: p.belonging_world,
                    character_name: p.name,
                    character_data: p.showcase,
                    last_play_end_date: p.last_play_end_time,
                    state: p.state,
                    delete_remain_time: p.delete_remain_time,
                },
            )?;
        }
        // LobbyD 45 → client 37. No `jumping_character_state`.
        // The LobbyD names are misleading. `SendCreateCharacterOk`
        // (`LobbyDaemon/LobbyGateChannel.cpp:358`) writes the literal 0 as the record
        // `deleteRemainTime` (`unknown_0`) and then the quota (`delete_remain_time`,
        // `CreateCharacterJob.cpp:711` passes `remain`).
        LobbyLobbyGateCreateCharacterOk::CMD => {
            let p: LobbyLobbyGateCreateCharacterOk<'_> = decode_lobby_d(buf, body)?;
            push_frame(
                list,
                &wire::LobbyGateCreateCharacterOk {
                    pc_id: p.pc_id,
                    slot_id: p.slot,
                    world_id: p.wid,
                    character_name: p.character_name,
                    character_data: p.showcase_data,
                    last_play_end_date: p.last_play_end_date,
                    state: p.state,
                    delete_remain_time: p.unknown_0,
                    remain_jumping_character_creation_quota: p.delete_remain_time,
                },
            )?;
        }
        // LobbyD 63 → client 55. No `goods_item_ins_id_min`.
        LobbyLobbyGateAccountInventoryNotify::CMD => {
            let p: LobbyLobbyGateAccountInventoryNotify = decode_lobby_d(buf, body)?;
            push_frame(
                list,
                &wire::LobbyGateAccountInventoryNotify {
                    notification_type: p.notification_type,
                },
            )?;
        }
        cmd => push_bypass_frame(list, r2019::switch_cmd_lobby_daemon_to_lobby_gate(cmd), body)?,
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
mod tests;
