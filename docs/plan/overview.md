# The Rust emulator: what it becomes

The Rust emulator replaces the 2019 BnS server exes with one safe and fast code base. The client sees the same game. The inside is new.

```
 MODERN client (167)        ClientGM (167 + 419 GM console)
        │ kr167 wire                 │ gm419 wire
        ▼                            ▼
 ┌──────────────── Rust emulator ─────────────────────────────┐
 │ net ─▶ PacketCrypt ─▶ ClientDialect (kr167 | gm419 | r2019) │
 │                         │ typed messages                    │
 │                         ▼                                    │
 │  core-lobbygate  core-lobbydaemon  core-cachegate            │
 │  core-postoffice core-marketdealer core-smartcoupon          │
 │  core-gamedaemon (later)        ← 2019 logic, PDB names      │
 │                         │                                    │
 │  runtime: one shard thread per core, no shared locks         │
 └──────────────────────────────────────────────────────────────┘
        │
   host-headless (service)  ·  host-gui (optional, original look)
```

## 1. Five changes

| # | Change | 2019 C++ servers | Rust emulator |
| --- | --- | --- | --- |
| 1 | **Memory safety** | C++, manual memory, original bugs | Safe Rust. `unsafe` only in `runtime` and `crypto`, each block with a `// SAFETY:` note. |
| 2 | **Scale** | One process per exe, thread pools, locks | One shard thread per core. Each core is a plain state machine. Goal: 100,000 clients on one host. |
| 3 | **One client seam** | Each exe knows one client wire | `ClientDialect` turns bytes into typed messages. The cores never see the wire. A new client build means a new dialect, not new logic. |
| 4 | **Testable with no sockets** | Test on a live server | Unit tests, packet replay, fuzz and load simulation drive the same core code. |
| 5 | **Ops** | Windows only, a GUI window per exe | Linux and Windows from one code base. Headless service with config, logs and metrics. An optional window keeps the original look. |

## 2. Who decides what

| Layer | Source |
| --- | --- |
| Client packets | 2016 client (build 167), from the client lift |
| GM packets | 419 GM client PDB (`GB_*`, GameDebug) |
| Server logic | 2019 + PDB C++ lift (the oracle) |
| Server-to-server packets | 2019 + PDB, modern inside |
| Content | 2019 data, converted for the 167 client |

## 3. Measured today

`loadsim`, 100,000 sessions, 8 cores, `main` `784dea8` (`BENCH.md` section 0).

| Run | p50 | p99 | Memory per session |
| --- | ---: | ---: | ---: |
| Login | 175 ns | 575 ns | 440 bytes |
| LobbyGate (full handshake) | 255 ns | 90 µs | 2,292 bytes |

The LobbyGate p99 comes from one RSA decrypt per session at hello. There were 0 script failures, 0 bad frames and 0 encrypt failures.

## 4. How it grows

The Rust port follows the C++ lift. Each exe gets one Rust step at every 10 % of MATCH. The step ports only the newly matched functions.

```
C++ lift  ──10%──20%──30%── ... ──95%──100%
              │    │    │          │
Rust      R10  R20  R30   ...  R95
```

| Gate per step | Rule |
| --- | --- |
| Packet replay | The Rust reply is equal, byte for byte, to the C++ lift reply. |
| Function tests | Pure functions are compared with the C++ code through FFI. |
| Old steps | They stay green. |

## 5. New features

| Feature | What it gives |
| --- | --- |
| `kr167` dialect | The recompiled 2016 client logs in to a Rust LobbyGate. |
| `ClientCaps` | The server sends 2019 content only to a client that can show it. |
| Content id newtypes | Class, skill, zone and item ids are open integers. 2019 classes fit with no code change. |
| `gm419` dialect | The GM console: about 70 builder commands, its own auth, a builder rights check. Off by default. Each GM command is logged. |
| GameDaemon | Last exe. 69 GameBuilder and 171 GameDebug handler slots come with it. |

## 6. Fixed, not ported

The emulator keeps every client-visible behaviour. It does not keep exploitable bugs. It keeps all server safety checks from the 2019 code.

## 7. Not known yet

| ❓ | Question |
| --- | --- |
| Q1 | How different is the 167 lobby wire from 2019? `wire-167-vs-2019.md` gives the answer. |
| Q2 | Does 167 use the same crypt handshake and frame header? |
| Q3 | Does the GUI use egui or Slint? The choice comes when the GUI step starts. |

Sources: `ARCHITECTURE.md`, `BENCH.md`, `docs/plan/client-167-target.md`, bns-lift `Docs/Plan/modernize.md`.
