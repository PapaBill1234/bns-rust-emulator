# 2016 order (branch `2016`)

Follow the live 167 client. Fix the step where it stops. Packets come from the 167 `Client.exe`.

| Step | Content | State |
| --- | --- | --- |
| 1 | STS login | live OK 2026-12-04 |
| 2 | LobbyGate: Hello (1), ContentsRuleList (106/107) | live OK 2026-12-04 |
| 3 | Lobby login (cmd 6) | **next**: the client stops here |
| 4 | Character list, create, delete, select | open |
| 5 | Enter world | open |
| 6 | In world, one flow at a time | open |

Game data: load the 167 data only when a step needs it.
