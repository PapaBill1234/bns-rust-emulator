# Integration wave 1 (rust-port-1, step 3)

The lead wrote this brief on 2026-11-26. All 10 step-2 branches are on `main`. The contract batch (`d032428`) and `Cx::wall` (`6400665`) are on `main`.

## Rules

All rules of `bns-lift/Docs/Plan/rust-port-brief.md` ("Rules (all agents)") apply. Also read `ARCHITECTURE.md` and `STYLE.md`. (`docs/style/` was merged into `STYLE.md` in `877b91f`.)

| Rule | Detail |
| --- | --- |
| Worktree | `git -C /home/ubuntu/Documents/Codex/private-project/bns-rust-emulator worktree add /home/ubuntu/Documents/Codex/bns-wt/int-<name> -b int/<name> main` |
| Build | `export CARGO_BUILD_JOBS=2`. The host has 8 cores and other agents build at the same time. Do not build `--release` (only agent `loadsim` may). |
| Disk | The disk is nearly full. Do not copy `target/`. Do not make other worktrees. |
| Ownership | Edit only the files in your row. If you need a change in another file, write a local stand-in marked `// LIFT: move to <crate::path>` and ask in your report. |
| Gates | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check --workspace --target x86_64-pc-windows-gnu`. All green before each commit. |
| Commits | `git -c user.name=Claude -c user.email=noreply@anthropic.com commit --no-verify`. No Co-Authored-By. Many small commits are good. |
| Logic | The C++ lift in `bns-lift/src/` is the only source of logic. It is read only. Do not commit to bns-lift. |
| Secrets | No keys, passwords, certificates, binaries, PDBs or IDA files. Write `keyhere` for a key. |
| Never | Read `~/.claude/.credentials*`, auth files, gateway keys or the IDA licence. Open IDA. Touch `slice/*` branches. Push. |
| Report | Last message: what you did, what is left, the requests to the lead, the test count, the last commit hash. |

## The proto swap (agents lobby, economy, coupon)

Each core has a temporary `src/packets.rs`. `proto` has the canonical packet types. Do this for each core:

1. For each packet in `packets.rs`, find the `proto` type. If the `proto` type is missing or differs from the C++ lift, fix the `proto` module that you own (see your row). Give the C++ source of the fix.
2. Write a byte-compare test before the swap: encode the same values with the old type and the `proto` type and compare the bytes. Decode in the two directions. Keep the test until the swap is done, then delete the old type.
3. Swap the core to the `proto` type. Delete `packets.rs` when it is empty. Keep a core-local type only when `proto` cannot hold it; mark it `// LIFT:` with the reason.
4. Swap the fragment stand-ins to `proto::fragment` (`FragmentPacket`, `FragmentPacketConcatenater`). `proto/src/fragment.rs` is owned by agent `lobby`. Other agents only call it.
5. Remove the wall-clock workarounds: use `cx.wall` (`contract::UnixTime`, PDB `_time64`).

## The bin wiring (agents lobby, economy, coupon)

Each bin in `crates/host-headless/src/bin/<exe>.rs` now runs a placeholder core. Do this:

1. Set the real core as the `Service`.
2. Launch with `host_headless::stack::StackLauncher`. Give each listener and link a real crypt factory from `crypto` (client sockets: the C++ handshake crypt; daemon links: the C++ trusted crypt). Use the listener and link ids from the core consts.
3. Give the real job runner of the core. A job that needs a database stays a host seam: give a stand-in runner that answers with the C++ failure code, mark it `// LIFT:`, and log one warning at start.
4. Add one test in `crates/host-headless/tests/` that starts the bin stack on free ports and does one real handshake or hello.

## Agents

| Name | Branch | Files you own | Task |
| --- | --- | --- | --- |
| lobby | `int/lobby` | `crates/core-lobbygate/**`, `crates/core-lobbydaemon/**`, `crates/proto/src/lobby_gate*` (file and dir), `crates/proto/src/lobby_lobby_gate*`, `crates/proto/src/fragment.rs`, `crates/host-headless/src/bin/lobbygate.rs`, `crates/host-headless/src/bin/lobbydaemon.rs`, new tests in `crates/host-headless/tests/lobby_*.rs` | Proto swap, fragment swap, wall clock, bin wiring for LobbyGate and LobbyDaemon. |
| economy | `int/economy` | `crates/core-cachegate/**`, `crates/core-marketdealer/**`, `crates/core-postoffice/**`, `crates/economy/**`, `crates/proto/src/cache_*`, `crates/proto/src/market_*`, `crates/proto/src/post_office*` (files and dirs), the bins `cachegate.rs`, `marketdealer.rs`, `postoffice.rs`, new tests `crates/host-headless/tests/economy_*.rs` | Proto swap, fragment swap (four copies: economy `fragment_packet.rs`, cachegate, marketdealer, and the ThreadFreePacketPump stand-in in marketdealer moves to `economy`), wall clock, bin wiring. |
| coupon | `int/coupon` | `crates/core-smartcoupon/**`, `crates/shared/**`, `crates/bloodlib/**`, `crates/proto/src/smart_coupon*` (files and dirs), the bin `smartcoupon.rs`, new tests `crates/host-headless/tests/coupon_*.rs` | Proto swap and bin wiring for SmartCouponDaemon. Then the dedup below. |
| loadsim | `int/loadsim` | `crates/loadsim/**`, `BENCH.md` | Real-core scenario and the 100 000 bench. |
| style | `int/style` | `STYLE.md`, `docs/style/**` | Merge the style sections. |

### Dedup (agent coupon)

`shared` and `bloodlib` both have `xml_reader`, `daemon_config` and `Id128`. `bloodlib` has the PDB-faithful version (XmlCfgDef tables). Keep the `bloodlib` version. Delete the `shared` copy. Change the users to `bloodlib`. If a user is in a crate that you do not own, keep a `pub use bloodlib::...` in `shared` marked `// LIFT: remove after <crate> uses bloodlib` and ask in your report.

### Loadsim (agent loadsim)

1. Add a scenario `--service lobbygate`. It runs the real `core-lobbygate::LobbyGate` core (through the `Service` trait only, and the wire bytes only: the agent `lobby` changes its internal types at the same time). Each fake client does the C++ client steps: connect, the handshake with the real `crypto` client side, the first NP or login packet that the core accepts, then a keep-alive at the C++ period. A `LinkScript` plays LobbyDaemon. If a step needs a database answer, stop the script at that step and write the step in `BENCH.md`.
2. Run `--sessions 100000 --shards 8 --seconds 30` for `login` and `lobbygate` in `--release`. Run it alone: wait until `uptime` load is below 4 and say the load in `BENCH.md`.
3. Write `BENCH.md`: the host (cores, RAM, OS), the command, the memory per session (RSS delta and the table bytes), p50/p99/p999 per event kind, the events per second, and the steps that each client does. Say what the numbers do not cover (no sockets, no kernel buffers).

### Style (agent style)

Merge `STYLE.md` and the 15 files in `docs/style/` into one `STYLE.md`. The brief order: "The lead merges the sections into one clean document. It removes conflicts and gives one rule for each case. Test: the document must be enough for an Opus agent with no other context to port a new function in the same style."

1. Read all 16 files and the code that they cite. When two sections give different rules for one case, read the code on `main` and keep the rule that most of the code follows. List each conflict and your choice in your report.
2. Keep: a short good and bad example for each rule; the design choices and the reason; the recipe "port one C++ function" with one worked example from the lift (pick a function that is on `main` now and give the C++ path and the Rust path); the reviewer checklist.
3. Move crate facts that a porter needs (packet macro, `Fields` strings, crypt factories, job runner, `Harness::with_cx`, `cx.wall`, `SendRaw`, `CloseListener`, `StopReconnect`) into the rule where a porter uses them. Do not keep one section per crate.
4. Delete `docs/style/` at the end. Keep `STYLE.md` below 12 000 tokens.
5. Check each code example: the names must exist on `main`.
