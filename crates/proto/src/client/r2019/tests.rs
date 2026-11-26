//! Fixed byte vectors for the `r2019` dialect. The expected bytes are written
//! by hand, not with the encoder under test.

use contract::Frame;
use contract::wire::DecodeErrorKind;

use super::super::{
    ClientCaps, ClientDialect, ClientMsg, ClientMsgKind, ContentsRuleOption, ContentsRuleValue, DialectId,
    EncodeError, FailReason, ServerMsg, dialect,
};
use super::R2019;
use crate::testing::w;

fn decode(cmd: u16, body: &[u8]) -> Result<ClientMsg<'_>, super::super::DecodeError> {
    R2019.decode(Frame { cmd, body })
}

fn encode(msg: &ServerMsg<'_>) -> Result<Vec<u8>, EncodeError> {
    let mut list = Vec::new();
    R2019.encode(msg, &mut list)?;
    Ok(list)
}

/// One plain frame: `[len][cmd][body]`.
fn plain(cmd: u16, body: &[u8]) -> Vec<u8> {
    let mut v = u16::try_from(body.len() + 2).unwrap().to_le_bytes().to_vec();
    v.extend_from_slice(&cmd.to_le_bytes());
    v.extend_from_slice(body);
    v
}

/// One fragment frame (the only frame): `[len][cmd][marker = payload size][payload]`.
fn fragment(cmd: u16, payload: &[u8]) -> Vec<u8> {
    let mut v = u16::try_from(payload.len() + 6).unwrap().to_le_bytes().to_vec();
    v.extend_from_slice(&cmd.to_le_bytes());
    v.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    v.extend_from_slice(payload);
    v
}

/// A blob (format `b`): `[len: i16][bytes]`.
fn blob(text: &str) -> Vec<u8> {
    let mut v = u16::try_from(text.len()).unwrap().to_le_bytes().to_vec();
    v.extend_from_slice(text.as_bytes());
    v
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn dialect_r2019_has_its_values() {
    let d = dialect(DialectId::R2019);
    assert_eq!(d.id(), DialectId::R2019);
    assert_eq!(d.packet_version(), 58);
    assert_eq!(d.caps(), &ClientCaps::ALL);
}

#[test]
fn decode_hello() {
    assert_eq!(
        decode(1, &[0x3A, 0x00, 0x02, 0x00, 0xAA, 0xBB]),
        Ok(ClientMsg::Hello {
            packet_version: 58,
            handshake_data: &[0xAA, 0xBB],
        })
    );
}

#[test]
fn decode_login_with_np_token() {
    let body: Vec<u8> = (1..=32).collect();
    let mut np_game_token = [0; 16];
    np_game_token.copy_from_slice(&body[..16]);
    let mut portal_account_id = [0; 16];
    portal_account_id.copy_from_slice(&body[16..]);
    assert_eq!(
        decode(3, &body),
        Ok(ClientMsg::LoginWithNPToken {
            np_game_token,
            portal_account_id,
        })
    );
}

#[test]
fn decode_login_with_lobby_token() {
    let body = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    assert_eq!(
        decode(6, &body),
        Ok(ClientMsg::LoginWithLobbyToken {
            cli_key: 0x0807_0605_0403_0201,
            lobby_token: 0x100F_0E0D_0C0B_0A09,
        })
    );
}

#[test]
fn decode_the_requests_with_no_body() {
    // The body is not read: extra bytes do not change the result.
    assert_eq!(decode(9, &[]), Ok(ClientMsg::Ping));
    assert_eq!(decode(9, &[1, 2]), Ok(ClientMsg::Ping));
    assert_eq!(decode(0x6A, &[]), Ok(ClientMsg::ContentsRuleList));
    assert_eq!(decode(24, &[]), Ok(ClientMsg::WorldInfoList));
    assert_eq!(
        decode(103, &[]),
        Ok(ClientMsg::PcCafeMileageFeverTimeScheduleList)
    );
}

#[test]
fn decode_bypass_switches_the_command() {
    assert_eq!(
        decode(12, &[7, 8]),
        Ok(ClientMsg::Bypass {
            lobby_d_cmd: 23,
            body: &[7, 8],
        })
    );
    assert_eq!(
        decode(98, &[]),
        Ok(ClientMsg::Bypass {
            lobby_d_cmd: 106,
            body: &[],
        })
    );
    // PARITY: 33 is a bypass entry with no case in the switch table.
    assert_eq!(
        decode(33, &[1]),
        Ok(ClientMsg::Bypass {
            lobby_d_cmd: 0,
            body: &[1],
        })
    );
}

#[test]
fn decode_unknown_command() {
    // 41 has a case in the switch table but no entry in the handler lists.
    assert_eq!(decode(41, &[]), Ok(ClientMsg::Unknown { cmd: 41 }));
    assert_eq!(decode(0, &[]), Ok(ClientMsg::Unknown { cmd: 0 }));
    assert_eq!(decode(0x6E, &[]), Ok(ClientMsg::Unknown { cmd: 0x6E }));
    assert_eq!(decode(0xFFFF, &[1]), Ok(ClientMsg::Unknown { cmd: 0xFFFF }));
}

#[test]
fn decode_truncated_body() {
    let e = decode(1, &[0x3A]).unwrap_err();
    assert_eq!(
        (e.kind, e.error.kind),
        (ClientMsgKind::Hello, DecodeErrorKind::Truncated)
    );
    let e = decode(3, &[0; 31]).unwrap_err();
    assert_eq!(
        (e.kind, e.error.kind),
        (ClientMsgKind::LoginWithNPToken, DecodeErrorKind::Truncated)
    );
    let e = decode(6, &[0; 15]).unwrap_err();
    assert_eq!(
        (e.kind, e.error.kind),
        (ClientMsgKind::LoginWithLobbyToken, DecodeErrorKind::Truncated)
    );
}

#[test]
fn encode_plain_packets() {
    let reason = FailReason(0x0105);
    let cases: [(ServerMsg<'_>, Vec<u8>); 11] = [
        (
            ServerMsg::HelloOk {
                handshake_data: &[1, 2, 3],
            },
            plain(2, &[3, 0, 1, 2, 3]),
        ),
        (ServerMsg::ContentsRuleListFail { reason }, plain(0x6C, &[5, 1])),
        (
            ServerMsg::ContentsRuleReloadNotify {
                config_reload_count: 0x0102_0304,
            },
            plain(0x6D, &[4, 3, 2, 1]),
        ),
        (ServerMsg::LoginWithNPTokenFail { reason }, plain(5, &[5, 1])),
        (ServerMsg::LoginWithLobbyTokenFail { reason }, plain(8, &[5, 1])),
        // PARITY: the world list fail is `LobbyGate_GetWaitInfoFailCmd` (0x13).
        (ServerMsg::GetWorldInfoListFail { reason }, plain(0x13, &[5, 1])),
        (
            ServerMsg::GetPcCafeMileageFeverTimeScheduleListFail { reason },
            plain(105, &[5, 1]),
        ),
        (ServerMsg::KickNotify { reason: 3 }, plain(10, &[3])),
        (
            ServerMsg::AnnounceNotify {
                message: w(b"B\0z\0"),
            },
            plain(11, &[2, 0, 0x42, 0, 0x7A, 0]),
        ),
        (
            ServerMsg::GetEnterWorldTokenOk {
                lobby_token: 0x0807_0605_0403_0201,
            },
            plain(0x0E, &[1, 2, 3, 4, 5, 6, 7, 8]),
        ),
        (
            ServerMsg::Bypass {
                lobby_d_cmd: 39,
                body: &[9, 8],
            },
            plain(31, &[9, 8]),
        ),
    ];
    for (msg, want) in cases {
        assert_eq!(encode(&msg).unwrap(), want, "{}", msg.name());
    }
}

#[test]
fn encode_bypass_switches_the_command() {
    let bypass = |lobby_d_cmd, body| ServerMsg::Bypass { lobby_d_cmd, body };
    assert_eq!(encode(&bypass(26, &[])).unwrap(), plain(15, &[]));
    assert_eq!(encode(&bypass(110, &[1])).unwrap(), plain(102, &[1]));
    // PARITY: 42 and 43 have no case in the C++ table. The client gets command 0.
    assert_eq!(encode(&bypass(42, &[4])).unwrap(), plain(0, &[4]));
    assert_eq!(encode(&bypass(43, &[])).unwrap(), plain(0, &[]));
}

#[test]
fn encode_contents_rule_list_ok() {
    let options = [
        ContentsRuleOption {
            name: "dummy-data",
            value: ContentsRuleValue::Int(123),
        },
        ContentsRuleOption {
            name: "enable-play-warrior",
            value: ContentsRuleValue::Bool(true),
        },
        ContentsRuleOption {
            name: "enable-fish-system",
            value: ContentsRuleValue::Bool(false),
        },
    ];
    let msg = ServerMsg::ContentsRuleListOk {
        config_reload_count: 3,
        options: &options,
    };
    let payload = cat(&[
        &[65, 0, 0, 0, 3, 0, 0, 0, 5, 0],
        &blob(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><config major-version=\"65\" minor-version=\"0\" \
             module=\"contents-rule-config\" release-module=\"LocalizationData\" release-side=\"client\">",
        ),
        &blob("<option name='dummy-data' value='123'/>"),
        &blob("<option name='enable-play-warrior' value='yes'/>"),
        &blob("<option name='enable-fish-system' value='no'/>"),
        &blob("</config>"),
    ]);
    assert_eq!(encode(&msg).unwrap(), fragment(0x6B, &payload));
}

/// `LobbyLobbyGate_StartSessionWithNPTokenOk` after `"hi"`: the head
/// `qQoih`, 0 grade levels, 0 grades, the tail `Qqi` and the exp info `qiq`.
const NP_TOKEN_OK: [u8; 68] = [
    1, 2, 3, 4, 5, 6, 7, 8, // cli_key
    1, // create_initial_user_name
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
    0x1F, // info_gate_token
    0x7F, 0, 0, 1, // info_gate_pub_addr
    0x39, 0x30, // info_gate_pub_port
    0, 0, // grade level count
    0, 0, // grade count
    1, // teen
    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, // closest_end_time
    2, 0, 0, 0, // remain_jumping_character_creation_quota
    0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, // exp
    0x41, 0x42, 0x43, 0x44, // exp_quota_per_day
    0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, // last_update_time
];

#[test]
fn encode_login_with_np_token_ok() {
    let msg = ServerMsg::LoginWithNPTokenOk {
        lobby_d: &NP_TOKEN_OK,
        broadcast_key: &[0xB1, 0xB2],
    };
    // The client packet has the same fields, then the key (format `K`).
    let payload = cat(&[&NP_TOKEN_OK, &[2, 0, 0xB1, 0xB2]]);
    assert_eq!(encode(&msg).unwrap(), fragment(4, &payload));
}

#[test]
fn encode_login_with_lobby_token_ok() {
    let lobby_d = [
        1, 2, 3, 4, 5, 6, 7, 8, // cli_key
        1, 0, // grade level count
        1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // grade level
        0, 0, // grade count
        9, 0, 0, 0, // quota
        0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x41, 0x42, 0x43, 0x44, 0x51, 0x52, 0x53, 0x54, 0x55,
        0x56, 0x57, 0x58, // exp info
    ];
    let msg = ServerMsg::LoginWithLobbyTokenOk {
        lobby_d: &lobby_d,
        broadcast_key: &[0xB1],
    };
    let payload = cat(&[&lobby_d, &[1, 0, 0xB1]]);
    assert_eq!(encode(&msg).unwrap(), fragment(7, &payload));
}

#[test]
fn encode_get_world_info_list_ok_drops_the_internal_fields() {
    let lobby_d = [
        1, 0, // world count
        0x4D, 0x04, // world_id 1101
        2, 0, // world_cluster_id
        1, 0, 0x41, 0, // world_name "A"
        3, 4, // world_type, play_type
        10, 0, 0, 1, // public_address
        192, 168, 0, 1, // internal_address: not for the client
        0x39, 0x30, // public_port
        0x3A, 0x30, // mobile_port: not for the client
        7, 0, 0, 0, // world_score
        1, 2, 3, 4, 5, 6, 7, // world_live .. crowdness
    ];
    let payload = [
        1, 0, 0x4D, 0x04, 2, 0, 1, 0, 0x41, 0, 3, 4, 10, 0, 0, 1, 0x39, 0x30, 7, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7,
    ];
    let msg = ServerMsg::GetWorldInfoListOk { lobby_d: &lobby_d };
    assert_eq!(encode(&msg).unwrap(), fragment(0x19, &payload));
}

#[test]
fn encode_get_pc_cafe_mileage_fever_time_schedule_list_ok() {
    // The head `QQq` and 0 schedules: the client packet has the same fields.
    let lobby_d = [1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0];
    let msg = ServerMsg::GetPcCafeMileageFeverTimeScheduleListOk { lobby_d: &lobby_d };
    assert_eq!(encode(&msg).unwrap(), fragment(104, &lobby_d));
}

#[test]
fn encode_get_character_info_list_ok_drops_the_client_key() {
    let lobby_d = [
        9, 9, 9, 9, 9, 9, 9, 9, // cli_key: not for the client
        1, 2, 3, 4, 5, 6, 7, 8, // now
        0xC4, 0xFF, // time_zone_bias
        0, 0, // character count
    ];
    let msg = ServerMsg::GetCharacterInfoListOk { lobby_d: &lobby_d };
    assert_eq!(encode(&msg).unwrap(), fragment(0x1C, &lobby_d[8..]));
}

#[test]
fn encode_the_lists_drop_the_client_key() {
    let key = [9, 9, 9, 9, 9, 9, 9, 9];
    let goods = cat(&[&key, &[0, 0]]);
    assert_eq!(
        encode(&ServerMsg::ListGoodsOk { lobby_d: &goods }).unwrap(),
        fragment(0x3C, &[0, 0])
    );
    let take = cat(&[&key, &[1, 2, 3, 4, 5, 6, 7, 8, 0, 0]]);
    assert_eq!(
        encode(&ServerMsg::TakeGoodsOk { lobby_d: &take }).unwrap(),
        fragment(0x3F, &take[8..])
    );
    let items = cat(&[&key, &[1, 2, 0, 0, 0, 0, 0]]);
    assert_eq!(
        encode(&ServerMsg::ListLobbyServiceItemInfoOk { lobby_d: &items }).unwrap(),
        fragment(0x42, &items[8..])
    );
    let entries = cat(&[&key, &[0, 0]]);
    assert_eq!(
        encode(&ServerMsg::GetServiceEntryListOk { lobby_d: &entries }).unwrap(),
        fragment(0x48, &[0, 0])
    );
}

#[test]
fn encode_error_keeps_the_list() {
    let mut list = vec![1, 0, 9];
    // The input is truncated.
    let msg = ServerMsg::GetCharacterInfoListOk { lobby_d: &[1, 2, 3] };
    assert!(matches!(
        R2019.encode(&msg, &mut list),
        Err(EncodeError::Input(e)) if e.kind == DecodeErrorKind::Truncated
    ));
    // A negative repeat count.
    let msg = ServerMsg::ListGoodsOk {
        lobby_d: &[0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF],
    };
    assert!(matches!(
        R2019.encode(&msg, &mut list),
        Err(EncodeError::Input(e)) if e.kind == DecodeErrorKind::BadLength
    ));
    // The body does not fit in one frame.
    let big = vec![0; 4000];
    let msg = ServerMsg::HelloOk { handshake_data: &big };
    assert_eq!(
        R2019.encode(&msg, &mut list),
        Err(EncodeError::Wire(contract::EncodeError::Overflow))
    );
    assert_eq!(list, [1, 0, 9]);
}
