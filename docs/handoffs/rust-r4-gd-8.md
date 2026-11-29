# Rust R-4 card gd-8

Card `gd-8` of the Rust R-4 sync. Scope: `r4-scope/gd-8.tsv`, 45 GameDaemon symbols from bns-lift anchor `81e07e9`. Branch `int/r4-gd-8`, from main `f280df1`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists no scope symbol. It lists 2 lines (`EXCLUDED compress_block`, `EXCLUDED deflateEnd`). Both are outside the scope.
- Gate green on the last code commit (section 3).
- No override file. All 45 symbols are ported.
- kr167: no client-facing message was added or changed. No `proto::game_client` change and no wire table row. The `TencentLog` records go to the log server, not to the client.
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| tlog | `tlog.rs`: `TencentLog` (32 writers), `TlogSink`, `TlogSpec`. |
| debug | `game_debug_task.rs`: 5 debug-task symbols, `DebugTaskCaster`. |
| data | `data_manager_load.rs`: 8 `DataManager` symbols. 4 fields on `DataManager`. |
| HEAD | This handoff. |

## 2. Counts

| State | todo lines (`--todo GameDaemon`) |
| --- | --- |
| Before (`f280df1`) | 39 |
| After | 2 (both `EXCLUDED`) |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 45 | Each has a `PDB:` doc line with the GameDaemon address. |
| replaced | 0 | - |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

| Group | Symbols | Rust |
| --- | --- | --- |
| `TencentLog::*` | 32 | `tlog::TencentLog` (one fn per writer) |
| debug tasks | 5 | `game_debug_task` |
| loaders | 4 `loadHiddenFieldFrom*` | `DataManager::load_hidden_field_from_*` |
| random distribution | 2 | `construct_random_distribution_accumulated`, `get_rand_range_by_distribution` |
| skill finders | 2 | `find_skill_children`, `find_skill3_keys` |

## 3. Gate

`gate-ded.sh`: GATES OK (fmt, clippy, test, Windows check). Tests: 3039 passed, 0 failed (workspace). `core-gamedaemon`: 596 passed. Before the card (gd-7 handoff): 2978 workspace, 535 `core-gamedaemon`.

## 4. Symbols left

None. All 45 scope symbols are ported.

## 5. Design notes

| Item | Note |
| --- | --- |
| Log sink | Trait `TlogSink` (`time32`, `log_write(type, record)`). The core has no clock and no file (STYLE R5). The record is `[time, fields...]`. |
| Field check | Each writer has a `TlogSpec` with the signature of the C++ call (J `__int64`, W `wchar_t const *`, F `short`, H `int`). A wrong field kind gives `TlogError`. |
| Debug flags | `DebugChecker` replaces the `GameDaemon::DEBUG_CHECKER_MODE*` globals. |
| Debug task caster | Trait `DebugTaskCaster` (`id`, `set_duel_team`). The Pc is behind the trait. |
| Loaders | Tables come in through seams: `BotScoringTargets`, `ContentsResetTargets`, `RecordTable`. |
| Random draw | `get_rand_range_by_distribution` takes a closure for `randomValue2(int, int)`. That function is not in Rust yet. |
| Multimap | `std::multimap` is `BTreeMap<K, Vec<V>>` in insert order. `std::map::insert` keeps the first entry. |
| Log texts | `Log::Write` and `AlertSender::Write` become `tracing::error!`. Message texts follow the C++ strings. |

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `tlog.rs` | ❓ | The lift writers (except `PartyAuctionFail`) are stubs. They call `logWrite(type, format, name)` only. The field list comes from the signature. |
| `tlog.rs` | ❓ | `TLOG_TYPE_FORMAT` and `TLOG_TYPE_NAME` are zero tables in the lift. The text of a log line is not known. The host formats the record. |
| `game_debug_task.rs` | ❓ | The lift `CasterIsPc` tests bits 16 to 31 of the low dword of the id. The port uses `get_object_type` (bits 48 to 63). |
| `game_debug_task.rs` | ❓ | `HEX_PREFIXES` (0xE79028) is not read in the lift. The prefixes `0x` and `0X` are a guess. |
| `game_debug_task.rs` | ❓ | The lift has no body for a Pc caster in the 3 `Ignore*` tasks. The Pc debug flag has no PDB name. |
| `game_debug_task.rs` | ❓ | The Pc duel-team field is at +0x9050 (`11 * 0xC50 + 0x8C8 + 0x18`). It has no PDB name. |
| `data_manager_load.rs` | ❓ | PDB names of the record fields of tables 188 and the fishing field are not in the lift. Offsets are in the doc lines. |
| `data_manager_load.rs` | BUG | A quest record check: the original does not skip the record check when `GetQuest` gives null. The lift skips it. The port follows the lift. |
