//! The byte compare of the stand-in packets (`packets`) with the `proto`
//! packets. It guards the proto swap (integration 1).

use contract::wire::MAX_BODY;
use contract::{Command, Decode, Encode, Reader, Writer};
use proto::cache_gate as new;
use proto::{Fields, Rest};

use crate::packets as old;

fn body<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
    buf
}

fn old_header() -> old::OuterWorldDdataHeader {
    old::OuterWorldDdataHeader {
        from_wid: 0xF102,
        to_wid: 0x0304,
        tid: 0xF112_1314_1516_1718,
        hint: 0xF122,
        reserved: 0xF132_3334_3536_3738,
    }
}

fn new_header() -> new::OuterWorldDdataHeader {
    new::OuterWorldDdataHeader {
        from_wid: 0xF102,
        to_wid: 0x0304,
        tid: 0xF112_1314_1516_1718,
        hint: 0xF122,
        reserved: 0xF132_3334_3536_3738,
    }
}

#[test]
fn cache_gate_command_ids_same() {
    use new::CacheGatePacketCommand as N;
    use old::CacheGatePacketCommand as O;
    assert_eq!(O::CacheGate_HelloCmd.0, N::CACHE_GATE_HELLO_CMD.0);
    assert_eq!(O::CacheGate_HelloOkCmd.0, N::CACHE_GATE_HELLO_OK_CMD.0);
    assert_eq!(O::CacheGate_HelloFailCmd.0, N::CACHE_GATE_HELLO_FAIL_CMD.0);
    assert_eq!(O::CacheGate_RelayCmd.0, N::CACHE_GATE_RELAY_CMD.0);
    assert_eq!(O::CacheGate_RelayFailCmd.0, N::CACHE_GATE_RELAY_FAIL_CMD.0);
    assert_eq!(O::CacheGate_RelayInvalidCmd.0, N::CACHE_GATE_RELAY_INVALID_CMD.0);
    assert_eq!(
        O::CacheGate_TheOtherSideListReqCmd.0,
        N::CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD.0
    );
    assert_eq!(
        O::CacheGate_TheOtherSideListAckCmd.0,
        N::CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD.0
    );
    assert_eq!(
        O::CacheGate_FragmentRelayCmd.0,
        N::CACHE_GATE_FRAGMENT_RELAY_CMD.0
    );
    assert_eq!(O::CACHEGATE_CMD_MAX.0, N::CACHEGATE_CMD_MAX.0);
    for v in 0..=0xC {
        assert!(new::CacheGateFailReason(v).name().is_some());
    }
    assert_eq!(
        old::CacheGateFailReason::CACHEGATE_GLOBAL_MAX.0,
        new::CacheGateFailReason::CACHEGATE_GLOBAL_MAX.0
    );
    assert_eq!(
        old::CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION.0,
        new::CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION.0
    );
    assert_eq!(
        old::CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE.0,
        new::CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE.0
    );
}

#[test]
fn cache_gate_hello_same_bytes() {
    let o = old::CacheGateHello {
        packet_version: 4,
        economy_packet_version: 10,
        wid: 0xF234,
    };
    let n = new::CacheGateHello {
        packet_version: 4,
        economy_packet_version: 10,
        wid: 0xF234_u16.cast_signed(),
    };
    assert_eq!(old::CacheGateHello::CMD, new::CacheGateHello::CMD);
    let (ob, nb) = (body(&o), body(&n));
    assert_eq!(ob, nb);
    assert_eq!(new::CacheGateHello::decode(&mut Reader::new(&ob)).unwrap(), n);
    assert_eq!(old::CacheGateHello::decode(&mut Reader::new(&nb)).unwrap(), o);
}

#[test]
fn cache_gate_hello_ok_and_fail_same_bytes() {
    assert_eq!(old::CacheGateHelloOk::CMD, new::CacheGateHelloOk::CMD);
    assert_eq!(body(&old::CacheGateHelloOk), body(&new::CacheGateHelloOk {}));
    let o = old::CacheGateHelloFail {
        reason: old::CacheGateFailReason(0xF007),
    };
    let n = new::CacheGateHelloFail {
        fail_reason: new::CacheGateFailReason(0xF007),
    };
    assert_eq!(old::CacheGateHelloFail::CMD, new::CacheGateHelloFail::CMD);
    let (ob, nb) = (body(&o), body(&n));
    assert_eq!(ob, nb);
    assert_eq!(new::CacheGateHelloFail::decode(&mut Reader::new(&ob)).unwrap(), n);
    assert_eq!(old::CacheGateHelloFail::decode(&mut Reader::new(&nb)).unwrap(), o);
}

#[test]
fn outer_world_ddata_header_same_bytes() {
    let ob = body(&old_header());
    let mut nb = Vec::new();
    new_header().fields(&mut Writer::new(&mut nb, MAX_BODY)).unwrap();
    assert_eq!(ob, nb);
    assert_eq!(old::OuterWorldDdataHeader::SIZE, new::OuterWorldDdataHeader::SIZE);
    assert_eq!(
        new::OuterWorldDdataHeader::decode(&mut Reader::new(&ob)).unwrap(),
        new_header()
    );
    assert_eq!(
        old::OuterWorldDdataHeader::decode(&mut Reader::new(&nb)).unwrap(),
        old_header()
    );
}

#[test]
fn cache_gate_relay_same_bytes() {
    let o = old::CacheGateRelay {
        header: old_header(),
        data: &[0xAA, 0xBB],
    };
    let h = new_header();
    let n = new::CacheGateRelay {
        from_wid: h.from_wid.cast_signed(),
        to_wid: h.to_wid.cast_signed(),
        relay_tid: h.tid.cast_signed(),
        hint: h.hint.cast_signed(),
        reserved: h.reserved.cast_signed(),
        payload: Rest(&[0xAA, 0xBB]),
    };
    assert_eq!(old::CacheGateRelay::CMD, new::CacheGateRelay::CMD);
    let (ob, nb) = (body(&o), body(&n));
    assert_eq!(ob, nb);
    assert_eq!(new::CacheGateRelay::decode(&mut Reader::new(&ob)).unwrap(), n);
    assert_eq!(old::CacheGateRelay::decode(&mut Reader::new(&nb)).unwrap(), o);
    // The CacheGate core reads only the header of a relay.
    assert_eq!(
        new::OuterWorldDdataHeader::decode(&mut Reader::new(&ob)).unwrap(),
        h
    );
}

#[test]
fn cache_gate_relay_fail_same_bytes() {
    let o = old::CacheGateRelayFail {
        header: old_header(),
        reason: old::CacheGateFailReason(0xF008),
    };
    let h = new_header();
    let n = new::CacheGateRelayFail {
        from_wid: h.from_wid.cast_signed(),
        to_wid: h.to_wid.cast_signed(),
        relay_tid: h.tid.cast_signed(),
        hint: h.hint.cast_signed(),
        reserved: h.reserved.cast_signed(),
        relay_fail_reason: new::CacheGateFailReason(0xF008),
    };
    assert_eq!(old::CacheGateRelayFail::CMD, new::CacheGateRelayFail::CMD);
    let (ob, nb) = (body(&o), body(&n));
    assert_eq!(ob, nb);
    assert_eq!(new::CacheGateRelayFail::decode(&mut Reader::new(&ob)).unwrap(), n);
    assert_eq!(old::CacheGateRelayFail::decode(&mut Reader::new(&nb)).unwrap(), o);
}

#[test]
fn cache_gate_fragment_relay_same_bytes() {
    let mut data = body(&old_header());
    data.push(0xCC);
    for remain in [23, -1, 0] {
        let o = old::CacheGateFragmentRelay { remain, data: &data };
        let n = new::CacheGateFragmentRelay {
            remain,
            data: Rest(&data),
        };
        assert_eq!(old::CacheGateFragmentRelay::CMD, new::CacheGateFragmentRelay::CMD);
        let (ob, nb) = (body(&o), body(&n));
        assert_eq!(ob, nb);
        let back = new::CacheGateFragmentRelay::decode(&mut Reader::new(&ob)).unwrap();
        assert_eq!(back, n);
        assert_eq!(
            old::CacheGateFragmentRelay::decode(&mut Reader::new(&nb)).unwrap(),
            o
        );
        assert_eq!(
            new::OuterWorldDdataHeader::decode(&mut Reader::new(back.data.0)).unwrap(),
            new_header()
        );
    }
}
