# Style: crate `runtime`

This document is the handover for `crates/runtime`. Read `ARCHITECTURE.md` and `STYLE.md` first. An agent with no other context can continue the crate from this text.

## 1. What the crate does

The crate runs one `contract::stack::Stack` on each shard thread. It owns the sockets, the timers, the queues and the job threads. It has no game logic.

```text
 host thread           shard 0 .. N-1 (one thread each)            job threads
 RuntimeHandle --post--> inbox --> Stack::message                  StackJobRunner
      |                  reactor -> accept / received / closed          ^   |
      +--shutdown-->     timers --> Stack::timer, Stack::tick           |   |
                         IoAction::Post --> inbox of the target shard   |   |
                         IoAction::Job  --> job queue ------------------+   |
                         inbox <-- result (Origin::Job) <-------------------+
```

## 2. Modules

| File | Content | Public |
| --- | --- | --- |
| `lib.rs` | `run`, `run_with`, `RunReport`. Makes all parts, starts the threads, joins them. | yes |
| `config.rs` | `RuntimeConfig`, `ListenerConfig`, `LinkConfig`, `JobConfig`, `AcceptMode`, `validate`. | yes |
| `error.rs` | `Error` (one `thiserror` enum). | yes |
| `reactor.rs` | `Reactor`, `Wake`, `Key`, `Readiness`. The I/O backend API. | yes |
| `mio_reactor.rs` | `MioReactor`: epoll on Linux, IOCP on Windows. | yes |
| `shard.rs` | `Shard`: the event loop. All calls to the stack are here. | no |
| `timer.rs` | `TimerWheel`: 6 levels of 64 slots, 1 ms step. | no |
| `queue.rs` | `Router` (inbox, peers, job queue, overflow lists), `WakeCell`, `Inbound`. | no |
| `jobs.rs` | `StackJobRunner`, `NoJobs`, the job thread body. | trait yes |
| `send_queue.rs` | `SendQueue` (one buffer for each socket), `BufPool`. | no |
| `listen.rs` | Binds the listen sockets with `socket2`. | no |
| `handle.rs` | `RuntimeHandle`, `ShutdownHandle`, `PostError`. | yes |
| `metrics.rs` | `ShardMetrics` (atomics), `ShardSnapshot`, `MetricsSnapshot`. | snapshots yes |
| `entropy.rs` | `OsEntropy`: the `contract::Entropy` that each shard gives to the stack. | no |
| `clock.rs`, `hash.rs`, `affinity.rs` | `Millis` clock, `U64Map`, thread pin. | no |
| `tests/runtime.rs` | A test stack over real localhost sockets (18 tests). | - |

## 3. How to start a daemon

```rust
let handle = RuntimeHandle::<MyMsg>::new();
let stop = handle.shutdown_handle();          // give it to the signal thread
let report = runtime::run(
    &config,                                  // RuntimeConfig (serde)
    |info: ShardInfo| MyStack::new(info),     // runs on the shard thread
    |_thread| MyJobRunner::connect(),         // runs on the caller thread; or |_| NoJobs
    &handle,
)?;
```

| Rule | Detail |
| --- | --- |
| `Stack::Msg: Clone` | `Address::AllShards` and `RuntimeHandle::post_all` send one clone to each shard. |
| One handle, one run | A second `run` with a handle that is in use gives `Error::HandleInUse`. |
| Port 0 | `handle.wait_ready(t)` then `handle.listener_addr(id)` gives the real port. |
| Host messages | `handle.post(shard, msg)` arrives as `Stack::message(Origin::Host, msg)`. It waits while the inbox is full. Do not call it from a shard thread. |

## 4. Design choices and why

| Choice | Why |
| --- | --- |
| `run` makes all reactors, queues and listen sockets on the caller thread before a thread starts. | A bind error or a system error stops the start with a clear `Error`. No shard runs half a start. |
| `std::thread::scope` for the shard and job threads. | `make_stack` and `config` are plain borrows. No `Arc` and no `'static` bound for the host. |
| A drop guard in each shard thread calls `Shared::shutdown`. | One shard that stops (error or panic) stops all shards. `run` then gives `Error::ShardPanic`. |
| Edge-triggered readiness and flags (`readable`, `writable`) on each socket. | One register call for each socket. No system call to change the interest. The Windows backend of `mio` only works this way. |
| The shard reads sockets from a ready list with a limit of 4 reads for each socket in one turn. | One busy socket cannot keep the other sockets from their turn. |
| Writes go to the send queue. The shard writes each changed queue one time at the end of the turn. | Many small `Write` actions for one socket become one system call. |
| Each stack call is followed by `after_call()`. It runs the actions. Calls that an action causes (`closed`, `connect_failed`) wait in `callbacks`. | No recursion into the stack. The order is the action order. |
| Two timer wheels: `core_timers` (stack tokens) and `sys_timers` (linger, connect timeout, reconnect). | A runtime timer can never collide with a core token. |
| Linux: one listen socket for each shard with `SO_REUSEPORT`. Other systems: shard 0 accepts and gives the sockets out in turn (`AcceptMode::Handoff`). | The kernel spreads the load on Linux. Windows has no equal option. |
| `TCP_NODELAY` is always on. | The shard sends complete frames. The Nagle delay only adds latency. |
| `socket2` only binds. `mio` does all other socket work. | `SO_REUSEPORT` and the backlog are not in `std`. |
| Config ids are raw `u16`. | The contract id types have no `serde`. See `listener_id()` and `link_id()`. |
| No io_uring backend yet. | The brief permits it only after the `mio` backend is green. The `Reactor` trait is the place for it (see section 9). |

## 5. Rules of the shard loop

One turn (`Shard::run`):

| Step | Function | Limit |
| --- | --- | --- |
| 1 | `reactor.poll(timeout)` | `poll_timeout()` |
| 2 | `on_ready` for each event (sets flags only) | 1024 events |
| 3 | `drain_inbox` | 1024 items |
| 4 | `begin_stop` when the shutdown flag is set | - |
| 5 | `accept_ready` | 256 sockets |
| 6 | `fire_timers` (runtime, then core, then `Stack::tick`) | 4096 each |
| 7 | `read_ready` | 4 reads of 64 KiB for each socket |
| 8 | `flush_dirty` | - |
| 9 | `router.flush_overflow` | - |
| 10 | `publish_metrics` | - |

Back-pressure (ARCHITECTURE section 6):

| Queue | When it is full |
| --- | --- |
| Inbox of another shard, job queue | The item goes to the local overflow list of the sender (`Router`). While this list is not empty, the shard does not read sockets and does not accept (`is_congested()`). It still drains its inbox, so two full shards cannot stop each other. Nothing is lost. The order stays. |
| Send queue of a socket | The shard writes what the socket takes now. If the queue is still above the limit, the socket closes: `Stack::closed(.., SendOverflow)`. |
| Inbox, writer = job thread or host | The writer waits. |

Close rules:

| Event | Result |
| --- | --- |
| `Close { Abort }` | Queue dropped, socket closed, `closed(.., Local)`. |
| `Close { Graceful }` | No more reads. The shard sends the queue, then closes, then `closed(.., Local)`. After `close_linger_ms` the rest is dropped. |
| Peer closed | `closed(.., Remote)`. An error gives `IoError`. |
| Shutdown | `Stack::stop`, listeners closed, each session gets a graceful close with reason `Shutdown`. Time limit: `shutdown_timeout_ms`. |
| `Write` after `Close` | Ignored. |

The stack always gets one `closed` for each session, also for a close that it asked for.

Links:

| State | Next |
| --- | --- |
| `Idle` | `IoAction::Connect` on the home shard starts a connect. Other shards ignore the action. |
| `Connecting` | Success: `Stack::connected` and `Up`. Failure or `connect_timeout_ms`: `Stack::connect_failed`, then `Backoff`. |
| `Up` | Close with `Remote`, `IoError` or `SendOverflow`: `Stack::closed`, then `Backoff`. Close with `Local` or `Shutdown`: `Idle`. |
| `Backoff` | After `reconnect_delay_ms` a new connect starts. A delay of 0 gives `Idle` (the stack must ask again). |

## 6. Patterns to copy

### 6.1 A stack call

Make the `IoCx` with the macro in a block, call the stack, then call `after_call()`. Never call the stack from `apply` or from a function that `apply` calls.

```rust
{
    let mut io = io_cx!(self);
    self.stack.timer(&mut io, token);
}
self.after_call();
```

### 6.2 A stack call that an action causes

Push a `Callback`. `run_actions` calls the stack when the current actions are done.

```rust
self.callbacks.push_back(Callback::Closed { session, reason });
```

### 6.3 Look the socket up again after each stack call

The actions of a call can close the socket, and a new socket can get the same table index.

```rust
match self.conns.get(key) {
    Some(c) if c.session == Some(session) && c.readable => {}
    _ => return,
}
```

### 6.4 Metrics

Add a field to `ShardMetrics`, to `ShardSnapshot`, to `snapshot()` and to `total()`. Count with one line:

```rust
self.count(|m| &m.bytes_in, n);
```

### 6.5 A new runtime timer

Add a kind constant (bits 63..56), set it on `sys_timers`, and handle it in `sys_timer`.

```rust
const SYS_RECONNECT: u64 = 3 << 56;
self.sys_timers.set(sys_token(SYS_RECONNECT, index), self.now + delay);
```

### 6.6 No panic, no index

Peer data and stack data can be wrong. Use `get`, `let .. else` and `try_from`. A wrong value from the stack gets a `tracing::error!` and is dropped.

```rust
let Some(conn) = self.conns.get_mut(key) else {
    return;
};
```

### 6.7 `unsafe`

Only `affinity.rs` has `unsafe` (two system calls). Each block has a `// SAFETY:` comment. Do not add `unsafe` to the loop.

### 6.8 An integration test

`tests/runtime.rs` has `Rt` (a runtime on its own thread), `Msg` (commands for the test stack) and `Ev` (what the stack saw). Add a `Msg` variant for a new action and an `Ev` variant for a new call.

```rust
let mut rt = Rt::start(config(2));          // 2 shards, port 0
let mut client = rt.client();
let (_shard, session) = rt.accepted();
rt.post(0, Msg::SendAndClose { bytes: 10, mode: CloseMode::Graceful });
assert_eq!(rt.closed(), (session, CloseReason::Local));
```

## 7. Memory on the hot path

| Item | Rule |
| --- | --- |
| Read buffer | One 64 KiB buffer for each shard. `Stack::received` borrows it. |
| `IoOutbox` | One for each shard. `run_actions` takes it, applies it, clears it and puts it back. |
| Send queue | One `Vec<u8>` for each socket that has bytes to send. An empty queue gives its buffer to `BufPool` (max 256 buffers of max 64 KiB). |
| Timers | Slab entries with intrusive lists. No allocation for a set, a move or a cancel after the warm-up. |
| Lists (`read_list`, `dirty_list`, `events`, `callbacks`) | They keep their memory between turns. |

## 8. Checks

```sh
export CARGO_BUILD_JOBS=2
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target x86_64-pc-windows-gnu
```

## 9. Work that is left

| Item | Note |
| --- | --- |
| io_uring backend | Add `uring_reactor.rs` behind the feature `io-uring` and use `run_with::<UringReactor, ..>`. The `Reactor` trait is a readiness API, so a completion backend needs its own buffers inside the reactor. |
| Windows run | The Windows target compiles. No test ran on Windows. |
| Idle time limit | `CloseReason::Idle` and `BadFrame` are for the stack. The runtime never gives them. |
| Load test | No test with 100 000 sockets ran. |
| Listener on a subset of shards | Each shard accepts for each listener. |

## 10. Open questions

| Mark | Question |
| --- | --- |
| ❓ | `IoAction::Connect` on a shard that is not the home shard of the link is ignored. Must it go to the home shard? |
| ❓ | A link that closes with `Remote` or `IoError` connects again after `reconnect_delay_ms` without a new `Connect` action. Does the stack want this? |
| ❓ | The stack gets `closed(.., Local)` for a close that it asked for. Does `stack` expect this call? |
| ❓ | The runtime gives `OsEntropy` to each stack. A replay needs a fixed source. Must `run` take an entropy factory? |
