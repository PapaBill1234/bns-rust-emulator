# Plan: the Rust emulator targets the 2016 client (KR 0.0.167.5864)

> **Dropped 2026-11-26 (owner decision): the 2016 client is not a target. The future client is NEO (UE4); its packet table comes later (R-6).** Kept from this plan: step 1 (the `ClientDialect` seam, `r2019`, content id newtypes, `ClientCaps`). Stopped: steps 3 and 4 (`kr167`, reverted). The GM part (section 5) waits for a new owner decision.

Owner order, 2026-11-26: the modern Rust server must speak the packets of the 2016 client from the start. The 2016 client is the C++ lift `bns-client-lift` (recompiled `Client.exe`). The Rust server and the modern client are built to work together. Later, 2019 content (dungeons, raids, maps, classes, skills) goes back into the 2016 client.

## 1. Which version decides what

| Layer | Source | Why |
| --- | --- | --- |
| Client wire format (client ↔ LobbyGate, later GameGate/GameDaemon) | 2016 client, build 167, from `bns-client-lift` | This is the client that we ship. |
| Server ↔ server packets (CacheD, PostOffice, MarketDealer, NP, …) | 2019 + PDB lift, as now | The client never sees them. Internals are modern (`parity-scope`). |
| Server logic | 2019 + PDB lift, as now | It already has the 2019 dungeons, raids, classes and skills. |
| Game content (classes, skills, zones, dungeons) | 2019 data, converted to the 2016 datafile format | Later job, after the 2016 client lift. Research goes in `notes/client-datafiles.md`. |
| C++ server lift parity (bns-lift) | 2019 + PDB, no change | It stays the oracle for logic. |

Rule change: for the Rust server, the 167 client decides the client packets. The 381 client stays the reference only for the C++ server lift.

## 2. Architecture change: one dialect seam

The cores stay version-neutral. Only the client edge knows the wire format.

```
 2016 client (167)                     Rust server
 ─────────────────          ┌──────────────────────────────────────┐
  bytes ───────────────────▶│ net ─▶ PacketCrypt ─▶ ClientDialect   │
                            │                        │ decode       │
                            │                        ▼              │
                            │                 typed client message  │
                            │                 (proto::client::*)    │
                            │                        │              │
                            │                     core-*  (2019 logic)
                            │                        │              │
                            │                 typed reply           │
                            │                        │ encode       │
  bytes ◀───────────────────│ net ◀─ PacketCrypt ◀─ ClientDialect   │
                            └──────────────────────────────────────┘
```

| Item | Rule |
| --- | --- |
| `ClientDialect` trait | `decode(&[u8]) -> Result<ClientMsg<'_>, DecodeError>`, `encode(&ServerMsg, &mut Outbox)`. Zero-copy, as the codec now. |
| `proto::client` | Version-neutral typed messages. A field that only one version has is an `Option` or a separate message. |
| Dialects | `kr167` is the target. `r2019` is the current lobby codec; it stays as a test reference until `kr167` covers the same packets. Then the lead decides to keep or remove it. |
| Crypt | Handshake and crypt are part of the dialect choice (`PacketCrypt` per dialect). ❓ The 167 handshake (RSA/AES or other) is not known yet. |
| Content ids | Class, skill, zone and item ids are newtypes over integers. No closed `enum` with only the 2016 or 2019 values. Content comes from data tables. |
| Feature gates | A core asks a `ClientCaps` value ("does this client know class X / zone Y") before it sends 2019-only content. Default for 167: only 2016 content, until the modern client and datafile support more. |

## 3. Order of work

| # | Step | Owner | Depends on |
| --- | --- | --- | --- |
| 1 | Add the `ClientDialect` seam. Move the current LobbyGate client codec behind it as `r2019`. All tests stay green. | Rust lead | nothing (start now) |
| 2 | Fill `bns-client-lift/Docs/Packets/lobby-commands.tsv` for build 167: ids, direction, fields, handshake. | Client lift (operator cards) | IDA on `Client_167u.exe` |
| 3 | Write the diff 167 vs 2019/381 lobby wire: `docs/plan/wire-167-vs-2019.md`. Size of the gap decides the effort. | Rust lead | step 2 |
| 4 | Write `kr167` lobby dialect. Test vectors from the client lift. | Rust lead | step 3 |
| 5 | Game protocol: same as steps 2-4 for `game-commands.tsv`, when the GameDaemon lift starts. | both | GameDaemon lift |
| 6 | End-to-end test: the MODERN client build logs in to the Rust LobbyGate. | both | steps 4 + client login code lifted |
| 7 | 2019 content in the 2016 client: datafile conversion + client limits (see `bns-client-lift/Docs/Plan/modern-2019-content.md`). | later | 2016 client lift done |

The 10 % Rust step rule (bns-lift `Docs/Plan/modernize.md`) stays for the server logic.

## 4. Open questions

| # | Question | How to settle |
| --- | --- | --- |
| Q1 | ❓ How different is the 167 lobby protocol from 2019? | Step 2 + 3. |
| Q2 | ❓ Does 167 use the same `PacketCrypt` header (12-bit / 14-bit size)? | Client lift of the send/receive path. |
| Q3 | ❓ Can a 2016 client show a 2019 class with only datafile changes, or does the client code have fixed limits? | `modern-2019-content.md` limits list. |

## 5. GM build (owner order, 2026-11-26)

The MODERN client gets a GM build, `ClientGM`, with the builder console of the 419 GM client (UE3, VS2005, full PDB). Plan: `bns-client-lift/Docs/Plan/modern-gm.md`.

| Item | Rule |
| --- | --- |
| Server side | Port the 2019 GameDaemon GameBuilder (69 handler slots) and GameDebug (171 slots) handlers when the GameDaemon lift has them. |
| Dialect | The GM session is a separate dialect (`gm419`): own auth (`G_GameBuilderAuthCmd`), builder rights check (`GB_YOUARENOTBUILDER`). |
| Safety | GM commands run only for accounts with builder rights. Default: off. Log each GM command. |
