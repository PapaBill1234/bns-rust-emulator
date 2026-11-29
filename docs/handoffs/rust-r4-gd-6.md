# Rust R-4 card gd-6

Card `gd-6` of the Rust R-4 sync. Scope: `r4-scope/gd-6.tsv`, 181 GameDaemon symbols (118 MATCH + 63 DIFF) that bns-lift `9c24377` added. Branch `int/r4-gd-6`, from main `ae3bf06`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists no scope symbol. The 48 symbols that it still lists are not in the gd-6 scope (section 4).
- Gate green on the last code commit `e540c76` (section 3).
- Override file: `tools/coverage/overrides/r4-gd-6.tsv` (57 lines).
- kr167: no client message was added or changed. No `proto::game_client` change and no wire table row.
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `1c23a6d` | Small getters (brain, contribution, Pc, User, Team, duel, daemon CIDR, probability). |
| `5dde0b3` | `Data::DataManager` getters, hidden field loaders and postprocs. |
| `cccad05` | `DrAlias` map and string table, `DrElReaderImpl` lookups. Data reader memory overrides. |
| `d6dba05` | `QuestTableImpl` sub loaders. |
| `548bbc0` | Packet compose helpers (`packet_util`), `FsdComposer` and `Fsd`, `QueryString`, `DisconnectedArenaSessionInfo::Decompose`. |
| `282c75f` | `HTTPClient` URL split and response text, `WebUtil`, `LogArchiveUtil`. `LogServer::Connect` override. |
| `0aca9bf` | `SyncBuffer` (`property_sync`). |
| `b5a9002` | Twofish encrypt path (`twofish2`), with the Twofish test vectors (128, 192, 256 bits). |
| `e540c76` | Overrides: vendor zlib (dropped), `RelationalRefCntObject` roles (replaced). |
| HEAD | This handoff. |

## 2. Counts

`coverage.py` with the default lift (bns-lift `main`).

| State | GameDaemon n | Ported | Replaced | Override | Todo |
| --- | --- | --- | --- | --- | --- |
| Before (`ae3bf06`) | 1320 | 842 | 241 | 8 | 142+87 |
| After (`e540c76`) | 1320 | 966 | 257 | 49 | 24+24 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 124 | `PDB:` doc lines in `crates/core-gamedaemon` and `crates/bloodlib`. |
| replaced | 16 | Memory managers, data reader create and release, `DrStlAllocator`, `LogServer::Connect`, 5 `RelationalRefCntObject` roles. |
| folded | 0 | - |
| dropped | 41 | 40 vendor zlib 1.2.8 functions (no caller in the lift or in Rust, kept only by `/INCLUDE` in `LinkStubs.cpp`). `Data::JumpingCharacterData2` constructor (empty lift body, ❓). |
| left | 0 | - |

Before the card the scope counts were: ported 0, replaced 0, folded 0, dropped 0, left 181. The scope has 181 rows (`SyncBuffer::Initialize` has 2 rows, one name).

## 3. Gate

`gate-ded.sh` on `e540c76`: GATES OK (fmt, clippy, test, Windows check). Tests: 2943 passed, 0 failed (workspace). Before the card (gd-5 handoff): 2840.

## 4. Symbols left

No scope symbol is left. `coverage.py --todo GameDaemon` still lists 48 symbols (24 MATCH + 24 DIFF) that are not in `gd-6.tsv`: `LogArchiveFileManager::*`, `LogArchiveFileContext::*`, `LogArchiveWriteBuffer`, `Packet::Copy` and the BloodLib packet C API (`composeV`, `fpCompose`, `startRepeat`, ...). They come from bns-lift `main` after `9c24377`. A later card owns them.

## 5. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `packet_util.rs` | ❓ | `DecomposeV` with a negative `n` adds `n` to the index. No lifted caller gives a negative `n`. |
| `packet_util.rs` | BUG(fixed) | `RepeatPacketComposer::PushInnerPacket`: the 4th push writes `sub[3]`. The port refuses it. |
| `fsd_composer.rs` | BUG(fixed) | A negative `b` length widens to a large `size_t`. The port gives -1. |
| `arena_session.rs` | ❓ | The `DisconnectedArenaSessionInfo::Decompose` format comes from the caller (no lifted caller). |
| `http_client.rs` | ❓ | `_wtol` overflow result. The U+FFFD count for a bad UTF-8 sequence can differ from Windows. |
| `http_client.rs` | BUG(fixed) | `parseURL` reads `url[schemePos + 1]` with no bound check. |
| `http_client.rs` | BUG | `WebUtil` does not use `codePage` (always UTF-8). Kept. |
| `log_archive_util.rs` | ❓ | The format text is a lift stand-in. `WideCharToMultiByte` can write a part of the text into a small buffer. `isalpha` on bytes of 0x80 or more. |
| `log_archive_util.rs` | BUG(fixed) | 3 log lines read the length of a null pointer. |
| `property_sync.rs` | BUG(fixed) | `SyncBuffer::Initialize(SyncBuffer const *)` copies the `DbField::buffer` pointers (double free in `~SyncBuffer`). The port copies the block. |
| `property_sync.rs` | LIFT | `SyncBuffer::set` (0x688560) is a lift stub. `SyncBuffer::Set` takes a closure in its place. |
| `twofish2.rs` | ❓ | `ReverseRoundSubkeys` (0x39db80) is a lift stub. The port uses the public reference body. The test vectors pass. Only IDA can confirm the exe body. |
| `alias_impl.rs` | ❓ | `to_ansi` maps only ASCII (CP_ACP). Alias offsets are not checked against `_stringTableSize`. `DrElReaderImpl::tokenize` (0x6ee160) is a lift stub. The alias string table find is a lift stub (linear search). |
| `alias_impl.rs` | BUG(fixed) | Size checks after the buffer reads. A 255-character copy into a 201-character buffer. A null `tablename` read. |
| `daemon.rs` | ❓ / BUG(fixed) | Winsock trailing text rules. CP_ACP address text. A text of 128 characters or more reads past the buffer. |
| `data_load.rs` | ❓ / BUG | Missing PDB field names (env, zone, summoned, board gacha). The challenge type range check (BUG fixed). Slot 19 is never counted (BUG kept). |
| `quest_table_load.rs` | ❓ | No range check in `loadMissionStepFail` and the element def reads. |
| `pc_state.rs` | BUG | Union type 0 matches an empty slot. Kept. |
| `content_quota.rs`, `user.rs`, `wide.rs` | ❓ | `MinPQ` order, missing member names, the locale of the exe. |
