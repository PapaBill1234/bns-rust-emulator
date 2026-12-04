# Branch `2016`: agent guide

Lift the 2016 KR client protocol and data (build 0.0.167.5864) directly into Rust.
Work in a logical order: follow the path of the live client. Do not pick random functions.

## 1. Goal

| Item | Rule |
| --- | --- |
| Target client | KR 0.0.167.5864 (`unpacked_Client.exe`, 32-bit). It decides every client packet and every data table. |
| Output | Rust in this repository. No C++ step. |
| Proof of done | The live 167 client on the laptop gets past the step (log + pcap), and a test vector holds the bytes. |
| Not a goal | Byte-matching. The plugin skills come from a byte-matching project; section 4 says which parts apply. |

## 2. Evidence (authority order)

| # | Source | Trust |
| --- | --- | --- |
| 1 | 167 client code and live 167 traffic (pcap, client log) | Decides. |
| 2 | 419 GM PDB names on the 167 IDB through BinDiff (build3 `~/bdtest/c167-named/unpacked_Client.exe.i64`, 56.3 % named) | Names without prefix: sim ≥ 0.9 or VERIFIED. `bdq_` = not checked. `bdv_` = low sim, check VERIFIED. Facts: private-project `notes/bindiff-build3.md`. |
| 3 | 2019 + PDB server lift (existing crates) and 381 client | Logic reference only. Never a source for a 167 field layout. |

Every lifted item gets an evidence comment:

```rust
// 167: 0x5D4320 `LoadXmlData` (BinDiff 419 sim 0.98, VERIFIED)
```

Mark a fact that nobody checked with ❓. Do not guess a field.

## 3. Project adapter

| Verb | This project |
| --- | --- |
| `build` | `cargo build --workspace` |
| `match <unit>` | `cargo test -p <crate> <filter>` (test vectors from the 167 client or a pcap) |
| `diff <packet>` | Compare our encoded bytes with the pcap bytes or with the client parse function (`167` address). |
| `gate` | `cargo fmt --check && cargo clippy --workspace && cargo test --workspace` |
| `disasm` / `xref` / `class` | IDA on the named 167 IDB (build3, `idat -A -S`), or the IDA MCP server on a local copy. |
| `live` | VPS `~/bns-stack/start.sh`, laptop `vps-on.bat` + `start.bat`. Facts: private-project `notes/rust-stack-vps.md`. |
| `permute` | Not used. |

Policies: run the real client for checks. Commit author is Claude. Never commit keys, account files or client binaries.

## 4. Plugin skills (`.claude/skills/`)

Source: [lemiur/Game-Decompilation-Skill-For-Claude](https://github.com/lemiur/Game-Decompilation-Skill-For-Claude) @104a9bf, CC BY 4.0 (`.claude/skills/LICENSE-gdskill`). The files are not changed.

| Skill | Use on this branch |
| --- | --- |
| `orchestrator` | Yes: plan units in dependency order, one unit at a time, a ledger of done units. |
| `decomp-code-rules` | Yes, the reader test and naming rules. Read "source" as Rust. Ignore the compiler rules. |
| `helper-recovery` | Yes: find the shared client helpers (packet reader/writer, string, container) and lift them once. |
| `wall-identifier` | Partly: its referent / call-set / control-flow order helps to find why a packet is wrong. Register and schedule classes do not apply. |
| `matcher` | Method only (evidence first, one change at a time). No byte score. |
| `permute`, `native-platform-porting` | No. |

## 5. Order of work

The order is in `docs/plan/2016-lift-order.md`. Take the first open unit. A unit starts only when the units it depends on pass `live`.
