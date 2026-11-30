# Rust R-4 card gd-10

Card `gd-10` of the Rust R-4 sync. Scope: `r4-scope/gd-10.tsv`, 40 GameDaemon symbols from bns-lift main `d04d7a7`. Branch `int/r4-gd-10`, from `6c54e92`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists 0 symbols from `gd-10.tsv`.
- Gate green on the last code commit (`1356a18`): `GATES OK`.
- Override file `tools/coverage/overrides/r4-gd-10.tsv`: 1 `replaced` (`Data::openXmlReader`).
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `447ea3f` | 9 `Data::DataManager::*` helpers (`data_manager_weekly.rs`) and `Data::openXmlReader` override. |
| `2e0b7a1` | 10 `Data::validate*` functions (`AccountPostCharge` to `BossNpc`, `data_validate_a.rs`). |
| `2677085` | 10 `Data::validate*` functions (`BotScoringCondition` to `DefaultRatingScoreGroup`, `data_validate_b.rs`). |
| `1356a18` | 10 `Data::validate*` functions (`DifficultyType` to `FormulaConstant`, `data_validate_c.rs`). |
| `HEAD` | This handoff. |

## 2. Counts

| State | Scope symbols in `--todo GameDaemon` |
| --- | --- |
| Before (`6c54e92`) | 40 |
| After | 0 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 39 | 9 `Data::DataManager::*` methods/helpers and 30 `Data::validate*` functions, each with a `PDB:` doc line and GameDaemon RVA. |
| replaced | 1 | `Data::openXmlReader` (`0x65fc30`): Win32 `LoadLibraryW` of `XmlReader_sv64.dll`, replaced by static `bloodlib` and `core_gamedaemon::data_reader_impl::DrTable::XmlReader`. |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

| Module | Symbols | Content |
| --- | --- | --- |
| `data_manager_weekly.rs` | 9 | `AddArenaDaemonPersistentZone`, `IsInWeeklyTime`, `GetNearbyWeeklyTime`, `checkDuplicatedWeeklyTimeTable`, `SetChallengeListWeekStartDateTime`, `getAcquireSkillByQuestMission`, `constructMainFactionId`, `checkKeepWeaponGemSlot`, `validateBattleRoyalFieldEffectPouch`. |
| `data_validate_a.rs` | 10 | `validateAccountPostCharge`, `validateAttractionReward`, `validateBadgeSynthesisRecipe`, `validateBattleFieldGrade`, `validateBattleRoyalField`, `validateBattleRoyalFieldEvent`, `validateBoardGacha`, `validateBoardGachaReward`, `validateBossChallenge`, `validateBossNpc`. |
| `data_validate_b.rs` | 10 | `validateBotScoringCondition`, `validateBotScoringLevel`, `validateChallengeList`, `validateChallengeParty`, `validateClosetGroup`, `validateCollecting`, `validateContentsReset`, `validateCostGroup`, `validateCraftCaseRecipe`, `validateDefaultRatingScoreGroup`. |
| `data_validate_c.rs` | 10 | `validateDifficultyType`, `validateDifficultyTypeModify`, `validateDuelBot`, `validateDuelBotTrainingRoomReward`, `validateDuelMemberDisplaySkill`, `validateEffect`, `validateEnv`, `validateFish`, `validateFishingField`, `validateFormulaConstant`. |

## 3. Gate

`gate-ded.sh`: `GATES OK` (`fmt`, `clippy`, `test`, Windows check). Tests: 3207 passed, 0 failed (workspace; 763 in `core-gamedaemon`). Before the card: 3178 (`gd-9` handoff).

## 4. Symbols left

None. All 40 scope symbols have a result.

## 5. Design notes

| Item | Note |
| --- | --- |
| Parallel isolation | Only `lib.rs` changed in existing files (+4 `pub mod` lines). New `DataManager` fields sit in `WeeklyTimeState`, `DroppedPouchPosInfo` and `DifficultyTypeState`. |
| Local calendar seam | `WeeklyTimeClock` (`localtime`, `mktime`, `format_ctime`) with pure civil-calendar helper `FixedOffsetClock` keeps the core free of OS time-zone calls. |
| Record offsets | Offsets come from `datamanager_cpp_2.cpp`, `datamanager_cpp_3.cpp`, `datarecord.h`, and `include/pdb/GameDaemon/types.h` (`ItemRecordGrocery::stack_count` at `+2002`). |

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `data_manager_weekly.rs` | ❓ | `Data::DataManager::getMaxWeaponGemSlot` (`0x660020`) is `LIFT_STUB`. `check_keep_weapon_gem_slot` takes a closure seam. |
| `data_manager_weekly.rs` | BUG(fixed) | `0x658bb0`: writes `info.pos[info.posCount++]` with no bound check on `pos[1000]`. The port skips out-of-range array writes and keeps `pos_count`. |
| `data_validate_a.rs` | ❓ | `0x657b70`, `0x658060`, `0x65dc50`, `0x65dd70`: several failure format strings are lift guesses where strings were not in the lift cache. |
| `data_validate_a.rs` | ❓ | `Data::BoardGachaData::SetBoardGachaRecord` (`0x662c10`) is `LIFT_STUB`. `validate_board_gacha` takes a closure seam. |
| `data_validate_a.rs` | ❓ | `Data::BossNpcRecordAttrDefs` (`"gp-section"` `defvalue`) is not lifted; `validate_boss_npc` takes `gp_section_defvalue`. |
| `data_validate_a.rs` | BUG | `0x658060`: event time overlap logs a failure without clearing `ok`. Kept for return-mask parity. |
| `data_validate_a.rs` | BUG(fixed) | `0x658060`: `radius[i + 1]` at `i == 9` read past `radius[10]`, and `diff % step` divided by zero when `shrink_duration < 1000`. Both are guarded. |
| `data_validate_b.rs` | ❓ | `CHALLENGELIST_CHALLENGE_TYPE_NAMES` (`0x6527c0`), `validateCollecting` (`0x65a950`), `validateContentsReset` (`0x65e190`), and the folded grocery distribution check in `validateCraftCaseRecipe` (`0x656200`) follow the lift placeholders/forms. |
| `data_validate_b.rs` | BUG(fixed) | `0x6527c0`: unbounded `CHALLENGELIST_CHALLENGE_TYPE_NAMES[type]` and `bReward[count - 1]` (`count > 20`) are range-guarded. |
| `data_validate_b.rs` | BUG(fixed) | `0x654c70`: unbounded `checkScore[level - 1]` (`level > 5`) is range-guarded. |
| `data_validate_b.rs` | BUG(fixed) | `0x65e190`: null `quest` dereference before checking `quest->_questRecord` is skipped on `NoQuest`. |
| `data_validate_b.rs` | BUG | `0x65d330` (both `(y)`/`(n)` marks test `charge != nullptr`) and `0x65a950` (`equip_sex`/`equip_race == 0` logs failure without clearing `ok`) are kept for parity. |
| `data_validate_c.rs` | ❓ | `DuelBotTrainingRoomRewardRecordAttrDefs` (`0x655460`), `JOB_NAMES`/`SKILLTRAIT_JOB_STYLE_NAMES` (`0x656e00`), `CreatureProperty::fieldDefine` (`0x645b80`), `validateEnv` (`0x646bf0`), and `validateFormulaConstant` (`0x65f910`) use seams/placeholders for unlifted tables and log texts. |
| `data_validate_c.rs` | BUG(fixed) | `0x655460`: null `item` dereference on missing reward item is skipped. |
| `data_validate_c.rs` | BUG(fixed) | `0x646bf0`: null `ref` dereference when a key in table 86 is absent from table 85 is skipped. |
| `data_validate_c.rs` | BUG | `0x646bf0`: invalid fish grade order logs a failure without clearing `ok`. Kept for return-mask parity. |
