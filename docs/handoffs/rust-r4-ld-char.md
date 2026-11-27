# Rust R-4: card ld-char

Branch: `int/r4-ld-char`. Start head: `0daa9c6`. Scope: `r4-scope/ld-char.tsv` (166 LobbyDaemon symbols).

## 1. Result

All 166 scope symbols have a status. `coverage.py --todo LobbyDaemon` lists no scope symbol.

| Status | Before | After |
| --- | --- | --- |
| ported | 0 | 162 |
| replaced | 0 | 1 |
| folded | 0 | 3 |
| dropped | 0 | 0 |
| left | 166 | 0 |

Overrides (`tools/coverage/overrides/r4-ld-char.tsv`):

| Symbol | Status | Reason |
| --- | --- | --- |
| `CancelWaitCharacterDeletionJob::_vtbl` | folded | The Rust struct has no vtable. |
| `RecoverPcJob::_vtbl` | folded | The Rust struct has no vtable. |
| `DeleteCharacterJob::_vtbl` | folded | The Rust struct has no vtable. |
| `BannedWordFilterLoader::CreateFileBuffer` | replaced | The host uses `std::fs::read`. A core does no file I/O (R5). |

## 2. Gates

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -q -- -D warnings` | ok |
| `cargo test --workspace -q` | ok, 1472 passed, 0 failed |
| `cargo check --workspace -q --target x86_64-pc-windows-gnu` | ok |

`core-lobbydaemon` has 423 tests.

## 3. Modules

| Module | Content |
| --- | --- |
| `lobby_locale.rs`, `rule_set.rs` | LobbyLocale, IsVietnamese, RuleSet::CheckName |
| `lobby_db.rs`, `lobby_db_call.rs` | 50 LobbyDB procs: a `LobbyStore` method, a `LobbyDbCall` variant and a `LobbyDb` fn for each |
| `character_ops.rs` | Character rules and `Character::ErrCode`, with one test for each fail code |
| `create_character_job.rs` | CreateCharacterJob |
| `delete_character_job.rs` | DeleteCharacterJob, with the second password and goods count steps |
| `cancel_wait_character_deletion_job.rs` | CancelWaitCharacterDeletionJob |
| `recover_pc_job.rs` | RecoverPcJob |
| `extend_jumping_character_creation_quota_job.rs` | ExtendJumpingCharacterCreationQuotaJob and its gate handler |
| `lobby_service.rs` | LobbyService and all its services (AddSlot, CharacterCosmesis, RenameCharacter, RenameUser, ChangeCharacterSex, ChangeCharacterRace, ExtendJumpingCharacterCreationQuota) |
| `grade_service.rs` | GradeService, Grade::FetchGame |
| `fsd_showcase_record.rs` | DecomposeShowcaseFsd |
| `membership_mileage.rs` | Section::Intersect |
| `np_register_service.rs` | Handle_SrvGate_RegisterService |
| `character_seam.rs` | Stand-ins for the links of other cards, and `CharacterConfig` |

## 4. Symbols left

None.

## 5. Notes for the lead

1. `CharacterConfig` (`character_seam.rs`) holds the config keys that `Config` does not have. `Config` cannot get new fields, because host-headless builds `Config` with a struct literal. Move these keys into `Config` when host-headless reads them.
2. The C++ gate request handlers (`HandleLobbyLobbyGate_CreateCharacterReq` and the others) are `LIFT_STUB`. Only tests reach the jobs. They use R16 `dead_code`.
3. `HandleLobbyLobbyGate_ExtendJumpingCharacterCreationQuotaWithAccountInventoryItemReq` is ported but not connected. To connect it, add a `GateRequest` variant, a decode arm and a handle arm. Card ld-session owns that dispatch.
4. `character_seam.rs` has `// LIFT:` stand-ins for links that other cards own:
   - ld-session: NP second password, `AccountInventoryChannel` (warehouse sends and goods count), `NpGameServiceChannel`, `filter_banned_word`.
   - ld-world: `GameWorld`, `GamedChannel` and the Extend Ok and Fail sends. `GamedChannel::SendExtendJumpingCharacterCreationQuotaWithAccountInventoryItemOk` and `...Fail` are still todo in coverage. They are not in this card's scope.
   When a card merges, replace the stand-in with the port.
5. Edits to shared files:
   - `lib.rs`: the `pub mod` lines.
   - `cli_session.rs`: LobbyError values 9, 13 and 14, the `ContentBan` struct, and the CliSession fields `reserved_creation_count`, `external_account_key`, `service_entries` and `bans`.
   - `lobby_job.rs`: the new `TaskParam` and `CliSessionJobKind` variants.
   - `tests.rs`: the helpers are now `pub(crate)`.
   - `proto/src/lobby_lobby_gate.rs`: the `LobbyLobbyGateServiceEntry` and `LobbyLobbyGateServiceEntryTarget` records.
   - `core-lobbydaemon/Cargo.toml`: `shared.workspace = true`, which adds 1 line to `Cargo.lock`.
6. PARITY: each LobbyDB call has two halves (R6). The C++ blocks on the call.

## 6. New `// ❓` items

| Place | Item |
| --- | --- |
| `lobby_db.rs` (16), `lobby_db_call.rs` (16) | The new service LobbyDB procs are `LIFT_STUB`. The `usp_*` names, the parameter checks and the log text are guesses. |
| `lobby_db_call.rs:423` | The C++ signature has an `int` after the name that the body does not read. |
| `character_seam.rs:86, 88` | The defaults of `enable_numeric_for_character_name` and `force_sentence_case_for_character_name` are guesses. |
| `character_seam.rs:96, 99, 102` | The defaults of `enable_second_password`, `use_account_inventory` and `wait_character_deletion` are guesses. |
| `character_seam.rs:736` | The C++ lift has only stubs for the `query_lobby_service` overrides. |
| `character_ops.rs:117` | A name of more than 32 units stops the C++ `wcscpy_s`. |
| `create_character_job.rs:37` | The service type value 1 has no PDB name. |
| `delete_character_job.rs:1396` | The gamed reasons 28 to 32 have no PDB name. |
| `delete_character_job.rs:1841` | The reason 9 branch is not reachable while `query_lobby_service` is a stand-in. |
| `recover_pc_job.rs:550` | The gamed reason 35 has no PDB name. |
| `lobby_service.rs:408` | The C++ lift has no caller of `CharacterCosmesisService::Setup` (0x6c4a0). |
| `lobby_service.rs:987` | Fetch of AddSlot, CharacterCosmesis and RenameCharacter is a stub in the C++. |
| `lobby_locale.rs:796` | The MSVC CRT case table and the Unicode case data can differ for rare letters. |

## 7. New `// BUG:` items

| Place | Address | Item | Status |
| --- | --- | --- | --- |
| `character_ops.rs:239` | 0x31c00 | The log format has no separator before `pcid`. | kept |
| `character_ops.rs:449` | 0x32490 | The log has the typo "paramter". | kept |
| `fsd_showcase_record.rs:226` | 0x2e0b0 | An appearance index above 91 reads no value. | kept |
| `lobby_locale.rs:1165` | 0x585d0 | The set has 0xaea7, not 0x1ea7. | kept |
| `lobby_db_call.rs:227` | 0xa24c0 | The bind fail log has the wrong text. | kept |
| `lobby_db_call.rs:390` | 0xa58b0 | The `execute fail` log gives a pointer to `%d`. | fixed in the log |
| `grade_service.rs:251` | 0x53800 | A duplicate grade key leaks the new `Grade`. | fixed |
| `delete_character_job.rs:551` | 0x46760 | The C++ reads a null param. | fixed |
| `lobby_service.rs:603` | 0x6fe20 | Sex `Start` accepts an empty appearance. | fixed |
| `lobby_service.rs:803` | 0x70b10 | Race `Start` accepts an empty appearance. | fixed |
| `lobby_service.rs:561, 761` | 0x6fb60, 0x70850 | Sex and Race `Setup` copy the base record when the derived record is absent. | no Rust form |
