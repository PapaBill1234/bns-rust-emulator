# Rust R-4: card ld-world

Branch: `int/r4-ld-world`. Lift anchor: bns-lift `69967df`. Scope: `r4-scope/ld-world.tsv` (240 lines: 168 MATCH, 53 DIFF, 19 EXCLUDED). The card skips the 19 EXCLUDED lines. So 221 symbols are in scope.

## 1. Result

The card did not finish. 45 scope symbols are left. The head is a clean commit.

| Status | Before | After |
| --- | --- | --- |
| ported | 0 | 159 |
| replaced | 0 | 6 |
| folded | 0 | 1 |
| dropped | 0 | 10 |
| left | 221 | 45 |

Overrides (`tools/coverage/overrides/r4-ld-world.tsv`):

| Symbol | Status | Reason |
| --- | --- | --- |
| `LobbyStats::Initialize`, `LobbyStats::HandleEvent` | dropped | The local stats file. No effect on a client or a peer. |
| `SystemPerfMonitor::Initialize`, `PerfCounterProvider::loadLibrary`, `PerfCounterProvider::setCounterSetInfo` | dropped | Windows perf counters. |
| `LobbyTick::Add/Remove/HandleEvent/process`, `LobbyTickEvent::LobbyTickEvent/HandleEvent` | replaced | Each listener has its own core timer (`Cx::set_timer_in`). |
| `LeaveGameWorldToken::GetKind` | folded | `LobbyToken::kind`: the kind is a field, not a class. |
| `InfoGateChannelManager::OnConnect`, `GamedChannelManager::OnConnect` | dropped | The daemon never connects out. The C++ body only logs "== CRASH ==" and refuses. |
| `CliSessionEnterWorldMessage::Dispatch`, `CliSessionLeaveWorldMessage::Dispatch`, `CliSessionGradeChangedMessage::Dispatch` | dropped | `LobbyMessageAcceptor` double dispatch; the mileage callees are `LIFT_STUB`. |

## 2. Gates

| Gate | Result |
| --- | --- |
| `r4-scope/gate-ded.sh` | GATES OK, passed: 2079 failed: 0 |
| `ded-cargo.sh test -p core-lobbydaemon -q` | ok, 880 passed |

## 3. Modules

| Module | Content |
| --- | --- |
| `proto::lobby_game`, `proto::lobby_info_gate` | The gamed and info gate packets. |
| `gamed_channel` | `GamedChannel` sends (56), `GamedChannelManager`. |
| `game_world`, `wait_queue` | `GameWorld`, `GameWorldCluster`, `GameWorldRegistry`, `GameWorldReporter`, `WaitQueue`. |
| `info_gate_channel` | `InfoGateChannel(Manager)` and the LobbyInfoGate handlers. |
| `lobby_game_packet_handler` | The gamed session handler, hello, service open, the dispatch. |
| `lobby_game_job_handler` | The job-ack handlers (kick, create, delete, restore, rename, change). |
| `lobby_game_pcid_handler` | Bot score, start, stop and abandon charge. The pc-id route over the shards (`Msg::GamedPcid`). |
| `lobby_game_guild_handler` | Finish/cancel register, finish/cancel rename, delete guild (`Job::GamedDb`). |
| `game_time_schedule`, `time_based_play_season_schedule` | `GameTimeQueue`, `GameTimeScheduler`, the season schedule. |
| `post_office_channel` | `PostOfficeChannel`, its session handler and handlers. |

## 4. Symbols left (45)

| Symbols | Count | Why |
| --- | --- | --- |
| `TryEnterGameWorldJob::*` | 15 | A large job (second password, slot, charge info, restore). Not started. |
| `EndWaitGameWorldJob::*`, `GiveupWaitGameWorldJob::*`, `LeaveGameWorldJob::*` | 12 | Jobs. Not started. |
| `EnterGameWorldJob::*`, `LogoutInGameWorldJob::*` | 7 | Jobs. Not started. |
| `HandleLobbyGame_EnterWorldReq`, `LeaveWorldReq`, `LogoutNotify` | 3 | They start the jobs above. |
| `HandleLobbyGame_TryRegisterGuildReq`, `TryRenameGuildReq` | 2 | Not started (DB try calls). |
| `HandleLobbyGame_UpdateAccountDataReq`, `UpdateCharacterDataReq`, `UpdateJumpingCharacterStateReq`, `UpgradeJumpingCharacterStateWithCreationQuotaReq` | 4 | Not started. |
| `HandleLobbyGame_FriendMessageNotify`, `SetAppDataNotify`, `NPPresenceKickReq` | 3 | Not started. `SetAppDataNotify` depends on `enableFriendMessageNotification`. |

Next step: port the 6 jobs first, then the handlers that start them. Use the `GamedPcidReq` route for each handler that calls `Select_index_pcid`.

## 5. New ❓ items

- `GameWorldCluster::enterUser` (0x4dd90) is `LIFT_STUB`.
- `InfoGateChannel::_broadcastable` is read on a `LobbyGateChannel`.
- `TransactionChannel::TSend` (0x7b2b0) is `LIFT_STUB`.
- `CliSessionManager::OnCloseGamedChannel` (0x3cdd0) is a lift stub.
- `CliSession::_infoGateToken`: the NP login job is not lifted.
- The gamed handler flags (`auth`) of the 53 names.
- The `TimeBasedPlaySeasonSchedule` data stays at the constructor values. `RandomStoreInitializationSchedule` stays 0.
- `GameTimeScheduler::Start/Schedule/Unschedule` and the enable flag are not ported.
- No ported job sends a post. The post office route and `LobbyTick` are open.
- The C++ writes `deliveryReason` before `postType`.
- The `ChangeCharacter*Job` and `RenameCharacterJob` jobs are not ported.
- The port has no `LobbyErrorDesc` table. The logs give the number.
- `FinishRenameGuild`: the inlined check tests `renameKey`; `LobbyDB::FinishRenameGuild` (0xa6c60) tests `guildId`.

## 6. New BUG items

- 0x18540 `BoundedList::Init`: a `short` loop index.
- 0x4e310 `WaitQueueList::Remove`: no range check.
- 0x56d40, 0x2f300, 0x88260, 0x64420: the C++ uses a null pool alloc.
- 0x64a20: the log reads fields that are not set.
- 0x8e820: the Fail handler logs "change-character-appearance-ok".
- 0x89d90: the bot score fail log says "update character-data".

## 7. PARITY notes

- The pc-id look-up visits the shards in order. A request can run after a later request.
- The guild DB logs come from the job runner.
- `LobbyJobManager::Start` cannot fail. The "start job fail" branches cannot occur.
- See the module docs for the info gate, hello, service open, game time and post office notes.
