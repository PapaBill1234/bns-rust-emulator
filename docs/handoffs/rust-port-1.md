# Handoff: rust-port-1

| Item | Value |
| --- | --- |
| Date | 2026-11-26 |
| Lead | Claude (Opus), Claude Code CLI |
| Brief | bns-lift `Docs/Plan/rust-port-brief.md`, `Docs/Plan/modernize.md` |
| Repo | `PapaBill1234/bns-rust-emulator` (private), branch `main` |
| Main at handoff | `9129d86` (code); this file is the next commit |
| Tests | 1 099 pass, 0 fail (after 1.6). fmt, clippy `-D warnings`, Windows check (`x86_64-pc-windows-gnu`) green. |
| Rust step anchor | bns-lift `6824f3d` (`Docs/Parity/baseline/*.json`, progress row `lift-parity-cgscd-5`) |

## 0. Lead resume (R-4 sync, updated 2026-11-27)

Read this section, then section 5. Owner rule: lead context below 50k; after each step or agent batch, update this section and answer "ready for clear" (`private-project/handoffs/lead-context-rule.md`).

| Item | Value |
| --- | --- |
| Main | see `git log -1`; coverage: `docs/coverage/summary.md` |
| Merged | cglg (`42e286a`, 120/120), shared (`2d39d2b`, 123/123), pod (`6d83a11`, 148/148), ld-char (`0ed2618`, 166/166, 1 523 tests), ld-session (`253b86e`, 366/366, 1 910 tests), ld-world (`777ad16`, 176/221, 2 079 tests). LD todo = 23 MATCH + 22 DIFF = exactly `ld-world-2.tsv` (45 names) |
| Brief + scopes | `private-project/bns-wt/r4-scope/BRIEF.md`, `<card>.tsv` |
| Merge | `bns-wt/r4-scope/merge-ded.sh int/r4-<card> "<msg>"` (git on this host, four gates on bns-ded with cargo +1.99.1), then `python3 tools/coverage/coverage.py --write`, commit docs, push origin and `git push bns-ded-bns:src/bns-rust-emulator main`, `git worktree remove ../bns-wt/r4-<card>`, `ssh bns-ded-bns 'rm -rf ~/target/r4-<card> ~/src/wt/r4-<card>'` |
| Build host | bns-ded since 2026-11-27 (`/data/parity-v2/dedops/RUST-ON-BNS-DED.md`). Agents use `bns-wt/r4-scope/gate-ded.sh` and `ded-cargo.sh`. No target dir on `/data`. Never build2/build3. |
| Review per card | author Claude; no non-text files; read the `dropped` lines of `tools/coverage/overrides/r4-<card>.tsv`; new IDA files vs `/tmp/r4/ida-before.txt` (9 files) |

Running agents: ld-world-2 card agent (started 2026-11-27, worktree `bns-wt/r4-ld-world-2`, branch `int/r4-ld-world-2` from `543c00e`). Landed this lead session: ld-world (1 of 3-4 before clear).

Agent limit (owner 2026-11-27 14:42Z, `/data/parity-v2/operator/agent-limit-2026-11-27.md`): at most 1 subagent at a time, no Workflow, no fan-out. The card agent must not start subagents (BRIEF.md Never rule). Run one card at a time.

Rules (owner 2026-11-27): answer "ready for clear" only when no background agent and no background shell of the lead session runs; never stop an agent for it. Disk: delete each target dir at merge.

Do not read an output file whole (it is the full transcript); use `tail -c 3000`. Branch progress: `git log --oneline main..int/r4-<card>`.

Next: card `ld-world-2` (scope `r4-scope/ld-world-2.tsv`, 45: the 6 game-world jobs TryEnter/Enter/EndWait/GiveupWait/Leave/LogoutIn, their 3 `HandleLobbyGame_*` starters, guild try, Update*Req, FriendMessage/SetAppData/NPPresenceKick; context `rust-r4-ld-world.md` 4-5). Worktree: `git worktree add -b int/r4-ld-world-2 ../bns-wt/r4-ld-world-2 main`. Then for each C++ land: `coverage.py --check`, port the new symbols. Follow-ups: `zstdPacketCompress` drop (cglg) rests on the broadcast ❓; LobbyGate addresses that differ from the lift (`rust-r4-cglg.md` 4). R95 `link_send` follow-up: done (6365dc7). After each merge: set ROADMAP R-4 and section 5.3.

## 1. Done

### 1.1 Steps

| Step | Result |
| --- | --- |
| 1. Foundation | `ARCHITECTURE.md`, `STYLE.md`, `contract` crate (`Service`, `Cx`, `Event`, `Action`, `Outbox`, codec, `SessionId`, `PacketCrypt`, `Stack`), workspace of 16 crates. |
| 2. Ten Fable agents | One branch per row of the brief. All 10 reviewed (no rule break) and merged. |
| 3. Integration | Contract batch, `Cx::wall`, `StackLauncher`, wave 1 (5 agents: lobby, economy, coupon, loadsim, style), cleanup wave (see 1.4). |

### 1.2 Crates

| Crate | Lines | `#[test]` | ❓ | `LIFT:` | `BUG` |
| --- | ---: | ---: | ---: | ---: | ---: |
| contract | 2 046 | 13 | 0 | 1 | 1 |
| runtime | 4 755 | 44 | 0 | 8 | 0 |
| net | 2 301 | 43 | 0 | 4 | 1 |
| proto | 11 611 | 283 | 27 | 46 | 3 |
| crypto | 5 077 | 69 | 2 | 22 | 23 |
| bloodlib | 2 812 | 36 | 15 | 25 | 9 |
| shared | 2 540 | 54 | 1 | 14 | 9 |
| economy | 486 | 7 | 2 | 0 | 0 |
| core-lobbygate | 5 525 | 84 | 6 | 27 | 11 |
| core-lobbydaemon | 5 942 | 94 | 9 | 84 | 4 |
| core-cachegate | 3 233 | 68 | 3 | 27 | 6 |
| core-marketdealer | 7 883 | 56 | 15 | 42 | 10 |
| core-postoffice | 6 166 | 53 | 8 | 11 | 4 |
| core-smartcoupon | 6 928 | 107 | 6 | 40 | 12 |
| host-headless | 5 351 | 48 | 10 | 20 | 3 |
| loadsim | 4 516 | 33 | 0 | 7 | 0 |

Total: 77 172 lines. The `#[test]` count does not include doc tests and test macros; `cargo test` runs 1 095.

### 1.3 State of each exe

| Exe | Core on `proto` | Bin on `StackLauncher` | End-to-end test | Host seams (stand-ins) |
| --- | --- | --- | --- | --- |
| LobbyGate | yes | yes, `HandshakeServer` on the client port, `OsEntropy` | `lobby_stack.rs`: fake LobbyD link gets `HelloReq` | key file (`[daemon] cert`) |
| LobbyDaemon | yes | yes, trusted crypt | `lobby_stack.rs`: `HelloReq` → `HelloOk` fragments | database (`NoDbStore`), time zone bias 0 |
| CacheGate | yes | yes, trusted crypt | `economy_bins.rs`: CacheD link hello, client hello | none |
| PostOfficeDaemon | yes | yes, trusted + text stream on `manage-port` | `economy_bins.rs`: CacheGate hello, `hello\r\n` | SQL store |
| MarketDealerDaemon | yes (`proto::market_dealer`, 51 packets) | yes, trusted crypt | `economy_bins.rs`: manager hello | SQL store |
| SmartCouponDaemon | yes | yes, trusted + raw crypt | `coupon_hello.rs`: manager hello | database, STS codec |

Each byte-compare test (old core type against `proto` type) gave equal bytes before the old type was deleted. The tests are in the git history (for example `df7deef`, `7524b37`, `a80f148`).

### 1.4 Cleanup wave

Two batches by one agent after wave 1 (`b756de7`, `334dfdf`).

| Change | Result |
| --- | --- |
| Crypts in `crypto::packet_buffer_handler` | `RawPacketCrypt` (raw frame `[size][bytes]`, C++ `RawPacketBufferHandler::ToBuffer`, SmartCouponDaemon 0x21940), `TextStreamPacketCrypt`. |
| Client handshake in `crypto` | `HandshakeClient`, `ClientKeys`. loadsim uses it. |
| Port ids | `host_headless::exe` uses the C++ port id consts of each core. No bin remaps ids. Test `ids_are_the_cpp_port_ids`. |
| Launcher | `run()` gives the loaded config to the launcher. The wrapper launchers are gone. Shared bin logic is in the host-headless library. `Exe::core_links` gives the links that need the core config (CacheGate cached list). |
| Entropy | `runtime::entropy::OsEntropy` is public. The lobbygate bin uses it (the `std` `RandomState` stand-in is gone). |
| `proto::fragment` | Has `FRAGMENT_TOTAL_LIMIT`, `SendFragmentPacketConcatenater` and the cached frame list send. No core has its own fragment code. |
| `proto::market_dealer` | 51 MarketDealer agent packets. `crates/proto/tools/gen_ids.py` makes the ids from `MarketDealerDefine.h`. No core has a `packets.rs`. |
| Minimal packet size | One source: `PacketCrypt::minimal_packet_size()`. |
| NP chunk | 3998 bytes (`NPChannel::sendMsg`, LobbyDaemon 0x53D0). New `contract::wire::MAX_RAW_BODY` and `Outbox::send_raw`. |
| Shared code | `bloodlib::session_map` (C++ `Session::_extraData`); `Id128` extras in `bloodlib`. |
| Doc links | All point to `STYLE.md`. |

### 1.5 Bench

`BENCH.md` has the full report. 100 000 sessions, 8 shards, 30 simulated seconds, `--release`, in-process (no sockets). The table below is the first run; `BENCH.md` section 0 has the quiet-host rerun (`lobbygate` p99 90 µs, p999 328 µs, 2 292 bytes).

| Scenario | p50 | p99 | p999 | Memory for each session | Events for each second |
| --- | ---: | ---: | ---: | ---: | ---: |
| `login` (placeholder service) | 191 ns | 639 ns | 4.6 µs | 440 bytes | 893 148 |
| `lobbygate` (real core, RSA + AES handshake, NP login, ping) | 255 ns | 98 µs | 1.2 ms | 2 329 bytes, fake client included | 21 194 |

- The `lobbygate` p99 is the RSA decrypt of the hello (about 3 ms for each session, once).
- The p999 was measured on a host with other agents. ❓ A quiet host can give a lower value.
- Not covered: sockets, kernel buffers, the `net` session table and buffers, the `runtime` loop.

### 1.6 STYLE.md acceptance test

An Opus agent with only `STYLE.md` and the code ported `CliSession::UpdateBotScore` (LobbyDaemon 0x37de0, MATCH) in about 5 minutes. All gates passed. Merge `a311e14`.

| Result | Value |
| --- | --- |
| Gaps found | 12. All are now rules in `STYLE.md`: method names (R1), enum doc line (R1), dropped C++ code (R2), lock with no wait (R4), thread-local error code (R12), log text and field names (R13), caller not ported (R16, recipe step 1), rustfmt (R16), tests of a function with no actions (R17), checklist row 18. |
| Time outside `STYLE.md` | About 2 of 5 minutes, for items 2, 5, 8 and 10. The new rules answer them. |
| Next test | Run the same test again after a large `STYLE.md` change. Pick a function with packets and a `Harness` test. |

## 2. Left

### 2.1 Host seams

| Seam | Exes | Now |
| --- | --- | --- |
| SQL / database store | LobbyDaemon, PostOffice, MarketDealer, SmartCoupon | Stand-in runner. Start loads give no rows; other calls give the C++ failure. One warning at start. |
| STS codec (NP) | SmartCoupon | `NoSts`: `initialize` fails. With `np-enabled` the daemon stops at start. |
| Key file | LobbyGate | The bin reads the `[daemon] cert` file as the key blob. The C++ uses a static table. Never commit the key. The config and the launcher read the file two times; make it one read. |
| Time zone bias | LobbyDaemon | 0, with a warning. |
| Cached list reload | CacheGate | The runtime link list is fixed. A new entry after a reload does not connect. |

### 2.2 Not ported (not in the lift as MATCH code, or out of scope)

| Exe | Items |
| --- | --- |
| LobbyDaemon | NP login, character create and delete, enter world, 28 commands. Glue handlers with `LIFT_STUB` in the lift: HelloReq, Init/Start with lobby token, LostConnection, `LobbyTokenDesk::Verify`, `OnCloseLobbyGateChannel`. |
| MarketDealer | Purchase and retrieve jobs, `TaxRateDataManager`, the SuspendSale body, the agent hello (`marketdealer_packet_version` is 0). |
| PostOffice | The SQL store. The sample `gamed-list.config.xml` file is not written when it is absent. |
| crypto | Zlib/zstd broadcast, BloodCert. `ExpMod` is wrong for a 2043-bit modulus (`PARITY`). |
| MarketDealer | ❓ the 3 hello ids (1, 2, 3) are not in `MarketDealerDefine.h`. Value 1 is from `AgentSessionHandler::PacketHandler` (0x3cd0). An IDA check is necessary (agents must not open IDA). |

### 2.3 Rule alignment (STYLE.md)

These cores do not yet follow the merged `STYLE.md`. Change them in the next Rust step of that exe, with the tests.

| Rule | Cores that differ |
| --- | --- |
| R9 handler result `Result<(), HandlerError>` | smartcoupon and lobbydaemon (`bool`), marketdealer (`Handled`/`Stop`) |
| Close after a handler `false`: `Graceful` | lobbygate and lobbydaemon (`Abort`). Check the C++ close call first. |
| R7 timer token: kind in bits 63..56 | marketdealer (`(class << 32) \| id`) |
| Store names `<X>Store`, `StoreRunner`, `MemoryStore` | lobbydaemon, smartcoupon, marketdealer, cachegate |

### 2.4 Contract requests not done

| Request | From | Workaround now |
| --- | --- | --- |
| `Event::Raw` for raw links | crypto/net | `crypto::RawPacketCrypt` gives a frame |
| Local address on `Event::Connected` | smartcoupon, lobbygate | The bind address |
| `Action::SendTo` a session of another shard | cachegate/marketdealer | `route` + `Msg` |
| Listener id in `Event::Packet` and `Event::Closed` | cachegate/marketdealer | Session table lookup |
| `net` `received` gives the bytes used | net | Copy |
| One doc line for each `CloseMode` | net | — |

### 2.5 Open ❓

Count by crate: see 1.2. Each ❓ names the C++ site. Close one only when the lift settles it.

## 3. Next Rust step

### 3.1 The rule

modernize.md: one Rust step at each 10 % of counted MATCH of an exe. The step ports only the functions that reached MATCH since the last step. Packet replay and function tests are the gate. Earlier steps stay green.

### 3.2 Where each exe is

Counted MATCH (excluded symbols not counted), bns-lift `Docs/Parity/progress.tsv`, row `lift-parity-cgscd-5`:

| Exe | MATCH | Total | % | Rust step done | Next Rust step |
| --- | ---: | ---: | ---: | --- | --- |
| CacheGate | 475 | 491 | 96.7 | R95 (bns-lift `75daace`, `rust-cachegate-R95.md`) | R100 at 491 MATCH |
| LobbyGate | 688 | 739 | 93.1 | R90 | R95 at 703 MATCH |
| SmartCouponDaemon | 636 | 669 | 95.1 | R95 (bns-lift `8af60dd`, `rust-smartcoupon-R95.md`) | R100 at 669 MATCH |
| PostOfficeDaemon | 730 | 759 | 96.2 | R95 (bns-lift `75daace`, `rust-postoffice-R95.md`) | R100 at 759 MATCH |
| LobbyDaemon | 1 024 | 2 204 | 46.5 | R40 | R50 at 1 102 MATCH |
| MarketDealerDaemon | — | — | — | port of the lift code | No parity row. Its Rust steps start when the lift adds it to the parity table. |

The threshold is `ceil(total × step)`. Note: the README text line for LobbyDaemon gives 52.2 %. That number counts the 127 excluded symbols. The rule uses counted MATCH (46.5 %).

### 3.3 How to run one step

1. Read the bns-lift `progress.tsv` row that passes the threshold. Note the bns-lift commit.
2. Make the scope list: the symbols with status `MATCH` in `Docs/Parity/baseline/<Exe>.json` at that commit, minus the symbols with status `MATCH` at the anchor of the last step (first anchor: `6824f3d`).
   ```sh
   git -C bns-lift show 6824f3d:Docs/Parity/baseline/CacheGate.json > old.json
   git -C bns-lift show <new>:Docs/Parity/baseline/CacheGate.json > new.json
   python3 -c "import json,sys;o=json.load(open('old.json'));n=json.load(open('new.json'));
   print('\n'.join(sorted(s for s,v in n.items() if v.get('status')=='MATCH' and o.get(s,{}).get('status')!='MATCH')))"
   ```
3. For each symbol: find the Rust function by PDB name (doc comment `PDB:`). If it exists, compare it with the new C++ body and fix the differences. If not, port it with the recipe in `STYLE.md` section 3.
4. Gate: the function tests of each changed function, the packet replay of the exe (`loadsim replay`), and the four cargo gates. All earlier tests stay green.
5. Write `docs/handoffs/rust-<exe>-R<step>.md` with the new anchor commit.

### 3.4 Lead order for the next session

1. Done 2026-11-26 15:55 on `784dea8` (load 3.6 to 3.8): `BENCH.md` section 0. `lobbygate` p99 90 µs, p999 328 µs, 2 292 bytes for each session; `login` p99 575 ns, 440 bytes.
2. Rule alignment (2.3), one core per card.
3. A packet replay recording for each exe from the C++ lift (the `replay` arm exists; no recording file yet).
4. R95 for the four small exes as each passes its threshold. R50 for LobbyDaemon. Done: SmartCouponDaemon R95 (`7f3894b`), CacheGate R95 and PostOfficeDaemon R95 (merge `bef8bef`). Waiting: LobbyGate R95 (703), LobbyDaemon R50 (1 102 counted MATCH; EXCLUDED symbols do not count). Follow-up from PostOfficeDaemon R95: with the CacheGate link down, Rust `link_send` fails the relay request at once; the C++ `CacheGateChannel::SendRelayRequest` skips the send and lets the relay timeout end it (`post_office_daemon.rs`, ❓). A card must decide if Rust copies the C++ timing.
5. The database host seam (one `Store` trait implementation for SQL), then the end-to-end bench with sockets.

## 4. Client 167 target (owner change, 2026-11-26)

History on 2026-11-26: the owner dropped the 2016 client for NEO, and the lead reverted `kr167` (`aeedab0`). Later the same day the owner went back to the 2016 plan (`ROADMAP.md`: NEO parked). The lead reverted `aeedab0`, so `kr167` is back as built in `d0a3be7` with no rebuild. NEO work (R-6, SN rows) is parked.

The Rust server speaks the wire of the 2016 client (KR 0.0.167.5864). Server logic and server-to-server packets stay 2019 + PDB. Plan: `docs/plan/client-167-target.md`.

| Step | State | Commit |
| --- | --- | --- |
| 1. `ClientDialect` seam, LobbyGate codec behind it as `r2019` | Done. All expected bytes unchanged. 1 123 tests. | merge `547e5fa` |
| 2. 167 lobby packet table | Done by the client lift (bns-client-lift `a0b1bd9`). | — |
| 3. Wire diff 167 vs 2019 | Done: `docs/plan/wire-167-vs-2019.md`. Small gap: Hello version 49; 6 server-to-client commands lose fields (4, 7, 28 in the core; 31, 37, 55 through the LobbyD bypass). | `1bfce10` |
| 4. `kr167` dialect | Done. Version 49; no exp info in 4 and 7; cmd 28 without `now`, `time_zone_bias`, `jumping_character_state`; bypass rewrite for 31, 37, 55. Shares the unchanged code with `r2019`. Default of `lobbygate.toml` key `client_dialect`; `loadsim --dialect`. W1: 106 of 110 rows equal (`wire-167-vs-2019.md` section 4). 1 145 tests. | merge `d0a3be7` |

What step 1 gives:

| Item | Where |
| --- | --- |
| `ClientDialect` (`decode` → `ClientMsg`, `encode_with` `ServerMsg` → frame list, `packet_version`, `caps`) | `proto::client` |
| `r2019` dialect: switch tables, relay converters, list encoders moved from the core | `proto::client::r2019` |
| Frame-list write side | `proto::fragment` |
| Content ids as integer newtypes (`RaceId`, `SexId`, `JobId`, `WorldId`, `GeoZoneId`, `ItemId`, `GoodsId`) | `proto::client::ids` |
| `ClientCaps` (`Known::All` / `Known::Only`). No core uses it yet: the 2019 logic hides no content. | `proto::client::caps` |
| One dialect for each listener: `Config::client_listener: ClientListener { listener, dialect }` | `core-lobbygate` |
| Rule R18 and checklist row 19; client edge diagram | `STYLE.md`, `ARCHITECTURE.md` 3.1 |

GM (plan section 5): `DialectId` is `#[non_exhaustive]` and reserves `Gm419`. No GM code. The client lift has the GM table (bns-client-lift `7ad3e84`: GameBuilder 211 commands with the 2019 GameDaemon ids, GameDebug 213 text commands, GB session version 51 with no crypt). It waits for the GameDaemon lift.

Rule break in step 4: a subagent of the step-4 agent opened `ida/lift/LobbyDaemon/LobbyDaemon.exe.i64` (read only) for W1. The lead brief said "never open IDA", but the agent did not pass that rule to its subagent. The facts from that read have a ❓ mark. Rule for agent briefs: each agent must copy the "Never" rules into each subagent brief.

Open (❓):

- W1: 22 bypass requests have no Rust type. Their LobbyD handlers are `LIFT_STUB`. Only the IDA read gave their formats. Check them again when the lift has these handlers. Rows 33-35 (`CheckCharacterName*`) have no server site.
- W3: wire order = field order. Plan step 6 (first login of a real 167 client) settles it.

- The cached client lists (world list, PC cafe list, contents rule list, announce) hold the bytes of one dialect. A second client listener on one LobbyGate needs a cache for each dialect.
- `RaceId` sign, `JobId` width (C++ `char` vs `short`), `GoodsId` (content or instance).
- W1-W5 in `docs/plan/wire-167-vs-2019.md`.

## 5. R-4 sync with the C++ lift (owner change, 2026-11-27)

Owner, 2026-11-27: "we need the modern rust version to move aswel and get uptodate with c++ lift version". The 10 % step gate (section 3) is gone. Rust ports every lifted C++ function now, then follows each C++ land.

### 5.1 Method

| Item | Value |
| --- | --- |
| Tool | `tools/coverage/coverage.py` (commit `0daa9c6`). It reads `bns-lift/Docs/Parity/baseline/<Exe>.json` and gives each symbol one status. |
| Status | `ported` (a Rust `PDB:` line names it), `replaced` (rule in `tools/coverage/rules.tsv`: infrastructure that the modern runtime replaces), override (`tools/coverage/overrides/<card>.tsv`: dropped, folded, other Rust form), `todo`. |
| Output | `docs/coverage/<Exe>.tsv` and `docs/coverage/summary.md` (`--write`; lead only). |
| Sync check | `coverage.py --check` exits 1 when bns-lift main has a symbol that the committed `<Exe>.tsv` does not have. |
| Scope | MATCH and DIFF symbols (DIFF code is lifted logic too). EXCLUDED symbols are not counted. |

### 5.2 Start (anchor bns-lift `69967df`)

| Exe | Symbols | ported | replaced | todo MATCH | todo DIFF |
| --- | ---: | ---: | ---: | ---: | ---: |
| CacheGate | 491 | 95 | 328 | 66 | 2 |
| SmartCouponDaemon | 668 | 192 | 352 | 120 | 4 |
| PostOfficeDaemon | 758 | 154 | 352 | 241 | 11 |
| LobbyGate | 738 | 184 | 402 | 137 | 15 |
| LobbyDaemon | 1 324 | 173 | 362 | 570 | 219 |

### 5.3 Cards

Scope files and the common brief: `bns-wt/r4-scope/` (outside the repo). Worktrees: `bns-wt/r4-<card>`. Cargo target: bns-ded `~/target/r4-<card>` (delete after merge).

| Card | Wave | Scope | Symbols | State |
| --- | --- | --- | ---: | --- |
| shared | 1 | Library symbols that 2 or more exes use (BigInteger, Packet*, Daemon, Db*, configs) | 123 | merged 2d39d2b: 18 ported, 71 replaced, 27 folded, 7 dropped (handoff `rust-r4-shared.md`; C++ packet vectors in `proto/testdata`). Follow-ups: core-lobbygate must use `shared::contents_rule_config_definition`; host console route for Reload/Cooldown; config dir = exe dir; SQL client |
| cglg | 1 | CacheGate, SmartCouponDaemon, LobbyGate | 120 | merged 42e286a: 43 ported, 47 replaced, 18 folded, 12 dropped, 0 left (handoff `rust-r4-cglg.md`). Follow-up: `zstdPacketCompress` drop rests on the old broadcast ❓ (client wire); check it |
| pod | 1 | PostOfficeDaemon (+ `link_send` timing follow-up) | 148 | merged 6d83a11: 119 ported, 12 replaced, 8 folded, 9 dropped (handoff `rust-r4-pod.md`). `link_send` follow-up settled (6365dc7). Follow-ups: `economy` text parser (`parseHexInt` "0x"/overflow, quoted `parseString`) differs from C++ (❓); DB connect is a stub |
| ld-session | 1 | LobbyDaemon login, CliSession, NP, account inventory, charge | 366 | merged 253b86e: 321 ported, 20 replaced, 10 folded, 15 dropped (handoff `rust-r4-ld-session.md`). `GateRequest` arm for cmd 100 done; NP / AccountInventory / NpGameService stand-ins replaced. Follow-ups: `LobbyDaemon::initialize` (0x9b300, banned word filter load) and the onStart steps not ported; BannedWordFilter stand-in stays; TencentUic dropped; 45 ❓, 24 BUG |
| ld-char | 1 | LobbyDaemon characters, LobbyDB, services, locale | 166 | merged 0ed2618: 162 ported, 1 replaced, 3 folded (handoff `rust-r4-ld-char.md`). Follow-ups: 16 service LobbyDB procs are `LIFT_STUB` in C++ (names guessed, 32 ❓); `CharacterConfig` keys → `Config`; `character_seam.rs` stand-ins to replace when ld-session / ld-world merge; jobs dead_code until gate handlers are lifted; Extend...WithAccountInventoryItemReq needs a `GateRequest` arm |
| ld-world | 2 | LobbyDaemon game world, GamedChannel, InfoGate, PostOffice channel | 240 (221 + 19 EXCLUDED) | merged 777ad16: 159 ported, 6 replaced, 1 folded, 10 dropped, 45 left → ld-world-2 (handoff `rust-r4-ld-world.md`). character_seam stand-ins replaced; ExtendJumping sends done. Follow-ups: post office route open; GameTimeScheduler Start/Schedule; ChangeCharacter*/RenameCharacter jobs; `LobbyErrorDesc` table; pc-id shard order PARITY note |
| ld-world-2 | 2 | The 45 left of ld-world (game-world jobs + starters) | 45 | running |

### 5.4 After the waves

For each C++ land on bns-lift main: run `coverage.py --check`. Port the new symbols (one small card), then `--write` and commit with the new anchor.
