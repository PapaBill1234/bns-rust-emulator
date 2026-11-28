//! The tests of card ld-world: the post office channel, its session handler and its packet handlers. The helpers
//! are in `tests` and `tests_np`.

use contract::service::{CloseReason, Origin};
use contract::testing::{Recorded, session};
use contract::{Address, CloseMode, Command, Event, LinkId, SessionId, ShardId, ShardInfo, WStr};
use proto::FragmentPacket;
use proto::post_office::{
    PostOfficeAttachedItemInfo, PostOfficeFailReason, PostOfficeHelloFail, PostOfficeHelloOk,
    PostOfficeHelloReq, PostOfficeRegisterPostFail, PostOfficeRegisterPostOk, PostOfficeRegisterPostReq,
};

use crate::lobby_job::{TaskParam, shard_key};
use crate::post_office_channel::{
    POST_OFFICE_START_TIMER, PostOfficeAck, PostOfficeChannel, TASK_REGISTER_POST_FAIL, TASK_REGISTER_POST_OK,
};
use crate::tests::{H, Rec, config, daemon, feed_packet, fragment, send};
use crate::tests_np::{two_shards, waiting_job};
use crate::transaction_channel::LobbyJobTransaction;
use crate::{Config, LobbyDaemon, Msg};

const WORLD_ID: i16 = 7;
/// The link of the channel in `tests::config`.
const POST_OFFICE_LINK: LinkId = LinkId(2);

fn po() -> SessionId {
    session(12)
}

fn po_config() -> Config {
    let mut c = config();
    c.enable_auction_escrow_service = true;
    c.world_id = WORLD_ID;
    c
}

fn connect(h: &mut H) -> Vec<Rec> {
    h.feed(Event::Connected {
        session: po(),
        link: POST_OFFICE_LINK,
        first: true,
    })
}

/// A daemon with a connected post office channel that did its hello.
fn po_daemon() -> H {
    let mut h = daemon(&po_config());
    connect(&mut h);
    assert!(feed_packet(&mut h, po(), &PostOfficeHelloOk {}).is_empty());
    h
}

fn channel(h: &H) -> &PostOfficeChannel {
    h.service.postoffice.as_ref().unwrap_or_else(|| unreachable!())
}

fn tran_count(h: &H) -> usize {
    channel(h).tran.mgr.as_ref().map_or(0, |m| m.len())
}

fn tran(jobid: u64) -> LobbyJobTransaction {
    LobbyJobTransaction {
        jobid,
        state: 1,
        task: 2,
        ..LobbyJobTransaction::EMPTY
    }
}

fn w(b: &[u8]) -> WStr<'_> {
    WStr::from_bytes(b).unwrap_or_else(|| unreachable!())
}

fn close(s: SessionId) -> Rec {
    Recorded::Close {
        session: s,
        mode: CloseMode::Abort,
    }
}

// ---- LobbyDaemon start and the start timer ----

#[test]
fn on_start_post_office_off_makes_no_channel() {
    let mut h = daemon(&config());
    assert!(h.service.postoffice.is_none());
    // The link is not the post office link when the channel does not exist.
    assert!(!connect(&mut h).contains(&send(po(), &PostOfficeHelloReq::default_hello())));
}

#[test]
fn on_start_post_office_other_shard_makes_no_channel() {
    let mut h = H::with_shard(
        &po_config(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    assert!(!h.feed(Event::Start).contains(&Recorded::Connect {
        link: POST_OFFICE_LINK
    }));
    assert!(h.service.postoffice.is_none());
}

#[test]
fn on_start_post_office_connects_and_waits() {
    let mut h = H::with_shard(
        &po_config(),
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    let rec = h.feed(Event::Start);
    assert!(rec.contains(&Recorded::Connect {
        link: POST_OFFICE_LINK
    }));
    assert!(
        rec.iter()
            .any(|r| matches!(r, Recorded::SetTimer { token, .. } if *token == POST_OFFICE_START_TIMER))
    );
    assert!(channel(&h).start_wait);
    assert_eq!(channel(&h).tran.tran_lifetime, 30_000);
    assert_eq!(
        channel(&h).daemon_invalid_info_key,
        "[post-office], post-office disconnected 1(link:2)"
    );
}

#[test]
fn start_timer_with_no_hello_shuts_down() {
    let mut h = daemon(&po_config());
    h.advance(5_000);
    assert_eq!(
        h.feed(Event::Timer {
            token: POST_OFFICE_START_TIMER
        }),
        vec![Recorded::Shutdown]
    );
}

#[test]
fn start_timer_after_hello_does_nothing() {
    let mut h = po_daemon();
    assert!(!channel(&h).start_wait);
    h.advance(5_000);
    assert!(
        h.feed(Event::Timer {
            token: POST_OFFICE_START_TIMER
        })
        .is_empty()
    );
}

// ---- PostOfficeSessionHandler ----

trait DefaultHello {
    fn default_hello() -> Self;
}

impl DefaultHello for PostOfficeHelloReq {
    fn default_hello() -> Self {
        Self {
            postoffice_packet_version: 15,
            postoffice_agent_packet_version: 0,
            economy_common_packet_version: 10,
            agent_wid: WORLD_ID,
            connection_type: 0,
        }
    }
}

#[test]
fn on_connect_sends_hello_req() {
    let mut h = daemon(&po_config());
    assert_eq!(
        connect(&mut h),
        vec![send(po(), &PostOfficeHelloReq::default_hello())]
    );
    assert!(channel(&h).channel.is_connected());
    assert!(h.service.is_post_office_session(po()));
}

#[test]
fn on_connect_failed_keeps_channel() {
    let mut h = daemon(&po_config());
    assert!(
        h.feed(Event::ConnectFailed {
            link: POST_OFFICE_LINK
        })
        .is_empty()
    );
    assert!(!channel(&h).channel.is_connected());
}

#[test]
fn on_close_drops_session() {
    let mut h = po_daemon();
    assert!(
        h.feed(Event::Closed {
            session: po(),
            reason: CloseReason::Remote
        })
        .is_empty()
    );
    assert!(!channel(&h).channel.is_connected());
    assert!(!h.service.is_post_office_session(po()));
    // A second close of the session is not for the channel.
    assert!(!h.service.post_office_session_handler_on_close(po()));
}

#[test]
fn on_accept_refuses() {
    let peer = "127.0.0.1:9".parse().unwrap_or_else(|_| unreachable!());
    assert!(!LobbyDaemon::post_office_session_handler_on_accept(po(), peer));
}

#[test]
fn packet_handler_invalid_command_closes_session() {
    for cmd in [0, 7, 0x40] {
        let mut h = po_daemon();
        assert_eq!(h.packet(po(), cmd, &[]), vec![close(po())]);
    }
}

#[test]
fn packet_handler_handler_not_exists_closes_session() {
    // Commands 1 (the hello request) and 4 (the register post request) have no handler.
    for cmd in [1, 4] {
        let mut h = po_daemon();
        assert_eq!(h.packet(po(), cmd, &[]), vec![close(po())]);
    }
}

#[test]
fn hello_ok_ends_the_start_wait() {
    let mut h = daemon(&po_config());
    connect(&mut h);
    assert!(channel(&h).start_wait);
    assert!(feed_packet(&mut h, po(), &PostOfficeHelloOk {}).is_empty());
    assert!(!channel(&h).start_wait);
}

#[test]
fn hello_fail_keeps_the_start_wait() {
    let mut h = daemon(&po_config());
    connect(&mut h);
    let fail = PostOfficeHelloFail {
        fail_reason: PostOfficeFailReason(4),
    };
    assert!(feed_packet(&mut h, po(), &fail).is_empty());
    assert!(channel(&h).start_wait);
    // A decompose fail closes the session.
    assert_eq!(h.packet(po(), PostOfficeHelloFail::CMD, &[]), vec![close(po())]);
}

#[test]
fn register_post_decompose_fail_keeps_session() {
    for cmd in [PostOfficeRegisterPostOk::CMD, PostOfficeRegisterPostFail::CMD] {
        let mut h = po_daemon();
        assert!(h.packet(po(), cmd, &[1, 2]).is_empty());
    }
}

#[test]
fn register_post_with_no_job_keeps_session() {
    let mut h = po_daemon();
    let ok = PostOfficeRegisterPostOk { tid: 5, post_id: 6 };
    assert!(feed_packet(&mut h, po(), &ok).is_empty());
    let fail = PostOfficeRegisterPostFail {
        tid: 5,
        post_id: 6,
        fail_reason: PostOfficeFailReason(3),
    };
    assert!(feed_packet(&mut h, po(), &fail).is_empty());
}

#[test]
fn register_post_ok_goes_to_the_waiting_job() {
    let mut h = po_daemon();
    let jobid = waiting_job(&mut h);
    let waiting = h.service.waiting_jobs();
    let ok = PostOfficeRegisterPostOk {
        tid: jobid.cast_signed(),
        post_id: 6,
    };
    let _ = feed_packet(&mut h, po(), &ok);
    // The kick job does not know task 171: it ends.
    assert_eq!(h.service.waiting_jobs(), waiting - 1);
}

#[test]
fn register_post_goes_to_the_owner_shard() {
    let mut h0 = two_shards(&po_config());
    connect(&mut h0);
    let tid = shard_key(ShardId(1), 9);
    let ch = h0.service.postoffice.as_mut().unwrap_or_else(|| unreachable!());
    assert!(ch.tran.mgr.as_mut().is_some_and(|m| m.add(tran(tid))));
    assert_eq!(tran_count(&h0), 1);
    let fail = PostOfficeRegisterPostFail {
        tid: tid.cast_signed(),
        post_id: 6,
        fail_reason: PostOfficeFailReason(0xFFFE),
    };
    let expect = Msg::PostOfficeExecute {
        tid,
        task: TASK_REGISTER_POST_FAIL,
        ack: PostOfficeAck::RegisterPostFail {
            receipt_id: 6,
            reason: -2,
        },
    };
    assert_eq!(
        feed_packet(&mut h0, po(), &fail),
        vec![Recorded::Post {
            to: Address::Shard(ShardId(1)),
            msg: expect.clone()
        }]
    );
    // Shard 0 removes the transaction.
    assert_eq!(tran_count(&h0), 0);

    // Shard 1 has no such job: only a log.
    let mut h1 = H::with_shard(
        &po_config(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    let _ = h1.feed(Event::Start);
    assert!(
        h1.feed(Event::Message {
            from: Origin::Shard(ShardId(0)),
            msg: expect,
        })
        .is_empty()
    );
}

#[test]
fn ack_param_views() {
    assert_eq!(
        PostOfficeAck::RegisterPostOk(7).param(),
        TaskParam::RegisterPostOk(7)
    );
    assert_eq!(
        PostOfficeAck::RegisterPostFail {
            receipt_id: 7,
            reason: -1
        }
        .param(),
        TaskParam::RegisterPostFail {
            receipt_id: 7,
            reason: -1
        }
    );
    assert_eq!(TASK_REGISTER_POST_OK, 171);
}

// ---- PostOfficeChannel::SendRegisterPostReq (0x63cb0) ----

fn head() -> PostOfficeRegisterPostReq<'static> {
    PostOfficeRegisterPostReq {
        tid: 0,
        invoice_id: 0x11,
        post_type: 2,
        delivery_reason: 3,
        post_hint: 4,
        reserved_hint: [5; 16],
        sender_service_type: 6,
        sender_wid: WORLD_ID,
        sender_pc_id: 8,
        sender_account_id: [9; 16],
        sender_world_name: w(b"w\0"),
        sender_name: w(b"s\0"),
        recipient_wid: 10,
        recipient_pc_id: 11,
        recipient_name: w(b"r\0"),
        post_title: w(b"t\0"),
        post_message: w(b"m\0"),
    }
}

fn item(n: u8) -> PostOfficeAttachedItemInfo<'static> {
    PostOfficeAttachedItemInfo {
        item_type: n,
        item_category: 1,
        item_instance_id: 2,
        item_data_id: 3,
        item_level: 4,
        item_amount: 5,
        item_xml_data: w(b"x\0"),
    }
}

#[test]
fn send_register_post_req_adds_transaction_and_sends() {
    let mut h = po_daemon();
    let items = [item(1), item(2)];
    let (ok, rec) = h.with_cx(|d, cx| {
        let ch = d.postoffice.as_mut().unwrap_or_else(|| unreachable!());
        ch.send_register_post_req(cx, tran(5), &head(), &items)
    });
    assert!(ok);
    // The C++ writes `deliveryReason` (3) in the first byte slot and `postType` (2) in the second.
    let mut fp = FragmentPacket::new(PostOfficeRegisterPostReq::CMD);
    fp.compose(&PostOfficeRegisterPostReq {
        tid: 5,
        post_type: 3,
        delivery_reason: 2,
        ..head()
    })
    .unwrap_or_else(|_| unreachable!());
    fp.start_repeat().unwrap_or_else(|_| unreachable!());
    for i in &items {
        fp.compose(i).unwrap_or_else(|_| unreachable!());
        fp.inc_repeat_count().unwrap_or_else(|_| unreachable!());
    }
    fp.pop_repeat_count().unwrap_or_else(|_| unreachable!());
    assert_eq!(rec, fragment(po(), &mut fp));
    assert_eq!(tran_count(&h), 1);
}

#[test]
fn send_register_post_req_no_manager_fails() {
    let mut h = daemon(&config());
    let mut ch = PostOfficeChannel::default();
    let (ok, rec) = h.with_cx(|_, cx| ch.send_register_post_req(cx, tran(5), &head(), &[]));
    assert!(!ok);
    assert_eq!(rec, vec![]);
}

#[test]
fn send_register_post_req_send_fail_removes_transaction() {
    let mut h = daemon(&config());
    let mut ch = PostOfficeChannel::default();
    assert!(ch.tran.initialize_transaction_channel(30_000));
    // No session: the send fails.
    let (ok, rec) = h.with_cx(|_, cx| ch.send_register_post_req(cx, tran(5), &head(), &[item(1)]));
    assert!(!ok);
    assert_eq!(rec, vec![]);
    assert_eq!(ch.tran.mgr.as_ref().map_or(99, |m| m.len()), 0);
}
