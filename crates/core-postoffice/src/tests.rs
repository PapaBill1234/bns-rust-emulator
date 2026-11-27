//! Harness tests. One test for each handler branch. The name is `<pdb_function>_<case>`.

use std::net::SocketAddr;

use contract::service::{JobRunner, Origin};
use contract::testing::{Harness, Recorded};
use contract::{
    Address, CloseMode, Command, Decode, Encode, Event, ListenerId, Reader, SessionId, ShardId, ShardInfo,
    Writer,
};
use economy::EconomyHeader;
use economy::text_packet::{compose_text, decompose_text, text_units};
use proto::Fields;
use proto::cache_economy::*;
use proto::cache_gate::*;
use proto::fragment::MAX_FRAGMENT_PAYLOAD;
use proto::post_office::*;
use proto::post_office_service::*;

use crate::PostOfficeConfig;
use crate::post_context::tests::{money, request_bytes, sample_post};
use crate::post_context::{PostInfo, PostStatus};
use crate::post_office_daemon::{
    AGENT_LISTENER, CACHEGATE_LINK, MANAGEMENT_LISTENER, Msg, PostOfficeDaemon, TIMER_RELAY_TIMEOUT_CHECKER,
    TIMER_UNSENT_POST_CHECKER, WORLD_LISTENER, ping_timer,
};
use crate::post_office_db::{Job, MemoryStore, PostOfficeStore, StoreRunner};
use crate::world_config_manager::WorldConfig;

type Rec = Recorded<Msg, Job>;

const CG_RELAY: u16 = CacheGatePacketCommand::CACHE_GATE_RELAY_CMD.0;
const CG_FRAGMENT_RELAY: u16 = CacheGatePacketCommand::CACHE_GATE_FRAGMENT_RELAY_CMD.0;

const SERVICE_WID: u16 = 1010;
const WID_A: u16 = 2010;
const WID_B: u16 = 3010;
const IP: u32 = 0x0100_007F;
const PORT: u16 = 20100;

fn cfg() -> PostOfficeConfig {
    PostOfficeConfig {
        worlds: [WID_A, WID_B]
            .iter()
            .map(|&wid| WorldConfig {
                wid,
                ip_address: IP,
                internal_port: PORT,
            })
            .collect(),
        ..PostOfficeConfig::default()
    }
}

fn enc<P: Encode>(packet: &P) -> Vec<u8> {
    let mut body = Vec::new();
    packet.encode(&mut Writer::new(&mut body, 1 << 20)).unwrap();
    body
}

fn dec<P: for<'a> Decode<'a>>(body: &[u8]) -> P {
    P::decode(&mut Reader::new(body)).unwrap()
}

/// The first packet `P` that went to `session`.
fn sent<P: Command + for<'a> Decode<'a>>(recs: &[Rec], session: SessionId) -> Option<P> {
    recs.iter().find_map(|r| match r {
        Recorded::Send {
            session: s,
            cmd,
            body,
        } if *s == session && *cmd == P::CMD => Some(dec(body)),
        _ => None,
    })
}

fn closed(recs: &[Rec], session: SessionId) -> bool {
    recs.iter()
        .any(|r| matches!(r, Recorded::Close { session: s, mode: CloseMode::Graceful } if *s == session))
}

fn sends(recs: &[Rec]) -> usize {
    recs.iter().filter(|r| matches!(r, Recorded::Send { .. })).count()
}

fn timer_at(recs: &[Rec], token: contract::TimerToken) -> Option<u64> {
    recs.iter().find_map(|r| match r {
        Recorded::SetTimer { token: t, at } if *t == token => Some(at.0),
        _ => None,
    })
}

/// The text of a management reply.
fn text(recs: &[Rec], session: SessionId) -> String {
    recs.iter()
        .find_map(|r| match r {
            Recorded::Send {
                session: s,
                cmd,
                body,
            } if *s == session => {
                let mut out = String::new();
                assert!(decompose_text(*cmd, body, &mut out));
                Some(out)
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// One relay request that the daemon sent on the link.
struct Relay {
    header: OuterWorldDdataHeader,
    economy: EconomyHeader,
    body: Vec<u8>,
}

fn parse_relay(payload: &[u8]) -> Relay {
    let mut r = Reader::new(payload);
    let header = OuterWorldDdataHeader::decode(&mut r).unwrap();
    assert_eq!(r.u16().unwrap(), header.hint);
    let economy = EconomyHeader {
        from_wid: r.u16().unwrap(),
        to_wid: r.u16().unwrap(),
        relay_tid: r.u64().unwrap(),
    };
    Relay {
        header,
        economy,
        body: r.rest().to_vec(),
    }
}

/// Cuts a payload into fragment frames at the frame size. Each item is `(marker, chunk)`. The marker
/// is the full size in the first frame, 0 in the last frame and -1 between them.
fn fragments(payload: &[u8]) -> impl Iterator<Item = (i32, &[u8])> {
    let count = payload.len().div_ceil(MAX_FRAGMENT_PAYLOAD).max(1);
    let full = i32::try_from(payload.len()).unwrap();
    payload
        .chunks(MAX_FRAGMENT_PAYLOAD)
        .enumerate()
        .map(move |(i, chunk)| {
            let marker = if i == 0 {
                full
            } else if i + 1 == count {
                0
            } else {
                -1
            };
            (marker, chunk)
        })
}

struct T {
    h: Harness<PostOfficeDaemon>,
    db: StoreRunner<MemoryStore>,
    next: u32,
}

impl T {
    fn new() -> Self {
        Self::with(&cfg())
    }

    fn with(cfg: &PostOfficeConfig) -> Self {
        Self {
            h: Harness::new(cfg),
            db: StoreRunner(MemoryStore::new()),
            next: 0,
        }
    }

    fn id(&mut self) -> SessionId {
        self.next += 1;
        contract::testing::session(self.next)
    }

    fn accept(&mut self, listener: ListenerId) -> SessionId {
        let session = self.id();
        let peer: SocketAddr = "127.0.0.1:1".parse().unwrap();
        let recs = self.h.feed(Event::Accepted {
            session,
            listener,
            peer,
        });
        assert!(recs.is_empty());
        session
    }

    /// Feeds a packet and runs all jobs that follow.
    fn packet(&mut self, session: SessionId, cmd: u16, body: &[u8]) -> Vec<Rec> {
        let recs = self.h.packet(session, cmd, body);
        self.run_jobs(recs)
    }

    fn timer(&mut self, token: contract::TimerToken) -> Vec<Rec> {
        let recs = self.h.feed(Event::Timer { token });
        self.run_jobs(recs)
    }

    /// Runs each job on the memory store and feeds the result back. Returns all other actions.
    fn run_jobs(&mut self, recs: Vec<Rec>) -> Vec<Rec> {
        let mut out = Vec::new();
        let mut queue: std::collections::VecDeque<Rec> = recs.into();
        while let Some(rec) = queue.pop_front() {
            match rec {
                Recorded::Job { job } => {
                    if let Some(msg) = self.db.run(job) {
                        queue.extend(self.h.feed(Event::Message {
                            from: Origin::Job,
                            msg,
                        }));
                    }
                }
                other => out.push(other),
            }
        }
        out
    }

    /// Connects the CacheGate link and makes it available.
    fn link_up(&mut self) -> SessionId {
        let session = self.id();
        let recs = self.h.feed(Event::Connected {
            session,
            link: CACHEGATE_LINK,
            first: true,
        });
        let hello: CacheGateHello = sent(&recs, session).unwrap();
        assert_eq!(
            hello,
            CacheGateHello {
                packet_version: 4,
                economy_packet_version: 10,
                wid: SERVICE_WID.cast_signed()
            }
        );
        assert!(self.h.packet(session, CacheGateHelloOk::CMD, &[]).is_empty());
        session
    }

    /// Sends one ping to `wid`. Returns the request.
    fn ping(&mut self, cg: SessionId, wid: u16) -> Relay {
        let recs = self.timer(ping_timer(wid));
        self.one_relay(&recs, cg)
    }

    /// Makes the watchdog of `wid` available.
    fn ping_ok(&mut self, cg: SessionId, wid: u16) {
        let relay = self.ping(cg, wid);
        assert_eq!(relay.header.hint, CacheEconomyPingReq::CMD);
        let ping_seq = Reader::new(&relay.body).u64().unwrap();
        let recs = self.reply(
            cg,
            &relay,
            &CacheEconomyPingOk {
                from_wid: relay.economy.from_wid.cast_signed(),
                to_wid: relay.economy.to_wid.cast_signed(),
                relay_tid: relay.economy.relay_tid.cast_signed(),
                ping_seq: ping_seq.cast_signed(),
            },
        );
        assert_eq!(timer_at(&recs, ping_timer(wid)), Some(self.h.now.0 + 60_000));
    }

    /// The link and both worlds are available.
    fn ready() -> (Self, SessionId) {
        let mut t = Self::new();
        let cg = t.link_up();
        t.ping_ok(cg, WID_A);
        t.ping_ok(cg, WID_B);
        (t, cg)
    }

    fn one_relay(&self, recs: &[Rec], cg: SessionId) -> Relay {
        let bodies: Vec<&Vec<u8>> = recs
            .iter()
            .filter_map(|r| match r {
                Recorded::Send {
                    session,
                    cmd: CG_RELAY,
                    body,
                } if *session == cg => Some(body),
                _ => None,
            })
            .collect();
        assert_eq!(bodies.len(), 1, "one relay request, got {recs:?}");
        let relay = parse_relay(bodies[0]);
        assert_eq!(relay.header.from_wid, SERVICE_WID);
        assert_eq!(relay.header.tid, relay.economy.relay_tid);
        relay
    }

    /// Joins the fragment relay frames of a deliver post request.
    fn deliver_relay(&self, recs: &[Rec], cg: SessionId) -> Option<Relay> {
        let mut payload = Vec::new();
        let mut total = 0;
        for rec in recs {
            if let Recorded::Send {
                session,
                cmd: CG_FRAGMENT_RELAY,
                body,
            } = rec
            {
                assert_eq!(*session, cg);
                let mut r = Reader::new(body);
                let head = r.i32().unwrap();
                if head > 0 {
                    total = head;
                }
                payload.extend_from_slice(r.rest());
            }
        }
        if payload.is_empty() {
            return None;
        }
        assert_eq!(usize::try_from(total).unwrap(), payload.len());
        let relay = parse_relay(&payload);
        assert_eq!(relay.header.hint, CacheEconomyDeliverPostReq::CMD);
        Some(relay)
    }

    /// Sends a CacheEconomy reply in a `CacheGate_RelayCmd`.
    fn reply<P: Command + Encode>(&mut self, cg: SessionId, relay: &Relay, packet: &P) -> Vec<Rec> {
        let mut body = Vec::new();
        let header = OuterWorldDdataHeader {
            from_wid: relay.header.to_wid,
            to_wid: SERVICE_WID,
            tid: relay.header.tid,
            hint: P::CMD,
            reserved: 0,
        };
        let mut w = Writer::new(&mut body, 1 << 20);
        header.fields(&mut w).unwrap();
        w.u16(P::CMD).unwrap();
        packet.encode(&mut w).unwrap();
        self.packet(cg, CG_RELAY, &body)
    }

    /// Sends `CacheGate_RelayFailCmd` or `CacheGate_RelayInvalidCmd` for a request.
    fn relay_error(&mut self, cg: SessionId, relay: &Relay, invalid: bool, reason: u16) -> Vec<Rec> {
        let mut body = Vec::new();
        let header = OuterWorldDdataHeader {
            to_wid: SERVICE_WID,
            from_wid: relay.header.to_wid,
            ..relay.header
        };
        let mut w = Writer::new(&mut body, 1 << 20);
        header.fields(&mut w).unwrap();
        if invalid {
            w.u16(relay.header.to_wid).unwrap();
        }
        w.u16(reason).unwrap();
        let command = if invalid {
            CacheGateRelayInvalid::CMD
        } else {
            CacheGateRelayFail::CMD
        };
        self.packet(cg, command, &body)
    }

    fn world_hello(wid: u16) -> PostOfficeServiceHelloReq {
        PostOfficeServiceHelloReq {
            postoffice_service_packet_version: 16,
            economy_common_packet_version: 10,
            wid: wid.cast_signed(),
            ip_address: IP.cast_signed(),
            port_no: PORT.cast_signed(),
        }
    }

    /// A world session after a good hello.
    fn world(&mut self, wid: u16) -> SessionId {
        let session = self.accept(WORLD_LISTENER);
        let recs = self.packet(session, 1, &enc(&Self::world_hello(wid)));
        assert_eq!(sent(&recs, session), Some(PostOfficeServiceHelloOk {}));
        assert!(!closed(&recs, session));
        session
    }

    /// An agent session after a good hello.
    fn agent(&mut self) -> SessionId {
        let session = self.accept(AGENT_LISTENER);
        let recs = self.packet(session, 1, &enc(&agent_hello()));
        assert_eq!(sent(&recs, session), Some(PostOfficeHelloOk {}));
        session
    }

    /// Sends a register request in fragments.
    fn register(&mut self, session: SessionId, command: u16, post: &PostInfo, tid: u64) -> Vec<Rec> {
        let payload = request_bytes(post, tid);
        let mut out = Vec::new();
        for (total, chunk) in fragments(&payload) {
            let mut body = total.to_le_bytes().to_vec();
            body.extend_from_slice(chunk);
            out.extend(self.packet(session, command, &body));
        }
        out
    }

    fn management(&mut self, session: SessionId, command: &str) -> Vec<Rec> {
        let mut body = Vec::new();
        compose_text(&mut Writer::new(&mut body, 4096), command).unwrap();
        self.packet(session, text_units(command).unwrap(), &body)
    }
}

fn agent_hello() -> PostOfficeHelloReq {
    PostOfficeHelloReq {
        postoffice_packet_version: 15,
        postoffice_agent_packet_version: 1,
        economy_common_packet_version: 10,
        agent_wid: WID_A.cast_signed(),
        connection_type: 0,
    }
}

fn retrieve_body(game_tid: u64, target_wid: u16, name: &str) -> Vec<u8> {
    let mut body = Vec::new();
    let units: Vec<u16> = name.encode_utf16().collect();
    Writer::new(&mut body, 4096)
        .u64(game_tid)
        .unwrap()
        .u16(target_wid)
        .unwrap()
        .wstr_units(&units)
        .unwrap();
    body
}

// ---- PostOfficeDaemon ----

#[test]
fn post_office_daemon_start_sets_link_job_and_timers() {
    let mut h = Harness::<PostOfficeDaemon>::with_shard(
        &cfg(),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    let recs = h.feed(Event::Start);
    assert!(recs.contains(&Recorded::Connect { link: CACHEGATE_LINK }));
    assert!(recs.contains(&Recorded::Job {
        job: Job::LoadPostList
    }));
    assert_eq!(timer_at(&recs, TIMER_RELAY_TIMEOUT_CHECKER), Some(1000));
    assert_eq!(timer_at(&recs, TIMER_UNSENT_POST_CHECKER), Some(1000));
    assert_eq!(timer_at(&recs, ping_timer(WID_A)), Some(1000));
    assert_eq!(timer_at(&recs, ping_timer(WID_B)), Some(1000));
}

#[test]
fn post_office_daemon_start_invalid_config() {
    let bad = PostOfficeConfig {
        ping_interval: 0,
        ..cfg()
    };
    let mut h = Harness::<PostOfficeDaemon>::with_shard(
        &bad,
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    assert_eq!(h.feed(Event::Start), vec![Recorded::Shutdown]);
}

#[test]
fn post_office_daemon_init_world_config_dependency_manager_wid_out_of_range_stops_start() {
    // wid / 1000 >= 33: `initWatchdogManager` fails, so the daemon does not start.
    let mut bad = cfg();
    bad.worlds.push(WorldConfig {
        wid: 33_000,
        ip_address: IP,
        internal_port: PORT,
    });
    let mut h = Harness::<PostOfficeDaemon>::with_shard(
        &bad,
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    assert_eq!(h.feed(Event::Start), vec![Recorded::Shutdown]);
}

const WID_C: u16 = 4010;

fn reload(t: &mut T, worlds: Option<Vec<WorldConfig>>) -> Vec<Rec> {
    let recs = t.h.feed(Event::Message {
        from: Origin::Host,
        msg: Msg::Reload {
            worlds: worlds.map(std::sync::Arc::new),
        },
    });
    t.run_jobs(recs)
}

fn hello_reason(t: &mut T, hello: &PostOfficeServiceHelloReq) -> Option<u16> {
    let session = t.accept(WORLD_LISTENER);
    let recs = t.packet(session, 1, &enc(hello));
    if sent::<PostOfficeServiceHelloOk>(&recs, session).is_some() {
        return None;
    }
    sent::<PostOfficeServiceHelloFail>(&recs, session).map(|fail| fail.fail_reason.0)
}

#[test]
fn post_office_daemon_reload_adds_new_worlds_and_updates_addresses() {
    let mut t = T::new();
    let hello_c = T::world_hello(WID_C);
    let world_config_mismatch = hello_reason(&mut t, &hello_c).unwrap();
    // A failed file read changes nothing.
    assert!(reload(&mut t, None).is_empty());
    assert_eq!(hello_reason(&mut t, &hello_c), Some(world_config_mismatch));
    // A new world C, and world A on a new port.
    let mut worlds = cfg().worlds;
    worlds[0].internal_port = PORT + 1;
    worlds.push(WorldConfig {
        wid: WID_C,
        ip_address: IP,
        internal_port: PORT,
    });
    let recs = reload(&mut t, Some(worlds));
    // The new watchdog sends its first ping after 1 s.
    assert_eq!(
        recs,
        vec![Recorded::SetTimer {
            token: ping_timer(WID_C),
            at: contract::Millis(t.h.now.0 + 1000)
        }]
    );
    assert_eq!(hello_reason(&mut t, &hello_c), None);
    assert_eq!(
        hello_reason(&mut t, &T::world_hello(WID_A)),
        Some(world_config_mismatch)
    );
    let moved = PostOfficeServiceHelloReq {
        port_no: (PORT + 1).cast_signed(),
        ..T::world_hello(WID_A)
    };
    assert_eq!(hello_reason(&mut t, &moved), None);
    // C has an unsent list and a watchdog now.
    let cg = t.link_up();
    t.ping_ok(cg, WID_C);
    assert!(t.h.service.check_destination_service_state(WID_C));
    // A world out of range stops the reload after the unsent lists.
    let mut far = cfg().worlds;
    far.push(WorldConfig {
        wid: 40_000,
        ip_address: IP,
        internal_port: PORT,
    });
    assert!(reload(&mut t, Some(far)).is_empty());
}

#[test]
fn post_office_daemon_on_accept_unknown_listener() {
    let mut t = T::new();
    let session = t.id();
    let peer: SocketAddr = "127.0.0.1:1".parse().unwrap();
    let recs = t.h.feed(Event::Accepted {
        session,
        listener: ListenerId(99),
        peer,
    });
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session,
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn post_office_daemon_load_post_list_fills_unsent_list() {
    let mut t = T::new();
    t.db.0.register_post(&sample_post(WID_A)).unwrap();
    let recs = t.run_jobs(vec![Recorded::Job {
        job: Job::LoadPostList,
    }]);
    assert!(recs.is_empty());
    // The checker delivers the post when the world is available.
    assert!(
        t.timer(TIMER_UNSENT_POST_CHECKER)
            .iter()
            .all(|r| !matches!(r, Recorded::Send { .. }))
    );
    let cg = t.link_up();
    t.ping_ok(cg, WID_A);
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert_eq!(timer_at(&recs, TIMER_UNSENT_POST_CHECKER), Some(t.h.now.0 + 5000));
    let relay = t.deliver_relay(&recs, cg).unwrap();
    assert_eq!(relay.header.to_wid, WID_A);
}

#[test]
fn post_office_daemon_load_all_unsent_post_from_db_failure_stops_start() {
    let mut t = T::new();
    t.db.0.fail = Some(9);
    let recs = t.run_jobs(vec![Recorded::Job {
        job: Job::LoadPostList,
    }]);
    assert_eq!(recs, vec![Recorded::Shutdown]);
}

#[test]
fn post_office_daemon_names_and_print_dependency() {
    use crate::post_office_daemon as d;
    assert_eq!(
        (d::SHORT_NAME, d::NAME, d::SERVICE_NAME, d::DESCRIPTIONS),
        (
            "postofficed",
            "PostOfficeDaemon",
            "BnS postofficed",
            "Blade&Soul PostOffice Daemon"
        )
    );
    assert_eq!((d::TIMER_INTERVAL, d::TIMER_MAX_TIME), (1000, 20));
    assert_eq!(
        d::print_dependency(),
        "packet postoffice 15.0\npacket postoffice-service 16.0\npacket cachegate 4.0\n\
         packet cache-economy 15.0\npacket economy-common 10.0\nlib xmlreader 15.0\n\
         config bns-common-config 2\n"
    );
}

#[test]
fn post_info_post_info_and_post_context_post_context_give_zero_post() {
    let post = PostInfo::default();
    assert_eq!(
        (post.post_id, post.invoice_id, post.post_type, post.recipient_wid),
        (0, 0, 0, 0)
    );
    assert!(post.sender_name.is_empty() && post.post_title.is_empty() && post.post_message.is_empty());
    assert_eq!(post.post_status, PostStatus(0));
    assert!(post.items.is_empty());
}

/// The recipient wid of each deliver post request, in send order.
fn deliver_order(recs: &[Rec]) -> Vec<u16> {
    recs.iter()
        .filter_map(|r| match r {
            Recorded::Send {
                cmd: CG_FRAGMENT_RELAY,
                body,
                ..
            } => {
                let mut r = Reader::new(body);
                (r.i32().unwrap() > 0).then(|| OuterWorldDdataHeader::decode(&mut r).unwrap().to_wid)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn unsent_post_context_manager_check_unsent_post_takes_one_post_of_each_world_in_each_pass() {
    let mut t = T::new();
    for (invoice_id, wid) in (1..).zip([WID_B, WID_A, WID_B, WID_A]) {
        let post = PostInfo {
            invoice_id,
            ..sample_post(wid)
        };
        t.db.0.register_post(&post).unwrap();
    }
    t.run_jobs(vec![Recorded::Job {
        job: Job::LoadPostList,
    }]);
    let cg = t.link_up();
    t.ping_ok(cg, WID_A);
    t.ping_ok(cg, WID_B);
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert_eq!(deliver_order(&recs), vec![WID_A, WID_B, WID_A, WID_B]);
}

#[test]
fn post_delivery_event_handle_event_invalid_status_keeps_post_unsent() {
    let mut t = T::new();
    let post_id = t.db.0.register_post(&sample_post(WID_A)).unwrap();
    t.run_jobs(vec![Recorded::Job {
        job: Job::LoadPostList,
    }]);
    let cg = t.link_up();
    t.ping_ok(cg, WID_A);
    t.h.service.posts.get_context(post_id).unwrap().post_status = PostStatus::DELIVERY_FAILURE;
    // deliverPost fails: the post context goes, and the post waits again with no context. The
    // next pass loads it from the database and delivers it.
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert_eq!(deliver_order(&recs), vec![WID_A]);
    assert_eq!(
        t.h.service.posts.get_context(post_id).unwrap().post_status,
        PostStatus::DELIVERING
    );
    assert_eq!(t.h.service.unsent.count(WID_A), 0);
}

// ---- agent port ----

#[test]
fn agent_packet_handler_not_authorized_command() {
    let mut t = T::new();
    let s = t.accept(AGENT_LISTENER);
    let recs = t.packet(s, PostOfficeRegisterPostReq::CMD, &[]);
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: s,
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn agent_packet_handler_invalid_command() {
    let mut t = T::new();
    let s = t.agent();
    let recs = t.packet(s, 9, &[]);
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: s,
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn handle_post_office_hello_req_ok() {
    let mut t = T::new();
    let s = t.agent();
    // A second hello is legal.
    let recs = t.packet(s, 1, &enc(&agent_hello()));
    assert_eq!(sent(&recs, s), Some(PostOfficeHelloOk {}));
}

#[test]
fn handle_post_office_hello_req_fail_reasons() {
    let cases: [(Vec<u8>, u16); 4] = [
        (vec![1, 2, 3], 2),
        (
            enc(&PostOfficeHelloReq {
                connection_type: 1,
                ..agent_hello()
            }),
            4,
        ),
        (
            enc(&PostOfficeHelloReq {
                postoffice_packet_version: 14,
                ..agent_hello()
            }),
            5,
        ),
        (
            enc(&PostOfficeHelloReq {
                economy_common_packet_version: 9,
                ..agent_hello()
            }),
            5,
        ),
    ];
    for (body, reason) in cases {
        let mut t = T::new();
        let s = t.accept(AGENT_LISTENER);
        let recs = t.packet(s, 1, &body);
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeHelloFail {
                fail_reason: PostOfficeFailReason(reason)
            })
        );
        assert!(closed(&recs, s));
        // The session is not authorized.
        assert!(closed(&t.packet(s, 4, &[]), s));
    }
}

#[test]
fn handle_post_office_register_post_req_ok_and_deliver_success() {
    let (mut t, cg) = T::ready();
    let s = t.agent();
    let recs = t.register(s, PostOfficeRegisterPostReq::CMD, &sample_post(WID_A), 9);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeRegisterPostOk { tid: 9, post_id: 1 })
    );
    let relay = t.deliver_relay(&recs, cg).unwrap();
    assert_eq!(relay.header.to_wid, WID_A);
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::REGISTERED);
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostOk {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
        },
    );
    assert!(recs.is_empty());
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::DELIVERY_SUCCESS);
    // The context is gone: a second reply has no effect.
    assert!(
        t.reply(
            cg,
            &relay,
            &CacheEconomyDeliverPostOk {
                from_wid: relay.economy.from_wid.cast_signed(),
                to_wid: relay.economy.to_wid.cast_signed(),
                relay_tid: relay.economy.relay_tid.cast_signed()
            }
        )
        .is_empty()
    );
}

#[test]
fn handle_post_office_register_post_req_fail_reasons() {
    let (mut t, _cg) = T::ready();
    let s = t.agent();
    let fail = |t: &mut T, post: &PostInfo| {
        let recs = t.register(s, PostOfficeRegisterPostReq::CMD, post, 9);
        assert_eq!(sends(&recs), 1);
        assert!(!closed(&recs, s));
        sent::<PostOfficeRegisterPostFail>(&recs, s).unwrap()
    };
    let mut post = sample_post(WID_A);
    post.recipient_pc_id = 0;
    assert_eq!(
        fail(&mut t, &post),
        PostOfficeRegisterPostFail {
            tid: 9,
            post_id: 0,
            fail_reason: PostOfficeFailReason(6)
        }
    );
    let mut post = sample_post(WID_A);
    post.items[0].item_level = 1;
    assert_eq!(fail(&mut t, &post).fail_reason, PostOfficeFailReason(8));
    let mut post = sample_post(WID_A);
    post.items = (1..=11).map(money).collect();
    assert_eq!(fail(&mut t, &post).fail_reason, PostOfficeFailReason(7));
    // A payload that does not decode.
    let recs = t.packet(s, PostOfficeRegisterPostReq::CMD, &[3, 0, 0, 0, 1, 2, 3]);
    assert_eq!(
        sent::<PostOfficeRegisterPostFail>(&recs, s).unwrap().fail_reason,
        PostOfficeFailReason(2)
    );
    // The database refuses the post.
    t.db.0.fail = Some(9);
    assert_eq!(
        fail(&mut t, &sample_post(WID_A)).fail_reason,
        PostOfficeFailReason(3)
    );
    t.db.0.fail = None;
    t.register(s, PostOfficeRegisterPostReq::CMD, &sample_post(WID_A), 9);
    assert_eq!(
        fail(&mut t, &sample_post(WID_A)).fail_reason,
        PostOfficeFailReason(12)
    );
}

#[test]
fn handle_post_office_register_post_req_bad_fragment() {
    let mut t = T::new();
    let s = t.agent();
    // A total length below the fragment size.
    let recs = t.packet(s, PostOfficeRegisterPostReq::CMD, &[1, 0, 0, 0, 1, 2, 3]);
    assert!(recs.is_empty());
}

// ---- world port ----

#[test]
fn world_packet_handler_not_authorized_command() {
    let mut t = T::new();
    let s = t.accept(WORLD_LISTENER);
    let recs = t.packet(s, 4, &retrieve_body(1, WID_B, "Bob"));
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: s,
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn world_packet_handler_invalid_command() {
    let mut t = T::new();
    let s = t.world(WID_A);
    let recs = t.packet(s, 0x30, &[]);
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: s,
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn handle_post_office_service_hello_req_fail_reasons() {
    let ok = T::world_hello(WID_A);
    let cases: [(Vec<u8>, u16); 9] = [
        (vec![1], 2),
        (
            enc(&PostOfficeServiceHelloReq {
                postoffice_service_packet_version: 0,
                ..ok
            }),
            5,
        ),
        (
            enc(&PostOfficeServiceHelloReq {
                economy_common_packet_version: -1,
                ..ok
            }),
            5,
        ),
        (enc(&PostOfficeServiceHelloReq { wid: 0, ..ok }), 5),
        (enc(&PostOfficeServiceHelloReq { ip_address: 0, ..ok }), 5),
        (enc(&PostOfficeServiceHelloReq { port_no: 0, ..ok }), 5),
        (
            enc(&PostOfficeServiceHelloReq {
                postoffice_service_packet_version: 15,
                ..ok
            }),
            6,
        ),
        (
            enc(&PostOfficeServiceHelloReq {
                economy_common_packet_version: 11,
                ..ok
            }),
            7,
        ),
        (
            enc(&PostOfficeServiceHelloReq {
                port_no: (PORT + 1).cast_signed(),
                ..ok
            }),
            8,
        ),
    ];
    for (body, reason) in cases {
        let mut t = T::new();
        let s = t.accept(WORLD_LISTENER);
        let recs = t.packet(s, 1, &body);
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeServiceHelloFail {
                fail_reason: PostOfficeServiceFailReason(reason)
            }),
            "reason {reason}"
        );
        assert!(closed(&recs, s));
    }
}

#[test]
fn handle_post_office_service_hello_req_duplicated_connection() {
    let mut t = T::new();
    let old = t.world(WID_A);
    let new = t.accept(WORLD_LISTENER);
    let recs = t.packet(new, 1, &enc(&T::world_hello(WID_A)));
    assert!(closed(&recs, old));
    assert_eq!(
        sent(&recs, new),
        Some(PostOfficeServiceHelloFail {
            fail_reason: PostOfficeServiceFailReason(9)
        })
    );
    assert!(closed(&recs, new));
    // The old session lost its wid. The late close of the two sessions leaves the table empty.
    assert!(closed(&t.packet(old, 4, &retrieve_body(1, WID_B, "Bob")), old));
    t.h.feed(Event::Closed {
        session: old,
        reason: contract::service::CloseReason::Local,
    });
    t.h.feed(Event::Closed {
        session: new,
        reason: contract::service::CloseReason::Local,
    });
    t.world(WID_A);
}

#[test]
fn handle_post_office_service_hello_req_second_hello_on_same_session_kicks_it() {
    let mut t = T::new();
    let s = t.world(WID_A);
    // The C++ finds the old channel of the wid and closes it. The old channel is this session.
    let recs = t.packet(s, 1, &enc(&T::world_hello(WID_A)));
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceHelloFail {
            fail_reason: PostOfficeServiceFailReason(9)
        })
    );
    assert!(closed(&recs, s));
    assert!(!t.h.service.world_channels.contains_key(&WID_A));
}

#[test]
fn world_session_handler_on_close_removes_channel() {
    let mut t = T::new();
    let s = t.world(WID_A);
    assert!(t.h.service.world_channels.contains_key(&WID_A));
    t.h.feed(Event::Closed {
        session: s,
        reason: contract::service::CloseReason::Remote,
    });
    assert!(!t.h.service.world_channels.contains_key(&WID_A));
    // An unknown world session closes with no effect.
    let s = t.accept(WORLD_LISTENER);
    assert!(
        t.h.feed(Event::Closed {
            session: s,
            reason: contract::service::CloseReason::Remote
        })
        .is_empty()
    );
}

#[test]
fn handle_post_office_service_retrieve_character_info_req_guards() {
    let (mut t, _cg) = T::ready();
    let s = t.world(WID_A);
    let cases: [(Vec<u8>, u64, u16); 5] = [
        (vec![1, 2], 0, 2),
        (retrieve_body(0, WID_B, "Bob"), 0, 10),
        (retrieve_body(7, 0, "Bob"), 7, 10),
        (retrieve_body(7, WID_B, ""), 7, 10),
        (retrieve_body(7, WID_A, "Bob"), 7, 12),
    ];
    for (body, game_tid, fail_reason) in cases {
        let recs = t.packet(s, 4, &body);
        assert_eq!(recs.len(), 1);
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeServiceRetrieveCharacterInfoFail {
                game_tid: game_tid.cast_signed(),
                fail_reason: PostOfficeServiceFailReason(fail_reason)
            })
        );
    }
}

#[test]
fn handle_post_office_service_retrieve_character_info_req_service_not_available() {
    let mut t = T::new();
    let s = t.world(WID_A);
    // No link.
    let recs = t.packet(s, 4, &retrieve_body(7, WID_B, "Bob"));
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: 7,
            fail_reason: PostOfficeServiceFailReason(4)
        })
    );
    // The link is up, but the watchdog of the world is not.
    let cg = t.link_up();
    let recs = t.packet(s, 4, &retrieve_body(7, WID_B, "Bob"));
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: 7,
            fail_reason: PostOfficeServiceFailReason(4)
        })
    );
    // A world that is not in the config.
    t.ping_ok(cg, WID_B);
    let recs = t.packet(s, 4, &retrieve_body(7, 4010, "Bob"));
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: 7,
            fail_reason: PostOfficeServiceFailReason(4)
        })
    );
}

#[test]
fn handle_post_office_service_retrieve_character_info_req_relay_results() {
    let (mut t, cg) = T::ready();
    let s = t.world(WID_A);
    let request = |t: &mut T| {
        let recs = t.packet(s, 4, &retrieve_body(7, WID_B, "Bob"));
        let relay = t.one_relay(&recs, cg);
        assert_eq!(relay.header.hint, 1037);
        assert_eq!(relay.header.to_wid, WID_B);
        assert_eq!(
            relay.body,
            retrieve_body(7, 0, "Bob")[..8]
                .iter()
                .chain(&retrieve_body(7, 0, "Bob")[10..])
                .copied()
                .collect::<Vec<u8>>()
        );
        relay
    };
    let fail = |recs: &[Rec]| {
        sent::<PostOfficeServiceRetrieveCharacterInfoFail>(recs, s)
            .unwrap()
            .fail_reason
    };

    let relay = request(&mut t);
    let ok = CacheEconomyRetrieveCharacterInfoOk {
        from_wid: relay.economy.from_wid.cast_signed(),
        to_wid: relay.economy.to_wid.cast_signed(),
        relay_tid: relay.economy.relay_tid.cast_signed(),
        game_tid: 7,
        result_pc_id: 55,
    };
    let recs = t.reply(cg, &relay, &ok);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRetrieveCharacterInfoOk {
            game_tid: 7,
            result_pc_id: 55
        })
    );
    // The context is gone.
    assert!(t.reply(cg, &relay, &ok).is_empty());

    for (reason, want) in [(11, 11), (12, 10), (99, 1)] {
        let relay = request(&mut t);
        let packet = CacheEconomyRetrieveCharacterInfoFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            game_tid: 7,
            fail_reason: CacheEconomyFailReason(reason),
        };
        assert_eq!(
            fail(&t.reply(cg, &relay, &packet)),
            PostOfficeServiceFailReason(want)
        );
    }
    for (invalid, reason, want) in [
        (false, 3, 4),
        (false, 9, 4),
        (false, 8, 14),
        (true, 10, 2),
        (true, 77, 1),
    ] {
        let relay = request(&mut t);
        assert_eq!(
            fail(&t.relay_error(cg, &relay, invalid, reason)),
            PostOfficeServiceFailReason(want)
        );
    }

    // A reply of a different kind, a bad header and a zero id have no effect.
    let relay = request(&mut t);
    assert!(
        t.reply(
            cg,
            &relay,
            &CacheEconomyCheckPostCapacityOk {
                from_wid: relay.economy.from_wid.cast_signed(),
                to_wid: relay.economy.to_wid.cast_signed(),
                relay_tid: relay.economy.relay_tid.cast_signed(),
                game_tid: 7
            }
        )
        .is_empty()
    );
    let bad = EconomyHeader {
        to_wid: WID_A,
        ..relay.economy
    };
    assert!(
        t.reply(
            cg,
            &relay,
            &CacheEconomyRetrieveCharacterInfoOk {
                from_wid: bad.from_wid.cast_signed(),
                to_wid: bad.to_wid.cast_signed(),
                relay_tid: bad.relay_tid.cast_signed(),
                ..ok
            }
        )
        .is_empty()
    );
    assert!(
        t.reply(
            cg,
            &relay,
            &CacheEconomyRetrieveCharacterInfoOk {
                result_pc_id: 0,
                ..ok
            }
        )
        .is_empty()
    );
    // Then the timeout ends the request.
    t.h.advance(15_000);
    assert_eq!(sends(&t.timer(TIMER_RELAY_TIMEOUT_CHECKER)), 0);
    t.h.advance(1);
    let recs = t.timer(TIMER_RELAY_TIMEOUT_CHECKER);
    assert_eq!(fail(&recs), PostOfficeServiceFailReason(13));
    assert_eq!(
        timer_at(&recs, TIMER_RELAY_TIMEOUT_CHECKER),
        Some(t.h.now.0 + 1000)
    );
}

fn capacity(game_tid: u64, target_wid: u16, target_pc_id: u64) -> Vec<u8> {
    enc(&PostOfficeServiceCheckPostCapacityReq {
        game_tid: game_tid.cast_signed(),
        target_wid: target_wid.cast_signed(),
        target_pc_id: target_pc_id.cast_signed(),
    })
}

#[test]
fn handle_post_office_service_check_post_capacity_req_guards() {
    let (mut t, _cg) = T::ready();
    let s = t.world(WID_A);
    let cases: [(Vec<u8>, u64, u16); 5] = [
        (vec![1, 2], 0, 2),
        (capacity(0, WID_B, 5), 0, 15),
        (capacity(7, 0, 5), 7, 15),
        (capacity(7, WID_B, 0), 7, 15),
        (capacity(7, WID_A, 5), 7, 18),
    ];
    for (body, game_tid, fail_reason) in cases {
        let recs = t.packet(s, 7, &body);
        assert_eq!(recs.len(), 1);
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeServiceCheckPostCapacityFail {
                game_tid: game_tid.cast_signed(),
                fail_reason: PostOfficeServiceFailReason(fail_reason)
            })
        );
    }
    // The cachegate link goes down: service not available.
    t.h.feed(Event::Closed {
        session: _cg,
        reason: contract::service::CloseReason::Remote,
    });
    let recs = t.packet(s, 7, &capacity(7, WID_B, 5));
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceCheckPostCapacityFail {
            game_tid: 7,
            fail_reason: PostOfficeServiceFailReason(4)
        })
    );
}

#[test]
fn handle_post_office_service_check_post_capacity_req_relay_results() {
    let (mut t, cg) = T::ready();
    let s = t.world(WID_A);
    let request = |t: &mut T| {
        let recs = t.packet(s, 7, &capacity(7, WID_B, 5));
        let relay = t.one_relay(&recs, cg);
        assert_eq!(relay.header.hint, 1040);
        assert_eq!(relay.body, [7u64.to_le_bytes(), 5u64.to_le_bytes()].concat());
        relay
    };
    let fail = |recs: &[Rec]| {
        sent::<PostOfficeServiceCheckPostCapacityFail>(recs, s)
            .unwrap()
            .fail_reason
    };

    let relay = request(&mut t);
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyCheckPostCapacityOk {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            game_tid: 7,
        },
    );
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceCheckPostCapacityOk { game_tid: 7 })
    );
    for (reason, want) in [(14, 15), (15, 16), (16, 17), (99, 1)] {
        let relay = request(&mut t);
        let packet = CacheEconomyCheckPostCapacityFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            game_tid: 7,
            fail_reason: CacheEconomyFailReason(reason),
        };
        assert_eq!(
            fail(&t.reply(cg, &relay, &packet)),
            PostOfficeServiceFailReason(want)
        );
    }
    for (invalid, reason, want) in [(false, 3, 4), (false, 8, 20), (true, 11, 2)] {
        let relay = request(&mut t);
        assert_eq!(
            fail(&t.relay_error(cg, &relay, invalid, reason)),
            PostOfficeServiceFailReason(want)
        );
    }
    request(&mut t);
    t.h.advance(15_001);
    assert_eq!(
        fail(&t.timer(TIMER_RELAY_TIMEOUT_CHECKER)),
        PostOfficeServiceFailReason(19)
    );
}

#[test]
fn handle_post_office_service_register_post_req_ok() {
    let (mut t, cg) = T::ready();
    let s = t.world(WID_A);
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRegisterPostOk { tid: 9, post_id: 1 })
    );
    assert_eq!(t.deliver_relay(&recs, cg).unwrap().header.to_wid, WID_B);
}

#[test]
fn handle_post_office_service_register_post_req_large_post_uses_fragments() {
    let (mut t, cg) = T::ready();
    let s = t.world(WID_A);
    let mut post = sample_post(WID_B);
    post.post_message = vec![u16::from(b'x'); 1024];
    post.items = (1..=4)
        .map(|item_no| crate::post_context::AttachedItemInfo {
            item_no,
            item_type: 3,
            item_category: 2,
            item_instance_id: 1,
            item_data_id: 1,
            item_level: 1,
            item_amount: 1,
            item_xml_data: vec![u16::from(b'x'); 500],
        })
        .collect();
    assert!(request_bytes(&post, 9).len() > 2 * MAX_FRAGMENT_PAYLOAD - 2000);
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &post, 9);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRegisterPostOk { tid: 9, post_id: 1 })
    );
    assert!(sends(&recs) >= 3);
    assert!(t.deliver_relay(&recs, cg).is_some());
}

#[test]
fn handle_post_office_service_register_post_req_fail_reasons() {
    let (mut t, _cg) = T::ready();
    let s = t.world(WID_A);
    let fail = |t: &mut T, post: &PostInfo| {
        let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, post, 9);
        assert_eq!(sends(&recs), 1);
        sent::<PostOfficeServiceRegisterPostFail>(&recs, s).unwrap()
    };
    let mut post = sample_post(WID_B);
    post.recipient_pc_id = 0;
    assert_eq!(
        fail(&mut t, &post),
        PostOfficeServiceRegisterPostFail {
            tid: 9,
            fail_reason: PostOfficeServiceFailReason(23)
        }
    );
    let mut post = sample_post(WID_B);
    post.items[0].item_level = 1;
    assert_eq!(fail(&mut t, &post).fail_reason, PostOfficeServiceFailReason(25));
    let mut post = sample_post(WID_B);
    post.items = (1..=11).map(money).collect();
    assert_eq!(fail(&mut t, &post).fail_reason, PostOfficeServiceFailReason(24));
    let recs = t.packet(s, PostOfficeServiceRegisterPostReq::CMD, &[3, 0, 0, 0, 1, 2, 3]);
    assert_eq!(
        sent::<PostOfficeServiceRegisterPostFail>(&recs, s)
            .unwrap()
            .fail_reason,
        PostOfficeServiceFailReason(2)
    );
    t.db.0.fail = Some(9);
    assert_eq!(
        fail(&mut t, &sample_post(WID_B)).fail_reason,
        PostOfficeServiceFailReason(3)
    );
    t.db.0.fail = None;
    t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    assert_eq!(
        fail(&mut t, &sample_post(WID_B)).fail_reason,
        PostOfficeServiceFailReason(29)
    );
}

#[test]
fn handle_post_office_service_register_post_req_destination_not_available() {
    let mut t = T::new();
    let s = t.world(WID_A);
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    // The post is in the database and in the unsent list. No relay goes out.
    assert_eq!(recs.len(), 1);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRegisterPostOk { tid: 9, post_id: 1 })
    );
    let cg = t.link_up();
    t.ping_ok(cg, WID_B);
    // PDB: `UnsentPostChecker::CheckUnsentPost`: load the post, then deliver it.
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert!(t.deliver_relay(&recs, cg).is_some());
    // The list is empty now.
    assert_eq!(sends(&t.timer(TIMER_UNSENT_POST_CHECKER)), 0);
}

// ---- deliver post ----

/// Registers a post for `WID_B` and returns the deliver request.
fn delivering(t: &mut T, cg: SessionId) -> Relay {
    let s = t.world(WID_A);
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    t.deliver_relay(&recs, cg).unwrap()
}

#[test]
fn deliver_post_relay_context_process_response_failure() {
    let (mut t, cg) = T::ready();
    let relay = delivering(&mut t, cg);
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            fail_reason: CacheEconomyFailReason(17),
        },
    );
    assert!(recs.is_empty());
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::DELIVERY_FAILURE);
    assert_eq!(sends(&t.timer(TIMER_UNSENT_POST_CHECKER)), 0);
}

#[test]
fn deliver_post_relay_context_process_response_success_by_failure() {
    let (mut t, cg) = T::ready();
    let relay = delivering(&mut t, cg);
    t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            fail_reason: CacheEconomyFailReason(18),
        },
    );
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::DELIVERY_SUCCESS);
}

#[test]
fn deliver_post_relay_context_process_response_relay_error_and_timeout() {
    let (mut t, cg) = T::ready();
    let relay = delivering(&mut t, cg);
    assert!(t.relay_error(cg, &relay, false, 3).is_empty());
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::REGISTERED);
    // The post is unsent again. The checker loads and sends it.
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    let second = t.deliver_relay(&recs, cg).unwrap();
    assert_ne!(second.header.tid, relay.header.tid);
    t.h.advance(15_001);
    assert_eq!(sends(&t.timer(TIMER_RELAY_TIMEOUT_CHECKER)), 0);
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert!(t.deliver_relay(&recs, cg).is_some());
}

#[test]
fn deliver_post_link_down_keeps_post_unsent() {
    let (mut t, cg) = T::ready();
    let s = t.world(WID_A);
    t.h.feed(Event::Closed {
        session: cg,
        reason: contract::service::CloseReason::Remote,
    });
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    assert_eq!(recs.len(), 1);
    assert_eq!(t.h.service.unsent.count(WID_B), 1);
}

#[test]
fn world_channel_send_relay_response_uses_the_current_world_session() {
    let (mut t, cg) = T::ready();
    let old = t.world(WID_A);
    let recs = t.packet(old, 7, &capacity(7, WID_B, 5));
    let relay = t.one_relay(&recs, cg);
    let ok = CacheEconomyCheckPostCapacityOk {
        from_wid: relay.economy.from_wid.cast_signed(),
        to_wid: relay.economy.to_wid.cast_signed(),
        relay_tid: relay.economy.relay_tid.cast_signed(),
        game_tid: 7,
    };
    // The world connects again before the response. `GetWorldChannel(GetRequestWid())` gives
    // the new session.
    t.h.feed(Event::Closed {
        session: old,
        reason: contract::service::CloseReason::Remote,
    });
    let new = t.world(WID_A);
    let recs = t.reply(cg, &relay, &ok);
    assert_eq!(
        sent(&recs, new),
        Some(PostOfficeServiceCheckPostCapacityOk { game_tid: 7 })
    );
    assert_eq!(sends(&recs), 1);
    // The world is gone: no packet (C++: "world is not connecting").
    let recs = t.packet(new, 7, &capacity(8, WID_B, 5));
    let relay = t.one_relay(&recs, cg);
    t.h.feed(Event::Closed {
        session: new,
        reason: contract::service::CloseReason::Remote,
    });
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyCheckPostCapacityOk {
            relay_tid: relay.economy.relay_tid.cast_signed(),
            game_tid: 8,
            ..ok
        },
    );
    assert_eq!(recs, vec![]);
    assert!(t.h.service.relays.is_empty());
}

/// The link session is gone, but the service state is still `AVAILABLE`. This is the C++ race:
/// the link closes after `checkDestinationServiceState` and before `GetSession`.
fn session_gone(t: &mut T) {
    t.h.service.cachegate_session = None;
}

#[test]
fn cache_gate_channel_send_relay_request_link_down_waits_for_timeout() {
    let (mut t, _) = T::ready();
    let s = t.world(WID_A);
    session_gone(&mut t);
    // `SendRelayRequest` (0x7000) skips the send and returns true: no packet, no fail now.
    let recs = t.packet(s, 4, &retrieve_body(7, WID_B, "Bob"));
    assert_eq!(recs, vec![]);
    let recs = t.packet(s, 7, &capacity(8, WID_B, 99));
    assert_eq!(recs, vec![]);
    assert_eq!(t.h.service.relays.len(), 2);
    // The relay timeout (15 s) ends both requests with the timeout result.
    t.h.advance(15_000);
    assert_eq!(sends(&t.timer(TIMER_RELAY_TIMEOUT_CHECKER)), 0);
    t.h.advance(1);
    let recs = t.timer(TIMER_RELAY_TIMEOUT_CHECKER);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRetrieveCharacterInfoFail {
            game_tid: 7,
            fail_reason: PostOfficeServiceFailReason(13)
        })
    );
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceCheckPostCapacityFail {
            game_tid: 8,
            fail_reason: PostOfficeServiceFailReason(19)
        })
    );
    assert!(t.h.service.relays.is_empty());
}

#[test]
fn cache_gate_channel_send_fragment_relay_request_link_down_waits_for_timeout() {
    let (mut t, _) = T::ready();
    let s = t.world(WID_A);
    session_gone(&mut t);
    // `SendFragmentRelayRequest` (0x71e0) skips the send and returns true: the post is in delivery.
    let recs = t.register(s, PostOfficeServiceRegisterPostReq::CMD, &sample_post(WID_B), 9);
    assert_eq!(
        sent(&recs, s),
        Some(PostOfficeServiceRegisterPostOk { tid: 9, post_id: 1 })
    );
    assert_eq!(sends(&recs), 1);
    assert_eq!(t.h.service.unsent.count(WID_B), 0);
    // The relay timeout makes the post unsent again.
    t.h.advance(15_001);
    assert_eq!(sends(&t.timer(TIMER_RELAY_TIMEOUT_CHECKER)), 0);
    assert_eq!(t.h.service.unsent.count(WID_B), 1);
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::REGISTERED);
}

// ---- CacheGate link ----

#[test]
fn cache_gate_session_handler_on_connect_and_on_close() {
    let (mut t, cg) = T::ready();
    let recs = t.h.feed(Event::Closed {
        session: cg,
        reason: contract::service::CloseReason::Remote,
    });
    assert_eq!(recs, vec![Recorded::Connect { link: CACHEGATE_LINK }]);
    assert!(!t.h.service.check_destination_service_state(WID_A));
    // After the link is up again, each world needs a new ping.
    let cg = t.link_up();
    assert!(!t.h.service.check_destination_service_state(WID_A));
    t.ping_ok(cg, WID_A);
    assert!(t.h.service.check_destination_service_state(WID_A));
}

#[test]
fn cache_gate_session_handler_on_connect_unknown_link() {
    let mut t = T::new();
    let session = t.id();
    assert!(
        t.h.feed(Event::Connected {
            session,
            link: contract::LinkId(9),
            first: true
        })
        .is_empty()
    );
}

#[test]
fn cache_gate_session_handler_packet_handler_commands() {
    let mut t = T::new();
    let cg = t.link_up();
    // Hello and the other side list: logged, no close.
    for command in [1, 7, 8] {
        assert!(t.packet(cg, command, &[]).is_empty());
    }
    // A relay that does not decode, a wrong destination, a command out of the table.
    assert!(t.packet(cg, CG_RELAY, &[1, 2, 3]).is_empty());
    let relay = Relay {
        header: OuterWorldDdataHeader {
            from_wid: SERVICE_WID,
            to_wid: WID_A,
            tid: 1,
            hint: 1031,
            reserved: 0,
        },
        economy: EconomyHeader {
            from_wid: SERVICE_WID,
            to_wid: WID_A,
            relay_tid: 1,
        },
        body: Vec::new(),
    };
    assert!(
        t.reply(
            cg,
            &relay,
            &CacheEconomyPingOk {
                from_wid: relay.economy.from_wid.cast_signed(),
                to_wid: relay.economy.to_wid.cast_signed(),
                relay_tid: relay.economy.relay_tid.cast_signed(),
                ping_seq: 1
            }
        )
        .is_empty()
    );
    let mut body = Vec::new();
    let mut w = Writer::new(&mut body, 64);
    OuterWorldDdataHeader {
        to_wid: SERVICE_WID,
        ..relay.header
    }
    .fields(&mut w)
    .unwrap();
    w.u16(900).unwrap();
    assert!(t.packet(cg, CG_RELAY, &body).is_empty());
    assert!(t.packet(cg, CacheGateRelayFail::CMD, &[1]).is_empty());
    // An unknown command closes the link.
    assert!(closed(&t.packet(cg, 10, &[]), cg));
}

#[test]
fn handle_cache_gate_hello_fail_closes() {
    let mut t = T::new();
    let cg = t.link_up();
    let recs = t.packet(
        cg,
        3,
        &enc(&CacheGateHelloFail {
            fail_reason: CacheGateFailReason(2),
        }),
    );
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: cg,
            mode: CloseMode::Graceful
        }]
    );
}

#[test]
fn handle_cache_gate_fragment_relay_reply() {
    let (mut t, cg) = T::ready();
    let relay = delivering(&mut t, cg);
    let mut payload = Vec::new();
    let mut w = Writer::new(&mut payload, 256);
    OuterWorldDdataHeader {
        from_wid: WID_B,
        to_wid: SERVICE_WID,
        tid: relay.header.tid,
        hint: 1044,
        reserved: 0,
    }
    .fields(&mut w)
    .unwrap();
    w.u16(1044).unwrap();
    w.u16(relay.economy.from_wid).unwrap();
    w.u16(relay.economy.to_wid).unwrap();
    w.u64(relay.economy.relay_tid).unwrap();
    let total = i32::try_from(payload.len()).unwrap();
    let (a, b) = payload.split_at(10);
    for (head, chunk) in [(total, a), (0, b)] {
        let mut body = head.to_le_bytes().to_vec();
        body.extend_from_slice(chunk);
        t.packet(cg, CG_FRAGMENT_RELAY, &body);
    }
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::DELIVERY_SUCCESS);
}

// ---- ping ----

#[test]
fn ping_generator_on_timer_cachegate_unavailable() {
    let mut t = T::new();
    let recs = t.timer(ping_timer(WID_A));
    assert_eq!(
        recs,
        vec![Recorded::SetTimer {
            token: ping_timer(WID_A),
            at: contract::Millis(60_000)
        }]
    );
}

#[test]
fn ping_relay_context_process_response_branches() {
    let mut t = T::new();
    let cg = t.link_up();
    // Fail: the world is not available. The next ping is set.
    let relay = t.ping(cg, WID_A);
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyPingFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            ping_seq: 1,
            fail_reason: CacheEconomyFailReason(3),
        },
    );
    assert_eq!(timer_at(&recs, ping_timer(WID_A)), Some(60_000));
    assert!(!t.h.service.check_destination_service_state(WID_A));
    // Ok.
    t.ping_ok(cg, WID_A);
    assert!(t.h.service.check_destination_service_state(WID_A));
    // A relay error makes it unavailable again.
    let relay = t.ping(cg, WID_A);
    let recs = t.relay_error(cg, &relay, false, 8);
    assert!(timer_at(&recs, ping_timer(WID_A)).is_some());
    assert!(!t.h.service.check_destination_service_state(WID_A));
    // A timeout too.
    t.ping_ok(cg, WID_A);
    t.ping(cg, WID_A);
    t.h.advance(15_001);
    let recs = t.timer(TIMER_RELAY_TIMEOUT_CHECKER);
    assert!(timer_at(&recs, ping_timer(WID_A)).is_some());
    assert!(!t.h.service.check_destination_service_state(WID_A));
    // A sequence mismatch: no state change and no next ping.
    let relay = t.ping(cg, WID_A);
    let recs = t.reply(
        cg,
        &relay,
        &CacheEconomyPingOk {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            ping_seq: 99,
        },
    );
    assert!(recs.is_empty());
}

// ---- management port ----

#[test]
fn handle_post_office_management_hello() {
    let mut t = T::new();
    let s = t.accept(MANAGEMENT_LISTENER);
    assert_eq!(text(&t.management(s, "hello"), s), "Hello, How are you?");
}

#[test]
fn management_session_handler_packet_handler_invalid_command() {
    let mut t = T::new();
    let s = t.accept(MANAGEMENT_LISTENER);
    let recs = t.management(s, "Drop 1");
    assert_eq!(text(&recs, s), "Drop invalid packet command");
    assert!(closed(&recs, s));
    // A text that is shorter than its unit count, and a text with no token.
    let recs = t.packet(s, 4, &[b'a', 0]);
    assert_eq!(text(&recs, s), "failed to decompose command");
    assert!(closed(&recs, s));
    let s = t.accept(MANAGEMENT_LISTENER);
    let recs = t.management(s, "  ");
    assert_eq!(text(&recs, s), "failed to decompose command");
    assert!(closed(&recs, s));
}

#[test]
fn handle_post_office_management_reset_post_status_branches() {
    let (mut t, cg) = T::ready();
    let s = t.accept(MANAGEMENT_LISTENER);
    assert_eq!(
        text(&t.management(s, "ResetPostStatus 1 x 5"), s),
        "ResetPostStatus failed to decompose packet"
    );
    assert_eq!(
        text(&t.management(s, "ResetPostStatus 0 77 5"), s),
        "ResetPostStatus invalid parameter, postId:0x0, invoiceId:0x4D, recipientPcId:0x5"
    );
    // The post is in memory while it is in delivery.
    let relay = delivering(&mut t, cg);
    assert_eq!(
        text(&t.management(s, "ResetPostStatus 1 77 5"), s),
        "ResetPostStatus post context is exists on memory, postId:0x1"
    );
    // The status is not "delivery failure": the store refuses.
    t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostOk {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
        },
    );
    assert_eq!(
        text(&t.management(s, "ResetPostStatus 1 77 5"), s),
        "ResetPostStatus failed to update post status [retry ready status], dbRetValue:1, postId:0x1, invoiceId:0x4D, recipientPcId:0x5"
    );
    t.db.0.update_status_to_delivery_failure(1).unwrap();
    assert_eq!(
        text(&t.management(s, "resetpoststatus 0x1 77 5"), s),
        "ResetPostStatus succeeded to update post status [retry ready status], postId:0x1"
    );
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::RETRY_READY);
}

#[test]
fn handle_post_office_management_load_retry_ready_single_post_branches() {
    let (mut t, cg) = T::ready();
    let s = t.accept(MANAGEMENT_LISTENER);
    assert_eq!(
        text(&t.management(s, "LoadRetryReadySinglePost 1"), s),
        "LoadRetryReadySinglePost failed to decompose packet"
    );
    assert_eq!(
        text(&t.management(s, "LoadRetryReadySinglePost 1 77 0"), s),
        "LoadRetryReadySinglePost invalid parameter, postId:0x1, invoiceId:0x4D, recipientPcId:0x0"
    );
    assert_eq!(
        text(&t.management(s, "LoadRetryReadySinglePost 1 77 5"), s),
        "LoadRetryReadySinglePost failed to load retry ready single post, dbRetValue:0, postId:0x1, invoiceId:0x4D, recipientPcId:0x5"
    );
    let relay = delivering(&mut t, cg);
    t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            fail_reason: CacheEconomyFailReason(17),
        },
    );
    t.management(s, "ResetPostStatus 1 77 5");
    assert_eq!(
        text(&t.management(s, "LoadRetryReadySinglePost 1 77 5"), s),
        "LoadRetryReadySinglePost succeeded to load retry ready single post, postId:0x1"
    );
    // The post is in memory now, and the checker sends it.
    assert_eq!(
        text(&t.management(s, "LoadRetryReadySinglePost 1 77 5"), s),
        "LoadRetryReadySinglePost post context is exists on memory, postId:0x1"
    );
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert!(t.deliver_relay(&recs, cg).is_some());
}

#[test]
fn handle_post_office_management_reset_all_post_status_branches() {
    let (mut t, cg) = T::ready();
    let s = t.accept(MANAGEMENT_LISTENER);
    let relay = delivering(&mut t, cg);
    t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            fail_reason: CacheEconomyFailReason(17),
        },
    );
    assert_eq!(
        text(&t.management(s, "ResetAllPostStatus"), s),
        "ResetAllPostStatus succeeded to reset all delivery failure post [retry ready status]"
    );
    assert_eq!(t.db.0.post(1).unwrap().post_status, PostStatus::RETRY_READY);
    t.db.0.fail = Some(4);
    assert_eq!(
        text(&t.management(s, "ResetAllPostStatus"), s),
        "ResetAllPostStatus failed to reset all delivery failure post [retry ready status], dbRetValue:4"
    );
}

#[test]
fn handle_post_office_management_load_retry_ready_post_list_branches() {
    let (mut t, cg) = T::ready();
    let s = t.accept(MANAGEMENT_LISTENER);
    let relay = delivering(&mut t, cg);
    t.reply(
        cg,
        &relay,
        &CacheEconomyDeliverPostFail {
            from_wid: relay.economy.from_wid.cast_signed(),
            to_wid: relay.economy.to_wid.cast_signed(),
            relay_tid: relay.economy.relay_tid.cast_signed(),
            fail_reason: CacheEconomyFailReason(17),
        },
    );
    t.management(s, "ResetAllPostStatus");
    assert_eq!(
        text(&t.management(s, "LoadRetryReadyPostList"), s),
        "LoadRetryReadyPostList succeeded to load retry ready post list"
    );
    let recs = t.timer(TIMER_UNSENT_POST_CHECKER);
    assert!(t.deliver_relay(&recs, cg).is_some());
    t.db.0.fail = Some(4);
    assert_eq!(
        text(&t.management(s, "LoadRetryReadyPostList"), s),
        "LoadRetryReadyPostList failed to load retry ready post list, dbRetValue:4"
    );
}

// ---- shards ----

/// Two harnesses. Session shard 0 is not the owner of `wid`.
fn two_shards() -> (Harness<PostOfficeDaemon>, Harness<PostOfficeDaemon>, u16) {
    let info = |id| ShardInfo {
        id: ShardId(id),
        count: 2,
    };
    let wid = (1..100u16)
        .map(|n| n * 1000 + 10)
        .find(|w| info(0).owner_of(u64::from(*w)) == ShardId(1))
        .unwrap();
    let cfg = PostOfficeConfig {
        worlds: vec![WorldConfig {
            wid,
            ip_address: IP,
            internal_port: PORT,
        }],
        ..PostOfficeConfig::default()
    };
    let h0 = Harness::with_shard(&cfg, info(0));
    let h1 = Harness::with_shard(&cfg, info(1));
    (h0, h1, wid)
}

fn post_to(recs: Vec<Rec>, to: Address) -> Msg {
    let mut found = recs.into_iter().filter_map(|r| match r {
        Recorded::Post { to: t, msg } if t == to => Some(msg),
        _ => None,
    });
    found.next().unwrap()
}

fn message(h: &mut Harness<PostOfficeDaemon>, from: u16, msg: Msg) -> Vec<Rec> {
    h.feed(Event::Message {
        from: Origin::Shard(ShardId(from)),
        msg,
    })
}

#[test]
fn add_world_channel_goes_to_the_owner_shard() {
    let (mut h0, mut h1, wid) = two_shards();
    let s = contract::testing::session(1);
    let peer: SocketAddr = "127.0.0.1:1".parse().unwrap();
    h0.feed(Event::Accepted {
        session: s,
        listener: WORLD_LISTENER,
        peer,
    });
    let recs = h0.packet(s, 1, &enc(&T::world_hello(wid)));
    let msg = post_to(recs, Address::Shard(ShardId(1)));
    assert_eq!(msg, Msg::AddWorldChannel { wid, session: s });
    let msg = post_to(message(&mut h1, 0, msg), Address::Shard(ShardId(0)));
    let recs = message(&mut h0, 1, msg);
    assert_eq!(sent(&recs, s), Some(PostOfficeServiceHelloOk {}));

    // A request for the world goes to the owner. Its fail reply comes back as a forward.
    let other = wid + 1000;
    let recs = h0.packet(s, 7, &capacity(7, other, 5));
    let owner = ShardInfo {
        id: ShardId(0),
        count: 2,
    }
    .owner_of(u64::from(other));
    if owner == ShardId(1) {
        let msg = post_to(recs, Address::Shard(owner));
        let msg = post_to(message(&mut h1, 0, msg), Address::SessionOwner(s));
        let recs = message(&mut h0, 1, msg);
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeServiceCheckPostCapacityFail {
                game_tid: 7,
                fail_reason: PostOfficeServiceFailReason(4)
            })
        );
    } else {
        assert_eq!(
            sent(&recs, s),
            Some(PostOfficeServiceCheckPostCapacityFail {
                game_tid: 7,
                fail_reason: PostOfficeServiceFailReason(4)
            })
        );
    }

    // The close goes to the owner too.
    let recs = h0.feed(Event::Closed {
        session: s,
        reason: contract::service::CloseReason::Remote,
    });
    let msg = post_to(recs, Address::Shard(ShardId(1)));
    message(&mut h1, 0, msg);
    assert!(h1.service.world_channels.is_empty());
}

#[test]
fn ping_of_a_different_shard_uses_the_link_of_the_home_shard() {
    let (mut h0, mut h1, wid) = two_shards();
    let cg = contract::testing::session(7);
    h0.feed(Event::Connected {
        session: cg,
        link: CACHEGATE_LINK,
        first: true,
    });
    let recs = h0.packet(cg, CacheGateHelloOk::CMD, &[]);
    let state = post_to(recs, Address::AllShards);
    message(&mut h1, 0, state);
    // Shard 1 owns the world. Its ping goes to shard 0, then to the link.
    let recs = h1.feed(Event::Timer {
        token: ping_timer(wid),
    });
    let msg = post_to(recs, Address::Shard(ShardId(0)));
    let recs = message(&mut h0, 1, msg);
    let Some(Recorded::Send {
        session,
        cmd: CG_RELAY,
        body,
    }) = recs.first()
    else {
        panic!("no relay: {recs:?}");
    };
    assert_eq!(*session, cg);
    let relay = parse_relay(body);
    // The relay id names shard 1, so the reply goes back to it.
    assert_eq!(relay.header.tid >> 56, 1);
    let mut reply = Vec::new();
    let mut w = Writer::new(&mut reply, 256);
    OuterWorldDdataHeader {
        from_wid: wid,
        to_wid: SERVICE_WID,
        hint: 1032,
        ..relay.header
    }
    .fields(&mut w)
    .unwrap();
    w.u16(1032).unwrap();
    CacheEconomyPingOk {
        from_wid: relay.economy.from_wid.cast_signed(),
        to_wid: relay.economy.to_wid.cast_signed(),
        relay_tid: relay.economy.relay_tid.cast_signed(),
        ping_seq: 1,
    }
    .encode(&mut w)
    .unwrap();
    let msg = post_to(h0.packet(cg, CG_RELAY, &reply), Address::Shard(ShardId(1)));
    let recs = message(&mut h1, 0, msg);
    assert!(timer_at(&recs, ping_timer(wid)).is_some());
    assert!(h1.service.check_destination_service_state(wid));
}

// ---- cache economy table ----

/// The body of `CacheGate_RelayCmd` with the economy command `cmd` and the field bytes `fields`.
fn relay_body(to_wid: u16, cmd: u16, fields: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut w = Writer::new(&mut body, 1 << 20);
    OuterWorldDdataHeader {
        from_wid: WID_B,
        to_wid,
        tid: 9,
        hint: cmd,
        reserved: 0,
    }
    .fields(&mut w)
    .unwrap();
    w.u16(cmd).unwrap();
    body.extend_from_slice(fields);
    body
}

#[test]
fn handle_cache_gate_relay_handler_list_branches() {
    use crate::relay_context::{RelayReplyBody as B, parse_cache_gate_relay};
    let parse =
        |cmd: u16, fields: &[u8]| parse_cache_gate_relay(SERVICE_WID, &relay_body(SERVICE_WID, cmd, fields));
    let ok = |p: &dyn Fn(i64) -> Vec<u8>, cmd: u16| parse(cmd, &p(5)).map(|r| r.body);

    // Invalid destination and a short header.
    assert!(
        parse_cache_gate_relay(
            SERVICE_WID,
            &relay_body(WID_A, CacheEconomyDeliverPostOk::CMD, &[])
        )
        .is_none()
    );
    assert!(parse_cache_gate_relay(SERVICE_WID, &[1, 2]).is_none());
    // Out of the table, the null entries and the "not support" handlers.
    for cmd in [
        1023, 1046, 1024, 1025, 1029, 1031, 1034, 1037, 1040, 1043, 1026, 1027, 1028, 1035, 1036,
    ] {
        assert!(parse(cmd, &[0; 32]).is_none(), "cmd {cmd}");
    }
    // A short body fails to decompose.
    assert!(parse(CacheEconomyPingOk::CMD, &[0; 3]).is_none());

    let ping_ok = |relay_tid| {
        enc(&CacheEconomyPingOk {
            from_wid: 1,
            to_wid: 2,
            relay_tid,
            ping_seq: 3,
        })
    };
    assert_eq!(
        ok(&ping_ok, CacheEconomyPingOk::CMD),
        Some(B::PingOk { ping_seq: 3 })
    );
    // A zero relay id is an invalid parameter.
    assert!(parse(CacheEconomyPingOk::CMD, &ping_ok(0)).is_none());

    let ping_fail = |relay_tid| {
        enc(&CacheEconomyPingFail {
            from_wid: 1,
            to_wid: 2,
            relay_tid,
            ping_seq: 3,
            fail_reason: CacheEconomyFailReason(4),
        })
    };
    assert_eq!(
        ok(&ping_fail, CacheEconomyPingFail::CMD),
        Some(B::PingFail {
            ping_seq: 3,
            fail_reason: 4
        })
    );

    let rci_ok = |game_tid: i64, result_pc_id: i64| {
        enc(&CacheEconomyRetrieveCharacterInfoOk {
            from_wid: 1,
            to_wid: 2,
            relay_tid: 5,
            game_tid,
            result_pc_id,
        })
    };
    let cmd = CacheEconomyRetrieveCharacterInfoOk::CMD;
    assert_eq!(
        parse(cmd, &rci_ok(6, 7)).map(|r| r.body),
        Some(B::RetrieveCharacterInfoOk {
            game_tid: 6,
            result_pc_id: 7
        })
    );
    assert!(parse(cmd, &rci_ok(0, 7)).is_none());
    assert!(parse(cmd, &rci_ok(6, 0)).is_none());

    let rci_fail = |game_tid: i64| {
        enc(&CacheEconomyRetrieveCharacterInfoFail {
            from_wid: 1,
            to_wid: 2,
            relay_tid: 5,
            game_tid,
            fail_reason: CacheEconomyFailReason(4),
        })
    };
    let cmd = CacheEconomyRetrieveCharacterInfoFail::CMD;
    assert!(parse(cmd, &rci_fail(6)).is_some());
    assert!(parse(cmd, &rci_fail(0)).is_none());

    let cpc_ok = |game_tid: i64| {
        enc(&CacheEconomyCheckPostCapacityOk {
            from_wid: 1,
            to_wid: 2,
            relay_tid: 5,
            game_tid,
        })
    };
    let cmd = CacheEconomyCheckPostCapacityOk::CMD;
    assert_eq!(
        parse(cmd, &cpc_ok(6)).map(|r| r.body),
        Some(B::CheckPostCapacityOk { game_tid: 6 })
    );
    assert!(parse(cmd, &cpc_ok(0)).is_none());

    let cpc_fail = |game_tid: i64| {
        enc(&CacheEconomyCheckPostCapacityFail {
            from_wid: 1,
            to_wid: 2,
            relay_tid: 5,
            game_tid,
            fail_reason: CacheEconomyFailReason(4),
        })
    };
    let cmd = CacheEconomyCheckPostCapacityFail::CMD;
    assert!(parse(cmd, &cpc_fail(6)).is_some());
    assert!(parse(cmd, &cpc_fail(0)).is_none());

    let dp_ok = |relay_tid| {
        enc(&CacheEconomyDeliverPostOk {
            from_wid: 1,
            to_wid: 2,
            relay_tid,
        })
    };
    assert_eq!(ok(&dp_ok, CacheEconomyDeliverPostOk::CMD), Some(B::DeliverPostOk));
    assert!(parse(CacheEconomyDeliverPostOk::CMD, &dp_ok(0)).is_none());

    let dp_fail = |relay_tid| {
        enc(&CacheEconomyDeliverPostFail {
            from_wid: 1,
            to_wid: 2,
            relay_tid,
            fail_reason: CacheEconomyFailReason(4),
        })
    };
    assert_eq!(
        ok(&dp_fail, CacheEconomyDeliverPostFail::CMD),
        Some(B::DeliverPostFail { fail_reason: 4 })
    );
    assert!(parse(CacheEconomyDeliverPostFail::CMD, &dp_fail(0)).is_none());
}

#[test]
fn handle_cache_gate_the_other_side_list_req_and_ack_do_nothing() {
    let (mut t, cg) = T::ready();
    for cmd in [
        CacheGatePacketCommand::CACHE_GATE_HELLO_CMD,
        CacheGatePacketCommand::CACHE_GATE_THE_OTHER_SIDE_LIST_REQ_CMD,
        CacheGatePacketCommand::CACHE_GATE_THE_OTHER_SIDE_LIST_ACK_CMD,
    ] {
        assert!(t.packet(cg, cmd.0, &[]).is_empty(), "cmd {}", cmd.0);
    }
}
