# Rust R-4 card gd-7

Card `gd-7` of the Rust R-4 sync. Scope: `r4-scope/gd-7.tsv`, 49 GameDaemon symbols (1 MATCH + 48 DIFF) from bns-lift anchor `2a3fab2`. Branch `int/r4-gd-7`, from main `97395c1`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists no scope symbol. It lists 39 symbols, none in the gd-7 scope (section 4).
- Gate green on the last code commit `964d47e` (section 3).
- Override file: `tools/coverage/overrides/r4-gd-7.tsv` (20 lines, all `replaced`).
- kr167: no client-facing message was added or changed. No `proto::game_client` change and no wire table row.
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `1508440` | `base64.rs` (`Bin2TextBase64::Decode`). `Daemon::get_internal_address` and `get_public_address`. |
| `1ad0a0d` | `publisher_libs.rs` (6 small C API functions on `packet_util`). Override file. |
| `964d47e` | `log_archive_file_manager.rs` (manager and file context). `LogArchiveWriteBuffer` and the write context in `log_server.rs`. |
| HEAD | This handoff. |

## 2. Counts

| State | todo lines (`--todo GameDaemon`) |
| --- | --- |
| Before (`97395c1`) | 88 |
| After (`964d47e`) | 39 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 29 | `PDB:` doc lines: `Decode`, 17 `LogArchiveFileManager` methods, 2 `LogArchiveFileContext` methods, `LogArchiveWriteBuffer` ctor, 2 address getters, `getPacketCommand`, `freeSize`, `incRepeat`, `fpFreeSize`, `fpGetPacket`, `fpIncRepeat`. |
| replaced | 20 | Override lines (section 3 of the file notes). |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

Replaced symbols and the Rust target:

| Symbols | Rust target |
| --- | --- |
| `composeV`, `fpCompose`, `fpComposeV` | `proto::fragment::FragmentPacket::compose` (typed record, no `va_list`). |
| `startRepeat`, `endRepeat`, `fpStartRepeat`, `fpEndRepeat` | `FragmentPacket::start_repeat` and `pop_repeat_count`. |
| `fpCreatePacket`, `allocate`, `fpAllocate` | `FragmentPacket::new` and `allocate` (test `fp_create_packet_is_proto_new_and_allocate`). |
| `closeRepeat`, `decRepeat` | `proto::fragment::repeat_count` and a caller loop. |
| `copyPacket`, `Packet::Copy`, `deletePacket`, `deletePacketComposer`, `deletePacketDecomposer`, `fpDeletePacket` | Rust value types: `Clone` copies, `Drop` frees. |
| `packetBufferAlloc`, `logBufferAlloc` | No pool in Rust. Frames and log buffers are `Vec`. |

## 3. Gate

`gate-ded.sh` on `964d47e`: GATES OK (fmt, clippy, test, Windows check). Tests: 2978 passed, 0 failed (workspace). `core-gamedaemon`: 535 passed. Before the card (gd-6 handoff): 2943.

## 4. Symbols left

No scope symbol is left. `coverage.py --todo GameDaemon` still lists 39 symbols (the `TencentLog::*` group, 4 `*DebugTask`/`Ignore*Task` symbols and others). They are not in `gd-7.tsv`. A later card owns them.

## 5. Design notes

- File I/O and the clock go behind the trait `LogArchiveIo` (`get_local_time`, `create_file`, `write_file`, `close_handle`, `get_file_size`, `reset_event`). The core has no file, clock or thread (STYLE R5).
- Overlapped `WriteFile` is modelled as a synchronous `write_file`. The result waits in `LogArchiveWriteContext::pending`. `write_complete` takes it (`GetOverlappedResult`).
- The core owns the write buffers (`LogArchiveWriteBuffer`). The `r4-gd-4.tsv` notes say "the host owns the buffers". The code now differs from those notes. The helpers have no PDB line, so the override still covers them.
- `convert_net_data_to_file_data` takes a closure for `LogArchiveUtil::ConvertNetDataToFileData`.
- `LogArchiveWriteContext` is no longer `Copy`.

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `log_archive_file_manager.rs` | ❓ | `LOGFORMAT_LIST` and `LogArchiveUtil::ConvertNetDataToFileData` are lift stubs. The log texts are lift stand-ins. |
| `log_archive_file_manager.rs` | ❓ | `checkFileSplitByTime`: the hour test has no minute guard (lift as is). |
| `log_archive_file_manager.rs` | ❓ | The path separator is a literal backslash. The host maps it. |
| `log_archive_file_manager.rs` | ❓ | `GetFileSize` returns the low 32 bits. A file above 4 GiB is not handled. |
| `log_archive_file_manager.rs` | ❓ | `Flush` only drains a write in progress. It does not write idle gathered data (as in the lift). |
| `log_archive_file_manager.rs` | ❓ | `swprintf_s` overflow (path of 260 characters or more) becomes `false`. `_pFileContexts[0]` is `None`. |
| `log_archive_file_manager.rs` | BUG | `Initialize` keeps the tail of an older, longer path (`wcsncpy` with no 0). Kept (phase 1). |
| `log_archive_file_manager.rs` | BUG(fixed) | Log lines that read the length of a null pointer. |
| `log_archive_file_manager.rs` | ❓ | No host `LogArchiveIo` implementation exists. The LogD link has no Rust host yet. |
| `publisher_libs.rs` | ❓ | `Packet::Copy`: the GameDaemon address is not read (LobbyGate 0x16F60). |
| `log_archive_file_manager.rs` | LIFT | The destructors of the context classes are not in scope. The context destructor is a lift stub. |
