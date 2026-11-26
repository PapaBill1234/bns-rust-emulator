# core-cachegate: style notes

Source: bns-lift `src/Server/Economy/CacheGate`. Service type: `CacheGate`.

## Modules

| C++ file | Module | Content |
| --- | --- | --- |
| `CacheGate.cpp` | `cache_gate.rs` | `CacheGate`, `CacheGateConfig`, `Config`, `Msg`, `Job`, event entry, reload |
| `CacheD.cpp` | `cache_d.rs` | `CacheD`, `CacheDList`, `parse_cached_list_config` |
| `CacheDChannel.cpp` | `cache_d_channel.rs` | `on_connect`, `cache_d_channel_on_close` |
| `ClientManager.cpp` | `client_manager.rs` | `ClientManager` |
| `CacheGateSessionHandler.cpp` | `cache_gate_session_handler.rs` | dispatch, 6 handlers |
| `Packet/CacheGatePacketCommand.h` | `packets.rs` | 6 packets, command ids, fail reasons |
| `Packet/FragmentPacket.cpp` (part) | `fragment_packet.rs` | `SendFragmentPacketConcatenater` |
| none | `session_map.rs`, `store.rs`, `error.rs` | lift helpers |

## Choices

| Choice | Why |
| --- | --- |
| A session role comes from the event. `Accepted` on `ListenerId(1)` is a client. `Connected` is a CacheD link. | The C++ reads the port id from the session id (`_id >> 32`). A `SessionId` has no port id. |
| `LinkId(wid)` is the bind of a link session to its `CacheD`. | The C++ sets `Session::_channel` at connect. The wid is 16 bits and has no second use. |
| Shard 0 pushes all `Action::Connect`. | ARCHITECTURE: a link has one home shard, default 0. One request for each link. |
| Each shard has a full `CacheDList` and a full client route table. | A relay needs one local lookup. The tables are small (one entry for each world). |
| The owner shard of a wid (`ShardInfo::owner_of(wid)`) decides `AddSession` and `ReleaseSession`. | Two hellos for one wid on two shards must give one winner. |
| A shard ignores its own `AllShards` message. | The authority must not replay its old state. |
| `route()` calls the handler direct when the target shard is this shard. | A host with one shard has no message hop and the C++ packet order. |
| A relay to a local session copies the body into the outbox. No heap. | Hot path rule. |
| A relay to a session of another shard is one `Msg::Deliver` with one `Box<[u8]>`. | A core cannot send to a session of another shard. One allocation for each such relay. |
| `Close(false)` in the C++ is `CloseMode::Graceful`. | `Session::Close(bool force)`: `false` lets the pending sends go out. |
| `Config::max_fragment_packet_size` (new). | The C++ joins fragments with no limit. |
| The XML parser is a pure function over text. The store trait gives the text. | No file I/O in the core. |

## Message flow of a hello

```text
session shard                     owner_of(wid) shard
Hello -> version checks
      -> Msg::AddSession  ------> GetSession / AddSession
                                  duplicate: Msg::CloseSession to the old session
                                  ok: Msg::ClientRoute to all shards
HelloOk / HelloFail <------------ Msg::AddSessionResult
Closed -> Msg::ReleaseSession --> ReleaseSession, Msg::ClientRoute(None)
```

## Patterns to copy

Route a keyed message. Use a direct call on the same shard:

```rust
pub(crate) fn route(&mut self, cx: &mut CgCx<'_>, shard: ShardId, msg: Msg) {
    if shard == cx.shard.id {
        self.on_message(cx, Origin::Shard(shard), msg);
    } else {
        cx.post(Address::Shard(shard), msg);
    }
}
```

Dispatch on a command newtype. The last arm takes each unknown id:

```rust
let result = match CacheGatePacketCommand(frame.cmd) {
    CacheGatePacketCommand::CacheGate_HelloCmd => self.handle_cache_gate_hello(cx, session, frame),
    // ...
    CacheGatePacketCommand(cmd) => Err(HandlerError::UnknownCommand(cmd)),
};
if let Err(error) = result {
    cx.close(session, CloseMode::Graceful);
}
```

A handler returns `Result<(), HandlerError>`. `Ok` is the C++ `true`. `Err` is the C++ `false` (close).

A late answer for a session that is gone must undo its work:

```rust
let Some(state) = self.sessions.get_mut(session) else {
    if result == AddSessionResult::Ok {
        self.route(cx, owner, Msg::ReleaseSession { wid, session });
    }
    return;
};
```

## Timers

CacheGate has no timer job (`GetTimerInterval` 1000 is the tick of the base daemon only). The core sets no timer and has no token layout.

## Fixed bugs

| Address | Old | New |
| --- | --- | --- |
| 0x4c00 | 3 `HelloFail` sends have no reason argument | reason 5, 7 or 2 |
| 0xf750 | no bound check on the handler list | unknown command closes the session |
| 0x4f20 | channel reference leak | no reference count |
| 0x5e90, 0x6250 | double free, no null check | plain fields |
| 0x2b20 | DLL not freed, null reader gives success | pure parser |

## Deviations

| Item | Note |
| --- | --- |
| A hello from a CacheD link session | The C++ registers it and leaks the wid at close. The core answers `HelloFail(2)` and closes. |
| `CacheD::Verify` address compare | True by construction: the host opens `LinkId(wid)` to the entry address. |
| `inet_addr` short forms | Not supported. Marked `❓`. |
| First fragment shorter than 22 bytes | Header decode fails. Marked `❓`. |
| `BnsCommonConfig` reload | Belongs to `shared`. CacheGate reads no value of it. |
