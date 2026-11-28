# Rust R-4 card gd-5

Card `gd-5` of the Rust R-4 sync. Scope: `r4-scope/gd-5.tsv`, 11 GameDaemon symbols `Data::DataManager::*` (5 MATCH + 6 DIFF). Branch `int/r4-gd-5`, from main `0ceee99`. Oracle: bns-lift `src/Server/GameDaemon/` at `313b79a` (read only). The 167 ids come from `bns-client-lift/Docs/Packets/draft/game-commands-167-draft.tsv` (read only).

## 0. State

- Part A done: `coverage.py --todo GameDaemon` lists no symbol (`todo=0+0`).
- Part B done: all client sends of `core-gamedaemon` that have a 2019 wire id go through `proto::game_client`. The core names no wire id.
- Gate green on the last code commit `fe6b61a` (section 3).
- No override file. Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `93c39e9` | Part A: `core-gamedaemon::data_manager` (11 symbols, 11 tests). |
| `fe6b61a` | Part B: 16 `GameServerMsg` kinds, `PcClientMsg` and `PcClientSink` removed, wire table rows. |
| HEAD | This handoff. |

## 2. Counts

`coverage.py` at the default lift path (bns-lift `313b79a`).

| State | GameDaemon n | Ported | Replaced | Override | Left (all) |
| --- | --- | --- | --- | --- | --- |
| Before (`0ceee99`) | 1055 | 828 | 211 | 5 | 11 (the scope) |
| After (`fe6b61a`) | 1055 | 839 | 211 | 5 | 0 |

| Scope result | n | Symbols |
| --- | --- | --- |
| ported | 11 | All. See the table below. |
| replaced | 0 | - |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

| Symbol | Address | Rust item (`data_manager.rs`) |
| --- | --- | --- |
| `GetCombatSeasonContentsTypeCount` | 0x6327a0 | `get_combat_season_contents_type_count` (returns 9) |
| `GetGameModeFromArenaMatchingRuleDetailType` | 0x632990 | `get_game_mode_from_arena_matching_rule_detail_type` |
| `GetGradeBenefitList` | 0x62c300 | `DataManager::get_grade_benefit_list` |
| `GetWeaponBrandMaxGemSlotCount` | 0x62c370 | `DataManager::get_weapon_brand_max_gem_slot_count` (-1 when missing) |
| `IsRankingPvEStageStartInfo` | 0x453e60 | `DataManager::is_ranking_pv_e_stage_start_info` |
| `addToArenaDungeonZoneIdList` | 0x62aed0 | `DataManager::add_to_arena_dungeon_zone_id_list` |
| `addToArenaDuelZoneIdList` | 0x62afc0 | `DataManager::add_to_arena_duel_zone_id_list` |
| `WriteDataReaderErrorLog` | 0x662a10 | `write_data_reader_error_log` (`tracing`) |
| `WriteScriptLoaderErrorLog` | 0x662a80 | `write_script_loader_error_log` (`tracing`) |
| `WriteDataLoadErrorLog` | 0x662ab0 | `write_data_load_error_log` (`tracing`) |
| `WriteDataValidationFailureLog` | 0x662ae0 | `write_data_validation_failure_log` (`tracing`) |

- The four log functions write to a `tracing` target, not to a log file (rules.tsv: `Log*` is replaced by `tracing`). No client or peer sees these logs.
- `DebugChecker` holds the three PDB globals (mode, validation failure count, crash count). `// LIFT:` one struct for three globals.

## 3. Gate

`gate-ded.sh` on `fe6b61a`: GATES OK. Tests: 2840 passed, 0 failed (workspace). Before the card (gd-4 handoff): 2825.

## 4. Part B: moved messages

| Item | File |
| --- | --- |
| Neutral messages, `GameR2019`, `GameKr167` | `crates/proto/src/game_client.rs` |
| Senders (no wire id) | `crates/core-gamedaemon/src/pc_state.rs`, `crates/core-gamedaemon/src/board_gacha.rs` |
| Wire table | `docs/plan/game-wire-167-vs-2019.md` |

All rows are S2C. The names come from the PDB enum `MainCommand` (bns-lift `include/pdb/GameDaemon/types.h`).

| Command | C++ sender | Format | 2019 id | 381 id | 167 id | Conf |
| --- | --- | --- | --- | --- | --- | --- |
| InitializeSeasonContentsInfoFail | `Pc::SendInitializeSeasonContentsRecordFail` | `hh` | 105 | 107 | none | NoPath |
| TurnBackFromPortalFail | `Pc::AvailableTurnBack` | `hi` | 297 | 299 | 280 | low |
| LeaveArenaLobbyOk | `Pc::ReturnToGameByEnterFail` | `hQ` | 620 | 646 | 570 | low |
| RetrieveGuildRankingInfoFail | `Pc::SendRetrieveGuildRankingInfoFail` | `hE` | 963 | 997 | none | NoPath |
| RetrieveRankingRewardListFail | `Pc::SendRetrieveRankingRewardListFail` | `hE` | 966 | 1000 | 882 | low |
| TakeRankingRewardFail | `Pc::SendTakeRankingRewardFail` | `hE` | 969 | 1003 | 885 | low |
| RetrieveChallengePartyRankingInfoFail | `Pc::SendRetrieveChallengePartyRankingInfoFail` | `hE` | 1056 | 1090 | none | NoPath |
| BoardGachaRetrieveSeasonFail | `BoardGachaRetrieveSeasonInfoWSO::SendFail` | `hE` | 1120 | 1154 | none | NoPath |
| BoardGachaSessionCloseFail | `BoardGachaSessionCloseWSO::SendFail` | `hE` | 1130 | 1164 | none | NoPath |
| BoardGachaBoardInfoFail | `BoardGachaBoardInfoReqWSO::SendFail` | `hE` | 1132 | 1166 | none | NoPath |
| BoardGachaRetrieveParticipationInfoAllFail | `BoardGachaRetrieveParticipationInfoAllWSO::SendFail` | `hE` | 1141 | 1175 | none | NoPath |
| RegisterCraftFail | `Pc::SendRegisterCraftFail` | `hEi` | 1462 | 1517 | none | NoPath |
| TakeCraftFail | `Pc::SendTakeCraftFail` | `hEq` | 1465 | 1520 | none | NoPath |
| AbortCraftFail | `Pc::SendAbortCraftFail` | `hEq` | 1468 | 1523 | none | NoPath |
| JoinCraftUnionFail | `Pc::SendJoinCraftUnionFail` | `hEc` | 1471 | 1526 | none | NoPath |
| LeaveCraftUnionFail | `Pc::SendLeaveCraftUnionFail` | `hEc` | 1474 | 1529 | none | NoPath |

Delta check of the four low rows:

| Command | 381 - 2019 | Run shift | 167 shift (381 - 167) | High rows with the same 167 shift |
| --- | --- | --- | --- | --- |
| TurnBackFromPortalFail | 2 | 2 | 19 | 277, 279, 284 |
| LeaveArenaLobbyOk | 26 | 26 | 76 | 566, 573 |
| RetrieveRankingRewardListFail | 34 | 34 | 118 | 883 |
| TakeRankingRewardFail | 34 | 34 | 118 | 883 |

- 12 messages have no `kr167` path. The draft has no row for their 381 ids. `GameKr167::encode` gives `GameEncodeError::NoPath`.
- Tests: `game_client::tests::pc_sends_fixed_bytes_in_each_dialect` (bytes in both dialects), `game_client::tests::pc_sends_with_no_167_path` (12 kinds), `game_client::tests::server_ids`, `ids_are_unique_in_each_dialect`, `pc_state::tests::pc_sends_go_through_each_dialect`, `board_gacha::tests::send_fail_has_no_167_path`.
- Wire fix: the `LeaveArenaLobbyOk` field is 1 byte (`Q`, BloodLib `PacketBuffer.cpp`). gd-4 had `ReturnToGameFail { fail_reason: u64 }`. No code encoded it, so no wire effect.
- Not moved: `Pc::FetchCraftUnionList` writes a repeat block of a packet body. It has no wire id, and its C++ caller is not lifted. The peer hello (`PEER_HELLO_CMD`) goes to a daemon, not to the client.

## 5. New ❓ and BUG items

| File | Item |
| --- | --- |
| `data_manager.rs` | BUG(fixed): `WriteDataReaderErrorLog` keeps the lock held when no log file is open. The port has no lock. |
| `game_client.rs` | ❓ 167 ids 280, 570, 882 and 885 come from draft rows with conf low. |
| `game_client.rs` | ❓ No PDB name for the `LeaveArenaLobbyOk` field. |
| `game_client.rs`, wire table | ❓ The 167 field def `0x11acf80` is the same for TurnBackFromPortalFail (`hi`) and the two ranking fails (`hE`). The 2019 format `hi` is ❓ in the lift. The 167 field width can differ. |
| `pc_state.rs` | ❓ `fetch_craft_union_list` is a body part with no seam path. Its C++ caller is not lifted. The 167 layout is not known. |

Items that this card settles:

- The PDB enum gives the names of 105, 620 and 1120. The gd-4 ❓ on the BoardGacha fail names is removed.
- The gd-4 ❓ on the `PcClientMsg` seam in `pc_state.rs` is removed.

## 6. Left for later cards

- Port the C++ caller of `Pc::FetchCraftUnionList` with a seam message when bns-lift lifts it.
- Check the four low 167 ids against the client when a 167 lift function proves them.
- Check the 167 field width of TurnBackFromPortalFail (shared field def).
