//! Property tests: random peer bytes never stop the stack.

mod common;

use common::*;
use contract::service::CloseReason;
use net::SESSION_RECV_BUFFER_SIZE;
use proptest::prelude::*;

/// One step of the runtime.
#[derive(Clone, Debug)]
enum Step {
    Accept,
    Connected,
    /// Random bytes for the session with this index.
    Bytes(usize, Vec<u8>),
    /// One good frame for the session with this index.
    Frame(usize, u16, Vec<u8>),
    Closed(usize),
    Tick(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        1 => Just(Step::Accept),
        1 => Just(Step::Connected),
        6 => (0..8usize, proptest::collection::vec(any::<u8>(), 0..64)).prop_map(|(i, d)| Step::Bytes(i, d)),
        // Small sizes in the header make many frames from random bytes.
        4 => (0..8usize, proptest::collection::vec(0..12u8, 0..64)).prop_map(|(i, d)| Step::Bytes(i, d)),
        4 => (0..8usize, 0..10u16, proptest::collection::vec(any::<u8>(), 0..32))
            .prop_map(|(i, c, b)| Step::Frame(i, c, b)),
        1 => (0..8usize).prop_map(Step::Closed),
        2 => (0..7000u64).prop_map(Step::Tick),
    ]
}

proptest! {
    #[test]
    fn received_random_bytes_never_panic(steps in proptest::collection::vec(step(), 1..200)) {
        let mut cfg = config();
        cfg.listeners[0].idle = idle(6, true);
        cfg.listeners[0].max_frames_per_received = 3;
        cfg.listeners[0].max_session = 6;
        let mut rig = Rig::new(cfg);
        let mut ids = Vec::new();
        let mut now = 0u64;
        for s in steps {
            match s {
                Step::Accept => ids.extend(rig.accept(LISTENER)),
                Step::Connected => ids.extend(rig.connected(LINK)),
                Step::Bytes(i, data) => {
                    if let Some(id) = ids.get(i % ids.len().max(1)) {
                        rig.received(*id, &data);
                        prop_assert!(rig.net.pending_bytes(*id) < SESSION_RECV_BUFFER_SIZE);
                    }
                }
                Step::Frame(i, cmd, body) => {
                    if let Some(id) = ids.get(i % ids.len().max(1)) {
                        rig.received(*id, &wire(0, cmd, &body));
                    }
                }
                Step::Closed(i) => {
                    if let Some(id) = ids.get(i % ids.len().max(1)) {
                        rig.closed(*id, CloseReason::Remote);
                    }
                }
                Step::Tick(ms) => {
                    now += ms;
                    rig.tick_at(now);
                }
            }
            prop_assert_eq!(rig.stale_events(), 0);
            prop_assert_eq!(rig.net.core().open.len(), rig.net.session_count() as usize);
        }
    }

    #[test]
    fn received_any_split_gives_the_same_packets(
        frames in proptest::collection::vec((any::<u16>(), proptest::collection::vec(any::<u8>(), 0..300)), 1..20),
        cuts in proptest::collection::vec(1..500usize, 1..40),
    ) {
        let mut rig = Rig::new(config());
        let id = rig.accept(LISTENER).unwrap();
        rig.seen();
        let mut stream = Vec::new();
        for (cmd, body) in &frames {
            // Commands from 100: the test core does not answer.
            stream.extend(wire(0, 100 + cmd % 1000, body));
        }
        let mut rest = stream.as_slice();
        let mut cut = cuts.iter().cycle();
        while !rest.is_empty() {
            let n = (*cut.next().unwrap()).min(rest.len());
            let (head, tail) = rest.split_at(n);
            rig.received(id, head);
            rest = tail;
        }
        let want: Vec<_> = frames
            .iter()
            .map(|(cmd, body)| Seen::Packet(id, 100 + cmd % 1000, body.clone()))
            .collect();
        prop_assert_eq!(rig.seen(), want);
        prop_assert_eq!(rig.net.pending_bytes(id), 0);
    }

    #[test]
    fn received_one_random_blob_never_panics(data in proptest::collection::vec(any::<u8>(), 0..10_000)) {
        let mut rig = Rig::new(config());
        let id = rig.accept(LISTENER).unwrap();
        rig.received(id, &data);
        rig.received(id, &data);
        prop_assert_eq!(rig.stale_events(), 0);
    }
}
