# Bench: 100 000 sessions in `loadsim`

Date: 2026-11-26. Code: branch `int/loadsim`, commit `b168875`.

`loadsim` runs the service cores in one process. It has no sockets. Read section 6 before you use a number.

## 0. Rerun on a quiet host (current numbers)

Date: 2026-11-26 15:55. Code: `main` `784dea8` (with the `ClientDialect` seam, `r2019`, and 2 `SetCrypt` for each session). Same host and commands as sections 1 and 2. The 1-minute load at the start was 3.62 (`login`) and 3.81 (`lobbygate`). Each run was the only `loadsim` process. Sections 3 and 4 keep the first run (code `b168875`, other load on the host).

| Run | p50 | p99 | p999 | Max | Memory for each session (RSS delta) | Events for each second (wall) | Wall time |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `login` | 175 ns | 575 ns | 2.8 µs | 503 µs | 440 bytes | 951 391 | 1.7 s |
| `lobbygate` | 255 ns | 90 µs | 328 µs | 64 ms | 2 292 bytes, fake client included | 24 240 | 39.6 s |

| `lobbygate` item | Value |
| --- | --- |
| `SetCrypt` actions | 200 000 (2 for each session) |
| Script failures, bad frames, encrypt failures | 0, 0, 0 |
| Packet events: p50 / p99 / p999 | 351 ns / 98 µs / 262 µs |
| Crypt decrypt: p50 / p99 | 479 ns / 3.1 ms (the RSA decrypt of the hello, once for each session) |
| Core `Client` record | 40 bytes |
| Service crypt after the handshake | 752 bytes (heap) |

Change from the first run: `lobbygate` p999 1.2 ms → 328 µs, p99 98 µs → 90 µs, 2 329 → 2 292 bytes. `login` p99 639 → 575 ns. The p99 and p999 of `lobbygate` still come from the RSA decrypt of the hello. The max values (tens of ms) are single events. ❓ They can be OS scheduling: the 8 shard threads use all 8 cores.

## 1. Host

| Item | Value |
| --- | --- |
| CPU | 8 virtual cores, Intel Core (Haswell, no TSX), 1 thread for each core |
| RAM | 22 GiB (16 GiB available) |
| OS | Ubuntu 26.04.1 LTS, Linux 7.0.0-44-generic |
| Compiler | rustc 1.99.1, `--release` |
| Other load | Other agents used the host. See the load column in section 2. |

## 2. Commands

```text
export CARGO_BUILD_JOBS=2
cargo build --release -p loadsim
target/release/loadsim --sessions 100000 --shards 8 --seconds 30 --service login
target/release/loadsim --sessions 100000 --shards 8 --seconds 30 --service lobbygate
```

Each run was the only `loadsim` process. The runs started when the 1-minute load was below 4.

| Run | Load before (1 min, 5 min, 15 min) | Load after | Simulated time | Wall time | Exit code |
| --- | --- | --- | --- | --- | --- |
| `login` | 3.72, 6.38, 7.67 | 4.06, 6.41, 7.67 | 30 s | 1.857 s | 0 |
| `lobbygate` | 3.67, 6.21, 7.59 | 6.10, 6.54, 7.64 | 30 s | 45.26 s | 0 |

The clock is simulated (tick 1 ms, ramp 2 000 ms, seed 1). All 100 000 clients connect in the first 2 simulated seconds.

## 3. Run `login` (placeholder service)

`login` is not a C++ daemon. It has the load shape of a lobby core: state for each session, timers, and posts between shards. The packets are plain.

### 3.1 Steps of one fake client

| Step | Client | Service |
| --- | --- | --- |
| 1 | Connects | Sets a login timer |
| 2 | Sends `LOGIN_REQ` (account, name) | Posts to the shard of the account, gets the answer, sends `LOGIN_OK` |
| 3 | Sends `PING` at each 3 000 ms | Sends `PONG`, sets the idle timer again |

### 3.2 Time in `Service::handle`, for one event

| Event | Count | p50 ns | p99 ns | p999 ns | Max ns |
| --- | --- | --- | --- | --- | --- |
| accepted | 100 000 | 59 | 255 | 9 215 | 284 598 |
| message | 200 000 | 111 | 511 | 1 023 | 594 234 |
| packet | 1 066 751 | 207 | 639 | 2 303 | 80 715 |
| timer | 291 672 | 175 | 575 | 1 407 | 29 960 |
| start | 8 | 287 | 5 826 | 5 826 | 5 826 |
| stop | 8 | 143 | 284 | 284 | 284 |
| all | 1 658 439 | 191 | 639 | 4 607 | 594 234 |

### 3.3 Rate and memory

| Item | Value |
| --- | --- |
| Events for each wall second, 8 shards | 893 148 |
| Events for each second in the service, 1 shard | 4 924 105 |
| Sessions open and logged in at the end | 100 000 of 100 000 |
| Script failures, lost posts | 0, 0 |
| RSS before, after | 3 141 632 bytes, 47 230 976 bytes |
| RSS delta for each session | 440 bytes |
| Simulator record of one client (a part of the 440 bytes) | 12 bytes |

The earlier run of the lead gave p99 511 ns and 437 bytes. This run gives p99 639 ns (all events) and 440 bytes. The host had other load in the two runs.

## 4. Run `lobbygate` (the real `core_lobbygate::LobbyGate`)

The run uses the wire mode of the simulator. Each client packet is a crypted frame, as on a socket. The simulator does `frame_len`, `decrypt` and `encrypt` with the `PacketCrypt` of the session, as `net` does. The crypt time has its own rows. It is not in the `Service::handle` time.

### 4.1 Steps of one fake client

Source of the steps: `Client.exe` build 381 (`OnConnect` 0xc979f0; ping timer 0x5d28f0, 30.0 s).

| Step | Client sends | Crypt of the frame | Service answers |
| --- | --- | --- | --- |
| 1 | Connects | | The first crypt of the session (RSA) |
| 2 | `LobbyGate_HelloReq` (cmd 1): version 58, handshake data of 160 bytes | RSA 1024, public key of the server | `SetCrypt` (RSA 512, public key of the client), `LobbyGate_HelloOk` (cmd 2): 32 bytes, then `SetCrypt` (AES session key). The run of this report had the core before `334dfdf`: one `SetCrypt`, and the sim made the RSA 512 reply crypt. |
| 3 | `LobbyGate_ContentsRuleListReq` (cmd 106) | AES session key | `LobbyGate_ContentsRuleListOk` (cmd 107), 1 fragment |
| 4 | `LobbyGate_LoginWithNPTokenReq` (cmd 3): token, account | AES session key | Asks LobbyDaemon 2 times (see 4.2). Then `LobbyGate_LoginWithNPTokenOk` (cmd 4), 1 fragment. |
| 5 | `LobbyGate_PingReq` (cmd 9) at each 30 000 ms | AES session key | Nothing |

Facts about the fake client:

- The client does the real handshake. It makes a Diffie-Hellman secret of 64 bits for each connection. The two sides calculate the session key.
- All clients have the same RSA key pair, generator and prime. These are the throwaway test numbers of `crates/crypto/tests/data/kat.txt`.
- The first ping of a client comes at a random time in the 30 s after its login. This gives the ping rate of a server in steady state (sessions / 30 s). The run had 96 677 pings.
- The client script and the service run in the same threads. The wall time includes the client crypto.

### 4.2 The fake LobbyDaemon and the database stop

One `LinkScript` plays LobbyDaemon on shard 0. The frames on the link are plain.

| Core sends | Fake LobbyDaemon answers | Real LobbyDaemon needs |
| --- | --- | --- |
| Hello (cmd 1) | `HelloOk` (cmd 2): 1 world, 1 schedule record | Its world list |
| `InitSessionWithNPTokenReq` (cmd 6) | `InitSessionWithNPTokenOk` (cmd 7) with a new client key | The NP token check |
| `StartSessionWithNPTokenReq` (cmd 9) | `StartSessionWithNPTokenOk` (cmd 10): fixed bytes | The account from the database |

The script stops after step 4 (`LobbyGate_LoginWithNPTokenOk`). After that step the client sends only pings.

| Next client step (not done) | Why |
| --- | --- |
| World list (cmd 24, answer cmd 25) | No database is necessary. The step is not in the task. |
| Character list (cmd 27, answer cmd 28) | LobbyGate sends it to LobbyDaemon. LobbyDaemon reads the characters from the database. **The script stops here.** |

The answers to cmd 6 and cmd 9 are canned. The fake LobbyDaemon accepts each token. It does no database work.

### 4.3 Time in `Service::handle`, for one event

| Event | Count | p50 ns | p99 ns | p999 ns | Max ns |
| --- | --- | --- | --- | --- | --- |
| accepted | 100 000 | 103 | 2 815 | 16 383 | 110 305 |
| connected | 1 | 10 286 | 10 286 | 10 286 | 10 286 |
| message | 262 541 | 239 | 22 527 | 1 048 575 | 8 607 097 |
| packet | 596 678 | 319 | 106 495 | 1 179 647 | 21 610 945 |
| start | 8 | 223 | 6 773 | 6 773 | 6 773 |
| stop | 8 | 71 | 200 | 200 | 200 |
| all | 959 236 | 255 | 98 303 | 1 179 647 | 21 610 945 |

Time of the session crypt, for one packet (not in the table above):

| Crypt call | Count | p50 ns | p99 ns | p999 ns | Max ns |
| --- | --- | --- | --- | --- | --- |
| `decrypt` (client to service) | 396 677 | 479 | 3 670 015 | 6 291 455 | 35 754 486 |
| `encrypt` (service to client) | 300 000 | 703 | 61 439 | 1 179 647 | 24 088 524 |

How to read these rows:

- The p50 values are the AES packets (rule list, login, ping).
- The p99 values are the handshake. About 1 of 4 `decrypt` calls is a hello (RSA, private key of the server, about 3 ms). 1 of 3 `encrypt` calls is the hello reply (RSA, public key of the client, about 0.06 ms). 1 of 6 packet events is `HelloReq`: the handler makes the Diffie-Hellman key (about 0.1 ms).
- The RSA and Diffie-Hellman arithmetic is constant time for the secret exponent. It is slow by design.
- The p999 and max values (1 ms to 36 ms) are longer than the work. ❓ The probable cause is the other load on the host: 8 shard threads on 8 cores, load above 3. This run does not prove it.
- The home shard (shard 0) gets each LobbyDaemon packet and each login message of the other shards.

### 4.4 Rate and memory

| Item | Value |
| --- | --- |
| Events for each wall second, 8 shards | 21 194 |
| Events for each second in the service, 1 shard | 108 080 |
| Sessions open and logged in at the end | 100 000 of 100 000 |
| Script failures, lost posts, bad frames, encrypt failures | 0, 0, 0, 0 |
| `SetCrypt` actions | 100 000 (core before `334dfdf`). Section 0 measures the core with 2 for each session (200 000). |
| RSS before, after | 3 338 240 bytes, 236 294 144 bytes |
| RSS delta for each session | 2 329 bytes |

The wall rate is low because the 100 000 RSA handshakes come in 2 simulated seconds. The handshake and the client crypto use most of the 45 s.

Table bytes for each session (`size_of`, not measured):

| Record | Bytes | In a real server |
| --- | --- | --- |
| Core: `Client` record in `ClientTable` (source: core test `client_size_is_small`) | 40 | Yes |
| Service side: `SessionPacketCrypt` (heap, after the handshake) | 752 | Yes |
| Service side: `HandshakePacketCrypt` (heap, from the accept to the end of the handshake only) | 2 608 | Yes, for a short time |
| Fake client: `SessionPacketCrypt` (heap) | 752 | No |
| Fake client: simulator record with the script state | 32 | No |

How to read the 2 329 bytes:

- The RSS delta includes the fake client (784 bytes) and the service side (792 bytes) of the table.
- The other bytes (about 750) are the key maps of the home shard, the buffers of the simulator, the heap overhead, and pages that the heap keeps after the handshake peak.
- An estimate for the service side with no fake client: about 1 500 bytes for each session. ❓ This is the RSS delta minus the fake client rows. It is not a measurement of the core alone.

## 5. Checks

| Check | Result |
| --- | --- |
| `cargo test -p loadsim` | 38 tests (27 unit, 9 simulator, 2 doc). All pass. |
| Handshake against the test vectors | `open_reply` gives `hs_reply_plain` from `hs_reply_wire`. The two sides get the same session key. |
| Bad frame | The session closes with `CloseReason::BadFrame`. The core gets no packet event. |

## 6. What the numbers do not cover

| Not covered | Effect |
| --- | --- |
| Sockets, the kernel, TLS or TCP buffers | A real session has kernel socket buffers (some thousands of bytes for each socket). The RSS here has none. |
| `net`: the session table, the receive buffer and the send queue of each session, the frame parser | Not in the memory number. Not in the time rows. |
| `runtime`: the event loop, wake-ups, system calls | The simulator calls `Service::handle` directly. |
| Queues between real threads under back-pressure | The simulator gives each post in the next tick. No post waited in these runs. |
| A real LobbyDaemon and its database | Canned answers. No latency on the link. |
| Client steps after the login (world list, character list, world enter) | Not run. See 4.2. |
| The idle watcher (`max-idle-time` 300 s, scan each 5 s) and the cooldown timer | The run has 30 simulated seconds. The core set no timer. |
| Closes and reconnects | Each client stays connected. |
| A quiet host | The host had other load. The high percentiles can be too high. |
| Real time | The clock is simulated. The wall rate is not the rate of a server with real clients. |
| Counting of heap bytes | `loadsim` has `forbid(unsafe_code)` and no counting allocator. The memory number is the RSS of the process. |
