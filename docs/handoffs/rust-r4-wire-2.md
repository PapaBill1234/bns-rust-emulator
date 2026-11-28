# R-4 wire-2: LobbyDaemon config and start wiring

Branch `int/r4-wire-2` from main `9169a06`. Oracle: bns-lift `f0f057a`. Head: the commit that adds this file (parent `1fbadf8`).

## Items

| # | Item | State | Commit |
| --- | --- | --- | --- |
| 1 | LobbyDaemon loads `bns.common.config.xml` at step 1 of `LobbyDaemon::initialize`. `np_app_id` and `np_client_app_id` come from it. A bad file fails the start (C++ logs). | done | `9e34d24` |
| 2 | `support-languages`: `LobbyLocaleSet::initialize`, `LobbyLocale::GetLanguageType`, `LanguageTypeStr`. The seams copy the set. | done | `567841b` |
| 3 | `enable-game-time-schedule` in the core `Config`. `GameTimeScheduler` `Start` (each shard, in `on_start`), `Schedule`, `Unschedule`, `IDEV612_TimeTable::Initialize`, `CliSession::setScheduledEndTime` / `releaseScheduledEndTime` (logout). | done | `1b12189` |
| 4 | `setupNpScheduleInfo` (0x9f130) | left: still `LIFT_STUB` at `f0f057a`. The warning and the ❓ in `lobby_daemon_start.rs` stay. | `5772b5f` (message only) |
| 5 | Post office route | done: no lifted C++ code calls `SendRegisterPostReq`, so no job sends a post. `send_register_post_req` now takes the C++ values by name and writes `deliveryReason` before `postType`. The test shows the bytes. | `5772b5f` |
| 6 | Empty `config-path` | done: the lift does not say "exe directory". `_wmakepath_s` with an empty directory gives the current directory. The Rust join does the same. New test. | `1fbadf8` |

## Gate and coverage

- `gate-ded.sh`: `passed: 2250 failed: 0`, `GATES OK` (base 2225).
- `coverage.py --lift <bns-lift>`: todo 0+0 for CacheGate, SmartCouponDaemon, PostOfficeDaemon, LobbyGate, LobbyDaemon. No override file.

## Decisions

| Topic | Decision and reason |
| --- | --- |
| NP game code readers | `StartCliSession*TokenJob` still read `NpConfig::game_code`. The value is the same. The host makes no `NpConfig` yet (no STS codec). |
| Game-time local time | UTC plus `Config::time_zone_bias` (seconds east, as `LobbyDaemon::_timeZoneBias`). The core has no time zone data. |
| Game-time on each shard | Each shard owns its sessions, so each shard makes and starts its own scheduler. A start fail on any shard pushes `Shutdown`. |
| Scheduler for the logout | `WorldLink` carries `&mut Option<GameTimeScheduler>`, so `CliSession::logout` can unschedule. |

## New ❓

- `GameTimeScheduler::schedule` has no caller: `StartCliSessionWnpTokenJob::loginAccount` (0xdb950) is not ported, and `getGameTimeResponse` (0xd8360) is `LIFT_STUB`.
- `SendRegisterPostReq` (0x63cb0): no lifted caller (the `/INCLUDE` pragma).
- `XmlReader_sv64.dll` parses `CFG_DIR`. It is not in the lift.

Removed ❓: `LobbyDaemon::_gameTimeScheduler` always `None`; `GameTimeScheduler::Start` not ported; "the caller must give `deliveryReason` in `head.post_type`".

## New PARITY

- Game-time: no daylight saving change during the run (fixed offset).
- `GameTimeQueue::remove`: the queue keeps cli keys, not node identity. A rare case removes a new node of the same session.
- `load_bns_common` and `load_contents_rule_config` read from `config-path`. The C++ reads from `Daemon::confDir` (exe directory or `--conf`).
- `load_bns_common`: no `Sleep(3000)`. The two dumps come before the `LobbyConfig` dump (the host has none).

## New BUG

None.

## Notes for the lead

- The core test config sets `time_zone_bias: -540` (`tests.rs`). The C++ value is seconds (`-60 * Bias`). -540 looks like minutes. The game-time tests set 0.
- `coverage.py` with no `--lift` looks for `bns-wt/bns-lift`. That path does not exist here. I used `--lift` with the bns-lift path.
