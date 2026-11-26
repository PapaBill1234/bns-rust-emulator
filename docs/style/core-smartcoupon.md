# Style: `core-smartcoupon`

This file gives the choices of the `core-smartcoupon` crate. It adds to `STYLE.md`. It does not replace it.

## Scope

| C++ source (bns-lift `src/SmartCouponDaemon/`) | Rust module |
| --- | --- |
| `SmartCouponDaemon.cpp` | `smart_coupon_daemon` |
| `DaemonChannel.cpp` | `daemon_channel` |
| `DaemonPacketHandler.cpp` | `daemon_packet_handler` |
| `ManagerChannel.cpp` | `manager_channel` |
| `ManagerPacketHandler.cpp` | `manager_packet_handler` |
| `GameEventWorker.cpp` | `game_event_worker` |
| `CouponJob.cpp` | `coupon_job` |
| `EventNotiJob.cpp` | `event_noti_job` |
| `NPServiceChannel.cpp` | `np_service_channel` |
| `NPMessageHandler.cpp` | `np_message_handler` |
| `SmartCouponDB.cpp` | `smart_coupon_db` |
| Packet headers | `packets` |

## Data flow

```text
game daemon --(cmd 4, 7)--> daemon_packet_handler --Job::RegisterGameEventLog--> store
store --Msg::GameEventLogRegistered--> reply Ok/Fail --> game_event_worker
game_event_worker --Job::ProcessGameEventLog--> store --Msg--> EventNotiJob
EventNotiJob --0xB23 or 0xB24--> NP gateway --response--> np_message_handler
np_message_handler --Job::UpdateStatusToPublication...--> store --Msg--> reply to manager
```

## Choices

| No. | Choice | Why |
| --- | --- | --- |
| C1 | The core runs on one shard. `Start` with a different shard count gives `Shutdown`. | The job manager, the daemon list and the NP link are one state. The load is small. |
| C2 | Each blocking DB call is a `Job`. Its result comes back as a `Msg` from `Origin::Job`. | The core must not block. |
| C3 | A `Job` carries all data that the second half needs (session, tid, request). | The core keeps no table of waits. A closed session is found with one map lookup. |
| C4 | The start is a state machine: `Idle`, `WaitNp`, `LoadPublications`, `LoadEventLogs`, `Running`, `Failed`. | The C++ start blocks for the NP connect and for two DB loads. |
| C5 | The 6000 ms NP wait is a timer (`KIND_NP_START`). | The core has no clock and no sleep. |
| C6 | The managers keep `SessionId` maps. | The C++ keeps a pointer in the session object. The contract session has no user data. |
| C7 | The store is the trait `SmartCouponDb`. `SmartCouponDbRunner<D>` is the `JobRunner`. `MemoryDb` is the test store. | The host can give a real database with no change to the core. |
| C8 | `Config` is plain data. `Config::from_xml` is a pure function over four texts. | The core must not read files. |
| C9 | The STS codec comes through `Config.sts: fn() -> StsCodec`. | `Config` stays `Clone`. The DLL is not in the core. |
| C10 | `Msg::Reload` and `Msg::Cooldown` are accepted only from `Origin::Host`. Job results are accepted only from `Origin::Job`. | A wrong origin must not change state. |
| C11 | Ports 22000 and 32000 are defaults in `SmartCouponConfig`. The core sees only `ListenerId`. | The host owns sockets. |
| C12 | The reply to the manager daemon goes with the publication status job. | The C++ sends it after the DB update. The order to the peer stays the same. |

## Patterns to copy

### 1. A handler with guards, then a job

```rust
let Some(req) = frame.decode::<SmartCouponGameEventByAccountReq>().ok() else {
    // reason 2, tid 0
};
// guards: each one gives a fail packet with the C++ reason
cx.job(Job::RegisterGameEventLog { req });
```

- Keep the guard order of the C++.
- Send the fail packet with the reason of the C++.
- Return `false` only where the C++ returns `false`. `false` closes the session.

### 2. The second half of a handler

```rust
Msg::GameEventLogRegistered { req, result } => self.game_event_log_registered(cx, req, result),
```

- Check that the session is open before the reply.
- Continue the work when the DB row exists, also when the session is closed.

### 3. A timer token

```rust
pub const KIND_NP_PING: u64 = 1 << 56;
pub const KIND_NP_START: u64 = 2 << 56;
```

### 4. A stand-in for a different crate

```rust
// LIFT: stand-in for host::<item> until the step 3 merge
```

- Give the stand-in through `Config`.

### 5. A Harness test with a store

```rust
let mut rig = Rig::ready(true);
rig.db.0.fail_next = Some(-3);
assert_eq!(rig.send(GAMED, &by_char(11)), [char_fail(11, SmartCouponFailReason::SMARTCOUPON_DB_ERROR)]);
```

- `Rig::feed` runs each `Recorded::Job` on `MemoryDb` and gives the `Msg` back.
- Use `rig.h.packet` and `rig.pump` to put an event between a job and its result.
- Name a test `<pdb_function>_<case>`.

### 6. A fixed bug

```rust
// BUG(fixed): 0xDFE0: the C++ checks `cmd < 0` and a null table entry but not
// the upper limit. Fix: a `match` with a default arm. Client sees: same.
```

## Rules for a change

| Rule | Text |
| --- | --- |
| 1 | Do not add a lock, a clock, a socket or a thread. |
| 2 | Do not `unwrap` data from a peer. A bad packet gives the C++ fail reason. |
| 3 | Do not allocate for each packet in a handler. `Job` is `Copy`. |
| 4 | Add a packet type only in `packets.rs`. |
| 5 | Add a DB call in three places: the trait, `Job` and `Msg`. |
| 6 | Add a Harness test for each new branch. |

## Known differences (`// PARITY:`)

| Item | C++ | Rust |
| --- | --- | --- |
| Start | Blocking wait | State machine and timer |
| DB calls | Blocking in a worker thread | `Job` and `Msg` |
| Job manager | Hash slots and object pools | One map |
| Game event workers | Thread pool | Direct call in the core |
| Daemon list file | Written when it is absent | The template is a constant. The host writes the file. |
| Peer type name in a log | Read past the name table | `unknown` |
