# Rust coverage of the C++ lift

Anchor: bns-lift `69967df`. Made by `tools/coverage/coverage.py --write`. Do not edit.

| Exe | C++ symbols | ported | replaced | override | todo (MATCH) | todo (DIFF) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CacheGate | 491 | 95 | 328 | 0 | 66 | 2 |
| SmartCouponDaemon | 668 | 192 | 352 | 0 | 120 | 4 |
| PostOfficeDaemon | 758 | 154 | 352 | 0 | 241 | 11 |
| LobbyGate | 738 | 184 | 402 | 0 | 137 | 15 |
| LobbyDaemon | 1324 | 173 | 362 | 0 | 570 | 219 |

Status: `ported` = a Rust `PDB:` line names the symbol. `replaced` = a rule in `tools/coverage/rules.tsv` (the modern runtime replaces it). Other values come from `tools/coverage/overrides/*.tsv`. `todo` = not ported yet.
