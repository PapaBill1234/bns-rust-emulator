# Style: loadsim

The crate drives fake sessions against a `contract::Service` in one process, with no sockets. It also replays recorded packets.

## Choices

| Choice | Why |
| --- | --- |
| Simulated clock, 1 ms tick. `--realtime` is an option. | 10 simulated seconds of 100 000 sessions run in less than 1 s. The same seed gives the same events, so a test can compare counters. |
| All shards step in lock through an own `Gate` (mutex + condvar). | `std::sync::Barrier` cannot stop when one shard panics. `Gate` has an abort, so a panic gives `Error::ShardPanic` and no hang. |
| One `Service` for each shard thread. The thread makes it. | `Service` is not `Send`. This is the model of `runtime`. |
| `Post` goes through bounded channels. A full channel puts the message in a backlog (`posts_delayed`). | A bounded channel shows back-pressure. A blocking send can deadlock two shards. |
| A message that a shard sends in tick N arrives in tick N+1, sorted by sender. | The order does not depend on thread timing. |
| A packet from a client reaches the service one tick later. | It models the network and keeps the script and the service apart. |
| Latency = time in `Service::handle` for each event, in an own log-bucket histogram (8 buckets for each power of two, error below 12.5 %). | No dependency. A merge of two shards is an add of two arrays. |
| Memory = `VmRSS` of `/proc/self/status` after the run minus before. `n/a` on other systems. | No `unsafe` and no custom allocator. The number includes the client state of the simulator (❓ a real core is less). |
| `Address::AllShards` needs `ServiceSpec::with_broadcast()`. | `Service::Msg` has no `Clone` bound. See the contract request in the report. |
| Jobs run inline. The result arrives one tick later as `Origin::Job`. | The simulator has no worker pool. The order stays fixed. |
| Replay file: JSON lines. Timers are explicit events. | A replay is a pure function of the file. `--bless` writes the file. |
| Exit codes: 0 clean, 1 failures or mismatches, 2 error. | CI can use the command. |

## Patterns to copy

A client is a `ClientScript`. The state of one client is a small `Default` struct.

```rust
impl ClientScript for EchoScript {
    type State = EchoState;
    fn on_open(&self, st: &mut EchoState, cx: &mut ClientCx<'_>) { cx.wake_in(self.interval_ms); }
    fn on_wake(&self, st: &mut EchoState, cx: &mut ClientCx<'_>) { cx.send(ECHO_CMD, |w| w.u32(st.seq).map(|_| ())); }
    fn on_reply(&self, st: &mut EchoState, cx: &mut ClientCx<'_>, cmd: u16, body: &[u8]) { /* check; cx.fail() if wrong */ }
    fn is_ready(&self, st: &EchoState) -> bool { st.replies > 0 }
}
```

A run is one call.

```rust
let spec = ServiceSpec::<Login>::new(LoginConfig::default()).with_broadcast();
let result = sim::run(&spec, LoginScript::default(), NoLinks, &SimConfig::default())?;
let report = Report::new("login", &cfg, &result);
```

A real core needs one variant in `registry::ServiceKind`, one arm in `registry::run` and one in `registry::replay`. A core with outbound links gives a `LinkScript` in place of `NoLinks`.

A replay test reads a file from `replays/`.

```rust
let rec = Recording::parse(include_str!("../replays/login.replay"))?;
let out = replay::<Login>(&LoginConfig::default(), &rec, Level::All, None);
assert!(out.mismatches.is_empty());
```

## Rules

- A script calls `cx.fail()` for each wrong reply. A clean run has `script_failures == 0` and `ready_sessions == sessions`.
- A service keeps its sessions in a `Vec` with the slot as index. A map for each session costs memory and time.
- Timer tokens: the kind is in bits 63..56, as `STYLE.md` says.
- Do not print in the library. `main.rs` writes to a locked stdout.
