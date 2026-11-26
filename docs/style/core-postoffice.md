# core-postoffice: style notes

The crate is the core of `PostOfficeDaemon`: mail between worlds. C++ source: `src/Server/Economy/PostOfficeDaemon` of bns-lift. It has `#![forbid(unsafe_code)]`, no sockets, no clock, no locks and no threads.

## Modules

| Rust module | C++ source |
| --- | --- |
| `post_office_daemon` | `PostOfficeDaemon.cpp`, `UnsentPostChecker.cpp` |
| `agent_packet_handler` | `AgentChannel.cpp`, `AgentPacketHandler.cpp` |
| `world_packet_handler` | `WorldChannel.cpp`, `WorldPacketHandler.cpp` |
| `cache_gate_packet_handler` | `CacheGateChannel.cpp`, `CacheGatePacketHandler.cpp` |
| `management_packet_handler` | `ManagementSessionHandler.cpp`, `ManagementPacketHandler.cpp` |
| `relay_context` | `CacheEconomyPacketHandler.cpp`, the four `*RelayContext.cpp`, `PingGenerator.cpp`, `PostDeliveryEvent.cpp`, `RelayTimeoutChecker.cpp` |
| `post_context` | `PostContext.cpp`, `AttachedItemInfo` |
| `post_office_db` | `PostOfficeDB.cpp` |
| `cached_watchdog`, `unsent_post_context`, `world_config_manager`, `post_office_config` | the files with the same names |
| `packets` | the packet formats of the four protocols |

## Host wiring

| Constant | Value | Meaning |
| --- | --- | --- |
| `AGENT_LISTENER` | `ListenerId(2)` | agent port |
| `WORLD_LISTENER` | `ListenerId(3)` | world port |
| `MANAGEMENT_LISTENER` | `ListenerId(4)` | management port (text packets) |
| `CACHEGATE_LINK` | `LinkId(1)` | link to CacheGate |

The host runs `StoreRunner(store)` as the `JobRunner`. `MemoryStore` is the store for tests.

## Timer tokens

| Bits 63..56 | Bits 15..0 | Timer | Period |
| --- | --- | --- | --- |
| 1 | 0 | `RelayTimeoutChecker` | 1000 ms |
| 2 | 0 | `UnsentPostChecker` | 1000 ms, then `delivery_retry_interval` |
| 3 | wid | `PingGenerator` | 1000 ms, then `ping_interval` after each ping result |

## State and owner shard

| State | Owner shard |
| --- | --- |
| Session kind, hello state, fragment buffer | the shard of the session |
| CacheGate session | `Config::link_home_shard` |
| CacheGate state (a copy) | each shard; the home shard posts `Msg::CacheGateState` to `AllShards` |
| Watchdog, ping sequence, unsent list, world channel entry | `owner_of(wid)` |
| Post context | `owner_of(recipient_wid)` |
| Relay context | the shard that made it; the relay id holds the shard id in bits 63..56 |

## Patterns to copy

### `route`: one code path for one shard and for many shards

```rust
let owner = Self::owner_of(cx, wid);
self.route(cx, owner, Msg::AddWorldChannel { wid, session });
```

`route` calls `on_message` at once when the owner is this shard. If not, it posts to `Address::Shard(owner)`. With one shard the order of calls is the C++ order. Each step that reads state of a different owner is a `Msg` variant. Do not read the state of a different owner in a handler.

### `send_to` and `close_session`

`send_to(cx, session, &packet)` sends when the session is on this shard. If not, it posts `Msg::Forward` to `Address::SessionOwner(session)`. This allocates one `Vec`, only on the path between shards.

### `link_send`

`link_send(cx, cmd, |w| ...)` writes a frame on the CacheGate link. The home shard writes it. Other shards post `Msg::LinkSend`.

### A database call is a job and a `Msg`

The C++ handler calls the database and waits. The port stops the handler at the call:

```rust
cx.job(Job::RegisterPost { origin, post });           // handler head
// StoreRunner: Job::RegisterPost -> Msg::RegisterPostDone { origin, post, result }
fn register_post_done(&mut self, cx, origin, post, result) { ... } // handler tail
```

The job carries all data that the tail needs (`PostOrigin`: session, port, tid). A job that has no result on success gives `None`.

### Handler result

A handler gives `Result<(), HandlerError>`. `packet_handler` logs the error and closes the session (`Graceful`). A C++ handler that sends a fail packet and keeps the session gives `Ok(())`.

### Packets

`packet! { Name = cmd, "PDB_Name" { field: type => writer_method, ... } }` makes the struct, `Command`, `Encode` and `Decode`. The `economy` arm adds the `EconomyHeader`. The fail reasons are newtypes with the PDB constant names.

### Tests

`tests.rs` has a helper `T` (harness + `StoreRunner<MemoryStore>`). `T::packet` and `T::timer` run each recorded job and feed the result back. `T::ready()` gives a daemon with the link up and all watchdogs available. For shard tests use two harnesses and move each `Recorded::Post` by hand.

## Allocation

| Path | Allocation | Why |
| --- | --- | --- |
| Hello, relay requests, relay replies, ping | none | fixed-size values; `CharacterName` is an array |
| Register post | one `Box<PostInfo>` and its strings | the post stays in memory until the delivery ends |
| Deliver post | none after start (`scratch` buffer) | |
| Management commands | one `String` | operator port, not a hot path |
| Message to a different shard | one `Vec` | only with more than one shard |

## PARITY list

| Topic | C++ | Port |
| --- | --- | --- |
| Start | loads the unsent posts, then opens the ports | `Job::LoadPostList` on shard 0; the host opens the ports |
| Reply to a world | uses the world channel of the wid at reply time | uses the session that sent the request |
| Link down on a shard that is not the home shard | the send fails at once | the relay timeout ends the request |
| Management reply | repeats the command token of the request | uses the name from the command list |
| Post context check of management commands | one global table | asks each shard in turn (`Msg::ManagementCheck`) |
| Alloc null checks | not there (`// BUG:`) | not necessary |

## Open questions

| Mark | Question |
| --- | --- |
| `relay_context.rs` | `_fromWid` of the economy header of a request. The port uses the service wid. |
| `relay_context.rs` | After a ping sequence mismatch the C++ sets no next ping. The port keeps this. |
| `post_context.rs` | The meaning of post status 2. The port uses "retry ready". |
| `post_office_db.rs` | The SQL filters of the stored procedures. `MemoryStore` uses the rules of the callers. |
| `cache_gate_packet_handler.rs` | The core pushes `Action::Connect` after the link closes. The host can do this itself. |
| `management_packet_handler.rs` | The C++ result of a text that does not decode. The port replies and keeps the session. |
| `world_config_manager.rs`, `post_office_config.rs` | Names and file format details that the lift does not settle. |
