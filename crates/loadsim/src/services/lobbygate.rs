//! The real LobbyGate core (`core_lobbygate::LobbyGate`) with a fake game
//! client and a fake LobbyDaemon.
//!
//! The run uses the wire mode of the simulator: each client packet is a
//! crypted frame, as on a socket. The scripts make the bytes with their own
//! small encoder. They do not use the packet types of the core.
//!
//! # The steps of one fake client
//!
//! Source of the steps: `Client.exe` build 381 (`OnConnect` 0xc979f0; ping
//! timer 0x5d28f0).
//!
//! | Step | Client sends | Crypt | Service answers |
//! | --- | --- | --- | --- |
//! | 1 | `LobbyGate_HelloReq` (cmd 1) | RSA 1024, key of the server | `LobbyGate_HelloOk` (cmd 2), RSA 512, key of the client |
//! | 2 | `LobbyGate_ContentsRuleListReq` (cmd 106) | AES session key | `LobbyGate_ContentsRuleListOk` (cmd 107), fragments |
//! | 3 | `LobbyGate_LoginWithNPTokenReq` (cmd 3) | AES session key | `LobbyGate_LoginWithNPTokenOk` (cmd 4), fragments |
//! | 4 | `LobbyGate_PingReq` (cmd 9) at each 30 s | AES session key | Nothing |
//!
//! The script stops after step 3. The next client step is the character list
//! (cmd 27). LobbyDaemon answers it from the database.
//!
//! # The fake LobbyDaemon ([`LobbyDScript`])
//!
//! | Core sends | Fake LobbyDaemon answers |
//! | --- | --- |
//! | Hello (cmd 1) | `HelloOk` (cmd 2): 1 world, 1 schedule record |
//! | `InitSessionWithNPTokenReq` (cmd 6) | `InitSessionWithNPTokenOk` (cmd 7) with a new client key |
//! | `StartSessionWithNPTokenReq` (cmd 9) | `StartSessionWithNPTokenOk` (cmd 10): fixed bytes |
//!
//! The real LobbyDaemon checks the NP token and reads the account from the
//! database for cmd 7 and cmd 10. The fake one accepts each token.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use contract::entropy::SeqEntropy;
use contract::{
    CloseReason, CryptError, EncodeError, Entropy, Frame, LinkId, ListenerId, PacketCrypt, Reader, Writer,
};
use core_lobbygate::{
    Config, Handshake, HandshakeError, LobbyGate, LobbyGateConfig, MemoryStore, StoreRunner,
};
use crypto::handshake::HandshakeServer;
use crypto::packet_crypt::{HandshakePacketCrypt, SessionPacketCrypt};
use crypto::prng::Prng;

use crate::handshake_client::{ClientKeys, ClientSide};
use crate::script::{ClientCx, ClientScript, LinkCx, LinkScript};
use crate::sim::ServiceSpec;

/// The link to the fake LobbyDaemon.
pub const LOBBY_D_LINK: LinkId = LinkId(1);

/// The packet version of the client and of LobbyGate (`PACKET_VERSION`).
const PACKET_VERSION: i16 = 58;

/// The time between two `LobbyGate_PingReq` packets, in milliseconds.
/// Source: `Client.exe` build 381, 0x5d28f0 (30.0 s).
pub const PING_PERIOD_MS: u64 = 30_000;

const CMD_HELLO_REQ: u16 = 1;
const CMD_HELLO_OK: u16 = 2;
const CMD_LOGIN_WITH_NP_TOKEN_REQ: u16 = 3;
const CMD_LOGIN_WITH_NP_TOKEN_OK: u16 = 4;
const CMD_PING_REQ: u16 = 9;
const CMD_CONTENTS_RULE_LIST_REQ: u16 = 106;
const CMD_CONTENTS_RULE_LIST_OK: u16 = 107;

const LOBBY_D_HELLO: u16 = 1;
const LOBBY_D_HELLO_OK: u16 = 2;
const LOBBY_D_INIT_SESSION_WITH_NP_TOKEN_REQ: u16 = 6;
const LOBBY_D_INIT_SESSION_WITH_NP_TOKEN_OK: u16 = 7;
const LOBBY_D_START_SESSION_WITH_NP_TOKEN_REQ: u16 = 9;
const LOBBY_D_START_SESSION_WITH_NP_TOKEN_OK: u16 = 10;

// LIFT: move to a shared test-vector crate or to `crypto`. Reason: the load
// run needs an RSA key pair for the server and one for the client. These are
// the throwaway test numbers of the `crypto` crate. They protect nothing.
const KAT: &str = include_str!("../../../crypto/tests/data/kat.txt");

/// Gives one number of the test-vector file.
fn kat(name: &str) -> Option<Vec<u8>> {
    let value = KAT.lines().find_map(|line| {
        let (n, v) = line.split_once(" = ")?;
        (n == name).then_some(v.trim())
    })?;
    if value.len() % 2 != 0 {
        return None;
    }
    (0..value.len() / 2)
        .map(|i| u8::from_str_radix(value.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

/// The keys of a run: the key blob of the server and the numbers of the client.
#[derive(Debug)]
pub struct RunKeys {
    /// `[i32 128][modulus][i32 128][private exponent]` for `HandshakeServer::new`.
    pub server_blob: Vec<u8>,
    /// The client numbers.
    pub client: ClientKeys,
}

impl RunKeys {
    /// Reads the test numbers. All fake clients have the same RSA key, the
    /// same generator and the same prime. Each has its own secret.
    #[must_use]
    pub fn load() -> Option<Self> {
        let server_modulus = kat("srv_n")?;
        let mut server_blob = Vec::new();
        for n in [&server_modulus, &kat("srv_d")?] {
            server_blob.extend_from_slice(&i32::try_from(n.len()).ok()?.to_le_bytes());
            server_blob.extend_from_slice(n);
        }
        // `hs_param`: `[i32 64][modulus][i32 16][g][i32 32][p][i32 32][y]`.
        let param = kat("hs_param")?;
        Some(Self {
            server_blob,
            client: ClientKeys {
                server_modulus,
                modulus: kat("cli_n")?,
                exponent: kat("cli_d")?,
                g: param.get(72..88)?.to_vec(),
                p: param.get(92..124)?.to_vec(),
            },
        })
    }
}

thread_local! {
    // LIFT: remove after core-lobbygate does `SetCrypt` in the order of
    // `docs/style/crypto.md`. Reason: the core on main sends `HelloOk` before
    // its one `SetCrypt`, so the reply crypt must come to the listener crypt
    // by a side way. One shard is one thread, and the simulator applies the
    // actions of an event before the next event.
    static REPLY_CRYPT: RefCell<Option<Box<HandshakePacketCrypt>>> = const { RefCell::new(None) };
}

// LIFT: remove after core-lobbygate calls `crypto::handshake` itself.
/// The `Handshake` of the core config, made from `crypto::handshake::HandshakeServer`.
#[derive(Debug)]
struct SimHandshake {
    server: HandshakeServer,
}

impl Handshake for SimHandshake {
    fn set_handshake_parameter(
        &self,
        entropy: &mut dyn Entropy,
        data: &[u8],
        reply: &mut Vec<u8>,
        max_reply: usize,
    ) -> Result<Option<Box<dyn PacketCrypt>>, HandshakeError> {
        let accept = self.server.accept(data, entropy).map_err(|_| HandshakeError)?;
        if accept.reply_param().len() > max_reply {
            return Err(HandshakeError);
        }
        reply.extend_from_slice(accept.reply_param());
        REPLY_CRYPT.with(|c| *c.borrow_mut() = Some(accept.reply_crypt));
        Ok(Some(accept.session_crypt))
    }
}

// LIFT: remove together with `REPLY_CRYPT`.
/// The first crypt of a client session: it opens the hello frame, and it
/// seals the reply with the reply crypt of the handshake.
#[derive(Debug)]
struct ListenerCrypt {
    initial: Box<HandshakePacketCrypt>,
}

impl PacketCrypt for ListenerCrypt {
    fn name(&self) -> &'static str {
        self.initial.name()
    }

    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        self.initial.frame_len(head)
    }

    fn decrypt<'b>(&mut self, wire: &'b mut [u8], scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        self.initial.decrypt(wire, scratch)
    }

    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        match REPLY_CRYPT.with(|c| c.borrow_mut().take()) {
            Some(mut reply) => reply.encrypt(plain, out),
            None => self.initial.encrypt(plain, out),
        }
    }
}

/// Makes the core config. The lead changes this one function when the
/// `Config` of the core changes.
fn core_config(listener: ListenerId, server: HandshakeServer) -> Config {
    Config {
        client_listener: listener,
        lobby_d_link: LOBBY_D_LINK,
        lobby_gate: LobbyGateConfig::default(),
        handshake: Arc::new(SimHandshake { server }),
        // Not a secret: the client gets these bytes in the login reply.
        broadcast_key: Arc::from(*b"keyherekeyhere16"),
    }
}

/// Makes the service spec of a run and the client script. Gives `None` when
/// the crypto code refuses the test numbers.
#[must_use]
pub fn spec(listener: ListenerId, seed: u64) -> Option<(ServiceSpec<LobbyGate>, LobbyGateScript)> {
    let keys = RunKeys::load()?;
    let server = HandshakeServer::new(&keys.server_blob).ok()?;
    let script = LobbyGateScript {
        side: ClientSide::new(&keys.client)?,
    };
    let factory_server = server.clone();
    let next = AtomicU64::new(seed);
    let spec = ServiceSpec::<LobbyGate>::new(core_config(listener, server))
        .with_broadcast()
        .with_jobs(|_| {
            Box::new(StoreRunner(MemoryStore {
                // An empty config: the core uses the default of each rule.
                contents_rule_config: Some("<config></config>".to_owned()),
            }))
        })
        .with_wire(move || {
            let mut entropy = SeqEntropy(next.fetch_add(1, Ordering::Relaxed));
            match factory_server.initial_crypt(&mut entropy) {
                Ok(initial) => Box::new(ListenerCrypt { initial }),
                // The session then closes at its first frame (`BadFrame`).
                Err(_) => Box::new(NoFrames) as Box<dyn PacketCrypt>,
            }
        });
    Some((spec, script))
}

/// A crypt that refuses each frame.
#[derive(Debug)]
struct NoFrames;

impl PacketCrypt for NoFrames {
    fn name(&self) -> &'static str {
        "NO_FRAMES"
    }

    fn frame_len(&self, _head: &[u8]) -> Result<Option<usize>, CryptError> {
        Err(CryptError::INVALID_CODE)
    }

    fn decrypt<'b>(
        &mut self,
        _wire: &'b mut [u8],
        _scratch: &'b mut Vec<u8>,
    ) -> Result<&'b [u8], CryptError> {
        Err(CryptError::DECRYPT)
    }

    fn encrypt(&mut self, _plain: &[u8], _out: &mut Vec<u8>) -> Result<(), CryptError> {
        Err(CryptError::ENCRYPT)
    }
}

/// The sizes of the records that the run keeps for each session, in bytes.
/// The report shows them next to the measured memory.
#[must_use]
pub fn table_bytes() -> Vec<(&'static str, u64)> {
    vec![
        // Source: the test `client_size_is_small` of `core-lobbygate`. The type is private.
        ("core: Client record (ClientTable)", 40),
        (
            "service side: SessionPacketCrypt (heap, after the handshake)",
            size_of::<SessionPacketCrypt>() as u64,
        ),
        (
            "service side: HandshakePacketCrypt (heap, before the handshake ends)",
            size_of::<HandshakePacketCrypt>() as u64,
        ),
        (
            "fake client: SessionPacketCrypt (heap, not in a real server)",
            size_of::<SessionPacketCrypt>() as u64,
        ),
        (
            "fake client: script state (not in a real server)",
            size_of::<LobbyClient>() as u64,
        ),
    ]
}

/// The place of a client in its steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Sent `HelloReq`. Waits for `HelloOk`.
    #[default]
    Hello,
    /// Sent `ContentsRuleListReq`. Waits for all fragments of the list.
    RuleList,
    /// Sent `LoginWithNPTokenReq`. Waits for all fragments of the reply.
    Login,
    /// Logged in. Sends pings.
    Ready,
}

/// The data of one fake client.
#[derive(Debug, Default)]
pub struct LobbyClient {
    phase: Phase,
    /// The Diffie-Hellman secret of this connection.
    secret: u64,
    /// The session crypt, after `HelloOk`.
    crypt: Option<Box<SessionPacketCrypt>>,
    /// True after the first fragment of a reply that has more fragments.
    in_fragments: bool,
}

/// The fake game client. See the module text for its steps.
#[derive(Debug)]
pub struct LobbyGateScript {
    side: ClientSide,
}

impl LobbyGateScript {
    /// Encrypts one packet with the session crypt and sends it.
    fn send(
        state: &mut LobbyClient,
        cx: &mut ClientCx<'_>,
        cmd: u16,
        body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>,
    ) {
        let mut plain = cmd.to_le_bytes().to_vec();
        let mut wire = Vec::new();
        let ok = body(&mut Writer::new(&mut plain, contract::wire::MAX_BODY + 2)).is_ok()
            && state
                .crypt
                .as_mut()
                .is_some_and(|c| c.encrypt(&plain, &mut wire).is_ok());
        if ok {
            cx.send_wire(&wire);
        } else {
            cx.fail();
        }
    }

    /// Step 1: the hello frame.
    fn hello(&self, state: &mut LobbyClient, cx: &mut ClientCx<'_>) -> Option<()> {
        // The secret has 64 bits (the top bit is set), as `Dh::getValue` makes it.
        state.secret = cx.rand() | (1 << 63);
        let param = self.side.hello_param(state.secret)?;
        let mut plain = CMD_HELLO_REQ.to_le_bytes().to_vec();
        let mut w = Writer::new(&mut plain, contract::wire::MAX_BODY + 2);
        w.i16(PACKET_VERSION).ok()?;
        w.blob(&param).ok()?;
        let mut prng = Prng::from_entropy(&mut SeqEntropy(cx.rand())).ok()?;
        let mut wire = Vec::new();
        self.side.seal_hello(&plain, &mut prng, &mut wire)?;
        cx.send_wire(&wire);
        Some(())
    }

    /// The reply of step 1: `HelloOk` with the value of the server.
    fn hello_ok(&self, state: &mut LobbyClient, wire: &mut [u8]) -> Option<()> {
        let frame = Frame::parse(self.side.open_reply(wire)?)?;
        if frame.cmd != CMD_HELLO_OK {
            return None;
        }
        let mut r = Reader::new(frame.body);
        let len = usize::try_from(r.i16().ok()?).ok()?;
        let key = self.side.session_key(state.secret, r.take(len).ok()?)?;
        state.crypt = Some(Box::new(SessionPacketCrypt::with_key(&key).ok()?));
        Some(())
    }

    /// Reads one fragment `[total: i32][chunk]`. Gives true for the last one.
    ///
    /// | Fragment | `total` |
    /// | --- | --- |
    /// | The one fragment of a small packet | The chunk size |
    /// | First of many | The sum of all chunks |
    /// | Middle | -1 |
    /// | Last | 0 |
    fn fragment(state: &mut LobbyClient, body: &[u8]) -> Option<bool> {
        let (total, chunk) = body.split_first_chunk::<4>()?;
        let total = i32::from_le_bytes(*total);
        let last = if state.in_fragments {
            match total {
                0 => true,
                -1 => false,
                _ => return None,
            }
        } else {
            match usize::try_from(total) {
                Ok(n) if n == chunk.len() => true,
                Ok(n) if n > chunk.len() => false,
                _ => return None,
            }
        };
        state.in_fragments = !last;
        Some(last)
    }

    /// One packet from the service after the handshake.
    fn packet(state: &mut LobbyClient, cx: &mut ClientCx<'_>, cmd: u16, body: &[u8]) -> Option<()> {
        match (state.phase, cmd) {
            (Phase::RuleList, CMD_CONTENTS_RULE_LIST_OK) => {
                if Self::fragment(state, body)? {
                    state.phase = Phase::Login;
                    let index = cx.index;
                    Self::send(state, cx, CMD_LOGIN_WITH_NP_TOKEN_REQ, |w| {
                        // NP token (16 bytes), portal account id (16 bytes).
                        w.u64(index)?.u64(!index)?.u64(index)?.u64(0x4E50).map(|_| ())
                    });
                }
            }
            (Phase::Login, CMD_LOGIN_WITH_NP_TOKEN_OK) => {
                if Self::fragment(state, body)? {
                    state.phase = Phase::Ready;
                    // The run is short. A random first delay gives the ping
                    // rate of a server in steady state: sessions / 30 s.
                    let first = 1 + cx.rand_below(PING_PERIOD_MS);
                    cx.wake_in(first);
                }
            }
            _ => return None,
        }
        Some(())
    }
}

impl ClientScript for LobbyGateScript {
    type State = LobbyClient;

    fn on_open(&self, state: &mut LobbyClient, cx: &mut ClientCx<'_>) {
        if self.hello(state, cx).is_none() {
            cx.fail();
        }
    }

    fn on_reply(&self, _state: &mut LobbyClient, cx: &mut ClientCx<'_>, _cmd: u16, _body: &[u8]) {
        // The run has a wire format: the simulator calls `on_wire` only.
        cx.fail();
    }

    fn on_wire(&self, state: &mut LobbyClient, cx: &mut ClientCx<'_>, wire: &[u8]) {
        let mut wire = wire.to_vec();
        let ok = if state.phase == Phase::Hello {
            self.hello_ok(state, &mut wire).map(|()| {
                state.phase = Phase::RuleList;
                Self::send(state, cx, CMD_CONTENTS_RULE_LIST_REQ, |_| Ok(()));
            })
        } else {
            let mut scratch = Vec::new();
            let plain = state
                .crypt
                .as_mut()
                .and_then(|c| c.decrypt(&mut wire, &mut scratch).ok())
                .map(<[u8]>::to_vec);
            plain
                .as_deref()
                .and_then(Frame::parse)
                .and_then(|f| Self::packet(state, cx, f.cmd, f.body))
        };
        if ok.is_none() {
            cx.fail();
        }
    }

    fn on_wake(&self, state: &mut LobbyClient, cx: &mut ClientCx<'_>) {
        if state.phase == Phase::Ready {
            Self::send(state, cx, CMD_PING_REQ, |_| Ok(()));
            cx.wake_in(PING_PERIOD_MS);
        }
    }

    fn on_closed(&self, _state: &mut LobbyClient, cx: &mut ClientCx<'_>, _reason: CloseReason) {
        // The script sends nothing that the core refuses, so each close is a failure.
        cx.fail();
    }

    fn is_ready(&self, state: &LobbyClient) -> bool {
        state.phase == Phase::Ready
    }
}

/// The fake LobbyDaemon. See the module text for its answers.
#[derive(Debug)]
pub struct LobbyDScript {
    /// The next client key.
    next_cli_key: AtomicI64,
}

impl Default for LobbyDScript {
    fn default() -> Self {
        Self {
            next_cli_key: AtomicI64::new(0x7001),
        }
    }
}

/// Writes `payload` as the one fragment of a fragment packet.
fn one_fragment(w: &mut Writer<'_>, payload: &[u8]) -> Result<(), EncodeError> {
    let total = i32::try_from(payload.len()).map_err(|_| EncodeError::TooLong)?;
    w.i32(total)?.put(payload).map(|_| ())
}

/// The payload of `LobbyLobbyGate_HelloOkCmd`: 1 world and 1 schedule record.
fn hello_ok_payload() -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(&1i16.to_le_bytes()); // The world count.
    p.extend_from_slice(&1101i16.to_le_bytes()); // The world id.
    p.extend_from_slice(&1i16.to_le_bytes());
    let name: Vec<u16> = "Loadsim".encode_utf16().collect();
    p.extend_from_slice(&i16::try_from(name.len()).unwrap_or(0).to_le_bytes());
    for unit in name {
        p.extend_from_slice(&unit.to_le_bytes());
    }
    p.extend_from_slice(&[2, 3]);
    p.extend_from_slice(&0x0A00_0001i32.to_le_bytes()); // The address.
    p.extend_from_slice(&0x7F00_0001i32.to_le_bytes()); // The internal address.
    p.extend_from_slice(&10100i16.to_le_bytes()); // The port.
    p.extend_from_slice(&10300i16.to_le_bytes()); // The mobile port.
    p.extend_from_slice(&77i32.to_le_bytes());
    p.extend_from_slice(&[1, 1, 1, 0, 1, 0, 2]);
    // The schedule list: a head of 10 bytes, then 1 record of 0x1E bytes.
    p.extend_from_slice(&[0; 10]);
    p.extend_from_slice(&1i16.to_le_bytes());
    p.extend_from_slice(&[0; 0x1E]);
    p
}

/// The payload of `LobbyLobbyGate_StartSessionWithNPTokenOkCmd`. The real
/// LobbyDaemon fills it from the account database. Here: fixed bytes.
fn start_session_ok_payload(cli_key: i64) -> Vec<u8> {
    let mut p = cli_key.to_le_bytes().to_vec();
    p.extend_from_slice(&[0xC1; 23]);
    p.extend_from_slice(&1i16.to_le_bytes());
    p.extend_from_slice(&[0xC2; 0x14]);
    p.extend_from_slice(&2i16.to_le_bytes());
    p.extend_from_slice(&[0xC3; 2 * 0x1D]);
    p.extend_from_slice(&[0xC4; 0xD]);
    p.extend_from_slice(&[0xC5; 0x14]);
    p
}

impl LobbyDScript {
    fn answer(&self, cx: &mut LinkCx<'_>, cmd: u16, body: &[u8]) -> Option<()> {
        match cmd {
            LOBBY_D_HELLO => {
                let payload = hello_ok_payload();
                cx.send(LOBBY_D_HELLO_OK, |w| one_fragment(w, &payload));
            }
            LOBBY_D_INIT_SESSION_WITH_NP_TOKEN_REQ => {
                // `gateKey`, `npToken` (16), `portalAccountId` (16), `ipAddress` (4).
                let (gate_key, rest) = body.split_first_chunk::<8>()?;
                let ids = rest.get(..32)?;
                let cli_key = self.next_cli_key.fetch_add(1, Ordering::Relaxed);
                cx.send(LOBBY_D_INIT_SESSION_WITH_NP_TOKEN_OK, |w| {
                    w.put(gate_key)?.i64(cli_key)?.put(ids).map(|_| ())
                });
            }
            LOBBY_D_START_SESSION_WITH_NP_TOKEN_REQ => {
                let cli_key = i64::from_le_bytes(*body.first_chunk::<8>()?);
                let payload = start_session_ok_payload(cli_key);
                cx.send(LOBBY_D_START_SESSION_WITH_NP_TOKEN_OK, |w| {
                    one_fragment(w, &payload)
                });
            }
            // Notices with no answer (for example a closed session).
            _ => {}
        }
        Some(())
    }
}

impl LinkScript for LobbyDScript {
    fn connect(&self, link: LinkId) -> bool {
        link == LOBBY_D_LINK
    }

    fn on_packet(&self, _link: LinkId, cx: &mut LinkCx<'_>, cmd: u16, body: &[u8]) {
        if self.answer(cx, cmd, body).is_none() {
            cx.fail();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn side() -> (RunKeys, ClientSide) {
        let keys = RunKeys::load().unwrap();
        let side = ClientSide::new(&keys.client).unwrap();
        (keys, side)
    }

    #[test]
    fn open_reply_gives_the_plain_frame_of_the_test_vector() {
        let (_, side) = side();
        let mut wire = kat("hs_reply_wire").unwrap();
        let plain = kat("hs_reply_plain").unwrap();
        assert_eq!(side.open_reply(&mut wire).unwrap(), &plain[2..]);
        // A frame with the code of the hello is not a reply.
        let mut wire = kat("hs_hello_wire").unwrap();
        assert!(side.open_reply(&mut wire).is_none());
    }

    #[test]
    fn hello_param_has_the_layout_of_the_test_vector() {
        let (_, side) = side();
        let param = side.hello_param(0x8000_0000_0000_0001).unwrap();
        let vector = kat("hs_param").unwrap();
        assert_eq!(param.len(), vector.len());
        // All but the last 32 bytes (the value of the secret) are equal.
        assert_eq!(param[..128], vector[..128]);
    }

    #[test]
    fn the_two_sides_get_the_same_session_key() {
        let (keys, side) = side();
        let server = HandshakeServer::new(&keys.server_blob).unwrap();
        let mut entropy = SeqEntropy(7);
        let secret = 0xC0FF_EE00_1234_5678;

        // Hello: the client seals, the first crypt of the server opens.
        let mut plain = CMD_HELLO_REQ.to_le_bytes().to_vec();
        plain.extend_from_slice(&[9, 8, 7]);
        let mut prng = Prng::from_entropy(&mut entropy).unwrap();
        let mut wire = Vec::new();
        side.seal_hello(&plain, &mut prng, &mut wire).unwrap();
        let mut initial = server.initial_crypt(&mut entropy).unwrap();
        assert_eq!(initial.frame_len(&wire), Ok(Some(wire.len())));
        let mut scratch = Vec::new();
        assert_eq!(initial.decrypt(&mut wire, &mut scratch).unwrap(), plain);

        // Reply: the server seals with the client key, the client opens.
        let mut accept = server
            .accept(&side.hello_param(secret).unwrap(), &mut entropy)
            .unwrap();
        let mut wire = Vec::new();
        accept.reply_crypt.encrypt(&[2, 0, 5, 5], &mut wire).unwrap();
        assert_eq!(side.open_reply(&mut wire).unwrap(), [2, 0, 5, 5]);

        // Session: a packet of the client opens on the server, and back.
        let key = side.session_key(secret, accept.reply_param()).unwrap();
        let mut client = SessionPacketCrypt::with_key(&key).unwrap();
        let mut wire = Vec::new();
        client.encrypt(&[9, 0, 1, 2, 3], &mut wire).unwrap();
        let server_crypt = &mut accept.session_crypt;
        assert_eq!(server_crypt.frame_len(&wire), Ok(Some(wire.len())));
        assert_eq!(
            server_crypt.decrypt(&mut wire, &mut scratch).unwrap(),
            [9, 0, 1, 2, 3]
        );
        let mut wire = Vec::new();
        server_crypt.encrypt(&[4, 0, 6], &mut wire).unwrap();
        assert_eq!(client.decrypt(&mut wire, &mut scratch).unwrap(), [4, 0, 6]);
        // A different secret gives a different key.
        assert_ne!(side.session_key(secret ^ 2, accept.reply_param()).unwrap(), key);
    }

    #[test]
    fn fragment_reads_one_and_many() {
        let mut state = LobbyClient::default();
        let f = |state: &mut LobbyClient, total: i32, chunk: usize| {
            let mut body = total.to_le_bytes().to_vec();
            body.resize(4 + chunk, 0);
            LobbyGateScript::fragment(state, &body)
        };
        assert_eq!(f(&mut state, 5, 5), Some(true));
        assert_eq!(f(&mut state, 9, 4), Some(false));
        assert_eq!(f(&mut state, -1, 3), Some(false));
        assert_eq!(f(&mut state, 0, 2), Some(true));
        assert_eq!(f(&mut state, 3, 4), None);
        assert_eq!(f(&mut state, -1, 4), None);
        assert_eq!(LobbyGateScript::fragment(&mut state, &[1, 2]), None);
    }
}
