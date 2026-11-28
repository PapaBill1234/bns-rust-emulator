# Rust R-4 card gd-4

Card `gd-4` of the Rust R-4 sync. Scope: `r4-scope/gd-4.tsv`, 320 GameDaemon symbols (233 MATCH + 87 DIFF). Branch `int/r4-gd-4`, from main `6696a25`. Oracle: bns-lift `src/Server/GameDaemon/` at `6167992` (read only).

## 0. State

- Part A done: `coverage.py --todo GameDaemon` lists no scope symbol.
- Part B done: the game dialect seam (`proto::game_client`) and the 11 handlers (`core-gamedaemon::game_packet_handler`).
- Gate green on the code commit (section 3).
- Nothing was merged or pushed. The worktree stays.

## 1. Branch head

| Commit | Content |
| --- | --- |
| `2385a8d` | Brain getters, zone attraction getters, team and party battle side. |
| `d1e69bd` | Peer log handlers, session handler callbacks, log link dispatch. |
| `fdeb58d` | Id managers, tid seeds, game math; jsoncpp replaced. |
| `b17c79b` | Pc arena, skill score, craft and fail sends; remaster, cancel, duel round, remain time, locale. |
| `27db798` | GameDaemon info, arena session, guild, npc spawn, time based play, quest journal, ranking season, recycle time. |
| `1e6350a` | Effects, skill targets, creature, npc squad, petition, raid dungeon, instant payment, small functions; 6 overrides. |
| `c8f7443` | `proto::game_client`, `game_packet_handler`, `docs/plan/game-wire-167-vs-2019.md`. |
| HEAD | This handoff. |

## 2. Counts

`coverage.py` at the default lift path (bns-lift `6167992`).

| State | GameDaemon n | Ported | Replaced | Override | Left (all) |
| --- | --- | --- | --- | --- | --- |
| Before (`6696a25`) | 1044 | 553 | 170 | 1 | 320 (scope) |
| After (`c8f7443`) | 1055 | 828 | 211 | 5 | 11 (not in scope) |

The 11 symbols left are `Data::DataManager::*`. They are not in the gd-4 scope. `n` grows by 11 because the new `PDB:` lines name symbols that the parity list counts once more (overloads).

| Scope result | n | Symbols |
| --- | --- | --- |
| ported | 275 | All scope symbols that have no override line. Each has a `/// PDB:` line and tests. |
| replaced | 41 | LogArchive buffers and session, LogServer IO, DaemonChannel send and init, Packet buffer growth, jsoncpp (4), `TeamManager::unlock`, `PetitionPacketBufferHandler::Decompose` and `::Destroy`, `DelayedDelete::Cleanup`, `DeleteEvent::HandleEvent`, `RelationalRefCntObject::remove_child`. The reason and the address of each are in `tools/coverage/overrides/r4-gd-4.tsv`. |
| folded | 1 | `FragmentPacket::FreeBody` (0x10d40). |
| dropped | 3 | `ZonePerfMonitor::EndZsoTest` (0x259f90), `ZoneSerializer::preExecute` (0x260170), `NpcParty::Add` (0x428c70). |
| left | 0 | - |

- `NpcParty::Add` is not ported. ❓ The bns-lift body is `LIFT_STUB(0x428c70)`. Only IDA can give the logic. The override line says this.
- `Property::findMaxId`: only the `SyncDef` overload (0x68ba10) is ported. The `FieldDef` overload (0x68b510) is a `LIFT_STUB`. One `PDB:` line covers both names (`coverage.py` merges overloads).

## 3. Gate

`gate-ded.sh` on the code of `c8f7443`: GATES OK. Tests: 2825 passed, 0 failed (workspace). The `lib.rs` doc sentence came after the gate run; `fmt --check` and clippy `-D warnings` passed on it. Before Part B (`1e6350a`): GATES OK, 2805 passed, 0 failed.

## 4. Part B: game dialect seam

| Item | File |
| --- | --- |
| Neutral messages, `GameClientDialect`, `GameR2019`, `GameKr167` | `crates/proto/src/game_client.rs` |
| Core handlers (no wire id), dispatch | `crates/core-gamedaemon/src/game_packet_handler.rs` |
| Wire table | `docs/plan/game-wire-167-vs-2019.md` |

| Command | Direction | 2019 id | 167 id | Conf |
| --- | --- | --- | --- | --- |
| PingReq | C2S | 14 | 13 | low |
| GodSay | C2S | 48 | 45 | high (❓ direction: 381 and 167 give S2C) |
| CreatePartyReq | C2S | 153 | 137 | low |
| CreatePartyFail | S2C | 154 | 138 | low |
| SendPetitionChatNotifyReq | C2S | 393 | 387 | low |
| CheckRoundTripTimeReq | C2S | 412 | 406 | low |
| CheckRoundTripTimeOk | S2C | 413 | 407 | low |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq | C2S | 783 | none | - |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail | S2C | 785 | 699 | low |
| UpgradeJumpingCharacterStateWithCreationQuotaReq | C2S | 786 | none | - |
| UpgradeJumpingCharacterStateWithCreationQuotaFail | S2C | 788 | none | - |
| SaveVitalityReq | C2S | 795 | 706 | low |
| RestoreVitalityReq | C2S | 801 | 712 | low |
| PickGemCardReq | C2S | 807 | 718 | high |
| AcquireRenewalQuestReq | C2S | 1417 | 1118 | high |
| AcquireRenewalQuestFail | S2C | 1419 | 1120 | low |

- Each low row passed the delta check (381 id minus 2019 id = shift of the run: 2, 26 or 55).
- No `kr167` path: ExtendJumping Req, UpgradeJumping Req and UpgradeJumping Fail. Decode gives `Unknown`. Encode gives `GameEncodeError::NoPath`. Tests: `game_client::tests::no_167_path`, `game_packet_handler::tests::upgrade_fail_has_no_167_path`.
- The ExtendJumping fail has a 167 row (699, low). The 167 gap near 811 agrees: the three Upgrade commands are absent.
- The `PcClientMsg` sends of `pc_state.rs` (also the four new BoardGacha fails, 2019 ids 1120, 1130, 1132, 1141) are not in the game dialect yet.
- `ClientSessionHandler::OnConnect` reads and sends no command. It was ported before (`session_handler.rs`, 0x7d810).

## 5. New ❓ and BUG items

| File | Item |
| --- | --- |
| `game_packet_handler.rs` | BUG: `HandleGame_ExtendJumping...Req` does not check the decompose result. The C++ sends stack values; the port sends 0. |
| `game_packet_handler.rs` | ❓ No PDB names for the fail reasons 1886 and 1893. |
| `game_client.rs` | ❓ 10 ids from draft rows with conf low. ❓ GodSay direction. |
| `npc_spawn_info.rs` | BUG ❓ `GetActSocial` reads `act_detect` (+0x88) in the random record branch. |
| `daemon.rs` | BUG ❓ `wcsncpy` copies only 4 characters. |
| `peer_log_handler.rs` | BUG: format `"hqE"` has no pcdbid field. |
| `action_cancel.rs` | BUG: the C++ does not test `_operation` for null. |
| `game_misc.rs` | ❓ PDB names of the env cancel step, subtype and states (LeadTheBall 2/6/8..9, OccupationWar 5..8). |
| `instant_payment.rs` | ❓ The transform sub job writes the first param dword to `serviceType`. |
| `petition.rs` | ❓ The tag 6666 is not in the PDB layout of `Petition`. |
| `pc_state.rs` | ❓ The names of the BoardGacha fail messages come from the WSO class names. |
| `effect_content_1.rs`, `creature_misc.rs`, `guild_misc.rs`, `quest_journal.rs`, `ranking_season.rs`, `arena_session.rs`, `duel_round.rs`, `brain.rs`, `session_handler.rs`, `party_battle_manager.rs` | ❓ PDB enumerator names of literal values not looked up. |
| `log_server.rs` | ❓ The handler bodies are out of scope; the seam gives the result. ❓ One format text is assumed. |
| `game_math.rs` | ❓ The CRT random state is per thread in the C++. |
| override `NpcParty::Add` | ❓ LIFT_STUB; dropped. |

## 6. Left for later cards

- `NpcParty::Add`: port it when bns-lift lifts 0x428c70.
- Put the `PcClientMsg` sends into `proto::game_client`.
- Check the low 167 ids against the client when a 167 lift function proves them.
