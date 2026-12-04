# Branch `2016`: agent guide

Make the Rust server work with the 2016 KR client (build 0.0.167.5864). Keep it simple.

## Rules

| Item | Rule |
| --- | --- |
| Source | The 167 `Client.exe`. It has every packet: id, direction, fields. |
| Names | The 419 PDB names on the 167 IDB through BinDiff (build3 `~/bdtest/c167-named/unpacked_Client.exe.i64`). |
| Server logic | The existing Rust crates. Change them only where the 167 client needs it. |
| Order | Follow the live client. Fix the step where it stops now. Then the next step. |
| Done | The live 167 client gets past the step. One test holds the packet bytes. |
| Comment | `// 167: <address> <name>` on each packet. Mark an unchecked fact with ❓. |
| Gate | `cargo test --workspace` |

The order is in `docs/plan/2016-lift-order.md`.

## Plugin skills (`.claude/skills/`)

Source: [lemiur/Game-Decompilation-Skill-For-Claude](https://github.com/lemiur/Game-Decompilation-Skill-For-Claude) @104a9bf, CC BY 4.0 (`.claude/skills/LICENSE-gdskill`). They are written for byte-matching C/C++. Use only `orchestrator` (one step at a time, in order) and `decomp-code-rules` (readable names).
