# Style

This document is the full guide for code in this repo. An agent with no other context must be able to port a new C++ function from bns-lift `src/` in the same style. `ARCHITECTURE.md` gives background (crate graph, data flow). You do not need it to port a function.

Language of all docs and comments: ASD-STE100 (short sentences, active voice, one instruction per sentence).

The rules give the target state. Some code on `main` is older. When code and a rule differ, obey the rule.

## 1. Design choices and why

| Choice | Why |
| --- | --- |
| **Thread-per-core shards.** A session lives on one shard. Its state is plain `&mut self` data. | No locks and no atomics on the hot path. No other thread can change the state during a call. |
| **Sans-IO cores.** A core is a `contract::Service`: event in, actions out. It has no sockets, no clock, no threads, no blocking calls. | The same code runs in unit tests, packet replay, fuzz and the load simulator. A test is a list of events and a list of expected actions. |
| **Zero-copy codec.** A decoded packet borrows the receive buffer (`&'a [u8]`, `WStr<'a>`). Encode writes into the shard arena. | No heap allocation per packet. A relay of a client string is a copy of bytes. |
| **Generational session ids.** `SessionId` = shard + slot + generation. | Fixed memory per session. A late message for a closed session never reaches a new session in the same slot. |
| **Typed messages, bounded queues.** Cross-shard work is a `Post` of a core `Msg` enum. Blocking work is a `Job`. | The compiler checks every message. A full queue slows the sender; memory does not grow. |
| **Errors as values.** One `thiserror` enum per crate. No panic on peer data. | A bad packet can close one session. It can never stop the daemon. |
| **PDB names.** Each item that has a PDB name uses it, in Rust case. | A reader goes from Rust to the C++ lift and to IDA with one search. |
| **Newtypes for wire enums.** `pub struct LobbyGateFailReason(pub u16)` with PDB constants. | A daemon can relay a value that we do not know. A Rust `enum` rejects it. |
| **One packet crate.** All packet types, command ids and fragment code are in `proto`. | Two daemons that talk use the same type. A format has one definition and one byte test. |
| **Two clocks.** `cx.now` (`Millis` from daemon start) and `cx.wall` (`UnixTime`). | Waits do not jump when the system date changes. Tests set the two clocks. |

Crates: `contract` (traits, wire, test harness), `proto` (packets), `crypto` (packet crypts, handshake), `bloodlib` (C++ BloodLib parts: XML config, time, tables), `shared` and `economy` (C++ code that two or more daemons share), `core-*` (one daemon each), `net` and `runtime` (sockets, shards, timers, jobs), `host-headless` (the executables), `loadsim` (load simulator).

## 2. Code rules

### R1. Names: PDB name in Rust case, PDB name in the doc comment

Convert mechanically. Do not shorten. Remove a leading `_` of a C++ member.

| PDB | Rust |
| --- | --- |
| `HandleLobbyGate_ContentsRuleListReq` (function) | `handle_lobby_gate_contents_rule_list_req` |
| `CliSession::UpdateBotScore` (method; the class has a Rust type) | method `update_bot_score` in `impl CliSession` |
| `ClientSessionHandler::PacketHandler` (method of a static handler class with no Rust type) | free function `client_session_handler_packet_handler` |
| `Client::_gateKey` (member) | `gate_key` |
| `ContentsRuleConfig` (class) | `ContentsRuleConfig` |
| `LobbyGate_ContentsRuleListReqCmd` (command) | packet type `LobbyGateContentsRuleListReq` |
| `LobbyGateFailReason` (enum) | `pub struct LobbyGateFailReason(pub u16)` |
| `LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED` (enum value) | associated const, same name |

```rust
// Bad: new name, no PDB link.
fn rule_list(&mut self) { .. }

// Good:
/// PDB: `HandleLobbyGate_ContentsRuleListReq` (LobbyGate 0x142e0).
pub(crate) fn handle_lobby_gate_contents_rule_list_req(&mut self, ..) { .. }
```

The doc line gives the executable and the address. Take the two from the comment above the C++ function. An enum value or a constant has no address: write `/// PDB: \`LOBERR_INVALID_PARAMETER\`.`

### R2. Markers

| Marker | Use |
| --- | --- |
| `// LIFT:` | A name or shape that has no PDB source (inlined code, a new helper, a table that replaces a C++ pointer). Also C++ code that the Rust code drops on purpose (a lock that the shard owns already, a `this != nullptr` test). Give the reason and the address. |
| `// ❓` | An open question. Remove it when the C++ lift, the PDB or IDA settles it. |
| `// BUG(fixed):` | A C++ `// BUG:` that we fix. Format: `<address>: <old behaviour>. Fix: <new>. Client sees: <same / difference>.` |
| `// PARITY:` | Code that looks odd only to keep the client-visible behaviour (order, timing, codes, wrap). |

```rust
// Bad: a literal with no source.
if now - last_send_time >= 30000 { .. }

// Good:
// LIFT: no PDB name. The literal 30000 is in HandleLobbyGate_ContentsRuleListReq (0x142e0).
const CONTENTS_RULE_LIST_INTERVAL_MS: i64 = 30_000;
```

### R3. No panic on peer data

The lints deny `unwrap`, `expect`, `panic!` and `todo!`. Do not index (`buf[0]`) or slice (`&buf[..n]`) peer data. Use `get`, slice patterns and the `Reader`. For arithmetic on a peer value use `checked_*`, `wrapping_*` or `saturating_*`. Select the one that gives the C++ result and mark it `// PARITY:`.

```rust
// Bad: a short packet stops the shard.
let cmd = u16::from_le_bytes([buf[0], buf[1]]);
let total = price * count;

// Good:
let [lo, hi, ..] = *head else { return Ok(None) };
let req: LobbyGateHelloReq = frame.decode()?;
let total = price.saturating_mul(count); // PARITY: the C++ clamps here (0x...).
```

### R4. State: the shard owns it; no locks

A C++ global or singleton becomes a field of the service struct. Each shard has one copy. State that must have one copy (a market, a daemon link) lives on one home shard. The other shards ask by `Post`.

```rust
// Bad:
struct LobbyGate { clients: Arc<Mutex<HashMap<SessionId, Client>>> }

// Good: a slot table that the shard owns (`core-lobbygate/src/client.rs`).
pub(crate) struct ClientTable { slots: Vec<Option<Client>> }
```

| Case | Rule |
| --- | --- |
| Per-session state on a client listener | A slot table: index with `session.slot()`, keep the `SessionId` in the entry, and compare it on each read. An old id then finds nothing. |
| Per-session state on a daemon port (few sessions) | A `HashMap<SessionId, _>` is permitted. |
| C++ `_lock` that guards a wait for the database | A `busy: bool` in the entry (`core-marketdealer/src/sale_context.rs`). A second request sees `busy` and gets the C++ answer for a held lock. |
| C++ `_lock` around plain field reads and writes (no wait) | Remove the lock. Write `LIFT: no lock; the shard owns <state> (C++ <lock>, <address>)` in the doc comment. |
| Read-only data for all shards (a cached packet) | `Arc<[u8]>`. Each shard keeps a clone. A reload is a `Msg` to all shards. |

Cross-shard calls go through one helper for each core. The helper calls the handler directly when the target is this shard. A host with one shard then has no message hop.

```rust
// Bad: a self-post adds one hop, and a test needs a pump.
cx.post(Address::Shard(owner), msg);

// Good (`core-cachegate/src/cache_gate.rs`, `core-postoffice/src/post_office_daemon.rs`):
pub(crate) fn route(&mut self, cx: &mut CgCx<'_>, shard: ShardId, msg: Msg) {
    if shard == cx.shard.id {
        self.on_message(cx, Origin::Shard(shard), msg);
    } else {
        cx.post(Address::Shard(shard), msg);
    }
}
```

- Find the owner with `cx.shard.owner_of(key)`. Use the key that the C++ map uses.
- `Address::AllShards` includes the sender. The message handler ignores the copy from its own shard when the sender did the work already.
- Check `Origin` in the message handler. A job result comes from `Origin::Job`, a host command from `Origin::Host`. Ignore a message from a wrong origin.
- A late message for a closed session must find no state (the slot table rule) and must undo its work (free the key, give the lock back).
- `Msg` must be `Clone + Send`. Keep it small: ids and plain data. Put a large payload in a `Box` (lint `large_enum_variant`).

### R5. No I/O and no clock in a core

```rust
// Bad:
let now = std::time::Instant::now();
let date = std::time::SystemTime::now();
std::thread::sleep(Duration::from_millis(100));
let rows = db.query("..")?;

// Good:
let now = cx.now.as_i64();                              // GetTickCount64() - StartSystemTick64
let date = cx.wall.0;                                   // _time64(): Unix seconds
cx.set_timer_in(token, 100);                            // wait = Event::Timer later (R7)
cx.job(Job::LoadContentsRuleConfig);                    // file or database = job, result = Msg later
```

| C++ | Rust |
| --- | --- |
| `GetTickCount64()`, `timeGetTime()`, a wait, a cooldown | `cx.now` (`Millis`). Methods: `as_i64()`, `since(earlier)`, `+ ms`. |
| `_time64()`, a date in a packet or in a database row | `cx.wall` (`UnixTime`, seconds). Do not put a start time in `Config`. Do not compute the date from `cx.now`. |
| `rand()`, a random key | `cx.entropy`. |
| A file read at start | A job, or text that the host puts in `Config`. |

In a test, `cx.wall` is `UnixTime::TEST_START` (2019-01-01) plus the harness time.

### R6. Blocking work is a job with two halves

Split the C++ function at the blocking call. The first half ends with `cx.job(..)`. The second half is a new function `<pdb_name>_done` that the message handler calls.

```rust
// Bad: the handler waits for the database.
let id = self.db.register_post(&post)?;

// Good (`core-postoffice/src/world_packet_handler.rs`):
// The C++ calls `usp_RegisterPost` here and waits. The reply goes out in `register_post_done`.
Ok(post) => cx.job(Job::RegisterPost { origin, post }),

// In the message handler:
Msg::RegisterPostDone { origin, post, result } => self.register_post_done(cx, origin, post, result),
```

| Part | Rule |
| --- | --- |
| `Job` enum | One variant for each stored procedure or file. Doc line: `/// PDB: <class>::<method> (<procedure>)`. The job carries all data that the second half needs (session, transaction id, the request). The second half does not trust old core state: it looks up the session again. |
| Store trait | One method for each procedure. Bound `Send + 'static`. It returns the C++ result code as a newtype, not a Rust error text. |
| Runner | `pub struct StoreRunner<T>(pub T)` implements `contract::JobRunner<Core>`: `fn run(&mut self, job) -> Option<Msg>`. `None` = no answer. The host gives one runner to each job thread. |
| Test store | `MemoryStore` in the core crate. Tests and the load simulator use it. |
| Names | `<X>Store`, `StoreRunner`, `MemoryStore` (`core-lobbygate/src/store.rs`, `core-postoffice/src/post_office_db.rs`). |
| Order | Two jobs can end in a different order. When the C++ order is important, start the second job in the `_done` of the first job. |

### R7. Timers: one token layout per core

A `TimerToken` is a `u64`. Bits 63..56 give the kind. The low bits give the session slot or an id. Write the layout once in `lib.rs`.

```rust
// Bad: the token has no kind. Two timers of one session collide.
cx.set_timer_in(TimerToken(u64::from(session.slot())), 10_000);

// Good (`core-lobbygate/src/lib.rs`, `lobby_gate.rs`):
// LIFT: no PDB name. Timer token kinds: bits 63..56 = kind, bits 31..0 = session slot.
/// PDB: `ClientSessionTimerJob`.
pub(crate) const KIND_CLIENT_SESSION_TIMER_JOB: u64 = 1 << 56;
cx.set_timer_in(TimerToken(KIND_CLIENT_SESSION_TIMER_JOB | u64::from(session.slot())), delay_ms);
```

- A new timer with the same token replaces the old one. `cx.out.cancel_timer(token)` removes it.
- A timer can fire after the session closed. The timer handler looks up the slot and stops when the entry is empty or is a new session.
- A C++ timer that repeats sets itself again in its handler, after the work, as the C++ does.

### R8. Packets: types in `proto`, made with the macros

A core has no packet definitions and no raw command numbers. A core names no client packet type: the client wire is in `proto::client` (R18). Add a missing packet to the `proto` module of its command enum (`lobby_gate`, `lobby_lobby_gate`, `cache_gate`, `cache_economy`, `post_office`, `post_office_service`, `smart_coupon`, `smart_coupon_manager`, `market_manager`). A `packets.rs` in a core is temporary. Do not add to it.

```rust
// Bad: raw bytes and a raw command in a handler.
cx.out.send_with(session, 0x6C, |w| w.u16(0xEA).map(|_| ()))?;

// Good, in `proto/src/lobby_gate.rs`:
packet! {
    /// Site: `LobbyGate/LobbyGatePacketHandler.cpp`, `HandleLobbyGate_ContentsRuleListReq` (send).
    pub struct LobbyGateContentsRuleListFail: "LobbyGate_ContentsRuleListFailCmd"
        = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_LIST_FAIL_CMD, "hE" {
        /// C++: `reason`.
        pub reason: LobbyGateFailReason,
    }
}

// Good, in the core:
let reason = LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED;
cx.send(session, &LobbyGateContentsRuleListFail { reason })?;
```

The string after the command (`"hE"`) is the C++ format string of the `Send` or `Decompose` call, copied exactly. The macro makes `Command`, `Encode`, `Decode` and `Fields` (`Fields::FORMAT` is the string). A test compares the field types with the string, so a wrong width does not compile into a passing test. `/// Site:` gives the C++ file and function. `/// C++:` gives the C++ argument of each field.

| Format | Rust field type |
| --- | --- |
| `h` (first) | The command. No field. |
| `h` | `i16` |
| `E` | The fail-reason newtype (`u16`) |
| `u`, `U` | `u16` |
| `c`, `Q` | `u8` (`i8` for a C++ `signed char`) |
| `d`, `i` | `i32` |
| `q` | `i64` (`u64` for a key, a token or an id that the C++ keeps unsigned) |
| `o` | `[u8; 16]` (a GUID) |
| `s` | `WStr<'a>` (UTF-16LE with a `u16` unit count) |
| `b`, `K` | `&'a [u8]` (a blob with a `u16` length) |
| `C` .. `;` | `Repeat<'a, T>` with a `record!` type `T` (`Repeat::Items(&items)` to send, `iter()` to read); in a fragment packet, the repeat calls below |
| no character | `Rest<'a>`: all bytes to the end of the body (a C++ `Packet::Add` relay) |

| Macro | Use |
| --- | --- |
| `packet!` | One packet in one frame. |
| `record!` | A group of fields with no command: one item of a repeat, or a part of a fragment packet. |
| `fragment_head!` | The fixed fields at the start of a fragment packet. |
| `command_ids!`, `fail_reasons!` | The id newtypes in `<module>/ids.rs`. Do not edit them. Run `tools/gen_ids.py <bns-lift/src/Server>` from `crates/proto`. |

Field options: `pub name: WStr<'a> [max 32]` gives the limit of the C++ receive buffer (a buffer of 33 units holds 32). A longer field is a decode error. `[reserve N]` on a fragment part copies a C++ `Reserve(N)` call.

Each packet has a byte test in its module: `check(command_name, &packet, &bytes)` (also `check_record`, `check_fragment`). Compute the bytes by hand from the format string.

**Send and decode.**

| Need | Call |
| --- | --- |
| Send a packet | `cx.send(session, &packet)?` |
| Decode in a handler | `let req: T = frame.decode()?;` (the views borrow the frame) |
| Send a cached plain frame (`[cmd][body]`) | `cx.out.send_frame(session, frame)?` |
| Read fields one at a time | `frame.reader()`; `Reader` has `wstr_max`, `blob_max`, `take`, `bytes16` and the integers |
| Largest body of one frame | `contract::wire::MAX_BODY` (3996). A larger packet is a fragment packet. |

**Fragment packets.** A C++ format that starts with `"hi"` and a send through `FragmentPacket` is a fragment packet: one logical packet in one or more frames. Use `proto::fragment`. Call the methods in the C++ order: the frame breaks depend on it.

```rust
// Bad: one frame. A long list fails with an encode error.
cx.send(session, &Ok { items: Repeat::Items(&items) })?;

// Good: the compose order is in the doc comment of the `fragment_head!` type.
let mut p = FragmentPacket::new(LobbyGateGetWorldInfoListOk::CMD);
p.compose(&head)?;
p.start_repeat()?;
for item in items {
    p.compose(item)?;
    p.inc_repeat_count()?;
}
p.pop_repeat_count()?;
p.send(cx.out, session)?;
```

Receive: keep one `FragmentPacketConcatenater` for each session or link. Call `add(frame.cmd, frame.body)`. `FragmentAdd::More` = wait. `FragmentAdd::Completed(bytes)` = decode the head and the parts from `bytes`; read a repeat count with `fragment::repeat_count(&mut r)`. Call `clear()` when the session closes. Set a size limit for peer data (`Config::max_fragment_packet_size` in `core-cachegate`).

### R9. Handlers and dispatch

One Rust function for each C++ handler. The dispatch is a `match` on the `CMD` constants, in the C++ check order (state check first when the C++ does it first).

```rust
// Bad: a bool hides the cause; a raw number hides the packet.
fn handle(&mut self, cmd: u16, body: &[u8]) -> bool { match cmd { 0x6A => .., _ => false } }

// Good (`core-lobbygate/src/client.rs`):
match frame.cmd {
    LobbyGatePingReq::CMD => return self.handle_lobby_gate_ping_req(session),
    LobbyGateContentsRuleListReq::CMD => return self.handle_lobby_gate_contents_rule_list_req(cx, session),
    _ => {}
}
```

| C++ | Rust |
| --- | --- |
| Handler returns `true` | `Ok(())` |
| Handler returns `false` | `Err(HandlerError::..)`. The caller in `Service::handle` logs the error and closes the session. |
| Handler sends a fail packet and returns `true` | Send the fail packet, then `Ok(())`. The session stays open. |
| `Decompose` fails | Do what the C++ does at that site: return `false` (use `?`), or send its fail packet, or only write its log. |
| No handler for the command | `Err(HandlerError::UnknownCommand(cmd))` |
| `session->Close()` after a handler `false` | `cx.close(session, CloseMode::Graceful)`. BloodLib calls `close(false)`: queued sends go out first. |
| A session on a listener or link that the core does not know | `cx.close(session, CloseMode::Abort)` |
| `OnAccept`, `OnConnect`, `OnClose` | `Event::Accepted`, `Event::Connected`, `Event::Closed`. Name the functions after the C++ methods: `client_session_handler_on_accept`. |

Handler signature: `fn handle_x(&mut self, cx: &mut Cx<'_, Msg, Job>, session: SessionId, frame: Frame<'_>) -> Result<(), HandlerError>`. Omit an argument that the function does not use. A crate can give the context a short alias (`pub(crate) type CgCx<'a> = Cx<'a, Msg, Job>;`).

Log a decode failure with the C++ text before the `?`:

```rust
let notify: LobbyLobbyGateKickNotify = frame.decode().inspect_err(|_| {
    tracing::error!("[lobbyd], decompose fail,KickNotify");
})?;
```

### R10. Crypt, links and listeners

The host sets the first crypt of each port. The core changes it only at the handshake.

| Need | Rule |
| --- | --- |
| First crypt of a listener or a link | In the host `bin`: `StackLauncher::new(make_jobs).listener_crypt(ListenerId(n), factory).link_crypt(LinkId(n), factory)`. A factory is `net::CryptFactory` = `Arc<dyn Fn() -> Box<dyn PacketCrypt> + Send + Sync>`. |
| Crypt types (`crypto`) | `NoPacketCrypt`, `HandshakePacketCrypt`, `SessionPacketCrypt`, `BroadcastPacketCrypt`, `TrustedPacketCrypt` (daemon links). |
| Client handshake | `crypto::handshake::HandshakeServer`. Write the key path in `Config`, never the key. Write `keyhere` in docs and tests. |
| Change of crypt (`Session::completeHandshake`) | Send the reply first, then `cx.out.push(Action::SetCrypt { session, crypt })`. A send before the action uses the old crypt. |
| One encrypted packet for many sessions (`BroadcastPacketCrypt`) | Encrypt once into an `Arc<[u8]>`. Then `cx.out.push(Action::SendRaw { session, wire })` for each session. `SendRaw` bytes get no more encryption. |
| Open a daemon link (`Channel::MakeSession`) | `cx.out.push(Action::Connect { link })` at `Event::Start`, on the home shard of the link. |
| Link is down | The runtime connects again. `Event::Connected { first: false, .. }` is a reconnect. Do not push `Connect` again after `Event::Closed` or `Event::ConnectFailed`. |
| `Session::StopReconnect` | `Action::StopReconnect { link }`. A later `Connect` starts the link again. |
| `Network::ClosePort` | `Action::CloseListener { listener }`. It closes the listener of this shard. Post a `Msg` to all shards to close the port. |
| Send to a daemon link from a shard that does not own it | `route` a `Msg` to the home shard. The home shard sends on the link session. |
| Stop the daemon | `Action::Shutdown`. |

```rust
// Bad: the reply goes out with the new crypt. The client cannot read it.
cx.out.push(Action::SetCrypt { session, crypt });
cx.send(session, &LobbyGateHelloOk { handshake_data: &self.scratch })?;

// Good (`core-lobbygate/src/lobby_gate_packet_handler.rs`):
cx.send(session, &LobbyGateHelloOk { handshake_data: &self.scratch })?;
cx.out.push(Action::SetCrypt { session, crypt });
```

### R11. Config

`Service::Config` is plain data: listener ids, link ids, limits, parsed options. The core does not read files. For a C++ `XmlCfgDef` table use `bloodlib::daemon_config`: copy the table (name, type, default, limits) and call `load(DEFS, text, config_name)`. Read values with `int(name)`, `int64(name)`, `bool(name)`, `ip(name)` and `text(name)`; each gives an `Option`. Keep the C++ defaults and limits.

```rust
// Bad: a hand parser with new defaults.
let port = text.split("port=").nth(1).and_then(|s| s.parse().ok()).unwrap_or(8000);

// Good:
let cfg = bloodlib::daemon_config::load(DEFS, &text, "lobbygate")?;
let port = cfg.int("port");
```

A new executable is a file in `crates/host-headless/src/bin/`. It makes the core `Config` from the host config, makes one `StoreRunner` for each job thread, and starts a `StackLauncher`. `crates/host-headless/tests/stack_launch.rs` shows the full wiring.

### R12. Errors

One `thiserror` enum for each crate, in `error.rs`. Each variant has a doc line with its C++ source (a log text or a `false` return).

```rust
// Bad:
fn handle(..) -> Result<(), String>
fn handle(..) -> anyhow::Result<()>

// Good (`core-lobbygate/src/error.rs`):
#[derive(Debug, thiserror::Error)]
pub enum HandlerError {
    #[error("decode: {0}")]
    Decode(#[from] DecodeError),
    #[error("encode: {0}")]
    Encode(#[from] EncodeError),
    #[error("unknown session {0}")]
    UnknownSession(SessionId),
    /// `handle fail, no such cmd` (LobbyGate 0x9660).
    #[error("unknown packet command {0}")]
    UnknownCommand(u16),
}
```

A result code that goes to a peer or comes from a stored procedure is a newtype with PDB constants, not an error variant.

The C++ pattern "set a thread-local error (`TLobbyError = X`), then `return false`" becomes `return Err(Code::X)`. The function returns `Result<T, Code>` with the newtype of that code (`core-lobbydaemon/src/cli_session.rs`, `CliSession::update_bot_score`).

### R13. Logs keep the C++ text

Use `tracing`. Keep the C++ text and its tag (`[lobbygate]`). Move each `%` argument to a field. Map the level: `LT_TRACE` → `trace!`, `LT_DEBUG` → `debug!`, `LT_NOTICE` → `info!`, `LT_ERROR` → `error!`. Do not use `println!` (lint). Do not log a key, a token or a password.

```rust
// C++:
// Log::Write(Log::LT_DEBUG, HANDLER_FILE, 52, L"[lobbygate], sent LobbyGate_ContentsRuleListFail, SessionId:0x%I64X, reason:%d", ..);

// Bad: new text, and a String for each packet.
tracing::debug!("{}", format!("rate limit hit for {session:?}"));

// Good:
tracing::debug!(session = %session, reason = reason.0, "[lobbygate], sent LobbyGate_ContentsRuleListFail");
```

| Case | Rule |
| --- | --- |
| Message text | Keep the C++ text up to the first `, <label>:%` part. Drop the argument parts. Keep a typo in the kept text. A typo in a dropped part needs no note. |
| Field names | The Rust names of the values (`session`, `cli_key`, `cli_state`), not the C++ labels. |
| One value printed as two `%` parts (`cli-state:%d.%d`) | One field. Use `%` (Display) when the type prints the C++ form. |

### R14. No allocation on the hot path

```rust
// Bad: a String and a Vec for each packet.
let name: String = req.name.to_string_lossy();
let mut body = Vec::new();

// Good: views, the shard arena, and a scratch buffer that the service owns.
let name: WStr<'_> = req.name;
cx.send(session, &LobbyGateHelloOk { handshake_data: &self.scratch })?;
```

- `to_string_lossy` is for logs on error paths and for state that lives long. Compare with `WStr::eq_str` or `units()`.
- State that lives long can allocate once when the entry is made.
- Build a packet that many sessions get once, keep it as `Arc<[u8]>`, and send the frames again.
- A buffer that a hot path needs is a field of the service (`self.scratch`). Clear it, do not drop it.
- Give each queue and each list of peer data a limit from `Config` or a C++ constant.

### R15. Module layout follows the C++ files

One Rust module for each C++ `.cpp` file, in snake case. Example:

```
crates/core-lobbygate/src/
  lib.rs                          // Service impl, Config, Msg, timer kinds, message handler
  client.rs                       // Client.cpp: session table, client dispatch
  lobby_gate_packet_handler.rs    // LobbyGatePacketHandler.cpp
  lobby_d_packet_handler.rs       // LobbyDPacketHandler.cpp
  contents_rule_config_definition.rs
  store.rs                        // Job, Store, StoreRunner, MemoryStore
  error.rs
  tests.rs                        // service tests
```

Each module starts with a `//!` line that names the C++ file. Code that two daemons share in the C++ goes to `shared` or `economy`, BloodLib code to `bloodlib`. Before you write a helper, search these crates and `contract`: do not make a second copy.

### R16. Visibility, `unsafe`, lints, format

| Topic | Rule |
| --- | --- |
| Visibility | `pub` only for the crate API (the service, `Config`, `Msg`, `Job`, the store items, the error). Inside a crate use `pub(crate)`. Lint: `unreachable_pub`. |
| Docs | Each item has a doc comment (lint `missing_docs`). The first line is the `PDB:` line or the `LIFT:` reason. |
| Casts | No `as` that can lose bits (lint `cast_possible_truncation`). Use `u64::from(x)`, `u16::try_from(x)`. Mark a C++ cut `// PARITY:` and use `wrapping` code or `to_le_bytes`. |
| `unsafe` | Only in `runtime` and `crypto`. Each block is small and has `// SAFETY:` with the reason. All other crates have `#![forbid(unsafe_code)]`. |
| `#[allow(..)]` | Only with a comment that gives the reason. |
| A function whose C++ caller is not ported yet | `pub(crate)` and `#[cfg_attr(not(test), expect(dead_code, reason = "caller <PDB name> not ported"))]`. The tests call the function, so the lint fires only in the non-test build. The `expect` fails when the caller arrives; remove it then (`core-lobbydaemon/src/cli_session.rs`, `update_bot_score`). |
| Format | `cargo fmt --all` (edition 2024, `max_width = 110` in `rustfmt.toml`). rustfmt decides each line break. Do not format by hand. |

```rust
// Bad:
let slot = session.slot() as usize;

// Good:
let slot = usize::try_from(session.slot()).unwrap_or(usize::MAX);
```

### R17. Tests

| Crate kind | Test form |
| --- | --- |
| core | `contract::testing::Harness`: events in, `Recorded` actions out. One test for each C++ branch (ok, each fail reason, each guard, each fixed bug). |
| proto | A fixed byte vector for each packet (`check`). |
| crypto | Known-answer vectors from the C++ lift. |
| net, runtime | State-machine tests with no sockets; a few socket tests on localhost. |

Service tests are in `src/tests.rs` (`src/tests/<group>.rs` when the file is large). A test of one module with no service is in that module. A function with no actions (a state change, a check) gets a module test that checks the return value and the state after the call. Test name: `<rust_function>_<case>`, with the Rust name of R1 (a method has no class prefix).

| Harness call | Use |
| --- | --- |
| `Harness::<Core>::new(&config)`, `with_shard(&config, shard_info)` | Make a service. `with_shard` gives a shard id and count for cross-shard tests. |
| `h.packet(session, cmd, &body)` | Feed one plain packet. It returns the `Records`. |
| `h.feed(event)` | Feed another event: `Accepted`, `Closed`, `Timer`, `Message`. |
| `h.advance(ms)` | Move `cx.now` and `cx.wall`. It fires no timers: feed `Event::Timer { token }` yourself. |
| `h.with_cx(\|service, cx\| ..)` | Call a core function that is not an event handler. It returns the value and the `Records`. |
| `testing::session(n)` | A `SessionId` with slot `n`. |
| `Recorded::Job { .. }` | The harness does not run jobs. Run the job on a `StoreRunner(MemoryStore)` and feed the answer as `Event::Message { from: Origin::Job, msg }`. |

```rust
// Bad: the test passes when the core also sends a wrong second packet.
assert!(recs.iter().any(|r| matches!(r, Recorded::Send { cmd: 0x6C, .. })));

// Good: compare the full list. Compute the body bytes by hand from the format string.
assert_eq!(recs, [send(s, 0x6C, vec![0xEA, 0])]);
```

Small helpers at the top of `tests.rs` (`send`, `close`, `accept`, `in_service`) keep each test short. Do not build the expected bytes with the encoder under test.

### R18. Client wire: through a `ClientDialect`

The client wire changes with the client build. The server logic does not. So a core names no client wire type. `proto::client` has the seam:

| Item | Rule |
| --- | --- |
| Client packets | A core reads `ClientMsg` from `dialect.decode(frame)` and sends `ServerMsg` through `dialect.encode`. It never names a `proto::lobby_gate` type or a client command number. |
| Dialect | One `ClientDialect` for each client listener (`Config::client_listener`). The core gets it from the listener of the session. No global dialect. A GM dialect is a separate listener with separate sessions. GM commands run only for accounts with builder rights. |
| Content ids | A content id is a newtype in `proto::client::ids` (`RaceId`, `JobId`, `WorldId`, `ItemId`, ...). Give the C++ source and type in its doc. |
| 2019-only content | Before a core sends 2019-only content (a class, a zone, an item), it asks `dialect.caps()` (`ClientCaps`). |
| New client packet | Add a variant to `ClientMsg` or `ServerMsg`. Then add it to each dialect, with a byte test for each. |
| Shared code | A dialect encodes only the messages that it changes, and sends all other messages to the `pub(super)` functions of the reference dialect (`kr167` calls `r2019::encode`). |
| Server-to-server | LobbyD bytes go into `ServerMsg` raw (`lobby_d`, or `lobby_d_cmd` + `body`). The dialect reads them, so it can write a different client layout. |

```rust
// Bad: the core names a 2019 client packet and its command.
cx.send(session, &LobbyGateLoginWithNPTokenFail { reason })?;
let cmd = switch_cmd_lobby_gate_to_lobby_daemon(frame.cmd);

// Good: neutral messages. The dialect of the listener does the wire.
self.send_client_msg(cx, session, &ServerMsg::LoginWithNPTokenFail { reason })?;
match self.dialect.decode(frame) {
    Ok(ClientMsg::Bypass { lobby_d_cmd, body }) => self.handle_lobby_gate_bypass_packet(cx, &client, lobby_d_cmd, body),
    // ...
}
```

## 3. Recipe: port one C++ function

1. Find the function in bns-lift `src/`. Read its comment lines: address, `// BUG:`, `// LIFT:`, `// ❓`. A line `#pragma comment(linker, "/INCLUDE:...") // LIFT: keep until the caller is lifted` means that the C++ caller is not lifted. Port the function alone and use the R16 row "a function whose C++ caller is not ported yet".
2. Find each packet that it reads or sends. If `proto` does not have the type, add it first with its byte test (R8).
3. Find each piece of state that it reads or writes. Put it in the service struct or in the per-session entry (R4).
4. Find each blocking call. Split the function there (R6).
5. Write the Rust function in the module of the C++ file (R15). Keep the branch order, the constants and the send order.
6. Replace each side effect with an action (table below).
7. Fix each `// BUG:` and write `// BUG(fixed):` (R2). Mark each open point `// ❓`.
8. Add the command to the dispatch `match` (R9).
9. Write one test for each branch (R17).
10. Run the gates of checklist rows 1 and 2.

| C++ | Rust |
| --- | --- |
| `session->Send("fmt", cmd, ..)` | `cx.send(session, &Packet { .. })?` |
| `FragmentPacket` compose and send | `proto::fragment::FragmentPacket` (R8) |
| `packet->Decompose("fmt", ..)` | `frame.decode::<Packet>()` |
| `session->Close()` | `cx.close(session, CloseMode::Graceful)` |
| `return false` / `return true` | `Err(..)` / `Ok(())` |
| A timer job (`AddJob` with a delay) | `cx.set_timer_in(token, ms)` (R7) |
| A database or file call | `cx.job(Job::..)` and a `_done` function (R6) |
| A call into a session or a map of another thread | `route(cx, owner, Msg::..)` (R4) |
| A send to another daemon | `cx.send` on the link session, on the home shard of the link (R10) |
| `GetTickCount64()` / `_time64()` | `cx.now` / `cx.wall` (R5) |
| `Log::Write(level, .., text, args)` | `tracing::<level>!(fields, "text")` (R13) |
| A global or a singleton | A field of the service struct (R4) |

### Worked example: `HandleLobbyGate_ContentsRuleListReq`

| | Path |
| --- | --- |
| C++ | bns-lift `src/Server/LobbyGate/LobbyGatePacketHandler.cpp`, 0x142e0 |
| Rust | `crates/core-lobbygate/src/lobby_gate_packet_handler.rs`, `handle_lobby_gate_contents_rule_list_req` |
| Dispatch | `crates/core-lobbygate/src/client.rs`, `client_session_handler_packet_handler` |
| Packets | `crates/proto/src/client.rs`: `ClientMsg::ContentsRuleList`, `ServerMsg::ContentsRuleListOk`, `ServerMsg::ContentsRuleListFail`. The `r2019` dialect writes the `lobby_gate` packets (R18). |
| Tests | `crates/core-lobbygate/src/tests.rs`, `handle_lobby_gate_contents_rule_list_req_*` |

C++, shortened:

```cpp
// 0x142e0
bool HandleLobbyGate_ContentsRuleListReq(Session* session, Packet const* packet)
{
    Packet sendPacket;  // LIFT: inlined constructor
    long long* extraData = static_cast<long long*>(session->_extraData);
    long long lastSendTime = extraData != nullptr ? *extraData : 0;
    long long now = static_cast<long long>(GetTickCount64()) - Daemon::Instance->StartSystemTick64;
    if (lastSendTime <= 0 || lastSendTime <= ContentsRuleConfig::ConfigLastReloadTime || now <= 30000 ||
        now - lastSendTime >= 30000)
    {
        if (ContentsRuleConfig::ListPacket != nullptr)
            sendPacket.Copy(&ContentsRuleConfig::ListPacket->packet);
        if (extraData != nullptr)
            *extraData = now;
        // BUG: 0x1438a ListHead is null when ContentsRuleConfig::ListPacket is null.
        ... encrypt and send sendPacket ...
        Log::Write(Log::LT_DEBUG, HANDLER_FILE, 47, L"[lobbygate], sent LobbyGate_ContentsRuleListOk, SessionId:0x%I64X", session->_id);
    }
    else
    {
        session->Send("hE", LobbyGate_ContentsRuleListFailCmd, LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED);
        Log::Write(Log::LT_DEBUG, HANDLER_FILE, 52, L"[lobbygate], sent LobbyGate_ContentsRuleListFail, SessionId:0x%I64X, reason:%d", session->_id, 234);
    }
    return true;
}
```

Mapping:

| C++ | Rust | Rule |
| --- | --- | --- |
| `session->_extraData` (a `long long` per session) | `Client::contents_rule_last_send_time: i64` in the `ClientTable` entry | R4 |
| `GetTickCount64() - StartSystemTick64` | `cx.now.as_i64()` | R5 |
| `ContentsRuleConfig::ConfigLastReloadTime`, `ListPacket` (globals) | `self.contents_rule: ContentsRuleConfig`, one copy per shard | R4 |
| `ListPacket` (a composed fragment packet) | `list_packet: Option<Arc<[u8]>>`: the frames, built once after the config job | R14 |
| The send loop on `ListHead` (`... encrypt and send sendPacket ...`) | `proto::fragment::send_frames(cx.out, session, list)` | R8 |
| The literal 30000 | `CONTENTS_RULE_LIST_INTERVAL_MS` with `// LIFT:` | R2 |
| `session->Send("hE", ..)` | `self.send_client_msg(cx, session, &ServerMsg::ContentsRuleListFail { reason })` | R18 |
| The null read at 0x1438a | `if let Some(list)`, `// BUG(fixed):` | R2 |
| `return true` | `Ok(())` | R9 |

Rust:

```rust
/// PDB: `HandleLobbyGate_ContentsRuleListReq` (LobbyGate 0x142e0).
///
/// Sends the cached contents rule list. A client may ask once in 30 s,
/// except after a config reload or in the first 30 s after start.
pub(crate) fn handle_lobby_gate_contents_rule_list_req(
    &mut self,
    cx: &mut Cx<'_, Msg, Job>,
    session: SessionId,
) -> Result<(), HandlerError> {
    let client = self.clients.get_mut(session).ok_or(HandlerError::UnknownSession(session))?;
    let now = cx.now.as_i64();
    let last_send_time = client.contents_rule_last_send_time;
    if last_send_time <= 0
        || last_send_time <= self.contents_rule.config_last_reload_time
        || now <= CONTENTS_RULE_LIST_INTERVAL_MS
        || now - last_send_time >= CONTENTS_RULE_LIST_INTERVAL_MS
    {
        client.contents_rule_last_send_time = now;
        // BUG(fixed): 0x1438a: the C++ reads a null ListHead when ListPacket is null and
        // stops the daemon. Fix: send nothing. Client sees: no reply (the C++ crashed).
        if let Some(list) = self.contents_rule.list_packet.as_deref() {
            proto::fragment::send_frames(cx.out, session, list)?;
            tracing::debug!(session = %session, "[lobbygate], sent LobbyGate_ContentsRuleListOk");
        }
    } else {
        let reason = FailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED;
        self.send_client_msg(cx, session, &ServerMsg::ContentsRuleListFail { reason })?;
        tracing::debug!(session = %session, reason = reason.0, "[lobbygate], sent LobbyGate_ContentsRuleListFail");
    }
    Ok(())
}
```

`proto::fragment::send_frames` calls `cx.out.send_frame` for each frame of the cached list. The list is a frame list (`proto::fragment::frame_list`): `[len: u16][cmd: u16][body]` for each frame.

Tests (`in_service`, `load_contents_rule`, `accept`, `fragment` and `send` are helpers in `tests.rs`):

```rust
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
fn handle_lobby_gate_contents_rule_list_req_no_list_sends_nothing() {
    // The C++ read a null pointer here.
    let mut h = in_service();
    let s = session(5);
    accept(&mut h, s);
    assert_eq!(h.packet(s, 0x6A, &[]), []);
}
```

A third test, `.._first_30_s_have_no_limit`, covers the `now <= 30000` guard. Each `||` term and the fixed bug have a test.

## 4. Reviewer checklist

Run this on each change.

| # | Check |
| --- | --- |
| 1 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass. |
| 2 | `cargo check --workspace --target x86_64-pc-windows-gnu` passes. |
| 3 | Each ported item has its PDB name and a `PDB:` doc line with the address. New names have `// LIFT:` (R1, R2). |
| 4 | Each C++ `// BUG:` in the ported code has a `// BUG(fixed):` with the client effect. No `// ❓` hides a settled point. |
| 5 | No `unwrap`, `expect`, `panic!`, index, slice or unchecked arithmetic on peer data outside tests (R3). |
| 6 | No lock, clock, socket, file, thread or blocking call in a core (R4, R5). Dates come from `cx.wall`, waits from `cx.now`. |
| 7 | Blocking work is a `Job` with a `_done` half. The job carries its data. The `_done` half looks up the session again (R6). |
| 8 | Packets are `proto` macro types with the exact C++ format string and a byte test. No packet type and no raw command number in a core (R8). |
| 9 | Handlers return `Result<(), HandlerError>`. The close mode follows the table in R9. |
| 10 | The branch order, the send order, the constants and the log texts match the C++. A `SetCrypt` comes after the reply (R10). |
| 11 | Cross-shard calls use the `route` helper. Messages check `Origin`. A late message for a closed session does no harm (R4). |
| 12 | Timer tokens use the kind bits. A timer for a closed session does nothing (R7). |
| 13 | No heap allocation per packet on the hot path. Each queue of peer data has a limit (R14). |
| 14 | Each branch of the C++ function has a test that compares the full action list (R17). |
| 15 | No `unsafe` outside `runtime` and `crypto`. No `as` cast that can lose bits. No `#[allow]` with no reason (R16). |
| 16 | No copy of a helper that `contract`, `proto`, `bloodlib`, `shared` or `economy` has (R15). |
| 17 | No key, password, certificate, binary, PDB or IDA file in the change. Write `keyhere` for a key. |
| 18 | Docs and comments are in ASD-STE100. A case that this file does not cover gets a new rule in this file, in the same change, in the rule where a porter uses it. |
| 19 | A core names no client wire type. Client packets are `ClientMsg` and `ServerMsg` through the dialect of the listener. A new client packet is in each dialect. 2019-only content asks `ClientCaps` (R18). |
