# Style: host-headless

The crate is the headless host of the six exes. It has no network code and no thread code.

## Choices

| Choice | Why |
| --- | --- |
| One TOML file for each exe, with the tables `[host] [limits] [log] [metrics] [daemon]`. | The C++ exes read XML. TOML is easy to read and serde checks it. `[daemon]` holds the C++ keys with the C++ default values. |
| `deny_unknown_fields` on each table. | A wrong key name is an error at start, not a silent default. |
| Each secret in a sample file is the text `keyhere`. | The repo holds no keys. A test reads each sample file and checks this. |
| `launch` is generic over `S: contract::Service` and a `Launcher<S>` trait. | The crate must build before `runtime`, `net` and the cores exist. Step 3 gives the real types. |
| `LaunchPlan<S>` is plain data: names, shard count, listeners, links, limits, `Arc<S::Config>`, `Shutdown`, `MetricsBoard`. | The launcher needs no knowledge of the config file. A test can read the plan. |
| `PlanOnly` launcher and `Placeholder` service. | The six bins run now: they load the config, write the plan to the log and wait for a signal. |
| Logs: `tracing`, text or JSON, stdout or a file with a non-blocking writer. | A shard thread must not block on the disk. |
| Metrics: each shard publishes a `ShardMetrics` copy; `Snapshot::to_prometheus` gives text. No HTTP. | The brief asks for a dump only. A file dump needs no listener. |
| Signals: `ctrlc` sets a `Shutdown` flag. The second signal exits with 130. | The crate forbids `unsafe`. The launcher polls the flag and feeds `Event::Stop`. |
| Windows service: a stub that returns `Error::Unsupported`. | The SCM calls need `unsafe`. They must live in `runtime`. |
| Exit codes: 0 ok, 1 run error, 2 usage or config error. | A script can tell a bad config from a crash. |

## Patterns to copy

A bin is three lines. All logic is in the library.

```rust
type Core = host_headless::placeholder::Placeholder; // LIFT: step 3 changes this line.

fn main() -> ExitCode {
    host_headless::run::<LobbyGate, Core, _>(|_file| Ok(()), PlanOnly)
}
```

A daemon config is one struct with the C++ default values and a `/// PDB:` line.

```rust
/// PDB: `LobbyGateConfig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LobbyGateSection { pub client_port: u16, /* ... */ }
```

A new metric is one line in the `shard_metrics!` macro. The macro makes the field, the name and the help text.

A launcher implements one trait.

```rust
impl<S: Service> Launcher<S> for MyLauncher {
    type Error = MyError;
    fn launch(self, plan: LaunchPlan<S>) -> Result<(), MyError> { /* start shards, wait for plan.shutdown */ }
}
```

## Rules

- Do not print. Use `tracing`. The only stderr text is a config error before the log starts.
- Do not put a default value in a bin. Put it in `config/<exe>.rs`, with its C++ source.
- Mark each value that the PDB or the C++ config did not give with `// ❓`.
