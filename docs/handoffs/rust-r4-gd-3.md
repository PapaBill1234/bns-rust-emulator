# Rust R-4 card gd-3

Card `gd-3` of the Rust R-4 sync. Scope: `r4-scope/gd-3.tsv`, 30 GameDaemon symbols (29 MATCH + 1 DIFF). These are the symbols that bns-lift main added after `4b349ce` (now `91f2150`). Branch `int/r4-gd-3`, from main `e4dfae7`. Oracle: bns-lift `src/Server/GameDaemon/` at `91f2150` (read only).

## 1. Branch head

| Commit | Content | Symbols |
| --- | --- | --- |
| `bb250bc` | All code and `tools/coverage/overrides/r4-gd-3.tsv`. | 30 |
| HEAD | This handoff. | - |

One code commit: `lib.rs` names all 12 new modules, thus a split gives a tree that does not build.

## 2. Counts

All counts are `coverage.py` at the default lift path (bns-lift `91f2150`).

| State | GameDaemon n | Ported | Replaced | Folded | Dropped | Left |
| --- | --- | --- | --- | --- | --- | --- |
| Before (`e4dfae7`) | 641 | 509 | 102 | 0 | 0 | 30 (29 + 1) |
| After (`bb250bc`) | 641 | 538 | 103 | 0 | 0 | 0 |

| Scope result | n | Symbols |
| --- | --- | --- |
| ported | 29 | All other scope symbols. |
| replaced | 1 | `SerializerTimer::TimerId`: the contract `TimerToken` and the runtime timers (R7) give the timer id. The C++ gives `_serializer->Id()` (0x666180). |
| folded | 0 | - |
| dropped | 0 | - |
| left | 0 | - |

- The DIFF symbol `RankingResult::RankingResult` is ported from the lift body.
- `LeadTheBallManager::Context2` (0x1ee470) also has a `PDB:` line. The parity baseline does not list it: the exe folds it with `GameTranExpireToken::GetTid`.

## 3. Gate

`gate-ded.sh` on the code of `bb250bc`: GATES OK. fmt ok, clippy `-D warnings` ok, windows check ok. Tests: 2462 passed, 0 failed (workspace, 2433 before). `core-gamedaemon` has 29 new tests.

## 4. New modules and changes

| Module | Lift file | Content |
| --- | --- | --- |
| `effect_content` (changed) | `effectcontent_h.cpp` | `EffectRecordSubType` and `GetDataSubType` of 6 effect kinds (44, 612, 613, 614, 622, 623). |
| `creature` (changed) | `creature_h.cpp` | `AddChangedPropertyId`, `AddChangedExtraPropertyId` (`BTreeSet<u16>`). `Creature` is not `Copy` now. |
| `brain_raid_boss` (changed) | `brainraidboss_cpp.cpp` | `InitSpecialState`. |
| `effect` (changed) | `effect_cpp_2.cpp` | `EffectList` (constructor, `Clear`). The sentinel linked list is a `Vec`. |
| `battle_royal_field`, `duel_bot_training_room`, `party_match_maker` | `*_h.cpp` | Type names. |
| `capture_the_flag`, `lead_the_ball_manager` | `*_h.cpp` | `Context1`, `Context2`, `DeleteEvent::EventId`. |
| `transaction_expire_checker` | `leadtheballmanager_h.cpp` (folded body) | `GameTranExpireToken::GetTid`. |
| `serialized_object` | `serializedobject_h.cpp` | `LtExpireSO::TimerExpired` (Rust name `LtExpireSo`). |
| `duel_bot_spawn` | `duelbotspawn.cpp` | `DuelBotSpawn::Init`. |
| `item_pouch` | `itempouch.cpp` | `DroppedItem`, `ItemPouch::ItemPouch`. |
| `ranking_reward` | `rankingreward.cpp` | `ResultState`, `RankingResult::RankingResult`. |
| `skill` | `skill.cpp` | `SkillContainer`: `FindInPassiveSkills`, `GetSkillPageEnable`, `GetCurrentSkillPageJobStyle`, `isCandidateSkill`. |
| `zone` | `zone_cpp_1.cpp` | `Zone::GetFieldItem`, `Zone::GetCampfire`. |

## 5. Decisions

| Decision | Reason |
| --- | --- |
| Each type has only the fields that the ported functions use. A `LIFT:` line says so. | Brief rule (same as gd-1 and gd-2). |
| A game object (field item, campfire, duel bot, pouch owner, special target) is its `GameObject::Id`. Null is `None`. | gd-2 rule. |
| `SerializerTimer::TimerId` is `replaced`. | Precedent `NPPing::TimerId` (r4-shared): the runtime timer token gives the id. |
| `DuelBotSpawn::Init` has no allocation failure branch. A second call drops the old arrays. | The Rust allocator stops the process on out of memory. The C++ leaks the old arrays. |
| `RankingResult` has no lock and no `list` map. | R4 (one shard owns it). `RankingResultID::operator<` is not lifted, thus the key order is not known. |
| `isCandidateSkill` gives false for a page out of 0 to 4. | R3. The C++ has no bound check. |
| `GetSkillPageEnable` counts pages from 0, `GetCurrentSkillPageJobStyle` from 1. | The C++ does so. The port keeps it. |

## 6. Symbols left

None.

## 7. New markers

### 7.1 `// ❓`

| File | Item |
| --- | --- |
| `effect_content.rs` | The PDB enumerator names of `Data::EffectRecordSubType`. |
| `transaction_expire_checker.rs` | The PDB name and type of the `GameTranExpireToken` field at +0x38. |
| `skill.rs` | `GetCurrentSkillPageJobStyle` can be an inlined `GetSkillPageJobStyle` (lift comment). |

### 7.2 `// BUG:`

None.

## 8. Next

- The lead merges `int/r4-gd-3` to `main`.
- The cards for `EffectList::Insert` and `Delete`, the `RankingResult` decompose functions and the `ItemPouch` functions extend these types.
