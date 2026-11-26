//! Harness tests: one test for each branch of each handler.

use contract::testing::{Harness, Recorded, session};
use contract::wire::MAX_BODY;
use contract::{
    Address, CloseMode, CloseReason, Command, Decode, Encode, Event, ListenerId, Origin, Reader, SessionId,
    ShardId, ShardInfo, Writer, service::JobRunner,
};
use core::net::SocketAddr;

use crate::dealings::{BidInfo, BidStatus, DealingInfo, DeliveryRelation, Participant, PurchaseInfo};
use crate::delivery_context::{DeliveryInfo, JobStatus};
use crate::error::DbError;
use crate::market_db::{DbCall, DeliveryRow, SaleRow, StoreJobRunner};
use crate::market_dealer_daemon::{
    AGENT_PORT_ID, Config, DELIVERY_TIMER, HOME_SHARD, Job, MANAGER_PORT_ID, MAX_DEFERRED,
    MarketDealerConfig, MarketDealerDaemon, Msg, TIMEOUT_TIMER,
};
use crate::sale_context::{SaleInfo, SaleItemInfo, SaleStatus};
use crate::store::InMemoryMarketDb;
use proto::market_dealer::*;
use proto::market_manager::*;

type H = Harness<MarketDealerDaemon>;
type Rec = Recorded<Msg, Job>;

const START: i64 = contract::UnixTime::TEST_START.0;
const MD_VERSION: i16 = 7;
const COMMON_VERSION: i16 = 10;
const SELLER: i64 = 100;

fn config() -> Config {
    Config {
        market_dealer: MarketDealerConfig {
            timeout_check_interval: 1,
            delivery_check_interval: 5,
            rule_reset_time: 6,
            ..MarketDealerConfig::default()
        },
        marketdealer_packet_version: MD_VERSION,
        economy_common_packet_version: COMMON_VERSION,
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

fn pc(id: i64) -> Participant {
    Participant {
        participant_wid: 1,
        participant_pc_id: id,
        participant_name: format!("pc{id}"),
        ..Participant::default()
    }
}

fn sale_row(sale_id: i64, sale_type: i8, expires_in: i64) -> SaleRow {
    SaleRow {
        sale_info: SaleInfo {
            sale_id,
            pawn_id: sale_id * 10,
            sale_type,
            seller: pc(SELLER),
            sale_price: 1000,
            sale_status: SaleStatus::SALESTATUS_SELLING,
            sale_expiration_time: START + expires_in,
            ..SaleInfo::default()
        },
        sale_item_info: Some(SaleItemInfo {
            item_instance_id: 77,
            item_amount: 1,
            ..SaleItemInfo::default()
        }),
    }
}

fn bid(dealing_id: i64, bidder: i64, price: i64) -> BidInfo {
    BidInfo {
        dealing_info: DealingInfo {
            dealing_id,
            pawn_id: dealing_id * 10,
            trader: pc(bidder),
            dealing_price: price,
        },
        bid_status: BidStatus::BIDSTATUS_BIDDING,
    }
}

fn delivery_row(delivery_id: i64, status: JobStatus) -> DeliveryRow {
    DeliveryRow {
        delivery_info: DeliveryInfo {
            delivery_id,
            delivery_reason: 2,
            sale_id: 50,
            recipient: pc(SELLER),
            job_status: status,
            ..DeliveryInfo::default()
        },
        money_amount: 500,
        sale_item_info: None,
    }
}

/// The service, a job runner on the in-memory store, and the glue.
struct World {
    h: H,
    db: StoreJobRunner<InMemoryMarketDb>,
}

impl World {
    /// Starts the service and runs the start load.
    fn new(store: InMemoryMarketDb) -> Self {
        let mut world = Self::unloaded(store);
        let recs = world.h.feed(Event::Start);
        let recs = world.run(recs);
        assert_eq!(recs.len(), 2, "{recs:?}");
        world
    }

    fn unloaded(store: InMemoryMarketDb) -> Self {
        Self {
            h: H::new(&config()),
            db: StoreJobRunner::new(store),
        }
    }

    /// Runs each job and feeds its result. Gives the other records.
    fn run(&mut self, recs: Vec<Rec>) -> Vec<Rec> {
        let mut queue: std::collections::VecDeque<Rec> = recs.into();
        let mut out = Vec::new();
        while let Some(rec) = queue.pop_front() {
            match rec {
                Recorded::Job { job } => {
                    let msg = self.db.run(job).unwrap();
                    queue.extend(self.h.feed(Event::Message {
                        from: Origin::Job,
                        msg,
                    }));
                }
                other => out.push(other),
            }
        }
        out
    }

    fn accept(&mut self, s: SessionId, listener: ListenerId) {
        let recs = self.h.feed(Event::Accepted {
            session: s,
            listener,
            peer: peer(),
        });
        assert!(recs.is_empty());
    }

    fn send<P: Command + Encode>(&mut self, s: SessionId, p: &P) -> Vec<Rec> {
        self.raw(s, P::CMD, &body(p))
    }

    fn raw(&mut self, s: SessionId, cmd: u16, bytes: &[u8]) -> Vec<Rec> {
        let recs = self.h.packet(s, cmd, bytes);
        self.run(recs)
    }

    fn timer(&mut self, token: contract::TimerToken) -> Vec<Rec> {
        let recs = self.h.feed(Event::Timer { token });
        self.run(recs)
    }

    fn manager(&mut self, n: u32) -> SessionId {
        let s = session(n);
        self.accept(s, MANAGER_PORT_ID);
        let recs = self.send(s, &manager_hello());
        assert_eq!(only::<MarketManagerHelloOk>(&recs, s), MarketManagerHelloOk {});
        s
    }

    fn agent(&mut self, n: u32, connection_type: i8) -> SessionId {
        let s = session(n);
        self.accept(s, AGENT_PORT_ID);
        let recs = self.send(s, &agent_hello(connection_type));
        assert!(!sent::<MarketDealerHelloOk>(&recs, s).is_empty(), "{recs:?}");
        s
    }

    fn store(&mut self) -> &mut InMemoryMarketDb {
        self.db.store_mut()
    }

    fn svc(&mut self) -> &mut MarketDealerDaemon {
        &mut self.h.service
    }
}

fn manager_hello() -> MarketManagerHelloReq {
    MarketManagerHelloReq {
        marketmanager_packet_version: 4,
        economy_common_packet_version: 10,
        manager_wid: 900,
    }
}

fn agent_hello(connection_type: i8) -> MarketDealerHelloReq {
    MarketDealerHelloReq {
        marketdealer_packet_version: MD_VERSION,
        economy_common_packet_version: COMMON_VERSION,
        agent_wid: 20,
        connection_type,
    }
}

/// The packets of type `P` that went to the session.
fn sent<P: Command + for<'a> Decode<'a>>(recs: &[Rec], to: SessionId) -> Vec<P> {
    recs.iter()
        .filter_map(|rec| match rec {
            Recorded::Send { session, cmd, body } if *session == to && *cmd == P::CMD => {
                Some(P::decode(&mut Reader::new(body)).unwrap())
            }
            _ => None,
        })
        .collect()
}

/// The records are one packet of type `P` to the session.
fn only<P: Command + for<'a> Decode<'a>>(recs: &[Rec], to: SessionId) -> P {
    assert_eq!(recs.len(), 1, "{recs:?}");
    sent::<P>(recs, to).pop().unwrap_or_else(|| panic!("{recs:?}"))
}

fn closed(recs: &[Rec], s: SessionId) -> bool {
    recs.contains(&Recorded::Close {
        session: s,
        mode: CloseMode::Graceful,
    })
}

fn reports(recs: &[Rec], to: SessionId) -> usize {
    recs.iter()
        .filter(|rec| matches!(rec, Recorded::Send { session, cmd, .. } if *session == to && *cmd == crate::postman::MARKET_AGENT_REPORT_CMD))
        .count()
}

// ---- start and load ----

#[test]
fn start_loads_the_contexts_and_arms_the_timers() {
    let mut store = InMemoryMarketDb::default();
    let mut reserving = sale_row(3, 2, 10);
    reserving.sale_info.sale_status = SaleStatus::SALESTATUS_RESERVING;
    let mut no_item = sale_row(4, 2, 10);
    no_item.sale_item_info = None;
    store.sales = vec![sale_row(1, 1, 10), sale_row(2, 2, 20), reserving, no_item];
    let mut reserved_bid = bid(12, 201, 800);
    reserved_bid.bid_status = BidStatus::BIDSTATUS_RESERVING;
    store.bids = vec![
        (1, bid(11, 200, 900)),
        (1, reserved_bid),
        (2, bid(13, 202, 1)),
        (9, bid(14, 203, 1)),
    ];
    let purchase = PurchaseInfo {
        dealing_info: bid(21, 300, 1000).dealing_info,
        ..PurchaseInfo::default()
    };
    store.purchases = vec![(2, purchase.clone()), (1, purchase.clone()), (9, purchase)];
    let mut both = delivery_row(32, JobStatus::JOBSTATUS_DELIVERY_READY);
    both.sale_item_info = Some(SaleItemInfo::default());
    let mut neither = delivery_row(33, JobStatus::JOBSTATUS_DELIVERY_READY);
    neither.money_amount = 0;
    let mut item = neither.clone();
    item.delivery_info.delivery_id = 34;
    item.sale_item_info = Some(SaleItemInfo::default());
    store.deliveries = vec![
        delivery_row(31, JobStatus::JOBSTATUS_DELIVERY_READY),
        both,
        neither,
        item,
    ];

    let mut world = World::unloaded(store);
    let recs = world.h.feed(Event::Start);
    assert_eq!(
        recs,
        vec![Recorded::Job {
            job: Job::Db(DbCall::Load)
        }]
    );
    let recs = world.run(recs);
    let at = |ms: u64| contract::Millis(world.h.now.0 + ms);
    assert_eq!(
        recs,
        vec![
            Recorded::SetTimer {
                token: TIMEOUT_TIMER,
                at: at(1000)
            },
            Recorded::SetTimer {
                token: DELIVERY_TIMER,
                at: at(5000)
            },
        ]
    );
    let svc = world.svc();
    // Sale 3 (RESERVING with an item) and sale 4 (SELLING, no item) are not valid.
    assert_eq!(svc.sale_context_manager.context_count(), 2);
    assert_eq!(svc.sale_time_context_manager.context_count(), 2);
    let auction = svc.sale_context_manager.get_context(1).unwrap();
    assert_eq!(auction.bid_list.len(), 2);
    assert_eq!(auction.bid_count, 1);
    assert!(auction.purchase_list.is_empty());
    let instant = svc.sale_context_manager.get_context(2).unwrap();
    assert!(instant.bid_list.is_empty());
    assert_eq!(instant.purchase_list.len(), 1);
    assert_eq!(svc.delivery_context_manager.context_count(), 2);
    assert!(svc.delivery_context_manager.get_context(31).is_some());
    assert!(svc.delivery_context_manager.get_context(34).is_some());
}

#[test]
fn load_failure_stops_the_daemon() {
    let mut world = World::unloaded(InMemoryMarketDb {
        fail_next: Some(DbError::Return(5)),
        ..InMemoryMarketDb::default()
    });
    let recs = world.h.feed(Event::Start);
    assert_eq!(world.run(recs), vec![Recorded::Shutdown]);
}

#[test]
fn a_packet_before_the_load_waits_for_the_load() {
    let mut world = World::unloaded(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, MANAGER_PORT_ID);
    let start = world.h.feed(Event::Start);
    assert!(
        world
            .h
            .packet(s, MarketManagerHelloReq::CMD, &body(&manager_hello()))
            .is_empty()
    );
    let recs = world.run(start);
    assert_eq!(sent::<MarketManagerHelloOk>(&recs, s).len(), 1);
}

#[test]
fn too_many_waiting_requests_close_the_session() {
    let mut world = World::unloaded(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, MANAGER_PORT_ID);
    for _ in 0..MAX_DEFERRED {
        assert!(world.h.packet(s, 1, &[]).is_empty());
    }
    assert!(closed(&world.h.packet(s, 1, &[]), s));
    // The close drops the waiting requests of the session.
    world.h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Local,
    });
    let start = world.h.feed(Event::Start);
    assert_eq!(world.run(start).len(), 2);
}

#[test]
fn a_connect_is_refused_and_a_stop_ends_the_timers() {
    let mut world = World::new(InMemoryMarketDb::default());
    let recs = world.h.feed(Event::Connected {
        session: session(9),
        link: contract::LinkId(1),
        first: true,
    });
    assert_eq!(
        recs,
        vec![Recorded::Close {
            session: session(9),
            mode: CloseMode::Abort
        }]
    );
    assert_eq!(world.timer(TIMEOUT_TIMER).len(), 1);
    assert_eq!(world.timer(DELIVERY_TIMER).len(), 1);
    assert!(world.timer(contract::TimerToken(99)).is_empty());
    world.h.feed(Event::Stop);
    assert!(world.timer(TIMEOUT_TIMER).is_empty());
    assert!(world.timer(DELIVERY_TIMER).is_empty());
}

// ---- manager port ----

#[test]
fn manager_hello_ok() {
    let mut world = World::new(InMemoryMarketDb::default());
    world.manager(1);
}

#[test]
fn manager_hello_decode_failure() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, MANAGER_PORT_ID);
    let recs = world.raw(s, MarketManagerHelloReq::CMD, &[1, 2, 3]);
    assert_eq!(
        sent::<MarketManagerHelloFail>(&recs, s),
        vec![MarketManagerHelloFail {
            fail_reason: MarketManagerFailReason(2)
        }]
    );
    assert!(closed(&recs, s));
}

#[test]
fn manager_hello_version_failure() {
    for (manager, common) in [(5, 10), (4, 9)] {
        let mut world = World::new(InMemoryMarketDb::default());
        let s = session(1);
        world.accept(s, MANAGER_PORT_ID);
        let recs = world.send(
            s,
            &MarketManagerHelloReq {
                marketmanager_packet_version: manager,
                economy_common_packet_version: common,
                manager_wid: 1,
            },
        );
        assert_eq!(
            sent::<MarketManagerHelloFail>(&recs, s),
            vec![MarketManagerHelloFail {
                fail_reason: MarketManagerFailReason(4)
            }]
        );
        assert!(closed(&recs, s));
    }
}

#[test]
fn manager_command_before_hello_closes() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, MANAGER_PORT_ID);
    let recs = world.send(s, &MarketManagerRetryAllDeliveryFailureReq { tid: 1 });
    assert_eq!(recs.len(), 1);
    assert!(closed(&recs, s));
}

#[test]
fn manager_unknown_command_closes() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.manager(1);
    for cmd in [0, 2, 16, 500] {
        let recs = world.raw(s, cmd, &[]);
        assert_eq!(recs.len(), 1);
        assert!(closed(&recs, s));
    }
}

#[test]
fn packet_of_an_unknown_session_or_port_closes() {
    let mut world = World::new(InMemoryMarketDb::default());
    assert!(closed(&world.raw(session(5), 1, &[]), session(5)));
    world.accept(session(6), ListenerId(9));
    assert!(closed(&world.raw(session(6), 1, &[]), session(6)));
}

#[test]
fn manager_suspend_sale_replies_unknown_error() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.manager(1);
    let recs = world.send(
        s,
        &MarketManagerSuspendSaleReq {
            tid: 7,
            sale_id: 8,
            seller_pc_id: 9,
        },
    );
    let fail: MarketManagerSuspendSaleFail = only(&recs, s);
    assert_eq!((fail.tid, fail.sale_id, fail.fail_reason.0), (7, 8, 1));
    // A decode error gives a log line only.
    assert!(world.raw(s, MarketManagerSuspendSaleReq::CMD, &[0; 5]).is_empty());
}

fn retry_single(
    delivery_id: i64,
    sale_id: i64,
    recipient_pc_id: i64,
) -> MarketManagerRetrySingleDeliveryFailureReq {
    MarketManagerRetrySingleDeliveryFailureReq {
        tid: 3,
        delivery_id,
        sale_id,
        recipient_pc_id,
    }
}

#[test]
fn manager_retry_single_invalid_parameter() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.manager(1);
    for req in [
        retry_single(0, 50, SELLER),
        retry_single(31, 0, SELLER),
        retry_single(31, 50, 0),
    ] {
        let fail: MarketManagerRetrySingleDeliveryFailureFail = only(&world.send(s, &req), s);
        assert_eq!(fail.fail_reason, MarketManagerFailReason(9));
        assert_eq!(fail.tid, 3);
    }
    assert!(
        world
            .raw(s, MarketManagerRetrySingleDeliveryFailureReq::CMD, &[])
            .is_empty()
    );
    assert_eq!(world.store().calls.len(), 4);
}

#[test]
fn manager_retry_single_alive_context() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_REPORTING)],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    let fail: MarketManagerRetrySingleDeliveryFailureFail =
        only(&world.send(s, &retry_single(31, 50, SELLER)), s);
    assert_eq!(fail.fail_reason, MarketManagerFailReason(10));
}

#[test]
fn manager_retry_single_db_error_and_no_row() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.manager(1);
    // The store has no failed delivery: the reset call fails.
    let fail: MarketManagerRetrySingleDeliveryFailureFail =
        only(&world.send(s, &retry_single(31, 50, SELLER)), s);
    assert_eq!(fail.fail_reason, MarketManagerFailReason(3));
    // The reset is good and the load gives a row that is not valid.
    let mut row = delivery_row(31, JobStatus::JOBSTATUS_REPORT_FAILURE);
    row.money_amount = 0;
    world.store().failed_deliveries.push(row);
    let fail: MarketManagerRetrySingleDeliveryFailureFail =
        only(&world.send(s, &retry_single(31, 50, SELLER)), s);
    assert_eq!(fail.fail_reason, MarketManagerFailReason(3));
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
}

#[test]
fn manager_retry_single_ok_adds_the_context() {
    let mut world = World::new(InMemoryMarketDb {
        failed_deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_REPORT_FAILURE)],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    let ok: MarketManagerRetrySingleDeliveryFailureOk =
        only(&world.send(s, &retry_single(31, 50, SELLER)), s);
    assert_eq!(
        (ok.tid, ok.delivery_id, ok.sale_id, ok.recipient_pc_id),
        (3, 31, 50, SELLER)
    );
    let context = world.svc().delivery_context_manager.get_context(31).unwrap();
    assert_eq!(context.delivery_info.job_status, JobStatus::JOBSTATUS_RETRY_READY);
}

#[test]
fn manager_retry_all() {
    let mut world = World::new(InMemoryMarketDb {
        failed_deliveries: vec![
            delivery_row(31, JobStatus::JOBSTATUS_REPORT_FAILURE),
            delivery_row(32, JobStatus::JOBSTATUS_PAWN_REMOVAL_FAILURE),
        ],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    let req = MarketManagerRetryAllDeliveryFailureReq { tid: 4 };
    let ok: MarketManagerRetryAllDeliveryFailureOk = only(&world.send(s, &req), s);
    assert_eq!(ok.tid, 4);
    assert_eq!(world.svc().delivery_context_manager.context_count(), 2);

    world.store().fail_next = Some(DbError::Failed);
    let fail: MarketManagerRetryAllDeliveryFailureFail = only(&world.send(s, &req), s);
    assert_eq!((fail.tid, fail.fail_reason.0), (4, 3));
    assert!(
        world
            .raw(s, MarketManagerRetryAllDeliveryFailureReq::CMD, &[])
            .is_empty()
    );
}

fn report_failure(
    delivery_id: i64,
    sale_id: i64,
    recipient_pc_id: i64,
) -> MarketManagerUpdateStatusToReportFailureReq {
    MarketManagerUpdateStatusToReportFailureReq {
        tid: 5,
        delivery_id,
        sale_id,
        recipient_pc_id,
    }
}

#[test]
fn manager_report_failure_checks() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![
            delivery_row(31, JobStatus::JOBSTATUS_REPORTING),
            delivery_row(32, JobStatus::JOBSTATUS_DELIVERY_READY),
        ],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    let cases = [
        (report_failure(0, 50, SELLER), 11),
        (report_failure(31, 0, SELLER), 11),
        (report_failure(31, 50, 0), 11),
        (report_failure(32, 50, SELLER), 12),
        (report_failure(31, 51, SELLER), 13),
        (report_failure(31, 50, SELLER + 1), 14),
    ];
    for (req, reason) in cases {
        let fail: MarketManagerUpdateStatusToReportFailureFail = only(&world.send(s, &req), s);
        assert_eq!(fail.fail_reason, MarketManagerFailReason(reason));
    }
    assert!(
        world
            .raw(s, MarketManagerUpdateStatusToReportFailureReq::CMD, &[])
            .is_empty()
    );
    assert_eq!(world.store().calls.len(), 4);
}

#[test]
fn manager_report_failure_ok() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_REPORTING)],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    // With a context: the context goes away.
    let ok: MarketManagerUpdateStatusToReportFailureOk =
        only(&world.send(s, &report_failure(31, 50, SELLER)), s);
    assert_eq!((ok.tid, ok.delivery_id), (5, 31));
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
    // With no context: only the DB call.
    let _: MarketManagerUpdateStatusToReportFailureOk =
        only(&world.send(s, &report_failure(40, 50, SELLER)), s);
    assert_eq!(
        world.store().delivery_status[&40],
        JobStatus::JOBSTATUS_REPORT_FAILURE
    );
}

#[test]
fn manager_report_failure_db_error_keeps_the_context() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_REPORTING)],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    world.store().fail_next = Some(DbError::Return(2));
    let fail: MarketManagerUpdateStatusToReportFailureFail =
        only(&world.send(s, &report_failure(31, 50, SELLER)), s);
    assert_eq!(fail.fail_reason, MarketManagerFailReason(3));
    let context = world.svc().delivery_context_manager.get_context(31).unwrap();
    assert!(!context.busy);
}

#[test]
fn a_request_on_a_busy_context_waits_for_the_db_job() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_REPORTING)],
        ..InMemoryMarketDb::default()
    });
    let s = world.manager(1);
    let req = report_failure(31, 50, SELLER);
    let first = world
        .h
        .packet(s, MarketManagerUpdateStatusToReportFailureReq::CMD, &body(&req));
    assert!(matches!(first[..], [Recorded::Job { .. }]));
    // The context is busy: the second request gives no output now.
    assert!(
        world
            .h
            .packet(s, MarketManagerUpdateStatusToReportFailureReq::CMD, &body(&req))
            .is_empty()
    );
    let recs = world.run(first);
    // The first request removes the context. The second request runs after
    // it, finds no context and makes its DB call.
    assert_eq!(
        sent::<MarketManagerUpdateStatusToReportFailureOk>(&recs, s).len(),
        2
    );
    assert_eq!(
        world
            .store()
            .calls
            .iter()
            .filter(|name| **name == "UpdateStatusToReportFailure")
            .count(),
        2
    );
}

// ---- agent port ----

#[test]
fn agent_hello_ok_sets_the_market_agent_channel() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 1);
    assert_eq!(world.svc().agent_channel_manager.market_agent_channel(), Some(s));
    // An agent of an other connection type does not take the channel.
    let other = world.agent(2, 2);
    assert_eq!(world.svc().agent_channel_manager.market_agent_channel(), Some(s));
    world.h.feed(Event::Closed {
        session: other,
        reason: CloseReason::Remote,
    });
    assert_eq!(world.svc().agent_channel_manager.market_agent_channel(), Some(s));
    world.h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    });
    assert_eq!(world.svc().agent_channel_manager.market_agent_channel(), None);
    assert!(world.svc().sessions.is_empty());
}

#[test]
fn agent_hello_failures() {
    let good = agent_hello(1);
    let cases = [
        (
            MarketDealerHelloReq {
                marketdealer_packet_version: MD_VERSION + 1,
                ..good
            },
            5,
        ),
        (
            MarketDealerHelloReq {
                economy_common_packet_version: COMMON_VERSION + 1,
                ..good
            },
            5,
        ),
        (agent_hello(0), 4),
        (agent_hello(-1), 4),
    ];
    for (req, reason) in cases {
        let mut world = World::new(InMemoryMarketDb::default());
        let s = session(1);
        world.accept(s, AGENT_PORT_ID);
        let recs = world.send(s, &req);
        assert_eq!(
            sent::<MarketDealerHelloFail>(&recs, s),
            vec![MarketDealerHelloFail {
                fail_reason: MarketDealerFailReason(reason)
            }]
        );
        assert!(closed(&recs, s));
    }
    let mut world = World::new(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, AGENT_PORT_ID);
    let recs = world.raw(s, MarketDealerHelloReq::CMD, &[1]);
    assert_eq!(
        sent::<MarketDealerHelloFail>(&recs, s),
        vec![MarketDealerHelloFail {
            fail_reason: MarketDealerFailReason(2)
        }]
    );
    assert!(closed(&recs, s));
}

#[test]
fn agent_second_hello_and_second_market_agent_fail() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 1);
    let recs = world.send(s, &agent_hello(1));
    assert_eq!(
        sent::<MarketDealerHelloFail>(&recs, s),
        vec![MarketDealerHelloFail {
            fail_reason: MarketDealerFailReason(2)
        }]
    );
    assert!(closed(&recs, s));

    let second = session(2);
    world.accept(second, AGENT_PORT_ID);
    let recs = world.send(second, &agent_hello(1));
    assert_eq!(
        sent::<MarketDealerHelloFail>(&recs, second),
        vec![MarketDealerHelloFail {
            fail_reason: MarketDealerFailReason(2)
        }]
    );
    assert!(closed(&recs, second));
    assert_eq!(world.svc().agent_channel_manager.market_agent_channel(), Some(s));
}

#[test]
fn agent_command_rules() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = session(1);
    world.accept(s, AGENT_PORT_ID);
    // A command before the hello closes.
    assert!(closed(
        &world.raw(s, MarketDealerUpdateStatusToRetryReadyReq::CMD, &[]),
        s
    ));
    let s = world.agent(2, 1);
    // The market agent client-side commands have no handler: no output.
    for cmd in 3073..=3076 {
        assert!(world.raw(s, cmd, &[]).is_empty());
    }
    // Out of the two ranges: close.
    for cmd in [0, 76, 3072, 3077] {
        assert!(closed(&world.raw(s, cmd, &[]), s), "{cmd}");
    }
    // In the range, but no job in the port: close.
    assert!(closed(&world.raw(s, MarketDealerHelloOk::CMD, &[]), s));
    // A bad fragment closes.
    assert!(closed(&world.raw(s, 0x13, &[1]), s));
    // An agent of an other type can not send the market agent commands.
    let other = world.agent(3, 2);
    assert!(closed(&world.raw(other, 3073, &[]), other));
}

#[test]
fn delivery_status_jobs_check_and_call_the_db() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 1);
    macro_rules! case {
        ($req:ident, $ok:ident, $fail:ident, $reason:expr, $status:expr) => {{
            let fail: $fail = only(
                &world.send(
                    s,
                    &$req {
                        tid: 9,
                        delivery_id: 0,
                    },
                ),
                s,
            );
            assert_eq!((fail.tid, fail.fail_reason.0), (9, $reason));
            let ok: $ok = only(
                &world.send(
                    s,
                    &$req {
                        tid: 9,
                        delivery_id: 31,
                    },
                ),
                s,
            );
            assert_eq!(ok.tid, 9);
            assert_eq!(world.store().delivery_status[&31], $status);
            world.store().fail_next = Some(DbError::Return(1));
            let fail: $fail = only(
                &world.send(
                    s,
                    &$req {
                        tid: 9,
                        delivery_id: 31,
                    },
                ),
                s,
            );
            assert_eq!(fail.fail_reason.0, 3);
            assert!(world.raw(s, $req::CMD, &[0; 3]).is_empty());
        }};
    }
    case!(
        MarketDealerUpdateStatusToPawnRemovalFailureReq,
        MarketDealerUpdateStatusToPawnRemovalFailureOk,
        MarketDealerUpdateStatusToPawnRemovalFailureFail,
        93,
        JobStatus::JOBSTATUS_PAWN_REMOVAL_FAILURE
    );
    case!(
        MarketDealerUpdateStatusToPawnRemovalSuccessReq,
        MarketDealerUpdateStatusToPawnRemovalSuccessOk,
        MarketDealerUpdateStatusToPawnRemovalSuccessFail,
        94,
        JobStatus::JOBSTATUS_PAWN_REMOVAL_SUCCESS
    );
    case!(
        MarketDealerUpdateStatusToPostRegistrationFailureReq,
        MarketDealerUpdateStatusToPostRegistrationFailureOk,
        MarketDealerUpdateStatusToPostRegistrationFailureFail,
        95,
        JobStatus::JOBSTATUS_POST_REGISTRATION_FAILURE
    );
    case!(
        MarketDealerUpdateStatusToRetryReadyReq,
        MarketDealerUpdateStatusToRetryReadyOk,
        MarketDealerUpdateStatusToRetryReadyFail,
        97,
        JobStatus::JOBSTATUS_RETRY_READY
    );
}

#[test]
fn post_registration_success_job() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = world.agent(1, 1);
    let req = |delivery_id, receipt_id| MarketDealerUpdateStatusToPostRegistrationSuccessReq {
        tid: 9,
        delivery_id,
        receipt_id,
    };
    for bad in [req(0, 5), req(31, 0)] {
        let fail: MarketDealerUpdateStatusToPostRegistrationSuccessFail = only(&world.send(s, &bad), s);
        assert_eq!(fail.fail_reason.0, 96);
    }
    let ok: MarketDealerUpdateStatusToPostRegistrationSuccessOk = only(&world.send(s, &req(31, 5)), s);
    assert_eq!(ok.tid, 9);
    assert_eq!(
        world.store().delivery_status[&31],
        JobStatus::JOBSTATUS_POST_REGISTRATION_SUCCESS
    );
    world.store().fail_next = Some(DbError::Failed);
    let fail: MarketDealerUpdateStatusToPostRegistrationSuccessFail = only(&world.send(s, &req(31, 5)), s);
    assert_eq!(fail.fail_reason.0, 3);
}

#[test]
fn report_success_job() {
    let mut world = World::new(InMemoryMarketDb {
        deliveries: vec![
            delivery_row(31, JobStatus::JOBSTATUS_REPORTING),
            delivery_row(32, JobStatus::JOBSTATUS_PAWN_REMOVAL_FAILURE),
        ],
        ..InMemoryMarketDb::default()
    });
    let s = world.agent(1, 1);
    let req = |delivery_id| MarketDealerUpdateStatusToReportSuccessReq { tid: 9, delivery_id };
    type Fail = MarketDealerUpdateStatusToReportSuccessFail;
    assert_eq!(only::<Fail>(&world.send(s, &req(0)), s).fail_reason.0, 90);
    assert_eq!(only::<Fail>(&world.send(s, &req(40)), s).fail_reason.0, 91);
    assert_eq!(only::<Fail>(&world.send(s, &req(32)), s).fail_reason.0, 92);
    // A DB error keeps the context and frees it.
    world.store().fail_next = Some(DbError::Failed);
    assert_eq!(only::<Fail>(&world.send(s, &req(31)), s).fail_reason.0, 3);
    assert!(!world.svc().delivery_context_manager.get_context(31).unwrap().busy);
    // The good path removes the context.
    let ok: MarketDealerUpdateStatusToReportSuccessOk = only(&world.send(s, &req(31)), s);
    assert_eq!(ok.tid, 9);
    assert!(world.svc().delivery_context_manager.get_context(31).is_none());
    assert_eq!(
        world.store().delivery_status[&31],
        JobStatus::JOBSTATUS_REPORT_SUCCESS
    );
}

// ---- timers, timeout events, Postman ----

#[test]
fn instant_sale_timeout_makes_a_delivery_and_reports_it() {
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(2, 2, 10)],
        ..InMemoryMarketDb::default()
    });
    let agent = world.agent(1, 1);
    // Not expired: only the timer starts again.
    world.h.advance(9_000);
    assert_eq!(world.timer(TIMEOUT_TIMER).len(), 1);
    world.h.advance(2_000);
    let recs = world.timer(TIMEOUT_TIMER);
    assert_eq!(reports(&recs, agent), 1, "{recs:?}");
    let svc = world.svc();
    assert_eq!(svc.sale_context_manager.context_count(), 0);
    assert_eq!(svc.sale_time_context_manager.context_count(), 0);
    let delivery = svc.delivery_context_manager.get_context(1).unwrap();
    let info = &delivery.delivery_info;
    assert_eq!(info.delivery_reason, 1);
    assert_eq!((info.sale_id, info.pawn_id, info.pawn_service_id), (2, 20, 2));
    assert_eq!(info.pawn_owner.participant_pc_id, SELLER);
    assert_eq!(info.recipient.participant_pc_id, SELLER);
    assert_eq!(info.job_status, JobStatus::JOBSTATUS_REPORTING);
    assert_eq!(delivery.delivery_item_info.item_instance_id, 77);
    assert_eq!(delivery.report_time, START + 11);
    assert!(!delivery.busy);
    assert_eq!(world.store().delivery_status[&1], JobStatus::JOBSTATUS_REPORTING);
    // The delivery timer does not send a REPORTING delivery again.
    assert_eq!(world.timer(DELIVERY_TIMER).len(), 1);
}

#[test]
fn a_delivery_waits_for_the_market_agent() {
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(2, 2, 10)],
        deliveries: vec![delivery_row(31, JobStatus::JOBSTATUS_RETRY_READY)],
        ..InMemoryMarketDb::default()
    });
    world.h.advance(11_000);
    assert_eq!(world.timer(TIMEOUT_TIMER).len(), 1);
    assert_eq!(world.timer(DELIVERY_TIMER).len(), 1);
    let ready = world.svc().delivery_context_manager.get_context(1).unwrap();
    assert_eq!(
        ready.delivery_info.job_status,
        JobStatus::JOBSTATUS_DELIVERY_READY
    );
    let agent = world.agent(1, 1);
    let recs = world.timer(DELIVERY_TIMER);
    assert_eq!(reports(&recs, agent), 2);
    for id in [1, 31] {
        let context = world.svc().delivery_context_manager.get_context(id).unwrap();
        assert_eq!(context.delivery_info.job_status, JobStatus::JOBSTATUS_REPORTING);
    }
    // A DB error of the status update gives a log line only.
    world
        .svc()
        .delivery_context_manager
        .get_context_mut(31)
        .unwrap()
        .delivery_info
        .job_status = JobStatus::JOBSTATUS_DELIVERY_READY;
    world.store().fail_next = Some(DbError::Failed);
    assert_eq!(reports(&world.timer(DELIVERY_TIMER), agent), 1);
    assert!(!world.svc().delivery_context_manager.get_context(31).unwrap().busy);
}

#[test]
fn instant_sale_timeout_db_error_keeps_the_sale() {
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(2, 2, 10)],
        ..InMemoryMarketDb::default()
    });
    world.h.advance(11_000);
    world.store().fail_next = Some(DbError::Return(3));
    assert_eq!(world.timer(TIMEOUT_TIMER).len(), 1);
    let sale = world.svc().sale_context_manager.get_context(2).unwrap();
    assert!(!sale.busy);
    assert_eq!(sale.sale_info.sale_status, SaleStatus::SALESTATUS_SELLING);
    // The next run does the work.
    world.timer(TIMEOUT_TIMER);
    assert_eq!(world.svc().sale_context_manager.context_count(), 0);
}

#[test]
fn timeout_skips_busy_and_bad_contexts() {
    let mut bad_type = sale_row(3, 9, 10);
    bad_type.sale_info.sale_type = 9;
    let mut world = World::new(InMemoryMarketDb {
        sales: vec![sale_row(2, 2, 10), bad_type, sale_row(4, 2, 10)],
        ..InMemoryMarketDb::default()
    });
    world.svc().sale_context_manager.get_context_mut(2).unwrap().busy = true;
    world
        .svc()
        .sale_context_manager
        .get_context_mut(4)
        .unwrap()
        .sale_info
        .sale_status = SaleStatus::SALESTATUS_RESERVING;
    // A time context with no sale context gives a log line only.
    world.svc().sale_time_context_manager.add_context(8, START + 1);
    world.h.advance(11_000);
    assert_eq!(world.timer(TIMEOUT_TIMER).len(), 1);
    assert_eq!(world.svc().sale_context_manager.context_count(), 3);
    assert!(!world.store().calls.contains(&"ExpireSale"));
}

fn auction_store() -> InMemoryMarketDb {
    let mut sale = sale_row(50, 1, 10);
    sale.sale_info.top_bidder = pc(200);
    let relation = |delivery_id, reason, service, owner, recipient, money| DeliveryRelation {
        delivery_id,
        delivery_reason: reason,
        pawn_owner_service_id: service,
        pawn_owner_pc_id: owner,
        recipient_pc_id: recipient,
        money_amount: money,
        ..DeliveryRelation::default()
    };
    let mut store = InMemoryMarketDb {
        sales: vec![sale],
        bids: vec![(50, bid(61, 200, 900)), (50, bid(62, 201, 800))],
        ..InMemoryMarketDb::default()
    };
    store.auction_relations.insert(
        50,
        vec![
            relation(71, 2, 61, 200, SELLER, 900),
            relation(72, 5, 50, SELLER, 200, 0),
            relation(73, 6, 62, 201, 201, 800),
        ],
    );
    store
}

#[test]
fn auction_timeout_with_bids() {
    let mut world = World::new(auction_store());
    let agent = world.agent(1, 1);
    world.h.advance(11_000);
    let recs = world.timer(TIMEOUT_TIMER);
    assert_eq!(reports(&recs, agent), 3, "{recs:?}");
    let svc = world.svc();
    assert_eq!(svc.sale_context_manager.context_count(), 0);
    assert_eq!(svc.sale_time_context_manager.context_count(), 0);
    let to_seller = svc.delivery_context_manager.get_context(71).unwrap();
    assert_eq!(to_seller.delivery_info.recipient.participant_pc_id, SELLER);
    assert_eq!(to_seller.delivery_info.pawn_owner.participant_pc_id, 200);
    assert_eq!(
        (
            to_seller.delivery_info.pawn_id,
            to_seller.delivery_info.pawn_service_id
        ),
        (610, 61)
    );
    assert_eq!(to_seller.delivery_item_info.item_amount, 900);
    let to_winner = svc.delivery_context_manager.get_context(72).unwrap();
    assert_eq!(to_winner.delivery_info.recipient.participant_pc_id, 200);
    assert_eq!(to_winner.delivery_info.pawn_owner.participant_pc_id, SELLER);
    assert_eq!(to_winner.delivery_item_info.item_instance_id, 77);
    let to_loser = svc.delivery_context_manager.get_context(73).unwrap();
    assert_eq!(to_loser.delivery_info.recipient.participant_pc_id, 201);
    assert_eq!(to_loser.delivery_item_info.item_amount, 800);
    assert!(world.store().calls.contains(&"ExpireAuction"));
}

#[test]
fn auction_timeout_with_no_bid_returns_the_item() {
    let mut store = InMemoryMarketDb {
        sales: vec![sale_row(50, 1, 10)],
        ..InMemoryMarketDb::default()
    };
    store.auction_relations.insert(
        50,
        vec![DeliveryRelation {
            delivery_id: 71,
            delivery_reason: 1,
            pawn_owner_service_id: 50,
            pawn_owner_pc_id: SELLER,
            recipient_pc_id: SELLER,
            ..DeliveryRelation::default()
        }],
    );
    let mut world = World::new(store);
    world.h.advance(11_000);
    world.timer(TIMEOUT_TIMER);
    let delivery = world.svc().delivery_context_manager.get_context(71).unwrap();
    assert_eq!(
        delivery.delivery_info.job_status,
        JobStatus::JOBSTATUS_DELIVERY_READY
    );
    assert_eq!(delivery.delivery_item_info.item_instance_id, 77);
}

#[test]
fn auction_timeout_count_mismatch_and_db_error() {
    let mut store = auction_store();
    store.auction_relations.get_mut(&50).unwrap().pop();
    let mut world = World::new(store);
    world.h.advance(11_000);
    world.store().fail_next = Some(DbError::Failed);
    world.timer(TIMEOUT_TIMER);
    let sale = world.svc().sale_context_manager.get_context(50).unwrap();
    assert_eq!(sale.sale_info.sale_status, SaleStatus::SALESTATUS_SELLING);
    assert!(!sale.busy);
    world.timer(TIMEOUT_TIMER);
    // PARITY: the count is not the same: the sale stays, with the status SOLDOUT.
    let sale = world.svc().sale_context_manager.get_context(50).unwrap();
    assert_eq!(sale.sale_info.sale_status, SaleStatus::SALESTATUS_SOLDOUT);
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
    // A sale that is not SELLING gets no second event.
    world.timer(TIMEOUT_TIMER);
    assert_eq!(
        world
            .store()
            .calls
            .iter()
            .filter(|name| **name == "ExpireAuction")
            .count(),
        2
    );
}

#[test]
fn auction_timeout_skips_bad_relations() {
    let mut store = auction_store();
    {
        let relations = store.auction_relations.get_mut(&50).unwrap();
        relations[0].recipient_pc_id = 999; // SALE_SUCCESS to a wrong recipient.
        relations[1].recipient_pc_id = 201; // BID_WINNER is not the top bidder.
        relations[2].money_amount = 1; // BID_LOSER with a wrong price.
    }
    let mut world = World::new(store);
    world.h.advance(11_000);
    world.timer(TIMEOUT_TIMER);
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
    assert_eq!(world.svc().sale_context_manager.context_count(), 0);

    let mut store = auction_store();
    {
        let relations = store.auction_relations.get_mut(&50).unwrap();
        relations[0].pawn_owner_pc_id = 999; // No bid context.
        relations[1].delivery_reason = 3; // Not a reason of an auction.
        relations[2].delivery_reason = 1; // SALE_TIMEOUT with a wrong owner.
    }
    let mut world = World::new(store);
    world.h.advance(11_000);
    world.timer(TIMEOUT_TIMER);
    assert_eq!(world.svc().delivery_context_manager.context_count(), 0);
}

// ---- shards ----

fn remote(n: u32) -> SessionId {
    SessionId::new(ShardId(1), n, 1).unwrap()
}

#[test]
fn an_other_shard_forwards_to_the_home_shard() {
    let shard = ShardInfo {
        id: ShardId(1),
        count: 2,
    };
    let mut h = H::with_shard(&config(), shard);
    assert!(h.feed(Event::Start).is_empty());
    let s = remote(3);
    let home = Address::Shard(HOME_SHARD);
    let recs = h.feed(Event::Accepted {
        session: s,
        listener: MANAGER_PORT_ID,
        peer: peer(),
    });
    assert_eq!(
        recs,
        vec![Recorded::Post {
            to: home,
            msg: Msg::Accepted {
                session: s,
                listener: MANAGER_PORT_ID
            }
        }]
    );
    let recs = h.packet(s, 7, &[1, 2]);
    assert_eq!(
        recs,
        vec![Recorded::Post {
            to: home,
            msg: Msg::Packet {
                session: s,
                cmd: 7,
                body: vec![1, 2].into()
            }
        }]
    );
    let recs = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    });
    assert_eq!(
        recs,
        vec![Recorded::Post {
            to: home,
            msg: Msg::Closed { session: s }
        }]
    );
    // The answers of the home shard.
    let from = Origin::Shard(HOME_SHARD);
    let msg = Msg::Deliver {
        session: s,
        cmd: 2,
        body: vec![9].into(),
    };
    assert_eq!(
        h.feed(Event::Message { from, msg }),
        vec![Recorded::Send {
            session: s,
            cmd: 2,
            body: vec![9]
        }]
    );
    let msg = Msg::CloseSession { session: s };
    assert_eq!(
        h.feed(Event::Message { from, msg }),
        vec![Recorded::Close {
            session: s,
            mode: CloseMode::Graceful
        }]
    );
    // A message for an other shard gives a log line only.
    let msg = Msg::Closed { session: s };
    assert!(h.feed(Event::Message { from, msg }).is_empty());
    assert!(h.feed(Event::Timer { token: TIMEOUT_TIMER }).len() <= 1);
}

#[test]
fn the_home_shard_serves_a_session_of_an_other_shard() {
    let mut world = World::new(InMemoryMarketDb::default());
    let s = remote(3);
    let from = Origin::Shard(ShardId(1));
    let to = Address::Shard(ShardId(1));
    let msg = Msg::Accepted {
        session: s,
        listener: MANAGER_PORT_ID,
    };
    assert!(world.h.feed(Event::Message { from, msg }).is_empty());
    let msg = Msg::Packet {
        session: s,
        cmd: MarketManagerHelloReq::CMD,
        body: body(&manager_hello()).into(),
    };
    assert_eq!(
        world.h.feed(Event::Message { from, msg }),
        vec![Recorded::Post {
            to,
            msg: Msg::Deliver {
                session: s,
                cmd: MarketManagerHelloOk::CMD,
                body: Box::default()
            }
        }]
    );
    let msg = Msg::Packet {
        session: s,
        cmd: 99,
        body: Box::default(),
    };
    assert_eq!(
        world.h.feed(Event::Message { from, msg }),
        vec![Recorded::Post {
            to,
            msg: Msg::CloseSession { session: s }
        }]
    );
    let msg = Msg::Closed { session: s };
    assert!(world.h.feed(Event::Message { from, msg }).is_empty());
    assert!(world.svc().sessions.is_empty());
    // A job result from a shard is not valid.
    let msg = Msg::CloseSession { session: s };
    assert!(world.h.feed(Event::Message { from, msg }).is_empty());
}

// ---- agent port: job groups ----

mod bid;
mod sale;
