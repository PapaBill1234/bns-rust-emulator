# Rust coverage of the C++ lift

Anchor: bns-lift `8713bdf`. Made by `tools/coverage/coverage.py --write`. Do not edit.

| Exe | C++ symbols | ported | replaced | override | todo (MATCH) | todo (DIFF) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CacheGate | 491 | 119 | 369 | 3 | 0 | 0 |
| SmartCouponDaemon | 668 | 215 | 415 | 38 | 0 | 0 |
| PostOfficeDaemon | 758 | 284 | 429 | 45 | 0 | 0 |
| LobbyGate | 738 | 217 | 471 | 50 | 0 | 0 |
| LobbyDaemon | 1324 | 812 | 462 | 50 | 0 | 0 |
| GameDaemon | 607 | 1 | 83 | 0 | 465 | 58 |

Status: `ported` = a Rust `PDB:` line names the symbol. `replaced` = a rule in `tools/coverage/rules.tsv` (the modern runtime replaces it). Other values come from `tools/coverage/overrides/*.tsv`. `todo` = not ported yet.
