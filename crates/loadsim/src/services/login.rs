//! The login-like service: state for each session, timers, and a cross-shard post.
//!
//! It is not a C++ daemon. It has the same load shape as a lobby core:
//!
//! ```text
//! client            shard of the session         shard of the account
//!   |-- LOGIN_REQ ------>|                               |
//!   |                    |-- Post Register ------------->|  directory.insert
//!   |                    |<------------- Post Registered-|
//!   |<-- LOGIN_OK -------|
//!   |-- PING ----------->|   (each `ping_ms`)
//!   |<-- PONG -----------|
//! ```
//!
//! Timers: a login timeout for each new session, and an idle check for each
//! session that is logged in.

use std::collections::HashMap;

use contract::{
    Address, CloseMode, CloseReason, Cx, Event, Millis, Service, SessionId, ShardInfo, TimerToken,
};

use crate::script::{ClientCx, ClientScript};

// LIFT: the command ids of the login-like protocol. Not C++ packets.
/// Client to service: `account: u64`, `name: wstr`.
pub const LOGIN_REQ: u16 = 0x0101;
/// Service to client: `account: u64`, `online: u32`.
pub const LOGIN_OK: u16 = 0x0102;
/// Client to service: `seq: u32`.
pub const PING: u16 = 0x0103;
/// Service to client: `seq: u32`, `now: u64`.
pub const PONG: u16 = 0x0104;

// LIFT: timer kinds, in bits 63..56 of the token (STYLE.md timer token layout).
const TIMER_LOGIN_TIMEOUT: u64 = 1;
const TIMER_IDLE: u64 = 2;
/// Generation and slot of a session id. The shard bits are not needed: a timer stays in its shard.
const SESSION_BITS: u64 = 0x0000_FFFF_FFFF_FFFF;

const fn timer(kind: u64, session: SessionId) -> TimerToken {
    TimerToken((kind << 56) | (session.raw() & SESSION_BITS))
}

/// The config of [`Login`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoginConfig {
    /// A session that is not logged in after this time is closed.
    pub login_timeout_ms: u64,
    /// A session with no packet for this time is closed.
    pub idle_ms: u64,
}

impl Default for LoginConfig {
    fn default() -> Self {
        Self {
            login_timeout_ms: 5_000,
            idle_ms: 10_000,
        }
    }
}

/// The messages between shards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// To the shard of the account: the account logs in on `session`.
    Register {
        /// The account.
        account: u64,
        /// The session of the account.
        session: SessionId,
    },
    /// To the shard of the session: the directory has the account.
    Registered {
        /// The account.
        account: u64,
        /// The session of the account.
        session: SessionId,
        /// The accounts in the directory of the sender.
        online: u32,
    },
    /// To the shard of the account: the session of the account closed.
    Unregister {
        /// The account.
        account: u64,
        /// The session that closed.
        session: SessionId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    New,
    Pending,
    In,
}

#[derive(Clone, Copy, Debug)]
struct Sess {
    session: SessionId,
    phase: Phase,
    account: u64,
    last_seen: Millis,
}

/// The login-like service.
#[derive(Debug)]
pub struct Login {
    config: LoginConfig,
    shard: ShardInfo,
    /// The sessions of this shard. The index is the slot of the session id.
    sessions: Vec<Option<Sess>>,
    /// The accounts that this shard owns, with the session of each.
    directory: HashMap<u64, SessionId>,
}

type LoginCx<'a> = Cx<'a, Msg, ()>;

impl Login {
    fn get(&mut self, session: SessionId) -> Option<&mut Sess> {
        let s = self.sessions.get_mut(session.slot() as usize)?.as_mut()?;
        (s.session == session).then_some(s)
    }

    /// The session id of a timer token.
    fn timer_session(&self, token: TimerToken) -> Option<SessionId> {
        SessionId::from_raw((u64::from(self.shard.id.0) << 48) | (token.0 & SESSION_BITS))
    }

    fn on_packet(&mut self, cx: &mut LoginCx<'_>, session: SessionId, frame: contract::Frame<'_>) {
        let owner = self.shard;
        let Some(sess) = self.get(session) else { return };
        let mut r = frame.reader();
        match (frame.cmd, sess.phase) {
            (LOGIN_REQ, Phase::New) => {
                // Bad data from a peer closes the session. It never panics.
                let (Ok(account), Ok(_name)) = (r.u64(), r.wstr_max(32)) else {
                    cx.close(session, CloseMode::Abort);
                    return;
                };
                sess.phase = Phase::Pending;
                sess.account = account;
                cx.post(
                    Address::Shard(owner.owner_of(account)),
                    Msg::Register { account, session },
                );
            }
            (PING, Phase::In) => {
                let Ok(seq) = r.u32() else {
                    cx.close(session, CloseMode::Abort);
                    return;
                };
                sess.last_seen = cx.now;
                let now = cx.now.0;
                let _ = cx
                    .out
                    .send_with(session, PONG, |w| w.u32(seq)?.u64(now).map(|_| ()));
            }
            _ => cx.close(session, CloseMode::Abort),
        }
    }

    fn on_message(&mut self, cx: &mut LoginCx<'_>, msg: Msg) {
        match msg {
            Msg::Register { account, session } => {
                self.directory.insert(account, session);
                let online = u32::try_from(self.directory.len()).unwrap_or(u32::MAX);
                cx.post(
                    Address::SessionOwner(session),
                    Msg::Registered {
                        account,
                        session,
                        online,
                    },
                );
            }
            Msg::Registered {
                account,
                session,
                online,
            } => {
                let (idle_ms, owner) = (self.config.idle_ms, self.shard.owner_of(account));
                match self.get(session) {
                    Some(sess) if sess.phase == Phase::Pending => {
                        sess.phase = Phase::In;
                        sess.last_seen = cx.now;
                        cx.out.cancel_timer(timer(TIMER_LOGIN_TIMEOUT, session));
                        cx.set_timer_in(timer(TIMER_IDLE, session), idle_ms);
                        let _ = cx
                            .out
                            .send_with(session, LOGIN_OK, |w| w.u64(account)?.u32(online).map(|_| ()));
                    }
                    // The session closed while the post was on its way.
                    _ => cx.post(Address::Shard(owner), Msg::Unregister { account, session }),
                }
            }
            Msg::Unregister { account, session } => {
                if self.directory.get(&account) == Some(&session) {
                    self.directory.remove(&account);
                }
            }
        }
    }

    fn on_timer(&mut self, cx: &mut LoginCx<'_>, token: TimerToken) {
        let idle_ms = self.config.idle_ms;
        let Some(session) = self.timer_session(token) else {
            return;
        };
        let Some(sess) = self.get(session) else { return };
        match token.0 >> 56 {
            TIMER_LOGIN_TIMEOUT if sess.phase != Phase::In => cx.close(session, CloseMode::Graceful),
            TIMER_IDLE if cx.now.since(sess.last_seen) >= idle_ms => cx.close(session, CloseMode::Graceful),
            TIMER_IDLE => cx.out.set_timer(token, sess.last_seen + idle_ms),
            _ => {}
        }
    }

    fn on_closed(&mut self, cx: &mut LoginCx<'_>, session: SessionId) {
        let Some(sess) = self.get(session).copied() else {
            return;
        };
        if let Some(slot) = self.sessions.get_mut(session.slot() as usize) {
            *slot = None;
        }
        cx.out.cancel_timer(timer(TIMER_LOGIN_TIMEOUT, session));
        cx.out.cancel_timer(timer(TIMER_IDLE, session));
        if sess.phase != Phase::New {
            let account = sess.account;
            cx.post(
                Address::Shard(self.shard.owner_of(account)),
                Msg::Unregister { account, session },
            );
        }
    }
}

impl Service for Login {
    type Config = LoginConfig;
    type Msg = Msg;
    type Job = ();

    fn new(config: &LoginConfig, shard: ShardInfo) -> Self {
        Self {
            config: *config,
            shard,
            sessions: Vec::new(),
            directory: HashMap::new(),
        }
    }

    fn handle(&mut self, cx: &mut Cx<'_, Msg, ()>, event: Event<'_, Msg>) {
        match event {
            Event::Accepted { session, .. } => {
                let slot = session.slot() as usize;
                if slot >= self.sessions.len() {
                    self.sessions.resize(slot + 1, None);
                }
                if let Some(s) = self.sessions.get_mut(slot) {
                    *s = Some(Sess {
                        session,
                        phase: Phase::New,
                        account: 0,
                        last_seen: cx.now,
                    });
                }
                cx.set_timer_in(timer(TIMER_LOGIN_TIMEOUT, session), self.config.login_timeout_ms);
            }
            Event::Packet { session, frame } => self.on_packet(cx, session, frame),
            Event::Message { msg, .. } => self.on_message(cx, msg),
            Event::Timer { token } => self.on_timer(cx, token),
            Event::Closed { session, .. } => self.on_closed(cx, session),
            Event::Start | Event::Stop | Event::Connected { .. } | Event::ConnectFailed { .. } => {}
        }
    }
}

/// A client that logs in and then sends a ping at each `ping_ms`.
#[derive(Clone, Copy, Debug)]
pub struct LoginScript {
    /// The time between two pings, in milliseconds.
    pub ping_ms: u64,
    /// Of 1000 pings, this many are replaced by a close and a new connect.
    pub churn_per_mille: u64,
    /// The wait before the new connect, in milliseconds.
    pub reconnect_ms: u64,
}

impl Default for LoginScript {
    fn default() -> Self {
        Self {
            ping_ms: 3_000,
            churn_per_mille: 0,
            reconnect_ms: 1_000,
        }
    }
}

/// The data of one login client.
#[derive(Clone, Copy, Debug, Default)]
pub struct LoginState {
    logged_in: bool,
    seq: u32,
    waits_for_pong: bool,
}

impl ClientScript for LoginScript {
    type State = LoginState;

    fn on_open(&self, _state: &mut LoginState, cx: &mut ClientCx<'_>) {
        let (account, index) = (cx.index + 1, cx.index);
        cx.send(LOGIN_REQ, |w| {
            w.u64(account)?.wstr_from_str(&format!("user{index}")).map(|_| ())
        });
    }

    fn on_reply(&self, state: &mut LoginState, cx: &mut ClientCx<'_>, cmd: u16, body: &[u8]) {
        let mut r = contract::Reader::new(body);
        match cmd {
            LOGIN_OK if !state.logged_in && r.u64() == Ok(cx.index + 1) => {
                state.logged_in = true;
                // A random first wait spreads the pings of all clients over the period.
                let first = 1 + cx.rand_below(self.ping_ms);
                cx.wake_in(first);
            }
            PONG if state.waits_for_pong && r.u32() == Ok(state.seq) => state.waits_for_pong = false,
            _ => cx.fail(),
        }
    }

    fn on_wake(&self, state: &mut LoginState, cx: &mut ClientCx<'_>) {
        if state.waits_for_pong {
            cx.fail();
        }
        if cx.rand_below(1000) < self.churn_per_mille {
            cx.close();
            cx.reconnect_in(self.reconnect_ms);
            return;
        }
        state.seq = state.seq.wrapping_add(1);
        state.waits_for_pong = true;
        let seq = state.seq;
        cx.send(PING, |w| w.u32(seq).map(|_| ()));
        cx.wake_in(self.ping_ms);
    }

    fn on_closed(&self, _state: &mut LoginState, cx: &mut ClientCx<'_>, _reason: CloseReason) {
        // This script does all that the service wants, so a close by the service is a failure.
        cx.fail();
        cx.reconnect_in(self.reconnect_ms);
    }

    fn is_ready(&self, state: &LoginState) -> bool {
        state.logged_in
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::ListenerId;
    use contract::testing::{Harness, Recorded, session};

    type Out = Vec<Recorded<Msg, ()>>;

    fn accept(h: &mut Harness<Login>, n: u32) -> Out {
        h.feed(Event::Accepted {
            session: session(n),
            listener: ListenerId(1),
            peer: "10.0.0.1:1".parse().unwrap(),
        })
    }

    fn login_body(account: u64) -> Vec<u8> {
        let mut buf = Vec::new();
        contract::Writer::new(&mut buf, 64)
            .u64(account)
            .unwrap()
            .wstr_from_str("u")
            .unwrap();
        buf
    }

    /// Does the full login of `session(n)` on one shard. Returns the last output.
    fn login(h: &mut Harness<Login>, n: u32, account: u64) -> Out {
        accept(h, n);
        let out = h.packet(session(n), LOGIN_REQ, &login_body(account));
        let [Recorded::Post { msg, .. }] = out.as_slice() else {
            panic!("{out:?}")
        };
        let out = h.feed(Event::Message {
            from: contract::Origin::Shard(contract::ShardId(0)),
            msg: *msg,
        });
        let [Recorded::Post { msg, .. }] = out.as_slice() else {
            panic!("{out:?}")
        };
        h.feed(Event::Message {
            from: contract::Origin::Shard(contract::ShardId(0)),
            msg: *msg,
        })
    }

    #[test]
    fn accepted_sets_the_login_timeout() {
        let mut h = Harness::<Login>::new(&LoginConfig::default());
        let out = accept(&mut h, 4);
        assert_eq!(
            out,
            vec![Recorded::SetTimer {
                token: timer(TIMER_LOGIN_TIMEOUT, session(4)),
                at: Millis(5_000)
            }]
        );
        h.advance(5_000);
        let out = h.feed(Event::Timer {
            token: timer(TIMER_LOGIN_TIMEOUT, session(4)),
        });
        assert_eq!(
            out,
            vec![Recorded::Close {
                session: session(4),
                mode: CloseMode::Graceful
            }]
        );
    }

    #[test]
    fn login_posts_to_the_account_owner_and_answers() {
        let mut h = Harness::<Login>::new(&LoginConfig::default());
        let out = login(&mut h, 2, 77);
        assert_eq!(out.len(), 3, "{out:?}");
        assert!(matches!(out[0], Recorded::CancelTimer { .. }));
        assert!(matches!(
            out[1],
            Recorded::SetTimer {
                at: Millis(10_000),
                ..
            }
        ));
        let mut body = 77u64.to_le_bytes().to_vec();
        body.extend_from_slice(&1u32.to_le_bytes());
        assert_eq!(
            out[2],
            Recorded::Send {
                session: session(2),
                cmd: LOGIN_OK,
                body
            }
        );
    }

    #[test]
    fn ping_gets_a_pong_and_moves_the_idle_time() {
        let mut h = Harness::<Login>::new(&LoginConfig::default());
        login(&mut h, 2, 77);
        h.advance(9_000);
        let out = h.packet(session(2), PING, &5u32.to_le_bytes());
        let mut body = 5u32.to_le_bytes().to_vec();
        body.extend_from_slice(&9_000u64.to_le_bytes());
        assert_eq!(
            out,
            vec![Recorded::Send {
                session: session(2),
                cmd: PONG,
                body
            }]
        );
        // The idle timer of time 10 000 sets itself again: the ping was at 9 000.
        h.advance(1_000);
        let token = timer(TIMER_IDLE, session(2));
        assert_eq!(
            h.feed(Event::Timer { token }),
            vec![Recorded::SetTimer {
                token,
                at: Millis(19_000)
            }]
        );
        h.advance(9_000);
        assert_eq!(
            h.feed(Event::Timer { token }),
            vec![Recorded::Close {
                session: session(2),
                mode: CloseMode::Graceful
            }]
        );
    }

    #[test]
    fn bad_packets_close_the_session_and_do_not_panic() {
        let mut h = Harness::<Login>::new(&LoginConfig::default());
        let abort = |n| {
            vec![Recorded::Close {
                session: session(n),
                mode: CloseMode::Abort,
            }]
        };
        accept(&mut h, 1);
        assert_eq!(h.packet(session(1), LOGIN_REQ, &[1, 2, 3]), abort(1)); // Short body.
        accept(&mut h, 2);
        assert_eq!(h.packet(session(2), PING, &[0; 4]), abort(2)); // Ping before login.
        accept(&mut h, 3);
        assert_eq!(h.packet(session(3), 0xFFFF, &[]), abort(3)); // Unknown command.
        login(&mut h, 4, 9);
        assert_eq!(h.packet(session(4), PING, &[]), abort(4)); // Short ping.
        assert!(h.packet(session(99), PING, &[]).is_empty()); // Unknown session.
        assert!(
            h.feed(Event::Timer {
                token: TimerToken(u64::MAX)
            })
            .is_empty()
        );
        assert!(h.feed(Event::Timer { token: TimerToken(0) }).is_empty());
    }

    #[test]
    fn closed_removes_the_account_from_the_directory() {
        let mut h = Harness::<Login>::new(&LoginConfig::default());
        login(&mut h, 2, 77);
        let out = h.feed(Event::Closed {
            session: session(2),
            reason: CloseReason::Remote,
        });
        let [
            Recorded::CancelTimer { .. },
            Recorded::CancelTimer { .. },
            Recorded::Post { msg, .. },
        ] = out.as_slice()
        else {
            panic!("{out:?}")
        };
        assert_eq!(
            *msg,
            Msg::Unregister {
                account: 77,
                session: session(2)
            }
        );
        // A late `Registered` for a closed session gives an `Unregister`.
        let out = h.feed(Event::Message {
            from: contract::Origin::Shard(contract::ShardId(0)),
            msg: Msg::Registered {
                account: 5,
                session: session(8),
                online: 1,
            },
        });
        assert!(matches!(
            out.as_slice(),
            [Recorded::Post {
                msg: Msg::Unregister { account: 5, .. },
                ..
            }]
        ));
    }
}
