//! The bounded queues between shards, and to the job pool.
//!
//! | Queue | Writers | Reader | Full |
//! | --- | --- | --- | --- |
//! | Inbox of a shard | all shards, job threads, the host | the shard | A shard keeps the item in its local overflow list. A job thread or the host waits. |
//! | Job queue | all shards | the job threads | A shard keeps the job in its local overflow list. |
//!
//! While the overflow list of a shard is not empty, the shard does not read
//! sockets and does not accept. So the peers slow down and no message is
//! lost. The shard continues to drain its inbox, so two full shards cannot
//! stop each other.

use crate::reactor::Wake;
use contract::{Address, ListenerId, Origin, ShardId};
use core::net::SocketAddr;
use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
use crossbeam_channel::{Receiver, Sender, TrySendError};
use std::collections::VecDeque;
use std::sync::Arc;

/// Wakes one shard, with at most one system call for each sleep of the shard.
pub(crate) struct WakeCell {
    notified: AtomicBool,
    waker: Box<dyn Wake>,
}

impl WakeCell {
    pub(crate) fn new(waker: Box<dyn Wake>) -> Self {
        Self {
            notified: AtomicBool::new(false),
            waker,
        }
    }

    /// A writer calls this after it put an item into the inbox.
    pub(crate) fn notify(&self) {
        if !self.notified.swap(true, SeqCst) {
            self.waker.wake();
        }
    }

    /// Wakes the shard for a reason that is not in the inbox (shutdown).
    pub(crate) fn wake_now(&self) {
        self.notified.store(true, SeqCst);
        self.waker.wake();
    }

    /// The shard calls this before it drains the inbox. The order is
    /// important: an item that arrives after the drain sets the flag again
    /// and wakes the next poll.
    pub(crate) fn clear(&self) {
        self.notified.store(false, SeqCst);
    }
}

/// One item in the inbox of a shard. `K` is the socket type of the reactor.
pub(crate) enum Inbound<M, K> {
    /// A message for the stack.
    Message {
        /// The sender.
        from: Origin,
        /// The message.
        msg: M,
    },
    /// A socket that shard 0 accepted for this shard (`AcceptMode::Handoff`).
    Socket {
        /// The listener that took it.
        listener: ListenerId,
        /// The socket, not registered.
        socket: K,
        /// The peer address.
        peer: SocketAddr,
    },
}

/// The write end of the inbox of one shard.
pub(crate) struct Peer<M, K> {
    pub(crate) tx: Sender<Inbound<M, K>>,
    pub(crate) wake: Arc<WakeCell>,
}

/// One job on the job queue.
pub(crate) struct JobItem<J> {
    /// The shard that gets the result.
    pub(crate) origin: ShardId,
    pub(crate) job: J,
}

/// The queue ends of one shard.
pub(crate) struct Router<M, J, K> {
    me: ShardId,
    inbox: Receiver<Inbound<M, K>>,
    peers: Arc<[Peer<M, K>]>,
    jobs: Option<Sender<JobItem<J>>>,
    /// `overflow[shard]`: items that wait for space in the inbox of `shard`.
    overflow: Vec<VecDeque<Inbound<M, K>>>,
    job_overflow: VecDeque<J>,
    overflow_len: usize,
}

impl<M, J, K> Router<M, J, K> {
    pub(crate) fn new(
        me: ShardId,
        inbox: Receiver<Inbound<M, K>>,
        peers: Arc<[Peer<M, K>]>,
        jobs: Option<Sender<JobItem<J>>>,
    ) -> Self {
        let overflow = peers.iter().map(|_| VecDeque::new()).collect();
        Self {
            me,
            inbox,
            peers,
            jobs,
            overflow,
            job_overflow: VecDeque::new(),
            overflow_len: 0,
        }
    }

    /// True while an item waits in the overflow list. The shard then stops
    /// its socket reads.
    pub(crate) fn is_congested(&self) -> bool {
        self.overflow_len != 0
    }

    pub(crate) fn overflow_len(&self) -> usize {
        self.overflow_len
    }

    pub(crate) fn inbox_len(&self) -> usize {
        self.inbox.len()
    }

    /// Takes one item from the inbox.
    pub(crate) fn try_recv(&mut self) -> Option<Inbound<M, K>> {
        self.inbox.try_recv().ok()
    }

    /// Sends a message to its target shards.
    pub(crate) fn post(&mut self, to: Address, msg: M)
    where
        M: Clone,
    {
        let from = Origin::Shard(self.me);
        match to {
            Address::Shard(shard) => self.push(shard, Inbound::Message { from, msg }),
            Address::SessionOwner(session) => self.push(session.shard(), Inbound::Message { from, msg }),
            Address::AllShards => {
                let count = u16::try_from(self.peers.len()).unwrap_or(u16::MAX);
                for shard in 1..count {
                    self.push(
                        ShardId(shard),
                        Inbound::Message {
                            from,
                            msg: msg.clone(),
                        },
                    );
                }
                self.push(ShardId(0), Inbound::Message { from, msg });
            }
        }
    }

    /// Puts an item into the inbox of `to`, or into the overflow list.
    pub(crate) fn push(&mut self, to: ShardId, item: Inbound<M, K>) {
        let index = usize::from(to.0);
        let (Some(peer), Some(waiting)) = (self.peers.get(index), self.overflow.get_mut(index)) else {
            tracing::warn!(shard = to.0, "post to a shard that does not exist; dropped");
            return;
        };
        // Keep the order: nothing passes an item that waits.
        if !waiting.is_empty() {
            waiting.push_back(item);
            self.overflow_len += 1;
            return;
        }
        match peer.tx.try_send(item) {
            Ok(()) => {
                // This shard looks at its own inbox before each sleep.
                if to != self.me {
                    peer.wake.notify();
                }
            }
            Err(TrySendError::Full(item)) => {
                waiting.push_back(item);
                self.overflow_len += 1;
            }
            // The target shard stopped. Its messages have no reader.
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Gives a job to the job pool, or puts it into the overflow list.
    pub(crate) fn job(&mut self, job: J) {
        let Some(jobs) = &self.jobs else {
            tracing::error!("the stack gave a job, but the config has no job threads; dropped");
            return;
        };
        if !self.job_overflow.is_empty() {
            self.job_overflow.push_back(job);
            self.overflow_len += 1;
            return;
        }
        match jobs.try_send(JobItem { origin: self.me, job }) {
            Ok(()) => {}
            Err(TrySendError::Full(item)) => {
                self.job_overflow.push_back(item.job);
                self.overflow_len += 1;
            }
            Err(TrySendError::Disconnected(_)) => {
                tracing::error!("the job pool stopped; job dropped");
            }
        }
    }

    /// Moves overflow items into the queues that have space again.
    pub(crate) fn flush_overflow(&mut self) {
        if self.overflow_len == 0 {
            return;
        }
        for (index, (waiting, peer)) in self.overflow.iter_mut().zip(self.peers.iter()).enumerate() {
            let mut sent = false;
            while let Some(item) = waiting.pop_front() {
                match peer.tx.try_send(item) {
                    Ok(()) => {
                        sent = true;
                        self.overflow_len -= 1;
                    }
                    Err(TrySendError::Full(item)) => {
                        waiting.push_front(item);
                        break;
                    }
                    Err(TrySendError::Disconnected(_)) => self.overflow_len -= 1,
                }
            }
            if sent && index != usize::from(self.me.0) {
                peer.wake.notify();
            }
        }
        if let Some(jobs) = &self.jobs {
            while let Some(job) = self.job_overflow.pop_front() {
                match jobs.try_send(JobItem { origin: self.me, job }) {
                    Ok(()) => self.overflow_len -= 1,
                    Err(TrySendError::Full(item)) => {
                        self.job_overflow.push_front(item.job);
                        break;
                    }
                    Err(TrySendError::Disconnected(_)) => self.overflow_len -= 1,
                }
            }
        }
    }

    /// The shard stops. Jobs that wait still go to the job pool: a job can be
    /// a database write that must not be lost. Messages that wait are dropped.
    pub(crate) fn finish(self) {
        let Self {
            me,
            inbox,
            jobs,
            job_overflow,
            ..
        } = self;
        // Close the inbox first. A job thread that waits for space in it then
        // continues, so the job queue drains and the sends below cannot hang.
        drop(inbox);
        if let Some(jobs) = jobs {
            for job in job_overflow {
                if jobs.send(JobItem { origin: me, job }).is_err() {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicUsize;
    use crossbeam_channel::bounded;

    struct CountWake(Arc<AtomicUsize>);
    impl Wake for CountWake {
        fn wake(&self) {
            self.0.fetch_add(1, SeqCst);
        }
    }

    type TestRouter = Router<u32, u32, ()>;

    fn routers(
        n: u16,
        cap: usize,
        job_cap: usize,
    ) -> (Vec<TestRouter>, Receiver<JobItem<u32>>, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let (txs, rxs): (Vec<_>, Vec<_>) = (0..n).map(|_| bounded(cap)).unzip();
        let peers: Arc<[Peer<u32, ()>]> = txs
            .into_iter()
            .map(|tx| Peer {
                tx,
                wake: Arc::new(WakeCell::new(Box::new(CountWake(wakes.clone())))),
            })
            .collect();
        let (jtx, jrx) = bounded(job_cap);
        let routers = (0u16..)
            .zip(rxs)
            .map(|(i, rx)| Router::new(ShardId(i), rx, peers.clone(), Some(jtx.clone())))
            .collect();
        (routers, jrx, wakes)
    }

    fn msgs(r: &mut TestRouter) -> Vec<(Origin, u32)> {
        let mut out = Vec::new();
        while let Some(Inbound::Message { from, msg }) = r.try_recv() {
            out.push((from, msg));
        }
        out
    }

    #[test]
    fn post_reaches_target_and_wakes_once() {
        let (mut r, _jobs, wakes) = routers(3, 8, 8);
        r[0].post(Address::Shard(ShardId(2)), 1);
        r[0].post(Address::Shard(ShardId(2)), 2);
        assert_eq!(wakes.load(SeqCst), 1);
        assert_eq!(
            msgs(&mut r[2]),
            vec![(Origin::Shard(ShardId(0)), 1), (Origin::Shard(ShardId(0)), 2)]
        );
        assert!(msgs(&mut r[1]).is_empty());
        r[2].peers[2].wake.clear();
        r[0].post(Address::Shard(ShardId(2)), 3);
        assert_eq!(wakes.load(SeqCst), 2);
    }

    #[test]
    fn post_all_shards_clones_to_each_shard() {
        let (mut r, _jobs, wakes) = routers(3, 8, 8);
        r[1].post(Address::AllShards, 7);
        for shard in &mut r {
            assert_eq!(msgs(shard), vec![(Origin::Shard(ShardId(1)), 7)]);
        }
        // No wake for the sender itself.
        assert_eq!(wakes.load(SeqCst), 2);
    }

    #[test]
    fn post_to_missing_shard_is_dropped() {
        let (mut r, _jobs, _) = routers(1, 8, 8);
        r[0].post(Address::Shard(ShardId(5)), 1);
        assert!(!r[0].is_congested());
    }

    #[test]
    fn full_inbox_keeps_messages_in_order() {
        let (mut r, _jobs, _) = routers(2, 2, 8);
        for n in 0..10 {
            r[0].post(Address::Shard(ShardId(1)), n);
        }
        assert!(r[0].is_congested());
        assert_eq!(r[0].overflow_len(), 8);
        assert_eq!(r[1].inbox_len(), 2);
        let mut got = Vec::new();
        while r[0].is_congested() || r[1].inbox_len() != 0 {
            got.extend(msgs(&mut r[1]).into_iter().map(|m| m.1));
            r[0].flush_overflow();
        }
        assert_eq!(got, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn full_job_queue_keeps_jobs_and_finish_sends_them() {
        let (mut r, jobs, _) = routers(1, 2, 1);
        let mut r0 = r.remove(0);
        for n in 0..4 {
            r0.job(n);
        }
        assert_eq!(r0.overflow_len(), 3);
        assert_eq!(jobs.try_recv().map(|j| j.job).ok(), Some(0));
        r0.flush_overflow();
        assert_eq!(r0.overflow_len(), 2);
        let reader = std::thread::spawn(move || jobs.iter().map(|j| j.job).collect::<Vec<_>>());
        r0.finish();
        assert_eq!(reader.join().unwrap(), vec![1, 2, 3]);
    }
}
