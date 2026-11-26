# Style

This document is the full guide for code in this repo. An agent with no other context must be able to port a new C++ function in the same style. Read `ARCHITECTURE.md` first.

Language of all docs and comments: ASD-STE100 (short sentences, active voice, one instruction per sentence).

## 1. Design choices and why

| Choice | Why |
| --- | --- |
| **Thread-per-core shards.** A session lives on one shard. Its state is plain `&mut self` data. | No locks and no atomics on the hot path. Each core adds the same capacity. Logic is easy to read because no other thread can change the state during a call. |
| **Sans-IO cores.** A core is a `contract::Service`: event in, actions out. It has no sockets, no clock, no threads, no blocking calls. | The same code runs in unit tests, packet replay, fuzz and the 100 000-session load simulator. A test is a list of events and a list of expected actions. |
| **Zero-copy codec.** A decoded packet borrows the receive buffer (`&'a [u8]`, `WStr<'a>`). Encode writes into the shard arena. | No heap allocation per packet. A relay of a client string to a daemon is a copy of bytes, not a decode and an encode. |
| **Generational session ids.** `SessionId` = shard + slot + generation. | Fixed memory per session. A late message for a closed session never reaches a new session in the same slot. |
| **Typed messages, bounded queues.** Cross-shard work is a `Post` of a core `Msg` enum. Blocking work is a `Job`. | The compiler checks every message. A full queue slows the sender; memory does not grow. |
| **Errors as values.** One `thiserror` enum per crate. No panic on peer data. | A bad client packet can close one session. It can never stop the daemon. |
| **PDB names.** Every item that has a PDB name uses it, in Rust case. | A reader can go from Rust to the C++ lift and to IDA with one search. |
| **Newtypes for wire enums.** `pub struct LobbyGateFailReason(pub u16)` with PDB constants. | A daemon can relay a value that we do not know yet. A Rust `enum` would reject it. |

## 2. Code rules

Each rule has a bad and a good example.

### R1. Names: PDB name in Rust case, PDB name in the doc comment

Convert mechanically. Do not shorten. Remove a leading `_` of a C++ member.

| PDB | Rust |
| --- | --- |
| `HandleLobbyGate_ContentsRuleListReq` (function) | `handle_lobby_gate_contents_rule_list_req` |
| `Session::_lastRecvTime` (member) | `last_recv_time` |
| `ContentsRuleConfig` (class) | `ContentsRuleConfig` |
| `LobbyGate_ContentsRuleListReqCmd` (command) | packet type `LobbyGateContentsRuleListReq` |
| `LobbyGateFailReason` (enum) | `pub struct LobbyGateFailReason(pub u16)` |
| `LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED` (enum value) | associated const, same name |

```rust
// Bad: new name, no PDB link.
fn rule_list(&mut self) { .. }

// Good:
/// PDB: `HandleLobbyGate_ContentsRuleListReq` (LobbyGate 0x142e0).
fn handle_lobby_gate_contents_rule_list_req(&mut self, ..) { .. }
```

A name with no PDB name (inlined code, folded code, a new helper) gets `// LIFT:` with the reason and the address, as in the C++ lift:

```rust
// LIFT: no PDB name. The literal 30000 is in HandleLobbyGate_ContentsRuleListReq (0x142e0).
const CONTENTS_RULE_LIST_INTERVAL_MS: i64 = 30_000;
```

### R2. Markers

| Marker | Use |
| --- | --- |
| `// LIFT:` | A name or shape that has no PDB source. Give the reason and the address. |
| `// ❓` | An open question. Remove it when the C++ lift, the PDB or IDA settles it. |
| `// BUG(fixed):` | A C++ `// BUG:` that we fix. Format: `<address>: <old behaviour>. Fix: <new>. Client sees: <same / difference>.` |
| `// PARITY:` | A place where the Rust code looks odd only to keep the client-visible behaviour (order, timing, codes). |

### R3. No panic on peer data

```rust
// Bad: a short packet stops the shard.
let cmd = u16::from_le_bytes([buf[0], buf[1]]);
let name = r.wstr().unwrap();

// Good:
let Some(frame) = Frame::parse(buf) else { return Err(HandlerError::Decode) };
let name = r.wstr_max(MAX_NAME_LEN)?;
```

### R4. No locks, no shared mutable state in a core

```rust
// Bad:
struct LobbyGate { clients: Arc<Mutex<HashMap<SessionId, Client>>> }

// Good: the shard owns its clients. Other shards ask by Post.
struct LobbyGate { clients: SessionMap<Client> }
cx.post(Address::Shard(cx.shard.owner_of(account_id)), Msg::FindAccount { account_id, reply_to: session });
```

### R5. No I/O and no clock in a core

```rust
// Bad:
let now = std::time::Instant::now();
std::thread::sleep(Duration::from_millis(100));
let rows = db.query("..")?;

// Good:
let now = cx.now;                                       // time comes in the context
cx.set_timer_in(TimerToken(KIND_RETRY | slot), 100);    // wait = timer event later
cx.job(Job::LoadCouponList { session });                // database = job, result = Msg later
```

### R6. No allocation on the hot path

```rust
// Bad: a String and a Vec for each packet.
let name: String = r.wstr()?.to_string_lossy();
let mut body = Vec::new();

// Good: views and the shard arena.
let name: WStr<'_> = r.wstr_max(MAX_NAME_LEN)?;
cx.send(session, &LobbyGateCheckCharacterNameOk { name })?;
```

`to_string_lossy` is for logs and error paths only. A long-lived copy (stored in a map) may allocate once when the state is created, not per packet.

### R7. Packets are types with `Command`, `Encode`, `Decode`

Field order and widths follow the C++ format string exactly. Put the C++ format string in the doc comment.

```rust
// Bad: raw bytes in a handler.
cx.out.send_with(session, 0x6C, |w| w.u16(0xEA).map(|_| ()))?;

// Good (in `proto`):
/// PDB: `LobbyGate_ContentsRuleListFailCmd`. C++ format: `"hE"` (cmd, reason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyGateContentsRuleListFail {
    /// The fail reason.
    pub reason: LobbyGateFailReason,
}
impl Command for LobbyGateContentsRuleListFail {
    const CMD: u16 = 0x6C;
    const NAME: &'static str = "LobbyGate_ContentsRuleListFailCmd";
}
impl Encode for LobbyGateContentsRuleListFail {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.reason.0)?;
        Ok(())
    }
}
// (Decode too, so that replay and tests can read it.)

// Good (in the core):
cx.send(session, &LobbyGateContentsRuleListFail {
    reason: LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED,
})?;
```

### R8. Errors

```rust
// Bad:
fn handle(..) -> Result<(), String>
fn handle(..) -> anyhow::Result<()>

// Good:
#[derive(Debug, thiserror::Error)]
pub enum HandlerError {
    #[error("decode: {0}")]
    Decode(#[from] DecodeError),
    #[error("encode: {0}")]
    Encode(#[from] EncodeError),
    #[error("unknown session {0}")]
    UnknownSession(SessionId),
}
```

### R9. Logs keep the C++ text

```rust
// C++:
// Log::Write(Log::LT_DEBUG, HANDLER_FILE, 31, L"[lobbygate], ping recv ok, SessionId:0x%I64X", session->_id);

// Good:
tracing::debug!(session = %session, "[lobbygate], ping recv ok");
```

### R10. Timers: one token layout per core

```rust
// Good: kind in the high bits, slot in the low bits. Document the layout once.
// LIFT: token layout. Bits 63..56 = kind, 31..0 = session slot.
const KIND_IDLE: u64 = 1 << 56;
let token = TimerToken(KIND_IDLE | u64::from(session.slot()));
```

### R11. Module layout follows the C++ files

One Rust module for each C++ `.cpp` file, in snake case. Example for `core-lobbygate`:

```
crates/core-lobbygate/src/
  lib.rs                          // the Service impl, Msg, Job, Config, dispatch
  client.rs                       // Client.cpp
  lobby_gate_packet_handler.rs    // LobbyGatePacketHandler.cpp
  lobby_d_packet_handler.rs       // LobbyDPacketHandler.cpp
  contents_rule_config_definition.rs
  error.rs
  tests/ (or #[cfg(test)] mod tests in each file)
```

### R12. Visibility

`pub` only for the crate API. Inside a crate use `pub(crate)`. The workspace lint `unreachable_pub` warns on a wrong `pub`.

### R13. `unsafe`

Only in `runtime` and `crypto`. Each block has `// SAFETY:` that says why the rules hold. Keep each block small. Every other crate has `#![forbid(unsafe_code)]`.

```rust
// Good:
// SAFETY: `fd` is open: this struct owns it and closes it only in Drop.
let n = unsafe { libc::read(self.fd, buf.as_mut_ptr().cast(), buf.len()) };
```

### R14. Tests

| Crate kind | Test form |
| --- | --- |
| core | `contract::testing::Harness`: events in, `Recorded` actions out. One test for each C++ branch (ok, each fail reason, each guard). |
| proto | Round trip and a fixed byte vector for each packet. The vector comes from the C++ format string. |
| crypto | Known-answer vectors from the C++ lift. |
| net, runtime | State-machine tests with no sockets; a few socket tests on localhost. |

Test name: `<pdb_function>_<case>`, for example `handle_lobby_gate_contents_rule_list_req_rate_limited`.

### R15. Formatting and lints

`cargo fmt --all`. `cargo clippy --workspace --all-targets -- -D warnings`. Do not add `#[allow(..)]` without a comment that gives the reason.

## 3. Recipe: port one C++ function

1. Find the function in bns-lift `src/`. Read its comment lines: address, `// BUG:`, `// LIFT:`, `// ❓`.
2. Find each packet it reads or sends. Make sure `proto` has the type. If not, add it in `proto` (R7) first.
3. Find each piece of state it reads or writes. Put it in the shard state (`&mut self`) or in the per-session state. A global C++ singleton becomes shard state (one copy per shard) or a field on shard 0 (see `ARCHITECTURE.md` section 4).
4. Write the Rust function. Same branch order as the C++. Same constants. Same send order.
5. Replace each C++ side effect with an action: send → `cx.send`, close → `cx.close`, timer → `cx.set_timer_in`, database → `cx.job`, other daemon → `cx.send` on the link session or `cx.post` to the link home shard.
6. Fix each `// BUG:` and write `// BUG(fixed):` (R2).
7. Write one test for each branch with `Harness`.
8. Run fmt, clippy, test.

### Worked example: `HandleLobbyGate_ContentsRuleListReq`

C++ (bns-lift `src/Server/LobbyGate/LobbyGatePacketHandler.cpp`, 0x142e0), shortened:

```cpp
bool HandleLobbyGate_ContentsRuleListReq(Session* session, Packet const* packet)
{
    Packet sendPacket = {};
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
        ... send sendPacket ...
        Log::Write(LT_DEBUG, .., L"[lobbygate], sent LobbyGate_ContentsRuleListOk, SessionId:0x%I64X", session->_id);
    }
    else
    {
        session->Send("hE", LobbyGate_ContentsRuleListFailCmd, LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED);
        Log::Write(LT_DEBUG, .., L"[lobbygate], sent LobbyGate_ContentsRuleListFail, SessionId:0x%I64X, reason:%d", ..);
    }
    return true;
}
```

Mapping:

| C++ | Rust |
| --- | --- |
| `session->_extraData` (a `long long` per session) | `Client::contents_rule_last_send_time: i64` in the per-session state |
| `GetTickCount64() - StartSystemTick64` | `cx.now.as_i64()` |
| `ContentsRuleConfig::ConfigLastReloadTime`, `ListPacket` (globals) | `self.contents_rule: ContentsRuleConfig` (shard state; the host sends a reload `Msg` to all shards) |
| `ListPacket` (a composed packet) | `Option<Box<[u8]>>`: the encoded plain frame, built once at load |
| `session->Send("hE", ..)` | `cx.send(session, &LobbyGateContentsRuleListFail { .. })` |
| `return true` | `Ok(())` |

Rust:

```rust
// LIFT: no PDB name. The literal 30000 is in HandleLobbyGate_ContentsRuleListReq (0x142e0).
const CONTENTS_RULE_LIST_INTERVAL_MS: i64 = 30_000;

impl LobbyGate {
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
            if let Some(frame) = self.contents_rule.list_packet.as_deref() {
                cx.out.send_frame(session, frame)?;
                tracing::debug!(session = %session, "[lobbygate], sent LobbyGate_ContentsRuleListOk");
            }
        } else {
            cx.send(
                session,
                &LobbyGateContentsRuleListFail {
                    reason: LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED,
                },
            )?;
            tracing::debug!(session = %session, reason = 234, "[lobbygate], sent LobbyGate_ContentsRuleListFail");
        }
        Ok(())
    }
}
```

Tests:

```rust
#[test]
fn handle_lobby_gate_contents_rule_list_req_rate_limited() {
    let mut h = Harness::<LobbyGate>::new(&test_config());
    let s = login(&mut h, 1);                     // test helper: accept + hello + login
    h.advance(40_000);
    let first = h.packet(s, LobbyGateContentsRuleListReq::CMD, &[]);
    assert!(matches!(first[0], Recorded::Send { cmd: LobbyGateContentsRuleListOk::CMD, .. }));
    h.advance(1_000);
    let second = h.packet(s, LobbyGateContentsRuleListReq::CMD, &[]);
    assert_eq!(second, vec![Recorded::Send {
        session: s,
        cmd: LobbyGateContentsRuleListFail::CMD,
        body: 0xEAu16.to_le_bytes().to_vec(),
    }]);
}
```

## 4. Reviewer checklist

Run this on each change.

| # | Check |
| --- | --- |
| 1 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass. |
| 2 | `cargo check --workspace --target x86_64-pc-windows-gnu` passes. |
| 3 | Each ported item has its PDB name (R1) and a `PDB:` doc line with the address. New names have `// LIFT:`. |
| 4 | Each C++ `// BUG:` in the ported code has a `// BUG(fixed):` with the client effect. |
| 5 | No `unwrap`, `expect`, `panic!`, index or slice on peer data outside tests. |
| 6 | No lock, no `Arc<Mutex>`, no clock, no socket, no thread, no blocking call in a core. |
| 7 | No heap allocation per packet on the hot path (R6). |
| 8 | Packets go through `proto` types. No raw command numbers in a core. |
| 9 | The send order and the constants match the C++. |
| 10 | Each branch of the C++ function has a test. |
| 11 | No `unsafe` outside `runtime` and `crypto`; each block has `// SAFETY:`. |
| 12 | No key, password, certificate, binary or PDB in the change. Write `keyhere` for a key. |
| 13 | Docs and comments are in ASD-STE100. |
| 14 | The crate section of this file lists any new pattern. |

## 5. Crate sections

Each crate agent adds its own section below: the choices it made, why, and the patterns that a later agent must copy. The lead merges them into sections 1 to 4 in step 3.

<!-- Agents: add "### <crate>" sections under this line. Do not edit sections 1 to 4. -->
