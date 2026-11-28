# Rust R-4 card gd-2

Card `gd-2` of the Rust R-4 sync. Scope: `r4-scope/gd-2.tsv`, 262 GameDaemon symbols (257 MATCH + 5 DIFF). This is all GameDaemon todo at bns-lift `4b349ce`. Branch `int/r4-gd-2`, from main `cc12fcd`. Oracle: bns-lift `src/Server/GameDaemon/` (read only).

## 1. Branch head

| Commit | Content | Symbols |
| --- | --- | --- |
| `2116d66` | 10 record property classes (`property.rs`). | 59 |
| `cc9f1bc` | `Pc`, `DuelBot`, `Npc`, `Summoned` getters and `SkillResultContext`. | 122 |
| `509d2b1` | Actions, `Env`, `QuestTableImpl`, zone broadcast lists, public raid and the small classes. | 45 |
| `7c64117` | Attraction states. | 36 |
| HEAD | This handoff. | - |

The message of `cc9f1bc` says 121 symbols. The coverage tool counts 122 (76 + 5 todo after the commit, 198 + 5 before).

## 2. Counts

All counts are `coverage.py --rev 4b349ce` (the scope rev).

| State | n | Ported | Replaced | Folded | Dropped | Left |
| --- | --- | --- | --- | --- | --- | --- |
| Before (`cc12fcd`) | 610 | 247 | 101 | 0 | 0 | 262 (257 + 5) |
| After (`7c64117`) | 610 | 509 | 101 | 0 | 0 | 0 |

- All 262 scope symbols are `ported` (a `/// PDB:` line in `crates/core-gamedaemon`).
- No symbol is replaced, folded or dropped. Thus `tools/coverage/overrides/r4-gd-2.tsv` does not exist.
- The 5 DIFF symbols are ported from the lift body: `BossChallengeAttractionState::AvailableNextStep`, `DuelAttractionState::CanResurrect`, `PartyBattleFieldAttractionState::CanResurrect`, `PartyBattleFieldAttractionState::CanProgressQuest`, `PickupAction::availableCancel`.

### 2.1 bns-lift main moved

bns-lift main is now `91f2150` (it was `4b349ce` at the scope cut). At lift main, `coverage.py` shows GameDaemon n=641, ported=509, replaced=102, todo=29+1. These 30 symbols came with the lift cards after `4b349ce` (for example gap-127). They are not in the gd-2 scope. A later card must take them. Use `--rev 4b349ce` to check gd-2.

## 3. Gate

`gate-ded.sh` on `7c64117`: GATES OK. fmt ok, clippy `-D warnings` ok, windows check ok. Tests: 2433 passed, 0 failed (workspace). `core-gamedaemon` has 183 tests (74 before).

## 4. New modules and changes

Size: `core-gamedaemon` is now about 8 800 lines (about 88 000 tokens). gd-2 adds about 4 400 lines.

| Module | Lift file | Content |
| --- | --- | --- |
| `property` | `*property*.cpp` | 10 more record property classes (30 files now). |
| `skill_result_context` | `GameDaemonFwd.h` | `SkillResultContext` (inline accessors of `Pc` and `DuelBot`). |
| `pc`, `duel_bot`, `npc`, `summoned` | `pc_h.cpp`, `duelbot_h.cpp`, `npc_h.cpp`, `summoned_h.cpp`, `summoned_cpp.cpp` | Record getters, context accessors, `Summoned::StartCombat` and `FinishCombat`. |
| `arena_room_manager`, `env_obj` | `arenaroommanager_h.cpp`, `envobj_h.cpp` | `ArenaPublicRaidRoom` and `Env` added. |
| `public_raid`, `skill_training_room`, `user`, `contribution` | `*_h.cpp` | Small getters and `PcContribution::PcContribution`. |
| `pc_attraction_state` | `pcattractionstate_*.cpp` | `PcPublicRaidState`. |
| `quest_table_impl` | `questtableimpl_*.cpp` | `QuestTableImpl<Q>` getters. |
| `brain_raid_boss`, `npc_party` | `brainraidboss_h.cpp`, `npcparty_h.cpp` | `GetState`, `GetLastTargetId`, `NpcPartyTimer::TimerExpired`. |
| `zone_broadcast` | `zonebroadcast_cpp.cpp` | `AddToCube` of the field item and campfire nodes, `ZoneObjectIdList::Clear`. |
| `action`, `move_action`, `inventory_action`, `skill_action` | `action_h.cpp`, `moveaction_cpp.cpp`, `inventoryaction_cpp_2.cpp`, `skillaction_h.cpp` | Slot id, instance id, queue getters, priority, cancel checks, dash angle. |
| `attraction_state` | `attractionstate_*.cpp` | Base, boss challenge, tendency field, duel and party battle field states. |
| `challenge_party_attraction_state`, `duel_bot_challenge_attraction_state`, `war_field_attraction_state` | `*attractionstate_h.cpp` | Type names and the attraction option. |

## 5. Decisions

| Decision | Reason |
| --- | --- |
| Each type has only the fields that the ported functions use. A `LIFT:` line says so. | Brief rule. The other fields come with later cards. |
| A record behind a `Dr*RecordPtr` is a by-value copy of the read fields. `Option<Record>` when the C++ tests for null. | The record tables are not ported yet. |
| Out-of-range indices give `None` or 0. A `LIFT:` line names the C++ behaviour. | R3. The C++ has no bound check (undefined behaviour). |
| Zone broadcast lists use slab indices (`ZoneBroadcastSlab`). | The C++ uses an intrusive list with raw pointers. Rust has no safe form of it. |
| `Action *` is a generic handle `A`. `QuestTableImpl` is generic over the quest type. A game object is its `GameObject::Id`. | The pointee classes are not ported yet. |
| Calls to stub or pure slots go through seam traits (`NpcParty`, `ActionCancel`, `DuelManager`, `PartyBattleManager`) with `// ❓` and the address. | Brief rule: do not invent the missing body. |
| No lock in `DrainTendencyScores`, plain field for the interlocked `_reservePcCount`. | One shard owns the state. |
| `DuelAttractionState` functions with no null check give false or do nothing for a null manager. | R3 (no panic). Only `GetGameType` has the null check in the C++. |
| 32-bit and 16-bit cuts (`static_cast<long>`, `static_cast<short>`) and `short` wraps are kept with `PARITY:`. | Phase 1 keeps the original logic. |
| `AirDashAction::getPriority`, `DuelBotActionQueue::GetMovement` and `NpcContribution::TotalDamage` use the shared ICF address. | The exe has one body for the two names. A `LIFT:` line names the other symbol. |

## 6. Symbols left

None at `4b349ce`. See 2.1 for the 30 new lift symbols at lift main.

## 7. New markers

### 7.1 `// ❓`

| File | Item |
| --- | --- |
| `skill_result_context.rs` | `SkillResult` enumerator names. Whether a caller gives an attack index out of 1 to 8. |
| `action.rs` | `Action::CancelReason` enumerator names. The base 3-argument `cancelAction` slot has no body. |
| `move_action.rs` | `ActionPriorityClass` enumerator names. |
| `npc_party.rs` | `NpcParty::OnTimer` (slot 1) has no lifted body. Caller 0x34f360. |
| `attraction_state.rs` | Error code 1189 has no enum name. `DuelManager` slots and `DuelRule::CanResurrect` (stub 0xbae10, `OnEventTimer` stub 0x1d36d0). `PartyBattleManager` stubs (0x1839d0, 0x184370, 0x1843d0, 0x1844f0, 0x184510) and slots 16 to 18, 21 to 23. The const cast in `CanResurrect`. The names of detail rules 3 to 5. |

### 7.2 `// BUG:`

None.

## 8. Next

- A card for the 30 GameDaemon symbols that lift main added after `4b349ce`.
- Replace the seam traits when the managers and the action classes are ported.
- The lead merges `int/r4-gd-2` to `main`.
