# Rust R-4 card gd-9

Card `gd-9` of the Rust R-4 sync. Scope: `r4-scope/gd-9.tsv`, 119 GameDaemon symbols from bns-lift main `e70220f`. Branch `int/r4-gd-9`, from main `6320b8e`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists no scope symbol. It lists no line at all.
- Gate green on the last code commit (section 3).
- Override file `tools/coverage/overrides/r4-gd-9.tsv`: 40 `replaced` for the scope, 2 `dropped` for `compress_block` and `deflateEnd` (outside the scope list, EXCLUDED in the gd-8 todo).
- kr167: 1 client-facing item closed through the `proto::game_client` seam: `makeBadgeSynthesisResultDataPacket` (cmd 1113, fragment packet). GameR2019 gives cmd 1113. Kr167 gives `NoPath` (no row in the 167 draft). Test `fragment_commands_in_each_dialect`.
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| 43ba90c | `LogNetwork`, `AccessoryItem`, `ActSeqState` getters. Overrides for Json, DelayedDelete, WriteDump, zlib. |
| a74a6e9 | `raw_record.rs` and the 17 `Data::postproc*` functions. `CloseLog` replaced. |
| 43e4cea | skill3 hidden field loader, stop-next-skill check, 7 zone tagging loaders. |
| 34feb9a | content and ranking hidden field loaders. |
| 6f4dc30 | badge, jumping, misc, validate, soul NPC skill, exceed level. Fragment seam for cmd 1113. |
| 3a0c5f6 | achievement, squad and convoy loaders. `DataManager::new` with the 260 loader defs. `JumpingCharacterData::new`. |
| HEAD | This handoff. |

## 2. Counts

| State | todo lines (`--todo GameDaemon`) |
| --- | --- |
| Before (`6320b8e`) | 119 scope symbols |
| After | 0 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 79 | Each has a `PDB:` doc line with the GameDaemon address. |
| replaced | 40 | 35 `Json::*` (serde_json), 3 `DelayedDelete`, `WriteDump`, `CloseLog`. |
| folded | 0 | - |
| dropped | 0 | 2 extra `dropped` lines (`compress_block`, `deflateEnd`) are not in the scope list. |
| left | 0 | - |

| Group | Symbols | Rust |
| --- | --- | --- |
| `Data::postproc*` | 17 | `data_postproc.rs` |
| hidden field loaders | about 45 | `data_hidden_*.rs` (zone, content, ranking, skill, badge, jumping, misc, validate, achievement, squad) |
| soul NPC skill, exceed level | 3 | `data_soul_exceed.rs` |
| `DataManager` ctor, `JumpingCharacterData` ctor | 2 | `data_loader_defs.rs`, `data_jumping_character.rs` |
| getters | rest | `item.rs`, `brain.rs`, `log_network.rs` |

## 3. Gate

`gate-ded.sh`: GATES OK (fmt, clippy, test, Windows check). Tests: 3178 passed, 0 failed (workspace). Before the card: 3039 (gd-8 handoff).

## 4. Symbols left

None. All 119 scope symbols have a result.

## 5. Design notes

| Item | Note |
| --- | --- |
| Raw records | `RawRecord` (bytes plus alias text) and `RawTables` (index to `BTreeMap<u64, RawRecord>`). The loaders read the C++ offsets. Tables are not typed yet. |
| Loader pattern | Walk `tables.snapshot(idx)`, change the clone, `tables.put` it back. The loader gives the C++ error mask. |
| Seams | Closure or trait for items that Rust does not have: `Inventory::CheckItemCondType`, `randomInt8Pickup2`, `Quest` and `GetLevelData` (`ExceedLevelSeams`), `JumpingSeams`, `GeoWorld`, table names, effect subtype names. |
| Fragment packet | `GameFragmentKind` in `proto::game_client` with the dialect method `fragment_cmd`. Error `NoFragmentPath`. |
| Loader defs | `LOADER_DEFS` has the 260 entries of the C++ constructor (slot, table name, path kind, XML pattern, post processor name). `DataPaths::new` builds the path members. The caller does `PathCanonicalizeW`. |
| Log texts | `Log::Write` becomes `tracing::error!`. `DM_FAIL` is `fail` (adds the "DATA VALIDATION FAILURE" prefix and counts). |
| Zone count | The original counts squad spawns in a `u16[30000]` array. The port uses a map (no out-of-range write). |

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `data_hidden_badge.rs` | ❓ | The table attribute data is not in the lift. The placeholder max score is 0x7FFF for the 3 tables. |
| `data_hidden_badge.rs` | ❓ | The original ends the packet with `Packet::Encrypt` (broadcast crypt, +0xC08). The port leaves the crypt to the caller. |
| `data_hidden_badge.rs` | BUG | The original zeroes only the total (+824), not the 8 grade rates (+828). A second call adds to the old rates. The port keeps it. |
| `data_hidden_achievement.rs` | BUG | `ok = all` per record: an earlier failure does not give 4 when the last record is good. The port keeps it. |
| `data_hidden_achievement.rs` | BUG | The original reads the item record without a null check in the stack count pass. The port skips a missing item. |
| `data_hidden_achievement.rs` | ❓ | The effect subtype name table (`Data::EffectRecordSubDefs`) is not in the lift. The lift prints `SUBTYPE`. The port has a closure. |
| `data_hidden_achievement.rs` | ❓ | The "completed-effect is invalid" line has 7 format arguments and 5 in the lift. The port prints an empty alias and subtype 0. |
| `data_hidden_squad.rs` | ❓ | `_loaderDefs[i].tabledef->name` is not in the lift. The port has a `table_name` closure. |
| `data_soul_exceed.rs` | ❓ | `randomInt8Pickup2` has a stub body in the lift. The port has a pickup closure. `Quest`, `QuestTableImpl` and `_levelDataTable` are behind `ExceedLevelSeams`. |
| `data_hidden_jumping.rs` | ❓ | The bodies of `AddJumpingCharacterQuestsToComplete`, `AddJumpingQuest` and the teleport add are stubs in the lift. `JumpingSeams` has them. |
| `data_hidden_jumping.rs`, `data_hidden_validate.rs` | BUG | The original reads a name array with a signed index and no range check. The seam or the empty text decides. |
| `data_hidden_ranking.rs` | BUG | Null writes (npc key with no npc, sub-zone with no zone) and a write outside `bool[642]`. The port skips them. |
| `data_hidden_zone.rs` | BUG | The neutral zone loop clears `zoneKeys[i]` and not the neutral key. The port keeps it. |
| `data_loader_defs.rs` | ❓ | The xsd name is `L""` in the lift for all loaders. The table name is the symbol name, not `DrTableDef::name`. |
| `data_postproc.rs` | BUG | Several postprocs read a record after a null check without a guard (item +2, effect type). The C++ crashes. The port guards. |
| `proto/game_client.rs` | ❓ | The 167 draft has no row for the 2019 id 1113. Kr167 gives `NoPath`. |
