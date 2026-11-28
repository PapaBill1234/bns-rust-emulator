# R-4 wire-1: config wiring

Branch `int/r4-wire-1` from main `4ba03b6`. Head: the commit that adds this file (parent `61d5897`).

## Items

| # | Item | State | Commit |
| --- | --- | --- | --- |
| 1 | CharacterConfig keys and seam copies into the LobbyDaemon `Config` | done | `08ccf27` |
| 2 | LobbyDaemon loads `ContentsRule.lobbyd.config.xml` (shared reader) | done | `665170c` |
| 3 | core-lobbygate uses the shared contents rule reader | done | `e7e2b9c` |
| 4 | LobbyDaemon loads `BnSFilterName.txt` (`BannedWordFilterLib`); `SharedBannedWordFilter` (Arc) | done | `bbe031c` |
| 5 | Config directory default = exe directory (`BloodDaemonMain` 0xa690) | done | `f0f3b2b` |
| 6 | LobbyGate loads `bns.common.config.xml` at start | done | `61d5897` |

## Gate and coverage

- `gate-ded.sh`: `passed: 2222 failed: 0`, `GATES OK` (base 2210).
- `coverage.py`: todo 0+0 for CacheGate, SmartCouponDaemon, PostOfficeDaemon, LobbyGate, LobbyDaemon. No override file.

## Left (not in the card)

| Topic | Note |
| --- | --- |
| LobbyDaemon `BnsCommonConfig` | Step 1 of `LobbyDaemon::initialize`. Not loaded (`// LIFT:` in the host). `np_app_id` comes from it. |
| Required keys with no C++ default | `root-path`, `use-info-gate` and others keep the host default. |
| localeset | `support-languages`; `GetLanguageType` has no port. |
| `_enableGameTimeSchedule` | Not wired. |
| `config-path` key | Empty value = current directory. Only the `<exe>.toml` lookup uses the exe directory. |
| `rust-r4-shared.md` row `BloodDaemonMain` | Item 5 closes it. The lead updates that file. |

## Markers

| Kind | Place | Text |
| --- | --- | --- |
| new ❓ | `host-headless/src/config/mod.rs` `required` | XmlReader rule "required row with a default" is in the DLL. |
| new ❓ | `core-lobbydaemon/src/lobby_daemon_start.rs` | `setupNpScheduleInfo` (0x9f130) has no port: warn and go on. |
| removed ❓ | seams, host bot queue, `on_start_after_np`, old lobbygate reader (2) | Settled by items 1-3. |
| new BUG | `host-headless/src/bin/lobbygate.rs` | LobbyGate log text has the "[scd]" tag (0x12e70). |
| new PARITY | `bin/lobbydaemon.rs`, `bin/lobbygate.rs` | No `Sleep(3000)` before a config fail. |
| new PARITY | `bin/lobbydaemon.rs` | Contents rule dump comes before the LobbyConfig dump. |
| new PARITY | `bin/lobbydaemon.rs` | Banned word filter loads before the DB and world setup. |
| removed PARITY | `core-lobbygate/src/lobby_gate.rs` | `bns.common.config.xml` is now loaded. |

## Test changes

- Item 3: full valid contents rule files (`ContentsRuleSpec::default_text`) replace `<config></config>` fixtures. Assertions are the same.
- Item 4: `make_config` (LobbyDaemon host) takes a byte reader. `lobby_stack` writes `BnSFilterName.txt`.
- Item 6: `lobby_stack` writes `bns.common.config.xml` for the LobbyGate.
