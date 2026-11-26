//! Event-in, action-out tests of `Net` with a test core and a plain crypt.

mod common;

use common::*;
use contract::action::{Address, CloseMode};
use contract::id::{LinkId, TimerToken};
use contract::service::CloseReason;
use contract::stack::Stack;
use contract::time::Millis;
use net::{ListenerConfig, NetConfig, SESSION_RECV_BUFFER_SIZE};

#[test]
fn accept_gives_accepted_event() {
    let mut rig = Rig::new(config());
    let (id, out) = rig.call(|n, io| n.accept(io, LISTENER, peer()));
    let id = id.unwrap();
    assert_eq!(id.shard(), Rig::shard().id);
    assert!(out.is_empty());
    assert_eq!(rig.seen(), [Seen::Accepted(id, LISTENER)]);
    assert_eq!(rig.net.session_count(), 1);
}

#[test]
fn accept_unknown_listener_is_refused() {
    let mut rig = Rig::new(config());
    assert_eq!(rig.accept(contract::id::ListenerId(9)), None);
    assert_eq!(rig.connected(LinkId(9)), None);
    assert!(rig.seen().is_empty());
}

#[test]
fn accept_core_refuses_with_close() {
    let mut rig = Rig::with(config(), TestConfig { refuse_accept: true });
    let (id, out) = rig.call(|n, io| n.accept(io, LISTENER, peer()));
    let id = id.unwrap();
    // The runtime gets the id, the last frame and the close.
    assert_eq!(
        out,
        [
            Out::Write(id, vec![5, 0, 0x99, 0, 1]),
            Out::Close(id, CloseMode::Graceful)
        ]
    );
    assert_eq!(
        rig.seen(),
        [Seen::Accepted(id, LISTENER), Seen::Closed(id, CloseReason::Local)]
    );
    assert_eq!(rig.net.session_count(), 0);
}

#[test]
fn handle_packet_one_frame_echo() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let frame = wire(0, CMD_ECHO, b"abc");
    let out = rig.received(id, &frame);
    assert_eq!(out, [Out::Write(id, frame)]);
    assert_eq!(
        rig.seen().last(),
        Some(&Seen::Packet(id, CMD_ECHO, b"abc".to_vec()))
    );
    assert_eq!(rig.net.pending_bytes(id), 0);
}

#[test]
fn handle_packet_partial_frame_over_many_calls() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let frame = wire(0, CMD_ECHO, &[7; 100]);
    rig.seen();
    for (i, byte) in frame.iter().enumerate() {
        let out = rig.received(id, &[*byte]);
        if i + 1 < frame.len() {
            assert!(out.is_empty());
            assert_eq!(rig.net.pending_bytes(id), i + 1);
            assert!(rig.seen().is_empty());
        } else {
            assert_eq!(out, [Out::Write(id, frame.clone())]);
        }
    }
    assert_eq!(rig.seen(), [Seen::Packet(id, CMD_ECHO, vec![7; 100])]);
    assert_eq!(rig.net.pending_bytes(id), 0);
}

#[test]
fn handle_packet_many_frames_in_one_call() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = Vec::new();
    for i in 0..50u8 {
        data.extend(wire(0, CMD_ECHO, &[i; 3]));
    }
    // The last frame is not complete.
    let tail = wire(0, CMD_ECHO, b"tail");
    data.extend_from_slice(&tail[..3]);
    let out = rig.received(id, &data);
    assert_eq!(out.len(), 50);
    let seen = rig.seen();
    assert_eq!(seen.len(), 50);
    for (i, s) in seen.iter().enumerate() {
        assert_eq!(*s, Seen::Packet(id, CMD_ECHO, vec![u8::try_from(i).unwrap(); 3]));
    }
    assert_eq!(rig.net.pending_bytes(id), 3);
    let out = rig.received(id, &tail[3..]);
    assert_eq!(out, [Out::Write(id, tail)]);
}

#[test]
fn handle_packet_bad_header_closes() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    // Size 1 is below the header size.
    let out = rig.received(id, &[1, 0, 0, 0]);
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
    assert_eq!(rig.seen(), [Seen::Closed(id, CloseReason::BadFrame)]);
    assert_eq!(rig.net.session_count(), 0);
}

#[test]
fn handle_packet_good_frame_then_bad_frame() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = wire(0, CMD_ECHO, b"x");
    data.extend_from_slice(&[0, 0]);
    let out = rig.received(id, &data);
    assert_eq!(
        out,
        [
            Out::Write(id, wire(0, CMD_ECHO, b"x")),
            Out::Close(id, CloseMode::Abort)
        ]
    );
    assert_eq!(
        rig.seen(),
        [
            Seen::Packet(id, CMD_ECHO, b"x".to_vec()),
            Seen::Closed(id, CloseReason::BadFrame)
        ]
    );
}

#[test]
fn handle_packet_too_large_frame_closes() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let size = u16::try_from(SESSION_RECV_BUFFER_SIZE + 1).unwrap();
    let out = rig.received(id, &size.to_le_bytes());
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
    assert_eq!(rig.seen(), [Seen::Closed(id, CloseReason::BadFrame)]);
}

#[test]
fn handle_packet_largest_frame_passes() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let frame = wire(0, CMD_QUIET, &vec![1; SESSION_RECV_BUFFER_SIZE - 4]);
    assert_eq!(frame.len(), SESSION_RECV_BUFFER_SIZE);
    let (a, b) = frame.split_at(SESSION_RECV_BUFFER_SIZE - 1);
    assert!(rig.received(id, a).is_empty());
    assert_eq!(rig.net.pending_bytes(id), SESSION_RECV_BUFFER_SIZE - 1);
    assert!(rig.received(id, b).is_empty());
    assert_eq!(rig.seen().len(), 1);
}

#[test]
fn handle_packet_frame_without_command_closes() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    // Header only: the plain frame is empty.
    let out = rig.received(id, &[2, 0]);
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
    assert_eq!(rig.seen(), [Seen::Closed(id, CloseReason::BadFrame)]);
}

#[test]
fn handle_packet_decrypt_error_closes() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    // The core sets a crypt that cannot decrypt.
    rig.received(id, &wire(0, CMD_SWAP, &[0xEE]));
    rig.seen();
    let out = rig.received(id, &wire(0, CMD_ECHO, b"x"));
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
    assert_eq!(rig.seen(), [Seen::Closed(id, CloseReason::BadFrame)]);
}

#[test]
fn handle_packet_min_packet_size_waits() {
    let mut cfg = config();
    // Key 4 marks a crypt with a minimal packet size of 4.
    cfg.listeners[0].crypt = std::sync::Arc::new(|| Box::new(PlainCrypt { key: 4 }));
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    // A bad header below the minimal size is not looked at yet.
    assert!(rig.received(id, &[0, 0, 9]).is_empty());
    assert_eq!(rig.net.pending_bytes(id), 3);
    let out = rig.received(id, &[9]);
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
}

#[test]
fn handle_packet_close_stops_the_split() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = wire(0, CMD_CLOSE, b"");
    data.extend(wire(0, CMD_ECHO, b"late"));
    let out = rig.received(id, &data);
    assert_eq!(out, [Out::Close(id, CloseMode::Graceful)]);
    assert_eq!(
        rig.seen(),
        [
            Seen::Packet(id, CMD_CLOSE, vec![]),
            Seen::Closed(id, CloseReason::Local)
        ]
    );
    assert_eq!(rig.stale_events(), 0);
}

#[test]
fn handle_packet_frame_limit_postpones_the_rest() {
    let mut cfg = config();
    cfg.listeners[0].max_frames_per_received = 2;
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = Vec::new();
    for i in 0..5u8 {
        data.extend(wire(0, CMD_ECHO, &[i]));
    }
    assert_eq!(rig.received(id, &data).len(), 2);
    assert_eq!(rig.net.pending_bytes(id), 15);
    assert_eq!(rig.tick_at(1).len(), 2);
    assert_eq!(rig.tick_at(2).len(), 1);
    assert_eq!(rig.net.pending_bytes(id), 0);
    assert!(rig.tick_at(3).is_empty());
    let seen = rig.seen();
    assert_eq!(seen.len(), 5);
    assert_eq!(seen[4], Seen::Packet(id, CMD_ECHO, vec![4]));
}

#[test]
fn handle_packet_frame_limit_keeps_order_with_new_bytes() {
    let mut cfg = config();
    cfg.listeners[0].max_frames_per_received = 1;
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = wire(0, CMD_QUIET, &[0]);
    data.extend(wire(0, CMD_QUIET, &[1]));
    rig.received(id, &data);
    rig.received(id, &wire(0, CMD_QUIET, &[2]));
    rig.tick_at(1);
    rig.tick_at(2);
    let bodies: Vec<_> = rig
        .seen()
        .into_iter()
        .map(|s| match s {
            Seen::Packet(_, _, body) => body[0],
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(bodies, [0, 1, 2]);
}

#[test]
fn handle_packet_frame_limit_flood_closes() {
    let mut cfg = config();
    cfg.listeners[0].max_frames_per_received = 2;
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = Vec::new();
    while data.len() < SESSION_RECV_BUFFER_SIZE + 20 {
        data.extend(wire(0, CMD_QUIET, &[]));
    }
    let out = rig.received(id, &data);
    assert_eq!(out, [Out::Close(id, CloseMode::Abort)]);
    assert_eq!(rig.seen().last(), Some(&Seen::Closed(id, CloseReason::BadFrame)));
}

#[test]
fn make_session_listener_limit() {
    let mut cfg = config();
    cfg.listeners[0].max_session = 2;
    let mut rig = Rig::new(cfg);
    let a = rig.accept(LISTENER).unwrap();
    let _b = rig.accept(LISTENER).unwrap();
    assert_eq!(rig.accept(LISTENER), None);
    // The other listener has its own count.
    assert!(rig.accept(LISTENER_2).is_some());
    rig.closed(a, CloseReason::Remote);
    let c = rig.accept(LISTENER).unwrap();
    assert_ne!(c, a);
    assert_eq!(rig.accept(LISTENER), None);
}

#[test]
fn make_session_shard_limit() {
    let mut cfg = config();
    cfg.max_session = 3;
    let mut rig = Rig::new(cfg);
    assert!(rig.accept(LISTENER).is_some());
    assert!(rig.accept(LISTENER_2).is_some());
    let c = rig.accept(LISTENER).unwrap();
    assert_eq!(rig.accept(LISTENER), None);
    assert_eq!(rig.accept(LISTENER_2), None);
    // A link is not a part of the limit.
    assert!(rig.connected(LINK).is_some());
    assert_eq!(rig.net.session_count(), 4);
    rig.received(c, &wire(0, CMD_CLOSE, b""));
    assert!(rig.accept(LISTENER_2).is_some());
}

#[test]
fn remove_session_slot_gets_new_generation() {
    let mut cfg = config();
    cfg.listeners[0].max_session = 1;
    let mut rig = Rig::new(cfg);
    let a = rig.accept(LISTENER).unwrap();
    rig.closed(a, CloseReason::Remote);
    let b = rig.accept(LISTENER).unwrap();
    assert_eq!(a.slot(), b.slot());
    assert_ne!(a.generation(), b.generation());
    assert!(!rig.net.is_open(a));
    assert!(rig.net.is_open(b));
}

#[test]
fn scan_closes_idle_session() {
    let mut cfg = config();
    cfg.listeners[0].idle = idle(10, true);
    let mut rig = Rig::new(cfg);
    rig.call(|n, io| n.start(io));
    let idle_id = rig.accept(LISTENER).unwrap();
    let busy_id = rig.accept(LISTENER).unwrap();
    let no_rule_id = rig.accept(LISTENER_2).unwrap();
    rig.seen();
    let mut closed_at = None;
    for second in 1..=30u64 {
        let now = second * 1000;
        let out = rig.tick_at(now);
        if !out.is_empty() {
            assert_eq!(out, [Out::Close(idle_id, CloseMode::Abort)]);
            closed_at = Some(now);
        }
        rig.received(busy_id, &wire(0, CMD_QUIET, b""));
    }
    // Scans: 5 s BUSY to IDLE, 10 s not over the limit, 15 s CLOSE_CANDIDATE, 20 s close.
    assert_eq!(closed_at, Some(20_000));
    let seen = rig.seen();
    assert!(seen.contains(&Seen::Closed(idle_id, CloseReason::Idle)));
    assert!(rig.net.is_open(busy_id));
    assert!(rig.net.is_open(no_rule_id));
    assert!(!rig.net.is_open(idle_id));
}

#[test]
fn scan_partial_bytes_keep_the_session() {
    let mut cfg = config();
    cfg.listeners[0].idle = idle(10, true);
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    for second in 1..=60u64 {
        assert!(rig.tick_at(second * 1000).is_empty());
        // One byte of a header that never ends. PDB: each read with bytes sets BUSY.
        if second % 4 == 0 && rig.net.pending_bytes(id) == 0 {
            rig.received(id, &[9]);
        } else if second % 4 == 0 {
            rig.received(id, &[]);
        }
    }
    assert!(rig.net.is_open(id));
}

#[test]
fn scan_no_disconnect_only_reports() {
    let mut cfg = config();
    cfg.listeners[0].idle = idle(1, false);
    let mut rig = Rig::new(cfg);
    let id = rig.accept(LISTENER).unwrap();
    for second in 1..=60u64 {
        assert!(rig.tick_at(second * 1000).is_empty());
    }
    assert!(rig.net.is_open(id));
}

#[test]
fn flush_crypt_swap_order() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let out = rig.received(id, &wire(0, CMD_SWAP, &[0x5A]));
    // The send before the swap uses the old crypt. The send after it uses the new crypt.
    assert_eq!(
        out,
        [
            Out::Write(id, wire(0, CMD_SWAP, &[0x5A])),
            Out::Write(id, wire(0x5A, CMD_SWAP, &[0x5A])),
        ]
    );
    // The next frame from the peer uses the new crypt.
    let out = rig.received(id, &wire(0x5A, CMD_ECHO, b"hi"));
    assert_eq!(out, [Out::Write(id, wire(0x5A, CMD_ECHO, b"hi"))]);
}

#[test]
fn flush_crypt_swap_applies_inside_one_read() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.seen();
    let mut data = wire(0, CMD_SWAP, &[0x33]);
    data.extend(wire(0x33, CMD_ECHO, b"second"));
    let out = rig.received(id, &data);
    assert_eq!(out.len(), 3);
    assert_eq!(out[2], Out::Write(id, wire(0x33, CMD_ECHO, b"second")));
    assert_eq!(rig.seen()[1], Seen::Packet(id, CMD_ECHO, b"second".to_vec()));
}

#[test]
fn flush_send_after_close_is_dropped() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let out = rig.received(id, &wire(0, CMD_CLOSE_THEN_SEND, b""));
    assert_eq!(
        out,
        [
            Out::Write(id, wire(0, CMD_CLOSE_THEN_SEND, b"")),
            Out::Close(id, CloseMode::Abort)
        ]
    );
}

#[test]
fn flush_other_actions_keep_push_order() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let out = rig.received(id, &wire(0, CMD_OTHERS, b""));
    assert_eq!(
        out,
        [
            Out::SetTimer(TimerToken(7), Millis(99)),
            Out::Post(Address::AllShards, 11),
            Out::Write(id, wire(0, CMD_OTHERS, b"")),
            Out::Job(12),
            Out::CancelTimer(TimerToken(7)),
            Out::Connect(LinkId(3)),
            Out::Shutdown,
        ]
    );
}

#[test]
fn send_encrypt_error_drops_one_frame() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let out = rig.received(id, &wire(0, CMD_BAD_SEND, b""));
    assert_eq!(out, [Out::Write(id, wire(0, CMD_BAD_SEND, b""))]);
    assert!(rig.net.is_open(id));
}

#[test]
fn closed_stale_id_never_reaches_the_core() {
    let mut rig = Rig::new(config());
    let a = rig.accept(LISTENER).unwrap();
    let b = rig.accept(LISTENER).unwrap();
    rig.received(a, &wire(0, CMD_CLOSE, b""));
    rig.seen();
    // Late bytes and a late close from the runtime for the closed id.
    assert!(rig.received(a, &wire(0, CMD_ECHO, b"late")).is_empty());
    assert!(rig.closed(a, CloseReason::Remote).is_empty());
    assert!(rig.seen().is_empty());
    // A send from the core to the closed id.
    let out = rig.received(b, &wire(0, CMD_SEND_TO, &a.raw().to_le_bytes()));
    assert!(out.is_empty());
    // The slot of `a` has a new session. The old id does not match it.
    rig.closed(b, CloseReason::Remote);
    let c = rig.accept(LISTENER).unwrap();
    let d = rig.accept(LISTENER).unwrap();
    assert!([c.slot(), d.slot()].contains(&a.slot()));
    rig.seen();
    assert!(rig.received(a, &wire(0, CMD_ECHO, b"late")).is_empty());
    assert!(rig.seen().is_empty());
    assert_eq!(rig.stale_events(), 0);
}

#[test]
fn closed_from_runtime_gives_one_event() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    rig.received(id, &[9]);
    rig.seen();
    assert!(rig.closed(id, CloseReason::Remote).is_empty());
    assert!(rig.closed(id, CloseReason::IoError).is_empty());
    assert_eq!(rig.seen(), [Seen::Closed(id, CloseReason::Remote)]);
    assert_eq!(rig.net.session_count(), 0);
}

#[test]
fn connected_first_then_reconnect() {
    let mut rig = Rig::new(config());
    let a = rig.connected(LINK).unwrap();
    rig.closed(a, CloseReason::Remote);
    rig.call(|n, io| n.connect_failed(io, LINK));
    let b = rig.connected(LINK).unwrap();
    assert_eq!(
        rig.seen(),
        [
            Seen::Connected(a, LINK, true),
            Seen::Closed(a, CloseReason::Remote),
            Seen::ConnectFailed(LINK),
            Seen::Connected(b, LINK, false),
        ]
    );
    let out = rig.received(b, &wire(0, CMD_ECHO, b"d"));
    assert_eq!(out, [Out::Write(b, wire(0, CMD_ECHO, b"d"))]);
}

#[test]
fn start_timer_message_stop_pass_through() {
    let mut rig = Rig::new(config());
    rig.call(|n, io| n.start(io));
    rig.call(|n, io| n.timer(io, TimerToken(5)));
    rig.message(77);
    rig.call(|n, io| n.stop(io));
    assert_eq!(
        rig.seen(),
        [
            Seen::Start,
            Seen::Timer(TimerToken(5)),
            Seen::Message(77),
            Seen::Stop
        ]
    );
}

#[test]
fn net_config_defaults_are_the_cpp_values() {
    let cfg = NetConfig::default();
    assert_eq!(cfg.max_frame_size, 4008);
    assert_eq!(cfg.max_session, 10_000);
    let listener = ListenerConfig::new(LISTENER, plain_factory());
    assert_eq!(listener.max_session, 10_000);
    assert_eq!(
        plain_factory()().minimal_packet_size(),
        contract::crypt::MINIMAL_PACKET_SIZE
    );
    assert!(listener.idle.is_none());
}

#[test]
fn send_raw_skips_the_session_crypt_and_keeps_the_order() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let out = rig.received(id, &wire(0, CMD_RAW, b"\x01\x02\x03"));
    assert_eq!(
        out,
        [
            Out::Write(id, vec![1, 2, 3]),
            Out::Write(id, wire(0, CMD_RAW, b"\x01\x02\x03"))
        ]
    );
}
