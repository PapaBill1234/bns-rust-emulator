# Style: `shared`

This file gives the choices of the `shared` crate. It adds to `STYLE.md`. It does not replace it.

## Scope

| C++ source (bns-lift `src/`) | Rust module | Contents |
| --- | --- | --- |
| `Shared/NPChannel2.cpp` | `np_channel2` | `NpChannel`, `NpTransactionRegistry`, `IStsMsg`, `ECommand` |
| `Shared/SharedChannel.cpp` | `shared_channel` | `RawChannel`, `SharedChannel`, `SharedChannelList` |
| `Shared/BnsCommonConfigDefinition.cpp` | `bns_common_config_definition` | `Config`, load and reload |
| `Shared/CouponGameEventConfig.cpp` | `coupon_game_event_config` | `GameEventConfig`, `GameEventInfo` |
| no C++ file (lift helpers) | `xml_reader`, `daemon_config`, `id128`, `string_util`, `error` | Text and id helpers |

## Choices

| No. | Choice | Why |
| --- | --- | --- |
| S1 | The crate has no `Service`. It gives parts that a core owns. | The C++ classes are members of a daemon. They have no life of their own. |
| S2 | Each function that does I/O takes `&mut Outbox<M, J>`. It is generic over `M` and `J`. | The crate must not know the message types of a core. |
| S3 | A channel keeps a `SessionId`, not a session object. | The contract owns sessions. A C++ reference count has no use here. |
| S4 | The STS codec is the trait `IStsMsg`. The crate has no implementation. | `StsMsgLib` is a closed DLL. The host gives the codec. Tests give a fake. |
| S5 | `NpChannel<S, T>` is generic over the transaction context `T`. | The C++ keeps a `void*` context. A type parameter is safe and has no cast. |
| S6 | `poll_message` returns one message. The core calls it in a loop. | The C++ calls a virtual `HandleMessage`. A return value needs no callback and no borrow problem. |
| S7 | A config parser is a pure function over `&str`. | The core must not read files. The host reads the file and gives the text. |
| S8 | `xml_reader` is a small parser in this crate. | The config files use only elements and attributes. A dependency is not necessary. |
| S9 | The timer token of the ping comes from the core (`NpChannel::new(sts, ping_token)`). | STYLE R10: the core owns the token space. |
| S10 | `ECommand` and `EStsMsgError` are newtypes with constants, not enums. | The peer or the DLL can give a value that has no name. An enum cast can fail. |

## Patterns to copy

### 1. A part that sends through the outbox of the core

```rust
pub fn send<M, J, P: Command + Encode + ?Sized>(&self, out: &mut Outbox<M, J>, packet: &P) -> bool
```

- Return `bool` when the C++ returns `bool`.
- Write the C++ log text. Put the values in `tracing` fields.

### 2. A trait for a closed library

```rust
pub trait IStsMsg {
    type Body;
    type Message: StsMessage;
    fn initialize(&mut self, program_id: u32, game_code: &str) -> bool;
    fn build(&mut self, request: &StsRequest<'_, Self::Body>, buffer: &mut Vec<u8>) -> EStsMsgError;
    fn write_receive_data(&mut self, data: &[u8]);
    fn parse(&mut self, cmd_dispatcher: &dyn Fn(u32) -> Option<ECommand>) -> StsParse<Self::Message>;
}
```

- Keep the PDB method names.
- The core gives its body type and its message type.

### 3. The receive loop of a core

```rust
self.np.handle_packet(frame.cmd, frame.body);
while let Some(received) = self.np.poll_message() {
    // received.msg, received.context
}
```

- `handle_packet` puts the command bytes back in front of the body. The NP stream has no command field.
- `poll_message` releases the transaction of a complete response and gives its context.

### 4. A config file

```rust
let options = DaemonConfigOptions::parse(text, "smartcoupond")?;
let port = options.int_or("np-port", 6601)?;
let path = options.require("root-path")?;
```

- An option that is not there gives the default.
- An option with a bad value gives `ConfigError`. It does not panic.

### 5. A fixed bug

```rust
// BUG(fixed): 0x53D0: the session reference leaks when the session is
// not connected. Fix: no reference exists. Client sees: same.
```

## Rules for a change

| Rule | Text |
| --- | --- |
| 1 | Do not add a `Service` to this crate. |
| 2 | Do not add a type of one core to this crate. Use a type parameter. |
| 3 | Do not allocate in `send_msg` or `handle_packet` for each packet. Use the buffers of the channel. |
| 4 | Do not panic on data from the NP gateway. Return `None` or `false` and write a log line. |
| 5 | Keep the limits: `NP_PACKET_BODY_MAX`, `NP_GAME_CODE_MAX`, the transaction id range. |

## Known differences (`// PARITY:`)

| Item | C++ | Rust |
| --- | --- | --- |
| Reconnect stop | `Session::StopReconnect` | A flag in the channel. The contract has no action for it. |
| Local IP in the connect message | From the socket | From the caller (`setup`). |
| Ping | `TimerEvent` object | Timer token of the core. |
