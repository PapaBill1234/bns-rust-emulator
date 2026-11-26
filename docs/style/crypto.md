# Style: crate `crypto`

Read `STYLE.md` first. This file gives the choices of this crate and the patterns to copy.

C++ source: `src/library/CryptoLib`, `src/library/BloodPacketCrypt`, and the buffer handlers of `src/Server/BloodLib`.

## 1. Choices

| Choice | Why |
| --- | --- |
| One Rust type for each C++ crypt class. Each type has the `contract::PacketCrypt` trait. | `net` holds a `Box<dyn PacketCrypt>` for each session. A core changes it with `Action::SetCrypt`. |
| The frame rules of `ClientPacketBufferHandler::ToPacket` are in `frame_len` of each crypt type. | `net` can find the frame end with no knowledge of the format. A wrong code closes the session before the body arrives. |
| All primitives are in this crate, in pure Rust (AES-128, CTR, Blowfish, RIPEMD-128/160, MGF, OAEP, RSA, Dh, BigInteger, Prng). | The C++ primitives are not standard in some places (section 4). A library crate gives different bytes. |
| Random data comes from `&mut dyn contract::Entropy`. | A test gives `SeqEntropy` and gets the same bytes each time. The C++ code uses the system and `rand()`. |
| `unsafe` only in `aes128.rs` (AES-NI). | The lint `undocumented_unsafe_blocks` is an error. Each block has `// SAFETY:`. |
| Known answers come from the C++ lift. They are text in `tests/data/kat.txt`. | The tests prove that Rust = C++ for each primitive and each frame type. No binary is in the repo. |
| A key is cleared on `Drop`. `Debug` never prints a key. | A log line or a panic message cannot leak a key. |
| No allocation for each packet. `decrypt` works in place on `wire`. `encrypt` appends to `out`. | STYLE rule: no heap work on the hot path. RSA (handshake only) allocates. |

## 2. Crypt types

| Rust type | C++ class | Header (u16) | Decrypt | Encrypt | User |
| --- | --- | --- | --- | --- | --- |
| `NoPacketCrypt` | `NoPacketCrypt` | size, top 2 bits 0 | copy | copy | tests, tools |
| `HandshakePacketCrypt` | `HandshakePacketCrypt` | code 4 or 5 `<< 12`, size / 4 | RSA, server key | RSA, client key; plain for `PARAM_HANDSHAKE_FAIL` | first packets of a client |
| `SessionPacketCrypt` | `SessionPacketCrypt` | code 8..11 `<< 12`, size / 4 | AES-128 CTR | AES-128 CTR, code 8 or 9 | client session |
| `BroadcastPacketCrypt` | `BroadcastPacketCrypt` | code 12..14 | never (`INVALID_CODE`) | AES-128 CTR, key of the server | packets for many clients |
| `TrustedPacketCrypt` | `TrustedPacketBufferHandler` | none: `[size u16][cmd u16][body]` | copy | copy | daemon links |

Limits: a frame has at most `MAX_SIZE` (4000) bytes. A larger size gives `CryptError::TOO_LARGE_PACKET`.

## 3. The handshake call of a core

The host makes one `HandshakeServer` from the key blob of its configuration. A core does these calls:

| Event | Core code |
| --- | --- |
| Session accepted | `out.set_crypt(sid, server.initial_crypt(entropy)?)` |
| Hello packet, good | `let a = server.accept(hello.param, entropy)?;` `out.set_crypt(sid, a.reply_crypt);` `out.send(sid, reply with a.reply_param());` `out.set_crypt(sid, a.session_crypt);` |
| Hello packet, bad | `out.set_crypt(sid, server.fail_crypt(entropy)?);` `out.send(sid, fail reply);` `out.close(sid)` |

```rust
// The order is the contract: SetCrypt changes the format from the next frame.
let a = self.handshake.accept(param, entropy)?;
out.push(Action::SetCrypt { session, crypt: a.reply_crypt });      // reply goes out with RSA, code 5
out.push(Action::Send { session, frame: reply(a.reply_param()) });
out.push(Action::SetCrypt { session, crypt: a.session_crypt });    // all later frames: AES, code 8
```

`accept` gives an error for bad peer data. The core then uses the "bad" row. It never panics.

## 4. PARITY list (do not "fix" these)

| Place | Behaviour | Why it stays |
| --- | --- | --- |
| `ripemd128.rs`, `ripemd160.rs` | The tail of a message whose size is not a multiple of 64 is not standard. | The client has the same code. A standard digest breaks OAEP. |
| `mgf.rs` | The mask repeats each 16 bytes. | Same. |
| `big_integer.rs` | `exp_mod` is the C++ algorithm. The C++ code is wrong for a modulus above 1024 bits. | The servers use 1024 bits. The Rust code refuses a larger key. |
| `broadcast_packet_crypt.rs` | Compress type 1 (zlib) always falls back to code 12. | The lift has a stub for zlib. |

## 5. Patterns to copy

### 5.1 A new crypt type

```rust
/// PDB: `FooPacketCrypt` (`_key`, `_index`).
pub struct FooPacketCrypt { .. }

impl PacketCrypt for FooPacketCrypt {
    fn name(&self) -> &'static str { "foo" }

    /// PDB: `ClientPacketBufferHandler::ToPacket` (LobbyGate 0x219A0), the code test.
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let Some(header) = read_header(head) else { return Ok(None) };   // not enough bytes yet
        enc_frame_len(header, &[code::FOO])                              // checks code and MAX_SIZE
    }

    /// PDB: `FooPacketCrypt::Decrypt` (0x...).
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _scratch: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        let data = wire.get_mut(2..).ok_or(CryptError::INVALID_PARAM)?;  // never index peer data
        ..
        packet_to_plain(data)                                            // checks the inner size field
    }
}
```

### 5.2 Peer data: `get`, not index

```rust
// Bad: panics on a short packet.
let size = u16::from_le_bytes([data[0], data[1]]);

// Good:
let size = data.first_chunk::<2>().map(|b| u16::from_le_bytes(*b)).ok_or(CryptError::INVALID_PARAM)?;
```

### 5.3 Error codes

Use the PDB code. `contract::CryptError` has 5 of them. The others are in `packet_crypt::err_code` until the contract has them.

```rust
return Err(CryptError { code: err_code::FAILED_KEYGEN });
```

### 5.4 A fixed C++ bug

```rust
// BUG(fixed): 0x4cf30: a packet with a size field below 4 makes a negative body size.
// Fix: INVALID_PARAM. Client sees: same (the client never sends it).
```

### 5.5 Tests

| Kind | File | Pattern |
| --- | --- | --- |
| Known answer | `tests/kat_primitives.rs`, `tests/packet_crypt.rs` | `let kat = Kat::load(); assert_eq!(out, kat.get("name"));` |
| Round trip | `tests/packet_crypt.rs` | encrypt with one object, decrypt with its peer |
| Frame edges | `tests/packet_crypt.rs` | 0, 1, 2 bytes; size 0; size 4000 and 4001; each wrong code |
| No panic | `tests/packet_crypt.rs` | `proptest!` with random `wire` for each type |

To add a known answer: add the call to the C++ generator in `/tmp/crypto-kat` (it builds the lift sources), run it, and add the `name = hex` line to `tests/data/kat.txt`. Commit only the text.

The RSA numbers in `kat.txt` are from a throwaway test key that `openssl` made for this file. They are not a server key. Never put a real key there: write `keyhere`.
