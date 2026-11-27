# bns-rust-emulator

Private repo. Rust port of the BnS server exes. The logic source is the C++ lift (bns-lift, 2019 build + PDB).

| File | Content |
| --- | --- |
| `ARCHITECTURE.md` | Crates, data flow, shard model, messages, error rules. |
| `STYLE.md` | Code rules, design reasons, port recipe, review checklist. |
| `BENCH.md` | Load simulator results. |
| `docs/handoffs/` | Reports of each Rust step. |

## Status (2026-11-27)

Source: `docs/coverage/summary.md` (anchor bns-lift `74e3c22`). Done = ported + replaced + override.

| Exe | C++ symbols | Done | Open (todo) | Crate |
| --- | ---: | ---: | ---: | --- |
| CacheGate | 491 | 491 (100 %) | 0 | `core-cachegate` |
| SmartCouponDaemon | 668 | 668 (100 %) | 0 | `core-smartcoupon` |
| PostOfficeDaemon | 758 | 758 (100 %) | 0 | `core-postoffice` |
| LobbyGate | 738 | 738 (100 %) | 0 | `core-lobbygate` |
| LobbyDaemon | 1324 | 1103 (83 %) | 221 (168 MATCH, 53 DIFF) | `core-lobbydaemon` |
| GameDaemon | - | not started | - | - |

| Item | State |
| --- | --- |
| Last merge | R-4 `ld-session`: LobbyDaemon login, CliSession, NP, account inventory, charge (366 symbols) |
| Next | R-4 `ld-world` card |
| Other crates | `bloodlib`, `contract`, `core-marketdealer`, `crypto`, `economy`, `host-headless`, `loadsim`, `net`, `proto`, `runtime`, `shared` |
| Build host | bns-ded (`docs/handoffs/`, handoff 0) |

Build and check:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target x86_64-pc-windows-gnu
```

No binaries, PDBs, IDA databases, keys or passwords in this repo. Write `keyhere` for a key.
