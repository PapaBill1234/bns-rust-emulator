# Branch `2016`: agent guide

Lift the 2019 server binaries (with PDB) directly into Rust. There is no C++ step.
The Rust server talks to the 2016 KR client (build 0.0.167.5864) through the `kr167` dialect.
Work in a logical order: follow the path of the live client. Do not pick random functions.

## 1. Sources

```
2019 server binary + PDB ──lift──▶ Rust core-* (logic) ──kr167 dialect──▶ 2016 client
                                          ▲
167 client ── packet layouts, data tables ┘
```

| Layer | Source | Trust |
| --- | --- | --- |
| Server logic | 2019 server binaries + PDB (names, types, struct layouts), IDA pseudocode | Decides the logic. |
| Client packets and data tables | 167 client code, live 167 traffic | Decides the wire and data format. |
| Names in the 167 client | 419 GM PDB through BinDiff (build3 `~/bdtest/c167-named/unpacked_Client.exe.i64`, 56.3 % named) | No prefix: sim ≥ 0.9 or VERIFIED. `bdq_` = not checked. `bdv_` = low sim, check VERIFIED. Facts: private-project `notes/bindiff-build3.md`. |
| Behaviour oracle | The 2019 daemon exe that belongs to the PDB (LobbyDaemon MD5 19efc11c), under Wine | Decides when the pseudocode is not clear. ❓ Nobody has run the 2019 daemons under Wine yet. The 381 daemons in `bns-wine/` do run, but they are a later build: a difference there can be a version change, not a lift error. Use 381 only as a hint. |
| C++ lift `bns-lift` | Earlier work | Use a byte-matched function as a reference when it exists. Do not wait for it. |

Every lifted Rust function gets an evidence comment:

```rust
// 2019: LobbyDaemon 0xc2d90 `HandleLobbyLobbyGate_InitSessionWithNPTokenReq`
// 167:  cmd 6 `LoginWithLobbyTokenReq` (lobby-commands.tsv row 6)
```

Mark a fact that nobody checked with ❓. Do not guess a field or a branch.

## 2. Proof without a byte match

Rust cannot byte-match MSVC output. These checks replace the byte match. Run them in this order. The cheap checks come first.

| # | Check | Cost | What it proves |
| --- | --- | --- | --- |
| 1 | Structure check (script): the callees, constants, string literals and packet ids of the 2019 function are all in the Rust function or in its `2019:` notes. | Script, almost 0 tokens | Nothing is missing or added (the referent and call-set classes of `wall-identifier`). |
| 2 | Unit test with each branch of the 2019 function (each `if`, each error code). | Small | The control flow is the same. |
| 3 | Differential test: the same input packets go to the 2019 daemon (Wine) and to the Rust daemon. The output packets and DB writes must be equal. | Setup once per daemon, then a script | The behaviour is the same. |
| 4 | Live 167 client gets past the step. A pcap test vector holds the bytes. | Live run | The 2016 wire is correct. |

A unit is done when checks 1, 2 and 4 pass. Check 3 is required when the daemon has a Wine oracle setup. ❓ The 2019 LobbyDaemon under Wine and the packet replay are not built yet.

## 3. Project adapter

| Verb | This project |
| --- | --- |
| `build` | `cargo build --workspace` |
| `match <unit>` | `cargo test -p <crate> <filter>` + the structure check |
| `diff <function>` | Structure check report: missing callees, constants, strings |
| `gate` | `cargo fmt --check && cargo clippy --workspace && cargo test --workspace` |
| `disasm` / `xref` / `class` | IDA on the 2019 server IDB (PDB loaded); 167 client: named IDB on build3 (`idat -A -S`) |
| `oracle` | 2019 daemon under Wine (check 3) |
| `live` | VPS `~/bns-stack/start.sh`, laptop `vps-on.bat` + `start.bat`. Facts: private-project `notes/rust-stack-vps.md`. |

Policies: commit author is Claude. Never commit keys, account files or binaries.

## 4. Plugin skills (`.claude/skills/`)

Source: [lemiur/Game-Decompilation-Skill-For-Claude](https://github.com/lemiur/Game-Decompilation-Skill-For-Claude) @104a9bf, CC BY 4.0 (`.claude/skills/LICENSE-gdskill`). The files are not changed. They are written for byte-matching C/C++. Read them with these changes:

| Skill | Use on this branch |
| --- | --- |
| `orchestrator` | Yes: units in dependency order, one unit at a time, a ledger of done units. |
| `decomp-code-rules` | Yes: the reader test and naming rules, for Rust. Ignore the compiler rules. |
| `helper-recovery` | Yes: find shared helpers (packet reader/writer, containers, DB calls) and lift each one once. |
| `wall-identifier` | Its first two classes (referent, call set) are check 1. Ignore the register and schedule classes. |
| `matcher` | Method only: evidence first, one change at a time. "Match" means checks 1–4, not bytes. |
| `permute`, `native-platform-porting` | No. |

## 5. Order of work

The order is in `docs/plan/2016-lift-order.md`. Take the first open unit. Lift a function only when a unit needs it: start at the packet handler and follow its callees. A unit starts only when the units it depends on pass `live`.
