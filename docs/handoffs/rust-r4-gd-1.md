# Rust R-4 card gd-1

Card `gd-1` of the Rust R-4 sync. Scope: `r4-scope/gd-1.tsv`, 264 GameDaemon symbols (211 MATCH + 53 DIFF). Branch `int/r4-gd-1`, from main `e53e4b5`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 1. Branch head

| Commit | Content |
| --- | --- |
| `590a1e4` | Start `crates/core-gamedaemon`. GameDaemon, arena, item, effect and the small modules. |
| `ece6ee8` | 20 Property tables and 70 Tran `GetDefinition` slots. |
| `908c94a` | DataReader tables, alias map, load binders and load worker. |
| `249406e` | `tools/coverage/overrides/r4-gd-1.tsv` (18 replaced). |
| HEAD | This handoff. |

## 2. Counts

Before: all 264 scope symbols were `todo` (`coverage.py --todo GameDaemon`: 523 lines at the start).

| Exe | Scope | Ported | Replaced | Folded | Dropped | Left |
| --- | --- | --- | --- | --- | --- | --- |
| GameDaemon | 264 (211 MATCH + 53 DIFF) | 246 | 18 | 0 | 0 | 0 |

- "Ported": a `/// PDB:` line in `crates/core-gamedaemon`.
- "Replaced": a line in `tools/coverage/overrides/r4-gd-1.tsv`.
- `coverage.py --todo GameDaemon` now lists 262 lines (257 + 5). No gd-1 symbol is on the list.
- `coverage.py` GameDaemon row: n=610, ported=247, replaced=101.

## 3. Gate

`gate-ded.sh` on the final code tree (`249406e`): GATES OK. fmt ok, clippy `-D warnings` ok, windows check ok. Tests: 2324 passed, 0 failed (workspace). `core-gamedaemon` has 74 tests.

The gate ran once on the final tree. The commits 1 to 3 add independent modules, and `lib.rs` lists only the modules of each commit.

## 4. Crate `core-gamedaemon`

- Deps: contract, proto, shared, bloodlib, runtime, thiserror, tracing. `[lints] workspace = true`. No host bin.
- `#![forbid(unsafe_code)]`. No clock (R5): the caller gives `now`.
- Size: about 4 400 lines in 24 modules (about 45 000 tokens).

| Module | C++ file | Content |
| --- | --- | --- |
| `game_daemon` | `GameDaemon_h.cpp` | Names, timer interval, the arena checks, `SetEvent` of the reply cache hello event (seam trait). |
| `arena_lobby_common`, `arena_room_manager` | `ArenaLobbyCommon.cpp`, `ArenaRoomManager_h.cpp` | Game mode checks and the arena mode getters. |
| `boss_combat_sequence`, `creature`, `env_obj`, `zone_serialized_object` | `BossCombatSequence.cpp`, `Creature.cpp`, `EnvObj.cpp`, `ZoneSerializedObject.cpp` | Small getters and timer helpers. |
| `effect`, `effect_content` | `Effect.cpp`, `EffectContent.cpp` | `PassiveEffect::GetRemainDuration` (caller gives `now`). Five `CheckApply` fns on view traits. |
| `item` | `Item.cpp`, `Item.h` | Weapon random effect getters. `ItemBase<...Trait>` getters. |
| `geo_world` | `GeoWorld.cpp` | `GeoRegion::GetEnv` with a bound check (LIFT note). |
| `log_archive` | `LogArchive.cpp` | Name and the ping timer. |
| `string_builder` | `StringBuilder.cpp` | `StringBuilderW::AppendFormat` with the C++ truncate rule. |
| `property` | `*Property.cpp` | 20 Property tables: type id, version, name, field and sync statics. Tests for the counts and the names. |
| `game_tran` | `*Tran.h` | 70 `GetDefinition` slots behind the `GameTran` trait. |
| `table_impl`, `alias_impl`, `auto_key_table`, `associative_table` | `TableImpl.cpp`, `AliasImpl.cpp`, `AutoKeyTable.cpp`, `AssociativeTable.cpp` | Table state, alias map, auto key table and multi key table with iterators. |
| `data_reader`, `data_reader_impl` | `DataReader.cpp`, `DataReaderImpl.cpp` | Interface version "34", the load binders and the load worker. |
| `act_sequence_loader` | `ActSequenceLoader.cpp` | Table type and the stub read. |
| `zip_packed_reader_io` | `DataPacker.cpp` | `Next` and `Close` of the open file list. |
| `md5` | `md5.c` | `md5_state_s` and `md5_init`. |

## 5. Decisions

| Decision | Reason |
| --- | --- |
| One module for all Property tables and one for all Tran slots. | 90 small files with one fn each. A `LIFT:` line in each module gives the reason (R15). |
| `GameTranDef` and `FieldDef`/`SyncBufferDef` are placeholders. | The lift has empty placeholders. The data is not lifted yet (❓). |
| `md5` ports `md5_init` only. | `md5_append`, `md5_finish` and `md5_process` are `LIFT_STUB` and are not in the scope. |
| `XmlReaderIO::ErrCode` values are consts 0 and 3. | The PDB has no enumerators (❓). |
| The 18 replaced symbols have no Rust code. | Allocators (Rust allocator), the IOCP worker pool (runtime jobs or threads), `DrDefLog`/`Logger` (tracing), zstd bitstream helpers (zstd crate) and the AlertSender `destroy` (tracing, Drop). |

## 6. Symbols left

None.

## 7. New markers

### 7.1 `// ❓`

| File | Item |
| --- | --- |
| `arena_lobby_common.rs` | 3 game mode enumerator names not looked up. |
| `arena_room_manager.rs` | 2 enumerator names not looked up (6 and 2 are the exe values). |
| `creature.rs` | Badge equip slot enumerator names. |
| `item.rs` | Item class enumerator names. `WeaponProperty::FIELD_COUNT` value (48 is the exe value). |
| `effect_content.rs` | Names of the inline helpers, the object type enumerators, one const name and the type values 1 to 3. |
| `alias_impl.rs` | `DrAliasMapImpl::Clear`: the lift has a stub. The port empties the map and the array. |
| `associative_table.rs` | `DrMultiKeyElMap::get`: the lift has a stub. The port uses the sorted array after a reconstruct, else the map. |
| `game_tran.rs` | `GameTranDef` data is not lifted (for example `LeaveWorldTran::_def` at 0xE7FA70). |
| `property.rs` | `FieldDef` and `SyncBufferDef` layouts are not ported. |
| `string_builder.rs` | Buffer size 0 calls the CRT invalid parameter handler. The port gives false. |
| `zip_packed_reader_io.rs` | `XmlReaderIO::ErrCode` enumerator names. |

### 7.2 `// BUG:`

No new `// BUG:` in Rust. The override note of `DrParallelWorkerManager::Init` copies the lift `BUG:`: the fn gives `_iocpHandle == NULL` (true on failure). The port replaces the fn, so the bug has no effect.

## 8. Next

- Port the `GameTranDef` data and the Property `FieldDef`/`SyncBufferDef` layouts when a card needs them.
- The lead merges `int/r4-gd-1` to `main`.
