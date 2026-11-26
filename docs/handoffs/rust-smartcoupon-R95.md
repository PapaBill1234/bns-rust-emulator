# SmartCouponDaemon R95

Rust step R95 of SmartCouponDaemon (rule: `bns-lift/Docs/Plan/modernize.md`, one Rust step at each 10 % of counted MATCH). The lead did this step on 2026-11-26.

| Item | Value |
| --- | --- |
| Trigger | bns-lift `Docs/Parity/progress.tsv` row `lift-lobbydaemon-v2b-merge-03c`: SmartCouponDaemon 636/669 MATCH (95.1 %). Threshold `ceil(669 × 0.95)` = 636. |
| Last anchor (R90) | bns-lift `6824f3d` (633 MATCH) |
| New anchor (R95) | bns-lift `8af60dd` (636 MATCH) |
| Next step | R100 at 669 MATCH |

## 1. Scope

Symbols with status `MATCH` in `Docs/Parity/baseline/SmartCouponDaemon.json` at `8af60dd` and not at `6824f3d` (recipe: `rust-port-1.md` section 3.3). 3 new, 0 lost.

| Symbol | Lift commit | Lift change | Rust result |
| --- | --- | --- | --- |
| `wmain` | `4304680` | `extern "C"` removed. cl gives the function an EH state. The body did not change. | `host-headless/src/bin/smartcoupon.rs` `main`: `PDB:` doc added. The exit code differs (`// LIFT:`, reason in the code). No logic change. |
| `wmain$dtor$0` | `4304680` | The unwind funclet that destroys the stack daemon. | The `Drop` of the core. No code. |
| `RefCntObject::operator delete(void*, wchar_t const*, int)` | `af13b4c` | The matching delete of the placement `new` with file and line. The compiler calls it when a constructor throws. | No Rust code: ownership frees memory. Rust has no placement new. |

## 2. Other lift changes in the window

bns-lift `58ea5e4` (`lift-lobbydaemon-v2b-scd-01a`) changed SmartCouponDaemon code that did not reach MATCH. The lead compared each hunk. They change the code shape only (store order, branch layout, inlining). The behavior is the same, so the Rust code does not change.

| C++ function | Change | Behavior |
| --- | --- | --- |
| `DaemonConfig::Dump` | Reads `def.offset` in each case. The "N/A" path of `CFG_IP` comes first. | Same log lines. |
| `GameEventConfig::SetupGameEventListFromXml` | The daemon-type search returns 0 for an unknown name (the old loop gave 2 and tested `< 2 && != 0`). The loop runs under a root test. | Same accepted names (index 1 only). Same 186 log. Same `true` for a document with no root. |
| `NPChannel::SendMsg` | The chunk copy uses `Packet::Add`. One `Packet::Clear`, from `~Packet`. | Same chunks of 3 998 bytes. |
| `HandleSmartCoupon_HelloReq` | Reads port and address first. An `else` block sets the null pointer. | Same. The `// BUG:` at 0x81BD (old daemon given to `ReplaceDaemon`) stays in the two ports. |

## 3. Gate

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check --workspace --target x86_64-pc-windows-gnu` | All green. 1 145 tests, 0 failed. |
| Packet replay | Not run. There is no SmartCouponDaemon recording yet (`rust-port-1.md` section 3.4 item 3). This step changes no packet code. |
| Function tests | No function changed. |
