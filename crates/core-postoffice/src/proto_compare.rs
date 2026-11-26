//! The byte compare of the old packet types (`crate::packets`) and the `proto` types.
//! This file goes away when the core uses the `proto` types.

use contract::wire::MAX_BODY;
use contract::{Command, Decode, Encode, Reader, WStr, Writer};
use economy::EconomyHeader;
use proto::cache_economy as ce;
use proto::cache_gate as cg;
use proto::post_office as po;
use proto::post_office_service as pos;
use proto::{Fields, Rest};

use crate::packets as old;
use crate::post_context::tests::sample_post;
use crate::post_context::{AttachedItemInfo, PostInfo};

fn body<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
    buf
}

/// Compares one packet pair: the command id, the bytes, and the decode of each type from the bytes of the other.
macro_rules! same {
    ($old:expr, $new:expr) => {{
        let (o, n) = ($old, $new);
        fn cmd<P: Command>(_: &P) -> u16 {
            P::CMD
        }
        fn back<'a, P: Decode<'a>>(_: &P, bytes: &'a [u8]) -> P {
            let mut r = Reader::new(bytes);
            let p = P::decode(&mut r).unwrap();
            assert_eq!(r.remaining(), 0);
            p
        }
        assert_eq!(cmd(&o), cmd(&n));
        let (ob, nb) = (body(&o), body(&n));
        assert_eq!(ob, nb);
        assert_eq!(back(&n, &ob), n);
        assert_eq!(back(&o, &nb), o);
    }};
}

const H: EconomyHeader = EconomyHeader {
    from_wid: 0xF1F2,
    to_wid: 0x0304,
    relay_tid: 0xF5F6_0708_090A_0B0C,
};
const FROM: i16 = 0xF1F2_u16.cast_signed();
const TO: i16 = 0x0304;
const TID: i64 = 0xF5F6_0708_090A_0B0C_u64.cast_signed();
const U: u64 = 0xF122_3344_5566_7788;
const I: i64 = U.cast_signed();

#[test]
fn post_office_packets_same_bytes() {
    same!(
        old::PostOfficeHelloReq {
            postoffice_packet_version: 15,
            postoffice_agent_packet_version: -2,
            economy_common_packet_version: 10,
            agent_wid: 0xF00F,
            connection_type: 0x81,
        },
        po::PostOfficeHelloReq {
            postoffice_packet_version: 15,
            postoffice_agent_packet_version: -2,
            economy_common_packet_version: 10,
            agent_wid: 0xF00F_u16.cast_signed(),
            connection_type: 0x81,
        }
    );
    same!(old::PostOfficeHelloOk {}, po::PostOfficeHelloOk {});
    same!(
        old::PostOfficeHelloFail { fail_reason: 5 },
        po::PostOfficeHelloFail {
            fail_reason: po::PostOfficeFailReason(5)
        }
    );
    same!(
        old::PostOfficeRegisterPostOk { tid: U, post_id: -9 },
        po::PostOfficeRegisterPostOk { tid: I, post_id: -9 }
    );
    same!(
        old::PostOfficeRegisterPostFail {
            tid: U,
            post_id: 0,
            fail_reason: 0xC
        },
        po::PostOfficeRegisterPostFail {
            tid: I,
            post_id: 0,
            fail_reason: po::PostOfficeFailReason(0xC)
        }
    );
    assert_eq!(
        old::cmd::POSTOFFICE_REGISTER_POST_REQ,
        po::PostOfficeRegisterPostReq::CMD
    );
}

#[test]
fn post_office_service_packets_same_bytes() {
    same!(
        old::PostOfficeServiceHelloReq {
            postoffice_service_packet_version: 16,
            economy_common_packet_version: 10,
            wid: 0xF00F,
            ip_address: 0xC0A8_0001,
            port_no: 0xEA60,
        },
        pos::PostOfficeServiceHelloReq {
            postoffice_service_packet_version: 16,
            economy_common_packet_version: 10,
            wid: 0xF00F_u16.cast_signed(),
            ip_address: 0xC0A8_0001_u32.cast_signed(),
            port_no: 0xEA60_u16.cast_signed(),
        }
    );
    same!(old::PostOfficeServiceHelloOk {}, pos::PostOfficeServiceHelloOk {});
    same!(
        old::PostOfficeServiceHelloFail { fail_reason: 9 },
        pos::PostOfficeServiceHelloFail {
            fail_reason: pos::PostOfficeServiceFailReason(9)
        }
    );
    let name = WStr::from_bytes(b"B\0o\0b\0").unwrap();
    same!(
        old::PostOfficeServiceRetrieveCharacterInfoReq {
            game_tid: U,
            target_wid: 0xF00F,
            target_character_name: name,
        },
        pos::PostOfficeServiceRetrieveCharacterInfoReq {
            game_tid: I,
            target_wid: 0xF00F_u16.cast_signed(),
            target_character_name: name,
        }
    );
    same!(
        old::PostOfficeServiceRetrieveCharacterInfoOk {
            game_tid: U,
            result_pc_id: U
        },
        pos::PostOfficeServiceRetrieveCharacterInfoOk {
            game_tid: I,
            result_pc_id: I
        }
    );
    same!(
        old::PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: U,
            fail_reason: 0xE
        },
        pos::PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: I,
            fail_reason: pos::PostOfficeServiceFailReason(0xE)
        }
    );
    same!(
        old::PostOfficeServiceCheckPostCapacityReq {
            game_tid: U,
            target_wid: 0xF00F,
            target_pc_id: U
        },
        pos::PostOfficeServiceCheckPostCapacityReq {
            game_tid: I,
            target_wid: 0xF00F_u16.cast_signed(),
            target_pc_id: I
        }
    );
    same!(
        old::PostOfficeServiceCheckPostCapacityOk { game_tid: U },
        pos::PostOfficeServiceCheckPostCapacityOk { game_tid: I }
    );
    same!(
        old::PostOfficeServiceCheckPostCapacityFail {
            game_tid: U,
            fail_reason: 0x14
        },
        pos::PostOfficeServiceCheckPostCapacityFail {
            game_tid: I,
            fail_reason: pos::PostOfficeServiceFailReason(0x14)
        }
    );
    same!(
        old::PostOfficeServiceRegisterPostOk { tid: U, post_id: -9 },
        pos::PostOfficeServiceRegisterPostOk { tid: I, post_id: -9 }
    );
    same!(
        old::PostOfficeServiceRegisterPostFail {
            tid: U,
            fail_reason: 0x1D
        },
        pos::PostOfficeServiceRegisterPostFail {
            tid: I,
            fail_reason: pos::PostOfficeServiceFailReason(0x1D)
        }
    );
    assert_eq!(
        old::cmd::POSTOFFICE_SERVICE_REGISTER_POST_REQ,
        pos::PostOfficeServiceRegisterPostReq::CMD
    );
}

#[test]
fn cache_gate_packets_same_bytes() {
    same!(
        old::CacheGateHello {
            cachegate_packet_version: 4,
            economy_common_packet_version: 10,
            service_wid: 0xF00F
        },
        cg::CacheGateHello {
            packet_version: 4,
            economy_packet_version: 10,
            wid: 0xF00F_u16.cast_signed()
        }
    );
    same!(
        old::CacheGateHelloFail { fail_reason: 7 },
        cg::CacheGateHelloFail {
            fail_reason: cg::CacheGateFailReason(7)
        }
    );
    use cg::CacheGatePacketCommand as C;
    assert_eq!(old::cmd::CACHEGATE_HELLO_OK, C::CACHE_GATE_HELLO_OK_CMD.0);
    assert_eq!(old::cmd::CACHEGATE_RELAY, C::CACHE_GATE_RELAY_CMD.0);
    assert_eq!(old::cmd::CACHEGATE_RELAY_FAIL, C::CACHE_GATE_RELAY_FAIL_CMD.0);
    assert_eq!(
        old::cmd::CACHEGATE_RELAY_INVALID,
        C::CACHE_GATE_RELAY_INVALID_CMD.0
    );
    assert_eq!(
        old::cmd::CACHEGATE_THE_OTHER_SIDE_LIST_REQ,
        C::CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD.0
    );
    assert_eq!(
        old::cmd::CACHEGATE_THE_OTHER_SIDE_LIST_ACK,
        C::CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD.0
    );
    assert_eq!(
        old::cmd::CACHEGATE_FRAGMENT_RELAY,
        C::CACHE_GATE_FRAGMENT_RELAY_CMD.0
    );
    assert_eq!(old::CACHEGATE_PACKET_VERSION, 4);
}

/// The relay header of the `economy` crate and of `proto::cache_gate` give the same bytes.
#[test]
fn relay_header_same_bytes() {
    let o = economy::RelayHeader {
        from_wid: H.from_wid,
        to_wid: H.to_wid,
        relay_tid: H.relay_tid,
        hint: 0xF413,
        reserved: U,
    };
    let n = cg::OuterWorldDdataHeader {
        from_wid: H.from_wid,
        to_wid: H.to_wid,
        tid: H.relay_tid,
        hint: 0xF413,
        reserved: U,
    };
    let mut ob = Vec::new();
    o.encode(&mut Writer::new(&mut ob, MAX_BODY)).unwrap();
    let mut nb = Vec::new();
    n.fields(&mut Writer::new(&mut nb, MAX_BODY)).unwrap();
    assert_eq!(ob, nb);
    assert_eq!(
        cg::OuterWorldDdataHeader::decode(&mut Reader::new(&ob)).unwrap(),
        n
    );
    assert_eq!(economy::RelayHeader::decode(&mut Reader::new(&nb)).unwrap(), o);
    // The relay fail and the relay invalid packets: the old code reads the header and then `u16` values.
    let fail = cg::CacheGateRelayFail {
        from_wid: FROM,
        to_wid: TO,
        relay_tid: TID,
        hint: 0xF413_u16.cast_signed(),
        reserved: I,
        relay_fail_reason: cg::CacheGateFailReason(8),
    };
    let mut expect = ob.clone();
    expect.extend_from_slice(&8u16.to_le_bytes());
    assert_eq!(body(&fail), expect);
    let invalid = cg::CacheGateRelayInvalid {
        from_wid: FROM,
        to_wid: TO,
        relay_tid: TID,
        hint: 0xF413_u16.cast_signed(),
        reserved: I,
        invalid_to_wid: 0x0102,
        relay_invalid_reason: 0xB,
    };
    let mut expect = ob;
    expect.extend_from_slice(&[2, 1, 0xB, 0]);
    assert_eq!(body(&invalid), expect);
    // A relay: the header, then the payload.
    let relay = cg::CacheGateRelay {
        from_wid: FROM,
        to_wid: TO,
        relay_tid: TID,
        hint: 0xF413_u16.cast_signed(),
        reserved: I,
        payload: Rest(&[9, 8, 7]),
    };
    let mut expect = nb;
    expect.extend_from_slice(&[9, 8, 7]);
    assert_eq!(body(&relay), expect);
}

#[test]
fn cache_economy_packets_same_bytes() {
    same!(
        old::CacheEconomyPing {
            header: H,
            ping_seq: U
        },
        ce::CacheEconomyPingReq {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            ping_seq: I
        }
    );
    same!(
        old::CacheEconomyPingOk {
            header: H,
            ping_seq: U
        },
        ce::CacheEconomyPingOk {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            ping_seq: I
        }
    );
    same!(
        old::CacheEconomyPingFail {
            header: H,
            ping_seq: U,
            fail_reason: 5
        },
        ce::CacheEconomyPingFail {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            ping_seq: I,
            fail_reason: ce::CacheEconomyFailReason(5)
        }
    );
    // The old request type has no decode.
    let units = [0x42, 0x6F, 0x62];
    let o = old::CacheEconomyRetrieveCharacterInfo {
        header: H,
        game_tid: U,
        target_character_name: &units,
    };
    let n = ce::CacheEconomyRetrieveCharacterInfoReq {
        from_wid: FROM,
        to_wid: TO,
        relay_tid: TID,
        game_tid: I,
        target_character_name: WStr::from_bytes(b"B\0o\0b\0").unwrap(),
    };
    assert_eq!(
        old::CacheEconomyRetrieveCharacterInfo::CMD,
        ce::CacheEconomyRetrieveCharacterInfoReq::CMD
    );
    assert_eq!(body(&o), body(&n));
    assert_eq!(
        ce::CacheEconomyRetrieveCharacterInfoReq::decode(&mut Reader::new(&body(&o))).unwrap(),
        n
    );
    same!(
        old::CacheEconomyRetrieveCharacterInfoOk {
            header: H,
            game_tid: U,
            result_pc_id: U
        },
        ce::CacheEconomyRetrieveCharacterInfoOk {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            game_tid: I,
            result_pc_id: I
        }
    );
    same!(
        old::CacheEconomyRetrieveCharacterInfoFail {
            header: H,
            game_tid: U,
            fail_reason: 0xD
        },
        ce::CacheEconomyRetrieveCharacterInfoFail {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            game_tid: I,
            fail_reason: ce::CacheEconomyFailReason(0xD)
        }
    );
    same!(
        old::CacheEconomyCheckPostCapacity {
            header: H,
            game_tid: U,
            target_pc_id: U
        },
        ce::CacheEconomyCheckPostCapacityReq {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            game_tid: I,
            target_pc_id: I
        }
    );
    same!(
        old::CacheEconomyCheckPostCapacityOk {
            header: H,
            game_tid: U
        },
        ce::CacheEconomyCheckPostCapacityOk {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            game_tid: I
        }
    );
    same!(
        old::CacheEconomyCheckPostCapacityFail {
            header: H,
            game_tid: U,
            fail_reason: 0x10
        },
        ce::CacheEconomyCheckPostCapacityFail {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            game_tid: I,
            fail_reason: ce::CacheEconomyFailReason(0x10)
        }
    );
    same!(
        old::CacheEconomyDeliverPostOk { header: H },
        ce::CacheEconomyDeliverPostOk {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID
        }
    );
    same!(
        old::CacheEconomyDeliverPostFail {
            header: H,
            fail_reason: 0x12
        },
        ce::CacheEconomyDeliverPostFail {
            from_wid: FROM,
            to_wid: TO,
            relay_tid: TID,
            fail_reason: ce::CacheEconomyFailReason(0x12)
        }
    );
    use ce::CacheEconomyPacketCommand as C;
    assert_eq!(old::cmd::CACHEECONOMY_FIRST, C::CACHE_ECONOMY_HELLO_REQ_CMD.0 - 1);
    assert_eq!(
        old::cmd::CACHEECONOMY_FIRST + old::cmd::CACHEECONOMY_COUNT,
        C::CACHEECONOMY_CMD_MAX.0
    );
    assert_eq!(
        old::cmd::CACHEECONOMY_DELIVER_POST,
        ce::CacheEconomyDeliverPostReq::CMD
    );
}

/// The fail reasons that the old code sends: the same numbers under the `proto` names.
#[test]
fn fail_reasons_same_values() {
    use old::PostOfficeFailReason as A;
    use old::PostOfficeServiceFailReason as S;
    use po::PostOfficeFailReason as NA;
    use pos::PostOfficeServiceFailReason as NS;
    let agent = [
        (A::POSTOFFICE_NO_ERROR, NA::POSTOFFICE_NO_ERROR),
        (A::POSTOFFICE_UNKNOWN_ERROR, NA::POSTOFFICE_UNKNOWN_ERROR),
        (A::POSTOFFICE_SYSTEM_ERROR, NA::POSTOFFICE_SYSTEM_ERROR),
        (A::POSTOFFICE_DB_ERROR, NA::POSTOFFICE_DB_ERROR),
        (
            A::POSTOFFICE_HELLOFAIL_INVALID_CONNECTION_TYPE,
            NA::POSTOFFICE_HELLOFAIL_INVALID_CONNECTION_TYPE,
        ),
        (
            A::POSTOFFICE_HELLOFAIL_INVALID_PACKET_VERSION,
            NA::POSTOFFICE_HELLOFAIL_INVALID_PACKET_VERSION,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_INVALID_POST_DATA,
            NA::POSTOFFICE_REGISTERPOSTFAIL_INVALID_POST_DATA,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_INVALID_ITEM_DATA,
            NA::POSTOFFICE_REGISTERPOSTFAIL_INVALID_ITEM_DATA,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_INVALID_MONEY_ITEM_DATA,
            NA::POSTOFFICE_REGISTERPOSTFAIL_INVALID_MONEY_ITEM_DATA,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_INVALID_DEFAULT_ITEM_DATA,
            NA::POSTOFFICE_REGISTERPOSTFAIL_INVALID_DEFAULT_ITEM_DATA,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_INVALID_CUSTOM_ITEM_DATA,
            NA::POSTOFFICE_REGISTERPOSTFAIL_INVALID_CUSTOM_ITEM_DATA,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_NO_SUCH_ITEM_TYPE,
            NA::POSTOFFICE_REGISTERPOSTFAIL_NO_SUCH_ITEM_TYPE,
        ),
        (
            A::POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID,
            NA::POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID,
        ),
    ];
    for (o, n) in agent {
        assert_eq!(o.0, n.0);
    }
    // The world port: the old names have `POSTOFFICE_SERVICE_`, the header names have `POSTOFFICESERVICE_`.
    let world = [
        (S::POSTOFFICE_SERVICE_NO_ERROR, NS::POSTOFFICESERVICE_NO_ERROR),
        (
            S::POSTOFFICE_SERVICE_UNKNOWN_ERROR,
            NS::POSTOFFICESERVICE_UNKNOWN_ERROR,
        ),
        (
            S::POSTOFFICE_SERVICE_SYSTEM_ERROR,
            NS::POSTOFFICESERVICE_SYSTEM_ERROR,
        ),
        (S::POSTOFFICE_SERVICE_DB_ERROR, NS::POSTOFFICESERVICE_DB_ERROR),
        (
            S::POSTOFFICE_SERVICE_SERVICE_NOT_AVAILABLE,
            NS::POSTOFFICESERVICE_SERVICE_NOT_AVAILABLE,
        ),
        (
            S::POSTOFFICE_SERVICE_HELLOFAIL_INVALID_PARAMETER,
            NS::POSTOFFICESERVICE_HELLOFAIL_INVALID_PARAMETER,
        ),
        (
            S::POSTOFFICE_SERVICE_HELLOFAIL_POSTOFFICE_SERVICE_PACKET_VERSION_MISMATCH,
            NS::POSTOFFICESERVICE_HELLOFAIL_POSTOFFICE_SERVICE_PACKET_VERSION_MISMATCH,
        ),
        (
            S::POSTOFFICE_SERVICE_HELLOFAIL_ECONOMY_COMMON_PACKET_VERSION_MISMATCH,
            NS::POSTOFFICESERVICE_HELLOFAIL_ECONOMY_COMMON_PACKET_VERSION_MISMATCH,
        ),
        (
            S::POSTOFFICE_SERVICE_HELLOFAIL_WORLD_CONFIG_MISMATCH,
            NS::POSTOFFICESERVICE_HELLOFAIL_WORLD_CONFIG_MISMATCH,
        ),
        (
            S::POSTOFFICE_SERVICE_HELLOFAIL_DUPLICATED_CONNECTION,
            NS::POSTOFFICESERVICE_HELLOFAIL_DUPLICATED_CONNECTION,
        ),
        (
            S::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER,
            NS::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER,
        ),
        (
            S::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC,
            NS::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC,
        ),
        (
            S::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_SAME_WORLD,
            NS::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_SAME_WORLD,
        ),
        (
            S::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT,
            NS::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT,
        ),
        (
            S::POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_WORLD,
            NS::POSTOFFICESERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_WORLD,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_SAME_WORLD,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_SAME_WORLD,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT,
        ),
        (
            S::POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_WORLD,
            NS::POSTOFFICESERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_WORLD,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_SAME_WORLD,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_SAME_WORLD,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_TIMEOUT,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_TIMEOUT,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_POST_DATA,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_POST_DATA,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_ITEM_DATA,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_ITEM_DATA,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_MONEY_ITEM_DATA,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_MONEY_ITEM_DATA,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_DEFAULT_ITEM_DATA,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_DEFAULT_ITEM_DATA,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_CUSTOM_ITEM_DATA,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_INVALID_CUSTOM_ITEM_DATA,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_NO_SUCH_ITEM_TYPE,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_NO_SUCH_ITEM_TYPE,
        ),
        (
            S::POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_DUPLICATED_INVOICE_ID,
            NS::POSTOFFICESERVICE_REGISTERPOSTFAILREASON_DUPLICATED_INVOICE_ID,
        ),
    ];
    for (o, n) in world {
        assert_eq!(o.0, n.0);
    }
}

fn wide(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

fn full_post() -> PostInfo {
    let mut post = sample_post(0xF00F);
    post.post_id = -77;
    post.post_type = -3;
    post.delivery_reason = -4;
    post.post_hint = I;
    post.reserved_hint = [0xA1; 16];
    post.sender_service_type = -5;
    post.sender_wid = 0xF1F1;
    post.sender_pc_id = I;
    post.sender_account_id = [0xB2; 16];
    post.sender_world_name = vec![0x57, 0xAC00];
    post.sender_name = vec![0x53];
    post.items.push(AttachedItemInfo {
        item_no: 2,
        item_type: -3,
        item_category: -2,
        item_instance_id: I,
        item_data_id: -8,
        item_level: -7,
        item_amount: I,
        item_xml_data: vec![0x3C, 0x78, 0x3E],
    });
    post
}

/// The register request: `PostInfo::encode_request` and the `proto` head with the items.
#[test]
fn register_post_req_same_bytes() {
    let post = full_post();
    let mut ob = Vec::new();
    post.encode_request(U, &mut Writer::new(&mut ob, 1 << 16))
        .unwrap();

    let texts = [
        wide(&post.sender_world_name),
        wide(&post.sender_name),
        wide(&post.recipient_name),
        wide(&post.post_title),
        wide(&post.post_message),
    ];
    let w = |i: usize| WStr::from_bytes(&texts[i]).unwrap();
    let head = po::PostOfficeRegisterPostReq {
        tid: I,
        invoice_id: post.invoice_id,
        post_type: post.post_type.cast_unsigned(),
        delivery_reason: post.delivery_reason.cast_unsigned(),
        post_hint: post.post_hint,
        reserved_hint: post.reserved_hint,
        sender_service_type: post.sender_service_type.cast_unsigned(),
        sender_wid: post.sender_wid.cast_signed(),
        sender_pc_id: post.sender_pc_id.cast_unsigned(),
        sender_account_id: post.sender_account_id,
        sender_world_name: w(0),
        sender_name: w(1),
        recipient_wid: post.recipient_wid.cast_signed(),
        recipient_pc_id: post.recipient_pc_id.cast_unsigned(),
        recipient_name: w(2),
        post_title: w(3),
        post_message: w(4),
    };
    let xml: Vec<Vec<u8>> = post.items.iter().map(|i| wide(&i.item_xml_data)).collect();
    let items: Vec<po::PostOfficeAttachedItemInfo<'_>> = post
        .items
        .iter()
        .zip(&xml)
        .map(|(i, xml)| po::PostOfficeAttachedItemInfo {
            item_type: i.item_type.cast_unsigned(),
            item_category: i.item_category.cast_unsigned(),
            item_instance_id: i.item_instance_id.cast_unsigned(),
            item_data_id: i.item_data_id,
            item_level: i.item_level,
            item_amount: i.item_amount,
            item_xml_data: WStr::from_bytes(xml).unwrap(),
        })
        .collect();
    let mut nb = Vec::new();
    {
        let mut w = Writer::new(&mut nb, 1 << 16);
        head.fields(&mut w).unwrap();
        w.u16(2).unwrap();
        for item in &items {
            item.fields(&mut w).unwrap();
        }
    }
    assert_eq!(ob, nb);

    // Both `proto` heads read the old bytes.
    let mut r = Reader::new(&ob);
    assert_eq!(po::PostOfficeRegisterPostReq::decode(&mut r).unwrap(), head);
    assert_eq!(r.u16().unwrap(), 2);
    for item in &items {
        assert_eq!(&po::PostOfficeAttachedItemInfo::decode(&mut r).unwrap(), item);
    }
    assert_eq!(r.remaining(), 0);
    let service = pos::PostOfficeServiceRegisterPostReq::decode(&mut Reader::new(&ob)).unwrap();
    assert_eq!(service.tid, I);
    assert_eq!(service.post_message, head.post_message);
    // The old code reads the `proto` bytes.
    let (tid, _) = crate::post_context::decompose_register_post(&nb);
    assert_eq!(tid, U);
}

/// The deliver request: the old economy header and `PostInfo::encode_deliver`, and the `proto` records.
#[test]
fn deliver_post_req_same_bytes() {
    let post = full_post();
    let mut ob = Vec::new();
    {
        let mut w = Writer::new(&mut ob, 1 << 16);
        H.encode(&mut w).unwrap();
        post.encode_deliver(&mut w).unwrap();
    }
    let texts = [
        wide(&post.sender_world_name),
        wide(&post.sender_name),
        wide(&post.recipient_name),
        wide(&post.post_title),
        wide(&post.post_message),
    ];
    let w = |i: usize| WStr::from_bytes(&texts[i]).unwrap();
    let head = ce::CacheEconomyDeliverPostReq {
        from_wid: FROM,
        to_wid: TO,
        relay_tid: TID,
        post_id: post.post_id,
        post_type: post.post_type.cast_unsigned(),
        delivery_reason: post.delivery_reason.cast_unsigned(),
        invoice_id: post.invoice_id,
        post_hint: post.post_hint,
        reserved_hint: post.reserved_hint,
        sender_service_type: post.sender_service_type.cast_unsigned(),
        sender_wid: post.sender_wid.cast_signed(),
        sender_pc_id: post.sender_pc_id,
        sender_account_id: post.sender_account_id,
        sender_world_name: w(0),
        sender_name: w(1),
        recipient_wid: post.recipient_wid.cast_signed(),
        recipient_pc_id: post.recipient_pc_id,
        recipient_name: w(2),
        post_title: w(3),
        post_message: w(4),
    };
    let mut nb = Vec::new();
    {
        let mut w = Writer::new(&mut nb, 1 << 16);
        head.fields(&mut w).unwrap();
        w.u16(2).unwrap();
        for i in &post.items {
            let xml = wide(&i.item_xml_data);
            ce::CacheEconomyDeliverPostItem {
                item_type: i.item_type.cast_unsigned(),
                item_category: i.item_category.cast_unsigned(),
                item_instance_id: i.item_instance_id,
                item_data_id: i.item_data_id,
                item_level: i.item_level,
                item_amount: i.item_amount,
                item_xml_data: WStr::from_bytes(&xml).unwrap(),
            }
            .fields(&mut w)
            .unwrap();
        }
    }
    assert_eq!(ob, nb);
    assert_eq!(
        ce::CacheEconomyDeliverPostReq::decode(&mut Reader::new(&ob)).unwrap(),
        head
    );
}
