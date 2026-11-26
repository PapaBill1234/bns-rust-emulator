# Style: crate `proto`

`proto` holds the packet types of all links. It has no I/O and no `unsafe`.
This file tells you how to add a packet. Read `STYLE.md` R1 and R7 first.

## 1. Layout

| Path | Contents |
| --- | --- |
| `src/<module>.rs` | The packet types of one C++ command header, and their tests. |
| `src/<module>/ids.rs` | Command ids and fail reasons. `tools/gen_ids.py` makes it. Do not edit it. |
| `src/macros.rs` | `command_ids!`, `fail_reasons!`, `packet!`, `record!`, `fragment_head!`. |
| `src/field.rs` | `Field` (one format character), `Fields`, `FieldSink`, `Rest`, `Repeat`. |
| `src/fragment.rs` | `FragmentPacket` (send), `FragmentPacketConcatenater` (receive). |
| `src/testing.rs` | Test helpers: `check`, `check_record`, `check_fragment`, `walk`, `w`. |

The `.rs` module files are hand-maintained. A script made the first version, and the script is not in the repo.

## 2. Choices

| Choice | Reason |
| --- | --- |
| One `macro_rules!` call for each packet. | The struct, `Command`, `Encode` and `Decode` stay in step. `grep "pub struct LobbyGateHelloOk"` finds the packet. |
| The macro keeps the C++ format string as `Fields::FORMAT`. | The tests walk the fixed bytes with the format string. A field with the wrong width fails the test. |
| The body starts after the command id. | `contract::Outbox::send` writes the command id. The first `h` of the format is the command. |
| Decode borrows from the frame (`WStr<'a>`, `&'a [u8]`, `Rest<'a>`, `Repeat<'a, T>`). | Decode does not allocate. |
| A fail reason is a newtype on `u16`, not a Rust `enum`. | A peer can send a value with no name. Decode must not fail or panic (R1). |
| A fragment part is a `record!`: it has `Decode` but no `Encode`. | `FragmentPacket` must see each field, because it can start a new frame between two fields. |
| Each module has its own record types, also for equal layouts. | The frame-split rule (`[reserve N]`) is different at the LobbyGate and LobbyDaemon send sites. |
| `[max N]` is on the field. | The C++ gives a buffer size to `Decompose`. A longer string is a decode error, as in the C++. |

## 3. Format characters and Rust types

| Format | Bytes | Rust type |
| --- | --- | --- |
| `h` | 2 | `i16`. In a `...Fail` packet where the C++ gives a fail reason: the fail-reason newtype. |
| `E` | 2 | The fail-reason newtype of the module. |
| `u`, `U` | 2 | `u16` |
| `c`, `Q` | 1 | `u8`. Use `i8` when the C++ value is a `signed char`. |
| `d`, `i` | 4 | `i32` |
| `q` | 8 | `i64`. Use `u64` for a key, a token or an id (`cli_key`, `gate_key`, `*_token`, `*_pc_id`, `*_instance_id`, `label_id`, `goods_id`). |
| `o` | 16 | `[u8; 16]` |
| `s` | 2 + 2 × units | `WStr<'a>` |
| `b`, `K` | 2 + size | `&'a [u8]` |
| `C` ... `;` in a plain packet | 2 + items | `Repeat<'a, T>`, `T` = a `record!` with fixed-size fields |
| `C` ... `;` in a fragment packet | 2 + items | `start_repeat` / `inc_repeat_count` / `pop_repeat_count` |
| bytes with no length at the end | rest | `Rest<'a>` (not a C++ format character; write `*` in the format string) |

## 4. Names

| Item | Rule | Example |
| --- | --- | --- |
| Packet type | Command enum value, minus `Cmd`, minus `_`. | `LobbyGate_HelloOkCmd` → `LobbyGateHelloOk` |
| Field | The C++ variable at the call site. Use the last path part. Remove a leading `_`. Snake case. | `event->_gameEventId` → `game_event_id` |
| Fixed spellings | `clikey`, `cliKey` → `cli_key`. `gatekey` → `gate_key`. `nptoken` → `np_token`. | |
| Shared record | Module prefix + PDB struct name. | `LobbyGateGradeInfo` |
| Command const | The enum value in upper snake case. | `LOBBY_GATE_HELLO_OK_CMD` |
| Name with no PDB name | Add `// LIFT:` and the reason. | `LobbyLobbyGateBypassPacket` |

When the C++ gives a literal, not a variable, and no site gives a name: name the field `unknown_<n>` and add `// ❓`.
When two sites disagree: use the read site of the lifted daemon, add `// ❓`, and write the two forms in the comment.

## 5. Add a plain packet

1. Find the send site or the read site in bns-lift `src/Server/**`. Copy the format string.
2. If the command id is new, run `tools/gen_ids.py <bns-lift>/src/Server` from `crates/proto`. Then run `cargo fmt --all`.
3. Add a `packet!` call in `src/<module>.rs`, in command id order.
4. Add a `_bytes` test with `check`.

```rust
packet! {
    /// Site: `SmartCouponDaemon/DaemonPacketHandler.cpp`, `HandleSmartCoupon_GameEventByCharacterReq` (send).
    pub struct SmartCouponGameEventByCharacterFail: "SmartCoupon_GameEventByCharacterFailCmd"
        = SmartCouponMainPacketCommand::SMART_COUPON_GAME_EVENT_BY_CHARACTER_FAIL_CMD, "hqE" {
        /// C++: `tid`.
        pub tid: i64,
        /// C++: `failReason`.
        pub fail_reason: SmartCouponFailReason,
    }
}
```

- The first string is the PDB command name. The macro writes the `/// PDB:` line and the format line.
- Write one `/// Site:` line for each call site: file, function, `(send)` or `(read)`.
- Write one `/// C++:` line for each field.
- Add `<'a>` to the struct when a field borrows.
- Add `[max N]` after the type when the C++ read site gives a buffer size. `N` = buffer units minus 1 for `s`.

```rust
        /// C++: `request._targetCharacterName` (buffer of 33 units).
        pub target_character_name: WStr<'a> [max 32],
```

The test gives the fixed body bytes (no command id). `check` does these checks: `command_name`, encode = bytes, decode = packet, the format string uses all bytes, each cut body gives an error.

```rust
#[test]
fn smart_coupon_game_event_by_character_fail_bytes() {
    check(
        command_name,
        &SmartCouponGameEventByCharacterFail { tid: 0x0807060504030201, fail_reason: SmartCouponFailReason(0x0A09) },
        &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A],
    );
}
```

Write the bytes by hand from the format string. Do not make them with the encoder.

## 6. A plain packet with a repeat

Use `Repeat<'a, T>` when the C++ uses `RepeatPacketComposer` in one frame (format `C...;`).

```rust
record! {
    /// One wait queue. PDB: `WaitQueueInfo`.
    pub struct LobbyLobbyGateWaitQueueInfo: "ch" {
        /// C++: `info.queueType`. The C++ changes it to a `signed char` first.
        pub queue_type: i8,
        /// C++: `info.waitingPlayerCount`.
        pub waiting_player_count: i16,
    }
}

packet! {
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendGetWaitInfoOk` (send).
    pub struct LobbyLobbyGateGetWaitInfoOk<'a>: "LobbyLobbyGate_GetWaitInfoOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_GET_WAIT_INFO_OK_CMD, "hqiiCch;" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `waitinfo.turn`.
        pub turn: i32,
        /// C++: `waitinfo.avg`.
        pub avg: i32,
        /// C++: `waitinfo.waitQueueInfo`, `waitinfo.waitQueueInfoCount` items.
        pub wait_queue_info: Repeat<'a, LobbyLobbyGateWaitQueueInfo>,
    }
}
```

| Side | Form |
| --- | --- |
| Send | `Repeat::Items(&items)` |
| Receive | `Repeat::Wire { count, bytes }`. Decode checks each item. `iter()` gives the items with no allocation. |

## 7. Add a fragment packet

A fragment packet goes out as one or more frames: `[cmd: u16][marker: i32][payload]`.

| Frame | Marker |
| --- | --- |
| First | The size of the full payload (all frames). |
| Middle | -1 |
| Last (when there is more than one frame) | 0 |

One frame holds a maximum of 3998 bytes (`MAX_FRAME`): the C++ buffer is 4000 bytes and 2 bytes are the size field.
The full C++ format starts with `"hi"`.

1. Split the full format at each `C` and `;`. Each part is a type.
2. The first part is a `fragment_head!` (it has the command id). Each other part is a `record!`.
3. Write the full format and the compose order in the doc comment of the head.
4. For each `4000 - size < N` test at the C++ send site, put `[reserve N]` on the first field that follows.
5. Add a `_frame` test with `check_fragment`.

```rust
fragment_head! {
    /// Full C++ format: `"hiqqCqqqiQ;"`.
    /// Site: `LobbyDaemon/LobbyGateChannel.cpp`, `LobbyGateChannel::SendTakeGoodsOk` (send).
    ///
    /// Compose order with `FragmentPacket`:
    ///
    /// 1. `compose(&LobbyLobbyGateTakeGoodsOk { .. })`
    /// 2. `start_repeat()`
    /// 3. for each item: `compose(&LobbyLobbyGateLobbyServiceItem { .. })`
    /// 4. `inc_repeat_count()`
    /// 5. `pop_repeat_count()`
    pub struct LobbyLobbyGateTakeGoodsOk: "LobbyLobbyGate_TakeGoodsOkCmd"
        = LobbyLobbyGateMainPacketCommand::LOBBY_LOBBY_GATE_TAKE_GOODS_OK_CMD, "hiqq" {
        /// C++: `clikey`.
        pub cli_key: u64,
        /// C++: `goodsId`.
        pub goods_id: u64,
    }
}

record! {
    /// PDB: `LobbyServiceItem`.
    pub struct LobbyLobbyGateLobbyServiceItem: "qqqiQ" {
        /// C++: `ownerPcId`.
        pub owner_pc_id: u64 [reserve 0x1D],
        // ...
    }
}
```

Send side (a core):

```rust
let mut fp = FragmentPacket::new(LobbyLobbyGateTakeGoodsOk::CMD);
fp.compose(&LobbyLobbyGateTakeGoodsOk { cli_key, goods_id })?;
fp.start_repeat()?;
for item in items {
    fp.compose(item)?;
    fp.inc_repeat_count()?;
}
fp.pop_repeat_count()?;
fp.send(&mut cx.out, session)?;
```

Keep one `FragmentPacket` in the shard state and call `reset(cmd)`: then a send does not allocate.

Receive side (a core). The session state owns one `FragmentPacketConcatenater`.

```rust
match concatenater.add(cmd, body)? {
    FragmentAdd::More => {}
    FragmentAdd::Completed(payload) => {
        let mut r = Reader::new(payload);
        let head = LobbyLobbyGateTakeGoodsOk::decode(&mut r)?;
        for _ in 0..fragment::repeat_count(&mut r)? {
            let item = LobbyLobbyGateLobbyServiceItem::decode(&mut r)?;
        }
    }
}
```

`add` gives a view of the frame when the packet has one frame. It copies only when the packet has more than one frame.

## 8. Packets in packets

| Case | Type | Use |
| --- | --- | --- |
| A client packet that LobbyGate relays | `LobbyLobbyGateBypassPacket { cli_key, body: Rest }`. It has no `Command`. | `out.send_with(session, client_cmd, \|w\| p.encode(w))` |
| An economy packet through CacheGate | `cache_gate::CacheGateRelay { .., payload: Rest }` | The payload is `[cmd: u16][body]`. Read the `u16`, then decode the `cache_economy` type. |

## 9. Fail reasons

`fail_reasons!` makes `pub struct XFailReason(pub u16)` with one associated const for each PDB value, `name()` and `Field`.
A `...Fail` packet always has the newtype as its field type, also when the C++ format has `h`.
Do not add a reason value that is not in the PDB enum.

## 10. Limits and errors

| Item | Rule |
| --- | --- |
| Decode | Returns `DecodeError`. No panic, no index, no allocation. |
| Encode | Returns `EncodeError`. The writer limit comes from `Outbox`. |
| Plain body limit | `fragment::MAX_PLAIN_BODY` = 3996 bytes (the C++ buffer). |
| Comments | ASD-STE100. `// ❓` for an open question. `// BUG:` for a C++ bug that a core must fix. |

## 11. Checklist for a new packet

| # | Check |
| --- | --- |
| 1 | The packet exists at a call site in bns-lift `src/` now. |
| 2 | The format string is a copy of the C++ string. |
| 3 | The type name and the field names follow section 4. |
| 4 | Each call site has a `/// Site:` line. Each field has a `/// C++:` line. |
| 5 | A string or blob has `[max N]` when the read site gives a buffer size. |
| 6 | A fragment part has `[reserve N]` where the send site has a free-size test. |
| 7 | There is a `_bytes` or `_frame` test with bytes that you wrote by hand. |
| 8 | fmt, clippy, test and the Windows check are green. |
