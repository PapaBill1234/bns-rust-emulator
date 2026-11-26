# Architecture

Rust port of the BnS server exes. The logic source is the C++ lift in bns-lift `src/` (2019 build + PDB). This file gives the crates, the data flow, the shard model, the message types and the error rules. `STYLE.md` gives the code rules.

## 1. Goal

| Goal | Meaning |
| --- | --- |
| Parity | The client sees the same packets, order, codes and timing as the C++ lift. |
| Scale | 100 000 concurrent clients on one host. The design must make this easy. The target is a clean design, not a load record. |
| Safety | Safe Rust. `unsafe` only in `runtime` and `crypto`. |
| Platforms | Linux and Windows from one code base. |
| Testable | All server logic runs with no sockets: unit tests, packet replay, fuzz and load simulation drive the same code. |

## 2. Crates

```
                     ┌────────────────┐
                     │    contract    │  ids, time, wire codec, Service, Stack, PacketCrypt
                     └───────┬────────┘
        ┌──────────────┬─────┴─────┬───────────────┬──────────────┐
        ▼              ▼           ▼               ▼              ▼
    ┌───────┐     ┌────────┐   ┌───────┐     ┌──────────┐   ┌──────────┐
    │ proto │     │ crypto │   │  net  │     │ bloodlib │   │ economy  │   (and shared)
    └───┬───┘     └───┬────┘   └───┬───┘     └────┬─────┘   └────┬─────┘
        └──────┬──────┴─────┬──────┘              │              │
               ▼            ▼                     ▼              ▼
        ┌─────────────────────────────────────────────────────────────┐
        │ core-lobbygate  core-lobbydaemon  core-cachegate             │
        │ core-marketdealer  core-smartcoupon  core-postoffice         │
        └──────────────────────────────┬──────────────────────────────┘
                                       ▼
   ┌─────────┐                ┌────────────────┐        ┌─────────┐
   │ runtime │ ─────────────▶ │ host-headless  │        │ loadsim │
   └─────────┘                └────────────────┘        └─────────┘
```

| Crate | Content | `unsafe` | Owner in step 2 |
| --- | --- | --- | --- |
| `contract` | Shared types and traits. No dependencies. | forbid | lead |
| `runtime` | Shard threads, event loop, timer wheel, cross-shard queues, job pool, socket backends. | allowed, with `// SAFETY:` | agent 1 |
| `net` | Session table, frame split, crypt hookup, limits, idle kick. Implements `contract::stack::Stack`. Sans-IO. | forbid | agent 2 |
| `proto` | One type for each packet in the lift. Zero-copy decode. | forbid | agent 3 |
| `proto::client` (a module of `proto`) | The client seam: `ClientMsg`, `ServerMsg`, `ClientDialect`, `ClientCaps` and the content id newtypes. One dialect for each client build: `kr167` (the 2016 KR client) and `r2019` (the 2019 LobbyGate wire). | forbid | lead |
| `crypto` | `PacketCrypt` types, key exchange, BloodCrypto primitives. | allowed, with `// SAFETY:` | agent 4 |
| `bloodlib` | BloodLib helpers that are not net or crypt. `src/External/BannedWordFilter`, `src/library/FsdReader`. | forbid | agent 4 |
| `shared` | `src/Server/Shared`: NP channel, shared channel, common config definitions. | forbid | agent 8 |
| `core-lobbygate` | LobbyGate logic. | forbid | agent 5 |
| `core-lobbydaemon` | LobbyDaemon logic. | forbid | agent 6 |
| `core-cachegate` | CacheGate logic. | forbid | agent 7 |
| `core-marketdealer` | MarketDealerDaemon logic. | forbid | agent 7 |
| `core-smartcoupon` | SmartCouponDaemon logic. | forbid | agent 8 |
| `core-postoffice` | PostOfficeDaemon logic. | forbid | agent 9 |
| `economy` | Shared Economy code. | forbid | agent 9 |
| `host-headless` | One binary for each exe. Config, logs, metrics. | forbid | agent 10 |
| `loadsim` | Load simulator and packet-replay harness. | forbid | agent 10 |

Rule: a crate depends only on crates above it in the diagram. A core never depends on `runtime` or `net`. `host-headless` is the only crate that joins `runtime`, `net` and a core.

### Changes from the brief (lead decisions)

| Change | Reason |
| --- | --- |
| New crate `contract`. | The brief asks for shared contracts as code. They need a home with no dependencies, so that 10 agents can work in parallel against one fixed API. |
| `net` is sans-IO and implements `Stack`. `runtime` is the only crate with sockets. | `net` and `runtime` are written in parallel. A fixed trait between them lets each agent test alone. It also lets `loadsim` drive the full `net` + core stack with no sockets. |
| The frame split is part of `PacketCrypt` (`frame_len`), not of `net`. | The C++ frame header layout depends on the crypt mode (`PacketCrypt::Header`: `enc` has a 12-bit size, `plain` has a 14-bit size). One owner for the header avoids two copies of the same rule. |
| New crate `shared` (agent 8). | `src/Server/Shared` is used by several exes and had no owner. SmartCouponDaemon uses the NP channel, and its core is small. |
| New crate `core-marketdealer` (agent 7). | The C++ lift has MarketDealerDaemon (`src/Server/Economy/MarketDealerDaemon`). The owner order is "port what was so far ported". CacheGate is small, so agent 7 takes both. |
| No tokio. | `modernize.md` names tokio. The brief (later) asks for thread-per-core shards with no shared locks. A work-stealing async runtime moves tasks between threads and needs `Send + Sync` state. Our cores are plain `&mut self` state machines, so a simple event loop per thread is enough and is faster. |
| The client wire is the 2016 client KR 0.0.167.5864 (owner decision, `docs/plan/client-167-target.md`). The server logic and the server-to-server packets stay 2019 + PDB. | The owner has this client build. A `ClientDialect` in `proto::client` keeps the client wire out of the cores, so the 2019 logic does not change. |
| First I/O backend: `mio` (epoll on Linux, IOCP via AFD on Windows) behind the `runtime` `Reactor` trait. A native io_uring backend can come later behind the same trait. | `mio` is mature on both systems and needs almost no `unsafe`. Correct first, faster later. |

## 3. Data flow

```
  client socket
       │ bytes
       ▼
 ┌───────────── shard thread N (one per core) ─────────────────────────────┐
 │                                                                          │
 │  runtime: reactor ──bytes──▶ net::Stack::received                        │
 │                                 │ PacketCrypt::frame_len, decrypt         │
 │                                 ▼                                         │
 │                         Event::Packet { session, Frame { cmd, body } }    │
 │                                 │  (body is a view into the recv buffer)  │
 │                                 ▼                                         │
 │                      core Service::handle(cx, event)                      │
 │                                 │ pushes actions                          │
 │                                 ▼                                         │
 │                    Outbox: Send / Close / SetCrypt / Timer / Post / Job   │
 │                                 │                                         │
 │        net: encrypt each Send ──▶ IoAction::Write ──▶ runtime send queue  │
 │        net: Post / Job / Timer ─▶ IoAction ─────────▶ runtime             │
 └──────────────────────────────────────────────────────────────────────────┘
       │ bounded queues                                │ bounded queue
       ▼                                               ▼
  other shards (Event::Message)              job pool threads (database, files)
                                                       │ result
                                                       ▼
                                       Event::Message { from: Origin::Job }
```

One event runs to the end before the next event starts. A core never waits. A database call is a `Job`; its result is a later event.

### 3.1 Client edge

A core does not know the client wire. The dialect of the client listener reads and writes it.

```
  client Frame { cmd, body }                       core (core-lobbygate)
          │                                               │
          ▼                                               │
  dialect.decode(frame) ──▶ ClientMsg ──▶ handler ────────┤ state, gate keys, timers,
   (proto::client::kr167)   (neutral)     guards          │ authed check, LobbyD link
                                                          ▼
  send_frames / cache ◀── frames ◀── dialect.encode ◀── ServerMsg (neutral; LobbyD
                                                         bytes stay raw, cmd + body)
```

| Item | Rule |
| --- | --- |
| Dialect | One `ClientDialect` for each client listener (`Config::client_listener`). No global dialect. |
| Default | `kr167` is the default (host key `client_dialect`, loadsim `--dialect`). `r2019` stays as the test reference. |
| Version | `ClientDialect::packet_version` gives the client hello version. `LobbyD::hello` keeps the server-to-server version 58. |
| GM | A GM dialect (`gm419`) is a separate listener with separate sessions. GM commands run only for accounts with builder rights. |
| Server-to-server | The `lobby_lobby_gate` packets do not go through a dialect. |

## 4. Shard model

| Item | Rule |
| --- | --- |
| Shard | One OS thread, pinned to one core. It owns one `runtime` loop, one `net` stack and one core instance (`Service::new(config, ShardInfo)`). |
| Shard count | Config. Default: the number of cores. `count = 1` must work (tests, small daemons). |
| Session home | A session lives all its life on the shard that accepted it. The shard id is in the `SessionId`. |
| Accept | Linux: one listen socket for each shard with `SO_REUSEPORT`; the kernel spreads accepts. Windows: shard 0 accepts and gives each socket to the next shard in turn. |
| Links | An outgoing daemon link has a home shard (config, default 0). Other shards send to the link by `Post` to the home shard. |
| Split state | State with a key (account, character, mail box) lives on `ShardInfo::owner_of(key)`. Other shards ask by `Post`. |
| Single state | State with no key (world list, config cache) lives on shard 0, or each shard keeps a read-only copy that shard 0 updates by `Address::AllShards`. |
| Locks | None on the hot path. No `Mutex`, no `RwLock`, no `Arc<Mutex<_>>` in a core. Config is `&Config` (read-only, shared). |
| Session table | A slab with generations in `net`. The `SessionId` slot indexes it. A stale id does not match. |

Why: a session and all its state are on one thread, so a core uses `&mut self` with no locks. More cores give more shards, and the work grows linearly.

## 5. Message types

### 5.1 Core level (`contract::service`, `contract::action`)

| Event | When | PDB |
| --- | --- | --- |
| `Start` | Once per shard, first. | `Daemon::Start` part |
| `Accepted { session, listener, peer }` | A listener took a socket. Push a `Close` to refuse. | `SessionHandler::OnAccept` |
| `Connected { session, link, first }` | An outgoing link is up. | `SessionHandler::OnConnect` |
| `ConnectFailed { link }` | An outgoing link failed. The host retries. | `Session::tryReconnect` |
| `Packet { session, frame }` | One complete plain packet. | `SessionHandler::PacketHandler` |
| `Closed { session, reason }` | A session is gone. | `SessionHandler::OnClose` |
| `Timer { token }` | A core timer fired. | `TimerQueue` |
| `Message { from, msg }` | From a shard, a job or the host. | — |
| `Stop` | The daemon stops. | `Daemon::Stop` |

| Action | Effect |
| --- | --- |
| `Send { session, frame }` | `net` encrypts the plain frame and queues it on the socket. |
| `Close { session, mode }` | `Graceful` sends the queue first. `Abort` drops it. |
| `SetCrypt { session, crypt }` | New wire format from the next frame. Earlier sends use the old one. |
| `Connect { link }` | Open an outgoing link from the host config. |
| `SetTimer { token, at }`, `CancelTimer { token }` | Core timers. Token values are the core's choice. |
| `Post { to, msg }` | Typed message to `Shard(id)`, `SessionOwner(id)` or `AllShards`. |
| `Job { job }` | Blocking work on the job pool. |
| `Shutdown` | Stop the daemon. |

Each core defines two enums:

| Type | Content | Example |
| --- | --- | --- |
| `Msg` | Messages between shards, job results, host commands. | `Msg::AccountLoaded { .. }`, `Msg::ReloadConfig` |
| `Job` | Blocking work. A `JobRunner` in the host runs it. | `Job::LoadCouponList { .. }` |

### 5.2 Socket level (`contract::stack`)

`runtime` calls `Stack` methods: `start`, `accept`, `connected`, `connect_failed`, `received`, `closed`, `timer`, `message`, `tick`, `stop`. `net` answers with `IoAction`: `Write`, `Close`, `Connect`, `SetTimer`, `CancelTimer`, `Post`, `Job`, `Shutdown`.

## 6. Back-pressure and limits

| Point | Rule | Owner |
| --- | --- | --- |
| Socket send queue | Byte limit per socket (config). Above it: close with `CloseReason::SendOverflow`. | `runtime` |
| Receive | One read buffer per shard. A session keeps only an unfinished frame. Frame size limit from `PacketCrypt::frame_len`. | `net` |
| Frames per read | Limit of frames handled per session per read (config), so one client cannot hold the shard. | `net` |
| Connections | Limit per listener and per shard (config). Above it: `accept` returns `None`. | `net` |
| Idle | No packet for the configured time: close with `CloseReason::Idle`. PDB: `IdleWatcher`. | `net` |
| Cross-shard queue | Bounded. When full, the shard keeps the message in a small local overflow list and stops reading sockets until the queue drains. | `runtime` |
| Job queue | Bounded. Same rule as the cross-shard queue. | `runtime` |

## 7. Memory

| Item | Target |
| --- | --- |
| Idle client session (`net` + core state, user space) | ≤ 2 KiB. No per-session receive buffer while idle; a frame buffer only while a frame is partial. |
| Per packet | No heap allocation on the hot path. Decode borrows; encode writes into the shard arena. |
| 100 000 sessions | ≤ 512 MiB process memory (user space, not kernel socket buffers). |

## 8. Error rules

| Rule | Detail |
| --- | --- |
| No panic on peer data | `unwrap`, `expect`, `panic!`, `todo!` and direct index on peer data are not allowed (clippy lints are on). Use `get`, `?`, `let else`. Tests may unwrap. |
| One error enum per crate | `thiserror` derive. Name it `Error`, or `<Area>Error` when a crate has more than one. |
| Handler errors | A handler returns `Result<(), HandlerError>`. The dispatch logs the error and does what the C++ does on a `false` return (usually close the session). |
| Decode errors | A decode error is a handler error. Never send a reply that the C++ does not send. |
| Invariants | An internal invariant break is a bug: `debug_assert!` and then recover (drop the event, close the session). Never `unreachable!` on a path that peer data can reach. |
| Logs | `tracing` with fields (`session = %id`). Keep the C++ log text as the message. Level map: `LT_ERROR` → `error!`, `LT_WARNING` → `warn!`, `LT_INFO` → `info!`, `LT_DEBUG` → `debug!`. |
| C++ bugs | Fix bugs marked `// BUG:`. Write `// BUG(fixed): <C++ address>: <old behaviour>. Fix: <new behaviour>. Client sees: <same / difference>.` |

## 9. Parity

| Item | How |
| --- | --- |
| Packets | `proto` types follow the C++ format strings byte for byte. |
| Order | Actions run in push order. A core pushes sends in the C++ send order. |
| Codes | Fail reasons are newtypes with the PDB constant names (`LobbyGateFailReason::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED`). |
| Timing | All time is `Millis` from the host. C++ literals (30000 ms) stay the same. |
| Proof | Packet replay (`loadsim` replay mode) against the C++ lift, byte for byte. |

## 10. Build

| Command | Use |
| --- | --- |
| `cargo fmt --all` | Format. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints. Must be clean. |
| `cargo test --workspace` | Tests. Must pass. |
| `cargo check --workspace --target x86_64-pc-windows-gnu` | Windows build check. |
