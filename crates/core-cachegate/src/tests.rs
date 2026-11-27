//! Harness tests: one test for each branch of each handler.

use crate::cache_d::{CACHED_STATUS_CLOSED, CACHED_STATUS_HELLO_OK, CachedListEntry, CachedListFile};
use crate::cache_gate::{AddSessionResult, CacheGate, CacheGateConfig, Config, Job, Msg};
use crate::error::{CachedListError, StoreError};
use contract::testing::{Harness, Recorded, session};
use contract::wire::MAX_BODY;
use contract::{
    Address, CloseMode, CloseReason, Encode, Event, LinkId, ListenerId, Origin, SessionId, ShardId,
    ShardInfo, Writer,
};
use core::net::{Ipv4Addr, SocketAddr};
use proto::Rest;
use proto::cache_gate::{
    CacheGateFailReason, CacheGateFragmentRelay, CacheGateHello, CacheGateRelay, CacheGateRelayFail,
    OuterWorldDdataHeader,
};
use std::sync::Arc;

type H = Harness<CacheGate>;
type Rec = Recorded<Msg, Job>;

const GATE_WID: u16 = 900;
const CACHED_WID: u16 = 10;
const CACHED_WID_2: u16 = 11;

fn entry(wid: u16, last: u8, port: u16) -> CachedListEntry {
    CachedListEntry {
        wid,
        addr: Ipv4Addr::new(10, 0, 0, last),
        port,
    }
}

fn config() -> Config {
    Config {
        cache_gate: CacheGateConfig {
            wid: GATE_WID,
            ..CacheGateConfig::default()
        },
        cached_list: vec![entry(CACHED_WID, 1, 20900), entry(CACHED_WID_2, 2, 20900)],
        max_fragment_packet_size: 256,
    }
}

fn body<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
    buf
}

fn peer() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 5000))
}

fn accept(h: &mut H, s: SessionId) {
    let rec = h.feed(Event::Accepted {
        session: s,
        listener: ListenerId(1),
        peer: peer(),
    });
    assert!(rec.is_empty());
}

fn closed(h: &mut H, s: SessionId) -> Vec<Rec> {
    h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    })
}

fn connect(h: &mut H, s: SessionId, wid: u16) -> Vec<Rec> {
    h.feed(Event::Connected {
        session: s,
        link: LinkId(wid),
        first: true,
    })
}

/// Connects the link and gives the hello ok of the CacheD.
fn link_up(h: &mut H, s: SessionId, wid: u16) {
    connect(h, s, wid);
    h.packet(s, 2, &[]);
    assert_eq!(
        h.service.find_cached(wid).map(|c| c.status),
        Some(CACHED_STATUS_HELLO_OK)
    );
}

fn hello(h: &mut H, s: SessionId, wid: u16) -> Vec<Rec> {
    let p = CacheGateHello {
        packet_version: 4,
        economy_packet_version: 10,
        wid: wid.cast_signed(),
    };
    h.packet(s, 1, &body(&p))
}

/// Accepts a client and registers its wid.
fn client(h: &mut H, s: SessionId, wid: u16) {
    accept(h, s);
    assert_eq!(hello(h, s, wid), vec![send(s, 2, vec![])]);
}

fn send(s: SessionId, cmd: u16, body: Vec<u8>) -> Rec {
    Recorded::Send {
        session: s,
        cmd,
        body,
    }
}

fn close(s: SessionId) -> Rec {
    Recorded::Close {
        session: s,
        mode: CloseMode::Graceful,
    }
}

fn hello_fail(s: SessionId, reason: u16) -> Rec {
    send(s, 3, reason.to_le_bytes().to_vec())
}

fn header(from_wid: u16, to_wid: u16) -> OuterWorldDdataHeader {
    OuterWorldDdataHeader {
        from_wid,
        to_wid,
        tid: 0x0102_0304_0506_0708,
        hint: 0x55AA,
        reserved: 0x1122_3344_5566_7788,
    }
}

fn relay_body(from_wid: u16, to_wid: u16, data: &[u8]) -> Vec<u8> {
    let h = header(from_wid, to_wid);
    body(&CacheGateRelay {
        from_wid: h.from_wid.cast_signed(),
        to_wid: h.to_wid.cast_signed(),
        relay_tid: h.tid.cast_signed(),
        hint: h.hint.cast_signed(),
        reserved: h.reserved.cast_signed(),
        payload: Rest(data),
    })
}

fn relay_fail(s: SessionId, from_wid: u16, reason: CacheGateFailReason) -> Rec {
    let h = header(GATE_WID, from_wid);
    send(
        s,
        5,
        body(&CacheGateRelayFail {
            from_wid: h.from_wid.cast_signed(),
            to_wid: h.to_wid.cast_signed(),
            relay_tid: h.tid.cast_signed(),
            hint: h.hint.cast_signed(),
            reserved: h.reserved.cast_signed(),
            relay_fail_reason: reason,
        }),
    )
}

fn fragment(remain: i32, data: &[u8]) -> Vec<u8> {
    body(&CacheGateFragmentRelay {
        remain,
        data: Rest(data),
    })
}

fn shard_harness(id: u16, count: u16) -> H {
    Harness::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(id),
            count,
        },
    )
}

fn sid(shard: u16, slot: u32) -> SessionId {
    SessionId::new(ShardId(shard), slot, 1).unwrap()
}

/// A client wid that `shard` owns (not a CacheD wid).
fn wid_of_shard(h: &H, shard: u16) -> u16 {
    (100..u16::MAX)
        .find(|wid| h.shard.owner_of(u64::from(*wid)) == ShardId(shard))
        .unwrap()
}

fn msg(h: &mut H, from: u16, msg: Msg) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Shard(ShardId(from)),
        msg,
    })
}

// ---------------------------------------------------------------- CacheGate

#[test]
fn init_network_shard_0_connects_all_cached() {
    let mut h = shard_harness(0, 2);
    assert_eq!(
        h.feed(Event::Start),
        vec![
            Recorded::Connect {
                link: LinkId(CACHED_WID)
            },
            Recorded::Connect {
                link: LinkId(CACHED_WID_2)
            },
        ]
    );
    let mut h = shard_harness(1, 2);
    assert!(h.feed(Event::Start).is_empty());
    assert!(h.service.find_cached(CACHED_WID).is_some());
}

#[test]
fn init_duplicate_wid_in_config_keeps_the_first() {
    let mut cfg = config();
    cfg.cached_list.push(entry(CACHED_WID, 9, 1));
    cfg.cached_list.push(entry(0, 9, 1));
    let h = H::new(&cfg);
    assert_eq!(h.service.find_cached(CACHED_WID).unwrap().port, 20900);
    assert!(h.service.find_cached(0).is_none());
    assert_eq!(h.service.wid(), GATE_WID);
}

#[test]
fn on_accept_other_listener_is_closed() {
    let mut h = H::new(&config());
    let rec = h.feed(Event::Accepted {
        session: session(1),
        listener: ListenerId(2),
        peer: peer(),
    });
    assert_eq!(
        rec,
        vec![Recorded::Close {
            session: session(1),
            mode: CloseMode::Abort
        }]
    );
    assert_eq!(h.service.sessions.len(), 0);
}

#[test]
fn on_close_releases_the_wid() {
    let mut h = H::new(&config());
    client(&mut h, session(1), 500);
    assert_eq!(h.service.get_session(500), Some(session(1)));
    assert!(closed(&mut h, session(1)).is_empty());
    assert_eq!(h.service.get_session(500), None);
    assert_eq!(h.service.sessions.len(), 0);
    // A close of a session that the core does not know does nothing.
    assert!(closed(&mut h, session(7)).is_empty());
}

#[test]
fn shutdown_clears_the_tables() {
    let mut h = H::new(&config());
    client(&mut h, session(1), 500);
    assert!(h.feed(Event::Stop).is_empty());
    assert_eq!(h.service.get_session(500), None);
    assert!(h.service.find_cached(CACHED_WID).is_none());
}

#[test]
fn remove_session_all_stops_and_closes_the_links() {
    let mut h = H::new(&config());
    link_up(&mut h, session(3), CACHED_WID);
    link_up(&mut h, session(4), CACHED_WID_2);
    assert_eq!(
        h.feed(Event::Stop),
        vec![
            Recorded::StopReconnect {
                link: LinkId(CACHED_WID)
            },
            close(session(3)),
            Recorded::StopReconnect {
                link: LinkId(CACHED_WID_2)
            },
            close(session(4)),
        ]
    );
    assert!(h.service.find_cached(CACHED_WID).is_none());
    // The close event after the stop finds no `CacheD` and does nothing.
    assert!(closed(&mut h, session(3)).is_empty());
}

#[test]
fn remove_session_all_skips_a_link_of_another_shard() {
    let mut h = shard_harness(1, 2);
    let other = sid(0, 3);
    msg(
        &mut h,
        0,
        Msg::CacheDStatus {
            wid: CACHED_WID,
            status: CACHED_STATUS_HELLO_OK,
            session: Some(other),
        },
    );
    assert!(h.feed(Event::Stop).is_empty());
    assert!(h.service.find_cached(CACHED_WID).is_none());
}

#[test]
fn timer_and_connect_failed_do_nothing() {
    let mut h = H::new(&config());
    assert!(
        h.feed(Event::Timer {
            token: contract::TimerToken(1)
        })
        .is_empty()
    );
    assert!(
        h.feed(Event::ConnectFailed {
            link: LinkId(CACHED_WID)
        })
        .is_empty()
    );
}

// ----------------------------------------------------------------- dispatch

#[test]
fn packet_handler_unknown_command_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    for cmd in [0u16, 10, 0x401, 0xFFFF] {
        assert_eq!(
            h.packet(session(1), cmd, &[1, 2, 3]),
            vec![close(session(1))],
            "{cmd}"
        );
    }
}

#[test]
fn packet_handler_true_handlers_do_nothing() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    for cmd in [6u16, 7, 8] {
        assert!(h.packet(session(1), cmd, &[1, 2, 3]).is_empty(), "{cmd}");
    }
}

#[test]
fn packet_handler_unknown_session_closes() {
    let mut h = H::new(&config());
    assert_eq!(hello(&mut h, session(9), 500), vec![close(session(9))]);
    assert_eq!(h.packet(session(9), 2, &[]), vec![close(session(9))]);
    assert_eq!(
        h.packet(session(9), 4, &relay_body(1, 2, &[])),
        vec![close(session(9))]
    );
    assert_eq!(
        h.packet(session(9), 9, &fragment(1, &[0])),
        vec![close(session(9))]
    );
}

// -------------------------------------------------------------------- hello

#[test]
fn handle_cache_gate_hello_ok() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    assert_eq!(hello(&mut h, session(1), 500), vec![send(session(1), 2, vec![])]);
    assert_eq!(h.service.get_session(500), Some(session(1)));
}

#[test]
fn handle_cache_gate_hello_decompose_fail_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    assert_eq!(
        h.packet(session(1), 1, &[4, 0, 10, 0, 1]),
        vec![close(session(1))]
    );
}

#[test]
fn handle_cache_gate_hello_invalid_packet_version() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    for (packet_version, economy_packet_version) in [(3, 10), (5, 10), (4, 9), (4, 11)] {
        let p = CacheGateHello {
            packet_version,
            economy_packet_version,
            wid: 500,
        };
        assert_eq!(
            h.packet(session(1), 1, &body(&p)),
            vec![hello_fail(session(1), 5), close(session(1))]
        );
    }
    assert_eq!(h.service.get_session(500), None);
}

#[test]
fn handle_cache_gate_hello_duplicate_wid_closes_both() {
    let mut h = H::new(&config());
    client(&mut h, session(1), 500);
    accept(&mut h, session(2));
    assert_eq!(
        hello(&mut h, session(2), 500),
        vec![close(session(1)), hello_fail(session(2), 7), close(session(2))]
    );
    // The wid stays with the first session until its close event.
    assert_eq!(h.service.get_session(500), Some(session(1)));
    closed(&mut h, session(2));
    assert_eq!(h.service.get_session(500), Some(session(1)));
    closed(&mut h, session(1));
    assert_eq!(h.service.get_session(500), None);
    client(&mut h, session(3), 500);
}

#[test]
fn handle_cache_gate_hello_same_session_same_wid() {
    let mut h = H::new(&config());
    client(&mut h, session(1), 500);
    assert_eq!(
        hello(&mut h, session(1), 500),
        vec![close(session(1)), hello_fail(session(1), 7), close(session(1))]
    );
}

#[test]
fn handle_cache_gate_hello_same_session_other_wid_add_session_fail() {
    let mut h = H::new(&config());
    client(&mut h, session(1), 500);
    assert_eq!(
        hello(&mut h, session(1), 501),
        vec![hello_fail(session(1), 2), close(session(1))]
    );
    assert_eq!(h.service.get_session(501), None);
    closed(&mut h, session(1));
    assert_eq!(h.service.get_session(500), None);
}

#[test]
fn handle_cache_gate_hello_from_a_link_session_fails() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    assert_eq!(
        hello(&mut h, session(1), 500),
        vec![hello_fail(session(1), 2), close(session(1))]
    );
    assert_eq!(h.service.get_session(500), None);
}

// ----------------------------------------------------- hello ok, hello fail

#[test]
fn handle_cache_gate_hello_ok_sets_the_cached_status() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    assert_eq!(
        h.service.find_cached(CACHED_WID).unwrap().status,
        CACHED_STATUS_CLOSED
    );
    assert!(h.packet(session(1), 2, &[]).is_empty());
    let cached = h.service.find_cached(CACHED_WID).unwrap();
    assert_eq!(cached.status, CACHED_STATUS_HELLO_OK);
    assert_eq!(cached.session, Some(session(1)));
}

#[test]
fn handle_cache_gate_hello_ok_from_a_client_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    assert_eq!(h.packet(session(1), 2, &[]), vec![close(session(1))]);
}

#[test]
fn handle_cache_gate_hello_ok_for_a_removed_cached_closes() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    h.service.cached_list.del(CACHED_WID);
    assert_eq!(h.packet(session(1), 2, &[]), vec![close(session(1))]);
}

#[test]
fn handle_cache_gate_hello_fail_closes() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    assert_eq!(h.packet(session(1), 3, &[7, 0]), vec![close(session(1))]);
    assert_eq!(h.packet(session(1), 3, &[7]), vec![close(session(1))]);
}

#[test]
fn handle_cache_gate_relay_fail_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    assert_eq!(
        h.packet(session(1), 5, &relay_body(1, 2, &[])),
        vec![close(session(1))]
    );
}

// -------------------------------------------------------------------- relay

#[test]
fn handle_cache_gate_relay_client_to_cached() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    client(&mut h, session(2), 500);
    let b = relay_body(500, CACHED_WID, &[0xDE, 0xAD]);
    assert_eq!(h.packet(session(2), 4, &b), vec![send(session(1), 4, b.clone())]);
}

#[test]
fn handle_cache_gate_relay_client_without_hello_is_relayed() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    accept(&mut h, session(2));
    let b = relay_body(500, CACHED_WID, &[]);
    assert_eq!(h.packet(session(2), 4, &b), vec![send(session(1), 4, b.clone())]);
}

#[test]
fn handle_cache_gate_relay_cached_not_ready_service_not_available() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    client(&mut h, session(2), 500);
    let b = relay_body(500, CACHED_WID, &[1]);
    assert_eq!(
        h.packet(session(2), 4, &b),
        vec![relay_fail(
            session(2),
            500,
            CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE
        )]
    );
    // A CacheD with no link at all gives the same reason.
    let b = relay_body(500, CACHED_WID_2, &[1]);
    assert_eq!(
        h.packet(session(2), 4, &b),
        vec![relay_fail(
            session(2),
            500,
            CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE
        )]
    );
}

#[test]
fn handle_cache_gate_relay_client_unknown_wid_can_not_find_destination() {
    let mut h = H::new(&config());
    client(&mut h, session(2), 500);
    // A client wid is not a target for a client.
    client(&mut h, session(3), 501);
    for to_wid in [77, 501] {
        assert_eq!(
            h.packet(session(2), 4, &relay_body(500, to_wid, &[1])),
            vec![relay_fail(
                session(2),
                500,
                CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION
            )]
        );
    }
}

#[test]
fn handle_cache_gate_relay_cached_to_client() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    client(&mut h, session(2), 500);
    let b = relay_body(CACHED_WID, 500, &[9; 40]);
    assert_eq!(h.packet(session(1), 4, &b), vec![send(session(2), 4, b.clone())]);
}

#[test]
fn handle_cache_gate_relay_cached_to_unknown_client() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    link_up(&mut h, session(3), CACHED_WID_2);
    // A CacheD wid is not a target for a CacheD.
    for to_wid in [500, CACHED_WID_2] {
        assert_eq!(
            h.packet(session(1), 4, &relay_body(CACHED_WID, to_wid, &[])),
            vec![relay_fail(
                session(1),
                CACHED_WID,
                CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION
            )]
        );
    }
}

#[test]
fn handle_cache_gate_relay_decompose_fail_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(1));
    let b = relay_body(500, CACHED_WID, &[]);
    assert_eq!(h.packet(session(1), 4, &b[..21]), vec![close(session(1))]);
}

#[test]
fn handle_cache_gate_relay_max_body_is_relayed() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    accept(&mut h, session(2));
    let b = relay_body(500, CACHED_WID, &vec![7; MAX_BODY - OuterWorldDdataHeader::SIZE]);
    assert_eq!(b.len(), MAX_BODY);
    assert_eq!(h.packet(session(2), 4, &b), vec![send(session(1), 4, b.clone())]);
}

// ----------------------------------------------------------------- fragment

/// The data of a joined relay: the header and `n` data bytes.
fn joined(from_wid: u16, to_wid: u16, n: usize) -> Vec<u8> {
    let mut data = relay_body(from_wid, to_wid, &[]);
    data.extend((0..n).map(|i| u8::try_from(i % 251).unwrap()));
    data
}

#[test]
fn handle_cache_gate_fragment_relay_single_fragment() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    accept(&mut h, session(2));
    let data = joined(500, CACHED_WID, 10);
    let b = fragment(i32::try_from(data.len()).unwrap(), &data);
    assert_eq!(h.packet(session(2), 9, &b), vec![send(session(1), 9, b.clone())]);
    // The buffer is clear: the next first fragment is ok.
    assert_eq!(h.packet(session(2), 9, &b), vec![send(session(1), 9, b.clone())]);
}

#[test]
fn handle_cache_gate_fragment_relay_three_fragments_in_order() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    client(&mut h, session(2), 500);
    let data = joined(CACHED_WID, 500, 60);
    let (a, rest) = data.split_at(30);
    let (b, c) = rest.split_at(30);
    let f1 = fragment(i32::try_from(data.len()).unwrap(), a);
    let f2 = fragment(-1, b);
    let f3 = fragment(0, c);
    assert!(h.packet(session(1), 9, &f1).is_empty());
    assert!(h.packet(session(1), 9, &f2).is_empty());
    assert_eq!(
        h.packet(session(1), 9, &f3),
        vec![
            send(session(2), 9, f1.clone()),
            send(session(2), 9, f2.clone()),
            send(session(2), 9, f3.clone())
        ]
    );
}

#[test]
fn handle_cache_gate_fragment_relay_next_fragment_with_no_first_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(2));
    for remain in [0, -1, -5] {
        assert_eq!(
            h.packet(session(2), 9, &fragment(remain, &joined(1, 2, 0))),
            vec![close(session(2))]
        );
    }
}

#[test]
fn handle_cache_gate_fragment_relay_second_first_fragment_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(2));
    let data = joined(500, CACHED_WID, 0);
    assert!(h.packet(session(2), 9, &fragment(100, &data)).is_empty());
    assert_eq!(
        h.packet(session(2), 9, &fragment(100, &data)),
        vec![close(session(2))]
    );
    // The fail path cleared the buffer.
    assert!(h.packet(session(2), 9, &fragment(100, &data)).is_empty());
}

#[test]
fn handle_cache_gate_fragment_relay_decode_fail_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(2));
    assert_eq!(h.packet(session(2), 9, &[1, 0, 0]), vec![close(session(2))]);
}

#[test]
fn handle_cache_gate_fragment_relay_header_decompose_fail_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(2));
    // One fragment that is last, but too short for the relay header.
    assert_eq!(
        h.packet(session(2), 9, &fragment(21, &[0; 21])),
        vec![close(session(2))]
    );
    // A short first fragment, then the last one.
    assert!(h.packet(session(2), 9, &fragment(50, &[0; 5])).is_empty());
    assert_eq!(
        h.packet(session(2), 9, &fragment(0, &[0; 45])),
        vec![close(session(2))]
    );
}

#[test]
fn handle_cache_gate_fragment_relay_above_the_limit_closes() {
    let mut h = H::new(&config());
    accept(&mut h, session(2));
    let data = joined(500, CACHED_WID, 78);
    assert!(h.packet(session(2), 9, &fragment(10_000, &data)).is_empty());
    assert!(h.packet(session(2), 9, &fragment(-1, &data)).is_empty());
    assert_eq!(
        h.packet(session(2), 9, &fragment(-1, &data)),
        vec![close(session(2))]
    );
    assert!(h.packet(session(2), 9, &fragment(10_000, &data)).is_empty());
}

#[test]
fn handle_cache_gate_fragment_relay_no_destination() {
    let mut h = H::new(&config());
    connect(&mut h, session(1), CACHED_WID);
    accept(&mut h, session(2));
    for (to_wid, reason) in [
        (CACHED_WID, CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE),
        (
            77,
            CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION,
        ),
    ] {
        let data = joined(500, to_wid, 4);
        assert!(h.packet(session(2), 9, &fragment(26, &data[..24])).is_empty());
        assert_eq!(
            h.packet(session(2), 9, &fragment(0, &data[24..])),
            vec![relay_fail(session(2), 500, reason)]
        );
    }
}

// ------------------------------------------------------------ CacheDChannel

#[test]
fn on_connect_sends_hello() {
    let mut h = H::new(&config());
    assert_eq!(h.service.invalid_info().count(), 2);
    let p = CacheGateHello {
        packet_version: 4,
        economy_packet_version: 10,
        wid: CACHED_WID.cast_signed(),
    };
    assert_eq!(
        connect(&mut h, session(1), CACHED_WID),
        vec![send(session(1), 1, body(&p))]
    );
    assert_eq!(
        h.service.invalid_info().collect::<Vec<_>>(),
        vec!["cached disconnected wid:11".to_owned()]
    );
}

#[test]
fn on_connect_unknown_link_bind_fail() {
    let mut h = H::new(&config());
    assert_eq!(
        connect(&mut h, session(1), 77),
        vec![Recorded::Close {
            session: session(1),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn on_close_cached_resets_status_and_reconnect_works() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    assert!(closed(&mut h, session(1)).is_empty());
    let cached = *h.service.find_cached(CACHED_WID).unwrap();
    assert_eq!(cached.status, CACHED_STATUS_CLOSED);
    assert_eq!(cached.session, None);
    assert!(cached.invalid);
    link_up(&mut h, session(5), CACHED_WID);
    let cached = *h.service.find_cached(CACHED_WID).unwrap();
    assert_eq!(cached.status, CACHED_STATUS_HELLO_OK);
    assert_eq!(cached.session, Some(session(5)));
}

#[test]
fn on_close_old_link_session_does_not_touch_the_new_one() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    link_up(&mut h, session(5), CACHED_WID);
    closed(&mut h, session(1));
    let cached = *h.service.find_cached(CACHED_WID).unwrap();
    assert_eq!(cached.status, CACHED_STATUS_HELLO_OK);
    assert_eq!(cached.session, Some(session(5)));
    // A hello ok of a session that is not the bound one changes nothing.
    closed(&mut h, session(5));
    connect(&mut h, session(6), CACHED_WID);
    connect(&mut h, session(7), CACHED_WID);
    assert!(h.packet(session(6), 2, &[]).is_empty());
    assert_eq!(
        h.service.find_cached(CACHED_WID).unwrap().status,
        CACHED_STATUS_CLOSED
    );
}

// ------------------------------------------------------------------- reload

fn loaded(entries: Vec<CachedListEntry>, result: bool) -> Msg {
    Msg::CachedListLoaded {
        reload: true,
        result: Ok(Arc::new(CachedListFile { entries, result })),
    }
}

fn job_msg(h: &mut H, msg: Msg) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Job,
        msg,
    })
}

#[test]
fn reload_starts_the_job() {
    let mut h = H::new(&config());
    let rec = h.feed(Event::Message {
        from: Origin::Host,
        msg: Msg::Reload,
    });
    assert_eq!(
        rec,
        vec![Recorded::Job {
            job: Job::LoadCachedListConfigFile { reload: true }
        }]
    );
}

#[test]
fn load_cached_list_config_file_new_entry_connects() {
    let mut h = H::new(&config());
    let rec = job_msg(
        &mut h,
        loaded(vec![entry(CACHED_WID, 1, 20900), entry(12, 3, 20901)], true),
    );
    assert_eq!(rec, vec![Recorded::Connect { link: LinkId(12) }]);
    assert_eq!(h.service.find_cached(12).unwrap().port, 20901);
    // An entry that is not in the file stays.
    assert!(h.service.find_cached(CACHED_WID_2).is_some());
}

#[test]
fn load_cached_list_config_file_changed_entry_replaces_the_link() {
    let mut h = H::new(&config());
    link_up(&mut h, session(1), CACHED_WID);
    let rec = job_msg(&mut h, loaded(vec![entry(CACHED_WID, 1, 30000)], true));
    assert_eq!(
        rec,
        vec![
            close(session(1)),
            Recorded::Connect {
                link: LinkId(CACHED_WID)
            }
        ]
    );
    let cached = *h.service.find_cached(CACHED_WID).unwrap();
    assert_eq!(
        (cached.port, cached.status, cached.session),
        (30000, CACHED_STATUS_CLOSED, None)
    );
    // The new link comes up before the close event of the old session.
    link_up(&mut h, session(2), CACHED_WID);
    closed(&mut h, session(1));
    assert_eq!(
        h.service.find_cached(CACHED_WID).unwrap().session,
        Some(session(2))
    );
}

#[test]
fn load_cached_list_config_file_bad_entries() {
    let mut h = H::new(&config());
    // Wid 0 is not valid. A bad element stops the load but keeps the entries.
    let rec = job_msg(&mut h, loaded(vec![entry(0, 1, 1), entry(13, 3, 20901)], false));
    assert_eq!(rec, vec![Recorded::Connect { link: LinkId(13) }]);
    assert!(h.service.find_cached(0).is_none());
}

#[test]
fn reload_load_fail_changes_nothing() {
    let mut h = H::new(&config());
    let rec = job_msg(
        &mut h,
        Msg::CachedListLoaded {
            reload: true,
            result: Err(CachedListError::Store(StoreError::NotFound)),
        },
    );
    assert!(rec.is_empty());
    assert!(h.service.find_cached(CACHED_WID).is_some());
}

// ------------------------------------------------------------- shard split

#[test]
fn shard_hello_goes_to_the_owner_of_the_wid() {
    let mut h = shard_harness(1, 4);
    let wid = wid_of_shard(&h, 2);
    let s = sid(1, 1);
    accept(&mut h, s);
    assert_eq!(
        hello(&mut h, s, wid),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(2)),
            msg: Msg::AddSession {
                wid,
                session: s,
                indexed: false
            }
        }]
    );
    // A second hello before the answer has the `indexed` flag.
    assert_eq!(
        hello(&mut h, s, wid),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(2)),
            msg: Msg::AddSession {
                wid,
                session: s,
                indexed: true
            }
        }]
    );
}

#[test]
fn shard_add_session_on_the_owner() {
    let mut h = shard_harness(2, 4);
    let wid = wid_of_shard(&h, 2);
    let (s1, s3) = (sid(1, 1), sid(3, 1));
    let add = |session, indexed| Msg::AddSession {
        wid,
        session,
        indexed,
    };
    let result = |session: SessionId, result| Recorded::Post {
        to: Address::Shard(session.shard()),
        msg: Msg::AddSessionResult { wid, session, result },
    };
    // The session has a wid already.
    assert_eq!(
        msg(&mut h, 1, add(s1, true)),
        vec![result(s1, AddSessionResult::Fail)]
    );
    // Ok: the route goes to all shards.
    assert_eq!(
        msg(&mut h, 1, add(s1, false)),
        vec![
            Recorded::Post {
                to: Address::AllShards,
                msg: Msg::ClientRoute {
                    wid,
                    session: Some(s1)
                }
            },
            result(s1, AddSessionResult::Ok)
        ]
    );
    // Duplicate: close the current session on its shard.
    assert_eq!(
        msg(&mut h, 3, add(s3, false)),
        vec![
            Recorded::Post {
                to: Address::Shard(ShardId(1)),
                msg: Msg::CloseSession { session: s1 }
            },
            result(s3, AddSessionResult::Duplicate)
        ]
    );
    // The owner ignores its own route broadcast.
    assert!(msg(&mut h, 2, Msg::ClientRoute { wid, session: None }).is_empty());
    assert_eq!(h.service.get_session(wid), Some(s1));
    // Release: only the session that has the wid.
    assert!(msg(&mut h, 3, Msg::ReleaseSession { wid, session: s3 }).is_empty());
    assert_eq!(
        msg(&mut h, 1, Msg::ReleaseSession { wid, session: s1 }),
        vec![Recorded::Post {
            to: Address::AllShards,
            msg: Msg::ClientRoute { wid, session: None }
        }]
    );
    assert_eq!(h.service.get_session(wid), None);
}

#[test]
fn shard_add_session_result_on_the_session_shard() {
    let mut h = shard_harness(1, 4);
    let wid = wid_of_shard(&h, 2);
    let s = sid(1, 1);
    let result = |session, result| Msg::AddSessionResult { wid, session, result };
    accept(&mut h, s);
    hello(&mut h, s, wid);
    assert_eq!(
        msg(&mut h, 2, result(s, AddSessionResult::Ok)),
        vec![send(s, 2, vec![])]
    );
    // The close releases the wid on the owner.
    assert_eq!(
        closed(&mut h, s),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(2)),
            msg: Msg::ReleaseSession { wid, session: s }
        }]
    );
    // The answer comes after the close: give the wid back.
    assert_eq!(
        msg(&mut h, 2, result(s, AddSessionResult::Ok)),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(2)),
            msg: Msg::ReleaseSession { wid, session: s }
        }]
    );
    assert!(msg(&mut h, 2, result(s, AddSessionResult::Duplicate)).is_empty());

    let s2 = sid(1, 2);
    accept(&mut h, s2);
    assert_eq!(
        msg(&mut h, 2, result(s2, AddSessionResult::Duplicate)),
        vec![hello_fail(s2, 7), close(s2)]
    );
    assert_eq!(
        msg(&mut h, 2, result(s2, AddSessionResult::Fail)),
        vec![hello_fail(s2, 2), close(s2)]
    );
    // A close with no wid sends nothing.
    assert!(closed(&mut h, s2).is_empty());
}

#[test]
fn shard_close_session_message() {
    let mut h = shard_harness(1, 4);
    let s = sid(1, 1);
    accept(&mut h, s);
    assert_eq!(msg(&mut h, 2, Msg::CloseSession { session: s }), vec![close(s)]);
    assert!(msg(&mut h, 2, Msg::CloseSession { session: sid(1, 9) }).is_empty());
}

#[test]
fn shard_relay_to_a_session_of_another_shard() {
    let mut h = shard_harness(1, 4);
    let wid = wid_of_shard(&h, 2);
    let (link, client_3) = (sid(1, 1), sid(3, 4));
    link_up(&mut h, link, CACHED_WID);
    assert!(
        msg(
            &mut h,
            2,
            Msg::ClientRoute {
                wid,
                session: Some(client_3)
            }
        )
        .is_empty()
    );
    let b = relay_body(CACHED_WID, wid, &[1, 2, 3]);
    let mut frames = vec![];
    frames.extend_from_slice(&u16::try_from(b.len() + 2).unwrap().to_le_bytes());
    frames.extend_from_slice(&4u16.to_le_bytes());
    frames.extend_from_slice(&b);
    assert_eq!(
        h.packet(link, 4, &b),
        vec![Recorded::Post {
            to: Address::SessionOwner(client_3),
            msg: Msg::Deliver {
                session: client_3,
                frames: frames.clone().into()
            }
        }]
    );

    // Fragments go in one message.
    let data = joined(CACHED_WID, wid, 8);
    let (f1, f2) = (fragment(30, &data[..25]), fragment(0, &data[25..]));
    assert!(h.packet(link, 9, &f1).is_empty());
    let rec = h.packet(link, 9, &f2);
    let [
        Recorded::Post {
            to: Address::SessionOwner(to),
            msg: Msg::Deliver {
                session,
                frames: bytes,
            },
        },
    ] = rec.as_slice()
    else {
        unreachable!("one deliver message: {rec:?}")
    };
    assert_eq!((*to, *session), (client_3, client_3));
    assert_eq!(bytes.len(), 4 + f1.len() + 4 + f2.len());

    // The route is gone: relay fail.
    msg(&mut h, 2, Msg::ClientRoute { wid, session: None });
    assert_eq!(
        h.packet(link, 4, &b),
        vec![relay_fail(
            link,
            CACHED_WID,
            CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION
        )]
    );
}

#[test]
fn shard_deliver_sends_the_frames() {
    let mut h = shard_harness(3, 4);
    let s = sid(3, 4);
    accept(&mut h, s);
    let frames: Box<[u8]> = Box::from([3u8, 0, 4, 0, 0xAA, 2, 0, 9, 0].as_slice());
    assert_eq!(
        msg(
            &mut h,
            1,
            Msg::Deliver {
                session: s,
                frames: frames.clone()
            }
        ),
        vec![send(s, 4, vec![0xAA]), send(s, 9, vec![])]
    );
    // The session is gone: drop.
    assert!(
        msg(
            &mut h,
            1,
            Msg::Deliver {
                session: sid(3, 5),
                frames
            }
        )
        .is_empty()
    );
}

#[test]
fn shard_cached_status_copies() {
    // The home shard of the link tells the others.
    let mut home = shard_harness(0, 2);
    let link = sid(0, 1);
    let status = |status, session| Recorded::Post {
        to: Address::AllShards,
        msg: Msg::CacheDStatus {
            wid: CACHED_WID,
            status,
            session,
        },
    };
    let rec = connect(&mut home, link, CACHED_WID);
    assert_eq!(rec.len(), 2);
    assert_eq!(rec[1], status(CACHED_STATUS_CLOSED, Some(link)));
    assert_eq!(
        home.packet(link, 2, &[]),
        vec![status(CACHED_STATUS_HELLO_OK, Some(link))]
    );

    // Another shard uses the copy to relay.
    let mut other = shard_harness(1, 2);
    let s = sid(1, 1);
    accept(&mut other, s);
    let st = |status, session| Msg::CacheDStatus {
        wid: CACHED_WID,
        status,
        session,
    };
    assert!(msg(&mut other, 0, st(CACHED_STATUS_HELLO_OK, Some(link))).is_empty());
    assert!(msg(&mut other, 0, st(1, None)).is_empty() && msg(&mut other, 0, st(1, Some(link))).is_empty());
    assert!(
        msg(
            &mut other,
            0,
            Msg::CacheDStatus {
                wid: 77,
                status: 1,
                session: None
            }
        )
        .is_empty()
    );
    let b = relay_body(500, CACHED_WID, &[5]);
    let rec = other.packet(s, 4, &b);
    assert!(
        matches!(rec.as_slice(), [Recorded::Post { to: Address::SessionOwner(t), msg: Msg::Deliver { .. } }] if *t == link),
        "{rec:?}"
    );

    // The close on the home shard.
    assert_eq!(closed(&mut home, link), vec![status(CACHED_STATUS_CLOSED, None)]);
    // The home shard ignores its own broadcast.
    link_up(&mut home, link, CACHED_WID);
    assert!(msg(&mut home, 0, st(CACHED_STATUS_CLOSED, None)).is_empty());
    assert_eq!(
        home.service.find_cached(CACHED_WID).unwrap().status,
        CACHED_STATUS_HELLO_OK
    );
    msg(&mut other, 0, st(CACHED_STATUS_CLOSED, None));
    assert_eq!(
        other.packet(s, 4, &b),
        vec![relay_fail(
            s,
            500,
            CacheGateFailReason::CACHEGATE_SERVICE_NOT_AVAILABLE
        )]
    );
    assert!(other.service.find_cached(CACHED_WID).unwrap().invalid);
}

#[test]
fn shard_apply_cached_list() {
    let file = Arc::new(CachedListFile {
        entries: vec![entry(12, 3, 20901)],
        result: true,
    });
    // The shard that got the job result applies and tells the others.
    let mut h0 = shard_harness(0, 2);
    let rec = job_msg(
        &mut h0,
        Msg::CachedListLoaded {
            reload: true,
            result: Ok(Arc::clone(&file)),
        },
    );
    let apply = Msg::ApplyCachedList {
        reload: true,
        file: Arc::clone(&file),
    };
    assert_eq!(
        rec,
        vec![
            Recorded::Connect { link: LinkId(12) },
            Recorded::Post {
                to: Address::AllShards,
                msg: apply.clone()
            }
        ]
    );
    // Its own broadcast does nothing.
    assert!(msg(&mut h0, 0, apply.clone()).is_empty());
    // Another shard applies. Only shard 0 asks for the connect.
    let mut h1 = shard_harness(1, 2);
    assert!(msg(&mut h1, 0, apply).is_empty());
    assert!(h1.service.find_cached(12).is_some());
}
