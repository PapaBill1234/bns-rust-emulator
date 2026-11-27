//! Harness tests of the service: each handler branch, the login flow with a
//! fake LobbyD session and the relay between 2 shards.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.

use std::net::SocketAddr;
use std::sync::Arc;

use contract::testing::{Harness, Recorded, session};
use contract::wire::MAX_BODY;
use contract::{
    Address, CloseMode, CloseReason, CryptError, Encode, Entropy, Event, LinkId, ListenerId, Origin,
    PacketCrypt, SessionId, ShardId, ShardInfo, TimerToken, Writer,
};

use proto::lobby_gate::{LobbyGateLoginWithLobbyTokenReq, LobbyGateLoginWithNPTokenReq};
use proto::lobby_lobby_gate::{
    LobbyLobbyGateInitSessionWithLobbyTokenOk, LobbyLobbyGateInitSessionWithNPTokenOk,
};

use crate::client::Client;
use crate::{
    ClientEffect, Config, DialectId, Handshake, HandshakeCrypts, HandshakeError, HomeMsg, Job,
    KIND_CLIENT_SESSION_TIMER_JOB, KIND_LOBBY_GATE_COOLDOWN_TIMER, LobbyGate, LobbyGateConfig, Msg,
};

/// Joins the chunks of a frame list. It checks the markers with a
/// concatenater, as the client does.
pub(crate) fn concat(list: &[u8]) -> (u16, Vec<u8>) {
    use proto::fragment::frame_list as frames;
    use proto::{FragmentAdd, FragmentPacketConcatenater};
    let mut c = FragmentPacketConcatenater::new();
    let count = frames(list).count();
    for (i, frame) in frames(list).enumerate() {
        let cmd = u16::from_le_bytes([frame[0], frame[1]]);
        assert!(frame.len() <= proto::fragment::MAX_FRAME);
        match c.add(cmd, &frame[2..]).expect("valid fragment") {
            FragmentAdd::Completed(payload) => {
                assert_eq!(i, count - 1);
                return (cmd, payload.to_vec());
            }
            FragmentAdd::More => assert!(i < count - 1),
        }
    }
    panic!("the frame list has no complete packet");
}

type H = Harness<LobbyGate>;
type Rec = Recorded<Msg, Job>;

const CLIENT_LISTENER: ListenerId = ListenerId(1);
const LOBBY_D_LINK: LinkId = LinkId(7);
const BROADCAST_KEY: [u8; 4] = [0xB0, 0xB1, 0xB2, 0xB3];
const NP_TOKEN: [u8; 16] = [0x11; 16];
const ACCOUNT: [u8; 16] = [0x22; 16];
const CLI_KEY: i64 = 0x7001;
const CLOSE_TIMEOUT_MS: u64 = 5000;

#[derive(Debug)]
struct FakeCrypt(&'static str);

impl PacketCrypt for FakeCrypt {
    fn name(&self) -> &'static str {
        self.0
    }
    fn frame_len(&self, _head: &[u8]) -> Result<Option<usize>, CryptError> {
        Ok(None)
    }
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        Ok(wire)
    }
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        out.extend_from_slice(plain);
        Ok(())
    }
}

/// The reply is the data in the opposite order. `bad` fails, `plain...`
/// keeps the wire format, `long` gives a reply that is too long, `two...`
/// gives a crypt for the reply packet also.
#[derive(Debug)]
struct FakeHandshake;

impl Handshake for FakeHandshake {
    fn handshake(
        &self,
        _entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<HandshakeCrypts, HandshakeError> {
        if data == b"bad" {
            return Err(HandshakeError);
        }
        let session_crypt: Option<Box<dyn PacketCrypt>> = if data == b"long" {
            reply.resize(max_reply + 1, 0);
            None
        } else {
            reply.extend(data.iter().rev());
            if data.starts_with(b"plain") {
                None
            } else {
                Some(Box::new(FakeCrypt("fake")))
            }
        };
        let reply_crypt: Option<Box<dyn PacketCrypt>> = if data.starts_with(b"two") {
            Some(Box::new(FakeCrypt("fake-reply")))
        } else {
            None
        };
        Ok(HandshakeCrypts {
            reply_crypt,
            session_crypt,
        })
    }
}

fn config() -> Config {
    config_with(DialectId::R2019)
}

fn config_with(dialect: DialectId) -> Config {
    Config {
        client_listener: proto::client::ClientListener {
            listener: CLIENT_LISTENER,
            dialect,
        },
        lobby_d_link: LOBBY_D_LINK,
        lobby_gate: LobbyGateConfig {
            predefined_world_id: 1101,
            internal_port: 10200,
            client_close_timeout: 5000,
            cooldown_complete_delay: 10,
        },
        handshake: Arc::new(FakeHandshake),
        broadcast_key: Arc::new(BROADCAST_KEY),
    }
}

fn peer() -> SocketAddr {
    "1.2.3.4:5000".parse().unwrap()
}

fn lobbyd() -> SessionId {
    session(1000)
}

fn enc<P: Encode>(p: &P) -> Vec<u8> {
    let mut v = Vec::new();
    p.encode(&mut Writer::new(&mut v, MAX_BODY)).unwrap();
    v
}

/// A byte builder for packet bodies.
#[derive(Default)]
struct B(Vec<u8>);

impl B {
    fn u8(mut self, v: u8) -> Self {
        self.0.push(v);
        self
    }
    fn i16(mut self, v: i16) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn i32(mut self, v: i32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn i64(mut self, v: i64) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn raw(mut self, v: &[u8]) -> Self {
        self.0.extend(v);
        self
    }
    fn fill(mut self, byte: u8, n: usize) -> Self {
        self.0.resize(self.0.len() + n, byte);
        self
    }
    fn wstr(mut self, s: &str) -> Self {
        let units: Vec<u16> = s.encode_utf16().collect();
        self = self.i16(i16::try_from(units.len()).unwrap());
        for u in units {
            self.0.extend(u.to_le_bytes());
        }
        self
    }
    fn blob(self, v: &[u8]) -> Self {
        self.i16(i16::try_from(v.len()).unwrap()).raw(v)
    }
    /// The body of a fragment packet in one fragment: `[total][chunk]`.
    fn frag(self) -> Vec<u8> {
        let mut v = i32::try_from(self.0.len()).unwrap().to_le_bytes().to_vec();
        v.extend(self.0);
        v
    }
}

/// One world record of `LobbyLobbyGate_HelloOkCmd` (`hhsQQiihhiQQQQQQQ`).
fn world(b: B, id: i16, name: &str) -> B {
    b.i16(id)
        .i16(1)
        .wstr(name)
        .u8(2)
        .u8(3)
        .i32(0x0A00_0001)
        .i32(0x7F00_0001)
        .i16(10100)
        .i16(10300)
        .i32(77)
        .raw(&[1, 1, 1, 0, 1, 0, 2])
}

/// The same world as the client sees it: no internal address, no mobile port.
fn world_client(b: B, id: i16, name: &str) -> B {
    b.i16(id)
        .i16(1)
        .wstr(name)
        .u8(2)
        .u8(3)
        .i32(0x0A00_0001)
        .i16(10100)
        .i32(77)
        .raw(&[1, 1, 1, 0, 1, 0, 2])
}

fn hello_ok_body() -> Vec<u8> {
    let b = world(B::default().i16(1), 1101, "Mushin");
    // The schedule list: a head of 10 bytes, then 1 record of 0x1E bytes.
    b.fill(0xA1, 10).i16(1).fill(0xA2, 0x1E).frag()
}

fn send(session: SessionId, cmd: u16, body: Vec<u8>) -> Rec {
    Recorded::Send { session, cmd, body }
}

fn close(session: SessionId) -> Rec {
    Recorded::Close {
        session,
        mode: CloseMode::Abort,
    }
}

/// The one logical packet in a run of `Send` records to `session`.
fn fragment(recs: &[Rec], to: SessionId) -> (u16, Vec<u8>) {
    let mut list = Vec::new();
    for r in recs {
        let Recorded::Send { session, cmd, body } = r else {
            panic!("not a send: {r:?}")
        };
        assert_eq!(*session, to);
        list.extend(u16::try_from(body.len() + 2).unwrap().to_le_bytes());
        list.extend(cmd.to_le_bytes());
        list.extend(body);
    }
    concat(&list)
}

/// A home shard with the LobbyD link up.
fn connected() -> H {
    connected_with(DialectId::R2019)
}

/// A home shard with the LobbyD link up and a client listener of `dialect`.
fn connected_with(dialect: DialectId) -> H {
    let mut h = H::new(&config_with(dialect));
    let recs = h.feed(Event::Connected {
        session: lobbyd(),
        link: LOBBY_D_LINK,
        first: true,
    });
    // PDB: `LobbyD::hello`: `"hhhh"` (cmd, predefinedWorldId, packetVersion, internalPort).
    assert_eq!(
        recs,
        [send(lobbyd(), 1, B::default().i16(1101).i16(58).i16(10200).0)]
    );
    h
}

/// A home shard after `LobbyLobbyGate_HelloOkCmd`.
fn in_service() -> H {
    in_service_with(DialectId::R2019)
}

/// A home shard after `LobbyLobbyGate_HelloOkCmd`, with a client listener of `dialect`.
fn in_service_with(dialect: DialectId) -> H {
    let mut h = connected_with(dialect);
    assert_eq!(h.packet(lobbyd(), 2, &hello_ok_body()), []);
    h
}

fn accept(h: &mut H, s: SessionId) {
    let recs = h.feed(Event::Accepted {
        session: s,
        listener: CLIENT_LISTENER,
        peer: peer(),
    });
    assert_eq!(recs, []);
}

fn client(h: &H, s: SessionId) -> Client {
    *h.service.clients.get(s).unwrap()
}

/// The payload of `LobbyLobbyGate_StartSessionWithNPTokenOkCmd` and its client form.
fn start_np_ok(cli_key: i64) -> (Vec<u8>, Vec<u8>) {
    let common = B::default()
        .i64(cli_key)
        .fill(0xC1, 23)
        .i16(1)
        .fill(0xC2, 0x14)
        .i16(2)
        .fill(0xC3, 2 * 0x1D)
        .fill(0xC4, 0xD)
        .fill(0xC5, 0x14);
    let client = B::default().raw(&common.0).blob(&BROADCAST_KEY).0;
    (common.frag(), client)
}

/// The payload of `LobbyLobbyGate_StartSessionWithLobbyTokenOkCmd` and its client form.
fn start_lobby_ok(cli_key: i64) -> (Vec<u8>, Vec<u8>) {
    let common = B::default()
        .i64(cli_key)
        .i16(0)
        .i16(1)
        .fill(0xD3, 0x1D)
        .i32(4)
        .fill(0xD5, 0x14);
    let client = B::default().raw(&common.0).blob(&BROADCAST_KEY).0;
    (common.frag(), client)
}

fn np_req() -> Vec<u8> {
    enc(&LobbyGateLoginWithNPTokenReq {
        np_game_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    })
}

/// Sends `LoginWithNPTokenReq` and gives the gate key that LobbyD got.
fn login_np_init(h: &mut H, s: SessionId) -> i64 {
    let recs = h.packet(s, 3, &np_req());
    let gate_key = client(h, s).gate_key;
    assert_ne!(gate_key, 0);
    // `"hqool"`: gateKey, npToken, portalAccountId, ipAddress.
    let body = B::default()
        .i64(gate_key)
        .raw(&NP_TOKEN)
        .raw(&ACCOUNT)
        .raw(&[1, 2, 3, 4])
        .0;
    assert_eq!(recs, [send(lobbyd(), 6, body)]);
    gate_key
}

/// The full NP token login of an accepted session.
fn login_np(h: &mut H, s: SessionId, cli_key: i64) {
    let gate_key = login_np_init(h, s);
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: cli_key.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    let recs = h.packet(lobbyd(), 7, &enc(&ok));
    assert_eq!(
        recs,
        [send(
            lobbyd(),
            9,
            B::default().i64(cli_key).raw(&NP_TOKEN).raw(&ACCOUNT).0
        )]
    );
    assert_eq!(client(h, s).cli_key, cli_key);
    assert!(!client(h, s).is_authed());
    let (payload, expect) = start_np_ok(cli_key);
    let recs = h.packet(lobbyd(), 0xA, &payload);
    assert_eq!(fragment(&recs, s), (4, expect));
    assert!(client(h, s).is_authed());
    assert!(client(h, s).broadcast);
}

/// A home shard in service with one authed client.
fn authed() -> (H, SessionId) {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    login_np(&mut h, s, CLI_KEY);
    (h, s)
}

fn timer_token(s: SessionId) -> TimerToken {
    TimerToken(KIND_CLIENT_SESSION_TIMER_JOB | u64::from(s.slot()))
}

// ---------------------------------------------------------------------------
// LobbyGate.cpp: start, config load, timers, cooldown.
// ---------------------------------------------------------------------------

#[test]
fn lobby_gate_init_home_shard_loads_config_and_connects() {
    let mut h = H::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(0),
            count: 2,
        },
    );
    assert_eq!(
        h.feed(Event::Start),
        [
            Recorded::Job {
                job: Job::LoadContentsRuleConfig
            },
            Recorded::Connect { link: LOBBY_D_LINK }
        ]
    );
}

#[test]
fn lobby_gate_init_other_shard_does_nothing() {
    let mut h = H::with_shard(
        &config(),
        ShardInfo {
            id: ShardId(1),
            count: 2,
        },
    );
    assert_eq!(h.feed(Event::Start), []);
    // The LobbyD link belongs to shard 0.
    let s = SessionId::new(ShardId(1), 9, 1).unwrap();
    let recs = h.feed(Event::Connected {
        session: s,
        link: LOBBY_D_LINK,
        first: true,
    });
    assert_eq!(recs, [close(s)]);
}

#[test]
fn lobby_gate_shutdown_gives_no_action() {
    // PDB: `LobbyGate::shutdown` (0x13580) frees the managers. Here `Drop` does that.
    for id in [0, 1] {
        let mut h = H::with_shard(
            &config(),
            ShardInfo {
                id: ShardId(id),
                count: 2,
            },
        );
        assert_eq!(h.feed(Event::Stop), [], "shard {id}");
    }
}

#[test]
fn lobby_gate_names_are_the_cpp_values() {
    assert_eq!(crate::SHORT_NAME, "lobbygate");
    assert_eq!(crate::NAME, "LobbyGate");
    assert_eq!(crate::SERVICE_NAME, "BnS lobby gate");
    assert_eq!(crate::DESCRIPTIONS, "Blade&Soul Lobby Gate");
}

#[test]
fn lobby_gate_print_dependency_has_one_line_for_each_cpp_wprintf() {
    // PDB: `LobbyGate::PrintDependency` (0x12b60) has 7 wprintf calls.
    let lines: Vec<&str> = crate::PRINT_DEPENDENCY.lines().collect();
    assert_eq!(
        lines,
        [
            "packet lobbygate 58.0",
            "packet lobby-lobbygate 58.0",
            "lib xmlreader 15.0",
            "security cert 6.0",
            "config bns-common-config 2",
            "config contents-rule-client 65.0",
            "config contents-rule-server 72.0",
        ]
    );
    assert!(crate::PRINT_DEPENDENCY.ends_with('\n'));
}

#[test]
fn pc_cafe_mileage_fever_time_schedule_list_set_replaces_the_old_list() {
    let mut m =
        crate::pc_cafe_mileage_fever_time_schedule_list::PcCafeMileageFeverTimeScheduleListManager::default();
    assert_eq!(m.acquire_schedule_list(), None);
    m.set_schedule_list(Arc::from(&[1u8][..]));
    m.set_schedule_list(Arc::from(&[2u8, 3][..]));
    assert_eq!(m.acquire_schedule_list(), Some(&[2u8, 3][..]));
}

#[test]
fn contents_rule_config_load_no_file_stops_the_daemon() {
    let mut h = H::new(&config());
    let recs = h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::ContentsRuleConfigLoaded(None),
    });
    assert_eq!(recs, [Recorded::Shutdown]);
}

#[test]
fn contents_rule_config_load_bad_value_stops_the_daemon() {
    let mut h = H::new(&config());
    let text = r#"<config><option name="dummy-data" value="abc"/></config>"#;
    let recs = h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::ContentsRuleConfigLoaded(Some(text.into())),
    });
    assert_eq!(recs, [Recorded::Shutdown]);
}

fn load_contents_rule(h: &mut H) {
    let recs = h.feed(Event::Message {
        from: Origin::Job,
        msg: Msg::ContentsRuleConfigLoaded(Some(
            shared::contents_rule_config_definition::LOBBY_GATE.default_text(),
        )),
    });
    assert_eq!(recs, []);
}

#[test]
fn lobby_gate_cooldown_closes_clients_and_stops() {
    let (mut h, s) = authed();
    let anonymous = session(6);
    accept(&mut h, anonymous);
    let token = TimerToken(KIND_LOBBY_GATE_COOLDOWN_TIMER);
    let recs = h.feed(Event::Message {
        from: Origin::Host,
        msg: Msg::Cooldown,
    });
    assert_eq!(
        recs,
        [Recorded::SetTimer {
            token,
            at: h.now + 3000
        }]
    );
    // A second command changes nothing.
    let recs = h.feed(Event::Message {
        from: Origin::Host,
        msg: Msg::Cooldown,
    });
    assert_eq!(recs, []);
    // No new client after the start.
    let late = session(7);
    let recs = h.feed(Event::Accepted {
        session: late,
        listener: CLIENT_LISTENER,
        peer: peer(),
    });
    assert_eq!(recs, [close(late)]);
    // PDB: `ClientManager::DisconnectAll` closes the clients with a client key only.
    h.advance(3000);
    let recs = h.feed(Event::Timer { token });
    assert_eq!(
        recs,
        [
            close(s),
            Recorded::SetTimer {
                token,
                at: h.now + 3000
            }
        ]
    );
    let _ = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Local,
    });
    h.advance(3000);
    assert_eq!(h.feed(Event::Timer { token }), [Recorded::Shutdown]);
}

#[test]
fn lobby_gate_cooldown_timer_stops_after_the_complete_delay() {
    let (mut h, s) = authed();
    let token = TimerToken(KIND_LOBBY_GATE_COOLDOWN_TIMER);
    let _ = h.feed(Event::Message {
        from: Origin::Host,
        msg: Msg::Cooldown,
    });
    // cooldown-complete-delay = 10 s: ticks 1 to 3 arm the timer again.
    for _ in 0..3 {
        let recs = h.feed(Event::Timer { token });
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0], close(s));
    }
    // Tick 4: elapsed 12000 ms is more than 10000 ms.
    assert_eq!(h.feed(Event::Timer { token }), [close(s), Recorded::Shutdown]);
}

#[test]
fn lobby_gate_timer_with_unknown_kind_does_nothing() {
    let mut h = in_service();
    assert_eq!(
        h.feed(Event::Timer {
            token: TimerToken(9 << 56)
        }),
        []
    );
    assert_eq!(
        h.feed(Event::Timer {
            token: timer_token(session(99))
        }),
        []
    );
}

// ---------------------------------------------------------------------------
// Client.cpp: accept, close, the handler lists.
// ---------------------------------------------------------------------------

#[test]
fn client_session_handler_on_accept_other_listener_closes() {
    let mut h = in_service();
    let s = session(5);
    let recs = h.feed(Event::Accepted {
        session: s,
        listener: ListenerId(2),
        peer: peer(),
    });
    assert_eq!(recs, [close(s)]);
    assert!(h.service.clients.get(s).is_none());
}

#[test]
fn client_session_handler_on_accept_keeps_the_ip() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(client(&h, s).ip.to_le_bytes(), [1, 2, 3, 4]);
    assert_eq!(client(&h, s).gate_key, 0);
}

#[test]
fn client_session_handler_packet_handler_not_authed_refuses_authed_commands() {
    for cmd in [12, 24, 103, 0] {
        let mut h = in_service();
        let s = session(5);
        accept(&mut h, s);
        assert_eq!(h.packet(s, cmd, &[]), [close(s)], "cmd {cmd}");
    }
}

#[test]
fn client_session_handler_packet_handler_authed_refuses_login_commands() {
    for cmd in [1, 3, 6] {
        let (mut h, s) = authed();
        assert_eq!(h.packet(s, cmd, &np_req()), [close(s)], "cmd {cmd}");
    }
}

#[test]
fn client_session_handler_packet_handler_command_0x6e_is_unknown() {
    // The C++ index BUG at 0x6b70: command 0x6E was one entry after the end of the lists.
    let (mut h, s) = authed();
    assert_eq!(h.packet(s, 0x6E, &[]), [close(s)]);
    let anonymous = session(6);
    accept(&mut h, anonymous);
    assert_eq!(h.packet(anonymous, 0x6E, &[]), [close(anonymous)]);
    assert_eq!(h.packet(anonymous, 0xFFFF, &[]), [close(anonymous)]);
}

#[test]
fn client_session_handler_packet_handler_unknown_session_closes() {
    let mut h = in_service();
    let s = session(5);
    assert_eq!(h.packet(s, 3, &np_req()), [close(s)]);
}

#[test]
fn client_session_handler_on_close_no_gate_key_sends_nothing() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let recs = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    });
    assert_eq!(recs, []);
    assert!(h.service.clients.get(s).is_none());
}

#[test]
fn client_session_handler_on_close_anonymous_sends_lost_anonymous_connection_notify() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_np_init(&mut h, s);
    let recs = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    });
    assert_eq!(recs, [send(lobbyd(), 0x12, B::default().i64(gate_key).0)]);
    // A late answer of LobbyD finds no gate key and no session.
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    assert_eq!(h.packet(lobbyd(), 7, &enc(&ok)), []);
}

#[test]
fn client_session_handler_on_close_authed_sends_lost_connection_notify() {
    let (mut h, s) = authed();
    let recs = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Remote,
    });
    assert_eq!(recs, [send(lobbyd(), 0x13, B::default().i64(CLI_KEY).0)]);
    // The keys are free: a packet of LobbyD for the client finds nothing.
    let body = B::default().i64(CLI_KEY).raw(&[1]).0;
    assert_eq!(h.packet(lobbyd(), 26, &body), []);
}

#[test]
fn lobby_d_send_lost_notify_not_connected_sends_nothing() {
    // PDB: `LobbyD::SendLostConnectionNotify` (0xad20) and
    // `SendLostAnonymousConnectionNotify` (0xab20): no LobbyD session = log, no send.
    let (mut h, s) = authed();
    let anonymous = session(6);
    accept(&mut h, anonymous);
    login_np_init(&mut h, anonymous);
    h.feed(Event::Closed {
        session: lobbyd(),
        reason: CloseReason::Remote,
    });
    for c in [s, anonymous] {
        let recs = h.feed(Event::Closed {
            session: c,
            reason: CloseReason::Remote,
        });
        assert_eq!(recs, [], "session {c}");
    }
}

#[test]
fn client_size_is_small() {
    // The task limit is 2 KiB for each idle client.
    assert_eq!(size_of::<Client>(), 40);
    assert_eq!(size_of::<Option<Client>>(), 40);
}

// ---------------------------------------------------------------------------
// LobbyGatePacketHandler.cpp.
// ---------------------------------------------------------------------------

fn hello_req(version: i16, data: &[u8]) -> Vec<u8> {
    B::default().i16(version).blob(data).0
}

#[test]
fn handle_lobby_gate_hello_req_ok_sets_the_crypt_after_the_reply() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let recs = h.packet(s, 1, &hello_req(58, b"abc"));
    assert_eq!(
        recs,
        [
            send(s, 2, B::default().blob(b"cba").0),
            Recorded::SetCrypt {
                session: s,
                name: "fake"
            }
        ]
    );
}

#[test]
fn handle_lobby_gate_hello_req_ok_sets_the_reply_crypt_before_the_reply() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let recs = h.packet(s, 1, &hello_req(58, b"two"));
    assert_eq!(
        recs,
        [
            Recorded::SetCrypt {
                session: s,
                name: "fake-reply"
            },
            send(s, 2, B::default().blob(b"owt").0),
            Recorded::SetCrypt {
                session: s,
                name: "fake"
            }
        ]
    );
}

#[test]
fn handle_lobby_gate_hello_req_plain_mode_keeps_the_wire_format() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let recs = h.packet(s, 1, &hello_req(58, b"plain"));
    assert_eq!(recs, [send(s, 2, B::default().blob(b"nialp").0)]);
}

#[test]
fn handle_lobby_gate_hello_req_bad_input_closes() {
    let bodies = [
        hello_req(57, b"abc"),                          // Invalid version.
        hello_req(58, b""),                             // No handshake data.
        hello_req(58, b"bad"),                          // SetHandshakeParameter fails.
        hello_req(58, b"long"),                         // The reply is too long.
        vec![58, 0],                                    // Decompose fails.
        B::default().i16(58).i16(4001).fill(0, 4001).0, // More than 4000 bytes.
    ];
    for body in bodies {
        let mut h = in_service();
        let s = session(5);
        accept(&mut h, s);
        assert_eq!(h.packet(s, 1, &body), [close(s)]);
    }
}

#[test]
fn handle_lobby_gate_ping_req_gives_no_reply() {
    let (mut h, s) = authed();
    assert_eq!(h.packet(s, 9, &[]), []);
    let anonymous = session(6);
    accept(&mut h, anonymous);
    assert_eq!(h.packet(anonymous, 9, &[]), []);
}

#[test]
fn handle_lobby_gate_contents_rule_list_req_rate_limit() {
    let mut h = in_service();
    load_contents_rule(&mut h);
    let s = session(5);
    accept(&mut h, s);
    h.advance(40_000);
    let recs = h.packet(s, 0x6A, &[]);
    let (cmd, payload) = fragment(&recs, s);
    assert_eq!(cmd, 0x6B);
    assert_eq!(&payload[..8], &[65, 0, 0, 0, 0, 0, 0, 0]);
    // A second request in 30 s.
    h.advance(29_999);
    let recs = h.packet(s, 0x6A, &[]);
    assert_eq!(recs, [send(s, 0x6C, vec![0xEA, 0])]);
    // 30 s after the last list.
    h.advance(1);
    let recs = h.packet(s, 0x6A, &[]);
    assert_eq!(fragment(&recs, s).0, 0x6B);
}

#[test]
fn handle_lobby_gate_contents_rule_list_req_first_30_s_have_no_limit() {
    let mut h = in_service();
    load_contents_rule(&mut h);
    let s = session(5);
    accept(&mut h, s);
    h.advance(1000);
    assert_eq!(fragment(&h.packet(s, 0x6A, &[]), s).0, 0x6B);
    h.advance(1000);
    assert_eq!(fragment(&h.packet(s, 0x6A, &[]), s).0, 0x6B);
}

#[test]
fn handle_lobby_gate_contents_rule_list_req_no_list_sends_nothing() {
    // The C++ read a null pointer here.
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 0x6A, &[]), []);
}

#[test]
fn handle_lobby_gate_login_with_np_token_req_full_flow() {
    let (h, s) = authed();
    let c = client(&h, s);
    assert_eq!((c.gate_key, c.cli_key, c.state), (1, CLI_KEY, 1));
}

#[test]
fn handle_lobby_gate_login_with_np_token_req_decompose_fail_closes() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 3, &[0; 31]), [close(s)]);
}

#[test]
fn handle_lobby_gate_login_with_np_token_req_second_request_fails() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    login_np_init(&mut h, s);
    // PDB: `GateKeyManager::MakeGateKey` gives 0: the session has a gate key.
    assert_eq!(h.packet(s, 3, &np_req()), [send(s, 5, vec![2, 0])]);
}

#[test]
fn handle_lobby_gate_login_with_np_token_req_lobby_d_down_fails() {
    let mut h = H::new(&config());
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 3, &np_req()), [send(s, 5, vec![2, 0])]);
}

fn lobby_req() -> Vec<u8> {
    enc(&LobbyGateLoginWithLobbyTokenReq {
        cli_key: CLI_KEY.cast_unsigned(),
        lobby_token: 0x0102_0304_0506_0708,
    })
}

fn login_lobby_init(h: &mut H, s: SessionId) -> i64 {
    let recs = h.packet(s, 6, &lobby_req());
    let gate_key = client(h, s).gate_key;
    // `"hqqql"`: gateKey, cliKey, lobbyToken, ipAddress.
    let body = B::default()
        .i64(gate_key)
        .i64(CLI_KEY)
        .i64(0x0102_0304_0506_0708)
        .raw(&[1, 2, 3, 4])
        .0;
    assert_eq!(recs, [send(lobbyd(), 0xC, body)]);
    gate_key
}

#[test]
fn handle_lobby_gate_login_with_lobby_token_req_full_flow() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_lobby_init(&mut h, s);
    let ok = LobbyLobbyGateInitSessionWithLobbyTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
    };
    let recs = h.packet(lobbyd(), 0xD, &enc(&ok));
    assert_eq!(recs, [send(lobbyd(), 0xF, B::default().i64(CLI_KEY).0)]);
    let (payload, expect) = start_lobby_ok(CLI_KEY);
    let recs = h.packet(lobbyd(), 0x10, &payload);
    assert_eq!(fragment(&recs, s), (7, expect));
    assert!(client(&h, s).is_authed());
}

#[test]
fn handle_lobby_gate_login_with_lobby_token_req_bad_input() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 6, &[0; 15]), [close(s)]);
    let mut h = H::new(&config());
    accept(&mut h, s);
    // LobbyD is down.
    assert_eq!(h.packet(s, 6, &lobby_req()), [send(s, 8, vec![2, 0])]);
    // The session has a gate key now.
    assert_eq!(h.packet(s, 6, &lobby_req()), [send(s, 8, vec![2, 0])]);
}

#[test]
fn handle_lobby_gate_bypass_packet_goes_to_lobby_d_with_the_client_key() {
    let (mut h, s) = authed();
    // LobbyGate command 12 is LobbyD command 23.
    let recs = h.packet(s, 12, &[9, 8, 7]);
    assert_eq!(
        recs,
        [send(lobbyd(), 23, B::default().i64(CLI_KEY).raw(&[9, 8, 7]).0)]
    );
    let recs = h.packet(s, 98, &[]);
    assert_eq!(recs, [send(lobbyd(), 106, B::default().i64(CLI_KEY).0)]);
}

#[test]
fn handle_lobby_gate_bypass_packet_lobby_d_down_closes() {
    let (mut h, s) = authed();
    let _ = h.feed(Event::Closed {
        session: lobbyd(),
        reason: CloseReason::Remote,
    });
    assert_eq!(h.packet(s, 12, &[9]), [close(s)]);
}

#[test]
fn handle_lobby_gate_get_world_info_list_req_sends_the_cached_list() {
    let (mut h, s) = authed();
    let recs = h.packet(s, 0x18, &[]);
    let expect = world_client(B::default().i16(1), 1101, "Mushin").0;
    assert_eq!(fragment(&recs, s), (0x19, expect));
}

#[test]
fn handle_lobby_gate_get_world_info_list_req_service_not_available() {
    let (mut h, s) = authed();
    let _ = h.feed(Event::Closed {
        session: lobbyd(),
        reason: CloseReason::Remote,
    });
    // The C++ sends `LobbyGate_GetWaitInfoFailCmd` (0x13) here.
    assert_eq!(h.packet(s, 0x18, &[]), [send(s, 0x13, vec![7, 0])]);
    assert_eq!(h.packet(s, 0x67, &[]), [send(s, 0x69, vec![7, 0])]);
}

#[test]
fn handle_lobby_gate_get_world_info_list_req_no_list_is_a_system_error() {
    let (mut h, s) = authed();
    h.service.world_list_manager = Default::default();
    h.service.pc_cafe_mileage_fever_time_schedule_list_manager = Default::default();
    assert_eq!(h.packet(s, 0x18, &[]), [send(s, 0x13, vec![2, 0])]);
    assert_eq!(h.packet(s, 0x67, &[]), [send(s, 0x69, vec![2, 0])]);
}

#[test]
fn handle_lobby_gate_get_pc_cafe_mileage_fever_time_schedule_list_req_sends_the_cached_list() {
    let (mut h, s) = authed();
    let recs = h.packet(s, 0x67, &[]);
    let expect = B::default().fill(0xA1, 10).i16(1).fill(0xA2, 0x1E).0;
    assert_eq!(fragment(&recs, s), (0x68, expect));
}

// ---------------------------------------------------------------------------
// LobbyDChannel.cpp.
// ---------------------------------------------------------------------------

#[test]
fn lobby_d_session_handler_on_connect_sends_hello() {
    let h = connected();
    assert!(h.service.lobby_d_connected);
    assert_eq!(h.service.lobby_d_state, 0);
}

#[test]
fn lobby_d_session_handler_on_connect_other_link_closes() {
    let mut h = H::new(&config());
    let s = session(1001);
    let recs = h.feed(Event::Connected {
        session: s,
        link: LinkId(8),
        first: true,
    });
    assert_eq!(recs, [close(s)]);
}

#[test]
fn lobby_d_session_handler_on_connect_closes_an_older_session() {
    let mut h = connected();
    let new = session(1001);
    let recs = h.feed(Event::Connected {
        session: new,
        link: LOBBY_D_LINK,
        first: false,
    });
    assert_eq!(recs[0], close(lobbyd()));
    assert_eq!(recs.len(), 2);
    // The old session is a client session now: it has no state, so it closes.
    assert_eq!(h.packet(lobbyd(), 2, &hello_ok_body()), [close(lobbyd())]);
    assert_eq!(h.packet(new, 2, &hello_ok_body()), []);
}

#[test]
fn lobby_d_session_handler_on_close_stops_the_service() {
    let mut h = in_service();
    assert_eq!(h.service.lobby_d_state, 1);
    let recs = h.feed(Event::Closed {
        session: lobbyd(),
        reason: CloseReason::Remote,
    });
    // The host makes the connection again (the reconnect rule of the link).
    assert_eq!(recs, []);
    assert!(!h.service.lobby_d_connected);
    assert_eq!(h.service.lobby_d_state, 0);
    assert_eq!(h.feed(Event::ConnectFailed { link: LOBBY_D_LINK }), []);
}

#[test]
fn lobby_d_session_handler_packet_handler_unknown_command_closes_the_link() {
    for cmd in [0u16, 1, 6, 9, 0x17, 200] {
        let mut h = in_service();
        assert_eq!(h.packet(lobbyd(), cmd, &[]), [close(lobbyd())], "cmd {cmd}");
    }
}

#[test]
fn lobby_d_session_handler_packet_handler_bad_fragment_closes_the_link() {
    let mut h = in_service();
    // Too short for the `total` field.
    assert_eq!(h.packet(lobbyd(), 0x24, &[1, 0]), [close(lobbyd())]);
    // A middle fragment with no first fragment.
    let mut h = in_service();
    assert_eq!(
        h.packet(lobbyd(), 0x24, &[0xFF, 0xFF, 0xFF, 0xFF, 1]),
        [close(lobbyd())]
    );
}

#[test]
fn lobby_d_session_handler_packet_handler_joins_fragments() {
    let (mut h, s) = authed();
    // `LobbyLobbyGate_GetServiceEntryListOkCmd`: cliKey, count, 2 records of 43 bytes.
    let payload = B::default().i64(CLI_KEY).i16(2).fill(0xE1, 86).0;
    let (first, last) = payload.split_at(40);
    let total = i32::try_from(payload.len()).unwrap();
    assert_eq!(
        h.packet(lobbyd(), 0x50, &B::default().i32(total).raw(first).0),
        []
    );
    let recs = h.packet(lobbyd(), 0x50, &B::default().i32(0).raw(last).0);
    assert_eq!(fragment(&recs, s), (0x48, payload[8..].to_vec()));
    // The concatenater is clear: the next packet in one fragment is correct.
    let recs = h.packet(lobbyd(), 0x50, &B::default().raw(&payload).frag());
    assert_eq!(fragment(&recs, s), (0x48, payload[8..].to_vec()));
}

// ---------------------------------------------------------------------------
// LobbyDPacketHandler.cpp.
// ---------------------------------------------------------------------------

#[test]
fn handle_lobby_lobby_gate_hello_ok_enables_the_service() {
    let h = in_service();
    assert_eq!(h.service.lobby_d_state, 1);
    assert!(h.service.world_list_manager.acquire_world_list().is_some());
    assert!(
        h.service
            .pc_cafe_mileage_fever_time_schedule_list_manager
            .acquire_schedule_list()
            .is_some()
    );
}

#[test]
fn handle_lobby_lobby_gate_hello_ok_decompose_fail_closes_the_link() {
    let mut h = connected();
    let body = B::default().i16(1).i16(5).frag();
    assert_eq!(h.packet(lobbyd(), 2, &body), [close(lobbyd())]);
    // A world name of 17 units is too long.
    let mut h = connected();
    let body = world(B::default().i16(1), 1, "abcdefghijklmnopq").frag();
    assert_eq!(h.packet(lobbyd(), 2, &body), [close(lobbyd())]);
    // A count below 0.
    let mut h = connected();
    assert_eq!(
        h.packet(lobbyd(), 2, &B::default().i16(-1).frag()),
        [close(lobbyd())]
    );
}

#[test]
fn handle_lobby_lobby_gate_hello_fail_keeps_the_link() {
    let mut h = connected();
    assert_eq!(h.packet(lobbyd(), 3, &[7, 0]), []);
    assert_eq!(h.packet(lobbyd(), 3, &[]), []);
    assert_eq!(h.service.lobby_d_state, 0);
}

#[test]
fn handle_lobby_lobby_gate_update_world_info_list_notify_replaces_the_list() {
    let (mut h, s) = authed();
    let b = world(B::default().i16(2), 1, "A");
    let body = world(b, 2, "B").frag();
    assert_eq!(h.packet(lobbyd(), 4, &body), []);
    let recs = h.packet(s, 0x18, &[]);
    let b = world_client(B::default().i16(2), 1, "A");
    assert_eq!(fragment(&recs, s), (0x19, world_client(b, 2, "B").0));
    // A bad list keeps the old list and the link.
    assert_eq!(h.packet(lobbyd(), 4, &B::default().i16(3).frag()), []);
    assert_eq!(fragment(&h.packet(s, 0x18, &[]), s).1.len(), 2 + 2 * 27);
}

#[test]
fn handle_lobby_lobby_gate_announce_notify_goes_to_authed_clients_only() {
    let (mut h, s) = authed();
    let anonymous = session(6);
    accept(&mut h, anonymous);
    let half = session(7);
    accept(&mut h, half);
    login_np_init(&mut h, half);
    let body = B::default().wstr("hello").0;
    let recs = h.packet(lobbyd(), 5, &body);
    assert_eq!(recs, [send(s, 0xB, body)]);
    // A decompose fail keeps the link.
    assert_eq!(h.packet(lobbyd(), 5, &[9, 0]), []);
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_np_token_ok_unknown_gate_key() {
    let mut h = in_service();
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: 55,
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    assert_eq!(h.packet(lobbyd(), 7, &enc(&ok)), []);
    assert_eq!(h.packet(lobbyd(), 7, &[0; 10]), [close(lobbyd())]);
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_np_token_ok_client_key_in_use() {
    let (mut h, _s) = authed();
    let other = session(6);
    accept(&mut h, other);
    let gate_key = login_np_init(&mut h, other);
    // LobbyD gives a client key that an other session has.
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    // The C++ sent no reason value here. The port sends LOBBYGATE_SYSTEM_ERROR.
    assert_eq!(h.packet(lobbyd(), 7, &enc(&ok)), [send(other, 5, vec![2, 0])]);
    assert_eq!(client(&h, other).cli_key, 0);
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_np_token_fail_frees_the_gate_key() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_np_init(&mut h, s);
    let body = B::default().i64(gate_key).i16(7).0;
    assert_eq!(h.packet(lobbyd(), 8, &body), [send(s, 5, vec![7, 0])]);
    assert_eq!(client(&h, s).gate_key, 0);
    // The gate key is not known now.
    assert_eq!(h.packet(lobbyd(), 8, &body), []);
    // The client can log in again.
    assert_eq!(login_np_init(&mut h, s), gate_key + 1);
    assert_eq!(h.packet(lobbyd(), 8, &[1]), [close(lobbyd())]);
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_np_token_ok_bad_payload_keeps_the_link() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_np_init(&mut h, s);
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    let _ = h.packet(lobbyd(), 7, &enc(&ok));
    // The head is complete, the lists are not.
    let body = B::default().i64(CLI_KEY).fill(0, 23).i16(4).frag();
    assert_eq!(h.packet(lobbyd(), 0xA, &body), []);
    assert!(!client(&h, s).is_authed());
    // The head is not complete.
    assert_eq!(
        h.packet(lobbyd(), 0xA, &B::default().i64(CLI_KEY).frag()),
        [close(lobbyd())]
    );
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_np_token_ok_unknown_client_key() {
    let mut h = in_service();
    assert_eq!(h.packet(lobbyd(), 0xA, &start_np_ok(99).0), []);
    assert_eq!(h.packet(lobbyd(), 0x10, &start_lobby_ok(99).0), []);
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_np_token_fail_maps_the_reason() {
    for (lobby_d, client_reason) in [(15, 10), (16, 11), (17, 12), (18, 13), (2, 2)] {
        let mut h = in_service();
        let s = session(5);
        accept(&mut h, s);
        let gate_key = login_np_init(&mut h, s);
        let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
            gate_key: gate_key.cast_unsigned(),
            cli_key: CLI_KEY.cast_unsigned(),
            np_token: NP_TOKEN,
            portal_account_id: ACCOUNT,
        };
        let _ = h.packet(lobbyd(), 7, &enc(&ok));
        let body = B::default().i64(CLI_KEY).i16(lobby_d).0;
        assert_eq!(
            h.packet(lobbyd(), 0xB, &body),
            [send(s, 5, vec![client_reason, 0])]
        );
        let c = client(&h, s);
        assert_eq!((c.gate_key, c.cli_key, c.state), (0, 0, 0));
        // The keys are free on the home shard: the close sends no notify.
        let recs = h.feed(Event::Closed {
            session: s,
            reason: CloseReason::Remote,
        });
        assert_eq!(recs, []);
    }
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_np_token_fail_unknown_client_key() {
    let mut h = in_service();
    assert_eq!(h.packet(lobbyd(), 0xB, &B::default().i64(99).i16(15).0), []);
    assert_eq!(h.packet(lobbyd(), 0xB, &[0; 4]), [close(lobbyd())]);
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_ok_bad_keys() {
    let (mut h, _s) = authed();
    let ok = LobbyLobbyGateInitSessionWithLobbyTokenOk {
        gate_key: 55,
        cli_key: 1,
    };
    assert_eq!(h.packet(lobbyd(), 0xD, &enc(&ok)), []);
    let other = session(6);
    accept(&mut h, other);
    let gate_key = login_lobby_init(&mut h, other);
    let ok = LobbyLobbyGateInitSessionWithLobbyTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
    };
    // The client key is in use.
    assert_eq!(h.packet(lobbyd(), 0xD, &enc(&ok)), [send(other, 8, vec![2, 0])]);
    assert_eq!(h.packet(lobbyd(), 0xD, &[0; 3]), [close(lobbyd())]);
}

#[test]
fn handle_lobby_lobby_gate_init_session_with_lobby_token_fail_maps_the_reason() {
    for (lobby_d, client_reason) in [(19, 14), (20, 15), (21, 16), (7, 7)] {
        let mut h = in_service();
        let s = session(5);
        accept(&mut h, s);
        let gate_key = login_lobby_init(&mut h, s);
        let body = B::default().i64(gate_key).i16(lobby_d).0;
        assert_eq!(
            h.packet(lobbyd(), 0xE, &body),
            [send(s, 8, vec![client_reason, 0])]
        );
        assert_eq!(client(&h, s).gate_key, 0);
        assert_eq!(h.packet(lobbyd(), 0xE, &body), []);
    }
}

#[test]
fn handle_lobby_lobby_gate_start_session_with_lobby_token_fail_removes_the_client() {
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_lobby_init(&mut h, s);
    let ok = LobbyLobbyGateInitSessionWithLobbyTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
    };
    let _ = h.packet(lobbyd(), 0xD, &enc(&ok));
    let body = B::default().i64(CLI_KEY).i16(7).0;
    assert_eq!(h.packet(lobbyd(), 0x11, &body), [send(s, 8, vec![7, 0])]);
    assert_eq!(client(&h, s).cli_key, 0);
    assert_eq!(h.packet(lobbyd(), 0x11, &body), []);
}

#[test]
fn handle_lobby_lobby_gate_close_anonymous_session_notify_does_nothing() {
    let mut h = in_service();
    assert_eq!(h.packet(lobbyd(), 0x14, &B::default().i64(1).0), []);
    assert_eq!(h.packet(lobbyd(), 0x14, &[]), [close(lobbyd())]);
}

#[test]
fn handle_lobby_lobby_gate_close_session_notify_starts_the_close_timer() {
    let (mut h, s) = authed();
    let recs = h.packet(lobbyd(), 0x15, &B::default().i64(CLI_KEY).0);
    assert_eq!(
        recs,
        [Recorded::SetTimer {
            token: timer_token(s),
            at: h.now + CLOSE_TIMEOUT_MS
        }]
    );
    assert_eq!(client(&h, s).timer_reason, 3);
    assert_eq!(h.packet(lobbyd(), 0x15, &B::default().i64(99).0), []);
}

#[test]
fn handle_lobby_lobby_gate_kick_notify_sends_the_reason_and_closes_later() {
    let (mut h, s) = authed();
    let recs = h.packet(lobbyd(), 0x16, &B::default().i64(CLI_KEY).u8(4).0);
    assert_eq!(
        recs,
        [
            send(s, 0xA, vec![4]),
            Recorded::SetTimer {
                token: timer_token(s),
                at: h.now + CLOSE_TIMEOUT_MS
            }
        ]
    );
    h.advance(CLOSE_TIMEOUT_MS);
    // PDB: `ClientSessionTimerJob::HandleEvent`.
    assert_eq!(
        h.feed(Event::Timer {
            token: timer_token(s)
        }),
        [close(s)]
    );
    let recs = h.feed(Event::Closed {
        session: s,
        reason: CloseReason::Local,
    });
    assert_eq!(
        recs,
        [
            Recorded::CancelTimer {
                token: timer_token(s)
            },
            send(lobbyd(), 0x13, B::default().i64(CLI_KEY).0)
        ]
    );
    assert_eq!(h.packet(lobbyd(), 0x16, &B::default().i64(CLI_KEY).u8(4).0), []);
}

#[test]
fn handle_lobby_lobby_gate_kick_notify_no_timeout_sends_the_reason_only() {
    let mut cfg = config();
    cfg.lobby_gate.client_close_timeout = 0;
    let mut h = H::new(&cfg);
    let _ = h.feed(Event::Connected {
        session: lobbyd(),
        link: LOBBY_D_LINK,
        first: true,
    });
    let _ = h.packet(lobbyd(), 2, &hello_ok_body());
    let s = session(5);
    accept(&mut h, s);
    login_np(&mut h, s, CLI_KEY);
    let recs = h.packet(lobbyd(), 0x16, &B::default().i64(CLI_KEY).u8(4).0);
    assert_eq!(recs, [send(s, 0xA, vec![4])]);
    // A timer of an old session in the same slot does nothing.
    assert_eq!(
        h.feed(Event::Timer {
            token: timer_token(s)
        }),
        []
    );
}

/// One character record (`qohsbqQQi`).
fn character(b: B, name: &str) -> B {
    b.i64(31)
        .fill(0xF1, 16)
        .i16(1101)
        .wstr(name)
        .blob(&[0xF2; 100])
        .i64(5)
        .u8(1)
        .u8(0)
        .i32(60)
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_ok_drops_the_client_key() {
    let (mut h, s) = authed();
    let rest = character(
        character(B::default().i64(1_700_000).i16(-9).i16(2), "Ann"),
        "Bob",
    )
    .0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    let recs = h.packet(lobbyd(), 0x24, &body);
    assert_eq!(fragment(&recs, s), (0x1C, rest));
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_ok_many_fragments_to_the_client() {
    let (mut h, s) = authed();
    // 6 records of about 1100 bytes: the client packet has 2 fragments.
    let mut b = B::default().i64(0).i16(0).i16(6);
    for _ in 0..6 {
        b = b
            .i64(31)
            .fill(0xF1, 16)
            .i16(1)
            .wstr("N")
            .blob(&[0xF2; 1024])
            .fill(0, 14);
    }
    let rest = b.0;
    let (first, last) = rest.split_at(3000);
    let total = i32::try_from(rest.len() + 8).unwrap();
    let body = B::default().i32(total).i64(CLI_KEY).raw(first).0;
    assert_eq!(h.packet(lobbyd(), 0x24, &body), []);
    let recs = h.packet(lobbyd(), 0x24, &B::default().i32(0).raw(last).0);
    assert_eq!(recs.len(), 2);
    assert_eq!(fragment(&recs, s), (0x1C, rest));
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_ok_unknown_client_keeps_the_link() {
    // The C++ BUG at 0x10ab0 closed the LobbyD link here.
    let mut h = in_service();
    let body = character(B::default().i64(99).i64(0).i16(0).i16(1), "Ann").frag();
    assert_eq!(h.packet(lobbyd(), 0x24, &body), []);
}

#[test]
fn handle_lobby_lobby_gate_get_character_info_list_ok_decompose_fail_closes_the_link() {
    let (mut h, _s) = authed();
    let body = B::default().i64(CLI_KEY).i64(0).i16(0).i16(1).frag();
    assert_eq!(h.packet(lobbyd(), 0x24, &body), [close(lobbyd())]);
    // A name of 33 units is too long.
    let (mut h, _s) = authed();
    let name = "x".repeat(33);
    let body = character(B::default().i64(CLI_KEY).i64(0).i16(0).i16(1), &name).frag();
    assert_eq!(h.packet(lobbyd(), 0x24, &body), [close(lobbyd())]);
}

/// One goods record (`qiQQqqssissbbC{iiibb}`) with 1 item.
fn goods_record(b: B) -> B {
    b.i64(1)
        .i32(2)
        .u8(3)
        .u8(4)
        .i64(5)
        .i64(6)
        .wstr("sender")
        .wstr("message")
        .i32(7)
        .wstr("name")
        .wstr("desc")
        .blob(b"icon")
        .blob(b"")
        .i16(1)
        .i32(8)
        .i32(9)
        .i32(10)
        .blob(b"a")
        .blob(b"bc")
}

#[test]
fn handle_lobby_lobby_gate_list_goods_ok_drops_the_client_key() {
    let (mut h, s) = authed();
    let rest = goods_record(goods_record(B::default().i16(2))).0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    assert_eq!(fragment(&h.packet(lobbyd(), 0x44, &body), s), (0x3C, rest));
    // An error keeps the link and sends nothing.
    assert_eq!(
        h.packet(lobbyd(), 0x44, &B::default().i64(CLI_KEY).i16(1).frag()),
        []
    );
    let long = "x".repeat(51);
    let bad = B::default()
        .i64(CLI_KEY)
        .i16(1)
        .i64(1)
        .i32(2)
        .u8(3)
        .u8(4)
        .i64(5)
        .i64(6)
        .wstr(&long);
    assert_eq!(h.packet(lobbyd(), 0x44, &bad.frag()), []);
}

#[test]
fn handle_lobby_lobby_gate_take_goods_ok_drops_the_client_key() {
    let (mut h, s) = authed();
    let rest = B::default().i64(77).i16(2).fill(0xE2, 58).0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    assert_eq!(fragment(&h.packet(lobbyd(), 0x47, &body), s), (0x3F, rest));
    assert_eq!(h.packet(lobbyd(), 0x47, &B::default().i64(CLI_KEY).frag()), []);
    assert_eq!(
        h.packet(lobbyd(), 0x47, &B::default().i64(99).i64(77).i16(0).frag()),
        []
    );
}

#[test]
fn handle_lobby_lobby_gate_list_lobby_service_item_info_ok_drops_the_client_key() {
    let (mut h, s) = authed();
    let rest = B::default().u8(1).i32(3).i16(3).fill(0xE3, 87).0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    assert_eq!(fragment(&h.packet(lobbyd(), 0x4A, &body), s), (0x42, rest));
    assert_eq!(
        h.packet(lobbyd(), 0x4A, &B::default().i64(CLI_KEY).u8(1).frag()),
        []
    );
}

#[test]
fn handle_lobby_lobby_gate_get_service_entry_list_ok_drops_the_client_key() {
    let (mut h, s) = authed();
    let rest = B::default().i16(1).fill(0xE4, 43).0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    assert_eq!(fragment(&h.packet(lobbyd(), 0x50, &body), s), (0x48, rest));
    assert_eq!(
        h.packet(
            lobbyd(),
            0x50,
            &B::default().i64(CLI_KEY).i16(2).fill(0, 43).frag()
        ),
        []
    );
}

#[test]
fn client_send_list_ok_unknown_client_keeps_the_link() {
    // PDB: `Client::SendListLobbyServiceItemInfoOk` (0x5320) and
    // `Client::SendGetServiceEntryListOk` (0x5760): no client session = no send.
    let mut h = in_service();
    let rest = B::default().u8(1).i32(3).i16(3).fill(0xE3, 87).0;
    assert_eq!(
        h.packet(lobbyd(), 0x4A, &B::default().i64(99).raw(&rest).frag()),
        []
    );
    let rest = B::default().i16(1).fill(0xE4, 43).0;
    assert_eq!(
        h.packet(lobbyd(), 0x50, &B::default().i64(99).raw(&rest).frag()),
        []
    );
}

#[test]
fn handle_lobby_lobby_gate_get_enter_world_token_ok_sends_the_token() {
    let (mut h, s) = authed();
    let body = B::default().i64(CLI_KEY).i64(0x1234).i16(1101).0;
    assert_eq!(
        h.packet(lobbyd(), 0x19, &body),
        [send(s, 0xE, B::default().i64(0x1234).0)]
    );
    // Unknown client key and decompose fail keep the link.
    assert_eq!(
        h.packet(lobbyd(), 0x19, &B::default().i64(99).i64(1).i16(1).0),
        []
    );
    assert_eq!(h.packet(lobbyd(), 0x19, &[0; 5]), []);
}

#[test]
fn handle_lobby_lobby_gate_bypass_packet_goes_to_the_client_with_no_client_key() {
    let (mut h, s) = authed();
    // LobbyD command 26 is LobbyGate command 15.
    let body = B::default().i64(CLI_KEY).raw(&[5, 6, 7]).0;
    assert_eq!(h.packet(lobbyd(), 26, &body), [send(s, 15, vec![5, 6, 7])]);
    assert_eq!(
        h.packet(lobbyd(), 27, &B::default().i64(CLI_KEY).0),
        [send(s, 16, vec![])]
    );
    // Unknown client key and decompose fail keep the link.
    assert_eq!(h.packet(lobbyd(), 26, &B::default().i64(99).0), []);
    assert_eq!(h.packet(lobbyd(), 26, &[1, 2]), []);
}

// ---------------------------------------------------------------------------
// 2 shards: the LobbyD link is on shard 0, the client is on shard 1.
// ---------------------------------------------------------------------------

struct Shards {
    h0: H,
    h1: H,
}

impl Shards {
    fn new() -> Self {
        let info = |id| ShardInfo {
            id: ShardId(id),
            count: 2,
        };
        let mut h0 = H::with_shard(&config(), info(0));
        let mut h1 = H::with_shard(&config(), info(1));
        let _ = h0.feed(Event::Start);
        let _ = h1.feed(Event::Start);
        Self { h0, h1 }
    }

    /// Carries each `Post` in `recs` (from shard `from`) to its shard and
    /// gives all other records back. The posts that this makes are carried too.
    fn carry(&mut self, from: u16, recs: Vec<Rec>) -> Vec<Rec> {
        let mut rest = Vec::new();
        let mut queue: Vec<(u16, Rec)> = recs.into_iter().map(|r| (from, r)).collect();
        while !queue.is_empty() {
            let (from, rec) = queue.remove(0);
            let Recorded::Post { to, msg } = rec else {
                rest.push(rec);
                continue;
            };
            let targets: &[u16] = match to {
                Address::Shard(id) => &[id.0],
                Address::SessionOwner(s) => &[s.shard().0],
                Address::AllShards => &[0, 1],
            };
            for &target in targets {
                let h = if target == 0 { &mut self.h0 } else { &mut self.h1 };
                let out = h.feed(Event::Message {
                    from: Origin::Shard(ShardId(from)),
                    msg: msg.clone(),
                });
                queue.extend(out.into_iter().map(|r| (target, r)));
            }
        }
        rest
    }
}

#[test]
fn cross_shard_login_relay_and_close() {
    let mut sh = Shards::new();
    // LobbyD connects on shard 0. The state goes to all shards.
    let recs = sh.h0.feed(Event::Connected {
        session: lobbyd(),
        link: LOBBY_D_LINK,
        first: true,
    });
    assert_eq!(
        recs[0],
        Recorded::Post {
            to: Address::AllShards,
            msg: Msg::LobbyDState {
                connected: true,
                state: 0
            }
        }
    );
    let rest = sh.carry(0, recs);
    assert_eq!(rest.len(), 1); // The hello to LobbyD.
    assert!(sh.h1.service.lobby_d_connected);
    let recs = sh.h0.packet(lobbyd(), 2, &hello_ok_body());
    assert_eq!(recs.len(), 3);
    assert_eq!(sh.carry(0, recs), []);
    assert_eq!(sh.h1.service.lobby_d_state, 1);

    // The client is on shard 1.
    let s = SessionId::new(ShardId(1), 5, 1).unwrap();
    let recs = sh.h1.feed(Event::Accepted {
        session: s,
        listener: CLIENT_LISTENER,
        peer: peer(),
    });
    assert_eq!(recs, []);
    let recs = sh.h1.packet(s, 3, &np_req());
    // The gate key has the shard id in bits 62..48.
    let gate_key = (1 << 48) | 1;
    assert_eq!(
        recs,
        [Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::Home(HomeMsg::InitSessionWithNPTokenReq {
                session: s,
                gate_key,
                np_token: NP_TOKEN,
                portal_account_id: ACCOUNT,
                ip: u32::from_le_bytes([1, 2, 3, 4]),
            })
        }]
    );
    let rest = sh.carry(1, recs);
    let body = B::default()
        .i64(gate_key)
        .raw(&NP_TOKEN)
        .raw(&ACCOUNT)
        .raw(&[1, 2, 3, 4])
        .0;
    assert_eq!(rest, [send(lobbyd(), 6, body)]);

    // LobbyD answers on shard 0. The client key goes to the owner shard.
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    let recs = sh.h0.packet(lobbyd(), 7, &enc(&ok));
    assert_eq!(
        recs[0],
        Recorded::Post {
            to: Address::SessionOwner(s),
            msg: Msg::Client {
                session: s,
                effect: ClientEffect::AddClient { cli_key: CLI_KEY },
                frames: Box::default(),
            }
        }
    );
    let rest = sh.carry(0, recs);
    assert_eq!(rest.len(), 1);
    assert_eq!(sh.h1.service.clients.get(s).unwrap().cli_key, CLI_KEY);

    // The login reply goes back to shard 1 and then to the client.
    let (payload, expect) = start_np_ok(CLI_KEY);
    let recs = sh.h0.packet(lobbyd(), 0xA, &payload);
    assert!(matches!(
        &recs[..],
        [Recorded::Post {
            to: Address::SessionOwner(to),
            msg: Msg::Client { effect: ClientEffect::StartSession, .. }
        }] if *to == s
    ));
    let rest = sh.carry(0, recs);
    assert_eq!(fragment(&rest, s), (4, expect));
    assert!(sh.h1.service.clients.get(s).unwrap().is_authed());

    // The world list is on shard 1 too.
    let recs = sh.h1.packet(s, 0x18, &[]);
    assert_eq!(fragment(&recs, s).0, 0x19);

    // Client to LobbyD: a `Post` to shard 0.
    let recs = sh.h1.packet(s, 12, &[9, 8]);
    assert_eq!(
        recs,
        [Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::Home(HomeMsg::Bypass {
                session: s,
                cmd: 23,
                cli_key: CLI_KEY,
                body: Box::new([9, 8]),
            })
        }]
    );
    let rest = sh.carry(1, recs);
    assert_eq!(
        rest,
        [send(lobbyd(), 23, B::default().i64(CLI_KEY).raw(&[9, 8]).0)]
    );

    // LobbyD to client: a `Post` to the owner shard.
    let recs = sh.h0.packet(lobbyd(), 26, &B::default().i64(CLI_KEY).raw(&[4]).0);
    let rest = sh.carry(0, recs);
    assert_eq!(rest, [send(s, 15, vec![4])]);

    // An announce goes to the clients of each shard.
    let body = B::default().wstr("hi").0;
    let recs = sh.h0.packet(lobbyd(), 5, &body);
    assert_eq!(sh.carry(0, recs), [send(s, 0xB, body)]);

    // A kick: the timer runs on the owner shard.
    let recs = sh.h0.packet(lobbyd(), 0x16, &B::default().i64(CLI_KEY).u8(2).0);
    let rest = sh.carry(0, recs);
    assert_eq!(rest[0], send(s, 0xA, vec![2]));
    assert!(matches!(rest[1], Recorded::SetTimer { token, .. } if token == timer_token(s)));
    assert_eq!(
        sh.h1.feed(Event::Timer {
            token: timer_token(s)
        }),
        [close(s)]
    );

    // The close on shard 1 tells shard 0, which tells LobbyD.
    let recs = sh.h1.feed(Event::Closed {
        session: s,
        reason: CloseReason::Local,
    });
    assert_eq!(
        recs[1],
        Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::Home(HomeMsg::SessionClosed { session: s, gate_key })
        }
    );
    let rest = sh.carry(1, recs);
    assert_eq!(
        rest,
        [
            Recorded::CancelTimer {
                token: timer_token(s)
            },
            send(lobbyd(), 0x13, B::default().i64(CLI_KEY).0)
        ]
    );
}

#[test]
fn cross_shard_bypass_with_lobby_d_down_closes_the_client() {
    let mut sh = Shards::new();
    let s = SessionId::new(ShardId(1), 5, 1).unwrap();
    // The message of a client whose shard did not get the state change yet.
    let recs = sh.h0.feed(Event::Message {
        from: Origin::Shard(ShardId(1)),
        msg: Msg::Home(HomeMsg::Bypass {
            session: s,
            cmd: 23,
            cli_key: CLI_KEY,
            body: Box::default(),
        }),
    });
    assert_eq!(
        recs,
        [Recorded::Post {
            to: Address::SessionOwner(s),
            msg: Msg::Client {
                session: s,
                effect: ClientEffect::Close,
                frames: Box::default(),
            }
        }]
    );
    // No such session on shard 1: nothing. With the session: a close.
    assert_eq!(sh.carry(0, recs.into_iter().collect()), []);
    let _ = sh.h1.feed(Event::Accepted {
        session: s,
        listener: CLIENT_LISTENER,
        peer: peer(),
    });
    let recs = sh.h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::Client {
            session: s,
            effect: ClientEffect::Close,
            frames: Box::default(),
        },
    });
    assert_eq!(recs, [close(s)]);
}

#[test]
fn cross_shard_cooldown_stops_when_each_shard_is_done() {
    let mut sh = Shards::new();
    let token = TimerToken(KIND_LOBBY_GATE_COOLDOWN_TIMER);
    for h in [&mut sh.h0, &mut sh.h1] {
        let recs = h.feed(Event::Message {
            from: Origin::Host,
            msg: Msg::Cooldown,
        });
        assert_eq!(recs.len(), 1);
    }
    // Shard 1 has no client: it tells the home shard.
    let recs = sh.h1.feed(Event::Timer { token });
    assert_eq!(
        recs,
        [Recorded::Post {
            to: Address::Shard(ShardId(0)),
            msg: Msg::CooldownCompleted
        }]
    );
    assert_eq!(sh.carry(1, recs), []);
    assert_eq!(sh.h0.feed(Event::Timer { token }), [Recorded::Shutdown]);
}

#[test]
fn home_message_on_an_other_shard_does_nothing() {
    let mut sh = Shards::new();
    let s = SessionId::new(ShardId(1), 5, 1).unwrap();
    let recs = sh.h1.feed(Event::Message {
        from: Origin::Shard(ShardId(0)),
        msg: Msg::Home(HomeMsg::SessionClosed {
            session: s,
            gate_key: 1,
        }),
    });
    assert_eq!(recs, []);
}

// ---------------------------------------------------------------------------
// The `kr167` client listener (2016 KR client 0.0.167.5864). Expected bytes:
// the 167 TSV field lists (`docs/plan/wire-167-vs-2019.md` section 2).
// ---------------------------------------------------------------------------

/// A home shard in service with one client of a `kr167` listener, after the NP token login.
fn authed_kr167() -> (H, SessionId) {
    let mut h = in_service_with(DialectId::Kr167);
    let s = session(5);
    accept(&mut h, s);
    let gate_key = login_np_init(&mut h, s);
    let ok = LobbyLobbyGateInitSessionWithNPTokenOk {
        gate_key: gate_key.cast_unsigned(),
        cli_key: CLI_KEY.cast_unsigned(),
        np_token: NP_TOKEN,
        portal_account_id: ACCOUNT,
    };
    assert_eq!(h.packet(lobbyd(), 7, &enc(&ok)).len(), 1);
    let (payload, _) = start_np_ok(CLI_KEY);
    let recs = h.packet(lobbyd(), 0xA, &payload);
    // TSV row 4: the fields of LobbyD up to the quota, then the key. No exp info (0x14 bytes of 0xC5).
    let expect = B::default()
        .i64(CLI_KEY)
        .fill(0xC1, 23)
        .i16(1)
        .fill(0xC2, 0x14)
        .i16(2)
        .fill(0xC3, 2 * 0x1D)
        .fill(0xC4, 0xD)
        .blob(&BROADCAST_KEY)
        .0;
    assert_eq!(fragment(&recs, s), (4, expect));
    assert!(client(&h, s).is_authed());
    (h, s)
}

/// One character record in the 167 form (`qohsbqQi`): [`character`] with no jumping state.
fn character_167(b: B, name: &str) -> B {
    b.i64(31)
        .fill(0xF1, 16)
        .i16(1101)
        .wstr(name)
        .blob(&[0xF2; 100])
        .i64(5)
        .u8(1)
        .i32(60)
}

#[test]
fn kr167_hello_49_passes_and_58_closes() {
    let mut h = in_service_with(DialectId::Kr167);
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(
        h.packet(s, 1, &hello_req(49, b"plain")),
        [send(s, 2, B::default().blob(b"nialp").0)]
    );
    // The 2019 version is a bad version for this listener: the same branch as
    // `handle_lobby_gate_hello_req_bad_input_closes` (`Invalid version`, then close).
    let mut h = in_service_with(DialectId::Kr167);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 1, &hello_req(58, b"abc")), [close(s)]);
}

#[test]
fn kr167_login_with_np_token_ok_has_no_exp_info() {
    let (h, s) = authed_kr167();
    assert_eq!(client(&h, s).cli_key, CLI_KEY);
}

#[test]
fn kr167_get_character_info_list_ok_has_the_167_form() {
    let (mut h, s) = authed_kr167();
    let rest = character(
        character(B::default().i64(1_700_000).i16(-9).i16(2), "Ann"),
        "Bob",
    )
    .0;
    let body = B::default().i64(CLI_KEY).raw(&rest).frag();
    let recs = h.packet(lobbyd(), 0x24, &body);
    // TSV row 28: no `now` and `time_zone_bias`, no jumping state in a record.
    let expect = character_167(character_167(B::default().i16(2), "Ann"), "Bob").0;
    assert_eq!(fragment(&recs, s), (0x1C, expect));
}

#[test]
fn kr167_bypass_of_lobby_d_39_is_client_31_with_no_jumping_state() {
    let (mut h, s) = authed_kr167();
    let body = character(B::default().i64(CLI_KEY), "Ann").0;
    assert_eq!(
        h.packet(lobbyd(), 39, &body),
        [send(s, 31, character_167(B::default(), "Ann").0)]
    );
    // A body that does not decode: the core logs the compose fail and sends nothing.
    let short = B::default().i64(CLI_KEY).i64(31).0;
    assert_eq!(h.packet(lobbyd(), 39, &short), []);
    // Another bypass command is a plain copy.
    let body = B::default().i64(CLI_KEY).raw(&[5, 6, 7]).0;
    assert_eq!(h.packet(lobbyd(), 26, &body), [send(s, 15, vec![5, 6, 7])]);
}
