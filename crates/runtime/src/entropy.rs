//! Random bytes from the operating system.

use contract::Entropy;

// LIFT: buffer size. One system call gives the bytes for many small requests.
const BUF: usize = 256;

/// The [`Entropy`] of a shard. It reads the system CSPRNG in blocks.
pub(crate) struct OsEntropy {
    buf: [u8; BUF],
    pos: usize,
}

impl OsEntropy {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; BUF],
            pos: BUF,
        }
    }
}

/// Fills `dst` from the system. A daemon must not continue with weak keys, so
/// a failure of the system CSPRNG stops the process.
fn os_fill(dst: &mut [u8]) {
    if let Err(e) = getrandom::fill(dst) {
        tracing::error!(error = %e, "the system random source failed; abort");
        std::process::abort();
    }
}

impl Entropy for OsEntropy {
    fn fill(&mut self, dst: &mut [u8]) {
        if dst.len() > BUF {
            os_fill(dst);
            return;
        }
        if BUF - self.pos < dst.len() {
            os_fill(&mut self.buf);
            self.pos = 0;
        }
        let end = self.pos + dst.len();
        if let Some(src) = self.buf.get_mut(self.pos..end) {
            dst.copy_from_slice(src);
            // Used bytes do not stay in memory.
            src.fill(0);
        }
        self.pos = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_gives_different_bytes() {
        let mut e = OsEntropy::new();
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        e.fill(&mut a);
        e.fill(&mut b);
        assert_ne!(a, b);
        let mut big = [0u8; 1000];
        e.fill(&mut big);
        assert!(big.iter().any(|&x| x != 0));
        for _ in 0..100 {
            let _ = e.next_u64();
        }
    }
}
