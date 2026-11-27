# Rust R-4 card cglg

Card `cglg` of the Rust R-4 sync. Scope: `r4-scope/cglg.tsv`, 120 symbols of one exe each (28 CacheGate, 32 SmartCouponDaemon, 60 LobbyGate). Branch `int/r4-cglg`. Anchor: bns-lift `69967df` (coverage.py).

## 1. Branch head

| Commit | Content |
| --- | --- |
| `daabe67` | CacheGate: 28 symbols |
| `68872ad` | SmartCouponDaemon: 32 symbols |
| `86255f8` | LobbyGate: 60 symbols |
| HEAD | This handoff |

## 2. Counts

Before: all 120 symbols were `todo` (`coverage.py --todo <Exe>`).

| Exe | Scope | Ported | Replaced | Folded | Dropped | Left |
| --- | --- | --- | --- | --- | --- | --- |
| CacheGate | 28 | 17 | 9 | 2 | 0 | 0 |
| SmartCouponDaemon | 32 | 9 | 16 | 7 | 0 | 0 |
| LobbyGate | 60 | 17 | 22 | 9 | 12 | 0 |
| Total | 120 | 43 | 47 | 18 | 12 | 0 |

"Ported" includes "ported (exists)": the Rust code was there, the card added the `PDB:` line and fixed the differences. The override lines are in `tools/coverage/overrides/r4-cglg.tsv`. Each line has the Rust item or the reason.

### 2.1 Main changes

| Exe | Change |
| --- | --- |
| CacheGate | `PRINT_DEPENDENCY` and name consts. `try_connect`, `remove_session_all` with tests. `on_connect` logs. `--version` prints the `PrintDependency` lines (`Exe::PRINT_DEPENDENCY`, `launch.rs`). |
| SmartCouponDaemon | `PRINT_DEPENDENCY`. `EVENT_ID` of the 5 game event classes. `NPSessionHandler::OnConnect` (`np_session_handler_on_connect`: the debug log "connected"). 4 tests. |
| LobbyGate | Name consts and `PRINT_DEPENDENCY` (`core_lobbygate::{SHORT_NAME, NAME, SERVICE_NAME, DESCRIPTIONS, PRINT_DEPENDENCY}`), used by the host `Exe` impl. `init_network` (`initialize` contents rule part, `initNetwork` LobbyD part, `onStart` log "[lobbygate], ready") and `shutdown` (log "[lobbygate], shutdown") on `Event::Start` / `Event::Stop`. `PDB:` lines for `LobbyD::Send*` and `Client::Send*Ok`. `lobby_d_send` writes the C++ debug log "[channel], send" after each send. 6 tests. |

### 2.2 Stale addresses

The card fixed these LobbyGate addresses to the current lift:

| Rust text before | Now |
| --- | --- |
| `LobbyGate::init` (0x12d90) | `LobbyGate::initialize` (0x12e70) and `LobbyGate::initNetwork` (0x13220). The lift has no `LobbyGate::init`. |
| `LobbyD::SendInitSessionWithNPTokenReq` (0x9f20) | 0x9e70 |
| `LobbyD::SendInitSessionWithLobbyTokenReq` (0xa2b0) | 0xa690 |
| `Client::SendGetCharacterInfoListOk` (0x4520) | 0x4500 |
| `Client::SendListLobbyServiceItemInfoOk` (0x4d60) | 0x5320 |
| `Client::SendGetServiceEntryListOk` (0x4f90) | 0x5760 |
| `PcCafeMileageFeverTimeScheduleListManager::SetScheduleList` | `SetPcCafeMileageFeverTimeScheduleList` (0x16080). `SetScheduleList` is not a PDB name. |

Other LobbyGate addresses outside the scope are also old. The card did not change them. Examples:

| Rust text | Lift |
| --- | --- |
| `LobbyDSessionHandler::OnConnect` (0x9480) | 0x9310 |
| `LobbyDSessionHandler::OnClose` (0x94d0) | 0x94c0 |
| `LobbyDSessionHandler::isBypassPacket` (0x9530) | 0x9200 |
| `ClientSessionHandler::OnAccept` (0x6950) | 0x6820 |

A later card can sweep the `(LobbyGate 0x...)` texts against the lift.

## 3. Gates

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -q -- -D warnings` | ok (no warning) |
| `cargo test --workspace -q` | ok: 1157 passed, 0 failed (51 test binaries). core-lobbygate: 92. |
| `cargo check --workspace -q --target x86_64-pc-windows-gnu` | ok |
| `coverage.py --todo <Exe>` | No symbol of the scope for CacheGate, SmartCouponDaemon and LobbyGate. |

Client packets: the card changed no client packet. The kr167 and r2019 expected-bytes tests are green.

## 4. Symbols left

None. Notes for the lead:

| Item | Note |
| --- | --- |
| LobbyGate `reload` and `LobbyGateReloadInvalidRestoreTimer` | Dropped. The host has no reload command. The C++ reload only reloads `bns.common.config.xml`, and no LobbyGate code reads a value of it. Add a `Msg::Reload` if the host gets a console. |
| LobbyGate DH start side and prime test | Dropped (`Dh::Start`, `CryptoKey::generatePrimeNumber`, `Prng::GeneratePrime`, `BigInteger::IsPrime`, `isPrimeMR`). The client starts the exchange (`crypto::crypto_key` module doc). |
| LobbyGate broadcast crypt (`Packet::Encrypt`, `Packet::Finalize`, `zstdPacketCompress`, `XXH64_*`) | Replaced or dropped. The host encrypts each list with the session crypt. The open `// ❓` at `ClientManager::broadcast` (`core-lobbygate/src/client.rs`) stays. |
| LobbyGate `bns.common.config.xml` | The port does not load it (`// PARITY:` in `init_network`). The C++ start stops when the file is bad. |
| STYLE R9 | The card moved no handler to `Result<(), HandlerError>`. The handlers in `client.rs`, `lobby_d_channel.rs`, `lobby_d_packet_handler.rs` and `lobby_gate_packet_handler.rs` already use it. |

## 5. New `// ❓` and `// BUG:` items

None. One new `// PARITY:` note: `core-lobbygate/src/lobby_gate.rs` `init_network` (no `bns.common.config.xml` load).
