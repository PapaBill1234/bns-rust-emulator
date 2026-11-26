//! The send queue of one socket, and the buffer pool of one shard.
//!
//! An idle socket has no buffer. The queue takes a buffer from the pool for
//! the first bytes and gives it back when all bytes are sent. So 100 000 idle
//! sessions use no send memory, and the steady state does not allocate.

// LIFT: sizes. A new pool buffer holds some small frames. A large buffer does
// not go back to the pool, so one burst does not pin memory.
const BUF_INITIAL: usize = 4 * 1024;
const BUF_KEEP_MAX: usize = 64 * 1024;
const POOL_MAX: usize = 256;

/// Free send buffers of one shard.
#[derive(Default)]
pub(crate) struct BufPool {
    free: Vec<Vec<u8>>,
}

impl BufPool {
    fn take(&mut self) -> Vec<u8> {
        self.free.pop().unwrap_or_else(|| Vec::with_capacity(BUF_INITIAL))
    }

    /// Takes a buffer back. It drops a buffer that is too large or not necessary.
    pub(crate) fn give(&mut self, mut buf: Vec<u8>) {
        if buf.capacity() != 0 && buf.capacity() <= BUF_KEEP_MAX && self.free.len() < POOL_MAX {
            buf.clear();
            self.free.push(buf);
        }
    }
}

/// Bytes that wait for the socket. The byte limit is the job of the caller.
#[derive(Default)]
pub(crate) struct SendQueue {
    buf: Vec<u8>,
    head: usize,
}

impl SendQueue {
    /// The number of bytes that wait.
    pub(crate) fn len(&self) -> usize {
        self.buf.len() - self.head
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The bytes to write next.
    pub(crate) fn pending(&self) -> &[u8] {
        self.buf.get(self.head..).unwrap_or(&[])
    }

    /// Appends bytes.
    pub(crate) fn push(&mut self, bytes: &[u8], pool: &mut BufPool) {
        if self.buf.capacity() == 0 {
            self.buf = pool.take();
        }
        // Reuse the sent part when it is the larger part: the move is small.
        if self.head != 0 && self.head >= self.buf.len() / 2 {
            self.buf.drain(..self.head);
            self.head = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Marks `n` bytes as sent. Gives the buffer back when the queue is empty.
    pub(crate) fn consume(&mut self, n: usize, pool: &mut BufPool) {
        self.head = (self.head + n).min(self.buf.len());
        if self.head == self.buf.len() {
            self.head = 0;
            pool.give(core::mem::take(&mut self.buf));
        }
    }

    /// Drops all bytes and gives the buffer back.
    pub(crate) fn release(&mut self, pool: &mut BufPool) {
        self.head = 0;
        pool.give(core::mem::take(&mut self.buf));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_consume_keeps_order() {
        let mut pool = BufPool::default();
        let mut q = SendQueue::default();
        assert!(q.is_empty());
        q.push(b"hello ", &mut pool);
        q.push(b"world", &mut pool);
        assert_eq!(q.pending(), b"hello world");
        q.consume(8, &mut pool);
        assert_eq!(q.pending(), b"rld");
        q.push(b"!", &mut pool);
        assert_eq!(q.pending(), b"rld!");
        assert_eq!(q.len(), 4);
        q.consume(4, &mut pool);
        assert!(q.is_empty());
    }

    #[test]
    fn empty_queue_gives_buffer_back() {
        let mut pool = BufPool::default();
        let mut q = SendQueue::default();
        q.push(&[1; 100], &mut pool);
        assert_eq!(pool.free.len(), 0);
        q.consume(100, &mut pool);
        assert_eq!(pool.free.len(), 1);
        assert_eq!(q.buf.capacity(), 0);
        q.push(&[2; 10], &mut pool);
        assert_eq!(pool.free.len(), 0);
        q.release(&mut pool);
        assert_eq!(pool.free.len(), 1);
        assert!(q.is_empty());
    }

    #[test]
    fn large_buffer_does_not_go_to_pool() {
        let mut pool = BufPool::default();
        let mut q = SendQueue::default();
        q.push(&vec![0; BUF_KEEP_MAX * 2], &mut pool);
        q.consume(BUF_KEEP_MAX * 2 + 5, &mut pool);
        assert!(q.is_empty());
        assert_eq!(pool.free.len(), 0);
    }
}
