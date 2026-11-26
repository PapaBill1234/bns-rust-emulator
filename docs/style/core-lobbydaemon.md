# core-lobbydaemon: style and choices

This file gives the choices of the crate `core-lobbydaemon` and the patterns that a later agent must copy.
The source is bns-lift `src/Server/LobbyDaemon`. The addresses are from `LobbyDaemon.exe`.

## 1. Module map

One module per C++ `.cpp` file (STYLE R11).

| Module | C++ source | Content |
| --- | --- | --- |
| `lib.rs` | `LobbyDaemon.cpp`, glue | `Config`, `Msg`, `Job`, `Env`, `LobbyDaemon`, event dispatch |
| `packets.rs` | `LobbyLobbyGatePacket*.h` | Packet types (R1/R7), `Id128`, fail reasons |
| `lobby_predefine.rs` | `LobbyPredefine.h` | `CliState` and its names |
| `lobby_gate_channel.rs` | `LobbyGateChannel*.cpp` | The gate directory |
| `lobby_lobby_gate_packet_handler.rs` | `LobbyLobbyGatePacketHandler.cpp` | `packet_handler`, `GateRequest`, handlers |
| `cli_session.rs`, `cli_session_table.rs` | `CliSession*.cpp` | Session, presence, indexes |
| `character.rs` | `Character.cpp` | Character data and `fetch_*` |
| `lobby_job.rs` | `LobbyJob.cpp`, `CliSessionJob.cpp`, `LobbyJobManager.cpp` | Job base and job table |
| `*_job.rs` | one `*Job.cpp` each | One C++ job class each |
| `lobby_token.rs` | `LobbyToken.cpp` | Token desk |
| `lobby_db.rs` | DB calls | `LobbyStore`, `LobbyDbRunner`, `MemoryLobbyStore` |
| `tests.rs` | - | Event tests and flow tests |

## 2. Shards

| Item | Rule |
| --- | --- |
| Owner of an account | `LobbyDaemon::owner_shard(shard, &account_id)` (uses `ShardInfo::owner_of`) |
| Cli-key | `shard_key(shard, counter)`: the shard id is in the 16 high bits, the counter in the 48 low bits |
| Job id, token key | The same layout as the cli-key |
| Route of a gate request | `shard_of_key(req.clikey())`; no table lookup, no lock |
| Gate directory | Each shard has a copy. `Msg::LobbyGateUp` and `Msg::LobbyGateDown` go to `Address::AllShards` |
| Reply to a gate | `LobbyGateChannel::send_*(cx, ..)`: local `cx.send` if the gate session is on this shard, else `Msg::GateFrame` to `Address::SessionOwner(gate)` |

Why: a gate packet has the cli-key but not the account id. The key must give the shard without a lookup.
The session gets its key on the owner shard of its account, so the two rules agree.

```rust
let req = GateRequest::decompose(frame)?;          // decode on the shard of the gate session
let owner = shard_of_key(req.clikey());
if owner == cx.shard.id {
    self.handle_gate_request(cx, lgate, req);
} else {
    cx.post(Address::Shard(owner), Msg::LobbyGate { lgate, req });
}
```

Two gates with the same wid can do their hello on two shards at the same time. The rule: the gate with the
smaller `SessionId::raw()` stays. The shard that owns the other gate closes it.

## 3. The job pattern (copy this)

A C++ `*Job` class becomes three parts.

| C++ | Rust |
| --- | --- |
| `LobbyJob` base (`_id`, `_state`, `_lastState`, def) | `struct LobbyJob` with `transit` |
| `class XJob : CliSessionJob` with its members | `struct XJob` with the members, one variant of `CliSessionJobKind` |
| State enum of the class | `i32` consts on `XJob` (`INIT`, ..., `FIN`), the same numbers as the PDB |
| Task ids | `i32` consts `TASK_*`, the same numbers as the PDB |
| `virtual work(task, param)` | `XJob::work(&mut self, job, owner, env, task, ..) -> bool` |
| State function (`init`, `logout`, ...) | A private method with the same name, one per state function |
| `LobbyJobManager` map | `LobbyJobManager { jobs: BTreeMap<u64, CliSessionJob> }` |
| Async call (DB, NP, world) | A `contract` `Job` or a packet; the answer calls `execute_job(jobid, TASK_*_OK / _FAIL / _EXPIRE)` |

Rules:

- Keep the state numbers and the task numbers. The logs print them.
- `work` keeps the C++ fall-through form: after a state function, set `task = 0` and test the next state.
- A job goes into the table only if its first step returns `JobDone` (it waits). `JobFin` drops it.
- The job gets its owner as `&mut CliSession`. It gets all other things through `Env` (`cx`, `config`, `index`, `gates`).
- A job does not remove its owner. It sets `owner.deleted`. The job table removes the session after the step.
- A job with no owner runs on a tombstone session in state 6.0. This keeps the C++ "already fin" branches.
- Use `job_log!(level, job, owner, "C++ text", key = value)`. It adds the job id, type and state fields.

```rust
impl LogoutJob {
    pub const INIT: i32 = 0;
    pub const LOGOUT: i32 = 1;
    pub const FIN: i32 = 2;
    pub const TASK_INIT: i32 = 9;

    pub fn work(&mut self, job: &mut LobbyJob, owner: &mut CliSession, env: &mut Env<'_, '_>, mut task: i32) -> bool {
        let mut result = false;
        if job.state == Self::INIT && task == Self::TASK_INIT {
            result = self.init(job, owner);
            task = 0;
        }
        if job.state == Self::LOGOUT && task == 0 {
            return self.logout(job, owner, env);
        }
        result
    }
}

// Start of a job from a handler:
let kind = CliSessionJobKind::Logout(LogoutJob::new(Some(lgate), false));
self.start_job(cx, clikey, kind, LogoutJob::TASK_INIT);
```

To add a job: write `x_job.rs`, add a variant to `CliSessionJobKind`, add its arm in `CliSessionJob::execute`.

## 4. Database work

| Part | Item |
| --- | --- |
| Request | A `Job` variant (plain data, `Copy`) |
| Trait | `LobbyStore` (one method per stored procedure) |
| Runner | `LobbyDbRunner<S: LobbyStore>` implements `JobRunner<LobbyDaemon>` |
| Test store | `MemoryLobbyStore` |

The two jobs that exist (`UpdateLastLogout`, `UpdateLastPlayEnd`) have no answer in the C++, so the runner
returns `None`. A job with an answer must return a `Msg` with the job id and the task id.

## 5. Handlers

- A handler returns `bool` as in the C++. `false` from `packet_handler` closes the gate session. The crate has no
  `HandlerError`: the C++ has only this one result, and each fail path sends its own fail packet.
- The fail reasons are `LobbyLobbyGateFailReason` consts. Do not write numbers in handlers.
- A handler whose C++ body is not lifted has a `❓` doc line and does the smallest safe thing. See section 8.
- A command that has a slot in the C++ table but no port logs "handler not ported" and sends nothing.

## 6. Stand-ins and Config

`Config` is plain data. It holds listener ids, link ids, the reserved wid ranges, the grade flags, the token
life time and `start_unix_time`.

| Stand-in | For | Until |
| --- | --- | --- |
| `Config::start_unix_time` + `cx.now` | Wall clock (`_time64`) | Contract has a wall clock |
| `packets::Id128` | `shared` 128-bit id | Step 3 merge |
| Single-fragment writer in `packets.rs` | bloodlib `FragmentPacket` | Step 3 merge |
| `insert_cli_session`, `issue_leave_game_world_token` | NP-token login, world leave | Their C++ is lifted |

## 7. Tests

- Name: `<pdb_function>_<case>`.
- `tests::daemon(&config)` gives a daemon with one gate after hello. `tests::seed(h, state, presence)` adds a session.
- Compare full `Vec<Recorded>` values. Build the expected packet with `send(session, &Packet { .. })`.
- `tests::drive(h, |daemon, cx| ..)` runs code that needs a `Cx` and returns the actions. Use it for job
  branches that no lifted handler can reach.
- `tests::route(shards, from, rec)` delivers posts between harnesses. Use it for multi-shard tests.

## 8. Open questions (`❓`)

| Place | Question |
| --- | --- |
| `handle_lobby_lobby_gate_hello_req` | C++ body is a stub. Fail codes 0xA, 0xB, 0xE are from the LobbyGate side. World list not sent |
| Init / Start with lobby token handlers | C++ bodies not lifted. They follow the lifted job handlers |
| `handle_lobby_lobby_gate_lost_connection_notify` | C++ body not lifted. It starts `LogoutJob(close = false)` |
| `LobbyTokenDesk::verify` | C++ 0x96fb0 not lifted. Smallest safe check; a token works one time |
| `on_close` | `CliSessionManager::OnCloseLobbyGateChannel` (0x3cbd0) not lifted. Sessions of a closed gate stay |
| `kick` | C++ callers not lifted. The entry runs task 1, then task 0 |
| `KickJob` response | The senders to NP and manage are stubs. The result is only logged |
| Close mode after a handler fail | `Abort` chosen |
| Fragment packets | A payload above one fragment gives SYSTEM_ERROR |
