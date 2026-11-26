//! Runs of the simulator with small numbers.
#![allow(missing_docs, clippy::unwrap_used)]

use contract::{Cx, Event, Service, ShardInfo};
use loadsim::Error;
use loadsim::registry::{self, DialectKind, ScriptOptions, ServiceKind};
use loadsim::report::Report;
use loadsim::script::NoLinks;
use loadsim::services::echo::EchoScript;
use loadsim::sim::{self, EventKind, RunResult, ServiceSpec, SimConfig};

fn small(sessions: u64, shards: u16) -> SimConfig {
    SimConfig {
        sessions,
        shards,
        seconds: 4,
        ramp_ms: 500,
        ..SimConfig::default()
    }
}

fn fast() -> ScriptOptions {
    ScriptOptions {
        interval_ms: 300,
        churn_per_mille: 0,
        ..ScriptOptions::default()
    }
}

fn counters(r: &RunResult) -> (u64, u64, u64, u64, u64, u64, u64) {
    let s = &r.stats;
    (
        s.all_events().count(),
        s.sends,
        s.send_bytes,
        s.posts,
        s.accepts,
        s.timers_set,
        r.ready_sessions,
    )
}

#[test]
fn run_login_all_sessions_become_ready() {
    let cfg = small(600, 3);
    let r = registry::run(ServiceKind::Login, &cfg, fast()).unwrap();
    assert_eq!((r.open_sessions, r.ready_sessions), (600, 600));
    assert_eq!(r.stats.script_failures, 0);
    assert_eq!(r.stats.accepts, 600);
    assert!(r.stats.posts >= 1200, "{}", r.stats.posts); // Register + Registered for each login.
    assert_eq!(r.stats.posts_lost, 0);
    assert!(
        r.stats.handle_ns[EventKind::Timer as usize].count() == 0,
        "no timer must fire in a clean run"
    );
    assert!(r.stats.handle_ns[EventKind::Message as usize].count() >= 1200);
    assert!(Report::new("login", &cfg, &r).is_clean());
}

#[test]
fn run_same_seed_gives_same_counters() {
    let cfg = small(300, 4);
    let options = ScriptOptions {
        interval_ms: 200,
        churn_per_mille: 100,
        ..ScriptOptions::default()
    };
    let a = registry::run(ServiceKind::Login, &cfg, options).unwrap();
    let b = registry::run(ServiceKind::Login, &cfg, options).unwrap();
    assert_eq!(counters(&a), counters(&b));
    let c = registry::run(ServiceKind::Login, &SimConfig { seed: 2, ..cfg }, options).unwrap();
    assert_ne!(counters(&a), counters(&c));
}

#[test]
fn run_login_with_churn_reconnects() {
    let cfg = small(200, 2);
    let options = ScriptOptions {
        interval_ms: 100,
        churn_per_mille: 200,
        ..ScriptOptions::default()
    };
    let r = registry::run(ServiceKind::Login, &cfg, options).unwrap();
    assert!(r.stats.accepts > 200, "{}", r.stats.accepts);
    assert!(r.stats.closes_by_client > 0);
    assert_eq!(r.stats.script_failures, 0);
}

#[test]
fn run_echo_each_packet_gets_a_reply() {
    let cfg = small(100, 1);
    let r = registry::run(ServiceKind::Echo, &cfg, fast()).unwrap();
    assert_eq!(r.stats.script_failures, 0);
    assert_eq!(r.ready_sessions, 100);
    assert!(r.stats.sends >= 100 * 10, "{}", r.stats.sends);
    assert_eq!(
        r.stats.sends,
        r.stats.handle_ns[EventKind::Packet as usize].count()
    );
}

#[test]
fn run_more_shards_than_sessions_is_ok() {
    let r = registry::run(ServiceKind::Login, &small(3, 8), fast()).unwrap();
    assert_eq!(r.ready_sessions, 3);
}

#[test]
fn run_bad_config_is_an_error() {
    for cfg in [
        small(10, 0),
        SimConfig {
            tick_ms: 0,
            ..small(10, 1)
        },
        SimConfig {
            queue_capacity: 0,
            ..small(10, 1)
        },
    ] {
        assert!(matches!(
            registry::run(ServiceKind::Echo, &cfg, fast()),
            Err(Error::BadConfig(_))
        ));
    }
}

/// A service that panics on its first packet on shard 1.
struct Bomb(ShardInfo);

impl Service for Bomb {
    type Config = ();
    type Msg = ();
    type Job = ();

    fn new(_: &(), shard: ShardInfo) -> Self {
        Self(shard)
    }

    #[allow(clippy::panic)]
    fn handle(&mut self, _: &mut Cx<'_, (), ()>, event: Event<'_, ()>) {
        if matches!(event, Event::Packet { .. }) && self.0.id.0 == 1 {
            panic!("bomb");
        }
    }
}

#[test]
fn run_panic_in_a_service_stops_all_shards() {
    let script = EchoScript {
        interval_ms: 50,
        body_len: 8,
    };
    let r = sim::run(&ServiceSpec::<Bomb>::new(()), script, NoLinks, &small(30, 3));
    assert!(matches!(r, Err(Error::ShardPanic(1))), "{:?}", r.err());
}

#[test]
fn lobbygate_clients_do_the_handshake_and_the_login() {
    let cfg = small(24, 3);
    let result = registry::run(ServiceKind::Lobbygate, &cfg, fast()).unwrap();
    assert_eq!(result.stats.script_failures, 0);
    assert_eq!(result.stats.bad_frames, 0);
    assert_eq!(result.stats.encrypt_failures, 0);
    assert_eq!(result.open_sessions, 24);
    assert_eq!(result.ready_sessions, 24);
    // Each session: the reply crypt before `HelloOk`, then the session crypt
    // (PDB: `Session::SetHandshakeParameter`, `Session::completeHandshake`).
    assert_eq!(result.stats.set_crypts, 48);
    // Hello, rule list and login for each client, and some pings.
    assert!(result.stats.decrypt_ns.count() >= 72);
    assert!(result.stats.encrypt_ns.count() >= 72);
}

#[test]
fn lobbygate_r2019_clients_do_the_handshake_and_the_login() {
    let cfg = small(12, 2);
    let options = ScriptOptions {
        dialect: DialectKind::R2019,
        ..fast()
    };
    let result = registry::run(ServiceKind::Lobbygate, &cfg, options).unwrap();
    assert_eq!(result.stats.script_failures, 0);
    assert_eq!(result.ready_sessions, 12);
}

/// A client that sends one frame that the crypt of the service refuses.
struct BadFrameScript;

impl loadsim::script::ClientScript for BadFrameScript {
    type State = ();

    fn on_open(&self, _state: &mut (), cx: &mut loadsim::script::ClientCx<'_>) {
        // The header of a hello frame (code 4, 256 bytes) with data that is not RSA data.
        let mut wire = vec![0x40, 0x40];
        wire.resize(2 + 256, 0xEE);
        cx.send_wire(&wire);
    }

    fn on_reply(&self, _state: &mut (), cx: &mut loadsim::script::ClientCx<'_>, _cmd: u16, _body: &[u8]) {
        cx.fail();
    }

    fn on_closed(
        &self,
        _state: &mut (),
        cx: &mut loadsim::script::ClientCx<'_>,
        reason: contract::CloseReason,
    ) {
        if reason != contract::CloseReason::BadFrame {
            cx.fail();
        }
    }
}

#[test]
fn wire_mode_closes_a_session_for_a_bad_frame() {
    let cfg = small(6, 2);
    let (spec, _) =
        loadsim::services::lobbygate::spec(cfg.listener, 1, core_lobbygate::DialectId::Kr167).unwrap();
    let links = loadsim::services::lobbygate::LobbyDScript::default();
    let result = sim::run(&spec, BadFrameScript, links, &cfg).unwrap();
    assert_eq!(result.stats.bad_frames, 6);
    assert_eq!(result.open_sessions, 0);
    // The script counts a failure for each other close reason.
    assert_eq!(result.stats.script_failures, 0);
    // The service gets no packet event for a bad frame, and one close event.
    // The one packet event is `HelloOk` from the fake LobbyDaemon.
    assert_eq!(result.stats.handle_ns[EventKind::Packet as usize].count(), 1);
    assert_eq!(result.stats.handle_ns[EventKind::Closed as usize].count(), 6);
}
