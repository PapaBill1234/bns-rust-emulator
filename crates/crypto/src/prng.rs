//! The BloodCrypto random generator: AES-128 counter mode with a
//! RIPEMD-160 state.
//!
//! C++ source: `BloodCrypto/math/prng/prng.cpp` (`Prng`).
//!
//! | C++ | Rust |
//! | --- | --- |
//! | One `Prng` for each thread (`Prng::_Instance`) | One `Prng` for each owner (a handshake crypt). No global state. |
//! | `setSeed` reads 128 bytes from `rand()` (seed = time) | [`Prng::from_entropy`] reads 128 bytes from the host `Entropy`. |
//!
//! // BUG(fixed): Prng::setSeed (LobbyGate 0x35d60) seeds from `rand()`, and
//! // `CryptoKey::Initialize` seeds `rand()` from the time. An attacker can
//! // guess the seed. Fix: the seed comes from the host CSPRNG.
//! // Client sees: same (random bytes).

use contract::Entropy;

use crate::ctr::Ctr;
use crate::error::CryptoError;
use crate::ripemd160;

/// The seed size that `Prng::setSeed` uses.
pub const SEED_SIZE: usize = 128;

/// A random byte generator. PDB: `Prng` (`_state[20]`, `_ctr`, `_aes`).
#[derive(Clone, Debug)]
pub struct Prng {
    state: [u8; ripemd160::SIZE],
    ctr: Ctr,
}

impl Drop for Prng {
    fn drop(&mut self) {
        self.state = core::hint::black_box([0; ripemd160::SIZE]);
    }
}

impl Prng {
    /// Makes a generator from a 128 byte seed. The state starts at 20 zero bytes.
    ///
    /// PDB: `Prng::Initialize` + `Prng::setSeed` (0x35d60).
    pub fn from_seed(seed: &[u8; SEED_SIZE]) -> Result<Self, CryptoError> {
        let state = [0u8; ripemd160::SIZE];
        let mut prng = Self {
            state,
            ctr: Ctr::setup(&state, &state)?,
        };
        prng.reseed(seed)?;
        Ok(prng)
    }

    /// Mixes a new seed into the state and starts the key stream again.
    ///
    /// PDB: `Prng::setSeed` (0x35d60) with `Prng::addEntropy` (0x35e10).
    /// The new state is `RIPEMD160(state || seed)`. The state is the AES key
    /// (first 16 bytes) and the start counter (first 16 bytes).
    pub fn reseed(&mut self, seed: &[u8; SEED_SIZE]) -> Result<(), CryptoError> {
        let mut buf = [0u8; ripemd160::SIZE + SEED_SIZE];
        let (head, tail) = buf.split_at_mut(ripemd160::SIZE);
        head.copy_from_slice(&self.state);
        tail.copy_from_slice(seed);
        self.state = ripemd160::digest(&buf);
        buf = core::hint::black_box([0; ripemd160::SIZE + SEED_SIZE]);
        let _ = buf;
        self.ctr = Ctr::setup(&self.state, &self.state)?;
        Ok(())
    }

    /// Makes a generator with a seed from the host.
    pub fn from_entropy(entropy: &mut dyn Entropy) -> Result<Self, CryptoError> {
        let mut seed = [0u8; SEED_SIZE];
        entropy.fill(&mut seed);
        let r = Self::from_seed(&seed);
        seed = core::hint::black_box([0; SEED_SIZE]);
        let _ = seed;
        r
    }

    /// Fills `buffer` with random bytes. PDB: `Prng::Generate` (LobbyGate 0x5A520).
    pub fn generate(&mut self, buffer: &mut [u8]) {
        buffer.fill(0);
        self.ctr.apply(buffer);
    }
}
