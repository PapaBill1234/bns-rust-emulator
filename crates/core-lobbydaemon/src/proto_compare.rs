//! Byte-compare tests: the packet types of `packets.rs` against `proto::lobby_lobby_gate`.
//!
//! LIFT: a temporary module. Delete it with `packets.rs` after the swap to `proto`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.

use contract::wire::MAX_BODY;
use contract::{Command, Decode, Encode, Reader, WStr, Writer};
use proto::FragmentPacket;
use proto::lobby_lobby_gate as new;

use crate::packets as old;

fn body<P: Encode + ?Sized>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
    buf
}

/// The one frame of a fragment packet, without the command.
fn fragment_body(fp: &mut FragmentPacket) -> Vec<u8> {
    let frames: Vec<Vec<u8>> = fp.frames().unwrap().map(<[u8]>::to_vec).collect();
    assert_eq!(frames.len(), 1);
    let frame = frames.first().unwrap();
    assert_eq!(frame.get(..2).unwrap(), fp.command().to_le_bytes());
    frame.get(2..).unwrap().to_vec()
}

/// Compares the command, the name and the bytes. Decodes each side with the type of the other side.
macro_rules! same {
    ($name:ident, $o:expr, $n:expr) => {{
        let (o, n) = ($o, $n);
        assert_eq!(<old::$name as Command>::CMD, <new::$name as Command>::CMD);
        assert_eq!(<old::$name as Command>::NAME, <new::$name as Command>::NAME);
        let (ob, nb) = (body(&o), body(&n));
        assert_eq!(ob, nb, "{}", <old::$name as Command>::NAME);
        assert_eq!(<old::$name>::decode(&mut Reader::new(&nb)).unwrap(), o);
        assert_eq!(<new::$name>::decode(&mut Reader::new(&ob)).unwrap(), n);
    }};
}

const SLOT: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const GATEKEY: u64 = 0x8102_0304_0506_0708;
const CLIKEY: u64 = 0xF1F2_F3F4_F5F6_F7F8;

#[test]
fn fail_reasons_are_equal() {
    use new::LobbyLobbyGateFailReason as N;
    use old::LobbyLobbyGateFailReason as O;
    assert_eq!(O::SYSTEM_ERROR.0, N::LOBBYLOBBYGATE_SYSTEM_ERROR.0);
    assert_eq!(O::NO_SUCH_SESSION.0, N::LOBBYLOBBYGATE_NO_SUCH_SESSION.0);
    assert_eq!(
        O::INVALID_SESSION_STATE.0,
        N::LOBBYLOBBYGATE_INVALID_SESSION_STATE.0
    );
    assert_eq!(O::INVALID_PARAMETER.0, N::LOBBYLOBBYGATE_INVALID_PARAMETER.0);
    assert_eq!(
        O::HELLOFAIL_INVALID_PACKET_VERSION.0,
        N::LOBBYLOBBYGATE_HELLOFAIL_INVALID_PACKET_VERSION.0
    );
    assert_eq!(
        O::HELLOFAIL_NO_SUCH_LOBBY_GATE.0,
        N::LOBBYLOBBYGATE_HELLOFAIL_NO_SUCH_LOBBY_GATE.0
    );
    assert_eq!(
        O::HELLOFAIL_ALREADY_EXISTS.0,
        N::LOBBYLOBBYGATE_HELLOFAIL_ALREADY_EXISTS.0
    );
}

#[test]
fn plain_packets_are_equal() {
    let (or, nr) = (
        old::LobbyLobbyGateFailReason(0x1234),
        new::LobbyLobbyGateFailReason(0x1234),
    );
    same!(
        LobbyLobbyGateHelloReq,
        old::LobbyLobbyGateHelloReq {
            gate_wid: -3,
            packet_version: 58,
            internal_port: 0x7A01
        },
        new::LobbyLobbyGateHelloReq {
            predefined_world_id: -3,
            packet_version: 58,
            internal_port: 0x7A01
        }
    );
    same!(
        LobbyLobbyGateHelloFail,
        old::LobbyLobbyGateHelloFail { reason: or },
        new::LobbyLobbyGateHelloFail { reason: nr }
    );
    same!(
        LobbyLobbyGateInitSessionWithLobbyTokenReq,
        old::LobbyLobbyGateInitSessionWithLobbyTokenReq {
            gatekey: GATEKEY,
            clikey: CLIKEY,
            lobby_token: 0x1112_1314_1516_1718,
            ip_address: 0xC0A8_0102,
        },
        new::LobbyLobbyGateInitSessionWithLobbyTokenReq {
            gate_key: GATEKEY,
            cli_key: CLIKEY,
            lobby_token: 0x1112_1314_1516_1718,
            ip_address: 0xC0A8_0102_u32.cast_signed(),
        }
    );
    same!(
        LobbyLobbyGateInitSessionWithLobbyTokenOk,
        old::LobbyLobbyGateInitSessionWithLobbyTokenOk {
            gatekey: GATEKEY,
            clikey: CLIKEY
        },
        new::LobbyLobbyGateInitSessionWithLobbyTokenOk {
            gate_key: GATEKEY,
            cli_key: CLIKEY
        }
    );
    same!(
        LobbyLobbyGateInitSessionWithLobbyTokenFail,
        old::LobbyLobbyGateInitSessionWithLobbyTokenFail {
            gatekey: GATEKEY,
            reason: or
        },
        new::LobbyLobbyGateInitSessionWithLobbyTokenFail {
            gate_key: GATEKEY,
            reason: nr
        }
    );
    same!(
        LobbyLobbyGateStartSessionWithLobbyTokenReq,
        old::LobbyLobbyGateStartSessionWithLobbyTokenReq { clikey: CLIKEY },
        new::LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: CLIKEY }
    );
    same!(
        LobbyLobbyGateStartSessionWithLobbyTokenFail,
        old::LobbyLobbyGateStartSessionWithLobbyTokenFail {
            clikey: CLIKEY,
            reason: or
        },
        new::LobbyLobbyGateStartSessionWithLobbyTokenFail {
            cli_key: CLIKEY,
            reason: nr
        }
    );
    same!(
        LobbyLobbyGateLostConnectionNotify,
        old::LobbyLobbyGateLostConnectionNotify { clikey: CLIKEY },
        new::LobbyLobbyGateLostConnectionNotify { cli_key: CLIKEY }
    );
    same!(
        LobbyLobbyGateCloseAnonymousSessionNotify,
        old::LobbyLobbyGateCloseAnonymousSessionNotify { gatekey: GATEKEY },
        new::LobbyLobbyGateCloseAnonymousSessionNotify { gate_key: GATEKEY }
    );
    same!(
        LobbyLobbyGateCloseSessionNotify,
        old::LobbyLobbyGateCloseSessionNotify { clikey: CLIKEY },
        new::LobbyLobbyGateCloseSessionNotify { cli_key: CLIKEY }
    );
    same!(
        LobbyLobbyGateKickNotify,
        old::LobbyLobbyGateKickNotify {
            clikey: CLIKEY,
            reason: -2
        },
        new::LobbyLobbyGateKickNotify {
            cli_key: CLIKEY,
            reason: (-2_i8).cast_unsigned()
        }
    );
    same!(
        LobbyLobbyGateGetCharacterInfoListReq,
        old::LobbyLobbyGateGetCharacterInfoListReq { clikey: CLIKEY },
        new::LobbyLobbyGateGetCharacterInfoListReq { cli_key: CLIKEY }
    );
    same!(
        LobbyLobbyGateGetCharacterInfoListFail,
        old::LobbyLobbyGateGetCharacterInfoListFail {
            clikey: CLIKEY,
            reason: or
        },
        new::LobbyLobbyGateGetCharacterInfoListFail {
            cli_key: CLIKEY,
            reason: nr
        }
    );
    same!(
        LobbyLobbyGateGetCharacterInfoReq,
        old::LobbyLobbyGateGetCharacterInfoReq {
            clikey: CLIKEY,
            slotid: old::Id128(SLOT)
        },
        new::LobbyLobbyGateGetCharacterInfoReq {
            cli_key: CLIKEY,
            slotid: SLOT
        }
    );
    same!(
        LobbyLobbyGateGetCharacterInfoFail,
        old::LobbyLobbyGateGetCharacterInfoFail {
            clikey: CLIKEY,
            slotid: old::Id128(SLOT),
            reason: or
        },
        new::LobbyLobbyGateGetCharacterInfoFail {
            cli_key: CLIKEY,
            slot: SLOT,
            reason: nr
        }
    );
    same!(
        LobbyLobbyGateGetServiceEntryListReq,
        old::LobbyLobbyGateGetServiceEntryListReq { clikey: CLIKEY },
        new::LobbyLobbyGateGetServiceEntryListReq { cli_key: CLIKEY }
    );
    same!(
        LobbyLobbyGateGetServiceEntryListFail,
        old::LobbyLobbyGateGetServiceEntryListFail {
            clikey: CLIKEY,
            reason: or
        },
        new::LobbyLobbyGateGetServiceEntryListFail {
            cli_key: CLIKEY,
            reason: nr
        }
    );
}

fn old_character<'a>(pcid: u64, name: &'a [u16], showcase: &'a [u8]) -> old::CharacterInfo<'a> {
    old::CharacterInfo {
        pcid,
        slotid: old::Id128(SLOT),
        belonging_world: 1101,
        name,
        showcase,
        last_play_end_time: 0x0102_0304_0506_0708,
        client_state: 2,
        jumping_character_state: -1,
        deletion_remain: 0x0A0B_0C0D,
    }
}

fn new_character<'a>(
    pcid: u64,
    name: &'a [u8],
    showcase: &'a [u8],
) -> new::LobbyLobbyGateGetCharacterInfoListOkItem<'a> {
    new::LobbyLobbyGateGetCharacterInfoListOkItem {
        pcid,
        slotid: SLOT,
        belonging_world: 1101,
        name: WStr::from_bytes(name).unwrap(),
        showcase,
        last_play_end_time: 0x0102_0304_0506_0708,
        state: 2,
        jumping_character_state: (-1_i8).cast_unsigned(),
        delete_remain_time: 0x0A0B_0C0D,
    }
}

fn name_bytes(name: &[u16]) -> Vec<u8> {
    name.iter().flat_map(|u| u.to_le_bytes()).collect()
}

#[test]
fn get_character_info_ok_is_equal() {
    let name: Vec<u16> = "Jin Seo-yeon".encode_utf16().collect();
    let bytes = name_bytes(&name);
    let showcase = [9u8; 300];
    let o = old::LobbyLobbyGateGetCharacterInfoOk {
        clikey: CLIKEY,
        character: old_character(77, &name, &showcase),
    };
    let c = new_character(77, &bytes, &showcase);
    let n = new::LobbyLobbyGateGetCharacterInfoOk {
        cli_key: CLIKEY,
        pcid: c.pcid,
        slotid: c.slotid,
        belonging_world: c.belonging_world,
        name: c.name,
        showcase: c.showcase,
        last_play_end_time: c.last_play_end_time,
        state: c.state,
        jumping_character_state: c.jumping_character_state,
        delete_remain_time: c.delete_remain_time,
    };
    assert_eq!(
        <old::LobbyLobbyGateGetCharacterInfoOk<'_> as Command>::CMD,
        <new::LobbyLobbyGateGetCharacterInfoOk<'_> as Command>::CMD
    );
    assert_eq!(
        <old::LobbyLobbyGateGetCharacterInfoOk<'_> as Command>::NAME,
        <new::LobbyLobbyGateGetCharacterInfoOk<'_> as Command>::NAME
    );
    let ob = body(&o);
    assert_eq!(ob, body(&n));
    assert_eq!(
        new::LobbyLobbyGateGetCharacterInfoOk::decode(&mut Reader::new(&ob)).unwrap(),
        n
    );
}

#[test]
fn get_character_info_list_ok_is_equal_for_one_fragment() {
    type Old<'a> = old::LobbyLobbyGateGetCharacterInfoListOk<'a, std::vec::IntoIter<old::CharacterInfo<'a>>>;
    let name: Vec<u16> = "Jin".encode_utf16().collect();
    let bytes = name_bytes(&name);
    let showcase = [7u8; 200];
    for count in [0u64, 1, 5] {
        let o = old::LobbyLobbyGateGetCharacterInfoListOk {
            clikey: CLIKEY,
            now: 1_546_300_800,
            time_zone_bias: -540,
            characters: (0..count)
                .map(|i| old_character(i, &name, &showcase))
                .collect::<Vec<_>>()
                .into_iter(),
            marker: core::marker::PhantomData,
        };
        let mut fp = FragmentPacket::new(new::LobbyLobbyGateGetCharacterInfoListOk::CMD);
        fp.compose(&new::LobbyLobbyGateGetCharacterInfoListOk {
            cli_key: CLIKEY,
            now: 1_546_300_800,
            time_zone_bias: -540,
        })
        .unwrap();
        fp.start_repeat().unwrap();
        for i in 0..count {
            fp.compose(&new_character(i, &bytes, &showcase)).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        assert_eq!(Old::CMD, fp.command());
        assert_eq!(Old::NAME, new::LobbyLobbyGateGetCharacterInfoListOk::NAME);
        assert_eq!(body(&o), fragment_body(&mut fp), "count {count}");
    }
}

#[test]
fn get_service_entry_list_ok_is_equal() {
    let o = old::LobbyLobbyGateGetServiceEntryListOk { clikey: CLIKEY };
    let mut fp = FragmentPacket::new(new::LobbyLobbyGateGetServiceEntryListOk::CMD);
    fp.compose(&new::LobbyLobbyGateGetServiceEntryListOk { cli_key: CLIKEY })
        .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    assert_eq!(old::LobbyLobbyGateGetServiceEntryListOk::CMD, fp.command());
    assert_eq!(body(&o), fragment_body(&mut fp));
}

#[test]
fn start_session_with_lobby_token_ok_is_equal() {
    let o = old::LobbyLobbyGateStartSessionWithLobbyTokenOk {
        clikey: CLIKEY,
        remain_jumping_character_creation_quota: 3,
        exp: 0x0102_0304_0506_0708,
        exp_quota_per_day: 0x1112_1314,
        last_update_time: 0x2122_2324_2526_2728,
    };
    let mut fp = FragmentPacket::new(new::LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD);
    fp.compose(&new::LobbyLobbyGateStartSessionWithLobbyTokenOk { cli_key: CLIKEY })
        .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.compose(&new::LobbyLobbyGateStartSessionWithLobbyTokenOkQuota {
        remain_jumping_character_creation_quota: 3,
    })
    .unwrap();
    fp.compose(&new::LobbyLobbyGateAccountExpInfo {
        exp: 0x0102_0304_0506_0708,
        exp_quota_per_day: 0x1112_1314,
        last_update_time: 0x2122_2324_2526_2728,
    })
    .unwrap();
    assert_eq!(old::LobbyLobbyGateStartSessionWithLobbyTokenOk::CMD, fp.command());
    assert_eq!(body(&o), fragment_body(&mut fp));
}

#[test]
fn hello_ok_is_equal() {
    let mut fp = FragmentPacket::new(new::LobbyLobbyGateHelloOk::CMD);
    fp.compose(&new::LobbyLobbyGateHelloOk {}).unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    fp.compose(&new::LobbyLobbyGateHelloOkPcCafeMileage {
        enable_pc_cafe_mileage: 0,
        enable_pc_cafe_mileage_deposit: 0,
        pc_cafe_mileage_season_expire_time: 0,
    })
    .unwrap();
    fp.start_repeat().unwrap();
    fp.pop_repeat_count().unwrap();
    assert_eq!(old::LobbyLobbyGateHelloOk::CMD, fp.command());
    assert_eq!(body(&old::LobbyLobbyGateHelloOk), fragment_body(&mut fp));
}
