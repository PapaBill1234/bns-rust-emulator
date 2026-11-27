# Rust R-4: card ld-world-2

Branch: `int/r4-ld-world-2`, from main `543c00e`. Lift anchor: bns-lift `69967df`. Scope: `r4-scope/ld-world-2.tsv` (45 lines: 23 MATCH, 22 DIFF). These are the 45 symbols that card ld-world left.

## 1. Result

The card is done. `coverage.py --todo LobbyDaemon` lists only the 5 EXCLUDED symbols.

| Status | Before | After |
| --- | --- | --- |
| ported | 0 | 38 |
| replaced | 0 | 7 |
| folded | 0 | 0 |
| dropped | 0 | 0 |
| left | 45 | 0 |

Overrides (`tools/coverage/overrides/r4-ld-world-2.tsv`):

| Symbol | Status | Reason |
| --- | --- | --- |
| `_vtbl` of `EndWaitGameWorldJob`, `EnterGameWorldJob`, `GiveupWaitGameWorldJob`, `LeaveGameWorldJob`, `LogoutInGameWorldJob`, `TryEnterGameWorldJob` | replaced | `CliSessionJobKind` enum dispatch. |
| `TryEnterGameWorldJob::deallocate_me` | replaced | `LobbyJobManager` owns the job by value. No object pool. |

## 2. Gates

| Gate | Result |
| --- | --- |
| `r4-scope/gate-ded.sh` | GATES OK, passed: 2210 failed: 0 |
| `ded-cargo.sh test -p core-lobbydaemon -q` | ok, 1010 passed |

## 3. Commits and modules

| Commit | Content |
| --- | --- |
| `4575707` | The 5 game world jobs, `WorldLink` in `Env`, the token targets, `verify_token`. |
| `493cabd` | `lobby_game_world_handler`: `EnterWorldReq`, `LeaveWorldReq`, `LogoutNotify`. |
| `64ad5c8` | `lobby_game_data_handler`: `TryRegisterGuildReq`, `TryRenameGuildReq`, `UpdateCharacterDataReq`. |
| `b10a20e` | `lobby_game_other_handler`: the NP handlers and the jumping character handlers. |
| `b0903bf` | `lobby_game_account_data_handler`: `UpdateAccountDataReq` and its `CliSession` updates. |
| `ef93d0d` | `try_enter_game_world_job`: `TryEnterGameWorldJob`. `HandleLobbyLobbyGate_GetEnterWorldTokenReq` starts it (task 13). `CliSession::is_mobile`. |

The tests are in `tests_world*.rs`. Each test compares the full action list (R17).

## 4. Symbols left

None in scope. The 5 EXCLUDED symbols stay: `GameTimeScheduler::Start`, `GameTimeScheduler::Unschedule`, `HandleLobbyGame_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq`, `HandleLobbyGame_SecondPasswordGetStatusReq`, `HandleLobbyGame_SecondPasswordIsVerifiedReq`.

The enter world path is not complete. `TryEnterGameWorldJob` stops at the `tryEnterGameWorld` stand-in (see section 5). Only IDA can give the 4 `LIFT_STUB` bodies.

## 5. New ❓ items

| Item | Place |
| --- | --- |
| `responseChargeGetInfo` (0x7efd0), `expireChargeGetInfo` (0x7fa60), `tryEnterGameWorld` (0x7fbf0), `issueGameWorldToken` (0x7ffe0) are `LIFT_STUB`. The stand-in sets the lobby state, sends `SYSTEM_ERROR` and ends the job. | `try_enter_game_world_job` |
| `enable-second-password` and `apply-charge` are required keys with no default. The port uses false. | `TryEnterGameWorldSeam` |
| `ContentsRuleConfig` is not loaded: `enable_play_warrior` and `use_time_based_play_schedule` are false. | seams |
| `CliSession::_isMobile`: no lifted code sets it to true. | `cli_session` |
| `init` "in service entry": `queryLobbyService` gives `None` (the `IsServiceTarget` stubs). The branch does not occur. | `try_enter_game_world_job` |
| `EnterGameWorldJob` enter-world packet is `LIFT_STUB` (about 40 fragment calls). The stand-in sends `EnterWorldFail`. | `enter_game_world_job` |
| `LobbyTokenDesk` verify body is not lifted. | `verify_token` |
| Guild config keys and `enable-friend-message-notification`: required keys with no default. The port uses false. | `GamedSeam` |
| `LobbyDB::TryGuildRegistration` and `TryRenameGuild` have an unnamed `int` parameter. The port gives 0. | `lobby_game_data_handler` |
| `UpgradeJumpingCharacterStateJob` (0x2d580, 0x2d550, 0x2d9c0) is `LIFT_STUB`. No job starts. | `lobby_game_other_handler` |
| `TimeBasedPlayInfoList` decode order and the `RecycleTime` update are `LIFT_STUB`. | `lobby_game_account_data_handler` |
| The result of a failed count read, and of a `_wtoi` value out of the `int` range. | handlers |
| No `LobbyErrorDesc` table. The logs give the number. | handlers |

## 6. New BUG items

| Address | Item | Status |
| --- | --- | --- |
| 0x7d400 | `checkSecondPasswordStatusResponse` reads a null param. | fixed: lobby state, `SYSTEM_ERROR` |
| 0x7e570 | `responseGetSlot` reads a null param. | fixed: lobby state, `SYSTEM_ERROR` |
| 0x7c820, 0x7cba0, 0x7cfe0 | The restore fail paths leave the session in `kCssTryEnterWorld`. | kept |
| 0x899a0 | `LeaveWorldReq` init fail sends an enter world fail. | kept |
| 0x89270 | The `EnterWorldReq` log format is `token:0x%I64d`. | kept |
| 0x8c660 | `UpdateAccountDataReq` sends only the `UpdateAccountData` code. | kept |
| 0x8c660 | A negative 16-bit count gives a very large reserve size. | kept |

## 7. Notes

- `LobbyJobManager::Start` cannot fail. The "start job fail" branches cannot occur.
- `TryEnterGameWorldJob` waits for `FinishCharacterRestoration` in LIFT task 1000. Other events can come between the call and the result (PARITY).
- The gamed port has no transaction timer. Task 113 (restore expired) comes only from tests.
- An earlier session deleted a stray untracked file (`giveup_wait`) in the bns-lift root. It was not a tracked file. Nothing was committed to bns-lift.
