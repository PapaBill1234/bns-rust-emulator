# economy: style notes

The crate holds the code that all Economy daemons share. C++ source: `src/Server/Economy/Shared` and `src/Server/Packet/FragmentPacket.cpp` of bns-lift. The crate has no service. It has `#![forbid(unsafe_code)]`.

## Modules

| Rust module | C++ source | Contents |
| --- | --- | --- |
| `fragment_packet` | `FragmentPacket.cpp` | `FragmentPacketConcatenater`, `fragments()`, `MAX_FRAGMENT_PAYLOAD` |
| `thread_free_packet_pump` | `ThreadFreePacketPump.cpp` | `tfpp_pump_packet()`, `Pumped` |
| `relay_context` | `RelayContext.cpp`, `RelayTimeoutChecker.cpp` | `EconomyHeader`, `RelayHeader`, `ResultState`, `RelayResponse`, `RelayContextManager<C>` |
| `text_packet` | `TextPacket.cpp` | `decompose_text`, `tokens`, `parse_i64`, `compose_text`, `text_units` |

## Choices

| Choice | Why |
| --- | --- |
| `ThreadFreePacketPump` is one function, not an object. | The C++ pump moves a packet between threads. The contract gives each session to one shard, so only the fragment step stays. |
| The caller owns the `FragmentPacketConcatenater`. | It is session state. The owner is the shard of the session. |
| `tfpp_pump_packet` gives `Pumped<'_>`, a view into the buffer. | No copy and no allocation for each packet. The caller reads the payload, then calls `clear()`. |
| `RelayContextManager<C>` is generic over the context. | The C++ has one class for each request. In Rust each daemon gives one enum `C`. The table logic is the same for all daemons. |
| The relay id has a tag in bits 63..56. | A daemon puts its shard id there. A reply then goes to the shard that made the request. With one shard the tag is 0 and the ids are the C++ ids. |
| The table has no clock. `add_context` gets the limit. `take_expired(now)` gets the time. | STYLE R5. The core gives `cx.now`. |
| `ResultState` is a newtype over `u8` with constants. | The value comes from the C++ enum. An unknown value must not panic. |
| The fragment buffer has a size limit (`new(limit)`). | The C++ trusts the total of the peer. A limit stops a memory attack. |

## Patterns to copy

### Fragment input

```rust
match tfpp_pump_packet(&mut state.fpc, true, cmd, body) {
    Pumped::Fragment => {
        let parsed = parse(state.fpc.payload()); // read while the view is alive
        state.fpc.clear();                        // then free the buffer
        self.use_it(cx, parsed);
    }
    _ => {} // Pending: wait. Failed: the pump logged it and cleared the buffer.
}
```

### Fragment output

```rust
for (total, chunk) in fragments(&payload) {
    cx.out.send_with(session, CMD, |w| { w.i32(total)?.put(chunk)?; Ok(()) })?;
}
```

`total` is the full size in the first frame, -1 in a middle frame and 0 in the last frame.

### Relay context

```rust
let tid = self.relays.next_relay_tid();
self.relays.add_context(tid, context, Some(cx.now + timeout_ms))?;
// send the request; on a send error: remove_context(tid)
self.relays.set_waiting(tid);
// reply:   self.relays.take_waiting(tid)   -> the context, one time only
// timeout: while let Some((tid, c)) = self.relays.take_expired(cx.now) { ... }
```

A context that is not `Waiting` stays in the table when a reply comes. This is the C++ behaviour.

### Text packets (management port)

The command field of the frame is the count of UTF-16 units. The body is the text with no length prefix. Use `decompose_text` to read and `compose_text` + `text_units` to write.

## Open questions

| File | Question |
| --- | --- |
| `fragment_packet.rs` | The C++ size limit of `PacketConcatenateBuffer::Add`. The port has its own limit. |
| `relay_context.rs` | The PDB name of the relay id generator (`GenerateRelayTid` is the lift name). |
| `text_packet.rs` | The exact token rules of the C++ text packets (quotes, tabs). |
