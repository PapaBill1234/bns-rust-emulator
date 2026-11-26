//! Random bytes. The host gives a CSPRNG. A test gives a fixed sequence, so a
//! test or a replay gives the same output each time.

/// A source of random bytes. PDB: the C++ code uses `prng` (BloodCrypto).
pub trait Entropy {
    /// Fills `dst` with random bytes.
    fn fill(&mut self, dst: &mut [u8]);

    /// Gives one random `u64`.
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill(&mut b);
        u64::from_le_bytes(b)
    }
}

/// A fixed, fast sequence (SplitMix64). For tests, replay and load tests only.
/// It is not secure. Never use it for keys in production.
#[derive(Clone, Debug)]
pub struct SeqEntropy(pub u64);

impl SeqEntropy {
    fn step(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl Entropy for SeqEntropy {
    fn fill(&mut self, dst: &mut [u8]) {
        for chunk in dst.chunks_mut(8) {
            let v = self.step().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
}
