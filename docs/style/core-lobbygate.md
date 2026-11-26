# core-lobbygate: style and choices

This file tells you how to continue the crate `crates/core-lobbygate`.
Read `STYLE.md` and `ARCHITECTURE.md` first. This file adds only the local rules.

Source: bns-lift `src/Server/LobbyGate/*.cpp`. Build: LobbyGate 2019 + PDB.

## 1. Module map

One module for each C++ file. Keep this rule for new files.

| C++ file | Module | Contents |
| --- | --- | --- |
| `LobbyGate.cpp` | `lobby_gate.rs` | `add_job_timer`, `cooldown`, cooldown timer |
| `Client.cpp` | `client.rs` | `Client`, `ClientTable`, `GateKeyManager`, `ClientManager`, accept, close, the client handler lists |
| `LobbyGatePacketHandler.cpp` | `lobby_gate_packet_handler.rs` | The 8 client handlers, the `Handshake` trait |
| `LobbyDChannel.cpp` | `lobby_d_channel.rs` | `Home`, LobbyD connect and close, the LobbyD handler list, `handle_home` |
| `LobbyDPacketHandler.cpp` | `lobby_d_packet_handler.rs` | The 21 LobbyD handlers and the bypass handler |
| `LobbyGateConfig.cpp` | `lobby_gate_config.rs` | `LobbyGateConfig` (plain data) |
| `LobbyGatePredefine.cpp` | `lobby_gate_predefine.rs` | The `Goods` copy function |
| `ContentsRuleConfigDefinition.cpp` | `contents_rule_config_definition.rs` | Parser (pure function), list packet |
| `WorldListManager.cpp` | `world_list_manager.rs` | Cached world list |
| `PcCafeMileageFeverTimeScheduleList.cpp` | `pc_cafe_mileage_fever_time_schedule_list.rs` | Cached schedule list |
| (BloodLib) `FragmentPacket.cpp` | `fragment_packet.rs` | Stand-in for `bloodlib` |
| (proto) | `packets.rs` | Stand-in for `proto` |
| (none) | `store.rs` | `Job`, `Store`, `StoreRunner`, `MemoryStore` |
| (none) | `lib.rs` | `Config`, `Msg`, `HomeMsg`, `LobbyGate`, event dispatch, shard plumbing |
| (none) | `tests.rs` | Harness tests of the service |

## 2. Shards

```text
 shard 1..n (owner of client sessions)          shard 0 (home)
 +---------------------------------+            +-----------------------------------+
 | ClientTable (40 bytes / client) |  HomeMsg   | Home: LobbyD session,             |
 | world list, schedule list,      | ---------> |   GateKeyManager, ClientManager,  |
 | contents rule list (Arc copies) |            |   FragmentPacketConcatenater      |
 | LobbyD state (copy)             | <--------- | + its own ClientTable             |
 +---------------------------------+ Msg::Client+-----------------------------------+
                                     + shard-wide Msg (AllShards)
```

| Data | Owner | Reason |
| --- | --- | --- |
| `Client` (gate key, client key, state, timer reason) | The shard of the session | The handler guards read it for each packet. |
| `GateKeyManager`, `ClientManager` (key maps) | Shard 0 (`Home`) | Only the LobbyD handlers search by key. |
| LobbyD session | Shard 0 | The link has home shard 0. |
| World list, schedule list, contents rule list | Each shard, as `Arc<[u8]>` | A request makes no `Post` and no allocation. |

Use these 3 functions. Do not call `cx.post` in a handler.

| Function | Use |
| --- | --- |
| `post_home(cx, HomeMsg)` | A client handler needs the key maps or the LobbyD link. On shard 0 it runs at once. |
| `post_client(cx, session, ClientEffect, frames)` | A LobbyD handler changes a client or sends to it. On the owner shard it runs at once. |
| `broadcast(cx, Msg)` | A value for all shards. It applies the value at once and posts to `AllShards` when there is more than 1 shard. `message` drops the copy that comes back. |

A LobbyD handler never changes a `Client` directly. It sends a `ClientEffect`:

```rust
// LobbyD said that the login is complete.
self.fragment_to_client(cx, ClientEffect::StartSession, |this, list| {
    let mut fp = FragmentPacket::new::<LobbyGateLoginWithNPTokenOk>(list);
    // ... compose ...
    fp.finalize()?;
    Ok(this.client_session(cli_key)) // None = no client, send nothing.
})
```

`apply_client_effect` in `client.rs` does the change on the owner shard. Add a new variant
to `ClientEffect` when a new handler needs a new change.

## 3. Handler form

- Name: the PDB name in snake case. Doc line: `/// PDB: `Name` (LobbyGate 0xADDR).`
- Signature: `fn handle_...(&mut self, cx, session or client, frame) -> Result<(), HandlerError>`.
- `Err` = the C++ handler returns `false`. `lib.rs` then closes the session that sent the packet
  with `CloseMode::Abort`. For LobbyD this closes the link, so use `Err` only where the C++
  returns `false`.
- `Ok(())` after a log = the C++ handler returns `true` on an error. `lenient_list` is the frame
  for the list handlers of this type.
- Logs keep the C++ text. Values are `tracing` fields.

```rust
/// PDB: `HandleLobbyLobbyGate_KickNotify` (LobbyGate 0x10660).
pub(crate) fn handle_lobby_lobby_gate_kick_notify(&mut self, cx: &mut Cx<'_, Msg, Job>, frame: Frame<'_>)
    -> Result<(), HandlerError>
{
    let notify: LobbyLobbyGateKickNotify = frame.decode().inspect_err(|_| {
        tracing::error!("[lobbyd], decompose fail,KickNotify");
    })?;
    match self.client_session(notify.cli_key) {
        Some(session) => {
            let effect = ClientEffect::AddJobTimer { reason: 1 };
            self.send_to_client(cx, session, effect, &LobbyGateKickNotify { reason: notify.reason });
        }
        None => tracing::error!(cli_key = notify.cli_key, "[lobbyd], failed to find cliKey, KickNotify"),
    }
    Ok(())
}
```

## 4. Handler lists

The 3 C++ lists of `Client.cpp` are one `match` for each session state in
`client_session_handler_packet_handler`. The LobbyD list is in
`lobby_d_session_handler_packet_handler` and `lobby_d_fragment_handler`.

| C++ list | Guard | Commands |
| --- | --- | --- |
| `AnyAuthedLobbyGatePacketHandlerList` | none | 9, 0x6A |
| `AuthedLobbyGatePacketHandlerList` | `client.is_authed()` | 0x18, 0x67, bypass (`is_authed_bypass_cmd`) |
| `NotAuthedLobbyGatePacketHandlerList` | not authed | 1, 3, 6 |

To add a command: add the packet type in `packets.rs`, add one `match` arm, add the handler,
add one test for each branch.

## 5. Packets

- `packets.rs` is a stand-in for `proto`. Fixed-size packets use the `packet!` macro. The field
  order is the C++ format string.
- A fragment packet has only a marker type (`fragment_packet!`). A function composes it with
  `FragmentPacket`.
- A *frame list* is `[len: u16][cmd: u16][body]` 0 or more times in one buffer. Cached lists
  are `Arc<[u8]>`. `send_frames(cx.out, session, list)` sends a list with no allocation.
- A copy from LobbyD to the client does not decode the records. It copies bytes with the record
  size of the C++ format:

```rust
copy_repeat(&mut r, &mut fp, GRADE_INFO_SIZE)?; // count, then count * 0x1D bytes
```

- Call `fp.reserve(n)` or put one field for each `fp.put`. A field never goes across 2 fragments.
- `self.scratch` is the work buffer. Take it with `core::mem::take`, clear it, give it back.

## 6. Markers

| Marker | Use in this crate |
| --- | --- |
| `// LIFT:` | A name with no PDB name, or a stand-in for an other crate. |
| `// BUG(fixed): <addr>: <old>. Fix: <new>. Client sees: <...>.` | 11 items. Search the text to list them. |
| `// PARITY:` | The port differs from the C++ in a way that a peer can see or that the lift shows. |
| `// ❓` | Not verified. See the list in section 9. |

## 7. Stand-ins (replace at the step 3 merge)

| Item | File | Replaces |
| --- | --- | --- |
| `Handshake` trait, `HandshakeError` | `lobby_gate_packet_handler.rs` | The `crypto` handshake (`Session::SetHandshakeParameter`, `completeHandshake`) |
| `Config::broadcast_key` | `lib.rs` | `crypto::BroadcastCrypt` key bytes |
| `FragmentPacket`, `FragmentPacketConcatenater`, frame lists | `fragment_packet.rs` | `bloodlib` |
| All packet types | `packets.rs` | `proto` |
| `load_contents_rule_config` text scan | `contents_rule_config_definition.rs` | The `shared` / `bloodlib` XML config loader |

## 8. Timers, jobs, state size

| Timer kind (bits 63..56) | Low bits | Handler |
| --- | --- | --- |
| 1 `KIND_CLIENT_SESSION_TIMER_JOB` | session slot | `client_session_timer_job_handle_event` |
| 2 `KIND_LOBBY_GATE_COOLDOWN_TIMER` | 0 | `lobby_gate_cooldown_timer_handle_event` |

- A file read is a `Job`. `Job::LoadContentsRuleConfig` gives `Msg::ContentsRuleConfigLoaded`.
  Add a method to `Store` and an arm to `StoreRunner::run` for a new job.
- `size_of::<Client>()` is 40 bytes. A test (`client_size_is_small`) holds the value. Change the
  test when you add a field, and keep the size small.
- The host sends `Msg::Cooldown` to each shard for the console command `cooldown`.

## 9. Tests

- Service tests are in `src/tests.rs`. Module tests are in the module.
- Name: `<pdb_function>_<case>`.
- Build bodies with the `B` builder. Compare the full record list:

```rust
let (mut h, s) = authed();                       // home shard, LobbyD in service, 1 authed client
let recs = h.packet(lobbyd(), 0x16, &B::default().i64(CLI_KEY).u8(4).0);
assert_eq!(recs, [send(s, 0xA, vec![4]), Recorded::SetTimer { token: timer_token(s), at: h.now + 5000 }]);
```

- `fragment(&recs, s)` joins the `Send` records of one fragment packet.
- For 2 shards use `Shards` and `carry(from, recs)`. It carries each `Post` by hand.

## 10. Open items (❓)

| Item | Place |
| --- | --- |
| Byte order of `Connection::_ip` | `lib.rs` `peer_ip` |
| String limits of world name and goods texts | `world_list_manager.rs`, `lobby_gate_predefine.rs` |
| The lift has no `IncRepeatCount` in the grade loops of 0xcd00 and 0xf230 | `lobby_d_packet_handler.rs` |
| Commands 42 and 43 in the LobbyD to client table | `lobby_d_channel.rs` |
| Timer job and `LostConnectionNotify` | `client.rs` |
| Broadcast packets are not encrypted one time with the broadcast key | `client.rs` |
| `STATE_COOLDOWNED` gives `Action::Shutdown` | `lobby_gate.rs` |
| Input format of the contents rule XML | `contents_rule_config_definition.rs` |
