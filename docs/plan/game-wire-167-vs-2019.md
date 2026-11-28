# Game wire: 167 against 2019 (card gd-4 seam)

Card gd-4 adds the game dialect seam. The code is in `crates/proto/src/game_client.rs`. The handlers are in `crates/core-gamedaemon/src/game_packet_handler.rs`. The model is the LobbyGate seam (`crates/proto/src/client.rs`).

```text
client bytes ─▶ GameClientDialect::decode ─▶ GameClientMsg ─▶ core handler (no wire id)
client bytes ◀─ GameClientDialect::encode ◀─ GameServerMsg ◀─ core handler
```

## Sources

| Column | Source |
| --- | --- |
| 2019 id, 381 id | `bns-server/Docs/Client/RE/neo/commands-2019.tsv` (columns `id_2019`, `id_381`, `id_shift`). The C++ literals in the handlers agree for the S2C ids. |
| 167 id, conf | `bns-client-lift/Docs/Packets/draft/game-commands-167-draft.tsv` (columns `id`, `matched_381_id`, `conf`). |
| Field format | The C++ `Decompose` and `Send` formats of the 2019 handlers (bns-lift `6167992`). |

## Rules

1. A `conf` = `high` row is fact.
2. A `conf` = `low` row is a hint. The code uses it and marks it `// ❓ 167 id from draft (conf low)`.
3. Delta check: the `matched_381_id` of the 167 row must be the 2019 id plus the shift of its run (2, 26 or 55). All rows below pass.
4. A command with no 167 row has no `kr167` path. Decode gives `Unknown`. Encode gives `GameEncodeError::NoPath`.
5. Both dialects use the 2019 field formats. The draft field count agrees for each row.

## Commands

| Name | Direction | 2019 id | 381 id | 167 id | Conf | Field format | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PingReq | C2S | 14 | 16 | 13 | low | `h` (no field read) | Shift 2. Draft field count 0. |
| GodSay | C2S | 48 | 50 | 45 | high | `h` (the command id only) | ❓ The 381 and 167 rows give S2C with 6 fields. The 2019 server has a C2S handler. |
| CreatePartyReq | C2S | 153 | 155 | 137 | low | `h` (no field read) | Shift 2. |
| CreatePartyFail | S2C | 154 | 156 | 138 | low | `hE` | Fail reason 2 (`GAME_FAIL_INTERNAL`). |
| SendPetitionChatNotifyReq | C2S | 393 | 395 | 387 | low | `h` (no field read) | Draft field count 1. The handler reads nothing. |
| CheckRoundTripTimeReq | C2S | 412 | 414 | 406 | low | `hqq` | Draft field count 2, size 32. |
| CheckRoundTripTimeOk | S2C | 413 | 415 | 407 | low | `hqq` | The two values of the request. |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq | C2S | 783 | 809 | none | - | `hqqi` | No 167 row. No `kr167` path. |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail | S2C | 785 | 811 | 699 | low | `hEqq` | Shift 26. Fail reason 1886 (❓ no PDB name). Draft field count 3. |
| UpgradeJumpingCharacterStateWithCreationQuotaReq | C2S | 786 | 812 | none | - | `h` (no field read) | No 167 row. No `kr167` path. |
| UpgradeJumpingCharacterStateWithCreationQuotaFail | S2C | 788 | 814 | none | - | `hE` | No 167 row. No `kr167` path. Fail reason 1893 (❓ no PDB name). |
| SaveVitalityReq | C2S | 795 | 821 | 706 | low | `h` (no field read) | Shift 26. Same 167 shift (115) as PickGemCardReq (high). |
| RestoreVitalityReq | C2S | 801 | 827 | 712 | low | `h` (no field read) | Shift 26. Same 167 shift (115) as PickGemCardReq (high). |
| PickGemCardReq | C2S | 807 | 833 | 718 | high | `h` (no field read) | The handler is off. Draft field count 3, size 44. |
| AcquireRenewalQuestReq | C2S | 1417 | 1472 | 1118 | high | `h` (no field read) | Shift 55. |
| AcquireRenewalQuestFail | S2C | 1419 | 1474 | 1120 | low | `hE` | Fail reason 2 (`GAME_FAIL_INTERNAL`). |

## 167 gap near 811

The 167 shift (381 id minus 167 id) is 112 for the ExtendJumping fail (811 → 699). It is 115 for SaveVitalityReq, RestoreVitalityReq and PickGemCardReq (high). Three 381 ids between 811 and 821 have no 167 id. The three Upgrade commands (812, 813, 814) have no 167 row. This agrees with the gap.

## Not in the seam yet

- The `PcClientMsg` sends of `core-gamedaemon` (`pc_state.rs`) are not in the game dialect. This includes the four BoardGacha fails of card gd-4 (2019 ids 1120, 1130, 1132, 1141).
- `ClientSessionHandler::OnConnect` reads and sends no command. It is in `session_handler.rs`.
