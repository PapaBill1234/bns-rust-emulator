//! Harness tests of the core. A test name is `<pdb_function>_<case>`.

use std::collections::VecDeque;
use std::net::SocketAddr;

use bloodlib::BloodLibError;
use bloodlib::string_util::Id128;
use contract::service::JobRunner;
use contract::testing::{Harness, Recorded, session};
use contract::{
    CloseMode, CloseReason, Command, Encode, Event, LinkId, ListenerId, Origin, Reader, ShardId, ShardInfo,
    TimerToken, Writer,
};
use shared::coupon_game_event_config::{GameEventInfo, SmartCouponDaemonType};
use shared::np_channel2::{ECommand, EMessageType, EStsMsgError, IStsMsg, StsBody, StsParse, StsRequest};

use crate::daemon_channel::GameEventDaemonId;
use crate::error::ConfigError;
use crate::np_service_channel::{NpRequestBody, NpResponse, StsCodec};
use crate::smart_coupon_daemon::{
    Config, ConfigTexts, Job, KIND_NP_PING, KIND_NP_START, Msg, NP_START_WAIT_MS, ReloadLists,
    SmartCouponConfig, SmartCouponDaemon, StartState,
};
use crate::smart_coupon_db::{
    MemoryDb, MemoryEventLogStatus, MemoryPublicationStatus, PublicationInfo, SmartCouponDbRunner,
};
use proto::smart_coupon::*;
use proto::smart_coupon_manager::*;

type Rec = Recorded<Msg, Job>;

const ACC: Id128 = Id128([7; 16]);
const NP: u32 = 1;
const GAMED: u32 = 10;
const MANAGER: u32 = 20;
const DAEMON_LISTENER: ListenerId = ListenerId(2);
const MANAGE_LISTENER: ListenerId = ListenerId(3);

const BNS_COMMON: &str = "<config module='bns-common-config'>\
    <option name='p-type' value='live'/><option name='ranking-service-mode' value='8'/>\
    <option name='np-program-id' value='302'/><option name='np-game-code' value='bns'/>\
    <option name='np-app-id' value='D5099619-B2F2-26EB-8DDA-DD084E83DB1B'/>\
    <option name='np-client-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/></config>";
const GAME_EVENT: &str = "<game-event-list><gamed>\
    <event id='10001' name='LevelUp15' type='2' enable='true'/>\
    <event id='10002' name='Login' type='1' enable='true'/></gamed></game-event-list>";
const GAMED_LIST: &str = "<gamed-list>\
    <gamed wid='7' ip-address='10.0.0.7' internal-port='5000'/>\
    <gamed wid='8' ip-address='10.0.0.8' internal-port='5000'/></gamed-list>";

fn options(np_enabled: bool, extra: &str) -> String {
    format!(
        "<config module='smartcoupond'>\
         <option name='root-path' value='C:\\bns'/><option name='log-path' value='C:\\bns\\log'/>\
         <option name='config-path' value='C:\\bns\\config'/><option name='cert-file' value='cert.txt'/>\
         <option name='init-job-count' value='100'/>\
         <option name='np-enabled' value='{}'/><option name='service-world-id' value='3'/>{extra}</config>",
        if np_enabled { "yes" } else { "no" }
    )
}

/// The test codec.
///
/// | Direction | Bytes |
/// | --- | --- |
/// | build | `[cmd: u32][txn: u32]`, then for a service request `[code: i32][event: i32][key: i64]` |
/// | parse | `[type: u8][complete: u8][flags: u8][cmd select: u8][txn: u32][status: u32][error: i32][accept: i64]` |
///
/// Flags: bit 0 = reason "Success", bit 1 = accept tid present. Command
/// select: 0 = the command of the transaction (or 0xB23), 1 = PING.
#[derive(Default)]
struct FakeSts {
    recv: VecDeque<u8>,
}

impl IStsMsg for FakeSts {
    type Body = NpRequestBody;
    type Message = NpResponse;

    fn initialize(&mut self, _program_id: u32, _game_code: &str) -> bool {
        self.recv.clear();
        true
    }

    fn build(&mut self, request: &StsRequest<'_, NpRequestBody>, buffer: &mut Vec<u8>) -> EStsMsgError {
        buffer.extend(request.command.0.to_le_bytes());
        buffer.extend(request.txn_id.to_le_bytes());
        let (code, event, key) = match request.body {
            StsBody::Service(NpRequestBody::RewardBrokerEventNoti {
                noti_type,
                event_id,
                request_key,
                ..
            }) => (noti_type, event_id, request_key),
            StsBody::Service(NpRequestBody::RewardRequestRewardForEvent {
                event_id,
                request_from_code,
                request_key,
                ..
            }) => (request_from_code, event_id, request_key),
            _ => return EStsMsgError::SUCCESS,
        };
        buffer.extend(code.to_le_bytes());
        buffer.extend(event.to_le_bytes());
        buffer.extend(key.to_le_bytes());
        EStsMsgError::SUCCESS
    }

    fn write_receive_data(&mut self, data: &[u8]) {
        self.recv.extend(data);
    }

    fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<NpResponse> {
        if self.recv.len() < 24 {
            return StsParse::None;
        }
        let r: Vec<u8> = self.recv.drain(..24).collect();
        let mut rd = Reader::new(&r[4..]);
        let (txn_id, status_code, error_code, accept) = (
            rd.u32().unwrap(),
            rd.u32().unwrap(),
            rd.i32().unwrap(),
            rd.i64().unwrap(),
        );
        StsParse::Message(NpResponse {
            command: if r[3] == 1 {
                ECommand::PING
            } else {
                cmd_dispatcher(txn_id).unwrap_or(ECommand::SRV_REWARDBROKER_EVENT_NOTI)
            },
            message_type: match r[0] {
                1 => EMessageType::Request,
                2 => EMessageType::Response,
                3 => EMessageType::Notify,
                _ => EMessageType::None,
            },
            txn_id,
            complete: r[1] != 0,
            status_code,
            reason: (r[2] & 1 != 0).then(|| "Success".to_owned()),
            error_code,
            accept_tid: (r[2] & 2 != 0).then(|| accept.to_string()),
        })
    }
}

fn fake_sts() -> StsCodec {
    Box::new(FakeSts::default())
}

fn config(np_enabled: bool, extra: &str) -> Config {
    Config::from_xml(
        ConfigTexts {
            options: &options(np_enabled, extra),
            gamed_list: GAMED_LIST,
            game_event: GAME_EVENT,
            bns_common: BNS_COMMON,
        },
        "10.0.0.1",
        fake_sts,
    )
    .unwrap()
}

fn body<P: Encode>(p: &P) -> Vec<u8> {
    let mut buf = Vec::new();
    p.encode(&mut Writer::new(&mut buf, 256)).unwrap();
    buf
}

fn sent<P: Command + Encode>(to: u32, p: &P) -> Rec {
    Recorded::Send {
        session: session(to),
        cmd: P::CMD,
        body: body(p),
    }
}

fn close(of: u32) -> Rec {
    Recorded::Close {
        session: session(of),
        mode: CloseMode::Graceful,
    }
}

/// A request that the core sent to the NP gateway.
#[derive(Debug, PartialEq, Eq)]
struct NpSent {
    cmd: u32,
    txn: u32,
    code: i32,
    event: i32,
    key: i64,
}

/// Gives the STS command of a send to the NP gateway.
///
/// The frame of the raw port is `[size][STS bytes]`: `cmd` is the size and the body is the STS bytes.
fn np_cmd(a: &Rec) -> Option<u32> {
    match a {
        Recorded::Send {
            session: s,
            cmd,
            body,
        } if *s == session(NP) => {
            assert_eq!(usize::from(*cmd), body.len() + 2);
            Reader::new(body).u32().ok()
        }
        _ => None,
    }
}

fn np_sent(actions: &[Rec]) -> Vec<NpSent> {
    actions
        .iter()
        .filter_map(|a| match a {
            Recorded::Send {
                session: s,
                cmd,
                body,
            } if *s == session(NP) && body.len() == 24 => {
                assert_eq!(*cmd, 26);
                let mut r = Reader::new(body);
                Some(NpSent {
                    cmd: r.u32().unwrap(),
                    txn: r.u32().unwrap(),
                    code: r.i32().unwrap(),
                    event: r.i32().unwrap(),
                    key: r.i64().unwrap(),
                })
            }
            _ => None,
        })
        .collect()
}

struct NpRecord {
    message_type: u8,
    complete: bool,
    flags: u8,
    cmd_select: u8,
    txn: u32,
    status: u32,
    error: i32,
    accept: i64,
}

impl NpRecord {
    const fn response(txn: u32, status: u32, error: i32) -> Self {
        Self {
            message_type: 2,
            complete: true,
            flags: 2,
            cmd_select: 0,
            txn,
            status,
            error,
            accept: 77,
        }
    }
}

struct Rig {
    h: Harness<SmartCouponDaemon>,
    db: SmartCouponDbRunner<MemoryDb>,
    jobs: Vec<Job>,
}

impl Rig {
    /// A core before `Event::Start`.
    fn idle(cfg: &Config, db: MemoryDb) -> Self {
        let shard = ShardInfo {
            id: ShardId(0),
            count: 1,
        };
        Self {
            h: Harness::with_shard(cfg, shard),
            db: SmartCouponDbRunner(db),
            jobs: Vec::new(),
        }
    }

    /// A core after the start, with the NP link connected when `np_enabled`.
    fn started_with(np_enabled: bool, extra: &str, db: MemoryDb) -> (Self, Vec<Rec>) {
        let mut rig = Self::idle(&config(np_enabled, extra), db);
        let mut actions = rig.feed(Event::Start);
        if np_enabled {
            actions.extend(rig.np_connect(true));
        }
        assert!(rig.h.service.service_available());
        (rig, actions)
    }

    fn started(np_enabled: bool) -> Self {
        Self::started_with(np_enabled, "", MemoryDb::default()).0
    }

    /// A started core with one game daemon (world 7) and the manager daemon after hello.
    fn ready(np_enabled: bool) -> Self {
        let mut rig = Self::started(np_enabled);
        rig.gamed_hello(GAMED, 7);
        rig.accept(MANAGER, MANAGE_LISTENER, "10.0.0.99:1");
        let hello = SmartCouponManagerHelloReq {
            version: 2,
            manager_wid: 1,
        };
        assert_eq!(
            rig.send(MANAGER, &hello),
            [sent(MANAGER, &SmartCouponManagerHelloOk {})]
        );
        rig
    }

    /// Gives one event, runs each job on the store and gives the result back.
    /// Returns all actions but the jobs.
    fn feed(&mut self, event: Event<'_, Msg>) -> Vec<Rec> {
        let first = self.h.feed(event);
        self.pump(first)
    }

    fn pump(&mut self, actions: Vec<Rec>) -> Vec<Rec> {
        let mut queue: VecDeque<Rec> = actions.into();
        let mut out = Vec::new();
        while let Some(action) = queue.pop_front() {
            match action {
                Recorded::Job { job } => {
                    self.jobs.push(job);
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

    fn send<P: Command + Encode>(&mut self, from: u32, p: &P) -> Vec<Rec> {
        self.raw(from, P::CMD, &body(p))
    }

    fn raw(&mut self, from: u32, cmd: u16, body: &[u8]) -> Vec<Rec> {
        let first = self.h.packet(session(from), cmd, body);
        self.pump(first)
    }

    fn accept(&mut self, s: u32, listener: ListenerId, peer: &str) {
        let peer: SocketAddr = peer.parse().unwrap();
        let actions = self.feed(Event::Accepted {
            session: session(s),
            listener,
            peer,
        });
        assert_eq!(actions, []);
    }

    fn closed(&mut self, s: u32) -> Vec<Rec> {
        self.feed(Event::Closed {
            session: session(s),
            reason: CloseReason::Remote,
        })
    }

    fn np_connect(&mut self, first: bool) -> Vec<Rec> {
        self.feed(Event::Connected {
            session: session(NP),
            link: LinkId(1),
            first,
        })
    }

    fn np_recv(&mut self, r: &NpRecord) -> Vec<Rec> {
        let mut bytes = vec![r.message_type, u8::from(r.complete), r.flags, r.cmd_select];
        bytes.extend(r.txn.to_le_bytes());
        bytes.extend(r.status.to_le_bytes());
        bytes.extend(r.error.to_le_bytes());
        bytes.extend(r.accept.to_le_bytes());
        self.np_raw(&bytes)
    }

    /// Feeds one packet of the raw port: `[size][STS bytes]`.
    fn np_raw(&mut self, bytes: &[u8]) -> Vec<Rec> {
        self.raw(NP, u16::try_from(bytes.len() + 2).unwrap(), bytes)
    }

    fn gamed_hello_req(&mut self, s: u32, wid: i16) -> Vec<Rec> {
        self.send(
            s,
            &SmartCouponHelloReq {
                packet_version: 1,
                daemon_type: 1,
                world_id: wid,
                internal_port: 5000,
            },
        )
    }

    fn gamed_hello(&mut self, s: u32, wid: i16) {
        self.accept(s, DAEMON_LISTENER, &format!("10.0.0.{wid}:4000"));
        assert_eq!(self.gamed_hello_req(s, wid), [sent(s, &SmartCouponHelloOk {})]);
    }

    fn host(&mut self, msg: Msg) -> Vec<Rec> {
        self.feed(Event::Message {
            from: Origin::Host,
            msg,
        })
    }

    /// Adds a publication row that the NP gateway refused before.
    fn add_publication(&mut self, publication_id: i64) {
        let row = PublicationInfo {
            publication_id,
            game_account_id: ACC,
            coupon_event_id: 500,
        };
        self.db
            .0
            .publications
            .push((row, MemoryPublicationStatus::Failure, None));
    }
}

const fn by_char(tid: i64) -> SmartCouponGameEventByCharacterReq {
    SmartCouponGameEventByCharacterReq {
        tid,
        game_event_id: 10001,
        game_account_id: ACC.0,
        wid: 7,
        pcdbid: 44,
    }
}

const fn by_acc(tid: i64) -> SmartCouponGameEventByAccountReq {
    SmartCouponGameEventByAccountReq {
        tid,
        game_event_id: 10002,
        game_account_id: ACC.0,
    }
}

const fn retry(tid: i64, publication_id: i64) -> SmartCouponManagerRetryCouponPublicationReq {
    SmartCouponManagerRetryCouponPublicationReq {
        tid,
        game_account_id: ACC.0,
        publication_id,
    }
}

fn char_fail(tid: i64, reason: SmartCouponFailReason) -> Rec {
    sent(
        GAMED,
        &SmartCouponGameEventByCharacterFail {
            tid,
            fail_reason: reason,
        },
    )
}

fn retry_fail(tid: i64, reason: SmartCouponManagerFailReason) -> Rec {
    sent(
        MANAGER,
        &SmartCouponManagerRetryCouponPublicationFail {
            tid,
            fail_reason: reason,
        },
    )
}

// ---- SmartCouponDaemon.cpp: start ----

#[test]
fn on_start_more_than_one_shard_shuts_down() {
    let shard = ShardInfo {
        id: ShardId(0),
        count: 2,
    };
    let mut h = Harness::<SmartCouponDaemon>::with_shard(&config(false, ""), shard);
    h.shard = shard;
    assert_eq!(h.feed(Event::Start), [Recorded::Shutdown]);
    assert_eq!(h.service.start_state(), StartState::Failed);
}

#[test]
fn on_start_np_disabled_loads_lists_and_opens_service() {
    let mut rig = Rig::idle(&config(false, ""), MemoryDb::default());
    assert!(!rig.h.service.service_available());
    assert_eq!(rig.feed(Event::Start), []);
    assert_eq!(
        rig.jobs,
        [Job::LoadCouponPublicationList, Job::LoadGameEventLogList]
    );
    assert!(rig.h.service.service_available());
    assert_eq!(rig.h.service.start_state(), StartState::Running);
    assert_eq!(rig.h.service.wid(), 3);
}

#[test]
fn on_start_np_enabled_waits_for_initial_connect() {
    let mut rig = Rig::idle(&config(true, ""), MemoryDb::default());
    let start = rig.feed(Event::Start);
    assert_eq!(
        start,
        [
            Recorded::Connect { link: LinkId(1) },
            Recorded::SetTimer {
                token: TimerToken(KIND_NP_START),
                at: rig.h.now + NP_START_WAIT_MS
            }
        ]
    );
    assert_eq!(rig.h.service.start_state(), StartState::WaitNp);
    assert!(rig.jobs.is_empty());

    let connected = rig.np_connect(true);
    // The initial connect message, the ping timer, then the end of the wait.
    assert_eq!(np_cmd(&connected[0]), Some(0x3E9));
    assert!(matches!(
        connected[1],
        Recorded::SetTimer {
            token: TimerToken(KIND_NP_PING),
            ..
        }
    ));
    assert_eq!(
        connected[2],
        Recorded::CancelTimer {
            token: TimerToken(KIND_NP_START)
        }
    );
    assert_eq!(connected.len(), 3);
    assert!(rig.h.service.service_available());
}

#[test]
fn start_np_channel_wait_initial_connect_fail_shuts_down() {
    let mut rig = Rig::idle(&config(true, ""), MemoryDb::default());
    rig.feed(Event::Start);
    rig.h.advance(NP_START_WAIT_MS);
    let actions = rig.feed(Event::Timer {
        token: TimerToken(KIND_NP_START),
    });
    assert_eq!(actions, [Recorded::Shutdown]);
    assert_eq!(rig.h.service.start_state(), StartState::Failed);
    assert!(!rig.h.service.service_available());
}

#[test]
fn start_np_channel_timer_after_connect_does_nothing() {
    let mut rig = Rig::started(true);
    let actions = rig.feed(Event::Timer {
        token: TimerToken(KIND_NP_START),
    });
    assert_eq!(actions, []);
    assert!(rig.h.service.service_available());
}

#[test]
fn load_unhandled_coupon_publication_db_fail_shuts_down() {
    let db = MemoryDb {
        fail_next: Some(-5),
        ..MemoryDb::default()
    };
    let mut rig = Rig::idle(&config(false, ""), db);
    assert_eq!(rig.feed(Event::Start), [Recorded::Shutdown]);
    assert_eq!(rig.jobs, [Job::LoadCouponPublicationList]);
    assert!(!rig.h.service.service_available());
}

#[test]
fn load_unhandled_game_event_log_db_fail_shuts_down() {
    let mut rig = Rig::idle(&config(false, ""), MemoryDb::default());
    let first = rig.h.feed(Event::Start);
    assert_eq!(
        first,
        [Recorded::Job {
            job: Job::LoadCouponPublicationList
        }]
    );
    let second = rig.h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::CouponPublicationListLoaded {
            result: Ok(Vec::new()),
        },
    });
    assert_eq!(
        second,
        [Recorded::Job {
            job: Job::LoadGameEventLogList
        }]
    );
    rig.db.0.fail_next = Some(-5);
    assert_eq!(rig.pump(second), [Recorded::Shutdown]);
    assert!(!rig.h.service.service_available());
}

#[test]
fn load_unhandled_coupon_publication_starts_one_job_for_each_row() {
    let mut db = MemoryDb::default();
    for publication_id in [3, 4] {
        let row = PublicationInfo {
            publication_id,
            game_account_id: ACC,
            coupon_event_id: 500,
        };
        db.publications.push((row, MemoryPublicationStatus::Ready, None));
    }
    let (rig, actions) = Rig::started_with(true, "", db);
    let requests = np_sent(&actions);
    assert_eq!(
        requests
            .iter()
            .map(|r| (r.cmd, r.code, r.event, r.key))
            .collect::<Vec<_>>(),
        [(0xB23, 1, 500, 3), (0xB23, 1, 500, 4)]
    );
    assert_eq!(rig.h.service.job_mgr().len(), 2);
}

#[test]
fn load_unhandled_game_event_log_processes_each_row() {
    let mut db = MemoryDb::default();
    db.register_log_for_test(ACC, 7, 44, 10001);
    db.register_log_for_test(ACC, 0, 0, 10002);
    db.register_log_for_test(ACC, 7, 0, 10002);
    let (rig, _) = Rig::started_with(false, "", db);
    // The row with a world and no character has an invalid target type. It gets no job.
    let processed = rig
        .jobs
        .iter()
        .filter(|j| matches!(j, Job::ProcessGameEventLog { .. }))
        .count();
    assert_eq!(processed, 2);
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::Processed);
    assert_eq!(rig.db.0.logs[1].1, MemoryEventLogStatus::Processed);
    assert_eq!(rig.db.0.logs[2].1, MemoryEventLogStatus::Registered);
}

// ---- DaemonChannel.cpp ----

#[test]
fn on_accept_unknown_listener_aborts() {
    let mut rig = Rig::started(false);
    let actions = rig.feed(Event::Accepted {
        session: session(GAMED),
        listener: ListenerId(9),
        peer: "10.0.0.7:1".parse().unwrap(),
    });
    assert_eq!(
        actions,
        [Recorded::Close {
            session: session(GAMED),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn packet_handler_no_such_cmd_closes() {
    let mut rig = Rig::ready(false);
    // 2 is in the C++ table range with no handler. 10 and more are past the C++ table.
    for cmd in [0, 2, 3, 9, 10, 0xFFFF] {
        assert_eq!(rig.raw(GAMED, cmd, &[]), [close(GAMED)]);
    }
}

#[test]
fn packet_handler_not_authorized_session_closes() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    assert_eq!(rig.send(GAMED, &by_char(1)), [close(GAMED)]);
    assert_eq!(rig.send(GAMED, &by_acc(1)), [close(GAMED)]);
    assert!(
        rig.jobs
            .iter()
            .all(|j| !matches!(j, Job::RegisterGameEventLog { .. }))
    );
}

#[test]
fn packet_of_unknown_session_closes() {
    let mut rig = Rig::started(false);
    assert_eq!(rig.gamed_hello_req(55, 7), [close(55)]);
}

#[test]
fn on_close_frees_the_world() {
    let mut rig = Rig::ready(false);
    assert_eq!(rig.closed(GAMED), []);
    let id = GameEventDaemonId {
        daemon_type: 1,
        wid: 7,
        reserved: 0,
    };
    assert_eq!(
        rig.h
            .service
            .daemon_channel_mgr()
            .find_daemon(id)
            .unwrap()
            .session,
        None
    );
    rig.gamed_hello(11, 7);
    // A close of a session with no channel changes nothing.
    rig.accept(12, DAEMON_LISTENER, "10.0.0.7:1");
    assert_eq!(rig.closed(12), []);
    assert_eq!(
        rig.h
            .service
            .daemon_channel_mgr()
            .find_daemon(id)
            .unwrap()
            .session,
        Some(session(11))
    );
}

// ---- DaemonPacketHandler.cpp: hello ----

#[test]
fn hello_req_ok_ipv4_mapped_peer() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "[::ffff:10.0.0.7]:4000");
    assert_eq!(
        rig.gamed_hello_req(GAMED, 7),
        [sent(GAMED, &SmartCouponHelloOk {})]
    );
}

#[test]
fn hello_req_already_authed_session() {
    let mut rig = Rig::ready(false);
    assert_eq!(rig.gamed_hello_req(GAMED, 7), [close(GAMED)]);
}

fn hello_fail(reason: SmartCouponFailReason) -> Vec<Rec> {
    vec![sent(GAMED, &SmartCouponHelloFail { reason }), close(GAMED)]
}

#[test]
fn hello_req_failed_to_decompose() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    assert_eq!(
        rig.raw(GAMED, 1, &[1, 0, 1]),
        hello_fail(SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR)
    );
}

#[test]
fn hello_req_invalid_packet_version() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    let req = SmartCouponHelloReq {
        packet_version: 2,
        daemon_type: 1,
        world_id: 7,
        internal_port: 1,
    };
    assert_eq!(
        rig.send(GAMED, &req),
        hello_fail(SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_INVALID_PACKET_VERSION)
    );
}

#[test]
fn hello_req_service_not_available_before_start_and_after_cooldown() {
    let mut rig = Rig::idle(&config(true, ""), MemoryDb::default());
    rig.feed(Event::Start);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    let not_available = hello_fail(SmartCouponFailReason::SMARTCOUPON_SERVICE_NOT_AVAILABLE);
    assert_eq!(rig.gamed_hello_req(GAMED, 7), not_available);

    let mut rig = Rig::started(false);
    assert_eq!(rig.host(Msg::Cooldown), []);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    // The peer type 200 is past the C++ name table. The Rust log uses "unknown".
    let req = SmartCouponHelloReq {
        packet_version: 1,
        daemon_type: 200,
        world_id: 7,
        internal_port: 1,
    };
    assert_eq!(rig.send(GAMED, &req), not_available);
}

#[test]
fn hello_req_not_capable_world() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.7:1");
    let system_error = hello_fail(SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR);
    assert_eq!(rig.gamed_hello_req(GAMED, 9), system_error);
    // The world is in the list, but not for daemon type 0.
    let req = SmartCouponHelloReq {
        packet_version: 1,
        daemon_type: 0,
        world_id: 7,
        internal_port: 1,
    };
    assert_eq!(rig.send(GAMED, &req), system_error);
}

#[test]
fn hello_req_ip_validation_fail() {
    let mut rig = Rig::started(false);
    rig.accept(GAMED, DAEMON_LISTENER, "10.0.0.8:1");
    assert_eq!(
        rig.gamed_hello_req(GAMED, 7),
        hello_fail(SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_IP_ADDRESS_MISMATCH)
    );
    rig.accept(11, DAEMON_LISTENER, "[fe80::1]:1");
    assert_eq!(rig.gamed_hello_req(11, 7).len(), 2);
}

#[test]
fn hello_req_duplicated_world_closes_old_session() {
    let mut rig = Rig::ready(false);
    rig.accept(11, DAEMON_LISTENER, "10.0.0.7:2");
    assert_eq!(
        rig.gamed_hello_req(11, 7),
        [
            close(GAMED),
            sent(
                11,
                &SmartCouponHelloFail {
                    reason: SmartCouponFailReason::SMARTCOUPON_HELLOFAIL_DUPLICATED_WORLD
                }
            ),
            close(11)
        ]
    );
    // The world is free at once. The late close of the old session does not free it again.
    rig.gamed_hello(12, 7);
    assert_eq!(rig.closed(GAMED), []);
    assert_eq!(rig.send(12, &by_char(1)).len(), 1);
}

// ---- DaemonPacketHandler.cpp: game events ----

#[test]
fn game_event_by_character_req_ok_registers_and_processes() {
    let mut rig = Rig::ready(true);
    rig.db.0.coupon_events.push((10001, 500));
    let actions = rig.send(GAMED, &by_char(11));
    assert_eq!(
        actions[0],
        sent(
            GAMED,
            &SmartCouponGameEventByCharacterOk {
                tid: 11,
                game_event_log_id: 1
            }
        )
    );
    let requests = np_sent(&actions);
    assert_eq!(
        (
            requests[0].cmd,
            requests[0].code,
            requests[0].event,
            requests[0].key
        ),
        (0xB23, 1, 500, 1)
    );
    assert_eq!(actions.len(), 2);
    assert_eq!(rig.db.0.logs[0].0.wid, 7);
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::Processed);

    // The NP gateway accepts. The publication row gets the accept id. No manager reply.
    assert_eq!(rig.np_recv(&NpRecord::response(requests[0].txn, 200, 0)), []);
    assert_eq!(rig.db.0.publications[0].1, MemoryPublicationStatus::Success);
    assert_eq!(rig.db.0.publications[0].2, Some(77));
    assert!(rig.h.service.job_mgr().is_empty());
}

#[test]
fn game_event_by_character_req_failed_to_decompose() {
    let mut rig = Rig::ready(false);
    let full = body(&by_char(11));
    assert_eq!(
        rig.raw(GAMED, 4, &full[..20]),
        [char_fail(0, SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR)]
    );
}

#[test]
fn game_event_by_character_req_invalid_parameter() {
    let mut rig = Rig::ready(false);
    let ok = by_char(11);
    let cases = [
        SmartCouponGameEventByCharacterReq {
            game_account_id: [0; 16],
            ..ok
        },
        SmartCouponGameEventByCharacterReq { wid: 0, ..ok },
        SmartCouponGameEventByCharacterReq { wid: -7, ..ok },
        // World 8 is in the list, but this channel is world 7.
        SmartCouponGameEventByCharacterReq { wid: 8, ..ok },
        SmartCouponGameEventByCharacterReq { pcdbid: 0, ..ok },
        SmartCouponGameEventByCharacterReq {
            game_event_id: 0,
            ..ok
        },
        SmartCouponGameEventByCharacterReq {
            game_event_id: -1,
            ..ok
        },
        // The config has no such event.
        SmartCouponGameEventByCharacterReq {
            game_event_id: 10003,
            ..ok
        },
    ];
    for req in cases {
        assert_eq!(
            rig.send(GAMED, &req),
            [char_fail(
                11,
                SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER
            )],
            "{req:?}"
        );
    }
    assert!(rig.db.0.logs.is_empty());
}

#[test]
fn game_event_by_character_req_invalid_daemon_type() {
    let mut rig = Rig::ready(false);
    assert!(
        rig.h
            .service
            .game_event_config
            .add_game_event_info(GameEventInfo {
                id: 10009,
                name: "Other".into(),
                event_type: 1,
                enable: true,
                daemon_type: SmartCouponDaemonType::None,
            })
    );
    let req = SmartCouponGameEventByCharacterReq {
        game_event_id: 10009,
        ..by_char(11)
    };
    assert_eq!(
        rig.send(GAMED, &req),
        [char_fail(
            11,
            SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER
        )]
    );
}

#[test]
fn game_event_by_character_req_db_fail() {
    let mut rig = Rig::ready(false);
    rig.db.0.fail_next = Some(-3);
    assert_eq!(
        rig.send(GAMED, &by_char(11)),
        [char_fail(11, SmartCouponFailReason::SMARTCOUPON_DB_ERROR)]
    );
    assert!(
        rig.jobs
            .iter()
            .all(|j| !matches!(j, Job::ProcessGameEventLog { .. }))
    );
}

#[test]
fn game_event_by_character_req_session_closed_in_the_wait() {
    let mut rig = Rig::ready(false);
    let first = rig.h.packet(session(GAMED), 4, &body(&by_char(11)));
    assert!(matches!(
        first[..],
        [Recorded::Job {
            job: Job::RegisterGameEventLog { .. }
        }]
    ));
    assert_eq!(rig.closed(GAMED), []);
    // No reply. The event continues, because the log row is in the database.
    assert_eq!(rig.pump(first), []);
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::Processed);
}

#[test]
fn game_event_by_account_req_ok() {
    let mut rig = Rig::ready(false);
    assert_eq!(
        rig.send(GAMED, &by_acc(12)),
        [sent(
            GAMED,
            &SmartCouponGameEventByAccountOk {
                tid: 12,
                game_event_log_id: 1
            }
        )]
    );
    assert_eq!((rig.db.0.logs[0].0.wid, rig.db.0.logs[0].0.pcdbid), (0, 0));
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::Processed);
}

#[test]
fn game_event_by_account_req_fail_paths() {
    let mut rig = Rig::ready(false);
    let fail = |tid, reason| {
        sent(
            GAMED,
            &SmartCouponGameEventByAccountFail {
                tid,
                fail_reason: reason,
            },
        )
    };
    let full = body(&by_acc(12));
    assert_eq!(
        rig.raw(GAMED, 7, &full[..27]),
        [fail(0, SmartCouponFailReason::SMARTCOUPON_SYSTEM_ERROR)]
    );
    let invalid = [
        SmartCouponGameEventByAccountReq {
            game_account_id: [0; 16],
            ..by_acc(12)
        },
        SmartCouponGameEventByAccountReq {
            game_event_id: 0,
            ..by_acc(12)
        },
        SmartCouponGameEventByAccountReq {
            game_event_id: 4,
            ..by_acc(12)
        },
    ];
    for req in invalid {
        assert_eq!(
            rig.send(GAMED, &req),
            [fail(12, SmartCouponFailReason::SMARTCOUPON_INVALID_PARAMETER)]
        );
    }
    rig.db.0.fail_next = Some(-3);
    assert_eq!(
        rig.send(GAMED, &by_acc(12)),
        [fail(12, SmartCouponFailReason::SMARTCOUPON_DB_ERROR)]
    );
}

// ---- GameEventWorker.cpp ----

#[test]
fn game_event_log_event_db_fail_updates_status_to_process_failure() {
    let mut rig = Rig::ready(false);
    let first = rig.h.packet(session(GAMED), 4, &body(&by_char(11)));
    let msg = rig.db.run(match first[0] {
        Recorded::Job { job } => job,
        _ => unreachable!(),
    });
    let second = rig.h.feed(Event::Message {
        from: Origin::Job,
        msg: msg.unwrap(),
    });
    assert!(matches!(
        second[1],
        Recorded::Job {
            job: Job::ProcessGameEventLog { .. }
        }
    ));
    rig.db.0.fail_next = Some(-9);
    assert_eq!(rig.pump(second).len(), 1);
    assert!(matches!(
        rig.jobs.last(),
        Some(Job::UpdateStatusToProcessFailure { .. })
    ));
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::ProcessFailure);
}

#[test]
fn send_publication_event_init_job_fail_replies_system_error() {
    let mut rig = Rig::ready(true);
    // A row with coupon event id 0 cannot come from the retry path. Give the event directly.
    let first = rig.h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::GameEventLogProcessed {
            event: crate::game_event_worker::GameEventLogEvent {
                info: crate::smart_coupon_db::EventLogInfo::default(),
                event_target_type: crate::game_event_worker::EventTargetType::Account,
            },
            result: Ok(vec![PublicationInfo {
                publication_id: 1,
                game_account_id: Id128::ZERO,
                coupon_event_id: 500,
            }]),
        },
    });
    assert_eq!(first, []);
    assert!(rig.h.service.job_mgr().is_empty());
}

#[test]
fn send_publication_event_np_changeover_uses_reward_for_event() {
    let (mut rig, _) = Rig::started_with(
        true,
        "<option name='np-reward-changeover-enable' value='yes'/>",
        MemoryDb::default(),
    );
    rig.gamed_hello(GAMED, 7);
    rig.db.0.coupon_events.push((10001, 500));
    let requests = np_sent(&rig.send(GAMED, &by_char(11)));
    assert_eq!(
        (
            requests[0].cmd,
            requests[0].code,
            requests[0].event,
            requests[0].key
        ),
        (0xB24, 9, 500, 1)
    );
}

// ---- ManagerChannel.cpp, ManagerPacketHandler.cpp ----

fn manager_hello(wid: u16) -> SmartCouponManagerHelloReq {
    SmartCouponManagerHelloReq {
        version: 2,
        manager_wid: wid,
    }
}

fn manager_hello_fail(reason: SmartCouponManagerFailReason) -> Vec<Rec> {
    vec![
        sent(MANAGER, &SmartCouponManagerHelloFail { fail_reason: reason }),
        close(MANAGER),
    ]
}

#[test]
fn manager_hello_req_fail_paths() {
    let mut rig = Rig::started(false);
    rig.accept(MANAGER, MANAGE_LISTENER, "10.0.0.99:1");
    assert_eq!(
        rig.raw(MANAGER, 1, &[2]),
        manager_hello_fail(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR)
    );
    let old = SmartCouponManagerHelloReq {
        version: 1,
        manager_wid: 1,
    };
    assert_eq!(
        rig.send(MANAGER, &old),
        manager_hello_fail(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_HELLOFAIL_INVALID_PACKET_VERSION)
    );
    assert_eq!(rig.h.service.manager_channel(), None);
}

#[test]
fn manager_hello_req_already_hello() {
    let mut rig = Rig::ready(false);
    assert_eq!(
        rig.send(MANAGER, &manager_hello(1)),
        manager_hello_fail(SmartCouponManagerFailReason::SMARTCOUPONMANAGER_HELLOFAIL_DUPLICATION_HELLO_REQ)
    );
}

#[test]
fn manager_hello_req_wid_zero_can_say_hello_again() {
    let mut rig = Rig::started(false);
    rig.accept(MANAGER, MANAGE_LISTENER, "10.0.0.99:1");
    let ok = [sent(MANAGER, &SmartCouponManagerHelloOk {})];
    assert_eq!(rig.send(MANAGER, &manager_hello(0)), ok);
    assert_eq!(rig.send(MANAGER, &manager_hello(4)), ok);
    assert_eq!(rig.h.service.manager_channel().map(|c| c.manager_wid), Some(4));
}

#[test]
fn manager_packet_handler_invalid_command() {
    let mut rig = Rig::started(false);
    rig.accept(MANAGER, MANAGE_LISTENER, "10.0.0.99:1");
    // Not authorized: only hello is allowed.
    assert_eq!(rig.send(MANAGER, &retry(5, 9)), [close(MANAGER)]);
    assert_eq!(
        rig.send(
            MANAGER,
            &SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid: 5 }
        ),
        [close(MANAGER)]
    );
    let mut rig = Rig::ready(false);
    for cmd in [0, 2, 5, 10, 999] {
        assert_eq!(rig.raw(MANAGER, cmd, &[]), [close(MANAGER)]);
    }
}

#[test]
fn manager_on_close_keeps_the_channel_of_a_newer_session() {
    let mut rig = Rig::ready(false);
    rig.accept(21, MANAGE_LISTENER, "10.0.0.99:2");
    assert_eq!(rig.send(21, &manager_hello(2)).len(), 1);
    assert_eq!(rig.closed(MANAGER), []);
    assert_eq!(
        rig.h.service.manager_channel().map(|c| c.session),
        Some(session(21))
    );
    assert_eq!(rig.closed(21), []);
    assert_eq!(rig.h.service.manager_channel(), None);
    // A close of a session with no hello.
    rig.accept(22, MANAGE_LISTENER, "10.0.0.99:3");
    assert_eq!(rig.closed(22), []);
}

#[test]
fn retry_coupon_publication_req_fail_paths() {
    let mut rig = Rig::ready(true);
    let full = body(&retry(5, 9));
    assert_eq!(
        rig.raw(MANAGER, 4, &full[..31]),
        [retry_fail(
            0,
            SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR
        )]
    );
    let invalid = SmartCouponManagerFailReason::SMARTCOUPONMANAGER_INVALID_PARAMETER;
    assert_eq!(rig.send(MANAGER, &retry(0, 9)), [retry_fail(0, invalid)]);
    assert_eq!(rig.send(MANAGER, &retry(5, 0)), [retry_fail(5, invalid)]);
    let zero = SmartCouponManagerRetryCouponPublicationReq {
        game_account_id: [0; 16],
        ..retry(5, 9)
    };
    assert_eq!(rig.send(MANAGER, &zero), [retry_fail(5, invalid)]);
    // The database has no such publication.
    assert_eq!(
        rig.send(MANAGER, &retry(5, 9)),
        [retry_fail(
            5,
            SmartCouponManagerFailReason::SMARTCOUPONMANAGER_RETRYCOUPONPUBLICATIONFAIL_NO_SUCH_PUBLICATIONID
        )]
    );
    rig.db.0.fail_next = Some(-2);
    assert_eq!(
        rig.send(MANAGER, &retry(5, 9)),
        [retry_fail(
            5,
            SmartCouponManagerFailReason::SMARTCOUPONMANAGER_DB_ERROR
        )]
    );
}

/// Sends a retry request for publication 9 and returns the NP transaction id.
fn retry_in_flight(rig: &mut Rig) -> u32 {
    rig.add_publication(9);
    let actions = rig.send(MANAGER, &retry(5, 9));
    let requests = np_sent(&actions);
    assert_eq!(actions.len(), 1);
    assert_eq!((requests[0].event, requests[0].key), (500, 9));
    assert_eq!(rig.h.service.job_mgr().len(), 1);
    requests[0].txn
}

#[test]
fn retry_coupon_publication_req_np_success_replies_ok() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    assert_eq!(
        rig.np_recv(&NpRecord::response(txn, 200, 0)),
        [sent(
            MANAGER,
            &SmartCouponManagerRetryCouponPublicationOk {
                tid: 5,
                accept_tid: 77
            }
        )]
    );
    assert_eq!(rig.db.0.publications[0].1, MemoryPublicationStatus::Success);
    assert!(rig.h.service.job_mgr().is_empty());
    // A second response for the same transaction has no job.
    assert_eq!(rig.np_recv(&NpRecord::response(txn, 200, 0)), []);
}

#[test]
fn retry_coupon_publication_req_np_success_db_update_fail_still_replies_ok() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    rig.db.0.fail_next = Some(-4);
    assert_eq!(
        rig.np_recv(&NpRecord::response(txn, 200, 0)),
        [sent(
            MANAGER,
            &SmartCouponManagerRetryCouponPublicationOk {
                tid: 5,
                accept_tid: 77
            }
        )]
    );
    assert_eq!(rig.db.0.publications[0].1, MemoryPublicationStatus::Failure);
}

#[test]
fn retry_coupon_publication_req_np_error_replies_np_error() {
    let np_error = SmartCouponManagerFailReason::SMARTCOUPONMANAGER_NP_ERROR;
    // Error 1: the row goes to failure. Error 42: no database call.
    for (error, update) in [(1, true), (42, false)] {
        let mut rig = Rig::ready(true);
        let txn = retry_in_flight(&mut rig);
        rig.db.0.publications[0].1 = MemoryPublicationStatus::Ready;
        assert_eq!(
            rig.np_recv(&NpRecord::response(txn, 500, error)),
            [retry_fail(5, np_error)]
        );
        let updated = matches!(
            rig.jobs.last(),
            Some(Job::UpdateStatusToPublicationFailure { .. })
        );
        assert_eq!(updated, update);
    }
}

#[test]
fn retry_coupon_publication_req_np_not_available() {
    // No NP channel.
    let mut rig = Rig::ready(false);
    rig.add_publication(9);
    let not_available = SmartCouponManagerFailReason::SMARTCOUPONMANAGER_NP_NOT_AVAILABLE;
    assert_eq!(rig.send(MANAGER, &retry(5, 9)), [retry_fail(5, not_available)]);
    assert!(rig.h.service.job_mgr().is_empty());
    // An NP channel with no connection.
    let mut rig = Rig::ready(true);
    rig.add_publication(9);
    assert_eq!(rig.closed(NP), []);
    assert_eq!(rig.send(MANAGER, &retry(5, 9)), [retry_fail(5, not_available)]);
}

#[test]
fn np_job_transaction_expire_on_close_replies_unknown_error() {
    let mut rig = Rig::ready(true);
    retry_in_flight(&mut rig);
    assert_eq!(
        rig.closed(NP),
        [retry_fail(
            5,
            SmartCouponManagerFailReason::SMARTCOUPONMANAGER_UNKNOWN_ERROR
        )]
    );
    assert!(rig.h.service.job_mgr().is_empty());
}

#[test]
fn send_retry_coupon_publication_event_invalid_management_channel() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    assert_eq!(rig.closed(MANAGER), []);
    assert_eq!(rig.np_recv(&NpRecord::response(txn, 200, 0)), []);
    assert_eq!(rig.db.0.publications[0].1, MemoryPublicationStatus::Success);
}

#[test]
fn load_retry_ready_game_event_log_list_req_paths() {
    let mut rig = Rig::ready(false);
    let fail = |tid, reason| {
        sent(
            MANAGER,
            &SmartCouponManagerLoadRetryReadyGameEventLogListFail {
                tid,
                fail_reason: reason,
            },
        )
    };
    assert_eq!(
        rig.raw(MANAGER, 7, &[1, 2]),
        [fail(
            0,
            SmartCouponManagerFailReason::SMARTCOUPONMANAGER_SYSTEM_ERROR
        )]
    );
    for tid in [0, -4] {
        assert_eq!(
            rig.send(
                MANAGER,
                &SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid }
            ),
            [fail(
                tid,
                SmartCouponManagerFailReason::SMARTCOUPONMANAGER_INVALID_PARAMETER
            )]
        );
    }
    let req = SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid: 6 };
    rig.db.0.fail_next = Some(-1);
    assert_eq!(
        rig.send(MANAGER, &req),
        [fail(6, SmartCouponManagerFailReason::SMARTCOUPONMANAGER_DB_ERROR)]
    );

    // One row is ready for a retry. The core processes it again and replies ok.
    rig.db.0.register_log_for_test(ACC, 0, 0, 10002);
    rig.db.0.logs[0].1 = MemoryEventLogStatus::ProcessFailure;
    let ok = [sent(
        MANAGER,
        &SmartCouponManagerLoadRetryReadyGameEventLogListOk { tid: 6 },
    )];
    assert_eq!(rig.send(MANAGER, &req), ok);
    assert_eq!(rig.db.0.logs[0].1, MemoryEventLogStatus::Processed);
    // No row: ok with no work.
    assert_eq!(rig.send(MANAGER, &req), ok);
}

#[test]
fn load_retry_ready_game_event_log_list_req_session_closed_in_the_wait() {
    let mut rig = Rig::ready(false);
    let req = SmartCouponManagerLoadRetryReadyGameEventLogListReq { tid: 6 };
    let first = rig.h.packet(session(MANAGER), 7, &body(&req));
    assert_eq!(rig.closed(MANAGER), []);
    assert_eq!(rig.pump(first), []);
}

// ---- NPServiceChannel.cpp, NPMessageHandler.cpp ----

#[test]
fn np_on_connect_wrong_link_aborts() {
    let mut rig = Rig::started(true);
    let actions = rig.feed(Event::Connected {
        session: session(40),
        link: LinkId(9),
        first: true,
    });
    assert_eq!(
        actions,
        [Recorded::Close {
            session: session(40),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn np_on_connect_with_np_disabled_aborts() {
    let mut rig = Rig::started(false);
    assert_eq!(rig.np_connect(true).len(), 1);
}

#[test]
fn np_reconnect_sends_initial_connect_and_keeps_the_start_state() {
    let mut rig = Rig::started(true);
    assert_eq!(rig.closed(NP), []);
    let actions = rig.np_connect(false);
    assert_eq!(actions.len(), 1);
    assert_eq!(np_cmd(&actions[0]), Some(0x3E9));
    assert_eq!(rig.h.service.start_state(), StartState::Running);
}

#[test]
fn np_handle_message_invalid_command_keeps_the_job() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    let record = NpRecord {
        cmd_select: 1,
        complete: false,
        ..NpRecord::response(txn, 200, 0)
    };
    assert_eq!(rig.np_recv(&record), []);
    assert_eq!(rig.h.service.job_mgr().len(), 1);
}

#[test]
fn np_handler_event_noti_not_a_response_or_no_transaction() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    // A notify with the id of the transaction: not a response, no work.
    let notify = NpRecord {
        message_type: 3,
        ..NpRecord::response(txn, 200, 0)
    };
    assert_eq!(rig.np_recv(&notify), []);
    // A response with an id that has no transaction.
    assert_eq!(rig.np_recv(&NpRecord::response(txn + 100, 200, 0)), []);
    assert_eq!(rig.h.service.job_mgr().len(), 1);
}

#[test]
fn np_packet_in_two_parts() {
    let mut rig = Rig::ready(true);
    let txn = retry_in_flight(&mut rig);
    let mut bytes = vec![2, 1, 2, 0];
    bytes.extend(txn.to_le_bytes());
    bytes.extend(200u32.to_le_bytes());
    bytes.extend(0i32.to_le_bytes());
    bytes.extend(77i64.to_le_bytes());
    // One byte is one packet: the C++ raw port does not wait for a second byte.
    assert_eq!(rig.np_raw(&bytes[..1]), []);
    assert_eq!(rig.np_raw(&bytes[1..10]), []);
    let rest = rig.np_raw(&bytes[10..]);
    assert_eq!(rest.len(), 1);
}

#[test]
fn np_ping_timer_sends_ping() {
    let mut rig = Rig::started(true);
    rig.h.advance(30_000);
    let actions = rig.feed(Event::Timer {
        token: TimerToken(KIND_NP_PING),
    });
    assert!(actions.iter().any(|a| np_cmd(a) == Some(0x3EA)));
    assert!(actions.iter().any(|a| matches!(
        a,
        Recorded::SetTimer {
            token: TimerToken(KIND_NP_PING),
            ..
        }
    )));
}

// ---- SmartCouponDaemon.cpp: host commands ----

#[test]
fn message_from_a_wrong_origin_is_ignored() {
    let mut rig = Rig::started(false);
    let from_job = rig.h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::Cooldown,
    });
    assert_eq!(from_job, []);
    assert!(rig.h.service.service_available());
    let from_host = rig.host(Msg::GameEventLogListLoaded {
        result: Ok(Vec::new()),
    });
    assert_eq!(from_host, []);
    let from_shard = rig.h.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::Cooldown,
    });
    assert_eq!(from_shard, []);
    assert!(rig.h.service.service_available());
}

fn reload(gamed_list_xml: &str, game_event_xml: &str) -> Msg {
    Msg::Reload {
        lists: Some(ReloadLists {
            gamed_list_xml: gamed_list_xml.to_owned(),
            game_event_xml: game_event_xml.to_owned(),
        }),
        bns_common_xml: BNS_COMMON.to_owned(),
    }
}

const GAME_EVENT_3: &str = "<game-event-list><gamed>\
    <event id='10003' name='New' type='1' enable='true'/></gamed></game-event-list>";

#[test]
fn reload_adds_daemons_and_game_events() {
    let mut rig = Rig::ready(false);
    let list = "<gamed-list><gamed wid='9' ip-address='10.0.0.9' internal-port='1'/>\
        <gamed wid='7' ip-address='10.0.0.70' internal-port='1'/></gamed-list>";
    assert_eq!(rig.host(reload(list, GAME_EVENT_3)), []);
    assert_eq!(rig.h.service.daemon_channel_mgr().len(), 3);
    rig.gamed_hello(11, 9);
    // World 7 has a session, so its address did not change.
    let id = GameEventDaemonId {
        daemon_type: 1,
        wid: 7,
        reserved: 0,
    };
    assert_eq!(
        rig.h
            .service
            .daemon_channel_mgr()
            .find_daemon(id)
            .unwrap()
            .addr
            .octets(),
        [10, 0, 0, 7]
    );
    let req = SmartCouponGameEventByAccountReq {
        game_event_id: 10003,
        ..by_acc(1)
    };
    assert_eq!(
        rig.send(GAMED, &req),
        [sent(
            GAMED,
            &SmartCouponGameEventByAccountOk {
                tid: 1,
                game_event_log_id: 1
            }
        )]
    );
}

#[test]
fn reload_setup_gamed_list_fail_skips_the_rest() {
    let mut rig = Rig::ready(false);
    assert_eq!(rig.host(reload("", GAME_EVENT_3)), []);
    assert_eq!(rig.host(reload("<gamed-list>", GAME_EVENT_3)), []);
    let req = SmartCouponGameEventByAccountReq {
        game_event_id: 10003,
        ..by_acc(1)
    };
    assert!(matches!(
        &rig.send(GAMED, &req)[..],
        [Recorded::Send { cmd: 9, .. }]
    ));
    // A bad game event list stops the reload too. A reload with no list reads only the common config.
    assert_eq!(rig.host(reload(GAMED_LIST, "<bad")), []);
    let common_only = Msg::Reload {
        lists: None,
        bns_common_xml: "<bad".to_owned(),
    };
    assert_eq!(rig.host(common_only), []);
    assert!(rig.h.service.bns_common_config.is_some());
}

#[test]
fn shutdown_clears_jobs_and_daemon_list() {
    let mut rig = Rig::ready(true);
    retry_in_flight(&mut rig);
    assert_eq!(rig.feed(Event::Stop), []);
    assert!(rig.h.service.job_mgr().is_empty());
    assert!(rig.h.service.daemon_channel_mgr().is_empty());
}

// ---- SmartCouponDaemon.cpp: config ----

#[test]
fn smart_coupon_config_load_defaults() {
    let c = SmartCouponConfig::load(&options(true, "")).unwrap();
    assert_eq!(
        (c.np_port, c.daemon_listen_port, c.manage_listen_port),
        (6601, 22000, 32000)
    );
    assert_eq!((c.dump_type, c.service_wid, c.init_job_count), (1, 3, 100));
    assert_eq!(c.np_address, "127.0.0.1");
    assert!(c.np_enabled);
    assert!(!c.np_reward_changeover_enable);
    assert_eq!(
        (
            c.worker_thread_count,
            c.max_daemon_session_count,
            c.job_hash_count
        ),
        (0, 0, 0)
    );
    assert_eq!(c.cert_file, "cert.txt");
}

#[test]
fn smart_coupon_config_load_reads_options() {
    let extra = "<option name='np-address' value='10.1.1.1'/><option name='np-port' value='7000'/>\
        <option name='daemon-listen-port' value='22001'/><option name='manage-listen-port' value='32001'/>\
        <option name='worker-thread' value='4'/><option name='game-event-worker-thread' value='2'/>\
        <option name='max-world' value='64'/><option name='dump-type' value='2'/>\
        <option name='job-hash-count' value='16'/><option name='wait-time-for-reuse-pool-object' value='30'/>";
    let c = SmartCouponConfig::load(&options(false, extra)).unwrap();
    assert_eq!((c.np_address.as_str(), c.np_port), ("10.1.1.1", 7000));
    assert_eq!((c.daemon_listen_port, c.manage_listen_port), (22001, 32001));
    assert_eq!((c.worker_thread_count, c.game_event_worker_thread_count), (4, 2));
    assert_eq!(
        (
            c.max_daemon_session_count,
            c.dump_type,
            c.job_hash_count,
            c.reuse_wait_time
        ),
        (64, 2, 16, 30)
    );
    assert!(!c.np_enabled);
}

#[test]
fn smart_coupon_config_load_missing_required_option() {
    for name in [
        "root-path",
        "log-path",
        "config-path",
        "cert-file",
        "init-job-count",
        "np-enabled",
        "service-world-id",
    ] {
        let text = options(true, "").replace(&format!("name='{name}'"), "name='other'");
        assert_eq!(
            SmartCouponConfig::load(&text),
            Err(ConfigError::Shared(shared::ConfigError::BloodLib(
                BloodLibError::ConfigMissing { name }
            ))),
            "{name}"
        );
    }
}

#[test]
fn smart_coupon_config_load_wrong_module_or_empty() {
    let text = options(true, "").replace("smartcoupond", "lobbyd");
    assert_eq!(
        SmartCouponConfig::load(&text),
        Err(ConfigError::Shared(shared::ConfigError::BloodLib(
            BloodLibError::ConfigModule {
                expected: "smartcoupond".to_owned()
            }
        )))
    );
    assert!(matches!(
        SmartCouponConfig::load(""),
        Err(ConfigError::Shared(shared::ConfigError::BloodLib(_)))
    ));
}

#[test]
fn init_log_invalid_configuration() {
    for extra in [
        "<option name='dump-type' value='3'/>",
        "<option name='dump-type' value='-1'/>",
        "<option name='worker-thread' value='-1'/>",
        "<option name='game-event-worker-thread' value='-1'/>",
    ] {
        assert_eq!(
            SmartCouponConfig::load(&options(true, extra)),
            Err(ConfigError::Invalid),
            "{extra}"
        );
    }
    let text = options(true, "").replace(
        "name='service-world-id' value='3'",
        "name='service-world-id' value='0'",
    );
    assert_eq!(SmartCouponConfig::load(&text), Err(ConfigError::Invalid));
}

#[test]
fn smart_coupon_config_load_bad_values() {
    let out_of_range = SmartCouponConfig::load(&options(true, "<option name='np-port' value='70000'/>"));
    assert!(matches!(
        out_of_range,
        Err(ConfigError::Shared(shared::ConfigError::OutOfRange {
            name: "np-port",
            ..
        }))
    ));
    let not_a_number = SmartCouponConfig::load(&options(true, "<option name='max-world' value='many'/>"));
    assert!(matches!(
        not_a_number,
        Err(ConfigError::Shared(shared::ConfigError::BloodLib(
            BloodLibError::ConfigValue {
                name: "max-world",
                ..
            }
        )))
    ));
    let not_a_bool = options(true, "").replace("value='yes'", "value='maybe'");
    assert!(matches!(
        SmartCouponConfig::load(&not_a_bool),
        Err(ConfigError::Shared(shared::ConfigError::BloodLib(
            BloodLibError::ConfigValue {
                name: "np-enabled",
                ..
            }
        )))
    ));
}

#[test]
fn config_from_xml_reads_the_four_files() {
    let c = config(true, "");
    assert_eq!(
        (c.daemon_listener, c.manage_listener, c.np_link),
        (ListenerId(2), ListenerId(3), LinkId(1))
    );
    assert_eq!(c.daemon_list.len(), 2);
    assert_eq!(c.game_event_config.len(), 2);
    assert_eq!(c.bns_common_config.np_program_id, 302);
    assert_eq!(c.np_local_ip, "10.0.0.1");
}

#[test]
fn config_from_xml_bad_file() {
    let good = options(true, "");
    let texts = ConfigTexts {
        options: &good,
        gamed_list: GAMED_LIST,
        game_event: GAME_EVENT,
        bns_common: BNS_COMMON,
    };
    assert!(
        Config::from_xml(
            ConfigTexts {
                gamed_list: "",
                ..texts
            },
            "",
            fake_sts
        )
        .is_err()
    );
    assert!(
        Config::from_xml(
            ConfigTexts {
                game_event: "",
                ..texts
            },
            "",
            fake_sts
        )
        .is_err()
    );
    assert!(
        Config::from_xml(
            ConfigTexts {
                bns_common: "<config/>",
                ..texts
            },
            "",
            fake_sts
        )
        .is_err()
    );
    assert!(
        Config::from_xml(
            ConfigTexts {
                options: "<config/>",
                ..texts
            },
            "",
            fake_sts
        )
        .is_err()
    );
    assert!(Config::from_xml(texts, "", fake_sts).is_ok());
}

// ---- R-4 sync (card r4-cglg) ----

#[test]
fn np_session_handler_on_connect_no_channel_aborts() {
    let mut rig = Rig::started(false);
    let actions = rig.np_connect(true);
    assert_eq!(
        actions,
        [Recorded::Close {
            session: session(NP),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn on_connect_unknown_link_aborts() {
    let mut rig = Rig::started(true);
    let actions = rig.feed(Event::Connected {
        session: session(GAMED),
        link: LinkId(9),
        first: true,
    });
    assert_eq!(
        actions,
        [Recorded::Close {
            session: session(GAMED),
            mode: CloseMode::Abort
        }]
    );
}

#[test]
fn event_ids_are_the_cpp_values() {
    use crate::game_event_worker::{
        GameEventLogEvent, RetryCouponPublicationEvent, SendPublicationEvent,
        SendRetryCouponPublicationFailEvent, SendRetryCouponPublicationOkEvent,
    };
    assert_eq!(GameEventLogEvent::EVENT_ID, 128);
    assert_eq!(SendPublicationEvent::EVENT_ID, 129);
    assert_eq!(RetryCouponPublicationEvent::EVENT_ID, 130);
    assert_eq!(SendRetryCouponPublicationOkEvent::EVENT_ID, 131);
    assert_eq!(SendRetryCouponPublicationFailEvent::EVENT_ID, 132);
}

#[test]
fn print_dependency_has_one_line_for_each_cpp_wprintf() {
    let lines: Vec<&str> = crate::smart_coupon_daemon::PRINT_DEPENDENCY.lines().collect();
    assert_eq!(
        lines,
        [
            "packet smartcoupon-game 1.0",
            "packet smartcouponmanager 2.0",
            "lib xmlreader 15.0",
            "lib stsmsglib 119.0",
            "security cert 6.0",
            "config bns-common-config 2",
        ]
    );
}
