# Style: crate `net`

Read `ARCHITECTURE.md` and `STYLE.md` first. This file gives the choices of `crates/net`, the reasons, and the patterns to copy.

## 1. What the crate does

`Net<S: Service>` wraps one core `S`. It implements `contract::stack::Stack`. It has no sockets and no clock.

```text
runtime ──accept / connected / received / closed / tick──▶ Net ──Event──▶ core
runtime ◀──IoAction (Write, Close, Connect, timers, Post, Job)── Net ◀──Action── core
```

| Module | C++ source | Content |
| --- | --- | --- |
| `network.rs` | `Network.cpp`, `Session.cpp` (receive, send, close paths) | `Net<S>`, the `Stack` impl, the frame split, the action flush |
| `port.rs` | `Port.cpp` | `SessionList`: slab with generations |
| `session.rs` | `Session.h` | `Session`: the data of one open session |
| `idle_watcher.rs` | `IdleWatcher.cpp` | `IdleState::scan`, `IdleWatcher::run` |
| `config.rs` | arguments of `Network::OpenPort`, `Network::SetMaxIdleTime` | `NetConfig`, `ListenerConfig`, `LinkConfig`, `IdleConfig`, C++ constants |
| `error.rs` | log texts of `Session.cpp`, `Port.cpp` | `NetError` |

## 2. Choices and why

| Choice | Why |
| --- | --- |
| One `SessionList` for each shard, not one for each port. | The `SessionId` slot indexes one slab. Each listener keeps only a count (`Port::_sessionCount`). |
| A closed session has no value in its slot. No `CLOSED`, `CLOSING` states. | The runtime owns the socket states. A slot that is `None` cannot be used by mistake. |
| A local close frees the slot at once and gives `Event::Closed` in the same call. | The core has one rule: after `Closed`, the id is dead. The later `Stack::closed` from the runtime is a stale id and `net` drops it. `net` does not depend on a runtime call that can be late or absent. |
| The free slots are a queue (oldest first). | The generation has 16 bits. A queue makes one slot wrap as late as possible. |
| One read buffer and one scratch buffer for each shard. `received` copies the bytes into the read buffer. | `PacketCrypt::decrypt` needs `&mut [u8]`. `Stack::received` gives `&[u8]`. One copy for each read is the price. |
| A session keeps only the rest of an unfinished frame (`Session::recv_buffer`). The empty buffers go to a shard pool (256 at most). | An idle session has no heap block for receive. The steady state does not allocate. |
| `max_frame_size` = 4008 (`SessionRecvBuffer::_buffer`). A rest of this size with no complete frame closes the session. | The C++ buffer cannot hold more. The limit also bounds the memory of each session. |
| The frame limit (`max_frames_per_received`) postpones the rest to the next `tick`. It closes the session only when the rest is `max_frame_size` or more. | A burst is not a fault. A flood is. The session memory stays fixed. Default: 2048 for a listener, 0 (no limit) for a link. |
| The frame split asks the session for its crypt in each round. | The core can change the crypt (`Action::SetCrypt`) or close the session in each packet. The next frame of the same read must use the new crypt. |
| An encrypt fault drops one frame and writes a log line. It does not close the session. | `Session::send` gives false and the C++ caller goes on. |
| The idle state is a field of the session, not a bit table. | No table allocation (fixes the bug at 0x24CD0). The scan logic is the same. |
| `tick` drives the idle scan each 5000 ms of the logical clock. | `IdleWatcher::run` waits 5000 ms. The runtime tick period must be 5000 ms or less. |
| Link sessions do not count for `NetConfig::max_session`. | A client flood must not stop a daemon link. |
| `net` does not reconnect a link. | `Event::ConnectFailed` says that the host retries. The runtime owns the 5000 ms timing of `Session::tryReconnect`. `net` keeps only `_connectCount` for the `first` flag. |
| `net` does not join fragment packets. | In C++ the handler layer does it (`__pump_fragment_packet`, `CacheGateSessionHandler`). `Session` stores only the `_concatenater` pointer. A core must not depend on `net`, so the port belongs to `proto` or `economy`. |

## 3. Rules of the event flow

1. Call the core only through `dispatch`. It calls `Service::handle`, then `settle`.
2. `settle` moves the actions to `IoOutbox` in push order (`Network::flush`). Then it gives one `Event::Closed` for each session in `Network::closed`. It repeats until no action is left.
3. Code that closes a session calls `Network::close_session`. Never call the core from inside `flush` or `scan`: queue the close, then call `settle`.
4. Look a session up again after each `dispatch`. Never keep a `&mut Session` across a core call.
5. A stale id gives `None` from `SessionList::get_session`. Drop the input. Do not write an error log line: a late close from the runtime is normal.

```rust
// Pattern: a new check that can close a session during `tick`.
fn tick(&mut self, io: &mut IoCx<'_, Self::Msg, Self::Job>) {
    if self.network.my_check_is_due(io.now) {
        self.network.my_check(io.now, io.out); // calls close_session(..)
        settle(&mut self.core, &mut self.outbox, &mut self.network, io); // gives the Closed events
    }
}
```

## 4. Patterns to copy

### 4.1 No panic on peer data

Use `get`, `get_mut` and `let ... else`. A `break Err(NetError::..)` leaves the split loop. One place writes the log line and closes the session.

```rust
let len = match s.crypt.frame_len(rest) {
    Err(e) => break Err(NetError::header(e)),
    Ok(None) => break Ok(false),              // wait for more bytes
    Ok(Some(0)) => break Err(NetError::EmptyFrame),
    Ok(Some(len)) => len,
};
let Some(wire) = rest.get_mut(..len) else { break Ok(false) };
```

### 4.2 Split borrows

`handle_packet` splits `self` into its fields. The frame borrows `read_buffer` and `scratch`. The core call borrows `core`, `outbox` and `network`. Keep the free functions `dispatch` and `settle` for this reason.

### 4.3 Names and markers

- A function has the PDB name of the C++ function that it ports: `make_session`, `remove_session`, `handle_packet`, `send`, `scan`, `run`.
- The doc line is `/// PDB: `Name` (Exe 0xADDR).`.
- A constant with no PDB name has a `// LIFT:` line with the reason and the address.
- A log line keeps the C++ text. `NetError` holds the texts.
- A test name is `<pdb_function>_<case>`: `handle_packet_bad_header_closes`.

### 4.4 Tests

`tests/common/mod.rs` has the tools:

| Tool | Use |
| --- | --- |
| `PlainCrypt { key }` | Wire frame `[size: u16 LE, header included][plain XOR key]`. Key 0 is plain. |
| `wire(key, cmd, body)` | One wire frame. |
| `TestCore` | Records each event in `seen`. The command of a packet selects its actions (`CMD_ECHO`, `CMD_CLOSE`, `CMD_SWAP`, ...). It counts events for a closed id in `stale_events`. |
| `Rig` | Plays the runtime: `accept`, `received`, `closed`, `tick_at`. Each call gives the `IoAction` list as `Vec<Out>` with the wire bytes. |

```rust
#[test]
fn handle_packet_one_frame_echo() {
    let mut rig = Rig::new(config());
    let id = rig.accept(LISTENER).unwrap();
    let frame = wire(0, CMD_ECHO, b"abc");
    assert_eq!(rig.received(id, &frame), [Out::Write(id, frame)]);
}
```

`tests/fuzz.rs` has the property tests. Add each new input kind to `Step`.

## 5. How the host uses the crate

```rust
let config = Arc::new(NetConfig {
    listeners: vec![ListenerConfig {
        idle: Some(IdleConfig { max_idle_time: 60, disconnect: true }),
        ..ListenerConfig::new(ListenerId(1), Arc::new(|| Box::new(client_crypt())))
    }],
    links: vec![LinkConfig::new(LinkId(1), Arc::new(|| Box::new(trusted_crypt())))],
    ..NetConfig::default()
});
let net = Net::<LobbyGate>::with_service(config, &service_config, shard); // one for each shard
```

| C++ call | Config field |
| --- | --- |
| `Network::OpenPort(.., maxSession, ..)` | `ListenerConfig::max_session` (`DEFAULT_MAX_SESSION[initialMode]` when 0) |
| `PacketBufferHandler` argument | `crypt` factory and `min_packet_size` |
| `Network::SetMaxIdleTime(port, disconnect, maxIdleTime)` | `ListenerConfig::idle` |

## 6. Not done, and where to continue

| Item | Where |
| --- | --- |
| `Port::_enableRecv == false` (drop packets with no handler call). All callers give true. | Add a flag to `ListenerConfig` and skip `dispatch` in `handle_packet`. |
| `OpenPort` default `max(16, 2 * workers + 1)` for daemon ports. | The host computes it and sets `max_session`. |
| Reconnect timing (`Session::tryReconnect`, `reconnect`, `StopReconnect`). | `runtime`. |
| Fragment packets (`FragmentPacketConcatenater`, `PacketConcatenateBuffer`). | `proto` or `economy`. |
| Handshake (`SetHandshakeParameter`, `completeHandshake`, `_cryptMode`). | `crypto` and the core, through `Action::SetCrypt`. |
