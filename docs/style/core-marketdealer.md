# core-marketdealer: style notes

Source: bns-lift `src/Server/Economy/MarketDealerDaemon`. Service type: `MarketDealerDaemon`.

## Modules

| C++ file | Module | Content |
| --- | --- | --- |
| `MarketDealerDaemon.cpp` | `market_dealer_daemon.rs` | service, `MarketDealerConfig`, `Msg`, `Job`, event entry, load, deferred queue |
| `AgentChannel.cpp` | `agent_channel.rs` | agent hello, agent dispatch, fragment input |
| `ManagerChannel.cpp`, `ManagerPacketHandler.cpp` | `manager_channel.rs`, `manager_packet_handler.rs` | manager hello, manager dispatch |
| `ManagementJobContext.cpp` | `management_job_context.rs` | management jobs |
| `SaleContext.cpp`, `BidContext.cpp`, `DeliveryContext.cpp` | `sale_context.rs`, `dealings.rs`, `delivery_context.rs` | contexts and their managers |
| `TimeoutEvent.cpp`, `Postman.cpp` | `timeout_timer.rs`, `postman.rs` | the two timers, delivery reports |
| `MarketDB.cpp` | `market_db.rs`, `store.rs` | `MarketDb` trait, `DbCall`, `DbOut`, job runner, `InMemoryMarketDb` |
| `JobContext.cpp` 0xb590 to 0xe4c0 | `sale_jobs.rs` | 5 sale jobs |
| `JobContext.cpp` 0xef60 to 0x12810 | `bid_jobs.rs` | 5 bid jobs |
| `JobContext.cpp` (rest) | `purchase_jobs.rs`, `retrieve_jobs.rs` | frames, no job yet |
| `Packet/*` | `packets.rs`, `fragment_packet.rs` | packets, fragment concatenater stand-in |

## Choices

| Choice | Why |
| --- | --- |
| Home shard 0 owns all market state. Other shards forward `Accepted`, `Packet` and `Closed` to shard 0 as `Msg`. | One job reads the sale, its bids and the deliveries together. A key split over `ShardInfo::owner_of` needs a lock over two shards. The C++ has one context map with a lock for each context. |
| A DB call is `Job::Db(DbCall)`. The result comes back as `Msg::Db`. | No blocking call in the core. |
| `busy: bool` on a context is the C++ `_lock`. | A C++ job holds the context lock during the DB call. The flag keeps a second job off the context until the DB result is applied. |
| A request on a busy context gives `Handled::Busy`. The dispatch keeps the request in the deferred queue. Each DB completion replays the queue. | The C++ thread waits on the lock. The core cannot wait. |
| The queue has a limit: `MAX_DEFERRED` (4096). Over the limit, the session closes. | A peer must not grow the memory with no limit. |
| Wall clock = `Config::start_time + cx.now / 1000`. | The core has no clock. The host gives the start time. |
| Timer token = `(TimerClass << 32) \| TimerId`. `TIMEOUT_TIMER` = class 1, `DELIVERY_TIMER` = class 2. | Same layout as the C++ `TimerClass` and `TimerId`. |
| A handler error closes the session with `CloseMode::Graceful`. | C++ `Close(false)`. |
| A decode error (`Initialize` fails) gives a log line only. No reply, no close. | Same as the C++ job. |
| All arithmetic on peer values uses `saturating_add`. Mark: `// PARITY:`. | No panic on peer data. The C++ wraps. |
| The job struct holds all values that step 3 needs. | Step 3 runs after other requests. It must not read the request again. |
| A large job is in a `Box` in the `DbCall`. | Lint `large_enum_variant`. One allocation for each DB call, not for each packet. |

## Timer tokens

| Token | Value | Period |
| --- | --- | --- |
| `TIMEOUT_TIMER` | `1 << 32` | `timeout_check_interval` |
| `DELIVERY_TIMER` | `2 << 32` | `delivery_check_interval` |

## How to add a job

A C++ job class has `Initialize`, `verifyParameter`, `handleJob`, `ReplySuccess` and `ReplyFailure`. The port has three steps.

```text
step 1 (shard 0)            step 2 (job thread)       step 3 (shard 0)
handle(): decode            run(): store trait call   done(): clear busy
  verifyParameter                                       apply the result
  checks of handleJob                                   ReplySuccess / ReplyFailure
  context.busy = true                                   replay the deferred queue
  cx.job(Job::Db(..)) ----> DbResult<Out> ----------->
```

Do these steps for a new job. `bid_jobs.rs` is the shortest full example.

| # | File | Work |
| --- | --- | --- |
| 1 | `packets.rs` | Add `Req`, `Ok` and `Fail`. Use `scalar_packet!` for fixed fields. Write the impls by hand for `WStr` fields. Give the C++ format string in the doc line. |
| 2 | `<group>_jobs.rs` | Add the job struct with the PDB member names. Add a variant to `<Group>DbCall` (session + job) and, if the call has out values, to `<Group>DbOut`. |
| 3 | `<group>_jobs.rs` | Add one method to the `<Group>Db` trait. Write it for `InMemoryMarketDb`. Call `self.begin("Name")?` first: the tests use it to count calls and to inject errors. |
| 4 | `<group>_jobs.rs` | Write the step 1 function. It gives `Result<DbCall, Stop>`. |
| 5 | `<group>_jobs.rs` | Add the arm in `handle`, `run` and `done`. Write the `*_done` function. It gives `Result<T, Reason>`. |
| 6 | `tests/<group>.rs` | One test for the check branches (a table of request and reason). One test for the DB results and the state after the Ok reply. |

Step 1 uses the helpers of `sale_jobs.rs`:

```rust
fn abandon_bid(svc: &mut MarketDealerDaemon, session: SessionId, body: &[u8]) -> Result<BidDbCall, Stop> {
    let req: MarketDealerAbandonBidReq = decompose(body)?;          // Stop::Decode: log only
    let fail = |reason| Stop::Fail(req.tid, reason);
    if req.sale_id <= 0 { return Err(fail(INVALID_PARAMETER)); }    // verifyParameter
    let context = locked_context(svc, req.sale_id, req.tid, NO_SUCH_SALE)?; // Stop::Busy if locked
    // ... the checks of handleJob, in the C++ order ...
    context.busy = true;                                             // last line before Ok
    Ok(BidDbCall::AbandonBid(session, job))
}
```

Rules for step 1:

- Keep the C++ order of the checks. The first failed check gives the reply.
- Set `busy` only when the function gives `Ok`. An `Err` after `busy = true` locks the context for all time.
- Do not change a context in step 1. Change it in step 3.

Step 3 clears the flag first, then reads the result:

```rust
fn register_bid_done(svc: &mut MarketDealerDaemon, job: &RegisterBidJob, result: DbResult<BidDbOut>) -> Result<(), Reason> {
    let context = unlock(svc, job.sale_id)?;                         // busy = false
    result.map_err(|error| db_failure(error, "RegisterBidJob::handleJob", None))?;
    // ... apply the result to the context ...
    Ok(())
}
```

`db_failure(error, what, Some(reason))` maps DB return value 2 to `reason`. All other errors give `MARKETDEALER_DB_ERROR`.

A job with a delivery calls `svc.add_and_deliver(cx, delivery)` in step 3. The report goes out before the Ok reply, as in the C++.

## Test pattern

```rust
let mut world = World::new(store());
let s = world.agent(1, 2);                       // hello on the agent port
world.store().fail_next = Some(DbError::Return(2));
let recs = world.send(s, &req);                  // runs the DB job and the completion
assert_eq!(fail_reason!(MarketDealerAbandonBidFail, recs, s), Reason::...);
```

`World::send` runs the packet, then each recorded job, then the `Msg::Db` result. Use `world.h.packet` direct to test the state between step 1 and step 3 (see `a_busy_sale_defers_the_bid_request`).

## Fixed bugs

| Address | Old behaviour | Fix |
| --- | --- | --- |
| 0xbe20, 0xe4c0, 0x12810 | Null context after a failed alloc. | The context is a value. |
| 0x109d0 | `RegisterBidJob` gives fail reason 39 (reserve bid) for a low price. | Reason 51. |

## Known limits

- A fragment command on a busy context is deferred as one frame. Its replay can replace a partial fragment input of the same session.
- `InMemoryMarketDb` keeps reservations in `SaleMem::reserved` and `BidMem::reserved`. It does not check the concurrent counts.
- `InMemoryMarketDb` reads `_saleDuration` as seconds. The unit in the DB procedure is open (❓).
