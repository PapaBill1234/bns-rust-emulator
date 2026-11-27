# PostOfficeDaemon R95

Rust step R95 of PostOfficeDaemon (rule: `bns-lift/Docs/Plan/modernize.md`, one Rust step at each 10 % of counted MATCH). An agent did this step on 2026-11-27.

| Item | Value |
| --- | --- |
| Trigger | bns-lift `Docs/Parity/progress.tsv` row `lift-lobbydaemon-v2b2-ses3`: PostOfficeDaemon 724/759 MATCH (95.4 %). Threshold `ceil(759 × 0.95)` = 722. |
| Last anchor (R90) | bns-lift `6824f3d` (712 MATCH) |
| New anchor (R95) | bns-lift `75daace`, row `lift-lobbydaemon-v2b2-bip2` (730 MATCH, 96.2 %) |
| Next step | R100 at 759 MATCH |

## 1. Scope

Symbols with status `MATCH` in `Docs/Parity/baseline/PostOfficeDaemon.json` at `75daace` and not at `6824f3d` (recipe: `rust-port-1.md` section 3.3). 18 new, 0 lost. 12 symbols are the same as in `rust-cachegate-R95.md` (shared BloodLib and BloodCrypto code). No symbol has a behavior change. The Rust work is `PDB:` doc lines only.

| Symbol | Lift commit | Lift change | Rust result |
| --- | --- | --- | --- |
| `HandlePostOfficeHelloReq` | `8f57c50`, `8637df1` | `0 < Decompose` replaces `== 0` (the result is `unsigned short`, so the test is the same). Log order and constant-first tests. | Code shape only. `core-postoffice/src/agent_packet_handler.rs`: the `PDB:` name was `HandlePostOffice_HelloReq`. Now `HandlePostOfficeHelloReq` (0x1a6f0). The tests `handle_post_office_hello_req_ok` and `_fail_reasons` exist. |
| `RetrieveCharacterInfoRelayContext::ComposeResponsePacket(Packet&)` | `8f57c50`, `e0442a0`, `65bdf14`, `08e86ce`, `7b6f2ab` | A local result state. The log reads the fields after `Compose`. `convertFailReason` is private. | Code shape only. `core-postoffice/src/relay_context.rs` `process_relay_response`: `PDB:` lines added (0x1e230). SUCCESS gives cmd 5, the 3 fail states give cmd 6. A `// LIFT:` note: the C++ default case (CRASH log) cannot occur in Rust. |
| `CheckPostCapacityRelayContext::ComposeResponsePacket(Packet&)` | the same | The same. | Code shape only. `PDB:` lines added (0x9570). SUCCESS gives cmd 8, the 3 fail states give cmd 9. |
| `Channel::Send(Packet const*, Session const*)` | `7bf7478`, `8cb93d2` | `SendFragmentRelayRequest` (0x71e0) passes the session from `GetSession`. The old `// BUG:` (a lost session reference) is gone. | Reference count only. The wire is the same. `core-postoffice/src/post_office_daemon.rs` `link_send`: `PDB:` line added (0x2c160, and the inline send of `SendRelayRequest` 0x7000). A `// ❓` note on the link-down result (section 4). |
| `Console::Flush` | `c4cd145` (accept) | No source change. It reached MATCH with the `pod-01` baseline (an empty virtual function). | No Rust equivalent (console). |
| `operator delete[](void*, void*)` | `ef90562` | Placement array delete that writes a CRASH log. | No Rust equivalent: Rust has no placement new. |
| `Daemon::Start` | `ef50beb` | `noinline`. | Code shape only. `launch.rs` has the `PDB:` line. |
| `ThreadManager::Initialize` | `ef50beb` | `noinline`. | No Rust equivalent (runtime shards). |
| `PipeConsole::SetInvalidInfo` | `6265be2` | The key search is in each branch. | No Rust equivalent: the PostOfficeDaemon port has no pipe console list. The C++ callers are the CacheGate link events (`CacheGateChannel.cpp`). |
| `RefCntObject::operator delete(void*, wchar_t const*, int)` | `af13b4c` | EH cleanup of the placement `new` in `Port::Initialize`. | No Rust equivalent. |
| `Session::Session` | `c670f88` | Calls `BaseMemoryManager::Instance()`. | No Rust equivalent (memory manager). |
| `StaticPageMemoryManager::Initialize` | `4aa77d1`, `e2e1924` | `noinline`. The success path comes first. | No Rust equivalent (memory manager). |
| `WindowConsole::Open` | `2f1f677`, `c5bc3ae`, `dc4d0bd`, `2354726` | Console window shape. | No Rust equivalent (no window console). |
| `aes128TableEncrypt` | `119b304`, `72f1e2c`, `a8c6dca` | 64-bit state, two rounds in each pass. Same result. | Code shape only. `crypto/src/aes128.rs`: `PDB:` name fixed (see `rust-cachegate-R95.md`). |
| `aes128TableDecrypt` | the same | The same. | Code shape only. `PDB:` name fixed. |
| `aes128TableSetupDecKey` | `7707d5f` | Reverse copy, byte reads. | Code shape only. `Aes128::setup_with` makes the same `dk`. |
| `wmain` | `8f57c50` | `extern "C"` removed. The body did not change. | `host-headless/src/bin/postoffice.rs` `main`: `PDB:` doc added (0x12ca0). The exit code differs (`// LIFT:`). |
| `wmain$dtor$0` | `8f57c50` | The unwind funclet that destroys the stack daemon. | The `Drop` of the core. No code. |

## 2. Other lift changes in the window

These bns-lift commits in `6824f3d..75daace` changed PostOfficeDaemon code that the Rust port copies, but the symbol did not reach MATCH or is outside the scope. Each change is code shape only. The Rust code does not change.

| C++ function | Commit | Change | Behavior |
| --- | --- | --- | --- |
| `CacheGateChannel::SendFragmentRelayRequest` | `7bf7478`, `8cb93d2` | Calls `Channel::Send(Packet const*, Session const*)` with the session from `GetSession`. | Same packet. The session reference is now released once (no Rust equivalent). |
| `PlacementVecNew.h` users (`PostContext.cpp`, `RelayContext.cpp`, `RelayTimeContext.cpp`, `WorldChannel.cpp`, `WorldPacketHandler.cpp`) | `ef90562` | Include of the placement array new and delete. | Same. |
| `DaemonChannel::ConnectedSessionCount` | `ebc4d62` | Returns `int`. | Same. |
| `BloodDaemonMain` | `f8f975a` | Array parameter type. | Same. |
| `DaemonConfig::Dump` | `58ea5e4` | Reads `def.offset` in each case (as in `rust-smartcoupon-R95.md`). | Same log lines. |
| `RepeatPacketDecomposer::PushRepeatCount`, `PopRepeatCount` | `56ea87f` | Return `short`. | PostOfficeDaemon does not call them. |
| `IsPrime` | `44fa2bb` | Tests `this` before each `Divide` call. Unsigned loop index. | Same result. |

## 3. Gate

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check --workspace --target x86_64-pc-windows-gnu` | All green. 1 145 tests, 0 failed. |
| Packet replay | Not run. There is no PostOfficeDaemon recording yet (`rust-port-1.md` section 3.4 item 3). This step changes no packet code. |
| Function tests | No function changed. The hello and relay response tests in `core-postoffice/src/tests.rs` cover the scope handlers. |

## 4. Open questions

| Item | Note |
| --- | --- |
| ❓ `link_send` with the link down | On the home shard with no CacheGate session, `link_send` returns `false` and the request fails at once. The C++ (`SendRelayRequest` 0x7000, `SendFragmentRelayRequest` 0x71e0) skips the send and returns `true`; then the relay timeout ends the request. The difference existed before this window. A later card must decide if the Rust port copies the C++ result. |
| Other `PDB:` names | Other `PDB:` lines in `core-postoffice` use names with an underscore (for example `HandlePostOfficeService_HelloReq`). A later card must check them against the lift. |
| Log form | The `core-postoffice` logs do not use the STYLE R13 form yet. The rule-alignment card owns this. |
