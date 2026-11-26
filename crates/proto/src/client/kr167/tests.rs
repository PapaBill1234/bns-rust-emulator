//! Fixed byte vectors for the `kr167` dialect (STYLE R17). The expected bytes
//! are written by hand from the 167 TSV field lists
//! (`bns-client-lift/Docs/Packets/lobby-commands.tsv`), not with the encoder under test.

use contract::Frame;
use contract::wire::DecodeErrorKind;

use super::super::{
    ClientCaps, ClientDialect, ClientMsg, DialectId, EncodeError, FailReason, ServerMsg, dialect,
};
use super::Kr167;

fn encode(msg: &ServerMsg<'_>) -> Result<Vec<u8>, EncodeError> {
    let mut list = Vec::new();
    Kr167.encode(msg, &mut list)?;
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

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

const CLI_KEY: [u8; 8] = [9, 9, 9, 9, 9, 9, 9, 9];
const SLOT: [u8; 16] = [
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
];

/// `LD_CharacterInfo` up to `state` (TSV rows 28, 31 and 37): the same bytes in LobbyD and in 167.
fn character_head() -> Vec<u8> {
    cat(&[
        &[1, 2, 3, 4, 5, 6, 7, 8],                         // pc_id
        &SLOT,                                             // slot_id
        &[0x4D, 0x04],                                     // world_id 1101
        &[1, 0, 0x41, 0],                                  // character_name "A"
        &[2, 0, 0xC1, 0xC2],                               // showcase_data
        &[0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28], // last_play_end_date
        &[3],                                              // state
    ])
}

#[test]
fn dialect_kr167_has_its_values() {
    let d = dialect(DialectId::Kr167);
    assert_eq!(d.id(), DialectId::Kr167);
    assert_eq!(d.packet_version(), 49);
    assert_eq!(d.caps(), &ClientCaps::ALL);
}

#[test]
fn decode_hello_49() {
    // TSV row 1: packet_version:i16 handshake_param:vbin.
    assert_eq!(
        Kr167.decode(Frame {
            cmd: 1,
            body: &[0x31, 0x00, 0x02, 0x00, 0xAA, 0xBB],
        }),
        Ok(ClientMsg::Hello {
            packet_version: 49,
            handshake_data: &[0xAA, 0xBB],
        })
    );
}

#[test]
fn decode_is_the_r2019_decode() {
    // Client 20 goes to LobbyD 31 with no change of the body.
    assert_eq!(
        Kr167.decode(Frame { cmd: 20, body: &[7] }),
        Ok(ClientMsg::Bypass {
            lobby_d_cmd: 31,
            body: &[7],
        })
    );
    assert_eq!(
        Kr167.decode(Frame { cmd: 0x6D, body: &[] }),
        Ok(ClientMsg::Unknown { cmd: 0x6D })
    );
}

#[test]
fn encode_login_with_np_token_ok_has_no_exp_info() {
    let lobby_d = [
        1, 2, 3, 4, 5, 6, 7, 8, // cli_key
        1, // create_initial_user_name
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
        0x1F, // info_gate_token
        0x7F, 0, 0, 1, // info_gate_pub_addr
        0x39, 0x30, // info_gate_pub_port
        1, 0, // grade level count
        1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // grade level
        1, 0, // grade count
        6, 0, 0, 0, 7, 0, 0, 0, 1, 8, 0, 0, 0, // key, id, activation, count
        0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, // effective_from
        0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, // effective_to
        1,    // teen
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, // closest_end_time
        2, 0, 0, 0, // remain_jumping_character_creation_quota
        0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, // exp: not for 167
        0x41, 0x42, 0x43, 0x44, // exp_quota_per_day: not for 167
        0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, // last_update_time: not for 167
    ];
    // TSV row 4: cli_key, create_initial_user_name, infogate_token, infogate_address,
    // infogate_port, grade_level, grade_list, teen, closest_end_time, quota, broadcast_key.
    let payload = [
        1, 2, 3, 4, 5, 6, 7, 8, // cli_key
        1, // create_initial_user_name
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
        0x1F, // infogate_token
        0x7F, 0, 0, 1, // infogate_address
        0x39, 0x30, // infogate_port
        1, 0, // grade_level count
        1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // LD_GradeLevelInfo
        1, 0, // grade_list count
        6, 0, 0, 0, 7, 0, 0, 0, 1, 8, 0, 0, 0, // LD_GradeInfo
        0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, //
        0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, //
        1,    // teen
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, // closest_end_time
        2, 0, 0, 0, // remain_jumping_character_creation_quota
        2, 0, 0xB1, 0xB2, // broadcast_key
    ];
    let msg = ServerMsg::LoginWithNPTokenOk {
        lobby_d: &lobby_d,
        broadcast_key: &[0xB1, 0xB2],
    };
    assert_eq!(encode(&msg).unwrap(), fragment(4, &payload));
}

#[test]
fn encode_login_with_lobby_token_ok_has_no_exp_info() {
    let lobby_d = [
        1, 2, 3, 4, 5, 6, 7, 8, // cli_key
        1, 0, // grade level count
        1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // grade level
        0, 0, // grade count
        9, 0, 0, 0, // quota
        0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x41, 0x42, 0x43, 0x44, 0x51, 0x52, 0x53, 0x54, 0x55,
        0x56, 0x57, 0x58, // exp info: not for 167
    ];
    // TSV row 7: cli_key, grade_level, grade_list, quota, broadcast_key.
    let payload = [
        1, 2, 3, 4, 5, 6, 7, 8, // cli_key
        1, 0, // grade_level count
        1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // LD_GradeLevelInfo
        0, 0, // grade_list count
        9, 0, 0, 0, // remain_jumping_character_creation_quota
        1, 0, 0xB1, // broadcast_key
    ];
    let msg = ServerMsg::LoginWithLobbyTokenOk {
        lobby_d: &lobby_d,
        broadcast_key: &[0xB1],
    };
    assert_eq!(encode(&msg).unwrap(), fragment(7, &payload));
}

#[test]
fn encode_get_character_info_list_ok_has_no_head_and_no_jumping_state() {
    let lobby_d = cat(&[
        &CLI_KEY,                  // cli_key: not for the client
        &[1, 2, 3, 4, 5, 6, 7, 8], // now: not for 167
        &[0xC4, 0xFF],             // time_zone_bias: not for 167
        &[2, 0],                   // character count
        &character_head(),
        &[4],          // jumping_character_state: not for 167
        &[5, 0, 0, 0], // delete_remain_time
        &character_head(),
        &[0],          // jumping_character_state: not for 167
        &[6, 0, 0, 0], // delete_remain_time
    ]);
    // TSV row 28: repeat LD_CharacterInfo{pc_id, slot_id, world_id, character_name,
    // showcase_data, last_play_end_date, state, delete_remain_time}.
    let payload = cat(&[
        &[2, 0], // character_info_list count
        &[1, 2, 3, 4, 5, 6, 7, 8],
        &SLOT,
        &[0x4D, 0x04, 1, 0, 0x41, 0, 2, 0, 0xC1, 0xC2],
        &[0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 3],
        &[5, 0, 0, 0],
        &[1, 2, 3, 4, 5, 6, 7, 8],
        &SLOT,
        &[0x4D, 0x04, 1, 0, 0x41, 0, 2, 0, 0xC1, 0xC2],
        &[0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 3],
        &[6, 0, 0, 0],
    ]);
    let msg = ServerMsg::GetCharacterInfoListOk { lobby_d: &lobby_d };
    assert_eq!(encode(&msg).unwrap(), fragment(0x1C, &payload));
}

#[test]
fn encode_get_character_info_list_ok_with_no_character() {
    let lobby_d = cat(&[&CLI_KEY, &[1, 2, 3, 4, 5, 6, 7, 8], &[0xC4, 0xFF], &[0, 0]]);
    let msg = ServerMsg::GetCharacterInfoListOk { lobby_d: &lobby_d };
    assert_eq!(encode(&msg).unwrap(), fragment(0x1C, &[0, 0]));
}

#[test]
fn bypass_39_is_client_31_with_no_jumping_state() {
    // LobbyD 39 after cli_key: "qohsbqQQi".
    let body = cat(&[&character_head(), &[4], &[5, 0, 0, 0]]);
    // TSV row 31: LD_CharacterInfo.
    let expected = cat(&[
        &[1, 2, 3, 4, 5, 6, 7, 8],
        &SLOT,
        &[0x4D, 0x04, 1, 0, 0x41, 0, 2, 0, 0xC1, 0xC2],
        &[0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 3],
        &[5, 0, 0, 0], // delete_remain_time
    ]);
    let msg = ServerMsg::Bypass {
        lobby_d_cmd: 39,
        body: &body,
    };
    assert_eq!(encode(&msg).unwrap(), plain(31, &expected));
}

#[test]
fn bypass_45_is_client_37_with_no_jumping_state() {
    // LobbyD 45 after cli_key: "qohsbqQQii" (`SendCreateCharacterOk`: state 1, the
    // jumping state, the literal 0, the quota).
    let body = [
        1, 2, 3, 4, 5, 6, 7, 8, // pc_id
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
        0x1F, // slot
        0x4D, 0x04, // wid
        1, 0, 0x41, 0, // character_name "A"
        2, 0, 0xC1, 0xC2, // showcase_data
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, // last_play_end_date
        1,    // state
        2,    // jumping_character_state: not for 167
        0, 0, 0, 0, // the literal 0
        3, 0, 0, 0, // the quota
    ];
    // TSV row 37: LD_CharacterInfo, then remain_jumping_character_creation_quota.
    let expected = [
        1, 2, 3, 4, 5, 6, 7, 8, // pc_id
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
        0x1F, // slot_id
        0x4D, 0x04, // world_id
        1, 0, 0x41, 0, // character_name
        2, 0, 0xC1, 0xC2, // showcase_data
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, // last_play_end_date
        1,    // state
        0, 0, 0, 0, // delete_remain_time
        3, 0, 0, 0, // remain_jumping_character_creation_quota
    ];
    let msg = ServerMsg::Bypass {
        lobby_d_cmd: 45,
        body: &body,
    };
    assert_eq!(encode(&msg).unwrap(), plain(37, &expected));
}

#[test]
fn bypass_63_is_client_55_with_the_type_only() {
    // LobbyD 63 after cli_key: "Qq".
    let body = [5, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88];
    // TSV row 55: notification_type:i8.
    let msg = ServerMsg::Bypass {
        lobby_d_cmd: 63,
        body: &body,
    };
    assert_eq!(encode(&msg).unwrap(), plain(55, &[5]));
}

#[test]
fn other_bypass_is_a_plain_copy() {
    let bypass = |lobby_d_cmd, body| ServerMsg::Bypass { lobby_d_cmd, body };
    // LobbyD 40 (`GetCharacterInfoFail`) → client 32, no change of the body.
    assert_eq!(encode(&bypass(40, &[1, 2, 3])).unwrap(), plain(32, &[1, 2, 3]));
    assert_eq!(encode(&bypass(110, &[1])).unwrap(), plain(102, &[1]));
    // PARITY: 42 and 43 have no case in the C++ table. The client gets command 0.
    assert_eq!(encode(&bypass(42, &[4])).unwrap(), plain(0, &[4]));
}

#[test]
fn bypass_body_that_does_not_decode_is_an_error() {
    let mut list = vec![1, 0, 9];
    for (lobby_d_cmd, body) in [(39, &character_head()[..]), (45, &[1, 2, 3][..]), (63, &[][..])] {
        let msg = ServerMsg::Bypass { lobby_d_cmd, body };
        assert!(
            matches!(
                Kr167.encode(&msg, &mut list),
                Err(EncodeError::Input(e)) if e.kind == DecodeErrorKind::Truncated
            ),
            "cmd {lobby_d_cmd}"
        );
    }
    assert_eq!(list, [1, 0, 9]);
}

#[test]
fn unchanged_messages_have_the_2019_bytes() {
    assert_eq!(
        encode(&ServerMsg::HelloOk {
            handshake_data: &[0xAA]
        })
        .unwrap(),
        plain(2, &[1, 0, 0xAA])
    );
    assert_eq!(
        encode(&ServerMsg::LoginWithNPTokenFail {
            reason: FailReason::LOBBYGATE_NO_SUCH_SESSION
        })
        .unwrap(),
        plain(5, &[4, 0])
    );
    let lobby_d = cat(&[&CLI_KEY, &[0, 0]]);
    assert_eq!(
        encode(&ServerMsg::ListGoodsOk { lobby_d: &lobby_d }).unwrap(),
        fragment(0x3C, &[0, 0])
    );
}

#[test]
fn encode_error_keeps_the_list() {
    let mut list = vec![1, 0, 9];
    // The exp info is missing: the port reads it, also for 167.
    let msg = ServerMsg::LoginWithLobbyTokenOk {
        lobby_d: &[1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 9, 0, 0, 0],
        broadcast_key: &[],
    };
    assert!(matches!(
        Kr167.encode(&msg, &mut list),
        Err(EncodeError::Input(e)) if e.kind == DecodeErrorKind::Truncated
    ));
    assert_eq!(list, [1, 0, 9]);
}
