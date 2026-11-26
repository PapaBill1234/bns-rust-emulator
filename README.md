# bns-rust-emulator

Private repo. Rust port of the BnS server exes. The logic source is the C++ lift (bns-lift, 2019 build + PDB).

| File | Content |
| --- | --- |
| `ARCHITECTURE.md` | Crates, data flow, shard model, messages, error rules. |
| `STYLE.md` | Code rules, design reasons, port recipe, review checklist. |
| `BENCH.md` | Load simulator results. |
| `docs/handoffs/` | Reports of each Rust step. |

Build and check:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target x86_64-pc-windows-gnu
```

No binaries, PDBs, IDA databases, keys or passwords in this repo. Write `keyhere` for a key.
