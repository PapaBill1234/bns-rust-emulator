# Rust coverage of the C++ lift

Anchor: bns-lift `69967df`. Made by `tools/coverage/coverage.py --write`. Do not edit.

| Exe | C++ symbols | ported | replaced | override | todo (MATCH) | todo (DIFF) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CacheGate | 491 | 112 | 338 | 2 | 38 | 1 |
| SmartCouponDaemon | 668 | 202 | 368 | 7 | 87 | 4 |
| PostOfficeDaemon | 758 | 154 | 352 | 0 | 241 | 11 |
| LobbyGate | 738 | 202 | 424 | 21 | 84 | 7 |
| LobbyDaemon | 1324 | 174 | 362 | 0 | 569 | 219 |

Status: `ported` = a Rust `PDB:` line names the symbol. `replaced` = a rule in `tools/coverage/rules.tsv` (the modern runtime replaces it). Other values come from `tools/coverage/overrides/*.tsv`. `todo` = not ported yet.
