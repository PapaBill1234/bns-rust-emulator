# CacheGate R95

Rust step R95 of CacheGate (rule: `bns-lift/Docs/Plan/modernize.md`, one Rust step at each 10 % of counted MATCH). An agent did this step on 2026-11-27.

| Item | Value |
| --- | --- |
| Trigger | bns-lift `Docs/Parity/progress.tsv` row `lift-lobbydaemon-v2b2-m28`: CacheGate 467/491 MATCH (95.1 %). Threshold `ceil(491 × 0.95)` = 467. |
| Last anchor (R90) | bns-lift `6824f3d` (463 MATCH) |
| New anchor (R95) | bns-lift `75daace`, row `lift-lobbydaemon-v2b2-bip2` (475 MATCH, 96.7 %) |
| Next step | R100 at 491 MATCH |

## 1. Scope

Symbols with status `MATCH` in `Docs/Parity/baseline/CacheGate.json` at `75daace` and not at `6824f3d` (recipe: `rust-port-1.md` section 3.3). 12 new, 0 lost. No symbol has a behavior change. The Rust work is `PDB:` doc lines only.

| Symbol | Lift commit | Lift change | Rust result |
| --- | --- | --- | --- |
| `Daemon::Start` | `ef50beb` | `noinline`. A dummy caller keeps the call out of line. | Code shape only. `host-headless/src/launch.rs` already has the `PDB:` line. |
| `ThreadManager::Initialize` | `ef50beb` | `noinline` and a selectany reference. | No Rust equivalent: the runtime shards own the threads. |
| `PipeConsole::SetInvalidInfo` | `6265be2` | The key search is in each branch (lift helper `findInvalidNode`). Same list result. | Code shape only. `core-cachegate/src/cache_gate.rs` `invalid_info`: `PDB:` line added (0x15d90). The `CacheD::invalid` flag is the list. |
| `RefCntObject::operator delete(void*, wchar_t const*, int)` | `af13b4c` | The matching delete of the placement `new` in `Port::Initialize`. The compiler calls it when a constructor throws. | No Rust equivalent: ownership frees memory. Rust has no placement new. |
| `Session::Session` | `c670f88` | Calls `BaseMemoryManager::Instance()`. | No Rust equivalent (memory manager). |
| `StaticPageMemoryManager::Initialize` | `4aa77d1`, `e2e1924` | `noinline`. The success path comes first. | No Rust equivalent (memory manager). |
| `WindowConsole::Open` | `2f1f677`, `c5bc3ae`, `dc4d0bd`, `2354726` | `memset` of `_consoleWindow`, a local console pointer, `Name()` inline. | No Rust equivalent: the host has no window console (`launch.rs`). |
| `aes128TableEncrypt` | `119b304`, `72f1e2c`, `a8c6dca` | 64-bit state, two rounds in each loop pass, `B3` masks with 0xFF. The result is truncated to 32 bits, so it is the same. | Code shape only. `crypto/src/aes128.rs` `encrypt_block_table`: the `PDB:` name was `Aes128Table_Encrypt` (the multi-block wrapper). Now `aes128TableEncrypt` (0x38790), with a `// LIFT:` note on the 64-bit form. |
| `aes128TableDecrypt` | `119b304`, `72f1e2c`, `a8c6dca` | The same as `aes128TableEncrypt`. | Code shape only. `decrypt_block_table`: `PDB:` name fixed to `aes128TableDecrypt` (0x38d10). |
| `aes128TableSetupDecKey` | `7707d5f` | Copies the round keys in reverse order. Reads the key bytes from memory. | Code shape only. `Aes128::setup_with` makes the same `dk`. The `PDB:` line of `setup` now names `Aes128::Setup` (0x35f20), `Aes128Table_Setup` (0x39290), `aes128TableSetupEncKey` (0x38370) and `aes128TableSetupDecKey` (0x385c0). The FIPS-197 tests cover it. |
| `wmain` | `4304680` | `extern "C"` removed. cl gives the function an EH state. The body did not change. | `host-headless/src/bin/cachegate.rs` `main`: `PDB:` doc added (0x4180). The exit code differs (`// LIFT:`, as in SmartCouponDaemon). No logic change. |
| `wmain$dtor$0` | `4304680` | The unwind funclet that destroys the stack daemon. | The `Drop` of the core. No code. |

## 2. Other lift changes in the window

These bns-lift commits in `6824f3d..75daace` changed CacheGate code that the Rust port copies, but the symbol did not reach MATCH or is outside the scope. Each change is code shape only. The Rust code does not change.

| C++ function | Commit | Change | Behavior |
| --- | --- | --- | --- |
| `CacheDList::MakeSessionAll` | `dac1f10` | One merged `Log::Write`. | Same log lines. |
| `CacheDList::LoadCachedListConfigFile` | `ccc625b` | Two `Close(doc)` sites. The result is `true` only at the loop end. | Same. |
| `CacheDList::LoadCachedListConfigFile` | `34e64be` | `wcscmp` replaces `wcsncmp(..., 7)`. | Same (the 7 characters include the end of "cached"). The comment in `cache_d.rs` now says `wcscmp`. |
| `CacheDList::CacheDList` | `de71883` | Does not set the unused `_capacity`. | Same. |
| `DaemonChannel::ConnectedSessionCount` | `ebc4d62` | Returns `int`. | Same. |
| `ClientSideDaemonChannel::ClientSideDaemonChannel` | `c3731c4` | Constructor shape. | Same. |
| `aes128TableSetupEncKey` | `119b304`, `72f1e2c`, `a8c6dca` | Register and load order. | Same `ek`. The `// BUG:` (copy of `keycnt` bytes) stays fixed in Rust (`BUG(fixed)` in `aes128.rs`). |
| `BloodDaemonMain` | `f8f975a` | Array parameter type. | Same. |
| `DaemonConfig::Dump` | `58ea5e4` | Reads `def.offset` in each case (as in `rust-smartcoupon-R95.md`). | Same log lines. |
| `IsPrime` | `44fa2bb` | Tests `this` before each `Divide` call. Unsigned loop index. | Same result. |

## 3. Gate

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check --workspace --target x86_64-pc-windows-gnu` | All green. 1 145 tests, 0 failed. |
| Packet replay | Not run. There is no CacheGate recording yet (`rust-port-1.md` section 3.4 item 3). This step changes no packet code. |
| Function tests | No function changed. The FIPS-197 tests in `crypto` cover the AES table path. |
