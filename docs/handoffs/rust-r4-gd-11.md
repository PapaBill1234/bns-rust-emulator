# Rust R-4 card gd-11

Card `gd-11` of the Rust R-4 sync. Scope: `r4-scope/gd-11.tsv`, 55 GameDaemon symbols (plus `GeoWorld::GetGeoZone` and `Data::isValidArea`) from `bns-lift` main `d04d7a7`. Branch `int/r4-gd-11`, from `add84b6`. Oracle: `bns-lift` `src/Server/GameDaemon/` (read only).

## 0. State

- `coverage.py --todo GameDaemon` lists 0 symbols from `gd-11.tsv`.
- `GeoWorld::GetGeoZone` points to `crates/core-gamedaemon/src/geo_world.rs` in `coverage.py`.
- Gate green on the last code commit (`2ed9c20`): `GATES OK`.
- Override file `tools/coverage/overrides/r4-gd-11.tsv`: none needed (all 55 scope symbols are `ported`).
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `dd5b88d` | 15 `GeoCube`, `GeoTerrain`, `GeoWorld`, and `GeoZone` functions (`geo_world.rs`, including `GeoWorld::GetGeoZone` and both `GeoCube::SetObjList` overloads). |
| `1101f0e` | 10 `Data::validate*` functions (`GuildBankItem` to `JumpingCharacter`, `data_validate_d.rs`). |
| `c410429` | 10 `Data::validate*` functions (`JumpingQuest` to `SimpleField`, `data_validate_e.rs`). |
| `9eeafe8` | 10 `Data::validate*` functions (`Skill3` to `SlateStone`, `data_validate_f.rs`). |
| `2ed9c20` | 11 `Data::validate*` functions (`SoulMaskSet` to `ZoneRule` and `Data::isValidArea`, `data_validate_g.rs`). |
| `HEAD` | This handoff. |

## 2. Counts

| State | Scope symbols in `--todo GameDaemon` |
| --- | --- |
| Before (`add84b6`) | 55 |
| After | 0 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 55 | 41 `Data::validate*` functions and 14 `GeoCube` / `GeoTerrain` / `GeoWorld` / `GeoZone` functions (plus `GeoWorld::GetGeoZone` and `Data::isValidArea`), each with a `PDB:` doc line and GameDaemon RVA. |
| replaced | 0 | - |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

| Module | Symbols | Content |
| --- | --- | --- |
| `geo_world.rs` | 14 (+1) | `GeoCube::Initialize`, `GeoCube::SetObjList` (`ObjIndexList` and `ObjIndex16List`), `GeoTerrain::FindCell`, `GeoWorld::GetGeoZone`, `GeoWorld::EnumGeoZone`, `GeoZone::CubeIndex`, `GeoZone::buildPathwayRecordIndexByRecordMap`, `GeoZone::GetPathway`, `GeoZone::buildEnvRecordIndexByRecordMap`, `GeoZone::getCubeIndexes`, `GeoZone::validatePosition`, `GeoZone::validateArea`, `GeoZone::validateZoneNpcSpawnEvent`, `GeoZone::validateZoneEvent`. |
| `data_validate_d.rs` | 10 | `validateGuildBankItem`, `validateGuildCraftRecipe`, `validateGuildUniformComponent`, `validateGuildUniformParamTypeCategory`, `validateGuildUniformRegistrationQuota`, `validateItemFusion`, `validateItemRandomAbility`, `validateItemRandomOption`, `validateJobStyle`, `validateJumpingCharacter`. |
| `data_validate_e.rs` | 10 | `validateJumpingQuest`, `validateJumpingTeleport`, `validateMentoring`, `validateMileagePlan`, `validatePartyMatch`, `validatePc`, `validatePublicRaid`, `validatePublicRaidEvent`, `validateRandomStore`, `validateSimpleField`. |
| `data_validate_f.rs` | 10 | `validateSkill3`, `validateSkillBuildUp`, `validateSkillSkin`, `validateSkillSystematization`, `validateSkillTrainingRoomGroup`, `validateSkillTrait`, `validateSkillTraitEachJob`, `validateSlateScroll`, `validateSlateScrollStone`, `validateSlateStone`. |
| `data_validate_g.rs` | 11 (+1) | `validateSoulMaskSet`, `validateSummonedLevel`, `validateTrainSkillVersion`, `validateWarField`, `validateWeaponAppearanceChangeCost`, `validateZoneAreaGroup`, `validateZoneCellAttribute`, `validateZoneNpcRandomSpawn`, `isValidArea`, `validateZoneNpcSpawn`, `validateZoneNpcSquad`, `validateZoneRule`. |

## 3. Gate

`gate-ded.sh`: `GATES OK` (`fmt`, `clippy`, `test`, Windows check). Tests: 3229 passed, 0 failed (workspace; 785 in `core-gamedaemon`). Before the card: 3207 (`gd-10` handoff).

## 4. Symbols left

None. All 55 scope symbols have a result.

## 5. Design notes

| Item | Note |
| --- | --- |
| Parallel isolation | Existing files changed only in `lib.rs` (+4 `pub mod` lines), `geo_world.rs`, `game_misc.rs` (PDB `i16`/`i8` element types on `ObjIndex16List`/`ObjIndexList`), and doc-comment seam notes in `data_hidden_ranking.rs` and `data_hidden_jumping.rs`. |
| Geo world integration | `validateSimpleField` (`0x65a160`) and `validateZoneNpcSpawn` (`0x647410`) call the ported `GeoWorld::get_geo_zone` directly. `validatePublicRaid` (`0x657010`) calls `add_arena_daemon_persistent_zone`, `validateSkillBuildUp` / `validateSkillTraitEachJob` call `DataManager::find_skill3_keys` / `find_skill_children`, and `validateSlateScroll` / `validateSlateScrollStone` populate `SlateRelationCache`. |
| Record offsets | Offsets match `datarecord.h`, `datamanager_cpp_2.cpp`, `datamanager_cpp_3.cpp`, `geoworld.h`, `geoworld_cpp.cpp`, and `include/pdb/GameDaemon/types.h` (`DrEl::subtype` at `+2`). |

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `geo_world.rs` | ❓ | `Data::ZoneEnv2RecordSubDefs` (`0x755750`), `Data::ZoneEnv2PlaceRecordSubDefs` (`0x755f50`), and `GeoZone::FindCell` (`0xdeeb0`, `LIFT_STUB`) use lift sub-def names and a `find_cell` seam. |
| `geo_world.rs` | BUG(fixed) | `0xdb110`: zero/overflow `xCount * yCount` divide-by-zero in `GeoCube::Initialize` is guarded. |
| `geo_world.rs` | BUG(fixed) | `0xdac60`, `0xdc030`, `0xdc4e0`, `0xdc690`: unguarded array/slice indexing and null pathway record pointers are range-checked. |
| `geo_world.rs` | BUG(fixed) | `0xdd300`: uninitialized `cell.floor` read when `FindCell` fails is skipped. |
| `geo_world.rs` | BUG(fixed) | `0xdd620`, `0xda9e0`, `0xdaa60`: null record/zone pointer dereferences are guarded. |
| `data_validate_d.rs` | ❓ | `0x650790` (jump target past merged `ok = false`), `0x65ec60` (`aDataDataValida_252`), `0x65d8b0` (`JOB_NAMES`, `SKILLTRAIT_JOB_STYLE_NAMES`, format guesses), and `0x653ef0` (`addJumpingTutorialZone` / `addJumpingCharacter` `LIFT_STUB` seams and item enum name tables). |
| `data_validate_d.rs` | BUG(fixed) | `0x650790`: the DIFF lift placed `ok = false` outside the `result` failure `if`/`else`; the port clears `ok` only on the two failure branches so valid `use_state == 2` recipes pass. |
| `data_validate_e.rs` | ❓ | `0x654530` / `0x654760` (`addJumpingQuest` / `addJumpingTeleport` `LIFT_STUB` seams and `JOB_NAMES`), `0x65b480` (`RACE_NAMES` / `JOB_NAMES`), `0x657010` (`aDataCrashPubli*`), `0x645330` (`RANDOMSTORE_RANDOM_STORE_NUMBER_NAMES` / `GRADEBENEFITS_BENEFIT_TYPE_NAMES`), and `0x65a160` (respawn failure format guesses). |
| `data_validate_e.rs` | BUG(fixed) | `0x654530` / `0x654760`: signed-byte `JOB_NAMES[rec[8]]` indexing delegates to the `job_name` seam. |
| `data_validate_e.rs` | BUG | `0x657010`: misplaced arguments `(alias, round, type, maxPcCount, 40)` on `max_pc_count > 40` and swapped `maxChannel` / `minChannel` log arguments are kept for log parity. |
| `data_validate_f.rs` | ❓ | `SKILL_FLOW_TYPE_NAMES`, `SKILL3_RECORD_SUB_DEFS`, `SKILL_SKILL_TYPE_NAMES`, `0x65d660` (`aDataDataValida_458`, `aDataDataValida_113`), and `0x65bc60` (`JOB_NAMES` and lift array names). |
| `data_validate_f.rs` | BUG(fixed) | `0x65b120`: missing 4th format argument passes `0`, and by-value `Skill3RecordSubDefs[subType]` `%s` argument formats the range-checked sub-def name. |
| `data_validate_f.rs` | BUG(fixed) | `0x65b630` (`max_level <= 15` clamp), `0x655e70` (null `subject` guard), `0x65bc60` (`jobStyle`/`tier`/`tierVariation` bounds and zero-initialized `fixedSkillIds`), and `0x65e6e0` (null `scroll->alias` guard). |
| `data_validate_g.rs` | ❓ | `0x65ea20` (`aDataDataValida_442`/`_13`/`_703`), `0x659ae0` (zone-rule format guesses and `ZoneCellAttributeManager::Create` seam), `0x6472b0` (`GeoZone::FindCell` seam), and `0x647410` (placeholder failure format strings). |
| `data_validate_g.rs` | BUG(fixed) | `0x6537e0` (null `item` on `cost_remove_and_apply_item`), `0x65f520` (null `seq->children` when `children_count == 0`), `0x647410` (null `ref` on missing field item in table 85), and `0x659880` (null `zone` on `zone_type2` check). |
| `data_validate_g.rs` | BUG | `0x647410`: `distributionFail = (zoneRec[24] != 1)` overwrites rather than OR-assigns, and `crash` logs `DM_CRASH` without clearing `ok`. Kept for return-mask parity. |
