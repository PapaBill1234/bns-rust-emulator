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

## 0. Lead resume (R-4 sync, updated 2026-11-28)

Read this section, then section 5. Owner rule: lead context below 50k; after each step or agent batch, update this section and answer "ready for clear" (`private-project/handoffs/lead-context-rule.md`).

| Item | Value |
| --- | --- |
| Main | see `git log -1`; coverage: `docs/coverage/summary.md` |
| Merged | cglg (`42e286a`, 120/120), shared (`2d39d2b`, 123/123), pod (`6d83a11`, 148/148), ld-char (`0ed2618`, 166/166, 1 523 tests), ld-session (`253b86e`, 366/366, 1 910 tests), ld-world (`777ad16`, 176/221), ld-world-2 (`a15aac2`, 45/45), wire-1 (`6296b7a`, 6/6), wire-2 (`b5d4406`, 5/6), gd-1 (`f6cbb6b`, 264/264, 2 324 tests), gd-2 (`63b8f10`, 262/262, 2 433 tests), gd-3 (`ae75d32`, 30/30, 2 462 tests). Waves done: todo 0 in all 6 exes incl. GameDaemon (anchor bns-lift `91f2150`) |
| Brief + scopes | `private-project/bns-wt/r4-scope/BRIEF.md`, `<card>.tsv` |
| Merge | `bns-wt/r4-scope/merge-ded.sh int/r4-<card> "<msg>"` (git on this host, four gates on bns-ded with cargo +1.99.1), then `python3 tools/coverage/coverage.py --write`, commit docs, push origin and `git push bns-ded-bns:src/bns-rust-emulator main`, `git worktree remove ../bns-wt/r4-<card>`, `ssh bns-ded-bns 'rm -rf ~/target/r4-<card> ~/src/wt/r4-<card>'` |
| Build host | bns-ded since 2026-11-27 (`/data/parity-v2/dedops/RUST-ON-BNS-DED.md`). Agents use `bns-wt/r4-scope/gate-ded.sh` and `ded-cargo.sh`. No target dir on `/data`. Never build2/build3. |
| Review per card | author Claude; no non-text files; read the `dropped` lines of `tools/coverage/overrides/r4-<card>.tsv`; new IDA files vs `/tmp/r4/ida-before.txt` (9 files) |

Running agents: none. This lead session (after the 05:55Z clear) landed 4 items: wire-2, gd-1, gd-2, gd-3. Ready for clear. Old agents (loadsim, cglg, ld-session, ld-session-ai) stopped 2026-11-28 (work merged). This host has no git identity: set `GIT_COMMITTER_NAME/EMAIL` (and author) to `Claude <noreply@anthropic.com>` for each commit and merge.

Agent limit (owner 2026-11-27 14:42Z, `/data/parity-v2/operator/agent-limit-2026-11-27.md`): at most 1 subagent at a time, no Workflow, no fan-out. The card agent must not start subagents (BRIEF.md Never rule). Run one card at a time.

Rules (owner 2026-11-27): answer "ready for clear" only when no background agent and no background shell of the lead session runs; never stop an agent for it. Disk: delete each target dir at merge.

Do not read an output file whole (it is the full transcript); use `tail -c 3000`. Branch progress: `git log --oneline main..int/r4-<card>`.

Next: (a) GameDaemon: lead decision 2026-11-28 (owner: work on without questions): `coverage.py` tracks GameDaemon (`2e8b694`, 598 symbols, todo at bns-lift `4b349ce` after gd-1: 257 MATCH + 5 DIFF). gd-1, gd-2, gd-3 merged (crate `core-gamedaemon`, GameDaemon 538 ported + 103 replaced, todo 0). gd-3 note: `Creature` is no longer `Copy` (`rust-r4-gd-3.md`). Next GD card: new lands after bns-lift `91f2150` (`coverage.py --check`). (b) left from wire-2: `setupNpScheduleInfo` (0x9f130) and `getGameTimeResponse` (0xd8360) are `LIFT_STUB`; `SendRegisterPostReq` has no lifted caller (`rust-r4-wire-2.md`). (c) enter world waits on 4 C++ `LIFT_STUB` bodies (`rust-r4-ld-world-2.md`). Then for each C++ land: `coverage.py --check`, port the new symbols. Follow-ups: `zstdPacketCompress` drop (cglg) rests on the broadcast ❓; LobbyGate addresses that differ from the lift (`rust-r4-cglg.md` 4). R95 `link_send` follow-up: done (6365dc7). After each merge: set ROADMAP R-4 and section 5.3.


## 1-4. Archive

Sections 1 (done), 2 (left), 3 (next Rust step), 4 (client 167 target) are in `rust-port-1-archive.md` with the same numbers. Read them only when a task needs them.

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
| ld-world-2 | 2 | The 45 left of ld-world (game-world jobs + starters) | 45 | merged a15aac2: 38 ported, 7 replaced (handoff `rust-r4-ld-world-2.md`). Enter world stops at 4 lift stubs (`responseChargeGetInfo`, `expireChargeGetInfo`, `tryEnterGameWorld`, `issueGameWorldToken`; IDA only) → SYSTEM_ERROR. Config keys default false; ContentsRuleConfig not loaded in LD |
| wire-1 | follow-up | Config wiring (6 items) | 6 | merged 6296b7a (handoff `rust-r4-wire-1.md`): LD `Config` keys, ContentsRuleConfig in LD, LG on the shared reader, `BnSFilterName.txt` load, exe config dir, LG `bns.common.config.xml`. Left: see section 0 Next (b) |
| wire-2 | follow-up | BnsCommonConfig in LD, localeset, GameTimeScheduler, setupNpScheduleInfo, post office route, empty config-path | 6 | merged b5d4406 (handoff `rust-r4-wire-2.md`): 5 done; `setupNpScheduleInfo` is LIFT_STUB in C++. Scheduler time = UTC + `time_zone_bias` (no DST, PARITY) |
| gd-1 | 3 | GameDaemon data + infra (Property, Dr*, Tran), crate `core-gamedaemon` | 264 | merged f6cbb6b: 246 ported, 18 replaced (handoff `rust-r4-gd-1.md`). Open: `GameTranDef` data and Property `FieldDef`/`SyncBufferDef` layouts are empty in the lift; `DrAliasMapImpl::Clear`, `DrMultiKeyElMap::get` reconstructed (❓); no zstd crate yet |
| gd-2 | 3 | GameDaemon play classes (DuelBot, Summoned, Npc, Pc, AttractionState) + new lands | 262 | merged `63b8f10` |
| gd-3 | 4 | GameDaemon new lands up to bns-lift `91f2150` (effects, zones, RankingResult) | 30 | merged `ae75d32` |

### 5.4 After the waves

For each C++ land on bns-lift main: run `coverage.py --check`. Port the new symbols (one small card), then `--write` and commit with the new anchor.
