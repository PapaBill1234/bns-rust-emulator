# Rust R-4 card gd-12

Card `gd-12` of the Rust R-4 sync. Scope: `r4-scope/gd-12.tsv`, 120 GameDaemon symbols from `bns-lift` main `69967df` (the job rules, `Creature`, `EffectContainer`, `CommonPassiveEffect`, `SkillContainer`, `ItemPouch`, `Item`, `Inventory`, the `Pc` ranking reward and `RaidDungeon`). Branch `int/r4-gd-12`, from main `8c8e78f`. Oracle: `bns-lift` `src/Server/GameDaemon/` (read only).

Two agents did the card. The first agent made commit `e00d2e6` and stopped. The second agent kept that work and did the other 111 symbols.

## 0. State

- Each of the 120 scope symbols has a `PDB:` doc line in the worktree (checked with the `norm` rule of `coverage.py`).
- `coverage.py --todo GameDaemon` reads the main checkout. It lists the scope symbols until the lead merges the branch.
- Gate green on the last code commit (`648ada1`): `GATES OK`.
- Override file `tools/coverage/overrides/r4-gd-12.tsv`: none needed (all 120 scope symbols are `ported`).
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `e00d2e6` | First agent. The client seam messages `RetrieveRankingRewardListOk` and `AcquireSkill2Notify`. `pc_ranking_reward.rs` (7 `Pc` functions), `RaidDungeonUnbindPropertyEntry::FetchDb` and `HandleCacheGame_UpdateRaidDungeonFail` (9 symbols). |
| `809f30e` | `creature_job.rs`: 14 job rules and `CreatureJobRuleFactory::GetDefaultStance`. |
| `8c3e1f3` | `creature_zone.rs`: 21 `Creature` functions of `creature_cpp_1.cpp`. |
| `727a31c` | `effect_container.rs`: 15 `EffectContainer` functions. `effect.rs`: `GetDbIndex`, `GetStackCount`, `Effect::Initialize2` to `Initialize5`, the `PassiveEffect` ctor and `Effect::broadcast` (8 symbols). |
| `975ee33` | `effect_content_common.rs`: `CommonPassiveEffect` (9) and `AttackPassiveEffect` (2). |
| `a816bdd` | `skill_container.rs`: 18 `SkillContainer` functions and the 2 `SkillEntry` functions. `skill.rs` gets `acquiredSkillList` and the stat point selections. |
| `78e0ab3` | `item_pouch_reward.rs`: 9 `ItemPouch` functions. `item_pouch.rs` gets the reward record keys. |
| `db0aeee` | `item_remaster.rs`: 11 `Item` functions. |
| `648ada1` | `inventory_gd12.rs`: `Inventory::Initialize`, `GetSkillSkinSetItemInfo` and `AddRevealItemAbility`. |
| `HEAD` | This handoff. |

## 2. Counts

| State | Scope symbols with no result |
| --- | --- |
| Before the card (`8c8e78f`) | 120 |
| After `e00d2e6` (first agent) | 111 |
| After | 0 |

| Scope result | n | Note |
| --- | --- | --- |
| ported | 120 | Each with a `PDB:` doc line and the GameDaemon address. |
| replaced | 0 | - |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

| Module | Symbols | Content |
| --- | --- | --- |
| `pc_ranking_reward.rs`, `raid_dungeon.rs`, `peer_log_handler.rs` | 9 | `Pc::clearRankingRewardList`, `AddRankingRewardList`, `FetchRankingRewardListToCache`, `GetGameLogExpReasonCode`, `GetRankingRewardInfo`, `TakeRankingRewardOkFromCache`, `SendRetrieveRankingRewardListOk`, `RaidDungeonUnbindPropertyEntry::FetchDb`, `HandleCacheGame_UpdateRaidDungeonFail`. |
| `creature_job.rs` | 14 | `ArcherRule::OnEnterWorld`, `ArcherRule::OnRegeneration`, `AssassinRule::OnAttackedResultEvent`, `BladeMasterRule::OnAttackedResultEvent`, `BladeMasterRule::OnRegeneration`, `CreatureJobRuleFactory::GetDefaultStance`, `DestroyerRule::OnAttackedResultEvent`, `DestroyerRule::OnRegeneration`, `SummonerRule::OnAttackResultEvent`, `SummonerRule::OnCombatModeChanged`, `SummonerRule::OnLevelUp`, `SwordMasterRule::OnAttackedResultEvent`, `SwordMasterRule::OnRegeneration`, `WarlockRule::OnCastSkill`. |
| `creature_zone.rs` | 21 | `Creature::CanSeeGhost` (2), `CheckImmuneSkillResult`, `CheckSideByCombatSide`, `EnterZone`, `ExecuteCounterSkill`, `FetchAllExtraProperty`, `FetchBroadcastOnChangeProperty`, `FetchBroadcastOnEncounterProperty`, `FetchDbSyncProperty`, `FetchDuelBotDiffProperty`, `FetchEffectList`, `FetchExtraDbSyncProperty`, `GetBattleFieldGrade`, `GetDuelGrade`, `GetEffectListSize`, `GetFactionLevel`, `GetZoneAttractionGroup`, `IsInTheAir`, `IsSamePartyAndCombatSide`, `LeaveZone`. |
| `effect_container.rs` | 15 | `EffectContainer::Detach`, `DetachAll`, `DetachAllBuffDebuff`, `DetachBindingSkillStep`, `DetachByAttributeValue`, `DetachByDataId`, `DetachByGroupId`, `DetachByType`, `DetachFactionScore`, `Find` (2), `clearEffects`, `clearEffectsByLeaveZone`, `clearGeoEffects`. |
| `effect.rs` | 8 | `Effect::Initialize2`, `Initialize3`, `Initialize4`, `Initialize5`, `Effect::broadcast`, `PassiveEffect::GetDbIndex`, `PassiveEffect::GetStackCount`, `PassiveEffect::PassiveEffect`. |
| `effect_content_common.rs` | 11 | `CommonPassiveEffect::addAbility`, `attachApply`, `attachApplyData`, `attachDissolve`, `attachDissolveData`, `checkApply`, `intervalApply`, `intervalApplyData`, `makeAbilityData`, `AttackPassiveEffect::AttackPassiveEffect`, `AttackPassiveEffect::Initialize3`. |
| `skill_container.rs` | 20 | `SkillContainer::FetchAllPageList` (2), `FetchSkillList` (2), `FetchSkillPageList2` (2), `FetchSkillPageList2ForDuelBot`, `GetSkillPage2`, `GetSkillStatPointSelection`, `HandleBuildUpLevelByItem`, `RenameSkillPage2`, `SwitchOffToggleSkill`, `SwitchOnToggleSkill`, `addPassiveSkill`, `addSkill`, `collapsePassiveSkill`, `findEntry`, `updateSkill`, `SkillEntry::SkillEntry`, `SkillEntry::HandleBuildUpLevelByItem`. |
| `item_pouch_reward.rs` | 9 | `ItemPouch::CheckSelectedReward`, `Initialize`, `Make`, `Put`, `Take`, `TakeEffect`, `make`, `put` (and `makeTestServerRareItem`, which `make` calls). |
| `item_remaster.rs` | 11 | `Item::CalcItemAbilityDetach`, `CalcLevel`, `GetSpiritStatusForGameLog`, `MakeCustomParameterLog`, `R_EnchantFailDestroy`, `R_GetOpenRandomOptionSlotCount`, `R_HandleEnchant`, `R_HandleEnchantPoint`, `R_HandleRestoreEnchantItem`, `R_ResetEnchant`, `R_ResetRandomOption`. |
| `inventory_gd12.rs` | 3 | `Inventory::AddRevealItemAbility`, `GetSkillSkinSetItemInfo`, `Initialize`. |

## 3. Gate

`gate-ded.sh`: `GATES OK` (`fmt`, `clippy`, `test`, Windows check). Tests: 3342 passed, 0 failed (workspace). Before the card: 3229 (`gd-11` handoff).

## 4. Symbols left

None. All 120 scope symbols have a result.

## 5. Design notes

| Item | Note |
| --- | --- |
| Seams | The ported functions call `Creature`, `EffectContainer`, `SyncBuffer`, `Packet`, the data tables and the random helpers of the lift, which are not ported. Each new module has one host trait that stands for those calls. A test host records each call: `CreatureJobHost`, `CreatureHost`, `EffectContainerHost`, `CommonEffectHost`, `SkillContainerHost`, `ItemPouchHost`, `RemasterItemHost`, `InventoryHost`. |
| State models | `EffectContainer` has the slot lists, an effect arena (`EffectHandle`) and the event lists. `ItemPouch` keeps the reward record keys. `RemasterItem` keeps the remaster enchant and random option fields. `Inventory` keeps the 13 depots and the set item list. |
| Record views | `SubtypeValues` (`effect_content_common.rs`) keeps the 48 bytes after the `Data::EffectRecord` base and reads them through the five overlapping views of the lift. `EffectRecordItemAbility` (`item_remaster.rs`, 86 fields) and the 29 short arms of `AddRevealItemAbility` were generated from the lift text. |
| LIFT_STUB items | `Effect::broadcast` and `PassiveEffect::PassiveEffect` have the body `LIFT_STUB` in the lift. The port has a function with no body and no effect, with a `❓` line. |
| Client 167 rule | The first agent added 2 messages to the seam (`Section 6`). The other ported functions are compose helpers or have no client send. The compose helpers of `SkillContainer` (`FetchAllPageList`, `FetchSkillList`, `FetchSkillPageList2`) write into a `Packet` / `FragmentPacket` through `SkillContainerHost`. The send of that packet, `SkillContainer::SendSkillList2Ok` (0x58f510), is `LIFT_STUB` in the lift and is not in the card scope. Thus no message was added for them and no 167 id was invented. |
| Shared files | `lib.rs` (+8 `pub mod` lines), `skill.rs` (+2 fields), `item_pouch.rs` (+1 field), `effect.rs` (+2 fields and the `effect_initialize` module). |
| Not in scope but ported | `ItemPouch::makeTestServerRareItem` (0x40f0d0), because `ItemPouch::make` calls it. |

## 6. New ❓ and BUG items

| File | Kind | Item |
| --- | --- | --- |
| `pc_ranking_reward.rs` | BUG(fixed) | `0x5d7310`: the original reads `info->lastAccumulationRequestTime` after it frees `info`. |
| `pc_ranking_reward.rs` | BUG(fixed) | `0x5d7f30`: the C++ format string has 11 `%d` fields (`index:%d` included) while the call has one argument less. |
| `pc_ranking_reward.rs` | ❓ | `0x5d7d70` (sign or zero extension of `seasonContentsResultScheduleNumber`), `0x5d7e80` (the original discards the `_time64` result). |
| `raid_dungeon.rs` | BUG(fixed) | `0x1ab1d0`: the C++ reads `sync->curSize` with no null check on `buffer[0]`. Fix: return -1. |
| `creature_job.rs` | BUG(fixed) | `0x99e20`: the C++ reads `Id` of a null attacker and stops the daemon. Fix: return. |
| `creature_zone.rs` | BUG | `0x2617a0`: `size == -1` on an unsigned short is never true. The owner-null check is dead. Kept. |
| `creature_zone.rs` | BUG(fixed) | `0x264130`: the C++ reads `Id` of a null argument and stops the daemon. Fix: return false. |
| `effect_container.rs` | BUG(fixed) | `0x5ab430`: null or released effect, and a null record in the event loop. Fix: return false and skip the loop. |
| `effect_container.rs` | BUG | `0x5ac380`: the crash log format has `owner-id` first, but the 2019 build passes `this` first. Kept for log parity. |
| `effect_container.rs` | ❓ | `0x5aba90`, `0x5acba0`, `0x5ad2e0`: the PDB static local `SEARCH_SLOT` values are an assumption of the lift. `0x5ad2e0`: `exceptExplode` is not read in the 2019 build. |
| `effect.rs` | ❓ | `Effect::broadcast` (0x5a3ca0) and `PassiveEffect::PassiveEffect` (0x5a49b0) are `LIFT_STUB`. |
| `effect_content_common.rs` | ❓ | The PDB names of the subtype record fields (`ghost_type` at +0x278, the three ability values at +0x278, the damage values at +0x278 to +0x2A0) and of the `EffectRecordSubType` enumerators. |
| `skill_container.rs` | ❓ | `Data::Skill3Record` +0x104 (the toggle type test) and +0x110 (the summoned job): PDB field names not looked up. |
| `item_remaster.rs` | ❓ | `0x552720`: the loop stops at the first slot with an effect (lift comment). |
| `inventory_gd12.rs` | ❓ | `Data::ItemRandomAbilitySlotRecord` field types, and the PDB names of `ItemRecordGem::main_ability_fixed`, `sub_ability_fixed` and `sub_ability_random`. |

## 7. Client messages of the seam

| Message | 2019 id | Format | 167 path | Sender |
| --- | --- | --- | --- | --- |
| `GameServerMsg::RetrieveRankingRewardListOk` | 965 | `hCciciqq;` | NoPath (❓ draft row 881) | `Pc::SendRetrieveRankingRewardListOk` (0x5d7f30) |
| `GameServerMsg::AcquireSkill2Notify` | 1426 | `hiccc` | NoPath (❓ draft row 1124) | `SkillContainer::responseAcquire2` (0x592fa0) |

Both rows are in `docs/plan/game-wire-167-vs-2019.md`. No message has a `kr167` path, thus the `kr167` encode gives `NoPath` for both (tested in `game_client.rs`).
