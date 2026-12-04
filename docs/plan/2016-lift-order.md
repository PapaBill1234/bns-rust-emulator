# 2016 lift order (branch `2016`)

Owner order, 2026-12-04: lift in a logical order, directly to Rust. Server logic comes from the 2019 server binaries + PDB. The 167 client gives the wire and data format. No C++ step.
Method: `AGENTS.md`. This file replaces "pick the next function" (the retired v2 engine).

## 1. Rule

A unit is one step on the path of the live 167 client. A unit is done when:

1. The checks in `AGENTS.md` section 2 pass (structure check, branch tests, oracle when built, live client).
2. A test vector holds the packet bytes.
3. Each item has `2019:` and `167:` evidence comments.

Do the units in table order. Do not start a unit before the units in "Needs" are done.

## 2. Two tracks

```
 W0 packet catalogue ──▶ W1 STS ──▶ W2 LobbyGate ──▶ W3 lobby login ──▶ W4 characters ──▶ W5 enter world ──▶ W6 in world
                                                                             ▲                  ▲                  ▲
 G0 datafile container ──▶ G1 table schemas ──────────────────────────────────┴──── G2 tables per W-unit ─────────┘
```

## 3. Wire track (W)

| Unit | Content | Needs | State |
| --- | --- | --- | --- |
| W0 | 167 packet catalogue: every lobby and game opcode, direction, 419 PDB name, field list, 167 parse/send address. One TSV per server in `docs/wire/`. Start from the packet definition tables in the named 167 IDB. | named 167 IDB | open |
| T0 | Tools: structure check script (2019 function vs Rust function: callees, constants, strings, packet ids). Then run the 2019 LobbyDaemon (the PDB build) under Wine and build the packet replay. | – | open |
| W1 | STS login chain (CliGate 6600 → AuthSrv, GameAccount, Slot, GameGate) | – | live OK 2026-12-04 |
| W2 | LobbyGate: Hello (1), ContentsRuleList (106/107) | W0 lobby rows | live OK 2026-12-04 |
| W3 | LobbyDaemon session start. Lift from 2019 LobbyDaemon: `HandleLobbyLobbyGate_HelloReq` 0xc25c0, `InitSessionWithNPTokenReq` 0xc2d90, `StartSessionWithNPTokenReq` 0xc3380, `InitSessionWithLobbyTokenReq` 0xc3890, `StartSessionWithLobbyTokenReq` 0xc3e70, then their callees (token check, account load). All 5 are `LIFT_STUB` in `bns-lift`. | W2, T0 check 1 | **next**: live client stops here (`handler not ported`) |
| W4 | Character list (28), create, delete, select | W3, G2 (create tables) | open |
| W5 | Enter world: GameGate hand-off, GameDaemon zone enter, PC spawn | W4, G2 (zone tables) | open |
| W6 | In world, one flow at a time: move, chat, NPC, inventory, skills, quests | W5, G2 | open |

## 4. Data track (G)

| Unit | Content | Needs | State |
| --- | --- | --- | --- |
| G0 | 167 `datafile.bin` container: header, compression, crypt, file index. Facts: private-project `notes/client-datafiles.md`. | – | open |
| G1 | Table schemas from the 167 client readers (`LoadXmlData` `0x5D4320` and its callees). One Rust record type per table. | G0 | open |
| G2 | Load only the tables that the next W-unit needs. Do not load 2019 data into the 167 schema. | G1 | open |

## 5. Not on this branch

- 2019 content in the 2016 client (later, after W6).
- Server ↔ server packets. They stay as they are on `main`.
