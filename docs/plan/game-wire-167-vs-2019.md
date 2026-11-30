# Game wire: 167 against 2019 (cards gd-4, gd-5 and gd-12)

Card gd-4 adds the game dialect seam. Card gd-5 moves the `Pc` sends and the board gacha fails of `core-gamedaemon` into it. Card gd-12 adds `RetrieveRankingRewardListOk` and `AcquireSkill2Notify`. The code is in `crates/proto/src/game_client.rs`. The handlers are in `crates/core-gamedaemon/src/game_packet_handler.rs`. The model is the LobbyGate seam (`crates/proto/src/client.rs`).

```text
client bytes ─▶ GameClientDialect::decode ─▶ GameClientMsg ─▶ core handler (no wire id)
client bytes ◀─ GameClientDialect::encode ◀─ GameServerMsg ◀─ core handler
```

## Sources

| Column | Source |
| --- | --- |
| 2019 id, 381 id | `bns-server/Docs/Client/RE/neo/commands-2019.tsv` (columns `id_2019`, `id_381`, `id_shift`). The C++ literals in the handlers agree for the S2C ids. |
| 167 id, conf | `bns-client-lift/Docs/Packets/draft/game-commands-167-draft.tsv` (columns `id`, `matched_381_id`, `conf`). |
| Field format | The C++ `Decompose` and `Send` formats of the 2019 handlers (bns-lift `6167992`; gd-5 rows: `313b79a`). |
| Names (gd-5 rows) | The PDB enum `MainCommand` (bns-lift `include/pdb/GameDaemon/types.h`). |

## Rules

1. A `conf` = `high` row is fact.
2. A `conf` = `low` row is a hint. The code uses it and marks it `// ❓ 167 id from draft (conf low)`.
3. Delta check: the `matched_381_id` of the 167 row must be the 2019 id plus the shift of its run (2, 26, 34 or 55). The 167 shift (381 id minus 167 id) must agree with a `conf` = `high` row near it. All rows below pass.
4. A command with no 167 row has no `kr167` path. Decode gives `Unknown`. Encode gives `GameEncodeError::NoPath`.
5. Both dialects use the 2019 field formats. The draft field count agrees for each row.

## Commands

| Name | Direction | 2019 id | 381 id | 167 id | Conf | Field format | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PingReq | C2S | 14 | 16 | 13 | low | `h` (no field read) | Shift 2. Draft field count 0. |
| GodSay | C2S | 48 | 50 | 45 | high | `h` (the command id only) | ❓ The 381 and 167 rows give S2C with 6 fields. The 2019 server has a C2S handler. |
| InitializeSeasonContentsInfoFail | S2C | 105 | 107 | none | - | `hh` | Card gd-5. `Pc::SendInitializeSeasonContentsRecordFail` (constant 2). No 167 row: 381 ids 105 to 107 have no 167 id (167 94 → 95 = 381 104 → 108). No `kr167` path. |
| CreatePartyReq | C2S | 153 | 155 | 137 | low | `h` (no field read) | Shift 2. |
| CreatePartyFail | S2C | 154 | 156 | 138 | low | `hE` | Fail reason 2 (`GAME_FAIL_INTERNAL`). |
| TurnBackFromPortalFail | S2C | 297 | 299 | 280 | low | `hi` | Card gd-5. `Pc::AvailableTurnBack` (fail reasons 1185 and 1186). Shift 2. 167 shift 19, as the high rows 277, 279 and 284. ❓ The 167 field def (`0x11acf80`) is the same as for the two `hE` ranking fails. The C++ format `hi` is ❓ in the lift. |
| SendPetitionChatNotifyReq | C2S | 393 | 395 | 387 | low | `h` (no field read) | Draft field count 1. The handler reads nothing. |
| CheckRoundTripTimeReq | C2S | 412 | 414 | 406 | low | `hqq` | Draft field count 2, size 32. |
| CheckRoundTripTimeOk | S2C | 413 | 415 | 407 | low | `hqq` | The two values of the request. |
| LeaveArenaLobbyOk | S2C | 620 | 646 | 570 | low | `hQ` (`Q` is 1 byte) | Card gd-5. `Pc::ReturnToGameByEnterFail` (constant 3). Shift 26. 167 shift 76, as the high rows 566 and 573. The old Rust name `ReturnToGameFail` and the `u64` field were wrong (PDB enum 0x26C). |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemReq | C2S | 783 | 809 | none | - | `hqqi` | No 167 row. No `kr167` path. |
| ExtendJumpingCharacterCreationQuotaWithWarehouseItemFail | S2C | 785 | 811 | 699 | low | `hEqq` | Shift 26. Fail reason 1886 (❓ no PDB name). Draft field count 3. |
| UpgradeJumpingCharacterStateWithCreationQuotaReq | C2S | 786 | 812 | none | - | `h` (no field read) | No 167 row. No `kr167` path. |
| UpgradeJumpingCharacterStateWithCreationQuotaFail | S2C | 788 | 814 | none | - | `hE` | No 167 row. No `kr167` path. Fail reason 1893 (❓ no PDB name). |
| SaveVitalityReq | C2S | 795 | 821 | 706 | low | `h` (no field read) | Shift 26. Same 167 shift (115) as PickGemCardReq (high). |
| RestoreVitalityReq | C2S | 801 | 827 | 712 | low | `h` (no field read) | Shift 26. Same 167 shift (115) as PickGemCardReq (high). |
| PickGemCardReq | C2S | 807 | 833 | 718 | high | `h` (no field read) | The handler is off. Draft field count 3, size 44. |
| RetrieveGuildRankingInfoFail | S2C | 963 | 997 | none | - | `hE` | Card gd-5. `Pc::SendRetrieveGuildRankingInfoFail`. No 167 row: 381 ids 995 to 997 have no 167 id (167 879 → 880 = 381 994 → 998). No `kr167` path. |
| RetrieveRankingRewardListOk | S2C | 965 | 999 | none | - | `hCciciqq;` | Card gd-12. `Pc::SendRetrieveRankingRewardListOk`. Shift 34. ❓ In `game-commands-167-draft.tsv`, row 881 between 880 and 882 is `❓` with empty `matched_381_id` and empty `conf`. No `kr167` path. |
| RetrieveRankingRewardListFail | S2C | 966 | 1000 | 882 | low | `hE` | Card gd-5. `Pc::SendRetrieveRankingRewardListFail`. Shift 34. 167 shift 118, as the high row 883. |
| TakeRankingRewardFail | S2C | 969 | 1003 | 885 | low | `hE` | Card gd-5. `Pc::SendTakeRankingRewardFail`. Shift 34. 167 shift 118, as the high row 883. |
| RetrieveChallengePartyRankingInfoFail | S2C | 1056 | 1090 | none | - | `hE` | Card gd-5. `Pc::SendRetrieveChallengePartyRankingInfoFail`. No 167 row near 381 id 1090. No `kr167` path. |
| BoardGachaRetrieveSeasonFail | S2C | 1120 | 1154 | none | - | `hE` | Card gd-5. `BoardGachaRetrieveSeasonInfoWSO::SendFail` (constant 2). The draft has no board gacha row. No `kr167` path. |
| BoardGachaSessionCloseFail | S2C | 1130 | 1164 | none | - | `hE` | Card gd-5. `BoardGachaSessionCloseWSO::SendFail` (constant 2). No `kr167` path. |
| BoardGachaBoardInfoFail | S2C | 1132 | 1166 | none | - | `hE` | Card gd-5. `BoardGachaBoardInfoReqWSO::SendFail` (constant 2). No `kr167` path. |
| BoardGachaRetrieveParticipationInfoAllFail | S2C | 1141 | 1175 | none | - | `hE` | Card gd-5. `BoardGachaRetrieveParticipationInfoAllWSO::SendFail` (constant 2). No `kr167` path. |
| AcquireRenewalQuestReq | C2S | 1417 | 1472 | 1118 | high | `h` (no field read) | Shift 55. |
| AcquireRenewalQuestFail | S2C | 1419 | 1474 | 1120 | low | `hE` | Fail reason 2 (`GAME_FAIL_INTERNAL`). |
| AcquireSkill2Notify | S2C | 1426 | 1481 | none | - | `hiccc` | Card gd-12. `SkillContainer::responseAcquire2`. Shift 55. ❓ In `game-commands-167-draft.tsv`, row 1124 between 1123 and 1126 is `❓` with 3 fields and empty `matched_381_id`. No `kr167` path. |
| RegisterCraftFail | S2C | 1462 | 1517 | none | - | `hEi` | Card gd-5. `Pc::SendRegisterCraftFail`. No 167 row: the 167 ids 1164 to 1168 cover the 381 ids 1514 to 1530 (3 rows for 15 ids). No `kr167` path. |
| TakeCraftFail | S2C | 1465 | 1520 | none | - | `hEq` | Card gd-5. `Pc::SendTakeCraftFail`. No 167 row. No `kr167` path. |
| AbortCraftFail | S2C | 1468 | 1523 | none | - | `hEq` | Card gd-5. `Pc::SendAbortCraftFail` (constant 3). No 167 row. No `kr167` path. |
| JoinCraftUnionFail | S2C | 1471 | 1526 | none | - | `hEc` | Card gd-5. `Pc::SendJoinCraftUnionFail`. No 167 row. No `kr167` path. |
| LeaveCraftUnionFail | S2C | 1474 | 1529 | none | - | `hEc` | Card gd-5. `Pc::SendLeaveCraftUnionFail`. No 167 row. No `kr167` path. |

## 167 gap near 811

The 167 shift (381 id minus 167 id) is 112 for the ExtendJumping fail (811 → 699). It is 115 for SaveVitalityReq, RestoreVitalityReq and PickGemCardReq (high). Three 381 ids between 811 and 821 have no 167 id. The three Upgrade commands (812, 813, 814) have no 167 row. This agrees with the gap.

## Not in the seam yet

- `Pc::FetchCraftUnionList` (`pc_state.rs`) writes a repeat block of a client packet body. It has no wire id. Its C++ caller (the packet) is not lifted. ❓ The 167 layout of the block is not known.
- `ClientSessionHandler::OnConnect` reads and sends no command. It is in `session_handler.rs`.
- `core-gamedaemon` has no other client send with a wire id (card gd-5 check: `grep` for `PcClientMsg`, `Writer::new`, `push_bypass_frame` and 2019 ids). The peer hello (`PEER_HELLO_CMD`, `session_handler.rs`) goes to a daemon, not to the client.
