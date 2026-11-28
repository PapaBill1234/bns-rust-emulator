# Handoff: Rust R-4 sync, card `shared`

Scope: `r4-scope/shared.tsv`. It has 123 library symbols that 2 or more exes use.
Branch: `int/r4-shared`. Anchor: bns-lift 69967df.

## 1. Branch head

The head is the commit that adds this file. The code commit before it is `6dbebc2`.

| Commit | Content |
| --- | --- |
| `09a9147` | crypto: BigInteger ExpMod parity, RSA, AES setup, OAEP |
| `85cb6f3` | shared: BnsCommonConfig limits and reload |
| `fe7766e` | shared: ContentsRuleConfig of LobbyGate and LobbyDaemon |
| `99eb160` | proto: C++ lift packet vectors; packet overrides |
| `6dbebc2` | shared: NP PDB lines; Daemon, Db, Channel, timer overrides |

## 2. Counts

| Status | Before | After |
| --- | --- | --- |
| ported | 0 | 18 |
| replaced | 0 | 71 |
| folded | 0 | 27 |
| dropped | 0 | 7 |
| left (todo) | 123 | 0 |

`python3 tools/coverage/coverage.py --todo <Exe>` lists no scope symbol for CacheGate,
SmartCouponDaemon, PostOfficeDaemon, LobbyGate and LobbyDaemon. `--check` gives rc 0.

Ported symbols: `Aes128NI_Setup`, `aes128TableSetupEncKey`, `aes128TableSetupDecKey`,
`BigInteger::expMod`, `Rsa::Rsa`, `os2i`, `i2os`, `BnsCommonConfig::` (`LoadBnsCommonConfig`,
`ReloadBnsCommonConfig`, `Copy`, `UpdateAllVariable`, `UpdateReloadedVariable`),
`ContentsRuleConfig::` (`LoadContentsRuleConfig`, `CheckMinMaxBoundary`, `UpdateAllVariable`,
`Dump`), `NPPing::HandleEvent`, `NPTransactionRegistry::NPTransactionRegistry`.

All override lines are in `tools/coverage/overrides/r4-shared.tsv`. Each line has exe `*`.

## 3. Gates

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -q -- -D warnings` | ok |
| `cargo test --workspace -q` | ok, 1167 passed, 0 failed |
| `cargo check --workspace -q --target x86_64-pc-windows-gnu` | ok |

## 4. How the replaced infrastructure was checked

| Group | Check |
| --- | --- |
| Packet, PacketBuffer, RepeatPacket*, Fragment* | A C++ harness linked the real lift objects (`Packet.cpp`, `PacketBuffer.cpp`, `PacketUtil.cpp`, `FragmentPacket.cpp`). It ran under wine. Its output is `crates/proto/testdata/cpp_lift_packet.txt`. `crates/proto/src/cpp_lift_vectors.rs` gives the same inputs to the Rust code. All bytes and all accept or reject results are equal. |
| TrustedPacketBufferHandler | `crypto` test `trusted_to_buffer_equals_cpp_frame` gives the C++ frame `A`. |
| Handler Clone, AllocSize, Destroy | `net::config::CryptFactory` makes one crypt for each session. |
| Db, DbTransaction | The Store seam of each core replaces ODBC. The host has stand-ins (`host-headless::no_db`). There is no SQL client yet. |
| Daemon, BloodDaemonMain | `host-headless::launch` and the `runtime` shard loop. See the gaps below. |
| ObjPoolTimer | Dropped. The per-pool loop body is empty in the lift. No peer sees it. |

The harness source is not in the repo. Its inputs are in the doc of each test.

## 5. Symbols left

None.

Gaps that the override notes give (the symbol is replaced, but the Rust does less):

| Symbol | Gap |
| --- | --- |
| `Daemon::Reload`, `Daemon::Cooldown` | The cores handle the host message. The host has no console route that sends it. There is no `STATE_RUNNING` test. |
| `Daemon::startDaemon`, `Daemon::setCurrentDirectory` | The Windows service mode is a stub. When it is written, it must set the current directory to the exe directory (0xbcc0). |
| `BloodDaemonMain` | Closed by wire-1 (`f0f3b2b`): the config directory default is the exe directory, as in the C++. An empty `config-path` key still means the current directory. |
| `Daemon::LoadVersion` | The Rust version is `CARGO_PKG_VERSION`. The C++ reads VERSIONINFO. Only the pipe console reply `state-ok2` sends it to a peer. Rust has no pipe console. |
| `FragmentPacketSplitter::AddBuffer` | Command 0: the C++ logs and returns false. The Rust has no test for it. |

## 6. New ❓ and BUG items

| Kind | Item | Place |
| --- | --- | --- |
| ❓ | ExpMod with a modulus of 2017..=2048 bits: the C++ result depends on the memory layout (`montgomeryReduce` reads `digits[128]`, BUG 0x4F610). Rust gives the correct number. | `crypto/src/big_integer.rs` |
| BUG(fixed) | ExpMod zero result: the C++ clears memory before `digits[0]` (0x4F6A0). Rust gives zero. | `crypto/src/big_integer.rs` |
| BUG(fixed) | Dh with a zero generator `g`: the C++ gives 0 bytes, loops or crashes. | `crypto` |
| BUG(fixed) | Dh `get_key`: 0x55a00 divides by `count`, which can be 0. | `crypto` |
| BUG(fixed) | `wcscpy_s(text, 260, value)` stops the process on a long value (0x1c10, 0x1e30). | `shared/src/bns_common_config_definition.rs` |
| PARITY | ExpMod with a modulus of `32 j + 1` bits: the C++ result has the Pow2 factor. Rust gives the same number. | `crypto/src/big_integer.rs` |
| PARITY | `LoadBnsCommonConfig` gives false at once when `Config` is set. | `shared/src/bns_common_config_definition.rs` |

## 7. Notes for the lead

- `core-lobbygate` still has its own ContentsRuleConfig reader. A later card must switch it to
  `shared::contents_rule_config_definition`. This card did not change `core-*`.
- `crates/proto/testdata/cpp_lift_packet.txt` is about 8000 tokens of hex text. It is test data,
  not a binary.
