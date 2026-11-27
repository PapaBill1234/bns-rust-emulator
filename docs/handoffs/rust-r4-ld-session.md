# Rust R-4: card ld-session

Branch: `int/r4-ld-session`. Start head: `0daa9c6`. Code head: `81c39ba` (the gates ran on it). Scope: `r4-scope/ld-session.tsv` (366 LobbyDaemon symbols). Main merged: `0ed2618` (ld-char) and `6afd939`. Main `6891cff` is docs only and is not merged.

## 1. Result

All 366 scope symbols have a status. `coverage.py --todo LobbyDaemon` lists no scope symbol. 45 scope symbols are `EXCLUDED` in the coverage index. They are in the counts with their result.

| Status | Before | After |
| --- | --- | --- |
| ported | 0 | 321 |
| replaced | 0 | 20 |
| folded | 0 | 10 |
| dropped | 0 | 15 |
| left | 366 | 0 |

The overrides are in `tools/coverage/overrides/r4-ld-session.tsv` (51 lines, with the reason for each line).

## 2. Gates

The gates ran on bns-ded with `r4-scope/gate-ded.sh` (cargo +1.99.1).

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -q -- -D warnings` | ok |
| `cargo test --workspace -q` | ok, 1910 passed, 0 failed |
| `cargo check --workspace -q --target x86_64-pc-windows-gnu` | ok |

## 3. Modules

| Group | Modules (`crates/core-lobbydaemon/src/`) |
| --- | --- |
| Login | `init_cli_session_wnp_token_job.rs`, `start_cli_session_wnp_token_job.rs`, `start_cli_session_wlobby_token_job.rs`, `second_password_*_job.rs`, `cli_session_ext.rs`, `cli_session_service.rs`, `lobby_gate_channel_send.rs` |
| NP | `np_service_channel.rs`, `np_lobby_message_handler.rs`, `np_lobby_charge_handler.rs`, `lobby_daemon_np.rs`, `transaction_channel.rs` |
| Account inventory | `account_inventory.rs`, `account_inventory_channel.rs`, `account_inventory_lobby_packet_handler.rs`, `get_goods_count_job.rs`, `list_goods_job.rs`, `take_goods_job.rs`, `get_lobby_service_item_job.rs`, `list_lobby_service_item_job.rs`, `service_items.rs` |
| Charge | `cli_session_charge.rs`, `get_charge_info_job.rs`, `start_charge_job.rs`, `stop_charge_job.rs`, `abandon_charge_job.rs`, `gamed_channel_stub.rs` |
| Daemon and misc | `lobby_daemon_start.rs`, `manage_channel.rs`, `bl_daemon_info.rs`, `cool_down.rs`, `mileage.rs`, `banned_word.rs`, `auction_escrow.rs` |
| Tests | `tests_login.rs`, `tests_np.rs`, `tests_account_inventory.rs`, `tests_charge.rs`, `tests_manage.rs`, `tests_misc.rs`, `tests_session.rs` |

Other crates:

- `proto`: `account_inventory_lobby.rs`, `lobby_manage.rs` (with `ids.rs` from `tools/gen_ids.py`).
- `host-headless`: `config/lobbydaemon_check.rs` (`LobbyConfig::Check`, 0x98980), and the new config keys in `bin/lobbydaemon.rs`. The host has no STS codec, so `np` is `None` (the NP channel stays off).

Lead requests (done):

1. `GateRequest::ExtendJumpingCharacterCreationQuotaWithAccountInventoryItem` (cmd 100) has its decode arm and handle arm (`lobby_lobby_gate_packet_handler.rs`), with 3 tests in `tests_session.rs`.
2. `character_seam.rs`: the NP second password, `AccountInventoryChannel` and `NpGameServiceChannel` stand-ins are now the ports (`NpLink`, `AccountInventoryLink`).

## 4. Symbols left

None in the scope.

Stand-ins that stay in `character_seam.rs`:

| Stand-in | Why |
| --- | --- |
| `GameWorld`, `GameWorldRegistry`, `GamedChannel`, `GamedChannelManager` | Card ld-world owns them. |
| `TencentUic` | `TencentUIC` is dropped (Tencent TSS SDK, China only). The stand-in denies each name. |
| `BannedWordFilter`, `filter_banned_word` | The port is `banned_word::filter_banned_word`. `LobbyDaemon::initialize` (0x9b300) does not load `BannedWordFilterLib` yet. `BannedWordFilterLib` has no `PartialEq`, and `CharacterSeam` derives it. The swap is open. |

## 5. Notes for the lead

1. `JobCx` and `Env` have two new fields: `np: NpLink` and `acciv: AccountInventoryLink`. Production uses `AccountInventoryLink::new(&mut self.acciv, self.config.use_account_inventory, self.shard.id)`. Tests use `AccountInventoryLink::None`.
2. `LobbyDaemon::on_start` returns `bool`. A fail pushes `Action::Shutdown`. `on_start_account_inventory` returns `false` and pushes no `Shutdown`.
3. `TaskParam` is not `Copy`. Use `param.clone()` when more than one state reads the param.
4. After a merge, the shared target can keep stale crates. On bns-ded this does not apply.
5. Extra worktrees for the lead to remove: `r4-ld-session-ai`, `r4-ld-session-misc`, `r4-ld-session-charge`, `r4-ld-session-onchar`.
6. Do not forget: the lead deletes `/data/cargo-target/bns-rust-emulator/wt-r4-ld-session` at merge.

## 6. New `// ❓` items

| Area | Item |
| --- | --- |
| Login | Wlobby "list all grades": the transaction holds task 75, but `work` expires task 77. |
| Login | `GradeService` `SetGradeLevel` and `SetGradeList` are not called. The form for `enableGrade == true` is open. |
| Login | `InitCliSessionWnpTokenJob` init and the Wnp `loginAccount` are stubs in the lift. |
| Login | `HandleLobbyLobbyGate_Init` and `StartSessionWithNPTokenReq` are `LIFT_STUB`. |
| Login | `WideCharToMultiByte(CP_ACP, .., 64)`: the host code page is not known. |
| Login | `LobbyGatePresence` and `AnonymousLobbyGatePresence` builders are `LIFT_STUB`. |
| Login | The `TryEnterGameWorldJob` start (task 13) belongs to the game world part. |
| Misc | `Network::GetAddress` is in BloodLib and is not lifted. |
| Misc | The `PipeConsole` state reader is in BloodLib. |
| Misc | The C++ reads the peer address from the socket. `Event::Connected` does not have it. |
| Misc | `HandleLobbyManage_AnnounceNotify` (0x589b0), `HandleLobbyManage_KickReq` (0x58b00) and the manage handlers start jobs that are not lifted. |
| Config | `ContentsRuleConfig` is not loaded. `_useBotPriorityQueue` keeps false. |
| onStart | Game-time scheduler (`_gameTimeSchedule` omitted), `setupNpScheduleInfo` (0x9f130), `ContentsRuleConfig`, post office (ld-world), world reporter, deletion scheduler, mileage batch retry, stats and perfmon. |
| Charge | `GradeService::ApplyChangedGrade` (0x539d0) is `LIFT_STUB`. The stand-in gives no error. |
| Charge | `TencentNetBar::onSet` (0x63350) and `onUnset` have no body. |
| Charge | ReserveStopPlay: the C++ timer (`_stopPlayGameWorldTimeout`) is not ported. |
| Charge | The pc-cafe mileage start and stop messages are not sent (no `Mileage` objects). |
| Charge | `responseChargeAbandon` (0x5690), `expireChargeAbandon` (0x5b10) and `responseChargeGetInfo` (0x50c30) are `LIFT_STUB`. |
| Charge | `gamed_channel_stub.rs` keeps each gamed send as a value. The packets go to `proto` with ld-world. |
| Onchar | `_StsMsgResponseListUserBans` has no NP body. The caller of `fetchContentBans` (0x36df0) is not in the lift. |
| Onchar | The `IsServiceTarget(Character*)` overrides (0x6c760, 0x6e170) are stubs. They give false. |
| NP | 0x43260: the lift gives `_acb._id`, but `TryEnterGameWorldJob` gives `_acb._userid`. |
| Account inventory | `AccountInventorySessionHandler::OnConnect` (0x8080) is a stub. The port sends version 0. `OnClose` (0x81b0) is a stub. |
| Account inventory | `TransactionChannel::TSend` (0x7b2b0) is `LIFT_STUB`. The port adds first, and a send fail removes the transaction. |
| Account inventory | The port has no `LobbyErrorDesc` table. The log gives the number. |
| Account inventory | `NotifyGoodsInventoryChangedAlongPresence` (0x392c0) is a stub. |
| Account inventory | A failed read of the fragment repeat count gives 0. |
| Account inventory | The `ConcatenatePacket` log text is not known. |
| Account inventory | `AccountInventory.cpp` is a stub. The field order is the one that LobbyGate reads. |
| Create character | The literal 9 has no PDB name. It is probably the packet version. |

## 7. `// BUG:` items

| Address | Item | Kept or fixed |
| --- | --- | --- |
| 0x50d0, 0x35e20, 0x77dc0, 0xd1110, 0xd1230 | `wcscpy_s(_chargeKey, 65, ..)` stops the process for a key of more than 64 characters. | fixed |
| 0x54a0, 0x43260, 0x75a60, 0x78290 | No null test of `_gameServChannel`. | fixed |
| 0x41090 | The loaded entry is not freed when the id is in the table. | fixed |
| 0x587d0 | No null test of the new channel before `SetSession`. | fixed |
| 0x381c0 | A showcase of more than 512 bytes goes to the database, but `SetShowcase` refuses it. | kept |
| 0x7810 | The finish request has result 0. | kept |
| 0x88b0, 0x8ad0, 0xb0c0 | The log text has "acocunt". | kept |
| 0x8ad0 | The log text says "ok fail". | kept |
| 0xa160 | The fail texts say "item fail". | kept |
| 0x9c60, 0xb510 | The head and tail reads are not checked. | kept |
| 0xb510 | The log text names the wrong handler. | kept |
| NP decode | An empty payload is not checked (tid 0, no job takes it). | kept |

## 8. PARITY items

- The host opens the ports. The account inventory start uses a 5000 ms timer, not a wait.
- Account inventory: the remote send gives true; handlers run at once; the remote `TRecv` comes early; the init logs the gate wid.
- `AccountInventoryLink::is_connected` and `NpLink::is_connected` give true for `Remote`.
- `CharacterConfig::service_items` (0x9b300): an `Add` fail gives `None`.
- NP task 57 for charge.
- The `_done` halves of the onchar jobs look up the character again (R6).
- LIFT: a message with no body reads as the zero struct. `start_job_with_param` is used only by tests.
- Not tested: the `GetChargeInfoJob` send fail.
