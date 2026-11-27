# R-4 card pod (PostOfficeDaemon)

Card `pod` of the Rust R-4 sync. An agent did this card on 2026-11-27.

| Item | Value |
| --- | --- |
| Branch | `int/r4-pod` |
| Start head | `0daa9c6` |
| End head | see the last commit of the branch (this file) |
| Scope | `r4-scope/pod.tsv`: 148 PostOfficeDaemon symbols (146 names; 2 names have 2 overloads) |
| Coverage rev | bns-lift `69967df` |
| Crates | `core-postoffice`, `host-headless` (`bin/postoffice.rs`, the PostOffice part of `exe.rs`) |
| Overrides | `tools/coverage/overrides/r4-pod.tsv` |

## 1. Counts

### 1.1 Scope (148 symbols)

| Result | Before | After |
| --- | --- | --- |
| ported | 0 | 119 |
| replaced | 0 | 12 |
| folded | 0 | 8 |
| dropped | 0 | 9 |
| left (todo) | 148 | 0 |

The 119 ported symbols include 8 shared BloodLib symbols with a `ported` override that points at `crates/economy/src/text_packet.rs` (`Packet*::ComposeText`, `Packet*::DecomposeText`, `isHex`, `parseHexInt`, `parseDecInt`, `parseString`). The 12 replaced symbols include the 4 `TextStreamPacketBufferHandler` functions (`TextStreamPacketCrypt`, `crates/crypto/src/packet_buffer_handler.rs`).

### 1.2 Whole exe (`coverage.py`, PostOfficeDaemon, n = 758)

| Column | Before | After |
| --- | --- | --- |
| ported | 154 | 273 |
| replaced | 352 | 364 |
| override (folded, dropped) | 0 | 17 |
| todo (MATCH + DIFF) | 241 + 11 | 100 + 4 |

The 104 todo symbols that are left are not in this scope. They are shared library symbols of other cards.

## 2. Commits

| Commit | Content |
| --- | --- |
| `6365dc7` | R95 follow-up: `link_send` skips the send when the link is down. The relay timeout ends the request (0x7000, 0x71e0). Tests added. |
| `c447bff` | A relay response goes to the current session of the request world (0x1e8b0, 0x1e570). |
| `d04ed7b` | Relay context PDB lines. The post delivery event keeps a failed post unsent. The unsent checker takes one post per world in each pass. |
| `491ca32` | Watchdog, unsent list and world config managers as in the C++. Reload. Sample world config file. |
| `74e9a81` | One PDB line for each CacheEconomy handler. Null table entries log as in the C++. |
| `0da90e9` | Session handler OnAccept/OnClose logs. Management handlers with the C++ logs. A bad management text closes the session. |
| `793b387` | World and register handlers with the C++ logs. A second hello on the same session kicks it. The post data check comes before the item count. |
| `731ccc2` | Daemon names, `PrintDependency`, `initLog` checks. A failed start load stops the start. PostInfo/PostContext PDB lines. |
| this commit | The last overrides and this handoff. |

### 2.1 Behavior changes

| Area | Old port | New port (= C++) |
| --- | --- | --- |
| Second hello on the same world session | Accepted | Fail reason 9, the session closes, the channel is removed (0x1f890) |
| Register post decompose | Item count first | Post data first, then the repeat count (0x20720, 0x1aaa0) |
| Start load of the unsent posts fails | Logs only | Logs and stops the daemon (`loadAllUnsentPostFromDB` 0x14460) |
| Bad config (dump type, negative counts) | Accepted | `make_config` refuses it (`initLog` 0x130c0) |
| Link down at a relay send | Sent to nothing | Skips the send; the relay timeout ends the request (0x7000) |

## 3. Gate

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -q -- -D warnings` | ok |
| `cargo test --workspace -q` | ok: 1 162 passed, 0 failed, 0 ignored |
| `cargo check --workspace -q --target x86_64-pc-windows-gnu` | ok |
| `/tmp/scope_left.sh` (coverage `--todo PostOfficeDaemon` ∩ scope) | empty |

## 4. Symbols left

None. Each of the 148 scope symbols has a `PDB:` line or an override line.

## 5. New open questions (❓)

| Place | Question |
| --- | --- |
| `core-postoffice/src/post_context.rs` (decompose_post) | The C++ does not check the result of `PushRepeatCount`. The port refuses a short packet. |
| `core-postoffice/src/world_config_manager.rs` (`inet_addr`) | The Winsock rules for trailing text and for a text of more than 30 bytes (the C++ buffer has 31 bytes) are not verified. |
| `core-postoffice/src/world_config_manager.rs` (`load_world_config`) | The C++ `IsValid` check of each node is not known. |
| `core-postoffice/src/world_config_manager.rs` (`load_world_config`) | The xmlreader decodes entities (`&amp;`). The port does not. |
| override `parseHexInt` (`economy`, another card's crate) | The C++ gives 0 for `0x` with no digits and wraps on overflow. `parse_i64` refuses both. |
| override `parseString` (`economy`, another card's crate) | The C++ accepts quoted strings. `tokens` splits at spaces only. `text_packet.rs` already has a ❓ on this. |

## 6. New BUG items

| Place | Bug (Phase 1 keeps it) |
| --- | --- |
| `core-postoffice/src/relay_context.rs` (ping response, 0xabd0) | On a ping sequence mismatch the C++ returns and adds no next ping. The watchdog of that world sends no more pings and keeps its last state. |

## 7. PARITY and LIFT notes

| Place | Note |
| --- | --- |
| `post_office_daemon.rs` `deliver_new_post` | `// PARITY:` On an `AddContext` duplicate the C++ logs and still sends the new context. The port keeps the old context and sends nothing. The database gives a new post id, so this cannot occur. |
| `post_office_daemon.rs` `link_send` | `// PARITY:` On a different shard the frame goes to the home shard first. A link-down there skips the send in the same way. |
| `relay_context.rs` relay timeout | `// PARITY:` The C++ counts in seconds (0 to 2 s late). The port counts in ms (0 to 1 s late). The peer sees the same result. |
| `management_packet_handler.rs` `reply_text` | `// PARITY:` The C++ sends back the command token of the request. The port sends the name from the command list, so the letter case can differ. |
| `post_office_daemon.rs` `Msg::PostListLoaded` | `// LIFT:` The port does not log the database loading time. |
| `post_office_daemon.rs` `print_dependency` | `// LIFT:` The host `--version` does not print this text. |

## 8. Notes for the lead

- `PostOfficeDaemon::initialize` (DIFF) is `replaced`. The host has no SQL store and uses `NoPostOfficeDb`. A real store must read the DSN from the cert file (write `keyhere` in samples).
- The shared BloodLib overrides point at `crates/economy`. This card did not edit `crates/economy`.
